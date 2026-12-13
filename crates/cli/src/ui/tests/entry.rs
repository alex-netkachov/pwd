//! The entry panel: the YAML tree, values, secrets, moving properties.

use super::*;

#[test]
fn the_entry_title_shows_the_mode() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "website");
    let top = &screen(&ui)[0];
    assert!(top.contains("┌ /website.com "), "{top:?}");
    assert!(top.ends_with("─ yml ┐"), "{top:?}");
}

#[test]
fn page_keys_move_through_a_long_entry_with_a_scrollbar() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "website");
    assert_eq!(border(&ui, 1), "│".repeat(8), "no scrollbar while all fits");

    // 22 lines: k08 is a multi-line value on lines 8 to 10
    let mut text = String::new();
    for i in 0..20 {
        if i == 8 {
            text.push_str("k08: |-\n  a\n  b\n");
        } else {
            text.push_str(&format!("k{i:02}: v\n"));
        }
    }
    ui.vault.write(&p(&["big"]), &text).unwrap();
    ui.reload();
    ui.on_key(ctrl('f'));
    press(&mut ui, &[KeyCode::Esc]);
    open(&mut ui, "big");
    assert!(border(&ui, 1).starts_with('█'), "{}", border(&ui, 1));

    // a page lands on a property, never inside a multi-line value
    press(&mut ui, &[KeyCode::Down, KeyCode::PageDown]);
    assert_eq!(ui.entry.line, 11, "past the lines of k08");
    press(&mut ui, &[KeyCode::PageDown, KeyCode::Up, KeyCode::PageUp]);
    assert_eq!(ui.entry.line, 8, "up to k08 itself");

    press(&mut ui, &[KeyCode::PageDown, KeyCode::PageDown]);
    assert_eq!(
        ui.context(),
        Some(Context::NewProperty),
        "stops at the row that adds"
    );
    assert!(border(&ui, 1).ends_with('█'), "{}", border(&ui, 1));
    press(&mut ui, &[KeyCode::PageUp]);
    assert_eq!(ui.entry.line, 14);
}

#[test]
fn the_entry_is_read_only_and_ctrl_c_copies() {
    let dir = tempfile::tempdir().unwrap();
    let clipboard = FakeClipboard::default();
    let mut ui = ui(dir.path(), clipboard.clone(), "");
    open(&mut ui, "site");
    assert!(shows(&ui, "password: ************"));
    assert!(!shows(&ui, "secret"));

    // typing changes nothing
    type_text(&mut ui, "x");
    press(&mut ui, &[KeyCode::Backspace]);
    assert!(ui.modal.is_none());
    assert_eq!(entry(dir.path()), "user: tom\npassword: secret\n");

    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(ctrl('c'));
    press(&mut ui, &[KeyCode::Up]);
    ui.on_key(ctrl('c'));
    assert_eq!(*clipboard.0.borrow(), ["secret", "tom"]);
    assert_eq!(ui.focus, Focus::Content, "Ctrl+C does not quit here");

    // Ctrl+R shows the selected secret, and only on a secret
    ui.on_key(ctrl('r'));
    assert!(!shows(&ui, "password: secret"));
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.context(), Some(Context::SecretValue));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "password: secret"));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "password: *****"), "{:#?}", screen(&ui));
}

#[test]
fn a_reveal_holds_only_for_its_own_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.vault
        .write(&p(&["other"]), "password: hunter2\n")
        .unwrap();
    ui.vault
        .write(&p(&["text"]), "notes\npassword: bbb222\nnot: yaml: here\n")
        .unwrap();
    ui.reload();
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "password: secret"));

    // back in the list, the entry and the next one's preview are masked
    press(&mut ui, &[KeyCode::Esc]);
    assert!(!shows(&ui, "password: secret"), "{:#?}", screen(&ui));
    open(&mut ui, "other");
    assert!(!shows(&ui, "hunter2"), "{:#?}", screen(&ui));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "hunter2"));

    // the same for text that is not YAML
    open(&mut ui, "text");
    assert!(!shows(&ui, "hunter2") && !shows(&ui, "bbb222"));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "bbb222"));
    press(&mut ui, &[KeyCode::Esc]);
    assert!(!shows(&ui, "bbb222"), "{:#?}", screen(&ui));
}

