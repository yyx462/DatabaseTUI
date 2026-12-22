//! The leader menu's popup: while a leader sequence is being typed, the
//! keys of the level reached, in columns, at the bottom right of the screen
//! over the panels, right above the status bar (see `App::draw`). The
//! title is the sequence typed so far and, in a group, its name; a group's
//! key carries a `+`.
//!
//! ```text
//! ╭ <Space> ──────────────────────────────────────────────────────────╮
//! │ e  Files            │ c+ Connection       │ t+ Tab               │
//! │ d  Databases        │ q+ Query            │ …                    │
//! ╰────────────────────────────────────────────────────────────────────╯
//! ```

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Widget};
use unicode_width::UnicodeWidthStr;

use super::tooltip::clear_whole_glyphs;
use crate::ui::Theme;

/// The most rows a column has when the screen is tall enough.
const ROWS: usize = 9;
/// The narrowest a column gets (a space, a key, two spaces, a letter, a space).
const MIN_COLUMN: usize = 6;

/// One line of the popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderRow {
    /// The key, as the help writes it.
    pub key: String,
    /// What the key does, or the group it opens.
    pub title: String,
    /// Whether the key opens a group (the next level).
    pub group: bool,
}

impl LeaderRow {
    fn title_width(&self) -> usize {
        UnicodeWidthStr::width(self.title.as_str()) + usize::from(self.group)
    }
}

/// The popup of the leader menu.
pub struct LeaderPopup<'a> {
    /// The sequence typed so far (`<Space>`, `<Space>c`).
    pub keys: &'a str,
    /// The name of the group reached, if any (`Connection`).
    pub group: Option<&'a str>,
    /// The keys offered now, in the order listed (down each column).
    pub rows: Vec<LeaderRow>,
    /// The colors.
    pub theme: &'a Theme,
}

/// How the rows are laid out: `per` rows a column, each column's width (a
/// trailing space included) and the width the whole popup needs for its
/// title.
struct Layout {
    per: usize,
    widths: Vec<usize>,
    title: usize,
}

impl LeaderPopup<'_> {
    /// The columns for `inner` rows of height and `avail` columns of
    /// width: at most [`ROWS`] rows a column (more columns when the screen
    /// is short), each as wide as its widest row; when the whole does not
    /// fit, the columns share the width and the titles are cut.
    fn layout(&self, inner: usize, avail: usize) -> Layout {
        let n = self.rows.len().max(1);
        let per = inner.clamp(1, ROWS);
        let cols = n.div_ceil(per).max(1);
        let per = n.div_ceil(cols).max(1);
        let key_w = self
            .rows
            .iter()
            .map(|r| UnicodeWidthStr::width(r.key.as_str()))
            .max()
            .unwrap_or(0);
        // A space before the key and one after the title.
        let column = |c: usize| {
            self.rows[c * per..(c * per + per).min(n)]
                .iter()
                .map(|r| key_w + 2 + r.title_width())
                .max()
                .unwrap_or(0)
                + 2
        };
        let mut widths: Vec<usize> = (0..cols).map(column).collect();
        let separators = cols.saturating_sub(1);
        let title = UnicodeWidthStr::width(self.keys) + 4;
        let title = match self.group {
            Some(g) => title + 1 + UnicodeWidthStr::width(g),
            None => title,
        };
        if 2 + widths.iter().sum::<usize>() + separators > avail {
            let room = avail.saturating_sub(2 + separators) / cols;
            widths = vec![room.max(MIN_COLUMN); cols];
        } else {
            // The title is the widest line: the last column takes the rest.
            let whole = 2 + widths.iter().sum::<usize>() + separators;
            if let Some(last) = widths.last_mut() {
                *last += title.saturating_sub(whole);
            }
        }
        Layout {
            per,
            widths,
            title: title.min(avail),
        }
    }

    /// Where the popup goes on `screen` with the status bar on row
    /// `status_y`: against the right edge, its bottom right above the
    /// status bar, and never outside the screen. Empty when there is
    /// nothing to list.
    pub fn area(&self, screen: Rect, status_y: u16) -> Rect {
        if self.rows.is_empty() {
            return Rect::new(screen.x, screen.y, 0, 0);
        }
        let above = usize::from(status_y.min(screen.bottom()).saturating_sub(screen.y));
        let lay = self.layout(above.saturating_sub(2), usize::from(screen.width));
        let w = lay
            .title
            .max(2 + lay.widths.iter().sum::<usize>() + lay.widths.len().saturating_sub(1));
        let w = u16::try_from(w).unwrap_or(u16::MAX).min(screen.width);
        let h = u16::try_from(lay.per.min(self.rows.len()) + 2)
            .unwrap_or(u16::MAX)
            .min(screen.height);
        Rect::new(
            screen.right().saturating_sub(w).max(screen.x),
            status_y.saturating_sub(h).max(screen.y),
            w,
            h,
        )
    }
}

