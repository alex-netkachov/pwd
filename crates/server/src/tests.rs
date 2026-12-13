use super::*;
use axum::body::Body;
use axum::http::Method;
use http_body_util::BodyExt;
use tower::ServiceExt;

const TOKEN: &str = "t0ken";
const PORT: u16 = 4321;

fn app(dir: &std::path::Path) -> (Router, Arc<Changes>) {
    let changes = Arc::new(Changes::default());
    let state = Arc::new(AppState {
        store: FolderStore::new(dir),
        token: TOKEN.to_owned(),
        port: PORT,
        changes: changes.clone(),
    });
    (router(state), changes)
}

fn request(method: Method, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, format!("127.0.0.1:{PORT}"))
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
}

async fn send(app: &Router, request: Request) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec();
    (status, headers, body)
}

#[tokio::test]
async fn api_needs_the_token() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app(dir.path());
    let without = Request::builder()
        .uri("/api/list")
        .header(header::HOST, format!("127.0.0.1:{PORT}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, without).await.0, StatusCode::UNAUTHORIZED);

    let wrong = Request::builder()
        .uri("/api/list")
        .header(header::HOST, format!("127.0.0.1:{PORT}"))
        .header(header::AUTHORIZATION, "Bearer t0kex")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, wrong).await.0, StatusCode::UNAUTHORIZED);

    let right = request(Method::GET, "/api/list")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, right).await.0, StatusCode::OK);
}

#[tokio::test]
async fn other_hosts_and_origins_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app(dir.path());
    let rebinding = Request::builder()
        .uri("/api/list")
        .header(header::HOST, format!("evil.example:{PORT}"))
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, rebinding).await.0, StatusCode::FORBIDDEN);

    let cross_site = request(Method::GET, "/api/list")
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, cross_site).await.0, StatusCode::FORBIDDEN);

    let same_site = request(Method::GET, "/api/list")
        .header(header::ORIGIN, format!("http://localhost:{PORT}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, same_site).await.0, StatusCode::OK);
}

#[tokio::test]
async fn files_round_trip_with_versions() {
    let dir = tempfile::tempdir().unwrap();
    let (app, changes) = app(dir.path());

    let put = |body: &'static [u8], condition: Option<(header::HeaderName, String)>| {
        let mut builder = request(
            Method::PUT,
            "/api/file/AwAAAAAAAAAAAAAAAAAAAA==/AAAAAAAAAAAAAAAAAAAAAA==",
        );
        if let Some((name, value)) = condition {
            builder = builder.header(name, value);
        }
        builder.body(Body::from(body)).unwrap()
    };

    let (status, headers, _) =
        send(&app, put(b"one", Some((header::IF_NONE_MATCH, "*".into())))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let version = headers[header::ETAG].to_str().unwrap().to_owned();
    assert_eq!(changes.version(), 1);

    // creating again is a conflict
    let (status, _, _) = send(&app, put(b"x", Some((header::IF_NONE_MATCH, "*".into())))).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, headers, body) = send(
        &app,
        request(
            Method::GET,
            "/api/file/AwAAAAAAAAAAAAAAAAAAAA==/AAAAAAAAAAAAAAAAAAAAAA==",
        )
        .body(Body::empty())
        .unwrap(),
    )
    .await;
    assert_eq!((status, body.as_slice()), (StatusCode::OK, &b"one"[..]));
    assert_eq!(headers[header::ETAG], version.as_str());

    // a write based on an old version is refused
    let (status, _, _) = send(&app, put(b"two", Some((header::IF_MATCH, version.clone())))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = send(&app, put(b"three", Some((header::IF_MATCH, version)))).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (_, _, body) = send(
        &app,
        request(Method::GET, "/api/list")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    let listed: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        listed,
        serde_json::json!([
            {"path": ["AwAAAAAAAAAAAAAAAAAAAA==", "AAAAAAAAAAAAAAAAAAAAAA=="], "folder": false},
            {"path": ["AwAAAAAAAAAAAAAAAAAAAA=="], "folder": true}
        ])
    );

    let moved = request(Method::POST, "/api/move")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(r#"{"from":["AwAAAAAAAAAAAAAAAAAAAA==","AAAAAAAAAAAAAAAAAAAAAA=="],"to":["AQAAAAAAAAAAAAAAAAAAAA=="]}"#))
        .unwrap();
    assert_eq!(send(&app, moved).await.0, StatusCode::NO_CONTENT);
    let deleted = request(Method::DELETE, "/api/file/AQAAAAAAAAAAAAAAAAAAAA==")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, deleted).await.0, StatusCode::NO_CONTENT);
    let gone = request(Method::GET, "/api/file/AQAAAAAAAAAAAAAAAAAAAA==")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, gone).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn paths_cannot_leave_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app(dir.path());
    let escape = request(Method::GET, "/api/file/../secret")
        .body(Body::empty())
        .unwrap();
    let status = send(&app, escape).await.0;
    assert!(status == StatusCode::BAD_REQUEST || status == StatusCode::NOT_FOUND);
    let encoded = request(Method::GET, "/api/file/%2E%2E/x")
        .body(Body::empty())
        .unwrap();
    assert_eq!(send(&app, encoded).await.0, StatusCode::BAD_REQUEST);
    // only vault names: never the config, .git or a Windows drive prefix
    for uri in [
        "/api/file/pwd.json",
        "/api/file/.git/config",
        "/api/file/C:../x",
    ] {
        for method in [Method::GET, Method::PUT, Method::DELETE] {
            let attempt = request(method.clone(), uri).body(Body::from("x")).unwrap();
            let status = send(&app, attempt).await.0;
            assert!(
                status == StatusCode::BAD_REQUEST || status == StatusCode::NOT_FOUND,
                "{method} {uri}: {status}"
            );
        }
    }
    assert!(!dir.path().join("pwd.json").exists());
    assert!(!dir.path().join(".git").exists());
}

#[tokio::test]
async fn the_page_is_served_with_a_strict_policy() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _) = app(dir.path());
    let page = Request::builder()
        .uri("/")
        .header(header::HOST, format!("127.0.0.1:{PORT}"))
        .body(Body::empty())
        .unwrap();
    let (status, headers, _) = send(&app, page).await;
    assert_eq!(status, StatusCode::OK);
    assert!(headers[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .contains("connect-src 'self'"));
    assert!(headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
    assert_eq!(headers["cross-origin-resource-policy"], "same-origin");
}

#[test]
fn starts_on_a_free_port_and_stops() {
    let dir = tempfile::tempdir().unwrap();
    let running = start(dir.path().to_owned(), Arc::new(Changes::default()), 0).unwrap();
    assert!(running.url().starts_with("http://127.0.0.1:"));
    assert!(running.url().contains("/#token="));
    drop(running);
}
