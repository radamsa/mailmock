use serde::{Deserialize, Serialize};
use std::fmt;

/// Identifies a mail account as `local@domain`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AccountId {
    pub domain: String,
    pub local: String,
}

impl AccountId {
    pub fn new(domain: impl Into<String>, local: impl Into<String>) -> Self {
        Self {
            domain: domain.into(),
            local: local.into(),
        }
    }

    /// Parse a full address `local@domain`. Fails if there is no `@` or the
    /// parts are empty.
    pub fn from_address(address: &str) -> Result<Self, InvalidAccount> {
        let (local, domain) = address.rsplit_once('@').ok_or(InvalidAccount::MissingAt)?;
        if local.is_empty() || domain.is_empty() {
            return Err(InvalidAccount::EmptyPart);
        }
        Ok(Self::new(domain, local))
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.local, self.domain)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum InvalidAccount {
    #[error("account address must contain '@'")]
    MissingAt,
    #[error("account local part and domain must be non-empty")]
    EmptyPart,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_address() {
        let id = AccountId::from_address("alice@example.com").unwrap();
        assert_eq!(id.local, "alice");
        assert_eq!(id.domain, "example.com");
        assert_eq!(id.to_string(), "alice@example.com");
    }

    #[test]
    fn rejects_missing_at() {
        assert_eq!(
            AccountId::from_address("alice").unwrap_err(),
            InvalidAccount::MissingAt
        );
    }

    #[test]
    fn rejects_empty_part() {
        assert_eq!(
            AccountId::from_address("@example.com").unwrap_err(),
            InvalidAccount::EmptyPart
        );
    }

    #[test]
    fn supports_unicode() {
        let id = AccountId::from_address("müller@bücher.de").unwrap();
        assert_eq!(id.local, "müller");
        assert_eq!(id.domain, "bücher.de");
    }
}
