//! The local web server of pwd.
//!
//! It listens on 127.0.0.1 only and serves the web app (embedded in the
//! binary) and the vault's files as they are on disk: encrypted names and
//! encrypted bytes. Decryption happens in the browser; the server never
//! receives the password or a key.
//!
//! Every API request must carry the token generated at start
//! (`Authorization: Bearer <token>`); the `Host` and `Origin` headers must
//! name this server, which stops other web pages and DNS rebinding from
//! reaching the API. No CORS headers are sent.

use std::io;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use include_dir::{include_dir, Dir};
use pwd_store::{EntryKind, FolderStore, Store};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio_stream::wrappers::WatchStream;
use tokio_stream::StreamExt;

static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../../web/dist");

const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; \
    connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// A counter that goes up whenever the vault changes, shared by the web
/// API and the terminal app so each can refresh after the other writes.
pub struct Changes {
    sender: watch::Sender<u64>,
}

impl Default for Changes {
    fn default() -> Self {
        Self {
            sender: watch::channel(0).0,
        }
    }
}

impl Changes {
    pub fn bump(&self) {
        self.sender.send_modify(|v| *v += 1);
    }

    pub fn version(&self) -> u64 {
        *self.sender.borrow()
    }

    fn subscribe(&self) -> watch::Receiver<u64> {
        self.sender.subscribe()
    }
}

struct AppState {
    store: FolderStore,
    token: String,
    port: u16,
    changes: Arc<Changes>,
}

