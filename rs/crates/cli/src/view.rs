//! Drawing the UI:
//!
//! ```text
//! ┌ pwd ───────────┐┌ /entry ─────────┐
//! │ filter         ││ name: value     │
//! │ ────────────── ││                 │
//! │ tree / matches ││                 │
//! │ typing hint    ││                 │
//! └────────────────┘└─────────────────┘
//! ──────────────────────────────────── separator
//! > command prompt
//! ──────────────────────────────────── separator
//!  status
//! ```

use pwd_vault::{path, EntryKind};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;

use crate::fields;
use crate::ui::{Column, Focus, Modal, Ui, HELP};

pub fn render(ui: &Ui, frame: &mut Frame) {
    let [panels, separator1, prompt, separator2, status] = Layout::vertical([
        Constraint::Min(5),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [left, right] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(panels);

    if ui.is_locked() {
        frame.render_widget(Block::bordered().title(" locked "), panels);
    } else {
        render_left(ui, frame, left);
        render_content(ui, frame, right);
    }

    let rule = "─".repeat(frame.area().width as usize);
    frame.render_widget(Paragraph::new(rule.clone()).dim(), separator1);
    frame.render_widget(Paragraph::new(rule).dim(), separator2);

    render_prompt(ui, frame, prompt);
    frame.render_widget(Paragraph::new(format!(" {}", status_text(ui))), status);

    if let Some(Modal::EditValue { name, area, .. }) = &ui.modal {
        render_editor(frame, panels, name, area);
    }
}

/// The value editor, centred over the panels.
fn render_editor(frame: &mut Frame, over: Rect, name: &str, area: &crate::textarea::TextArea) {
    let width = (over.width * 4 / 5).max(20).min(over.width);
    let height = (area.lines().len() as u16 + 2)
        .max(over.height / 2)
        .min(over.height);
    let rect = Rect::new(
        over.x + (over.width - width) / 2,
        over.y + (over.height - height) / 2,
        width,
        height,
    );
    let outer = Block::bordered()
        .title(format!(" {name} "))
        .title_bottom(" Ctrl+Enter save · Esc cancel ")
        .border_style(Style::new().bold());
    let inner = outer.inner(rect);
    frame.render_widget(Clear, rect);
    frame.render_widget(outer, rect);

    let (row, col) = area.cursor();
    let scroll = row.saturating_sub((inner.height as usize).saturating_sub(1));
    let lines: Vec<Line> = area.lines().iter().map(|l| Line::raw(l.as_str())).collect();
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    frame.set_cursor_position(Position::new(
        inner.x + (col as u16).min(inner.width.saturating_sub(1)),
        inner.y + (row - scroll) as u16,
    ));
}

fn block(title: String, focused: bool) -> Block<'static> {
    let block = Block::bordered().title(title);
    if focused {
        block.border_style(Style::new().bold())
    } else {
        block.border_style(Style::new().dim())
    }
}

fn render_left(ui: &Ui, frame: &mut Frame, area: Rect) {
    let focused = matches!(ui.focus, Focus::Filter | Focus::List);
    let outer = block(" pwd ".to_owned(), focused);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let hint_height = u16::from(!ui.typeahead.is_empty());
    let [filter, rule, list, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(hint_height),
    ])
    .areas(inner);

    // filter
    let filter_line = if ui.filter.is_empty() && ui.focus != Focus::Filter {
        Line::from("filter".dim())
    } else {
        Line::from(ui.filter.as_str())
    };
    frame.render_widget(Paragraph::new(filter_line), filter);
    if ui.focus == Focus::Filter && ui.modal.is_none() {
        let x = filter.x + (ui.filter.chars().count() as u16).min(filter.width.saturating_sub(1));
        frame.set_cursor_position(Position::new(x, filter.y));
    }
    frame.render_widget(Paragraph::new("─".repeat(rule.width as usize)).dim(), rule);

    // list
    let rows = ui.rows();
    let items: Vec<ListItem> = rows
        .iter()
        .map(|row| {
            let marker = match (row.kind, row.expanded) {
                (EntryKind::Folder, true) => "▾ ",
                (EntryKind::Folder, false) => "▸ ",
                (EntryKind::File, _) => "  ",
            };
            let suffix = if row.kind == EntryKind::Folder {
                "/"
            } else {
                ""
            };
            ListItem::new(format!(
                "{}{marker}{}{suffix}",
                "  ".repeat(row.depth),
                row.label
            ))
        })
        .collect();
    let highlight = if ui.focus == Focus::List {
        Style::new().reversed()
    } else {
        Style::new().underlined()
    };
    let selected = (!rows.is_empty() && ui.shows_selection()).then_some(ui.selected);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(
        List::new(items).highlight_style(highlight),
        list,
        &mut state,
    );

    // type-ahead hint
    if hint_height > 0 {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                " ".into(),
                ui.typeahead.as_str().reversed(),
            ])),
            hint,
        );
    }
}

