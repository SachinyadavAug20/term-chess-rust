//! Tab 3: Theme & Piece Gallery Browser.

use crate::config::PieceStyle;
use crate::ui::theme::{BoardSkin, Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding, Widget};

/// Gallery model: settings previewer.
#[derive(Debug, Clone, Default)]
pub struct GalleryModel {
    pub selected: usize,
    pub scroll: usize,
    pub reduced_motion: bool,
    pub eval_bar: bool,
    pub splash: bool,
    pub bell: bool,
}

impl GalleryModel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn setting_name(&self, idx: usize) -> &'static str {
        match idx {
            0 => "Reduced Motion",
            1 => "Eval Bar",
            2 => "Splash Screen",
            3 => "Terminal Bell on Check/Move",
            _ => "Unknown",
        }
    }

    pub fn setting_value(&self, idx: usize) -> bool {
        match idx {
            0 => self.reduced_motion,
            1 => self.eval_bar,
            2 => self.splash,
            3 => self.bell,
            _ => false,
        }
    }

    pub fn toggle_setting(&mut self, idx: usize) {
        match idx {
            0 => self.reduced_motion = !self.reduced_motion,
            1 => self.eval_bar = !self.eval_bar,
            2 => self.splash = !self.splash,
            3 => self.bell = !self.bell,
            _ => {}
        }
    }
}

/// Render the gallery tab.
pub fn render_gallery(
    buf: &mut Buffer,
    area: Rect,
    model: &GalleryModel,
    theme: &UiPalette,
    _tick: u64,
) {
    let inner = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " theme & piece gallery ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .inner(area);
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " theme & piece gallery ",
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::horizontal(1))
        .render(area, buf);

    let mut yy = inner.top();
    let emit = |buf: &mut Buffer, yy: &mut u16, inner: Rect, line: Line| {
        if *yy >= inner.bottom() {
            return;
        }
        let rect = Rect {
            x: inner.left(),
            y: *yy,
            width: inner.width,
            height: 1,
        };
        line.render(rect, buf);
        *yy += 1;
    };

    emit(
        buf,
        &mut yy,
        inner,
        Line::from(Span::styled(
            "Board Skins",
            theme
                .style(Role::Highlight)
                .add_modifier(ratatui::style::Modifier::BOLD),
        )),
    );
    for skin in BoardSkin::ALL {
        let selected = model.selected == 0;
        let base = if selected {
            theme.style(Role::Accent)
        } else {
            theme.style(Role::Fg)
        };
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(vec![
                Span::styled(if selected { "▸ " } else { "  " }, base),
                Span::styled(skin.name(), base),
            ]),
        );
    }
    emit(buf, &mut yy, inner, Line::from(""));

    emit(
        buf,
        &mut yy,
        inner,
        Line::from(Span::styled(
            "Piece Styles",
            theme
                .style(Role::Highlight)
                .add_modifier(ratatui::style::Modifier::BOLD),
        )),
    );
    for style in PieceStyle::ALL {
        let selected = model.selected == 1;
        let base = if selected {
            theme.style(Role::Accent)
        } else {
            theme.style(Role::Fg)
        };
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(vec![
                Span::styled(if selected { "▸ " } else { "  " }, base),
                Span::styled(style.name(), base),
            ]),
        );
    }
    emit(buf, &mut yy, inner, Line::from(""));

    emit(
        buf,
        &mut yy,
        inner,
        Line::from(Span::styled(
            "Settings",
            theme
                .style(Role::Highlight)
                .add_modifier(ratatui::style::Modifier::BOLD),
        )),
    );
    for i in 0..4 {
        let selected = model.selected == i + 2;
        let base = if selected {
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD)
        } else {
            theme.style(Role::Fg)
        };
        let on = model.setting_value(i);
        let val = if on { "ON" } else { "off" };
        let val_color = if on {
            theme.style(Role::Success)
        } else {
            theme.style(Role::Muted)
        };
        emit(
            buf,
            &mut yy,
            inner,
            Line::from(vec![
                Span::styled(if selected { "▸ " } else { "  " }, base),
                Span::styled(model.setting_name(i), base),
                Span::styled(format!(" [{val}]"), val_color),
            ]),
        );
    }

    emit(buf, &mut yy, inner, Line::from(""));
    emit(
        buf,
        &mut yy,
        inner,
        Line::from(vec![
            Span::styled("  [Enter] Save Defaults ", theme.style(Role::Warn)),
            Span::styled(
                "→ ~/.config/termchess/config.toml",
                theme.style(Role::Muted),
            ),
        ]),
    );
}
