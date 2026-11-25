//! Drawing the UI:
//!
//! ```text
//!  ≡ ┌ files ─────────┐┌ /entry ─────────┐
//!  ⌕ │ tree / matches ││ name: value     │
//!    │ typing hint    ││ +               │
//!    └────────────────┘└─────────────────┘
//! ────────────────────────────────────── separator
//! > command prompt
//! ────────────────────────────────────── separator
//!  status
//! ```
//!
//! The column on the far left shows the panels the left side can switch
//! between, like an editor's activity bar.

use pwd_vault::{path, EntryKind};
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::fields;
use crate::input::{width_before, LineInput};
use crate::textarea::TextArea;
use crate::ui::{Column, Focus, Modal, Ui, View, HELP};

pub const FILES_ICON: &str = "≡";
pub const SEARCH_ICON: &str = "⌕";

pub fn render(ui: &Ui, frame: &mut Frame) {
    let [main, separator1, prompt, separator2, status] = Layout::vertical([
        Constraint::Min(5),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    let [bar, panels] =
        Layout::horizontal([Constraint::Length(3), Constraint::Min(10)]).areas(main);
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(panels);

    render_bar(ui, frame, bar);
    if ui.is_locked() {
        frame.render_widget(Block::bordered().title(" locked "), panels);
    } else {
        match ui.view {
            View::Files => render_files(ui, frame, left),
            View::Search => render_search(ui, frame, left),
        }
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

/// The activity bar: one icon per view, the current one highlighted.
fn render_bar(ui: &Ui, frame: &mut Frame, area: Rect) {
    let icon = |icon: &'static str, view: View| {
        let text = Span::raw(format!(" {icon} "));
        if ui.view == view && !ui.is_locked() {
            Line::from(text.reversed())
        } else {
            Line::from(text.dim())
        }
    };
    let lines = vec![
        Line::raw(""),
        icon(FILES_ICON, View::Files),
        Line::raw(""),
        icon(SEARCH_ICON, View::Search),
    ];
    frame.render_widget(Paragraph::new(lines), area);
}

fn block(title: String, focused: bool) -> Block<'static> {
    let block = Block::bordered().title(title);
    if focused {
        block.border_style(Style::new().bold())
    } else {
        block.border_style(Style::new().dim())
    }
}

fn render_list(ui: &Ui, frame: &mut Frame, area: Rect) {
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
    let selected = ui.shows_selection().then_some(ui.tree().selected);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(
        List::new(items).highlight_style(highlight),
        area,
        &mut state,
    );
}

fn render_files(ui: &Ui, frame: &mut Frame, area: Rect) {
    let outer = block(" files ".to_owned(), ui.focus == Focus::List);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let typeahead = &ui.files.typeahead;
    let [list, hint] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(u16::from(!typeahead.is_empty())),
    ])
    .areas(inner);
    render_list(ui, frame, list);
    if !typeahead.is_empty() {
        let line = Line::from(vec![" ".into(), typeahead.as_str().reversed()]);
        frame.render_widget(Paragraph::new(line), hint);
    }
}

