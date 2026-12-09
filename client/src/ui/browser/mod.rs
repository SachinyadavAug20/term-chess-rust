//! Browser hub: tabbed Master–Detail screen for archive, openings, and gallery.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Widget};

pub mod archive;
pub mod gallery;
pub mod openings;

/// Tab identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserTab {
    #[default]
    Archive,
    Openings,
    Gallery,
}

/// Browser screen state.
#[derive(Debug, Clone, Default)]
pub struct BrowserModel {
    pub open: bool,
    pub tab: BrowserTab,
    pub archive: archive::ArchiveModel,
    pub openings: openings::OpeningsModel,
    pub gallery: gallery::GalleryModel,
}

impl BrowserModel {
    pub fn open(&mut self) {
        self.open = true;
        self.tab = BrowserTab::default();
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn tab_name(&self) -> &'static str {
        match self.tab {
            BrowserTab::Archive => "archive",
            BrowserTab::Openings => "openings",
            BrowserTab::Gallery => "gallery",
        }
    }

    pub fn cycle_tab(&mut self) {
        self.tab = match self.tab {
            BrowserTab::Archive => BrowserTab::Openings,
            BrowserTab::Openings => BrowserTab::Gallery,
            BrowserTab::Gallery => BrowserTab::Archive,
        };
    }

    pub fn prev_tab(&mut self) {
        self.tab = match self.tab {
            BrowserTab::Archive => BrowserTab::Gallery,
            BrowserTab::Openings => BrowserTab::Archive,
            BrowserTab::Gallery => BrowserTab::Openings,
        };
    }
}

/// Render the browser hub full-screen over `area`.
pub fn render_browser(
    buf: &mut Buffer,
    area: Rect,
    model: &BrowserModel,
    theme: &UiPalette,
    tick: u64,
) {
    Clear.render(area, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            format!(" browser · {} ", model.tab_name()),
            theme
                .style(Role::Accent)
                .add_modifier(ratatui::style::Modifier::BOLD),
        ))
        .padding(Padding::symmetric(2, 1));
    let inner = block.inner(area);
    block.render(area, buf);

    // Tab bar.
    let tabs = [
        ("1", "Archive", BrowserTab::Archive),
        ("2", "Openings", BrowserTab::Openings),
        ("3", "Gallery", BrowserTab::Gallery),
    ];
    let mut tab_spans: Vec<Span> = Vec::new();
    for (key, name, tab) in tabs {
        if !tab_spans.is_empty() {
            tab_spans.push(Span::styled("   ", theme.style(Role::Muted)));
        }
        let active = model.tab == tab;
        tab_spans.push(Span::styled(
            format!("[{key}] {name}"),
            if active {
                theme
                    .style(Role::Accent)
                    .add_modifier(ratatui::style::Modifier::BOLD)
            } else {
                theme.style(Role::Fg)
            },
        ));
    }
    let tab_line = Line::from(tab_spans);
    let tab_rect = Rect {
        x: inner.left(),
        y: inner.top(),
        width: inner.width,
        height: 1,
    };
    tab_line.render(tab_rect, buf);

    // Content area below tabs.
    let content = Rect {
        x: inner.left(),
        y: inner.top() + 1,
        width: inner.width,
        height: inner.height.saturating_sub(2),
    };

    match model.tab {
        BrowserTab::Archive => archive::render_archive(buf, content, &model.archive, theme, tick),
        BrowserTab::Openings => {
            openings::render_openings(buf, content, &model.openings, theme, tick)
        }
        BrowserTab::Gallery => gallery::render_gallery(buf, content, &model.gallery, theme, tick),
    }

    // Hint bar.
    let hint = Line::from(vec![
        Span::styled("1/2/3 ", theme.style(Role::Highlight)),
        Span::styled("switch tab  ", theme.style(Role::Muted)),
        Span::styled("Tab ", theme.style(Role::Highlight)),
        Span::styled("cycle  ", theme.style(Role::Muted)),
        Span::styled("Esc ", theme.style(Role::Highlight)),
        Span::styled("close", theme.style(Role::Muted)),
    ]);
    let hint_rect = Rect {
        x: inner.left(),
        y: inner.bottom().saturating_sub(1),
        width: inner.width,
        height: 1,
    };
    hint.render(hint_rect, buf);
}
