//! The layout, the bar, focus and search.

use super::*;

#[test]
fn starts_in_the_file_tree_with_folders_first_and_dotted_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let ui = ui(dir.path(), FakeClipboard::default(), "");
    assert_eq!((ui.view, ui.focus), (View::Files, Focus::List));
    assert_eq!(labels(&ui), ["work", "website.com", "wiki"]);
    assert_eq!(selected(&ui), p(&["work"]));
}

#[test]
fn layout_has_an_activity_bar_and_the_prompt_between_separators() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    let lines = screen(&ui);
    assert!(lines[1].starts_with(" ≡ "), "{lines:#?}");
    assert!(lines[3].starts_with(" ⌕ "));
    assert!(lines[0].contains(" files "));

    let n = lines.len();
    assert!(lines[n - 4].starts_with("────"));
    assert!(lines[n - 2].starts_with("────"));
    assert!(lines[n - 1].contains("Ctrl+F search"));

    type_text(&mut ui, "/he");
    assert_eq!(screen(&ui)[n - 3], "> /he");
}

#[test]
fn tab_moves_between_the_bar_the_list_and_the_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    let back_tab = || KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);

    // a folder is selected: the entry is skipped
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Bar);
    assert!(screen(&ui).last().unwrap().contains("↓ search"));
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::List);

    // an entry is selected: list → entry → bar → list, and back
    press(&mut ui, &[KeyCode::Down]);
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Content);
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Bar);
    ui.on_key(back_tab());
    assert_eq!(ui.focus, Focus::Content);
    ui.on_key(back_tab());
    assert_eq!(
        (ui.focus, selected(&ui)),
        (Focus::List, p(&["website.com"]))
    );
    ui.on_key(back_tab());
    assert_eq!(ui.focus, Focus::Bar);

    // in the bar ↑↓ switch the views; Tab enters the search at its box
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!((ui.focus, ui.view), (Focus::Bar, View::Search));
    assert!(shows(&ui, "search all folders"));
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Search);
    type_text(&mut ui, "wiki");
    press(&mut ui, &[KeyCode::Tab]);
    assert_eq!(ui.focus, Focus::Content);
    ui.on_key(back_tab());
    assert_eq!(ui.focus, Focus::List, "back to the matches");

    ui.on_key(back_tab());
    press(&mut ui, &[KeyCode::Up, KeyCode::Enter]);
    assert_eq!((ui.view, ui.focus), (View::Files, Focus::List));
}

#[test]
fn ctrl_f_searches_all_folders_and_the_bar_returns_to_the_files() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.on_key(ctrl('f'));
    assert_eq!((ui.view, ui.focus), (View::Search, Focus::Search));
    assert!(labels(&ui).is_empty(), "nothing until something is typed");

    type_text(&mut ui, "web");
    assert_eq!(labels(&ui), ["website.com", "work/webmail"]);
    assert!(shows(&ui, "search · 2 matches"));
    type_text(&mut ui, "m");
    assert_eq!(labels(&ui), ["work/webmail"]);

    // Ctrl+E no longer shows the files: the bar does
    ui.on_key(ctrl('e'));
    assert_eq!((ui.view, ui.focus), (View::Search, Focus::Search));
    ui.on_key(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT));
    press(&mut ui, &[KeyCode::Up, KeyCode::Enter]);
    assert_eq!((ui.view, ui.focus), (View::Files, Focus::List));
    assert_eq!(labels(&ui), ["work", "website.com", "wiki"]);

    // the search is kept
    ui.on_key(ctrl('f'));
    assert_eq!(ui.query.text(), "webm");
    press(&mut ui, &[KeyCode::Esc]);
    assert!(labels(&ui).is_empty());
}

#[test]
fn down_moves_from_the_search_into_the_matches_and_up_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.on_key(ctrl('f'));
    type_text(&mut ui, "w");
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!((ui.focus, ui.tree().selected), (Focus::List, 0));
    press(&mut ui, &[KeyCode::Down]);
    assert_eq!(ui.tree().selected, 1);
    press(&mut ui, &[KeyCode::Up, KeyCode::Up]);
    assert_eq!(ui.focus, Focus::Search);

    // typing in the matches refines the search
    press(&mut ui, &[KeyCode::Down]);
    type_text(&mut ui, "i");
    assert_eq!((ui.focus, ui.query.text()), (Focus::Search, "wi"));
}

#[test]
fn the_search_box_edits_at_the_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = ui(dir.path(), FakeClipboard::default(), "");
    ui.on_key(ctrl('f'));
    type_text(&mut ui, "ebsite");
    press(&mut ui, &[KeyCode::Home]);
    type_text(&mut ui, "w");
    assert_eq!(ui.query.text(), "website");
    assert_eq!(labels(&ui), ["website.com"]);
}
