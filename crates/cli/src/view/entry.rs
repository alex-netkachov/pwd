//! The right panel: an entry as a YAML tree, as text or as binary, and the value editor over it.

use super::*;

pub(super) fn render_content(ui: &Ui, frame: &mut Frame, area: Rect) {
    let focused = ui.focus == Focus::Content
        || matches!(
            ui.modal,
            Some(
                Modal::EditValue { .. }
                    | Modal::NewProperty { .. }
                    | Modal::RenameProperty { .. }
                    | Modal::Menu { .. }
            )
        );

    if ui.help {
        render_help(ui, frame, area);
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
        let panel = ui
            .text_panel
            .as_ref()
            .filter(|_| ui.focus == Focus::Content);
        let mode = if panel.is_some_and(|p| p.editing) {
            "txt · editing"
        } else {
            TEXT_MODE
        };
        let outer = with_mode(block(title, focused), mode);
        let inner = outer.inner(area);
        frame.render_widget(outer, area);
        let [reason, body] =
            Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(inner);
        frame.render_widget(
            Paragraph::new(Line::from(format!("Not a YAML entry: {problem}.").yellow()))
                .wrap(ratatui::widgets::Wrap { trim: false }),
            reason,
        );
        match panel {
            Some(panel) => render_text_panel(frame, body, panel, ui.modal.is_none()),
            // a preview, from the top, always masked
            None => {
                let shown = fields::obscure_text(&text);
                let lines: Vec<Line> = shown.lines().map(|l| Line::raw(l.to_owned())).collect();
                frame.render_widget(Paragraph::new(lines), body);
            }
        }
        return;
    }
    let Some(text) = ui.text() else {
        let (message, outer) = match ui.binary_size() {
            Some(size) => (
                format!(
                    "Binary file, {size} bytes.\n\nIt is not text, so it can only be \
                     exported:\n/export path writes it, decrypted, to a new file."
                ),
                with_mode(block(title, focused), BINARY_MODE),
            ),
            None => (
                "Cannot decrypt this entry.".to_owned(),
                block(title, focused),
            ),
        };
        frame.render_widget(
            Paragraph::new(message)
                .wrap(ratatui::widgets::Wrap { trim: false })
                .block(outer),
            area,
        );
        return;
    };
    render_tree(ui, frame, area, title, focused, &text);
}

/// A YAML entry as a tree: a marker before each property that holds
/// others (▾ open, ▸ closed), then the row that adds a property.
pub(super) fn render_tree(
    ui: &Ui,
    frame: &mut Frame,
    area: Rect,
    title: String,
    focused: bool,
    text: &str,
) {
    let outer = with_mode(block(title, focused), YAML_MODE);
    let inner = outer.inner(area);
    let active = ui.focus == Focus::Content;

    let raw_lines: Vec<&str> = text.lines().collect();
    let outline = Outline::new(&raw_lines);
    let rows = entry_rows(&raw_lines, &outline, &ui.entry.collapsed);
    // a preview starts at the top
    let selected_at = if active {
        rows.iter().rposition(|&r| r <= ui.entry.line).unwrap_or(0)
    } else {
        0
    };
    let scroll = ui
        .entry
        .scroll
        .fit(selected_at, rows.len(), inner.height as usize);

    let masked = fields::obscure(text);
    let shown = shown_lines(ui, &raw_lines, &masked, &outline, active);
    let mut cursor = None;
    let mut menu_row = None;
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .map(|(at, &index)| {
            let selected = active && at == selected_at;
            if index >= raw_lines.len() {
                // the last row adds a property
                return match &ui.modal {
                    Some(Modal::NewProperty {
                        input, after: None, ..
                    }) => {
                        cursor = Some((input.cursor_width(), at.saturating_sub(scroll)));
                        Line::from(vec![
                            Span::raw(input.text().to_owned()).underlined(),
                            Span::raw(":"),
                        ])
                    }
                    _ if selected => Line::from(Span::raw("+ new property").reversed()),
                    _ => Line::from(Span::raw("+").dim()),
                };
            }
            let line = shown.get(index).copied().unwrap_or("");
            let indent = line.len() - line.trim_start_matches(' ').len();
            let marker = if !outline.has_children(index) {
                "  "
            } else if ui
                .entry
                .collapsed
                .contains(&outline.path(&raw_lines, index))
            {
                "▸ "
            } else {
                "▾ "
            };
            let body = &line[indent..];
            let mut spans = vec![
                Span::raw(line[..indent].to_owned()),
                Span::raw(marker).dim(),
            ];
            if !selected {
                spans.push(Span::raw(body.to_owned()));
                return Line::from(spans);
            }
            menu_row = Some(at.saturating_sub(scroll));
            let parts = entry_parts(&raw_lines, &outline, index);
            let part = ui.entry.selected_part(text);
            selected_line(
                spans,
                body,
                &parts,
                part,
                (inner.width as usize).saturating_sub(indent + 2),
            )
        })
        .collect();

    frame.render_widget(outer, area);
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    render_scrollbar(
        frame,
        border_track(inner),
        rows.len(),
        scroll,
        border_style(focused),
    );
    if let (Some(Modal::Menu { items, selected }), Some(row)) = (&ui.modal, menu_row) {
        render_menu(frame, inner, row as u16, items, *selected);
    }
    if let Some((x, y)) = cursor {
        frame.set_cursor_position(Position::new(
            inner.x + (x as u16).min(inner.width.saturating_sub(1)),
            inner.y + y as u16,
        ));
    }
}