#[test]
fn what_is_under_a_secret_is_hidden_and_revealed_together() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    let text = "secrets:\n  aws: AKIA1\n  - item2\nnote: |-\n  pin: 4321\n  milk\n";
    ui.vault.write(&p(&["nested"]), text).unwrap();
    ui.reload();
    open(&mut ui, "nested");
    for leak in ["AKIA1", "item2", "4321"] {
        assert!(!shows(&ui, leak), "{leak}: {:#?}", screen(&ui));
    }
    assert!(shows(&ui, "milk"));
    // Ctrl+R on a nested row shows the whole secret it is in
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.context(), Some(Context::SecretValue));
    ui.on_key(ctrl('r'));
    assert!(
        shows(&ui, "AKIA1") && shows(&ui, "item2"),
        "{:#?}",
        screen(&ui)
    );
    assert!(!shows(&ui, "4321"));
    // a note with a secret in it reveals as one
    press(&mut ui, &[KeyCode::Down, KeyCode::Down]);
    assert_eq!(ui.entry.line, 3, "{:#?}", screen(&ui));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "4321"));
}

#[test]
fn ctrl_e_opens_the_value_editor_and_ctrl_enter_saves() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(ctrl('e'));
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
    assert!(shows(&ui, "Ctrl+Enter save"), "the editor is drawn");
    assert!(shows(&ui, "secret"), "the value is shown while editing");

    for _ in 0.."secret".len() {
        press(&mut ui, &[KeyCode::Backspace]);
    }
    type_text(&mut ui, "***");
    save(&mut ui);
    assert_eq!(ui.status.as_deref(), Some("Saved."));
    assert!(ui.modal.is_none());

    let text = entry(dir.path());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines[0], "user: tom");
    assert_eq!(fields::property_value(&lines, 1).len(), 15);
    assert!(text.ends_with('\n'));

    // only a value of just *** is generated: other text is kept
    ui.on_key(ctrl('e'));
    for _ in 0..20 {
        press(&mut ui, &[KeyCode::Backspace]);
    }
    type_text(&mut ui, "ab***cd");
    save(&mut ui);
    assert!(
        entry(dir.path()).contains("ab***cd"),
        "{}",
        entry(dir.path())
    );

    // Esc leaves the value as it was
    press(&mut ui, &[KeyCode::Up]);
    ui.on_key(ctrl('e'));
    type_text(&mut ui, "x");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(entry(dir.path()).starts_with("user: tom\n"));
}

#[test]
fn an_edit_never_overwrites_a_change_made_meanwhile() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(ctrl('e'));
    // the browser adds a line above while the editor is open
    let meanwhile = "url: x\nuser: tom\npassword: secret\n";
    ui.vault.write(&p(&["website.com"]), meanwhile).unwrap();
    type_text(&mut ui, "new");
    save(&mut ui);
    assert_eq!(entry(dir.path()), meanwhile, "nothing written over it");
    assert!(ui.status.as_deref().unwrap().contains("changed meanwhile"));
    assert!(
        matches!(ui.modal, Some(Modal::EditValue { .. })),
        "what was typed is kept"
    );
}

#[test]
fn values_can_span_several_lines() {
    let dir = tempfile::tempdir().unwrap();
    let clipboard = FakeClipboard::default();
    let mut ui = ui(dir.path(), clipboard.clone(), "");
    open(&mut ui, "site");
    // Enter inside the editor is a line break
    ui.on_key(ctrl('e'));
    press(&mut ui, &[KeyCode::Enter]);
    type_text(&mut ui, "second");
    save(&mut ui);
    assert_eq!(
        entry(dir.path()),
        "user: |-\n  tom\n  second\npassword: secret\n"
    );

    // the value lines are part of the property: ↓ goes to the next one
    ui.on_key(ctrl('c'));
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.entry.line, 3);
    press(&mut ui, &[KeyCode::Up]);
    assert_eq!(ui.entry.line, 0);
    assert_eq!(clipboard.0.borrow()[0], "tom\nsecond");
}

