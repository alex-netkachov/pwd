//! The `/` commands, locking and entries that are not YAML.

use super::*;

#[test]
fn add_creates_the_entry_and_goes_into_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    // with "work" selected, the entry goes into that folder
    type_text(&mut ui, "/add bank\n");
    assert_eq!(selected(&ui), p(&["work", "bank"]));
    assert_eq!(ui.focus, Focus::Content);
    assert!(matches!(ui.modal, Some(Modal::NewProperty { .. })));

    // the first property's name, then its value in the editor
    type_text(&mut ui, "user\n");
    assert!(matches!(ui.modal, Some(Modal::EditValue { .. })));
    type_text(&mut ui, "me");
    save(&mut ui);
    assert_eq!(
        reopen(dir.path())
            .read(&p(&["work", "bank"]))
            .unwrap()
            .as_str(),
        "user: me\n"
    );
}

#[test]
fn escape_drops_a_new_entry_left_empty() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "/add /draft\n");
    assert_eq!(
        reopen(dir.path()).kind(&p(&["draft"])).unwrap(),
        Some(EntryKind::File)
    );
    press(&mut ui, &[KeyCode::Esc]);
    assert!(ui.modal.is_none());
    assert_eq!(reopen(dir.path()).kind(&p(&["draft"])).unwrap(), None);
    assert_eq!(ui.status.as_deref(), Some("Cancelled; nothing was saved."));
}

#[test]
fn renames_and_deletes_the_selected_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.on_key(ctrl('f'));
    type_text(&mut ui, "site");
    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, "/rename work\n");
    assert_eq!(
        ui.view,
        View::Files,
        "the renamed entry is shown in the tree"
    );
    assert_eq!(selected(&ui), p(&["work", "website.com"]));

    press(&mut ui, &[KeyCode::Delete]);
    type_text(&mut ui, "n");
    assert!(reopen(dir.path())
        .kind(&p(&["work", "website.com"]))
        .unwrap()
        .is_some());
    press(&mut ui, &[KeyCode::Delete]);
    type_text(&mut ui, "y");
    assert_eq!(
        reopen(dir.path())
            .kind(&p(&["work", "website.com"]))
            .unwrap(),
        None
    );
}

#[test]
fn edit_saves_after_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(
        dir.path(),
        FakeClipboard::default(),
        "user: tom\npassword: new\n",
    );
    ui.on_key(ctrl('f'));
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
    assert_eq!(entry(dir.path()), "user: tom\npassword: new\n");
}

#[test]
fn locks_hides_everything_and_unlocks_with_the_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    open(&mut ui, "site");
    ui.on_key(ctrl('c'));
    ui.on_key(ctrl('l'));
    assert!(ui.is_locked());
    assert!(!shows(&ui, "website") && !shows(&ui, "tom"));
    assert!(!shows(&ui, "Copied"), "no message from before the lock");

    // the key and the decrypted names are gone, not only hidden
    assert!(ui.vault.is_locked());
    assert!(ui.vault.read(&p(&["website.com"])).is_err());
    assert!(ui.rows().is_empty());
    assert!(ui.selection.is_none());

    type_text(&mut ui, "nope\n");
    assert_eq!(ui.status.as_deref(), Some("Wrong password."));
    assert!(ui.is_locked());
    type_text(&mut ui, "pw\n");
    assert!(!ui.is_locked());
    assert!(!ui.rows().is_empty());
}

#[test]
fn quit_command_and_shortcut() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    assert_eq!(type_text(&mut ui, "/quit\n"), Some(Effect::Quit));
    assert_eq!(ui.on_key(ctrl('q')), Some(Effect::Quit));
}

#[test]
fn search_looks_inside_entries_but_not_at_secret_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.on_key(ctrl('f'));
    type_text(&mut ui, "t@work");
    assert_eq!(labels(&ui), ["work/mail"], "a property value");
    press(&mut ui, &[KeyCode::Esc]);
    type_text(&mut ui, "url");
    assert_eq!(labels(&ui), ["wiki"], "a property name");
    press(&mut ui, &[KeyCode::Esc]);
    type_text(&mut ui, "secret");
    assert!(labels(&ui).is_empty(), "never a password");

    // a changed value is found right away
    press(&mut ui, &[KeyCode::Esc]);
    type_text(&mut ui, "wiki\n");
    ui.on_key(ctrl('e'));
    ui.on_key(ctrl('u'));
    type_text(&mut ui, "https://example.org");
    save(&mut ui);
    ui.on_key(ctrl('f'));
    press(&mut ui, &[KeyCode::Esc]);
    type_text(&mut ui, "example.org");
    assert_eq!(labels(&ui), ["wiki"]);
}