fn random_token() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).map_err(io::Error::other)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Compares without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn version_of(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    format!(
        "\"{}\"",
        hash[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

fn status_of(e: &io::Error) -> StatusCode {
    match e.kind() {
        io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
        io::ErrorKind::AlreadyExists => StatusCode::CONFLICT,
        io::ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn io_error(e: io::Error) -> Response {
    (status_of(&e), e.to_string()).into_response()
}

fn segments(path: &str) -> Vec<String> {
    path.split('/').map(str::to_owned).collect()
}

// ---- guards ----------------------------------------------------------------

/// Only requests addressed to this server, from its own pages.
async fn check_origin(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let allowed = [
        format!("127.0.0.1:{}", state.port),
        format!("localhost:{}", state.port),
    ];
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
    if !allowed.iter().any(|a| a == host) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Some(origin) = request.headers().get(header::ORIGIN) {
        let origin = origin.to_str().unwrap_or("");
        if !allowed.iter().any(|a| origin == format!("http://{a}")) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    next.run(request).await
}

async fn check_token(State(state): State<Arc<AppState>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .unwrap_or("");
    if !same(given, &state.token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(request).await
}

// ---- the web app -----------------------------------------------------------

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "json" | "map" => "application/json",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

async fn web(uri: Uri) -> Response {
    let path = match uri.path().trim_start_matches('/') {
        "" => "index.html",
        path => path,
    };
    let Some(file) = WEB.get_file(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut response = file.contents().to_vec().into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(path)),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    // other sites cannot load or probe the page's files
    headers.insert(
        header::HeaderName::from_static("cross-origin-resource-policy"),
        HeaderValue::from_static("same-origin"),
    );
    response
}

// ---- the API ---------------------------------------------------------------

async fn config(State(state): State<Arc<AppState>>) -> Response {
    match state.store.read_config() {
        Ok(Some(bytes)) => bytes.into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "the folder has no vault").into_response(),
        Err(e) => io_error(e),
    }
}

#[derive(Serialize)]
struct Listed {
    path: Vec<String>,
    folder: bool,
}

fn list_into(store: &FolderStore, folder: &[String], out: &mut Vec<Listed>) -> io::Result<()> {
    for entry in store.list(folder)? {
        let mut path = folder.to_vec();
        path.push(entry.name);
        let is_folder = entry.kind == EntryKind::Folder;
        if is_folder {
            list_into(store, &path, out)?;
        }
        out.push(Listed {
            path,
            folder: is_folder,
        });
    }
    Ok(())
}

/// Every file and folder of the vault by its encrypted path.
async fn list(State(state): State<Arc<AppState>>) -> Response {
    let mut out = Vec::new();
    match list_into(&state.store, &[], &mut out) {
        Ok(()) => Json(out).into_response(),
        Err(e) => io_error(e),
    }
}

async fn read_file(State(state): State<Arc<AppState>>, Path(path): Path<String>) -> Response {
    match state.store.read(&segments(&path)) {
        Ok(bytes) => {
            let version = version_of(&bytes);
            ([(header::ETAG, version)], bytes).into_response()
        }
        Err(e) => io_error(e),
    }
}

/// Writes a file. `If-Match: <version>` rejects the write with 409 when
/// the file changed since it was read; `If-None-Match: *` rejects it when
/// the file exists.
async fn write_file(
    State(state): State<Arc<AppState>>,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let path = segments(&path);
    let current = match state.store.read(&path) {
        Ok(bytes) => Some(version_of(&bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return io_error(e),
    };
    let if_match = headers.get(header::IF_MATCH).and_then(|h| h.to_str().ok());
    let if_none_match = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|h| h.to_str().ok());
    let conflict = match (if_match, if_none_match, &current) {
        (Some(expected), _, Some(current)) => expected != current,
        (Some(_), _, None) => true,
        (_, Some("*"), Some(_)) => true,
        _ => false,
    };
    if conflict {
        return (StatusCode::CONFLICT, "the entry changed since it was read").into_response();
    }
    match state.store.write(&path, &body) {
        Ok(()) => {
            state.changes.bump();
            ([(header::ETAG, version_of(&body))], StatusCode::NO_CONTENT).into_response()
        }
        Err(e) => io_error(e),
    }
}

async fn delete_file(State(state): State<Arc<AppState>>, Path(path): Path<String>) -> Response {
    match state.store.delete(&segments(&path)) {
        Ok(()) => {
            state.changes.bump();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => io_error(e),
    }
}

#[derive(Deserialize)]
struct Move {
    from: Vec<String>,
    to: Vec<String>,
}

async fn move_file(State(state): State<Arc<AppState>>, Json(request): Json<Move>) -> Response {
    match state.store.rename(&request.from, &request.to) {
        Ok(()) => {
            state.changes.bump();
            StatusCode::NO_CONTENT.into_response()
        }
        Err(e) => io_error(e),
    }
}

/// Server-sent events: the change counter, whenever it goes up.
async fn events(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let stream = WatchStream::new(state.changes.subscribe()).map(|version| {
        Ok::<_, std::convert::Infallible>(Event::default().data(version.to_string()))
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

fn router(state: Arc<AppState>) -> Router {
    let api = Router::new()
        .route("/config", get(config))
        .route("/list", get(list))
        .route(
            "/file/*path",
            get(read_file).put(write_file).delete(delete_file),
        )
        .route("/move", post(move_file))
        .route("/events", get(events))
        .layer(middleware::from_fn_with_state(state.clone(), check_token));
    Router::new()
        .nest("/api", api)
        .fallback(get(web))
        .layer(middleware::from_fn_with_state(state.clone(), check_origin))
        .with_state(state)
}

// ---- running ---------------------------------------------------------------

/// A running server; dropping it stops the server.
pub struct Running {
    url: String,
    stop: watch::Sender<bool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    /// The address to open, with the token after `#` so it is never sent
    /// to the server in a URL or kept in its logs.
    pub fn url(&self) -> &str {
        &self.url
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts the server for the vault in `folder` on 127.0.0.1, on `port`
/// or, with 0, on a free port.
pub fn start(folder: PathBuf, changes: Arc<Changes>, port: u16) -> io::Result<Running> {
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let token = random_token()?;
    let url = format!("http://127.0.0.1:{port}/#token={token}");

    let state = Arc::new(AppState {
        store: FolderStore::new(folder),
        token,
        port,
        changes,
    });
    let (stop, _) = watch::channel(false);
    let (mut graceful, mut forced) = (stop.subscribe(), stop.subscribe());
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;

    let thread = thread::spawn(move || {
        runtime.block_on(async move {
            let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
                return;
            };
            let serve = axum::serve(listener, router(state)).with_graceful_shutdown(async move {
                let _ = graceful.wait_for(|stopped| *stopped).await;
            });
            // open pages keep their event streams open; give them a moment
            tokio::select! {
                _ = serve => {}
                _ = async move {
                    let _ = forced.wait_for(|stopped| *stopped).await;
                    tokio::time::sleep(Duration::from_secs(1)).await;
                } => {}
            }
        });
    });

    Ok(Running {
        url,
        stop,
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests;
