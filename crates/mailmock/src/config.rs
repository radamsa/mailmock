use std::net::SocketAddr;

/// Server-level settings.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub hostname: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            hostname: "mailmock.local".to_string(),
        }
    }
}

/// Filesystem storage root.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DataConfig {
    pub root: String,
}

impl Default for DataConfig {
    fn default() -> Self {
        Self {
            root: "./data".to_string(),
        }
    }
}

/// A single listener (TCP or TLS) for a protocol.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListenerConfig {
    pub enabled: bool,
    pub bind: String,
    pub port: u16,
    pub tls_port: u16,
    pub implicit_tls: bool,
}

impl Default for ListenerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bind: "127.0.0.1".to_string(),
            port: 0,
            tls_port: 0,
            implicit_tls: false,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImapConfig {
    #[serde(flatten)]
    pub listener: ListenerConfig,
}

impl Default for ImapConfig {
    fn default() -> Self {
        Self {
            listener: ListenerConfig {
                port: 143,
                tls_port: 993,
                ..ListenerConfig::default()
            },
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pop3Config {
    #[serde(flatten)]
    pub listener: ListenerConfig,
}

impl Default for Pop3Config {
    fn default() -> Self {
        Self {
            listener: ListenerConfig {
                port: 110,
                tls_port: 995,
                ..ListenerConfig::default()
            },
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SmtpConfig {
    #[serde(flatten)]
    pub listener: ListenerConfig,
    pub submission_port: u16,
}

impl Default for SmtpConfig {
    fn default() -> Self {
        Self {
            listener: ListenerConfig {
                port: 25,
                tls_port: 465,
                ..ListenerConfig::default()
            },
            submission_port: 587,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CaldavConfig {
    #[serde(flatten)]
    pub listener: ListenerConfig,
}

impl Default for CaldavConfig {
    fn default() -> Self {
        Self {
            listener: ListenerConfig {
                port: 8080,
                tls_port: 8443,
                ..ListenerConfig::default()
            },
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct TlsConfig {
    pub certificate: String,
    pub private_key: String,
    pub min_version: String,
}

impl Default for TlsConfig {
    fn default() -> Self {
        Self {
            certificate: "./cert/server.crt".to_string(),
            private_key: "./cert/server.key".to_string(),
            min_version: "TLS1.2".to_string(),
        }
    }
}

/// TLS endpoint advertisement behavior for AUTH mechanisms.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthConfig {
    /// Whether plaintext-password mechanisms (PLAIN/LOGIN) may be used on
    /// unencrypted channels. When disabled, these are only offered over TLS.
    pub allow_plain_on_unencrypted: bool,
    pub allow_anonymous: bool,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            allow_plain_on_unencrypted: true,
            allow_anonymous: false,
        }
    }
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DebugConfig {
    pub protocol_transcript: bool,
    pub log_auth: bool,
}

impl Default for DebugConfig {
    fn default() -> Self {
        Self {
            protocol_transcript: true,
            log_auth: false,
        }
    }
}

/// Full server configuration, driven by TOML.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: ServerConfig,
    pub data: DataConfig,
    pub imap: ImapConfig,
    pub pop3: Pop3Config,
    pub smtp: SmtpConfig,
    pub caldav: CaldavConfig,
    pub tls: TlsConfig,
    pub auth: AuthConfig,
    pub debug: DebugConfig,
}

impl Config {
    /// Load and validate configuration from a TOML string.
    pub fn from_toml_str(input: &str) -> Result<Self, ConfigError> {
        let config: Config = toml::from_str(input).map_err(ConfigError::Parse)?;
        config.validate()?;
        Ok(config)
    }

    /// Load and validate configuration from a file path.
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self, ConfigError> {
        let contents = std::fs::read_to_string(path).map_err(ConfigError::Io)?;
        Self::from_toml_str(&contents)
    }

    /// Enforce cross-field invariants. Returns a descriptive error on failure.
    pub fn validate(&self) -> Result<(), ConfigError> {
        self.validate_listener("imap", &self.imap.listener)?;
        self.validate_listener("pop3", &self.pop3.listener)?;
        self.validate_listener("smtp", &self.smtp.listener)?;
        self.validate_listener("caldav", &self.caldav.listener)?;

        if self.server.hostname.trim().is_empty() {
            return Err(ConfigError::Validation(
                "server.hostname must not be empty".to_string(),
            ));
        }
        if self.data.root.trim().is_empty() {
            return Err(ConfigError::Validation(
                "data.root must not be empty".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_listener(&self, name: &str, listener: &ListenerConfig) -> Result<(), ConfigError> {
        if !listener.enabled {
            return Ok(());
        }
        if listener.port == 0 {
            return Err(ConfigError::Validation(format!(
                "{name}.port must be non-zero when enabled"
            )));
        }
        if self.tls.enabled_for(name) && listener.tls_port == 0 {
            return Err(ConfigError::Validation(format!(
                "{name}.tls_port must be non-zero when TLS is configured"
            )));
        }
        let _: SocketAddr = format!("{}:{}", listener.bind, listener.port)
            .parse()
            .map_err(|_| {
                ConfigError::Validation(format!("{name}.bind/port is not a valid socket address"))
            })?;
        Ok(())
    }
}

impl TlsConfig {
    fn enabled_for(&self, _name: &str) -> bool {
        // TLS files exist by default; concrete existence is checked elsewhere.
        !self.certificate.is_empty() && !self.private_key.is_empty()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to parse configuration: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("configuration validation failed: {0}")]
    Validation(String),
    #[error("failed to read configuration file: {0}")]
    Io(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_load_without_errors() {
        let config = Config::default();
        config.validate().unwrap();
    }

    #[test]
    fn parses_minimal_toml() {
        let config = Config::from_toml_str("").unwrap();
        assert_eq!(config.server.hostname, "mailmock.local");
        assert_eq!(config.imap.listener.port, 143);
    }

    #[test]
    fn parses_partial_toml_with_overrides() {
        let input = r#"
[server]
hostname = "mailmock.test"

[imap]
enabled = false
"#;
        let config = Config::from_toml_str(input).unwrap();
        assert_eq!(config.server.hostname, "mailmock.test");
        assert!(!config.imap.listener.enabled);
    }

    #[test]
    fn rejects_empty_hostname() {
        let err = Config::from_toml_str("[server]\nhostname = \"  \"\n").unwrap_err();
        assert!(matches!(err, ConfigError::Validation(_)));
    }

    #[test]
    fn rejects_unknown_field() {
        let err = Config::from_toml_str("[server]\nbogus = 1\n").unwrap_err();
        assert!(matches!(err, ConfigError::Parse(_)));
    }

    #[test]
    fn rejects_zero_port_when_enabled() {
        let err = Config::from_toml_str("[imap]\nport = 0\n").unwrap_err();
        assert!(matches!(err, ConfigError::Validation(_)));
    }

    #[test]
    fn allows_zero_port_when_disabled() {
        let input = "[imap]\nenabled = false\nport = 0\n";
        assert!(Config::from_toml_str(input).is_ok());
    }
}