fn render_content(ui: &Ui, frame: &mut Frame, area: Rect) {
    let focused = ui.focus == Focus::Content
        || matches!(
            ui.modal,
            Some(
                Modal::EditValue { .. } | Modal::NewProperty { .. } | Modal::RenameProperty { .. }
            )
        );

    if ui.help {
        let lines: Vec<Line> = HELP.lines().map(Line::raw).collect();
        frame.render_widget(
            Paragraph::new(lines).block(block(" help ".into(), false)),
            area,
        );
        return;
    }

    if let Some(Modal::NewFile {
        path: file,
        content,
        ..
    }) = &ui.modal
    {
        let shown = fields::obscure(content);
        let lines: Vec<Line> = shown.lines().map(|l| Line::raw(l.to_owned())).collect();
        let title = format!(" new: {} ", path::display(file));
        frame.render_widget(Paragraph::new(lines).block(block(title, true)), area);
        return;
    }

    let Some(row) = ui.selected_row().filter(|_| ui.shows_selection()) else {
        frame.render_widget(block(String::new(), false), area);
        return;
    };
    let title = format!(" {} ", path::display(&row.path));
    if row.kind == EntryKind::Folder {
        frame.render_widget(block(title, false), area);
        return;
    }
    let Some(text) = ui.text() else {
        let message = Paragraph::new("Cannot decrypt this entry.");
        frame.render_widget(message.block(block(title, focused)), area);
        return;
    };

    let outer = block(title, focused);
    let inner = outer.inner(area);
    let height = inner.height as usize;
    let scroll = ui.line.saturating_sub(height.saturating_sub(1));

    let raw_lines: Vec<&str> = text.lines().collect();
    let owners = fields::block_owners(&raw_lines);
    let mut cursor = None;
    let mut lines: Vec<Line> = raw_lines
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            // a line of a multi-line password is hidden as a whole
            let secret_block = owners[index].is_some_and(|owner| {
                fields::split_line(raw_lines[owner])
                    .is_some_and(|(key, _)| key.to_lowercase().contains("password"))
            });
            let shown = if ui.revealed {
                raw.to_string()
            } else if secret_block && !raw.trim().is_empty() {
                let indent = raw.len() - raw.trim_start().len();
                format!("{}{}", &raw[..indent], fields::MASK)
            } else {
                fields::obscure(raw)
            };
            if owners[index].is_some() {
                return Line::from(Span::raw(shown));
            }
            let (name, value) = match fields::split_line(raw) {
                Some((key, _)) => {
                    let split = key.len() + 1;
                    (
                        shown[..split.min(shown.len())].to_owned(),
                        shown[split.min(shown.len())..].to_owned(),
                    )
                }
                None => (String::new(), shown),
            };

            if !(ui.focus == Focus::Content && index == ui.line) {
                return Line::from(vec![Span::raw(name), Span::raw(value)]);
            }
            match ui.column {
                Column::Name if !name.is_empty() => {
                    Line::from(vec![Span::raw(name).reversed(), Span::raw(value)])
                }
                Column::Name => Line::from(Span::raw(value).reversed()),
                Column::Value => {
                    let leading = value.len() - value.trim_start().len();
                    let selected = match &value[leading..] {
                        "" => " ".to_owned(),
                        rest => rest.to_owned(),
                    };
                    Line::from(vec![
                        Span::raw(name),
                        Span::raw(value[..leading].to_owned()),
                        Span::raw(selected).reversed(),
                    ])
                }
            }
        })
        .collect();

    // the last row adds a property
    let index = lines.len();
    let new_row = match &ui.modal {
        Some(Modal::NewProperty { input, .. }) => {
            let y = index.saturating_sub(scroll) as u16;
            let x = input.chars().count() as u16;
            cursor = Some(Position::new(
                inner.x + x.min(inner.width.saturating_sub(1)),
                inner.y + y,
            ));
            Line::from(vec![
                Span::raw(input.as_str().to_owned()).underlined(),
                Span::raw(":"),
            ])
        }
        _ if ui.focus == Focus::Content && ui.line >= index => {
            Line::from(Span::raw("+ new property").reversed())
        }
        _ => Line::from(Span::raw("+").dim()),
    };
    lines.push(new_row);

    frame.render_widget(outer, area);
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    if let Some(position) = cursor {
        frame.set_cursor_position(position);
    }
}

