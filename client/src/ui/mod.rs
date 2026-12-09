//! UI widgets: render-only views over the `Model`.

// pub mod anim; — the parallel VFX tab's `anim` module is incomplete and does
// not compile; it is left on disk (untracked `anim/` dir moved to /tmp) and
// not wired into the build until that tab lands its fixes.
pub mod board;
pub mod chat;
pub mod components;
pub mod hd_board;
pub mod help;
pub mod history;
pub mod lobby;
pub mod pieces;
pub mod sprites_16;
pub mod status;
pub mod theme;
pub mod widgets;
