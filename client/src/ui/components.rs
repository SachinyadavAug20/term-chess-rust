//! Shared UI chrome helpers: border blocks, keycap command bars, and attribute
//! meter bars. Render-only: takes a `&UiPalette`, never mutates `Model`.

use crate::ui::theme::{Role, UiPalette};
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding};

/// A rounded card block with a solid surface background and an active or muted
/// border, padded `Padding::symmetric(2, 1)` (double horizontal padding since
/// terminal cells are roughly 2x taller than wide).
pub fn card_block<'a>(title: Option<&'a str>, focused: bool, palette: &UiPalette) -> Block<'a> {
    let border_style = if focused {
        palette.style(Role::BorderFocus)
    } else {
        palette.style(Role::Border)
    };
    let mut block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border_style)
        .style(palette.style(Role::Surface))
        .padding(Padding::symmetric(2, 1));
    if let Some(t) = title {
        block = block.title(Span::styled(t, palette.style(Role::Accent)));
    }
    block
}

/// Renders a scannable keycap command bar, e.g. `[↑↓] Move   [Enter] Select   [Esc] Back`.
/// Keys are rendered in bold `accent`, labels in `text_secondary`.
pub fn keycap_bar<'a>(items: &'a [(&'a str, &'a str)], palette: &UiPalette) -> Line<'a> {
    let mut spans: Vec<Span<'a>> = Vec::with_capacity(items.len());
    for (i, (key, label)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("   ", palette.style(Role::Muted)));
        }
        spans.push(Span::styled(
            format!("[{key}]"),
            palette.style(Role::Accent).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(" {label} "),
            palette.style(Role::Secondary),
        ));
    }
    Line::from(spans)
}

/// A clean horizontal attribute meter: `███████░░░░`.
pub fn meter_bar(value: u8, max: u8, width: usize, palette: &UiPalette) -> Span {
    let max = max.max(1);
    let filled = ((value as usize).min(max as usize) * width) / max as usize;
    let filled = filled.min(width);
    let empty = width.saturating_sub(filled);
    let bar: String = std::iter::repeat("█")
        .take(filled)
        .chain(std::iter::repeat("░").take(empty))
        .collect();
    Span::styled(bar, palette.style(Role::Accent))
}
