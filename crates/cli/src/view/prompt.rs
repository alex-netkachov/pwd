//! The prompt line and the status line under it.

use super::*;

pub(super) fn render_prompt(ui: &Ui, frame: &mut Frame, area: Rect) {
    // the text, and where the cursor goes when it is shown
    let with_input = |prefix: String, input: &LineInput| {
        let cursor = prefix.width() + input.cursor_width();
        (format!("{prefix}{}", input.text()), Some(cursor))
    };
    let (text, cursor) = match &ui.modal {
        Some(Modal::Unlock { input }) => {
            let prefix = "Password: ";
            let masked = "*".repeat(input.text().chars().count());
            let cursor = prefix.len() + width_before(&masked, input.cursor());
            (format!("{prefix}{masked}"), Some(cursor))
        }
        Some(Modal::Confirm {
            question, default, ..
        }) => {
            let choices = if *default { "(Y/n)" } else { "(y/N)" };
            let text = format!("{question} {choices} ");
            let cursor = text.width();
            (text, Some(cursor))
        }
        Some(Modal::RenameProperty { old, input, .. }) => {
            with_input(format!("Rename {old} to: "), input)
        }
        Some(Modal::NewProperty {
            input,
            after: Some((_, name)),
            ..
        }) => with_input(format!("New property after {name}: "), input),
        Some(Modal::EditValue { .. } | Modal::NewProperty { .. } | Modal::Menu { .. }) => {
            (String::new(), None)
        }
        None if ui.focus == Focus::Prompt => with_input("> ".to_owned(), &ui.command),
        None => (String::new(), None),
    };
    frame.render_widget(Paragraph::new(text), area);
    if let Some(x) = cursor {
        place_cursor(frame, area, x);
    }
}

pub(super) fn status_text(ui: &Ui) -> String {
    if let Some(status) = &ui.status {
        return status.clone();
    }
    if ui.help && ui.modal.is_none() && ui.focus != Focus::Prompt {
        return "Help · ↑↓ PgUp PgDn scroll · Esc close · other keys close it too".into();
    }
    let reveal = if ui.text_revealed { "hide" } else { "reveal" };
    match (&ui.modal, ui.focus) {
        (Some(Modal::Unlock { .. }), _) => "Locked. Type the password and press Enter.".into(),
        (Some(Modal::Confirm { .. }), _) => "y yes · n no".into(),
        (Some(Modal::NewProperty { .. }), _) => {
            "Type the property name · Enter add · Esc cancel".into()
        }
        (Some(Modal::EditValue { .. }), _) => {
            "Ctrl+Enter (or Ctrl+S) save · Esc cancel · *** generates a password".into()
        }
        (Some(Modal::RenameProperty { .. }), _) => "Enter rename · Esc cancel".into(),
        (Some(Modal::Menu { .. }), _) => "↑↓ choose · Enter run · Esc close".into(),
        (None, Focus::Bar) => "↑ files · ↓ search · Enter or Tab enter · / command · Ctrl+Q quit".into(),
        (None, Focus::Search) if !ui.query.is_empty() => format!(
            "{} matches · ↓ list · Enter open · Esc clear · Tab next",
            ui.rows().len()
        ),
        (None, Focus::Search) => "Type to search all folders · Tab next".into(),
        (None, Focus::List) if ui.view == View::Search => {
            "↑↓ move · Enter open · Tab entry · type to refine · / command".into()
        }
        (None, Focus::List) => {
            "type to jump · ↑↓ move · Enter open · Tab next · Ctrl+F search · / command · Ctrl+Q quit"
                .into()
        }
        (None, Focus::Content) => match ui.context() {
            Some(Context::TextEdit) => "Editing · Ctrl+S save · Ctrl+E view · Esc cancel".into(),
            Some(Context::TextView) => {
                format!("Read-only · Ctrl+E edit · Ctrl+R {reveal} · Esc back")
            }
            Some(Context::NewProperty) => "Enter add a property · ↑ properties · Esc back".into(),
            _ => {
                let text = ui.text().unwrap_or_default();
                let nested = ui.context() == Some(Context::Nested);
                let enter = match ui.entry.selected_part(&text) {
                    Some(Part::Name) if nested => "open/close",
                    Some(Part::Name) => "rename",
                    Some(Part::Value) => "edit",
                    Some(Part::Add) => "add a property after",
                    _ => "more actions",
                };
                format!("↑↓ properties · ←→ name, value, actions · Enter {enter} · Esc back")
            }
        },
        (None, Focus::Prompt) => "Enter run · Esc cancel · /help lists the commands".into(),
    }
}
