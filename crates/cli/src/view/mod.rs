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
use crate::keymap::Context;
use crate::scroll::render_scrollbar;
use crate::textarea::TextArea;
use crate::ui::{
    entry_parts, entry_rows, reveal_line, Focus, MenuItem, Modal, Outline, Part, TextPanel, Ui,
    View, HELP,
};

mod entry;
mod list;
mod overlays;
mod prompt;

use entry::{render_content, render_editor};
use list::{render_files, render_search};
use overlays::{render_help, render_menu};
use prompt::{render_prompt, status_text};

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
            // like the lists: reversed when focused, underlined otherwise
            if ui.focus == Focus::Bar {
                Line::from(text.reversed())
            } else {
                Line::from(text.underlined())
            }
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

fn border_style(focused: bool) -> Style {
    if focused {
        Style::new().bold()
    } else {
        Style::new().dim()
    }
}

fn block(title: String, focused: bool) -> Block<'static> {
    Block::bordered()
        .title(title)
        .border_style(border_style(focused))
}

/// How the entry panel shows the selected entry, at the right of its title.
pub const YAML_MODE: &str = "yml";
pub const TEXT_MODE: &str = "txt";
pub const BINARY_MODE: &str = "bin";

/// `block` with the mode at the right end of its top border.
fn with_mode(block: Block<'static>, mode: &str) -> Block<'static> {
    block.title(Line::from(format!(" {mode} ")).right_aligned())
}

/// The column of a panel's right border beside `rows`, where its
/// scrollbar goes.
fn border_track(rows: Rect) -> Rect {
    Rect::new(rows.right(), rows.y, 1, rows.height)
}

fn place_cursor(frame: &mut Frame, area: Rect, offset: usize) {
    let x = (offset as u16).min(area.width.saturating_sub(1));
    frame.set_cursor_position(Position::new(area.x + x, area.y));
}

/// `text` cut to `width` columns, ending in `…` when cut.
fn cut(text: &str, width: usize) -> &str {
    if text.width() <= width {
        return text;
    }
    let mut used = 0;
    for (i, c) in text.char_indices() {
        used += unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        if used >= width {
            return &text[..i];
        }
    }
    text
}