impl Widget for LeaderPopup<'_> {
    /// Draws the popup in `area`, as [`LeaderPopup::area`] placed it.
    fn render(self, area: Rect, buf: &mut Buffer) {
        if usize::from(area.width) < 2 + MIN_COLUMN || area.height < 3 || self.rows.is_empty() {
            return;
        }
        let t = self.theme;
        let bg = Style::default().bg(t.tooltip_bg);
        let lay = self.layout(usize::from(area.height - 2), usize::from(area.width));
        clear_whole_glyphs(area, buf);
        let keys = Span::styled(
            format!(" {} ", self.keys),
            bg.fg(t.accent).add_modifier(Modifier::BOLD),
        );
        let title = match self.group {
            Some(g) => Line::from(vec![keys, Span::styled(format!(" {g} "), bg.fg(t.text))]),
            None => Line::from(keys),
        };
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(bg.fg(t.accent))
            .style(bg)
            .title_top(title)
            .render(area, buf);
        let key_w = self
            .rows
            .iter()
            .map(|r| UnicodeWidthStr::width(r.key.as_str()))
            .max()
            .unwrap_or(0);
        let (inner_y, inner_h) = (area.y + 1, area.height - 2);
        // Each column starts after the border (or a separator) and a space.
        let mut x = area.x + 2;
        for (c, rows) in self.rows.chunks(lay.per).enumerate() {
            let width = u16::try_from(lay.widths[c]).unwrap_or(area.width);
            let room = usize::from(width.saturating_sub(2));
            for (i, row) in rows.iter().take(usize::from(inner_h)).enumerate() {
                let y = inner_y + u16::try_from(i).unwrap_or(u16::MAX);
                buf.set_stringn(
                    x,
                    y,
                    &row.key,
                    room,
                    bg.fg(t.accent).add_modifier(Modifier::BOLD),
                );
                let mut tx = x + u16::try_from(key_w + 2).unwrap_or(u16::MAX);
                let mut left = room.saturating_sub(key_w + 2);
                if row.group {
                    if left > 0 && tx < area.right().saturating_sub(1) {
                        buf[(tx, y)].set_symbol("+").set_style(bg.fg(t.dim));
                    }
                    tx += 1;
                    left = left.saturating_sub(1);
                }
                buf.set_stringn(tx, y, &row.title, left, bg.fg(t.text));
            }
            // The border between this column and the next, then a space.
            x = x.saturating_add(width);
            if c + 1 < lay.widths.len() && x < area.right().saturating_sub(1) {
                for y in inner_y..inner_y + inner_h {
                    buf[(x, y)].set_symbol("│").set_style(bg.fg(t.border));
                }
                x += 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<LeaderRow> {
        (0..n)
            .map(|i| LeaderRow {
                key: format!("{i}"),
                title: if i % 3 == 0 {
                    "Group".into()
                } else {
                    format!("Command {i}")
                },
                group: i % 3 == 0,
            })
            .collect()
    }

    fn popup<'a>(rows: Vec<LeaderRow>, theme: &'a Theme) -> LeaderPopup<'a> {
        LeaderPopup {
            keys: "<Space>",
            group: None,
            rows,
            theme,
        }
    }

    fn text(buf: &Buffer, area: Rect) -> Vec<String> {
        (area.y..area.bottom())
            .map(|y| {
                (area.x..area.right())
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect()
            })
            .collect()
    }

    const SCREEN: Rect = Rect::new(0, 0, 100, 30);

    #[test]
    fn nine_rows_at_most_a_column_then_another() {
        let theme = Theme::default();

        let p = popup(rows(17), &theme);
        let l = p.layout(usize::MAX, usize::MAX);
        assert_eq!((l.per, l.widths.len()), (9, 2));
        // A short screen makes more, shorter columns.
        let l = p.layout(5, usize::MAX);
        assert_eq!((l.per, l.widths.len()), (5, 4));
        let l = p.layout(2, usize::MAX);
        assert_eq!((l.per, l.widths.len()), (2, 9));
    }

    #[test]
    fn area_is_bottom_right_above_the_status_bar() {
        let theme = Theme::default();

        let p = popup(rows(17), &theme);
        let a = p.area(SCREEN, 29);
        assert_eq!(a.right(), SCREEN.right());
        assert_eq!(a.bottom(), 29);
        assert_eq!(a.height, 9 + 2);
        let l = p.layout(usize::MAX, usize::MAX);
        assert_eq!(usize::from(a.width), 2 + l.widths.iter().sum::<usize>() + 1);
        // Fewer rows: one column, as low as before.
        let a = popup(rows(5), &Theme::default()).area(SCREEN, 29);
        assert_eq!((a.height, a.bottom()), (7, 29));
        // A short screen: still above the status bar and inside.
        let a = popup(rows(17), &Theme::default()).area(Rect::new(0, 0, 100, 12), 11);
        assert!(a.bottom() <= 11 && a.right() <= 100, "{a:?}");
        // Nothing to list: nothing.
        assert_eq!(
            popup(Vec::new(), &Theme::default()).area(SCREEN, 29).width,
            0
        );
    }

    #[test]
    fn narrow_screens_share_the_width_and_cut_the_titles() {
        let theme = Theme::default();

        let p = popup(rows(4), &theme);
        let screen = Rect::new(0, 0, 9, 30);
        let a = p.area(screen, 29);
        assert_eq!(a.width, 9, "as wide as the screen");
        let mut buf = Buffer::empty(screen);
        p.render(a, &mut buf);
        let t = text(&buf, a);
        // The first key shows, the titles are cut, the border stays whole.
        assert!(t[2].contains("│ 1  Co"), "{t:?}");
        assert!(t[1].ends_with('│'), "{t:?}");
        assert!(t[5].ends_with('╯'), "{t:?}");
    }

    #[test]
    fn rows_show_the_key_the_title_and_the_groups_plus() {
        let theme = Theme::default();
        let mut p = popup(
            vec![
                LeaderRow {
                    key: "e".into(),
                    title: "Files".into(),
                    group: false,
                },
                LeaderRow {
                    key: "c".into(),
                    title: "Connection".into(),
                    group: true,
                },
            ],
            &theme,
        );
        p.keys = "<Space>c";
        p.group = Some("Connection");
        let a = p.area(SCREEN, 29);
        let mut buf = Buffer::empty(SCREEN);
        p.render(a, &mut buf);
        let t = text(&buf, a);
        assert_eq!(t.len(), 4);
        assert!(t[0].contains("<Space>c"), "{:?}", t[0]);
        assert!(t[0].contains("Connection"), "{:?}", t[0]);
        assert!(t[1].contains("│ e  Files"), "{:?}", t[1]);
        assert!(t[2].contains("│ c  +Connection"), "{:?}", t[2]);
        assert_eq!(buf[(a.x + 2, a.y + 1)].fg, theme.accent);
        assert_eq!(buf[(a.x + 2, a.y + 1)].bg, theme.tooltip_bg);
        // A group's `+` is dim, its title the text color.
        let plus = t[2].chars().position(|c| c == '+').unwrap();
        assert_eq!(
            buf[(a.x + u16::try_from(plus).unwrap(), a.y + 2)].fg,
            theme.dim
        );
        assert_eq!(
            buf[(a.x + u16::try_from(plus + 2).unwrap(), a.y + 2)].fg,
            theme.text
        );
    }

    #[test]
    fn two_columns_have_a_border_between_them() {
        let theme = Theme::default();

        let p = popup(rows(12), &theme);
        let a = p.area(SCREEN, 29);
        assert_eq!(a.height, 6 + 2);
        let mut buf = Buffer::empty(SCREEN);
        p.render(a, &mut buf);
        let t = text(&buf, a);
        // Six rows a column: `0` and `6` open them, `5` and `11` end them,
        // with a border between.
        assert!(t[1].contains("│ 0   +Group"), "{:?}", t[1]);
        assert!(t[1].contains("│ 6   +Group"), "{:?}", t[1]);
        assert!(
            t[6].contains("Command 5") && t[6].contains("│ 11 "),
            "{:?}",
            t[6]
        );
        assert!(t[3].matches('│').count() >= 3, "{:?}", t[3]);
    }
}
