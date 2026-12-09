//! Interactive in-TUI `man(1)`-style pager plus the `--man` CLI manual.
//!
//! The same source text feeds both the full-screen TUI pager (opened with `m`
//! or `?` from any screen) and `termchess --man` on the command line.

use crate::ui::theme::{Role, UiPalette};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Widget};

/// The full manual source text. Shared by the TUI pager and `--man`.
pub fn manual_text() -> String {
    let mut out = String::new();
    out.push_str(
        "TERMCHESS(1)                    Terminal Chess Manual                    TERMCHESS(1)\n\n",
    );
    out.push_str("NAME\n");
    out.push_str("    termchess - flagship terminal chess TUI with 16x16 HD pixel-art board\n\n");
    out.push_str("SYNOPSIS\n");
    out.push_str("    termchess [--server URL] [--username NAME] [--offline] [--no-splash]\n");
    out.push_str("              [--reduced-motion] [--ascii] [--color auto|never|always]\n");
    out.push_str("              [--pieces hd|pixel|unicode|ascii] [--engine UCI-BINARY]\n");
    out.push_str("              [--manual-connect] [--show-config] [--man]\n\n");
    out.push_str("DESCRIPTION\n");
    out.push_str("    termchess is a keyboard-driven chess TUI built on ratatui. It renders a\n");
    out.push_str("    crisp 16x16 HD pixel-art board (with half-block and block-art fallbacks)\n");
    out.push_str("    on a zero-lag event loop: idle screens stay at 0 redraws per second and\n");
    out.push_str("    mouse moves never re-encode the board image.\n\n");
    out.push_str("    Screens: Connect, Lobby, Match. Launch with --offline to play instantly\n");
    out.push_str("    against a local bot with no server or network required.\n\n");
    out.push_str("CONTROLS (KEYBOARD)\n");
    out.push_str(
        "    [Arrows / hjkl]  Move cursor          [a-h][1-8]   Type destination square\n",
    );
    out.push_str("    [Enter]          Select / move        [f]          Flip board orientation\n");
    out.push_str("    [s]              Cycle board skin     [v]          Cycle piece art\n");
    out.push_str("    [e]              Toggle material bar  [z]          Zen mode\n");
    out.push_str("    [m] / [?]        Open this manual     [^K] / [:]   Command palette\n");
    out.push_str(
        "    [b]              Open browser hub     [q]          Quit (confirm on match)\n",
    );
    out.push_str(
        "    [r]              Rematch              [i]          Inspect board (game over)\n",
    );
    out.push_str(
        "    [ / ]            Scrub history (review) [Esc]      Return to live / close\n\n",
    );
    out.push_str("CONTROLS (MOUSE)\n");
    out.push_str("    Click a square to select/move. Click board UI chrome to focus panels.\n");
    out.push_str("    Mouse wheel scrolls lists and the manual pager.\n\n");
    out.push_str("PIECE ART & SKINS\n");
    out.push_str("    Piece styles: hd (16x16 pixel art), pixel (block art), unicode, ascii.\n");
    out.push_str(
        "    Board skins: Tournament Green, Walnut Wood, Midnight Slate, High-Contrast.\n",
    );
    out.push_str("    Cycle pieces with `v`, skins with `s`, or set defaults in the browser\n");
    out.push_str("    gallery (saved to ~/.config/termchess/config.toml).\n\n");
    out.push_str("GAME MODES & LEGENDS\n");
    out.push_str("    Quick Match: pick a time control (1+0, 3+0, 5+0, 10+0, 20+0) and queue.\n");
    out.push_str("    Play vs Legend: face a historical grandmaster (Carlsen, Fischer, Tal,\n");
    out.push_str("    Karpov, Kasparov, Morphy, Capablanca, Alekhine, etc.) offline.\n");
    out.push_str("    Friend Rooms: create or join a 6-code private room.\n\n");
    out.push_str("OFFLINE & UCI ENGINES\n");
    out.push_str("    --offline plays a local bot. --engine points at an external UCI binary.\n");
    out.push_str("    Games auto-save as PGN to ~/.local/share/termchess/games/.\n\n");
    out.push_str("COMMAND PALETTE\n");
    out.push_str("    Open with `Ctrl+K` or `:`. Commands: skin, pieces, flip, zen, vfx,\n");
    out.push_str("    manual, browser, save-pgn, copy-fen, rematch, resign, lobby, quit.\n\n");
    out.push_str("FILES & CONFIG\n");
    out.push_str("    ~/.config/termchess/config.toml   persisted preferences (skin, pieces,\n");
    out.push_str("    reduced motion, splash, eval bar, bell).\n");
    out.push_str("    ~/.local/share/termchess/games/   archived PGN games.\n\n");
    out.push_str("BUGS\n");
    out.push_str("    Report issues at https://github.com/Kilo-Org/kilocode/issues\n\n");
    out
}

