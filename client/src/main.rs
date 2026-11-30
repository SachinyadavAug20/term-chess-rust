fn main() {
    let version = option_env!("TERMCHESS_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    let commit = option_env!("TERMCHESS_COMMIT").unwrap_or("none");
    println!("termchess {version} ({commit})");
}
