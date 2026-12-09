//! Client configuration: server URL precedence, colour/ascii flags, and
//! `--show-config` reporting.

use std::env;

/// Compile-time default server URL, baked by `build.rs` from
/// `TERMCHESS_DEFAULT_SERVER_URL` (falls back to `wss://termchess.fly.dev/ws`).
pub const DEFAULT_SERVER_URL: &str = env!("DEFAULT_SERVER_URL");
pub const FALLBACK_SERVER_URL: &str = "ws://127.0.0.1:8080/ws";

/// Source resolved for the final server URL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlSource {
    Flag,
    Env,
    Baked,
    Default,
}
impl std::fmt::Display for UrlSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UrlSource::Flag => write!(f, "flag"),
            UrlSource::Env => write!(f, "env"),
            UrlSource::Baked => write!(f, "baked"),
            UrlSource::Default => write!(f, "default"),
        }
    }
}

/// Colour behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorChoice {
    #[default]
    Auto,
    Never,
    Always,
}

impl ColorChoice {
    pub fn from_env() -> Self {
        match env::var("NO_COLOR").ok().as_deref() {
            Some(_) => ColorChoice::Never,
            None => match env::var("TERMCHESS_COLOR").ok().as_deref() {
                Some("never") => ColorChoice::Never,
                Some("always") => ColorChoice::Always,
                _ => ColorChoice::Auto,
            },
        }
    }
}

impl std::fmt::Display for ColorChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ColorChoice::Auto => write!(f, "auto"),
            ColorChoice::Never => write!(f, "never"),
            ColorChoice::Always => write!(f, "always"),
        }
    }
}

/// Piece rendering style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PieceStyle {
    Pixel,
    Unicode,
    Ascii,
    #[default]
    Hd,
}

impl PieceStyle {
    pub const ALL: [PieceStyle; 4] = [
        PieceStyle::Pixel,
        PieceStyle::Unicode,
        PieceStyle::Ascii,
        PieceStyle::Hd,
    ];

    pub fn next(&self) -> Self {
        match self {
            PieceStyle::Pixel => PieceStyle::Unicode,
            PieceStyle::Unicode => PieceStyle::Ascii,
            PieceStyle::Ascii => PieceStyle::Hd,
            PieceStyle::Hd => PieceStyle::Pixel,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            PieceStyle::Pixel => "Pixel",
            PieceStyle::Unicode => "Unicode",
            PieceStyle::Ascii => "ASCII",
            PieceStyle::Hd => "HD",
        }
    }
}

impl std::fmt::Display for PieceStyle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PieceStyle::Pixel => write!(f, "pixel"),
            PieceStyle::Unicode => write!(f, "unicode"),
            PieceStyle::Ascii => write!(f, "ascii"),
            PieceStyle::Hd => write!(f, "hd"),
        }
    }
}

/// Parsed command-line arguments (minimal manual parser).
#[derive(Debug, Clone)]
pub struct CliArgs {
    pub server: Option<String>,
    pub username: Option<String>,
    pub show_config: bool,
    pub ascii: bool,
    pub color: Option<ColorChoice>,
    pub pieces: Option<PieceStyle>,
    /// Disable all motion VFX (particles, slides, shakes, sweeps).
    pub reduced_motion: bool,
    /// Do not auto-connect on startup; stay on the connect screen until
    /// the user presses Enter.
    pub manual_connect: bool,
    /// Play fully offline against a local bot; no websocket/server needed.
    pub offline: bool,
    /// Skip the startup ASCII splash.
    pub no_splash: bool,
    /// Optional external UCI engine binary.
    pub engine: Option<String>,
}

fn parse_color(s: &str) -> Option<ColorChoice> {
    match s {
        "auto" => Some(ColorChoice::Auto),
        "never" => Some(ColorChoice::Never),
        "always" => Some(ColorChoice::Always),
        _ => None,
    }
}

fn parse_piece_style(s: &str) -> Option<PieceStyle> {
    match s {
        "pixel" => Some(PieceStyle::Pixel),
        "unicode" => Some(PieceStyle::Unicode),
        "ascii" => Some(PieceStyle::Ascii),
        "hd" => Some(PieceStyle::Hd),
        _ => None,
    }
}

