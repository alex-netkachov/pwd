//! Syncing the vault folder with git, as the C# app did: offer to pull at
//! start and to commit and push at exit.

use std::path::Path;
use std::process::Command;

use pwd_store::{is_vault_name, CONFIG_FILE_NAME};

pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn run(folder: &Path, args: &[&str]) -> Option<Output> {
    let output = Command::new("git")
        .args(args)
        .current_dir(folder)
        .output()
        .ok()?;
    Some(Output {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// Whether the folder is inside a git working tree (and git is installed).
pub fn is_repository(folder: &Path) -> bool {
    run(folder, &["rev-parse", "--is-inside-work-tree"])
        .is_some_and(|o| o.success && o.stdout.trim() == "true")
}

/// The files of the folder that changed since the last commit (new,
/// modified or deleted), relative to it: the vault's, and the others, which
/// are never committed: a decrypted export must not reach the remote.
pub fn changes(folder: &Path) -> (Vec<String>, Vec<String>) {
    let args = [
        "ls-files",
        "-z",
        "--others",
        "--modified",
        "--deleted",
        "--exclude-standard",
        "--",
        ".",
    ];
    let Some(output) = run(folder, &args).filter(|o| o.success) else {
        return (Vec::new(), Vec::new());
    };
    let mut paths: Vec<String> = output
        .stdout
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths.dedup();
    paths.into_iter().partition(|p| is_vault_file(p))
}

/// The config, or a path whose every segment is an encrypted name.
fn is_vault_file(path: &str) -> bool {
    path == CONFIG_FILE_NAME || path.split('/').all(is_vault_name)
}

/// Stages the files, a batch at a time to keep command lines short.
pub fn add(folder: &Path, files: &[String]) -> bool {
    files.chunks(100).all(|batch| {
        let mut args = vec!["add", "--all", "--"];
        args.extend(batch.iter().map(String::as_str));
        run(folder, &args).is_some_and(|o| o.success)
    })
}

/// Whether the remote has commits the local branch lacks. Fetches first.
pub fn is_behind(folder: &Path) -> bool {
    if !run(folder, &["remote", "update"]).is_some_and(|o| o.success) {
        return false;
    }
    run(folder, &["status", "-uno"]).is_some_and(|o| o.stdout.contains("Your branch is behind"))
}