#[test]
fn binary_entries_can_only_be_exported() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    let photo: &[u8] = &[0x89, b'P', 0, 1];
    reopen(dir.path())
        .write_bytes(&p(&["photo.png"]), photo)
        .unwrap();
    ui.changes.bump();
    ui.on_tick();

    ui.on_key(ctrl('f'));
    type_text(&mut ui, "photo\n");
    assert_eq!(ui.focus, Focus::Search, "a binary entry does not open");
    assert!(ui.status.as_deref().unwrap().contains("/export"));
    assert!(shows(&ui, "Binary file, 4 bytes."));
    assert!(screen(&ui)[0].ends_with(" bin ┐"), "{:?}", screen(&ui)[0]);

    // never into the vault folder, which git may sync
    let inside = dir.path().join("exported.png");
    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, &format!("/export {}\n", inside.display()));
    assert!(ui
        .status
        .as_deref()
        .unwrap()
        .contains("inside the vault folder"));
    assert!(!inside.exists());

    let elsewhere = tempfile::tempdir().unwrap();
    let out = elsewhere.path().join("exported.png");
    type_text(&mut ui, &format!("/export {}\n", out.display()));
    assert_eq!(std::fs::read(&out).unwrap(), photo);
    assert!(ui
        .status
        .as_deref()
        .unwrap()
        .starts_with("Exported /photo.png"));

    type_text(&mut ui, &format!("/export {}\n", out.display()));
    assert!(ui.status.as_deref().unwrap().contains("already exists"));
}

#[test]
fn text_entries_that_are_not_yaml_are_shown_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    reopen(dir.path())
        .write_bytes(
            &p(&["notes"]),
            b"My Password: hunter2\r\nremember the milk\r\n",
        )
        .unwrap();
    reopen(dir.path())
        .write_bytes(&p(&["old"]), b"caf\xe9 \x80 5")
        .unwrap();
    ui.changes.bump();
    ui.on_tick();

    ui.on_key(ctrl('f'));
    type_text(&mut ui, "notes\n");
    assert_eq!(ui.focus, Focus::Content, "a text entry opens, read-only");
    assert!(shows(&ui, "Not a YAML entry: line 2:"));
    assert!(shows(&ui, "remember the milk"));
    assert!(
        shows(&ui, "My Password: ************"),
        "secrets stay hidden"
    );
    assert!(!shows(&ui, "hunter2"));
    ui.on_key(ctrl('r'));
    assert!(shows(&ui, "My Password: hunter2"));
    ui.on_key(ctrl('r'));
    assert!(screen(&ui)[0].ends_with(" txt ┐"), "{:?}", screen(&ui)[0]);

    // read-only: typing changes nothing, the cursor moves
    type_text(&mut ui, "x\n");
    press(&mut ui, &[KeyCode::Down, KeyCode::End]);
    let notes = || {
        reopen(dir.path())
            .read_bytes(&p(&["notes"]))
            .unwrap()
            .to_vec()
    };
    assert_eq!(
        notes(),
        b"My Password: hunter2\r\nremember the milk\r\n".to_vec()
    );

    // Ctrl+E edits the real text; saving keeps the line endings
    ui.on_key(ctrl('e'));
    assert!(
        shows(&ui, "My Password: hunter2"),
        "editing shows the real text"
    );
    assert!(screen(&ui)[0].contains("txt · editing"));
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Content, "Tab does not leave unsaved text");
    type_text(&mut ui, "!");
    ui.on_key(ctrl('s'));
    assert_eq!(ui.status.as_deref(), Some("Saved."));
    assert_eq!(
        notes(),
        b"My Password: hunter2\r\nremember the milk!\r\n".to_vec()
    );
    assert!(shows(&ui, "My Password: ************"), "read-only again");

    // Esc cancels an edit
    ui.on_key(ctrl('e'));
    type_text(&mut ui, "zzz");
    press(&mut ui, &[KeyCode::Esc]);
    assert_eq!(
        notes(),
        b"My Password: hunter2\r\nremember the milk!\r\n".to_vec()
    );
    assert!(!screen(&ui)[0].contains("editing"));

    press(&mut ui, &[KeyCode::Esc]);
    ui.on_key(ctrl('f'));
    press(&mut ui, &[KeyCode::Esc]);
    type_text(&mut ui, "old\n");
    assert!(shows(&ui, "Not a YAML entry: the text is not"));
    assert!(shows(&ui, "café € 5"));
}
