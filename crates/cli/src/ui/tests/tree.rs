//! The file tree.

use super::*;

#[test]
fn typing_in_the_tree_jumps_and_shows_a_hint() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    type_text(&mut ui, "wi");
    assert_eq!(selected(&ui), p(&["wiki"]));
    assert_eq!(ui.files.typeahead, "wi");
    assert!(shows(&ui, " wi"));

    press(&mut ui, &[KeyCode::Backspace]);
    assert_eq!(selected(&ui), p(&["work"]), "back to the first w");

    // Esc and Enter end the typing and keep the selection
    press(&mut ui, &[KeyCode::Esc]);
    assert_eq!(ui.files.typeahead, "");
    type_text(&mut ui, "web");
    press(&mut ui, &[KeyCode::Enter]);
    assert_eq!((ui.files.typeahead.as_str(), ui.focus), ("", Focus::List));
    assert_eq!(selected(&ui), p(&["website.com"]));

    // an arrow ends the typing and moves
    type_text(&mut ui, "wo");
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.files.typeahead, "");
    assert_eq!(selected(&ui), p(&["website.com"]));
}

#[test]
fn right_expands_folders_and_enter_opens_entries() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    press(&mut ui, &[KeyCode::Right]);
    assert_eq!(
        labels(&ui),
        ["work", "mail", "webmail", "website.com", "wiki"]
    );
    press(&mut ui, &[KeyCode::Right]);
    assert_eq!(selected(&ui), p(&["work", "mail"]));
    press(&mut ui, &[KeyCode::Right]);
    assert_eq!(ui.focus, Focus::List, "→ does not leave the list");
    press(&mut ui, &[KeyCode::Enter]);
    assert_eq!(ui.focus, Focus::Content);
    press(&mut ui, &[KeyCode::Left]);
    assert_eq!(ui.focus, Focus::Content, "← does not leave the entry");
    press(&mut ui, &[KeyCode::Esc, KeyCode::Left]);
    assert_eq!(selected(&ui), p(&["work"]), "left goes to the parent");
    press(&mut ui, &[KeyCode::Left]);
    assert_eq!(
        labels(&ui),
        ["work", "website.com", "wiki"],
        "left collapses"
    );
}

#[test]
fn page_keys_move_through_a_long_list_with_a_scrollbar() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    assert_eq!(border(&ui, 0), "│".repeat(8), "no scrollbar while all fits");

    for i in 0..20 {
        ui.vault
            .write(&p(&[&format!("e{i:02}")]), "x: 1\n")
            .unwrap();
    }
    ui.reload();
    assert_eq!(ui.rows().len(), 23);
    assert!(border(&ui, 0).starts_with('█'), "{}", border(&ui, 0));

    // a page is the 8 rows shown
    press(&mut ui, &[KeyCode::PageDown]);
    assert_eq!(ui.tree().selected, 8);
    press(&mut ui, &[KeyCode::PageDown, KeyCode::PageDown]);
    assert_eq!(ui.tree().selected, 22, "stops at the last row");
    assert!(border(&ui, 0).ends_with('█'), "{}", border(&ui, 0));
    assert!(shows(&ui, "e19"));

    press(&mut ui, &[KeyCode::PageUp]);
    assert_eq!(ui.tree().selected, 14);
    press(&mut ui, &[KeyCode::PageUp, KeyCode::PageUp]);
    assert_eq!(ui.tree().selected, 0);
    assert!(border(&ui, 0).starts_with('█'));
}
