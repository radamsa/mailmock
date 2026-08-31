//! Shared error type for core domain operations.

use crate::{account::InvalidAccount, message::MessageUid};

/// Error type for core services. Protocol crates map these into their own
/// wire-level responses.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("unknown account {0}")]
    UnknownAccount(String),

    #[error("unknown mailbox: {0}")]
    UnknownMailbox(String),

    #[error("unknown message: uid {0}")]
    UnknownMessage(MessageUid),

    #[error("mailbox already exists: {0}")]
    MailboxExists(String),

    #[error("invalid account: {0}")]
    InvalidAccount(#[from] InvalidAccount),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("storage failure: {0}")]
    Storage(#[from] std::io::Error),
}
