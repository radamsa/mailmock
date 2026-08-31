use mailmock::{init_logging, Config};

fn main() {
    init_logging();
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "mailmock.toml".to_string());
    let config = Config::from_file(&path)?;
    tracing::info!(
        hostname = %config.server.hostname,
        data_root = %config.data.root,
        "loaded configuration"
    );
    Ok(())
}
