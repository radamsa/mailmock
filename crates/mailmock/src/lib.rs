pub mod config;
pub mod standalone;

pub use config::{Config, ConfigError};

/// Initialize a `tracing` subscriber from the `RUST_LOG` env var, falling back
/// to a sensible default. Idempotent-guarded for tests.
pub fn init_logging() {
    use tracing_subscriber::EnvFilter;

    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,mailmock=debug"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}
