//! TermChess TUI entry point.
//!
//! Parses CLI args, loads config, initialises the terminal (raw mode +
//! alternate screen), and runs the pure TEA app loop.
//!
//! The binary crate depends on the `termchess` library crate (declared in
//! `lib.rs`), so all module paths use `termchess::...`.

use std::io;

use termchess::app::{App, TerminalGuard};
use termchess::config::{self, load_config, ConfigError};

#[tokio::main]
async fn main() -> io::Result<()> {
    // --show-config is handled before any terminal initialisation.
    let show_config = std::env::args().any(|a| a == "--show-config");

    let config = match load_config() {
        Ok(c) => c,
        Err(ConfigError::InvalidColor) => {
            eprintln!("error: invalid --color value (expected auto/never/always)");
            std::process::exit(2);
        }
    };

    if show_config {
        config::show_config(&config);
        return Ok(());
    }

    // --man prints the formatted manual to stdout and exits.
    if std::env::args().any(|a| a == "--man") {
        print!("{}", termchess::ui::manual::manual_text());
        return Ok(());
    }

    // Initialise the terminal (raw mode + alternate screen).
    let mut guard = TerminalGuard::new()?;

    let app = App::new(config);
    // TerminalGuard::drop restores raw mode / alternate screen.
    app.run(&mut guard).await
}
