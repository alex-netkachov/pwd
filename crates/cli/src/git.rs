//! Syncing the vault folder with git, as the C# app did: offer to pull at
//! start and to commit and push at exit.

use std::path::Path;
use std::process::Command;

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

/// Whether the folder has uncommitted changes.
pub fn has_changes(folder: &Path) -> bool {
    run(folder, &["status", "--porcelain", "--", "."])
        .is_some_and(|o| o.success && !o.stdout.trim().is_empty())
}

/// Whether the remote has commits the local branch lacks. Fetches first.
pub fn is_behind(folder: &Path) -> bool {
    if !run(folder, &["remote", "update"]).is_some_and(|o| o.success) {
        return false;
    }
    run(folder, &["status", "-uno"]).is_some_and(|o| o.stdout.contains("Your branch is behind"))
}
