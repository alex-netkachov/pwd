use super::*;
use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;

use ratatui::backend::TestBackend;
use ratatui::Terminal;

use crate::fields;
use crate::keymap::Context;
use crate::ui::Part;

#[derive(Clone, Default)]
struct FakeClipboard(Rc<RefCell<Vec<String>>>);

impl Clipboard for FakeClipboard {
    fn put(&self, text: &str, _: Duration) -> Result<(), String> {
        self.0.borrow_mut().push(text.to_owned());
        Ok(())
    }
}

/// Replaces the file's content, like a user saving in an editor.
struct FakeEditor(&'static str);

impl Editor for FakeEditor {
    fn edit(&self, _: &str, file: &Path) -> io::Result<()> {
        std::fs::write(file, self.0)
    }
}

fn p(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

fn ui(dir: &Path, clipboard: FakeClipboard, edited: &'static str) -> Ui {
    let vault = Vault::create(FolderStore::new(dir), "pw").unwrap();
    vault
        .write(&p(&["website.com"]), "user: tom\npassword: secret\n")
        .unwrap();
    vault
        .write(&p(&["work", "mail"]), "user: t@work\npassword: other\n")
        .unwrap();
    vault.write(&p(&["work", "webmail"]), "user: w\n").unwrap();
    vault.write(&p(&["wiki"]), "url: x\n").unwrap();
    vault.write(&p(&[".bin", "old"]), "x: 1\n").unwrap();
    Ui::new(
        vault,
        Box::new(clipboard),
        Box::new(FakeEditor(edited)),
        Some("fake".to_owned()),
        Duration::from_secs(300),
        Arc::new(Changes::default()),
    )
}

fn reopen(dir: &Path) -> Vault<FolderStore> {
    Vault::open(FolderStore::new(dir), "pw").unwrap().0
}

fn entry(dir: &Path) -> String {
    reopen(dir).read(&p(&["website.com"])).unwrap().to_string()
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
}

fn shift(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::SHIFT)
}

fn press(ui: &mut Ui, codes: &[KeyCode]) -> Option<Effect> {
    let mut effect = None;
    for code in codes {
        effect = ui.on_key(key(*code));
    }
    effect
}

/// Types characters; `\n` is Enter.
fn type_text(ui: &mut Ui, text: &str) -> Option<Effect> {
    let mut effect = None;
    for c in text.chars() {
        effect = ui.on_key(key(if c == '\n' {
            KeyCode::Enter
        } else {
            KeyCode::Char(c)
        }));
    }
    effect
}

/// Searches and opens the first match in the right panel.
fn open(ui: &mut Ui, search: &str) {
    ui.on_key(ctrl('f'));
    ui.query.clear();
    type_text(ui, search);
    type_text(ui, "\n");
    assert_eq!(ui.focus, Focus::Content);
}

/// Saves the value editor.
fn save(ui: &mut Ui) {
    ui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL));
}

fn labels(ui: &Ui) -> Vec<String> {
    ui.rows().into_iter().map(|r| r.label).collect()
}

fn selected(ui: &Ui) -> Vec<String> {
    ui.selected_row().unwrap().path
}

fn screen(ui: &Ui) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(72, 14)).unwrap();
    terminal.draw(|f| crate::view::render(ui, f)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn shows(ui: &Ui, text: &str) -> bool {
    screen(ui).iter().any(|l| l.contains(text))
}

/// The right border of the files panel (`0`) or the entry panel (`1`)
/// beside the 8 rows they show on the test screen.
fn border(ui: &Ui, panel: usize) -> String {
    let lines: Vec<Vec<char>> = screen(ui).iter().map(|l| l.chars().collect()).collect();
    let x = (0..lines[0].len())
        .filter(|&x| lines[0][x] == '┐')
        .nth(panel)
        .unwrap();
    (1..=8).map(|y| lines[y][x]).collect()
}

mod commands;
mod entry;
mod layout;
mod tree;
