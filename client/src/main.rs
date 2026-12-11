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

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!("termchess {VERSION}");
    println!();
    println!("Terminal-native keyboard-first chess (offline-first, no WebSocket).");
    println!();
    println!("Usage: termchess [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --server <url>      WebSocket server URL (default: baked URL)");
    println!("  --username <name>   Player username");
    println!("  --color <mode>      Color mode: auto / never / always");
    println!("  --pieces <style>    Piece style: pixel / unicode / ascii / hd");
    println!("  --ascii             Force ASCII rendering");
    println!("  --offline           Boot straight into the offline Main Menu");
    println!("  --manual-connect    Stay on the connect screen until Enter");
    println!("  --engine <path>     Optional external UCI engine binary");
    println!("  --show-config       Print resolved configuration and exit");
    println!("  --version           Print version and exit");
    println!("  --help              Print this help and exit");
    println!();
    println!("Environment:");
    println!("  TERMCHESS_SERVER    WebSocket server URL");
    println!("  TERMCHESS_PREFS_PATH  Preferences file path (for tests)");
    println!();
    println!("The app boots straight into the offline Main Menu. No network is required.");
}

#[tokio::main]
async fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--version") {
        println!("termchess {VERSION}");
        return Ok(());
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return Ok(());
    }

    // --show-config is handled before any terminal initialisation.
    let show_config = args.iter().any(|a| a == "--show-config");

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

    // Initialise the terminal (raw mode + alternate screen).
    let mut guard = TerminalGuard::new()?;

    let app = App::new(config);
    // TerminalGuard::drop restores raw mode / alternate screen.
    app.run(&mut guard).await
}
