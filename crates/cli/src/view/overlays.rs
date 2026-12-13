//! What opens over the panels: the help table and a property's menu.

use super::*;

/// The help: a table of keys per section, scrolled by `help_scroll`.
pub(super) fn render_help(ui: &Ui, frame: &mut Frame, area: Rect) {
    let outer = block(" help ".into(), true).title(Line::from(" Esc close ").right_aligned());
    let inner = outer.inner(area);
    frame.render_widget(outer, area);
    let keys_width = HELP
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(keys, _)| keys.width()))
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for (title, rows) in HELP {
        lines.push(Line::from(Span::raw(*title).bold()));
        for (keys, action) in *rows {
            let gap = keys_width - keys.width() + 2;
            lines.push(Line::from(vec![
                Span::raw(format!("  {keys}")).cyan(),
                Span::raw(" ".repeat(gap)),
                Span::raw(*action),
            ]));
        }
        lines.push(Line::raw(""));
    }
    let scroll = ui
        .help_scroll
        .min(lines.len().saturating_sub(inner.height as usize));
    let len = lines.len();
    frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    render_scrollbar(frame, border_track(inner), len, scroll, border_style(true));
}

/// The menu of `…`, under the row (above it near the bottom), at the right.
pub(super) fn render_menu(
    frame: &mut Frame,
    inner: Rect,
    row: u16,
    items: &[MenuItem],
    selected: usize,
) {
    let label_width = items.iter().map(|i| i.label.width()).max().unwrap_or(0);
    let keys_width = items.iter().map(|i| i.keys.width()).max().unwrap_or(0);
    let width = ((label_width + keys_width + 5) as u16).min(inner.width);
    let height = (items.len() as u16 + 2).min(inner.height);
    let below = inner.y + row + 1;
    let y = if below + height <= inner.bottom() {
        below
    } else {
        (inner.y + row).saturating_sub(height).max(inner.y)
    };
    let rect = Rect::new(inner.right().saturating_sub(width), y, width, height);
    let lines: Vec<Line> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let gap = label_width - item.label.width() + 2;
            let text = format!(" {}{}{} ", item.label, " ".repeat(gap), item.keys);
            let line = Line::from(vec![
                Span::raw(text[..text.len() - item.keys.len() - 1].to_owned()),
                Span::raw(item.keys.to_owned()).dim(),
                Span::raw(" "),
            ]);
            if i == selected {
                line.reversed()
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().border_style(Style::new().bold())),
        rect,
    );
}
