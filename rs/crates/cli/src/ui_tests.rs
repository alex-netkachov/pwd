use super::*;
use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::rc::Rc;

use ratatui::backend::TestBackend;
use ratatui::Terminal;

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
        Zeroizing::new("pw".to_owned()),
        Box::new(clipboard),
        Box::new(FakeEditor(edited)),
        Some("fake".to_owned()),
        Duration::from_secs(300),
    )
}

fn reopen(dir: &Path) -> Vault<FolderStore> {
    Vault::open(FolderStore::new(dir), "pw").unwrap().0
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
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

fn labels(ui: &Ui) -> Vec<String> {
    ui.rows().into_iter().map(|r| r.label).collect()
}

fn selected(ui: &Ui) -> Vec<String> {
    ui.selected_row().unwrap().path
}

fn screen(ui: &Ui) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(70, 14)).unwrap();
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

#[test]
fn starts_in_the_filter_with_folders_first_and_dotted_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let ui = ui(dir.path(), FakeClipboard::default(), "");
    assert_eq!(ui.focus, Focus::Filter);
    assert_eq!(labels(&ui), ["work", "website.com", "wiki"]);
}

#[test]
fn filter_is_instant_and_spans_folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "web");
    assert_eq!(labels(&ui), ["website.com", "work/webmail"]);
    let lines = screen(&ui);
    assert!(
        lines[1].contains("web"),
        "filter is the top line: {lines:#?}"
    );
    type_text(&mut ui, "m");
    assert_eq!(labels(&ui), ["work/webmail"]);
    press(&mut ui, &[KeyCode::Esc]);
    assert_eq!(labels(&ui), ["work", "website.com", "wiki"]);
}

#[test]
fn down_moves_from_the_filter_into_the_list_and_up_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!((ui.focus, ui.selected), (Focus::List, 0));
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.selected, 1);
    press(&mut ui, &[KeyCode::Up, KeyCode::Up]);
    assert_eq!(ui.focus, Focus::Filter);
}

#[test]
fn typing_in_the_list_jumps_and_shows_a_hint() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, "wi");
    assert_eq!(selected(&ui), p(&["wiki"]));
    assert_eq!(ui.typeahead, "wi");
    assert!(screen(&ui)
        .iter()
        .any(|l| l.contains(" wi ") || l.ends_with(" wi")));

    press(&mut ui, &[KeyCode::Backspace]);
    assert_eq!(selected(&ui), p(&["work"]), "back to the first w");

    // Esc and Enter end the typing and keep the selection
    press(&mut ui, &[KeyCode::Esc]);
    assert_eq!((ui.typeahead.as_str(), ui.focus), ("", Focus::List));
    type_text(&mut ui, "web");
    press(&mut ui, &[KeyCode::Enter]);
    assert_eq!((ui.typeahead.as_str(), ui.focus), ("", Focus::List));
    assert_eq!(selected(&ui), p(&["website.com"]));

    // an arrow ends the typing and moves
    type_text(&mut ui, "wo");
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.typeahead, "");
    assert_eq!(selected(&ui), p(&["website.com"]));
}

#[test]
fn right_expands_folders_and_enters_entries() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    press(&mut ui, &[KeyCode::Down, KeyCode::Right]);
    assert_eq!(
        labels(&ui),
        ["work", "mail", "webmail", "website.com", "wiki"]
    );
    press(&mut ui, &[KeyCode::Right]);
    assert_eq!(selected(&ui), p(&["work", "mail"]));
    press(&mut ui, &[KeyCode::Right]);
    assert_eq!(ui.focus, Focus::Content);
    press(&mut ui, &[KeyCode::Left, KeyCode::Left]);
    assert_eq!(selected(&ui), p(&["work"]), "left goes to the parent");
    press(&mut ui, &[KeyCode::Left]);
    assert_eq!(
        labels(&ui),
        ["work", "website.com", "wiki"],
        "left collapses"
    );
}