fn render_search(ui: &Ui, frame: &mut Frame, area: Rect) {
    let focused = matches!(ui.focus, Focus::List | Focus::Search);
    let title = if ui.query.is_empty() {
        " search ".to_owned()
    } else {
        format!(" search · {} matches ", ui.rows().len())
    };
    let outer = block(title, focused);
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let [input, rule, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(inner);

    let line = if ui.query.is_empty() && ui.focus != Focus::Search {
        Line::from("search all folders".dim())
    } else {
        Line::from(ui.query.text())
    };
    frame.render_widget(Paragraph::new(line), input);
    if ui.focus == Focus::Search && ui.modal.is_none() {
        place_cursor(frame, input, ui.query.cursor_width());
    }
    frame.render_widget(Paragraph::new("─".repeat(rule.width as usize)).dim(), rule);
    render_list(ui, frame, list);
}

fn place_cursor(frame: &mut Frame, area: Rect, offset: usize) {
    let x = (offset as u16).min(area.width.saturating_sub(1));
    frame.set_cursor_position(Position::new(area.x + x, area.y));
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
    if let Some((text, problem)) = ui.plain_text() {
        let mut lines = vec![
            Line::from(format!("Not a YAML entry: {problem}.").yellow()),
            Line::from("It is shown as it is and can be exported with /export path.".dim()),
            Line::raw(""),
        ];
        lines.extend(text.lines().map(|l| Line::raw(l.to_owned())));
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(ratatui::widgets::Wrap { trim: false })
                .block(block(title, focused)),
            area,
        );
        return;
    }
    let Some(text) = ui.text() else {
        let message = match ui.binary_size() {
            Some(size) => format!(
                "Binary file, {size} bytes.\n\nIt is not text, so it can only be \
                 exported:\n/export path writes it, decrypted, to a new file."
            ),
            None => "Cannot decrypt this entry.".to_owned(),
        };
        frame.render_widget(
            Paragraph::new(message)
                .wrap(ratatui::widgets::Wrap { trim: false })
                .block(block(title, focused)),
            area,
        );
        return;
    };

    let outer = block(title, focused);
    let inner = outer.inner(area);
    let height = inner.height as usize;
    let selected_line = ui.entry.line;
    let scroll = selected_line.saturating_sub(height.saturating_sub(1));
    let active = ui.focus == Focus::Content;

    let raw_lines: Vec<&str> = text.lines().collect();
    let owners = fields::block_owners(&raw_lines);
    let mut lines: Vec<Line> = raw_lines
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            // a line of a multi-line password is hidden as a whole
            let secret_block = owners[index].is_some_and(|owner| {
                fields::split_line(raw_lines[owner]).is_some_and(|(key, _)| fields::is_secret(key))
            });
            let shown = if ui.entry.revealed {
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
                    let split = (key.len() + 1).min(shown.len());
                    (shown[..split].to_owned(), shown[split..].to_owned())
                }
                None => (String::new(), shown),
            };
            if !(active && index == selected_line) {
                return Line::from(vec![Span::raw(name), Span::raw(value)]);
            }
            match ui.entry.column {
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
    let mut cursor = None;
    let new_row = match &ui.modal {
        Some(Modal::NewProperty { input, .. }) => {
            let y = index.saturating_sub(scroll) as u16;
            cursor = Some((input.cursor_width(), y));
            Line::from(vec![
                Span::raw(input.text().to_owned()).underlined(),
                Span::raw(":"),
            ])
        }
        _ if active && selected_line >= index => Line::from(Span::raw("+ new property").reversed()),
        _ => Line::from(Span::raw("+").dim()),
    };
    lines.push(new_row);

    frame.render_widget(outer, area);
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    if let Some((x, y)) = cursor {
        frame.set_cursor_position(Position::new(
            inner.x + (x as u16).min(inner.width.saturating_sub(1)),
            inner.y + y,
        ));
    }
}

/// The value editor, centred over the panels.
fn render_editor(frame: &mut Frame, over: Rect, name: &str, area: &TextArea) {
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

    // scroll so the cursor stays visible, also on long lines
    let (row, _) = area.cursor();
    let x = area.cursor_width();
    let scroll_y = row.saturating_sub((inner.height as usize).saturating_sub(1));
    let scroll_x = x.saturating_sub((inner.width as usize).saturating_sub(1));
    let lines: Vec<Line> = area.lines().iter().map(|l| Line::raw(l.as_str())).collect();
    frame.render_widget(
        Paragraph::new(lines).scroll((scroll_y as u16, scroll_x as u16)),
        inner,
    );
    frame.set_cursor_position(Position::new(
        inner.x + (x - scroll_x) as u16,
        inner.y + (row - scroll_y) as u16,
    ));
}

fn render_prompt(ui: &Ui, frame: &mut Frame, area: Rect) {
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
        Some(Modal::NewFile { line, .. }) => with_input("+ ".to_owned(), line),
        Some(Modal::RenameProperty { old, input, .. }) => {
            with_input(format!("Rename {old} to: "), input)
        }
        Some(Modal::EditValue { .. } | Modal::NewProperty { .. }) => (String::new(), None),
        None if ui.focus == Focus::Prompt => with_input("> ".to_owned(), &ui.command),
        None => (String::new(), None),
    };
    frame.render_widget(Paragraph::new(text), area);
    if let Some(x) = cursor {
        place_cursor(frame, area, x);
    }
}

fn status_text(ui: &Ui) -> String {
    if let Some(status) = &ui.status {
        return status.clone();
    }
    let on_new_row = || ui.text().is_some_and(|t| ui.entry.on_new_row(&t));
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
        (None, Focus::Search) if !ui.query.is_empty() => format!(
            "{} matches · ↓ list · Enter open · Esc clear · Ctrl+E files",
            ui.rows().len()
        ),
        (None, Focus::Search) => "Type to search all folders · Ctrl+E files".into(),
        (None, Focus::List) if ui.view == View::Search => {
            "↑↓ move · → open · type to refine · Ctrl+E files · / command".into()
        }
        (None, Focus::List) => {
            "type to jump · ↑↓ move · → open · ← back · Ctrl+F search · / command · Ctrl+Q quit"
                .into()
        }
        (None, Focus::Content) if on_new_row() => {
            "Type a name to add a property · ↑ property · ← back".into()
        }
        (None, Focus::Content) if ui.entry.column == Column::Name => {
            let reveal = if ui.entry.revealed { "hide" } else { "reveal" };
            format!(
                "Enter copy · → value · F2 rename · Shift+arrows move · Ctrl+R {reveal} · ← back"
            )
        }
        (None, Focus::Content) => "Enter edit · F2 rename · ← name · ↑↓ property".into(),
        (None, Focus::Prompt) => "Enter run · Esc cancel · /help lists the commands".into(),
    }
}
