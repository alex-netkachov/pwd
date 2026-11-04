//! pwd: a password manager over AES-encrypted files, with a text UI.
//!
//! Run it in the folder that holds (or will hold) the vault, or pass the
//! folder as the argument.

mod clipboard;
mod editor;
mod fields;
mod generator;
mod git;
mod lock;
mod textarea;
mod ui;
mod view;

use std::env;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use pwd_core::PasswordCheck;
use pwd_store::FolderStore;
use pwd_vault::Vault;
use ratatui::crossterm::event::{self, Event, KeyEventKind};
use zeroize::Zeroizing;

use crate::clipboard::{Clipboard, NoClipboard, SystemClipboard};
use crate::editor::ProcessEditor;
use crate::ui::{Effect, Ui};

const LOCK_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const PASSWORD_ATTEMPTS: usize = 3;

const USAGE: &str = "\
Usage: pwd [folder]

Opens the password vault in the folder (the current folder by default), or
creates a new one there. Type .help inside for the keys and commands.";

fn confirm(question: &str) -> bool {
    print!("{question} (Y/n) ");
    let _ = io::stdout().flush();
    let mut answer = String::new();
    if io::stdin().lock().read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes")
}

fn read_password(prompt: &str) -> Option<Zeroizing<String>> {
    rpassword::prompt_password(prompt).ok().map(Zeroizing::new)
}

fn git_step(folder: &Path, args: &[&str]) -> bool {
    println!("> git {}", args.join(" "));
    match git::run(folder, args) {
        Some(output) => {
            for text in [&output.stdout, &output.stderr] {
                if !text.trim().is_empty() {
                    println!("{}", text.trim_end());
                }
            }
            output.success
        }
        None => {
            println!("git is not available.");
            false
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("pwd {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.len() > 1 {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    }

    let folder = match args.first() {
        Some(folder) => PathBuf::from(folder),
        None => env::current_dir().expect("the current folder is accessible"),
    };
    if !folder.is_dir() {
        eprintln!("{} is not a folder.", folder.display());
        return ExitCode::FAILURE;
    }

    let in_git = git::is_repository(&folder);
    if in_git && git::is_behind(&folder) && confirm("Pull changes from the remote?") {
        git_step(&folder, &["pull"]);
    }

    let Some((vault, password)) = open_or_create(&folder) else {
        return ExitCode::FAILURE;
    };

    let clipboard: Box<dyn Clipboard> = match SystemClipboard::new() {
        Ok(clipboard) => Box::new(clipboard),
        Err(e) => Box::new(NoClipboard(e)),
    };

    let mut ui = Ui::new(
        vault,
        password,
        clipboard,
        Box::new(ProcessEditor),
        env::var("EDITOR").ok().filter(|e| !e.trim().is_empty()),
        LOCK_TIMEOUT,
    );

    let result = run(&mut ui);
    ratatui::restore();
    // dropping the UI clears a password still on the clipboard
    drop(ui);
    if let Err(e) = result {
        eprintln!("Terminal error: {e}");
        return ExitCode::FAILURE;
    }

    if in_git && git::has_changes(&folder) && confirm("Commit and push the changes?") {
        let _ = git_step(&folder, &["add", "--all", "--", "."])
            && git_step(&folder, &["commit", "-m", "update"])
            && git_step(&folder, &["push"]);
    }

    ExitCode::SUCCESS
}

/// The full-screen loop. The alternate screen keeps entries out of the
/// terminal's scrollback.
fn run(ui: &mut Ui) -> io::Result<()> {
    let mut terminal = ratatui::init();
    loop {
        terminal.draw(|frame| view::render(ui, frame))?;
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match ui.on_key(key) {
                    Some(Effect::Quit) => return Ok(()),
                    Some(Effect::Edit { program }) => {
                        ratatui::restore();
                        ui.edit(&program);
                        terminal = ratatui::init();
                        terminal.clear()?;
                    }
                    None => {}
                }
            }
        }
        ui.on_tick();
    }
}

/// Asks for the password and opens the vault, or creates one after the
/// password is confirmed. `None` means the app should exit.
fn open_or_create(folder: &Path) -> Option<(Vault<FolderStore>, Zeroizing<String>)> {
    let store = FolderStore::new(folder);

    let exists = match Vault::exists(&store) {
        Ok(exists) => exists,
        Err(e) => {
            eprintln!("Cannot read pwd.json: {e}");
            return None;
        }
    };

    if !exists {
        println!(
            "There is no vault in {} yet; a new one will be created.",
            folder.display()
        );
        let password = read_password("Password: ")?;
        if password.is_empty() {
            eprintln!("The password cannot be empty.");
            return None;
        }
        let again = read_password("Confirm the password: ")?;
        if *again != *password {
            eprintln!("The passwords do not match. Nothing was written.");
            return None;
        }
        return match Vault::create(store, &password) {
            Ok(vault) => Some((vault, password)),
            Err(e) => {
                eprintln!("Cannot create the vault: {e}");
                None
            }
        };
    }

    for _ in 0..PASSWORD_ATTEMPTS {
        let password = read_password("Password: ")?;
        match Vault::open(store.clone(), &password) {
            Ok((vault, PasswordCheck::Correct | PasswordCheck::Empty)) => {
                return Some((vault, password))
            }
            Ok((vault, PasswordCheck::Mixed { .. })) => return Some((vault, password)),
            Ok((_, PasswordCheck::Wrong)) => eprintln!("Wrong password."),
            Err(e) => {
                eprintln!("Cannot open the vault: {e}");
                eprintln!("pwd.json was left unchanged.");
                return None;
            }
        }
    }
    None
}