pub fn parse_args() -> CliArgs {
    let mut server = None;
    let mut username = None;
    let mut show_config = false;
    let mut ascii = false;
    let mut color = None;
    let mut manual_connect = false;
    let mut offline = false;
    let mut reduced_motion = false;
    let mut pieces = None;
    let mut engine = None;
    let mut no_splash = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--show-config" => show_config = true,
            "--ascii" => ascii = true,
            "--reduced-motion" => reduced_motion = true,
            "--server" => server = args.next(),
            "--username" => username = args.next(),
            "--color" => color = args.next().as_deref().and_then(parse_color),
            "--pieces" => pieces = args.next().as_deref().and_then(parse_piece_style),
            "--engine" => engine = args.next(),
            "--manual-connect" => manual_connect = true,
            "--offline" => offline = true,
            "--no-splash" => no_splash = true,
            s if s.starts_with("--server=") => server = Some(s["--server=".len()..].to_string()),
            s if s.starts_with("--username=") => {
                username = Some(s["--username=".len()..].to_string())
            }
            s if s.starts_with("--color=") => color = parse_color(&s["--color=".len()..]),
            s if s.starts_with("--pieces=") => pieces = parse_piece_style(&s["--pieces=".len()..]),
            s if s.starts_with("--engine=") => engine = Some(s["--engine=".len()..].to_string()),
            _ => {}
        }
    }
    CliArgs {
        server,
        username,
        show_config,
        ascii,
        color,
        pieces,
        reduced_motion,
        manual_connect,
        offline,
        no_splash,
        engine,
    }
}

/// Resolved client configuration.
#[derive(Debug, Clone)]
pub struct Config {
    pub server_url: String,
    pub username: String,
    pub url_source: UrlSource,
    pub ascii: bool,
    pub color: ColorChoice,
    pub piece_style: PieceStyle,
    /// When true, all motion VFX are disabled (static highlights only).
    pub reduced_motion: bool,
    pub version: String,
    /// When true, stay on the connect screen until the user presses Enter.
    pub manual_connect: bool,
    /// Play fully offline against a local bot; no websocket/server needed.
    pub offline: bool,
    /// Skip the startup ASCII splash (also implied by --reduced-motion).
    pub no_splash: bool,
    /// Optional external UCI engine binary for the offline opponent.
    pub engine: Option<String>,
}

impl Config {
    pub fn target(&self) -> &'static str {
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        }
    }
}

/// Load configuration applying precedence:
/// `--server` > `TERMCHESS_SERVER` > `DEFAULT_SERVER_URL` (baked) >
/// `ws://127.0.0.1:8080/ws`.
pub fn load_config() -> Result<Config, ConfigError> {
    let cli = parse_args();
    let version = option_env!("TERMCHESS_VERSION")
        .unwrap_or(env!("CARGO_PKG_VERSION"))
        .to_string();

    let (server_url, url_source) = if let Some(url) = &cli.server {
        if url.is_empty() {
            (FALLBACK_SERVER_URL.to_string(), UrlSource::Default)
        } else {
            (url.clone(), UrlSource::Flag)
        }
    } else if let Ok(url) = env::var("TERMCHESS_SERVER") {
        if !url.is_empty() {
            (url, UrlSource::Env)
        } else {
            (DEFAULT_SERVER_URL.to_string(), UrlSource::Baked)
        }
    } else {
        (DEFAULT_SERVER_URL.to_string(), UrlSource::Baked)
    };

    let color = cli.color.unwrap_or_else(ColorChoice::from_env);

    let piece_style = cli.pieces.unwrap_or_default();

    // HD needs a terminal graphics protocol; fall back to pixel for
    // monochrome / headless / non-graphics terminals.
    let piece_style = if piece_style == PieceStyle::Hd
        && (color == ColorChoice::Never || std::env::var("NO_COLOR").is_ok())
    {
        PieceStyle::Pixel
    } else {
        piece_style
    };

    let username = cli.username.unwrap_or_else(|| {
        std::env::var("USER")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                let rand = (std::time::SystemTime::now()
                    .elapsed()
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
                    % 0x10000) as u16;
                format!("player_{rand:04x}")
            })
    });

    Ok(Config {
        server_url,
        username,
        url_source,
        ascii: cli.ascii,
        color,
        piece_style,
        reduced_motion: cli.reduced_motion,
        version,
        manual_connect: cli.manual_connect,
        offline: cli.offline,
        no_splash: cli.no_splash || cli.reduced_motion || cli.offline,
        engine: cli.engine,
    })
}

/// Print the `--show-config` report.
pub fn show_config(config: &Config) {
    println!("server URL: {}", config.server_url);
    println!("source: {}", config.url_source);
    println!("version: {}", config.version);
    println!("target: {}", config.target());
    println!("ascii: {}", config.ascii);
    println!("color: {}", config.color);
    println!("pieces: {}", config.piece_style);
    println!("offline: {}", config.offline);
    println!("reduced_motion: {}", config.reduced_motion);
    println!(
        "engine: {}",
        config.engine.as_deref().unwrap_or("(built-in)")
    );
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("invalid --color value (expected auto/never/always)")]
    InvalidColor,
}