#[test]
fn enter_on_a_property_name_copies_its_value() {
    let dir = tempfile::tempdir().unwrap();
    let clipboard = FakeClipboard::default();
    let mut ui = ui(dir.path(), clipboard.clone(), "");
    type_text(&mut ui, "site\n");
    assert_eq!((ui.focus, ui.column), (Focus::Content, Column::Name));
    assert!(shows(&ui, "password: ************"));
    assert!(!shows(&ui, "secret"));

    press(&mut ui, &[KeyCode::Down, KeyCode::Enter]);
    press(&mut ui, &[KeyCode::Up, KeyCode::Enter]);
    assert_eq!(*clipboard.0.borrow(), ["secret", "tom"]);

    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "password: secret"));
}

fn save(ui: &mut Ui) {
    ui.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::CONTROL));
}

#[test]
fn enter_on_a_value_opens_the_editor_and_ctrl_enter_saves() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site\n");
    press(&mut ui, &[KeyCode::Down, KeyCode::Right, KeyCode::Enter]);
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
    assert!(shows(&ui, "Ctrl+Enter save"), "the editor overlay is drawn");
    assert!(shows(&ui, "secret"), "the value is shown while editing");

    for _ in 0.."secret".len() {
        press(&mut ui, &[KeyCode::Backspace]);
    }
    type_text(&mut ui, "***");
    save(&mut ui);
    assert_eq!(ui.status.as_deref(), Some("Saved."));
    assert!(ui.modal.is_none());

    let text = entry(dir.path());
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("user: tom"));
    let password = fields::property_value(&text.lines().collect::<Vec<_>>(), 1);
    assert_eq!(password.len(), 15);
    assert!(lines.next().is_some() && text.ends_with('\n'));

    // Esc leaves the value as it was
    press(&mut ui, &[KeyCode::Up, KeyCode::Enter]);
    type_text(&mut ui, "x");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(entry(dir.path()).starts_with("user: tom\n"));
}

#[test]
fn values_can_span_several_lines() {
    let dir = tempfile::tempdir().unwrap();
    let clipboard = FakeClipboard::default();
    let mut ui = ui(dir.path(), clipboard.clone(), "");
    type_text(&mut ui, "site\n");
    // Enter inside the editor is a line break
    press(&mut ui, &[KeyCode::Right, KeyCode::Enter, KeyCode::Enter]);
    type_text(&mut ui, "second");
    save(&mut ui);
    assert_eq!(
        entry(dir.path()),
        "user: |-\n  tom\n  second\npassword: secret\n"
    );

    // the value lines are part of the property: ↓ goes to the next one
    press(&mut ui, &[KeyCode::Left, KeyCode::Enter, KeyCode::Down]);
    assert_eq!(ui.line, 3);
    press(&mut ui, &[KeyCode::Up]);
    assert_eq!(ui.line, 0);
    assert_eq!(clipboard.0.borrow()[0], "tom\nsecond");
}

#[test]
fn f2_renames_the_property() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site\n");
    press(&mut ui, &[KeyCode::F(2)]);
    assert!(shows(&ui, "Rename user to: user"));
    for _ in 0.."user".len() {
        press(&mut ui, &[KeyCode::Backspace]);
    }
    type_text(&mut ui, "login\n");
    assert_eq!(entry(dir.path()), "login: tom\npassword: secret\n");

    press(&mut ui, &[KeyCode::F(2)]);
    press(&mut ui, &[KeyCode::Esc]);
    assert_eq!(entry(dir.path()), "login: tom\npassword: secret\n");
}

#[test]
fn layout_has_prompt_and_status_between_separators() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "web");
    let lines = screen(&ui);
    let n = lines.len();
    assert!(lines[n - 4].starts_with("────"));
    assert!(lines[n - 2].starts_with("────"));
    assert!(lines[n - 1].contains("2 matches"), "{lines:#?}");

    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, "/he");
    assert_eq!(screen(&ui)[n - 3], "> /he");
}

#[test]
fn adds_an_entry_line_by_line() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "/add bank\nuser: me\npassword: ***\n\n");
    assert_eq!(ui.status.as_deref(), Some("Saved /bank."));
    assert_eq!(selected(&ui), p(&["bank"]));

    let text = reopen(dir.path()).read(&p(&["bank"])).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("user: me"));
    assert_eq!(
        fields::property_value(&[lines.next().unwrap()], 0).len(),
        15
    );
}