fn render_prompt(ui: &Ui, frame: &mut Frame, area: Rect) {
    let (text, cursor) = match &ui.modal {
        Some(Modal::Unlock { input }) => (
            format!("Password: {}", "*".repeat(input.chars().count())),
            true,
        ),
        Some(Modal::Confirm {
            question, default, ..
        }) => {
            let choices = if *default { "(Y/n)" } else { "(y/N)" };
            (format!("{question} {choices} "), true)
        }
        Some(Modal::NewFile { line, .. }) => (format!("+ {}", line.as_str()), true),
        Some(Modal::RenameProperty { old, input, .. }) => {
            (format!("Rename {old} to: {}", input.as_str()), true)
        }
        Some(Modal::EditValue { .. } | Modal::NewProperty { .. }) => (String::new(), false),
        None if ui.focus == Focus::Prompt => (format!("> {}", ui.command), true),
        None => (String::new(), false),
    };
    let width = text.chars().count() as u16;
    frame.render_widget(Paragraph::new(text), area);
    if cursor {
        frame.set_cursor_position(Position::new(
            area.x + width.min(area.width.saturating_sub(1)),
            area.y,
        ));
    }
}

fn status_text(ui: &Ui) -> String {
    if let Some(status) = &ui.status {
        return status.clone();
    }
    match (&ui.modal, ui.focus) {
        (Some(Modal::Unlock { .. }), _) => "Locked. Type the password and press Enter.".into(),
        (Some(Modal::Confirm { .. }), _) => "y yes · n no".into(),
        (Some(Modal::NewFile { .. }), _) => {
            "Type a line and Enter · empty line saves · *** generates a password · Esc cancels"
                .into()
        }
        (Some(Modal::NewProperty { .. }), _) => {
            "Type the property name · Enter add · Esc cancel".into()
        }
        (Some(Modal::EditValue { .. }), _) => {
            "Ctrl+Enter (or Ctrl+S) save · Esc cancel · *** generates a password".into()
        }
        (Some(Modal::RenameProperty { .. }), _) => "Enter rename · Esc cancel".into(),
        (None, Focus::Filter) if ui.filtering() => {
            format!(
                "{} matches · ↓ list · Enter open · Esc clear",
                ui.rows().len()
            )
        }
        (None, Focus::Filter) => "Type to filter · ↓ list · / command · /help".into(),
        (None, Focus::List) => {
            "type to jump · ↑↓ move · → open · ← back · Del delete · / command · Ctrl+Q quit".into()
        }
        (None, Focus::Content) if ui.text().is_some_and(|t| ui.line >= t.lines().count()) => {
            "Type a name to add a property · ↑ property · ← back".into()
        }
        (None, Focus::Content) if ui.column == Column::Name => {
            let reveal = if ui.revealed { "hide" } else { "reveal" };
            format!(
                "Enter copy · → value · F2 rename · Shift+arrows move · Ctrl+R {reveal} · ← back"
            )
        }
        (None, Focus::Content) => "Enter edit · F2 rename · ← name · ↑↓ property".into(),
        (None, Focus::Prompt) => "Enter run · Esc cancel · /help lists the commands".into(),
    }
}
