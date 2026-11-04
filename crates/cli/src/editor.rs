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

/// Lets the user edit `content` and returns the edited text. The text sits
/// in a temporary file readable only by the user (on Unix) for the duration
/// of the edit; the file is overwritten with zeros and deleted afterwards.
pub fn edit_text(
    editor: &dyn Editor,
    program: &str,
    content: &str,
) -> io::Result<Zeroizing<String>> {
    let mut file = tempfile::Builder::new()
        .prefix("pwd-")
        .suffix(".txt")
        .tempfile()?;
    file.write_all(content.as_bytes())?;
    file.flush()?;
    // close our handle so editors that need exclusive access can save
    let path = file.into_temp_path();

    let result = editor
        .edit(program, &path)
        .and_then(|()| fs::read_to_string(&path).map(Zeroizing::new));

    if let Ok(length) = fs::metadata(&path).map(|m| m.len()) {
        let _ = fs::write(&path, vec![0u8; length as usize]);
    }
    drop(path);
    result
}