/// Pager state for the in-TUI manual.
#[derive(Debug, Clone)]
pub struct ManualModel {
    /// Whether the manual modal is open.
    pub open: bool,
    /// Wrapped manual lines.
    lines: Vec<String>,
    /// Vertical scroll offset (line index of the top visible line).
    scroll: usize,
    /// Active search query (None when not searching).
    search: Option<String>,
    /// Line indices that match the current search.
    matches: Vec<usize>,
    /// Index into `matches` of the highlighted match.
    cur_match: usize,
}

impl ManualModel {
    pub fn new() -> Self {
        Self {
            lines: manual_text().lines().map(|l| l.to_string()).collect(),
            open: false,
            scroll: 0,
            search: None,
            matches: Vec::new(),
            cur_match: 0,
        }
    }

    /// Open the pager at the top.
    pub fn open(&mut self) {
        self.open = true;
        self.scroll = 0;
        self.search = None;
        self.matches.clear();
        self.cur_match = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Total number of rendered lines.
    pub fn total_lines(&self) -> usize {
        self.lines.len()
    }

    /// Scroll by `delta` lines (positive = down). Clamped to [0, total].
    pub fn scroll_by(&mut self, delta: isize) {
        if delta < 0 {
            self.scroll = self.scroll.saturating_sub((-delta) as usize);
        } else {
            self.scroll = (self.scroll + delta as usize).min(self.lines.len());
        }
    }

    pub fn page_down(&mut self) {
        self.scroll_by(20);
    }

    pub fn page_up(&mut self) {
        self.scroll_by(-20);
    }

    pub fn goto_top(&mut self) {
        self.scroll = 0;
    }

    pub fn goto_bottom(&mut self) {
        self.scroll = self.lines.len();
    }

    /// Start a `/` search with the given initial query.
    pub fn search_start(&mut self, query: String) {
        self.search = Some(query);
        self.rebuild_matches();
    }

    pub fn search_char(&mut self, ch: char) {
        if let Some(q) = self.search.as_mut() {
            q.push(ch);
            self.rebuild_matches();
        }
    }

    pub fn search_backspace(&mut self) {
        if let Some(q) = self.search.as_mut() {
            q.pop();
            if q.is_empty() {
                self.search = None;
            }
            self.rebuild_matches();
        }
    }

    pub fn search_cancel(&mut self) {
        self.search = None;
        self.matches.clear();
        self.cur_match = 0;
    }

    pub fn search_next(&mut self) {
        if self.matches.is_empty() {
            return;
        }
        self.cur_match = (self.cur_match + 1) % self.matches.len();
        self.scroll = self.matches[self.cur_match];
    }

    pub fn search_prev(&mut self) {
        if self.matches.is_empty() {
            return;
        }
        self.cur_match = (self.cur_match + self.matches.len() - 1) % self.matches.len();
        self.scroll = self.matches[self.cur_match];
    }

    pub fn has_search(&self) -> bool {
        self.search.is_some()
    }

    pub fn search_query(&self) -> String {
        self.search.as_deref().unwrap_or("").to_string()
    }

    fn rebuild_matches(&mut self) {
        self.matches.clear();
        self.cur_match = 0;
        let q = match self.search.as_deref() {
            Some(q) if !q.is_empty() => q,
            _ => return,
        };
        let ql = q.to_ascii_lowercase();
        for (i, line) in self.lines.iter().enumerate() {
            if line.to_ascii_lowercase().contains(&ql) {
                self.matches.push(i);
            }
        }
    }

    /// Whether line `i` contains the active search query.
    pub fn line_matches(&self, i: usize) -> bool {
        self.matches.contains(&i)
    }

    /// Lines visible starting at `scroll`, capped by `viewport` height.
    pub fn visible_lines(&self, viewport: usize) -> Vec<&str> {
        let end = (self.scroll + viewport).min(self.lines.len());
        self.lines[self.scroll..end]
            .iter()
            .map(String::as_str)
            .collect()
    }
}

impl Default for ManualModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Render the manual pager full-screen over `area`.
pub fn render_manual(
    buf: &mut Buffer,
    area: Rect,
    manual: &ManualModel,
    theme: &UiPalette,
    viewport_h: u16,
) {
    use ratatui::style::Color;

    let match_hl = theme
        .style(Role::Fg)
        .add_modifier(Modifier::BOLD)
        .bg(Color::Rgb(0x2A, 0x31, 0x42));

    Clear.render(area, buf);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.style(Role::BorderFocus))
        .title(Span::styled(
            " TERMCHESS(1) ",
            theme.style(Role::Accent).add_modifier(Modifier::BOLD),
        ))
        .padding(Padding::symmetric(2, 1));
    let inner = block.inner(area);
    block.render(area, buf);

