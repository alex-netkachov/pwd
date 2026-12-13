//! The left panel: the file tree or the search matches.

use super::*;

pub(super) fn render_list(ui: &Ui, frame: &mut Frame, area: Rect) {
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
    let len = items.len();
    let offset = ui
        .tree()
        .scroll
        .fit(selected.unwrap_or(0), len, area.height as usize);
    let mut state = ListState::default()
        .with_selected(selected)
        .with_offset(offset);
    frame.render_stateful_widget(
        List::new(items).highlight_style(highlight),
        area,
        &mut state,
    );
    let focused = matches!(ui.focus, Focus::List | Focus::Search);
    render_scrollbar(
        frame,
        border_track(area),
        len,
        offset,
        border_style(focused),
    );
}

pub(super) fn render_files(ui: &Ui, frame: &mut Frame, area: Rect) {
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

pub(super) fn render_search(ui: &Ui, frame: &mut Frame, area: Rect) {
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