#[test]
fn the_selected_row_has_a_name_a_value_and_actions() {
    let dir = tempfile::tempdir().unwrap();
    let clipboard = FakeClipboard::default();
    let mut ui = ui(dir.path(), clipboard.clone(), "");
    open(&mut ui, "site");
    assert!(shows(&ui, "user: tom"), "{:#?}", screen(&ui));
    assert!(shows(&ui, " +  … │"), "{:#?}", screen(&ui));
    assert_eq!(ui.entry.selected_part(&entry(dir.path())), Some(Part::Name));

    // Enter on the name renames, on the value edits; Ctrl+C copies
    press(&mut ui, &[KeyCode::Enter]);
    assert!(matches!(ui.modal, Some(Modal::RenameProperty { .. })));
    press(&mut ui, &[KeyCode::Esc, KeyCode::Right, KeyCode::Enter]);
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
    press(&mut ui, &[KeyCode::Esc]);
    ui.on_key(ctrl('c'));
    assert_eq!(*clipboard.0.borrow(), ["tom"]);

    // + add puts a property right after this one and opens its value
    press(&mut ui, &[KeyCode::Right, KeyCode::Enter]);
    assert!(shows(&ui, "New property after user:"));
    type_text(&mut ui, "url\n");
    type_text(&mut ui, "x");
    save(&mut ui);
    assert_eq!(entry(dir.path()), "user: tom\nurl: x\npassword: secret\n");
    assert_eq!(ui.entry.line, 1);

    // … opens the other actions beside the row
    press(&mut ui, &[KeyCode::Right, KeyCode::Enter]);
    assert!(shows(&ui, "Move up"), "{:#?}", screen(&ui));
    assert!(shows(&ui, "Shift+↑"));
    press(&mut ui, &[KeyCode::Down, KeyCode::Enter]);
    assert_eq!(entry(dir.path()), "user: tom\npassword: secret\nurl: x\n");
    assert_eq!(ui.entry.line, 2, "the selection follows the move");

    // the last action deletes the property, once confirmed; the name of
    // the property before it is selected then
    press(&mut ui, &[KeyCode::Right, KeyCode::Right, KeyCode::Enter]);
    press(&mut ui, &[KeyCode::Down; 10]);
    assert!(shows(&ui, "Delete"));
    press(&mut ui, &[KeyCode::Enter]);
    type_text(&mut ui, "y");
    assert_eq!(entry(dir.path()), "user: tom\npassword: secret\n");
    assert_eq!(ui.status.as_deref(), Some("Deleted url."));
    assert_eq!(ui.entry.line, 1);
    assert_eq!(ui.entry.selected_part(&entry(dir.path())), Some(Part::Name));
}

#[test]
fn help_is_a_table_that_esc_closes() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "/help\n");
    assert!(shows(&ui, "Esc close"), "{:#?}", screen(&ui));
    assert!(shows(&ui, "Everywhere"));
    assert!(
        screen(&ui)
            .iter()
            .any(|l| l.contains("│  Ctrl+F  ") && l.contains("  search all folders")),
        "keys, then what they do: {:#?}",
        screen(&ui)
    );
    press(
        &mut ui,
        &[KeyCode::PageDown, KeyCode::PageDown, KeyCode::PageDown],
    );
    assert!(!shows(&ui, "Everywhere"), "it scrolls");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(!ui.help);
    assert!(!shows(&ui, "Esc close"));
}

#[test]
fn nested_properties_open_and_close_like_a_tree() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    let text = "server:\n  host: x\n  ports:\n    - 80\n    - 443\nnote: |-\n  one\n  two\n";
    ui.vault.write(&p(&["nested"]), text).unwrap();
    ui.reload();
    open(&mut ui, "nested");
    assert!(shows(&ui, "▾ server:"), "{:#?}", screen(&ui));
    assert!(shows(&ui, "  ▾ ports:"));
    assert!(shows(&ui, "      - 443"));

    // ← on the name closes, Enter on the name opens and closes
    press(&mut ui, &[KeyCode::Left]);
    assert!(shows(&ui, "▸ server:"));
    assert!(!shows(&ui, "host"));
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.entry.line, 5, "↓ skips what is closed");
    press(&mut ui, &[KeyCode::Up, KeyCode::Enter, KeyCode::Down]);
    assert_eq!(ui.entry.line, 1);

    // ← on a child's first part goes to its parent
    press(&mut ui, &[KeyCode::Down, KeyCode::Enter]);
    assert!(shows(&ui, "▸ ports:") && !shows(&ui, "443"));
    press(&mut ui, &[KeyCode::Enter]);
    assert!(shows(&ui, "443"));
    press(&mut ui, &[KeyCode::Down, KeyCode::Left]);
    assert_eq!(ui.entry.line, 2);

    // a property holding others has no value of its own to edit
    assert_eq!(ui.context(), Some(Context::Nested));
    ui.on_key(ctrl('e'));
    assert!(ui.modal.is_none());

    // a multi-line value closes too, and opens in the editor
    press(&mut ui, &[KeyCode::PageDown, KeyCode::Up]);
    assert_eq!(ui.entry.line, 5);
    press(&mut ui, &[KeyCode::Left]);
    assert!(shows(&ui, "▸ note: |-") && !shows(&ui, "two"));
    ui.on_key(ctrl('e'));
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
}