    let visible = manual.visible_lines(viewport_h as usize);
    let mut yy = inner.top();
    for line in &visible {
        if yy >= inner.bottom() {
            break;
        }
        let is_match = manual.line_matches(manual.scroll + (yy - inner.top()) as usize);
        let mut spans: Vec<Span> = Vec::new();
        let mut x: usize = 0;
        let chars: Vec<char> = line.chars().collect();
        if manual.has_search() && !line.is_empty() {
            let q = manual.search_query().to_ascii_lowercase();
            let lower = line.to_ascii_lowercase();
            let mut pos = 0;
            while let Some(found) = lower[pos..].find(&q) {
                let abs = pos + found;
                // plain text before match
                if abs > x {
                    spans.push(Span::styled(
                        chars[x..abs].iter().collect::<String>(),
                        if is_match {
                            match_hl
                        } else {
                            theme.style(Role::Fg)
                        },
                    ));
                    x = abs;
                }
                spans.push(Span::styled(
                    chars[x..x + q.len()].iter().collect::<String>(),
                    match_hl,
                ));
                x += q.len();
                pos = x;
            }
        }
        if x < chars.len() {
            spans.push(Span::styled(
                chars[x..].iter().collect::<String>(),
                if is_match {
                    match_hl
                } else {
                    theme.style(Role::Fg)
                },
            ));
        }
        let rect = Rect {
            x: inner.left(),
            y: yy,
            width: inner.width,
            height: 1,
        };
        Line::from(spans).render(rect, buf);
        yy += 1;
    }

    // Bottom pager bar.
    let total = manual.total_lines();
    let pct = if total == 0 {
        0
    } else {
        (manual.scroll as u32 * 100) / total.max(1) as u32
    };
    let bar_line = Line::from(vec![
        Span::styled(
            format!(
                " Line {}/{} ({}%) ",
                manual.scroll.saturating_add(1),
                total,
                pct
            ),
            theme.style(Role::Secondary),
        ),
        Span::styled(
            "  [/] Search  [j/k] Scroll  [g/G] Top/Bottom  [q/Esc] Close  ",
            theme.style(Role::Muted),
        ),
    ]);
    let rect = Rect {
        x: inner.left(),
        y: inner.bottom().saturating_sub(1),
        width: inner.width,
        height: 1,
    };
    bar_line.render(rect, buf);
}
