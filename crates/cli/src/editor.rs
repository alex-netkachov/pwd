//! Editing an entry in an external text editor.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use zeroize::Zeroizing;

pub trait Editor {
    /// Runs the editor on the file and waits for it to exit.
    fn edit(&self, editor: &str, file: &Path) -> io::Result<()>;
}

/// Starts the editor as a child process. `editor` may carry arguments, as
/// in `EDITOR="code --wait"`.
pub struct ProcessEditor;

impl Editor for ProcessEditor {
    fn edit(&self, editor: &str, file: &Path) -> io::Result<()> {
        let mut parts = editor.split_whitespace();
        let program = parts
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no editor"))?;
        let status = Command::new(program).args(parts).arg(file).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("the editor exited with {status}")))
        }
    }
}

/// Lets the user edit `content` and returns the edited text.
///
/// The text has to be on disk while the editor runs. It is put in a folder
/// of its own, readable only by the user on Unix, on a RAM-backed tmpfs
/// where there is one (`XDG_RUNTIME_DIR`). Afterwards the file is
/// overwritten in place and the folder deleted with whatever the editor
/// left in it (swap and backup files). This cannot reach copies the editor
/// keeps elsewhere (undo or history folders), nor blocks an SSD or a
/// journal kept: the built-in editor never writes to disk.
pub fn edit_text(
    editor: &dyn Editor,
    program: &str,
    content: &str,
) -> io::Result<Zeroizing<String>> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("pwd-");
    let folder = match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(runtime) if Path::new(&runtime).is_dir() => builder.tempdir_in(runtime)?,
        _ => builder.tempdir()?,
    };
    let path = folder.path().join("entry.txt");
    {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        // closed here, so editors that need exclusive access can save
    }

    let result = editor
        .edit(program, &path)
        .and_then(|()| fs::read_to_string(&path).map(Zeroizing::new));

    wipe(&path);
    // removes the folder with the file and anything the editor left
    drop(folder);
    result
}

/// Overwrites the file's bytes in place (not truncating first, which would
/// only free the old blocks) and syncs.
fn wipe(path: &Path) {
    let Ok(mut file) = fs::OpenOptions::new().write(true).open(path) else {
        return;
    };
    if let Ok(length) = file.metadata().map(|m| m.len()) {
        let zeros = vec![0u8; 64 * 1024];
        let mut left = length;
        while left > 0 {
            let chunk = left.min(zeros.len() as u64) as usize;
            if file.write_all(&zeros[..chunk]).is_err() {
                break;
            }
            left -= chunk as u64;
        }
        let _ = file.sync_all();
    }
}