/// The text of each line: masked (`fields::obscure`, whole, so the lines of
/// a multi-line password are masked too), except the lines of a secret
/// revealed in the open entry. A preview is always masked.
fn shown_lines<'a>(
    ui: &Ui,
    raw: &[&'a str],
    masked: &'a str,
    outline: &Outline,
    active: bool,
) -> Vec<&'a str> {
    let mut masked = masked.lines();
    raw.iter()
        .enumerate()
        .map(|(i, &line)| {
            let hidden = masked.next().unwrap_or("");
            let revealed = active
                && reveal_line(raw, i)
                    .is_some_and(|target| ui.entry.revealed.contains(&outline.path(raw, target)));
            if revealed {
                line
            } else {
                hidden
            }
        })
        .collect()
}

/// The selected row after its indentation and marker (`spans`): the name
/// with its colon, the value, and the action icons at the right, the chosen
/// part highlighted; the text is cut to leave room for the actions.
fn selected_line(
    mut spans: Vec<Span<'static>>,
    body: &str,
    parts: &[Part],
    part: Option<Part>,
    width: usize,
) -> Line<'static> {
    let prefix: usize = spans.iter().map(|s| s.content.width()).sum();
    let actions: Vec<Part> = parts
        .iter()
        .copied()
        .filter(|p| !p.label().is_empty())
        .collect();
    // each action is its icon between spaces
    let actions_width: usize = actions.iter().map(|a| a.label().width() + 2).sum();
    let body = cut(body, width.saturating_sub(actions_width).max(1));
    let name_end = if parts.contains(&Part::Name) {
        body.find(':').map_or(body.len(), |i| i + 1)
    } else {
        0
    };
    let (name, value) = body.split_at(name_end);
    let pick = |s: Span<'static>, on: bool| if on { s.reversed() } else { s };
    spans.push(pick(Span::raw(name.to_owned()), part == Some(Part::Name)));
    let gap = &value[..value.len() - value.trim_start().len()];
    spans.push(Span::raw(gap.to_owned()));
    let value = value.trim_start();
    let value_on = part == Some(Part::Value);
    // an empty value still shows where it is when chosen
    let value = if value.is_empty() && value_on {
        " "
    } else {
        value
    };
    spans.push(pick(Span::raw(value.to_owned()), value_on));
    // the actions end at the panel's right edge
    let used: usize = spans.iter().map(|s| s.content.width()).sum();
    spans.push(Span::raw(
        " ".repeat((prefix + width).saturating_sub(used + actions_width)),
    ));
    for action in actions {
        let label = Span::raw(format!(" {} ", action.label()));
        spans.push(if part == Some(action) {
            label.reversed()
        } else {
            label.dim()
        });
    }
    Line::from(spans)
}

/// Text that is not YAML in its `TextArea`, scrolled to the cursor.
pub(super) fn render_text_panel(
    frame: &mut Frame,
    area: Rect,
    panel: &TextPanel,
    show_cursor: bool,
) {
    let lines = panel.area.lines();
    let (row, _) = panel.area.cursor();
    let x = panel.area.cursor_width();
    let scroll_y = panel.scroll.fit(row, lines.len(), area.height as usize);
    let scroll_x = x.saturating_sub((area.width as usize).saturating_sub(1));
    let text: Vec<Line> = lines.iter().map(|l| Line::raw(l.as_str())).collect();
    frame.render_widget(
        Paragraph::new(text).scroll((scroll_y as u16, scroll_x as u16)),
        area,
    );
    render_scrollbar(
        frame,
        border_track(area),
        lines.len(),
        scroll_y,
        border_style(true),
    );
    if show_cursor {
        frame.set_cursor_position(Position::new(
            area.x + (x - scroll_x) as u16,
            area.y + (row - scroll_y) as u16,
        ));
    }
}

/// The value editor, centred over the panels.
pub(super) fn render_editor(frame: &mut Frame, over: Rect, name: &str, area: &TextArea) {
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