#[test]
fn escape_cancels_a_new_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "/add draft\nuser: me\n");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(ui.modal.is_none());
    assert_eq!(reopen(dir.path()).kind(&p(&["draft"])).unwrap(), None);
}

#[test]
fn renames_and_deletes_the_selected_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, "/rename work\n");
    assert_eq!(selected(&ui), p(&["work", "website.com"]));

    press(&mut ui, &[KeyCode::Delete]);
    type_text(&mut ui, "n");
    let vault = reopen(dir.path());
    assert!(vault.kind(&p(&["work", "website.com"])).unwrap().is_some());
    press(&mut ui, &[KeyCode::Delete]);
    type_text(&mut ui, "y");
    let vault = reopen(dir.path());
    assert_eq!(vault.kind(&p(&["work", "website.com"])).unwrap(), None);
}

#[test]
fn edit_saves_after_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(
        dir.path(),
        FakeClipboard::default(),
        "user: tom\npassword: new\n",
    );
    type_text(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    let effect = type_text(&mut ui, "/edit\n");
    assert_eq!(
        effect,
        Some(Effect::Edit {
            program: "fake".into()
        })
    );
    ui.edit("fake");
    press(&mut ui, &[KeyCode::Enter]);
    let text = reopen(dir.path()).read(&p(&["website.com"])).unwrap();
    assert_eq!(text.as_str(), "user: tom\npassword: new\n");
}

#[test]
fn locks_hides_everything_and_unlocks_with_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site\n");
    ui.on_key(ctrl('l'));
    assert!(ui.is_locked());
    assert!(!shows(&ui, "website") && !shows(&ui, "tom"));

    type_text(&mut ui, "nope\n");
    assert_eq!(ui.status.as_deref(), Some("Wrong password."));
    assert!(ui.is_locked());
    type_text(&mut ui, "pw\n");
    assert!(!ui.is_locked());
}

#[test]
fn quit_command_and_shortcut() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    assert_eq!(type_text(&mut ui, "/quit\n"), Some(Effect::Quit));
    assert_eq!(ui.on_key(ctrl('q')), Some(Effect::Quit));
}

fn shift(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::SHIFT)
}

fn entry(dir: &Path) -> String {
    reopen(dir).read(&p(&["website.com"])).unwrap().to_string()
}

#[test]
fn the_last_row_adds_a_property_with_an_empty_value() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site\n");
    press(&mut ui, &[KeyCode::Down, KeyCode::Down]);
    assert_eq!(ui.line, 2, "the row after the last property");
    assert!(shows(&ui, "+ new property"));

    type_text(&mut ui, "url");
    assert!(matches!(ui.modal, Some(Modal::NewProperty { .. })));
    assert!(shows(&ui, "url:"));
    press(&mut ui, &[KeyCode::Enter]);
    assert_eq!(entry(dir.path()), "user: tom\npassword: secret\nurl:\n");
    assert_eq!((ui.line, ui.column), (2, Column::Value));

    // Enter then edits the empty value
    type_text(&mut ui, "\nhttps://x.com");
    save(&mut ui);
    assert_eq!(
        entry(dir.path()),
        "user: tom\npassword: secret\nurl: https://x.com\n"
    );

    // Esc cancels a new name
    press(&mut ui, &[KeyCode::Left, KeyCode::Down]);
    type_text(&mut ui, "note");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(!entry(dir.path()).contains("note"));
}

#[test]
fn shift_arrows_move_and_nest_the_selected_property() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "site\n");
    press(&mut ui, &[KeyCode::Down]);

    ui.on_key(shift(KeyCode::Up));
    assert_eq!(entry(dir.path()), "password: secret\nuser: tom\n");
    assert_eq!(ui.line, 0, "the selection follows the property");

    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(shift(KeyCode::Right));
    assert_eq!(entry(dir.path()), "password: secret\n  user: tom\n");
    ui.on_key(shift(KeyCode::Left));
    ui.on_key(shift(KeyCode::Left));
    assert_eq!(entry(dir.path()), "password: secret\nuser: tom\n");

    // only on the name: on the value, shift+arrows do nothing special
    press(&mut ui, &[KeyCode::Right]);
    ui.on_key(shift(KeyCode::Up));
    assert_eq!(entry(dir.path()), "password: secret\nuser: tom\n");
}