#[test]
fn f2_renames_the_property() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::F(2)]);
    assert!(shows(&ui, "Rename user to: user"));
    ui.on_key(ctrl('u'));
    type_text(&mut ui, "login\n");
    assert_eq!(entry(dir.path()), "login: tom\npassword: secret\n");

    press(&mut ui, &[KeyCode::F(2), KeyCode::Esc]);
    assert_eq!(entry(dir.path()), "login: tom\npassword: secret\n");
}

#[test]
fn ctrl_e_on_the_last_row_adds_a_property_and_edits_its_value() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down, KeyCode::Down]);
    assert_eq!(ui.entry.line, 2, "the row after the last property");
    assert!(shows(&ui, "+ new property"));

    type_text(&mut ui, "url");
    assert!(ui.modal.is_none(), "typing does not add");
    ui.on_key(ctrl('e'));
    type_text(&mut ui, "url");
    assert!(matches!(ui.modal, Some(Modal::NewProperty { .. })));
    assert!(shows(&ui, "url:"));
    press(&mut ui, &[KeyCode::Enter]);
    assert_eq!(entry(dir.path()), "user: tom\npassword: secret\nurl:\n");
    assert_eq!(ui.entry.line, 2);

    // its value is being edited straight away
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
    type_text(&mut ui, "https://x.com");
    save(&mut ui);
    assert_eq!(
        entry(dir.path()),
        "user: tom\npassword: secret\nurl: https://x.com\n"
    );

    // Esc cancels a new name
    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(ctrl('e'));
    type_text(&mut ui, "note");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(!entry(dir.path()).contains("note"));
}

#[test]
fn shift_arrows_move_and_nest_the_selected_property() {
    let nested = |ui: &Ui| ui.vault.read_text(&p(&["nested"])).unwrap().to_string();
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);

    ui.on_key(shift(KeyCode::Up));
    assert_eq!(entry(dir.path()), "password: secret\nuser: tom\n");
    assert_eq!(ui.entry.line, 0, "the selection follows the property");

    // a property with a value of its own holds nothing
    press(&mut ui, &[KeyCode::Down]);
    ui.on_key(shift(KeyCode::Right));
    assert_eq!(entry(dir.path()), "password: secret\nuser: tom\n");
    ui.on_key(shift(KeyCode::Down));
    assert_eq!(
        entry(dir.path()),
        "password: secret\nuser: tom\n",
        "the last"
    );

    // nodes move with their children past siblings, in and out of parents
    let text = "site:\n  url: x\nmail:\n  user: a\n  smtp:\n    port: 25\nnote: n\n";
    ui.vault.write(&p(&["nested"]), text).unwrap();
    ui.reload();
    open(&mut ui, "nested");
    press(
        &mut ui,
        &[KeyCode::Down, KeyCode::Down, KeyCode::Down, KeyCode::Down],
    );
    assert_eq!(ui.entry.line, 4, "smtp");
    ui.on_key(shift(KeyCode::Up));
    assert_eq!(
        nested(&ui),
        "site:\n  url: x\nmail:\n  smtp:\n    port: 25\n  user: a\nnote: n\n"
    );
    ui.on_key(shift(KeyCode::Up));
    assert_eq!(ui.entry.line, 3, "the first under mail");
    ui.on_key(shift(KeyCode::Left));
    assert_eq!(
        nested(&ui),
        "site:\n  url: x\nmail:\n  user: a\nsmtp:\n  port: 25\nnote: n\n"
    );
    assert_eq!(ui.entry.line, 4, "the selection follows smtp");
    ui.on_key(shift(KeyCode::Up));
    ui.on_key(shift(KeyCode::Right));
    assert_eq!(
        nested(&ui),
        "site:\n  url: x\n  smtp:\n    port: 25\nmail:\n  user: a\nnote: n\n"
    );
    // on the row that adds, Shift+arrows do nothing
    let before = nested(&ui);
    press(&mut ui, &[KeyCode::Down; 10]);
    assert_eq!(ui.context(), Some(Context::NewProperty));
    ui.on_key(shift(KeyCode::Up));
    assert_eq!(nested(&ui), before);
}
