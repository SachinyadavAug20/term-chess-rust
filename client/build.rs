fn main() {
    let default = std::env::var("TERMCHESS_DEFAULT_SERVER_URL")
        .unwrap_or_else(|_| "wss://termchess.fly.dev/ws".to_string());
    println!("cargo:rustc-env=DEFAULT_SERVER_URL={default}");
    println!("cargo:rerun-if-env-changed=TERMCHESS_DEFAULT_SERVER_URL");
}
