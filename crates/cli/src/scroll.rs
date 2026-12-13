//! A vertical viewport over rows, shared by the panels: it keeps the
//! selected row in view, moves a page at a time, and draws a scrollbar only
//! when the rows do not fit.
//!
//! The height is known only when drawing, so drawing records it (`fit`) and
//! Page Up/Down move by the height drawn last. The state is in `Cell`s
//! because drawing only reads the UI.

use std::cell::Cell;

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState};
use ratatui::Frame;

#[derive(Debug, Default)]
pub struct Scroll {
    /// The first visible row.
    offset: Cell<usize>,
    /// How many rows were visible at the last draw.
    height: Cell<usize>,
}

impl Scroll {
    /// The rows a page moves: the visible rows, at least one.
    pub fn page(&self) -> usize {
        self.height.get().max(1)
    }

    /// Records the height and returns the first row to show so that
    /// `selected` is visible, scrolling as little as possible.
    pub fn fit(&self, selected: usize, len: usize, height: usize) -> usize {
        self.height.set(height);
        let mut offset = self.offset.get().min(len.saturating_sub(height));
        if height > 0 {
            if selected < offset {
                offset = selected;
            } else if selected >= offset + height {
                offset = selected + 1 - height;
            }
        }
        self.offset.set(offset);
        offset
    }

    /// Page Down: the view moves down a page and the selection with it, so
    /// the selection keeps its place on screen. Returns the new selection.
    pub fn page_down(&self, selected: usize, len: usize) -> usize {
        let page = self.page();
        let last_offset = len.saturating_sub(self.height.get());
        self.offset.set((self.offset.get() + page).min(last_offset));
        (selected + page).min(len.saturating_sub(1))
    }

    /// Page Up, like `page_down`.
    pub fn page_up(&self, selected: usize) -> usize {
        let page = self.page();
        self.offset.set(self.offset.get().saturating_sub(page));
        selected.saturating_sub(page)
    }
}

/// Draws a vertical scrollbar in `track`, one column as high as the visible
/// rows (usually over a panel's right border), when `len` rows starting at
/// `offset` do not fit in it; draws nothing when they fit.
pub fn render_scrollbar(frame: &mut Frame, track: Rect, len: usize, offset: usize, style: Style) {
    let height = track.height as usize;
    if len <= height || track.width == 0 {
        return;
    }
    // positions run from 0 to the last offset, so the thumb reaches the
    // bottom when the last row is shown
    let mut state = ScrollbarState::new(len - height + 1)
        .position(offset)
        .viewport_content_length(height);
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("█")
        .style(style);
    frame.render_stateful_widget(scrollbar, track, &mut state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_scrolls_as_little_as_possible() {
        let scroll = Scroll::default();
        assert_eq!(scroll.fit(0, 20, 5), 0);
        assert_eq!(scroll.fit(4, 20, 5), 0);
        assert_eq!(scroll.fit(5, 20, 5), 1);
        assert_eq!(scroll.fit(3, 20, 5), 1);
        assert_eq!(scroll.fit(0, 20, 5), 0);
        // a shorter list never leaves empty rows at the bottom
        assert_eq!(scroll.fit(19, 20, 5), 15);
        assert_eq!(scroll.fit(6, 8, 5), 3);
    }

    #[test]
    fn pages_move_the_view_and_the_selection() {
        let scroll = Scroll::default();
        scroll.fit(1, 20, 5);
        assert_eq!(scroll.page_down(1, 20), 6);
        assert_eq!(scroll.fit(6, 20, 5), 5);
        assert_eq!(scroll.page_down(6, 20), 11);
        assert_eq!(scroll.page_down(11, 20), 16);
        assert_eq!(scroll.page_down(16, 20), 19);
        assert_eq!(scroll.fit(19, 20, 5), 15);
        assert_eq!(scroll.page_up(19), 14);
        assert_eq!(scroll.fit(14, 20, 5), 10);
        assert_eq!(scroll.page_up(2), 0);
        assert_eq!(scroll.fit(0, 20, 5), 0);
    }
}
