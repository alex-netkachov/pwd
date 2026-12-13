//! Copying secrets to the system clipboard and clearing them again.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

pub trait Clipboard {
    /// Puts the text on the clipboard and clears it after `clear_after`,
    /// unless something else has been copied since.
    fn put(&self, text: &str, clear_after: Duration) -> Result<(), String>;

    /// Clears what `put` copied now, if it is still on the clipboard.
    fn clear_now(&self) {}
}

/// Copies a secret, kept out of clipboard history, cloud sync and
/// clipboard managers where the system allows.
fn set_secret(clipboard: &mut arboard::Clipboard, text: &str) {
    let set = clipboard.set();
    #[cfg(windows)]
    let set = {
        use arboard::SetExtWindows;
        set.exclude_from_monitoring()
    };
    #[cfg(target_os = "macos")]
    let set = {
        use arboard::SetExtApple;
        set.exclude_from_history()
    };
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "android", target_os = "emscripten"))
    ))]
    let set = {
        use arboard::SetExtLinux;
        set.exclude_from_history()
    };
    let _ = set.text(text.to_owned());
}

enum Message {
    Put(Zeroizing<String>, Duration),
    ClearNow,
    Shutdown,
}

/// The OS clipboard, owned by a worker thread. On Linux the clipboard
/// content lives only as long as its owner, so the worker keeps it alive
/// until the app exits; on exit a pending secret is cleared.
pub struct SystemClipboard {
    sender: Sender<Message>,
    worker: Option<JoinHandle<()>>,
}

impl SystemClipboard {
    pub fn new() -> Result<Self, String> {
        let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        let (sender, receiver) = mpsc::channel();

        let worker = thread::spawn(move || {
            // what we put and when to clear it
            let mut pending: Option<(Zeroizing<String>, Instant)> = None;

            let clear_if_ours = |clipboard: &mut arboard::Clipboard, ours: &str| {
                let current = clipboard.get_text().map(Zeroizing::new);
                if matches!(&current, Ok(text) if text.as_str() == ours) {
                    let _ = clipboard.set_text(String::new());
                }
            };

            loop {
                let message = match &pending {
                    Some((_, deadline)) => {
                        let wait = deadline.saturating_duration_since(Instant::now());
                        match receiver.recv_timeout(wait) {
                            Ok(message) => Some(message),
                            Err(RecvTimeoutError::Timeout) => None,
                            Err(RecvTimeoutError::Disconnected) => Some(Message::Shutdown),
                        }
                    }
                    None => Some(receiver.recv().unwrap_or(Message::Shutdown)),
                };

                match message {
                    None => {
                        if let Some((ours, _)) = pending.take() {
                            clear_if_ours(&mut clipboard, &ours);
                        }
                    }
                    Some(Message::Put(text, after)) => {
                        set_secret(&mut clipboard, &text);
                        pending = Some((text, Instant::now() + after));
                    }
                    Some(Message::ClearNow) => {
                        if let Some((ours, _)) = pending.take() {
                            clear_if_ours(&mut clipboard, &ours);
                        }
                    }
                    Some(Message::Shutdown) => {
                        if let Some((ours, _)) = pending.take() {
                            clear_if_ours(&mut clipboard, &ours);
                        }
                        break;
                    }
                }
            }
        });

        Ok(Self {
            sender,
            worker: Some(worker),
        })
    }
}

impl Clipboard for SystemClipboard {
    fn put(&self, text: &str, clear_after: Duration) -> Result<(), String> {
        self.sender
            .send(Message::Put(Zeroizing::new(text.to_owned()), clear_after))
            .map_err(|_| "the clipboard is not available".to_owned())
    }

    fn clear_now(&self) {
        let _ = self.sender.send(Message::ClearNow);
    }
}

impl Drop for SystemClipboard {
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Used when the OS clipboard cannot be opened (for example over SSH).
pub struct NoClipboard(pub String);

impl Clipboard for NoClipboard {
    fn put(&self, _: &str, _: Duration) -> Result<(), String> {
        Err(format!("the clipboard is not available: {}", self.0))
    }
}
