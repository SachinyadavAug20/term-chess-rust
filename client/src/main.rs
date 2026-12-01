use std::io;

use termchess::app::App;
use termchess::config::{load_config, show_config};

fn main() -> io::Result<()> {
    let config = load_config().map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;

    if std::env::args().any(|a| a == "--show-config") {
        show_config(&config);
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter("termchess=info,warn")
        .init();

    let app = App::new(config);
    let runtime =
        tokio::runtime::Runtime::new().map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    let mut guard = termchess::app::TerminalGuard::new()?;
    runtime.block_on(app.run(&mut guard))
}
