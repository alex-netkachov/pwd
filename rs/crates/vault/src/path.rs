//! Plain vault paths: lists of name segments, `[]` being the root.

/// Resolves user input against the current folder. `/` starts from the
/// root; `.` and empty segments are skipped; `..` goes up and stops at the
/// root.
pub fn resolve(current: &[String], input: &str) -> Vec<String> {
    let mut path: Vec<String> = if input.starts_with('/') {
        Vec::new()
    } else {
        current.to_vec()
    };
    for segment in input.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            name => path.push(name.to_owned()),
        }
    }
    path
}

/// `/a/b`, or `/` for the root.
pub fn display(path: &[String]) -> String {
    format!("/{}", path.join("/"))
}

/// `path` relative to `base`, using `..` where needed.
pub fn relative(path: &[String], base: &[String]) -> String {
    let common = path.iter().zip(base).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<&str> = vec![".."; base.len() - common];
    parts.extend(path[common..].iter().map(String::as_str));
    parts.join("/")
}

/// Names starting with `.` or `_` are hidden from listings by default.
pub fn is_hidden(name: &str) -> bool {
    name.starts_with(['.', '_'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn resolves() {
        let cwd = p(&["a", "b"]);
        assert_eq!(resolve(&cwd, "c"), p(&["a", "b", "c"]));
        assert_eq!(resolve(&cwd, "../c"), p(&["a", "c"]));
        assert_eq!(resolve(&cwd, "/c//d/./"), p(&["c", "d"]));
        assert_eq!(resolve(&cwd, "../../../.."), p(&[]));
        assert_eq!(resolve(&cwd, ""), cwd);
    }

    #[test]
    fn displays_and_relates() {
        assert_eq!(display(&[]), "/");
        assert_eq!(display(&p(&["a", "b"])), "/a/b");
        assert_eq!(relative(&p(&["a", "b", "c"]), &p(&["a"])), "b/c");
        assert_eq!(relative(&p(&["x"]), &p(&["a", "b"])), "../../x");
    }
}
