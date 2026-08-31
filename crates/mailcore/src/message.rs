use crate::flags::MessageFlags;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Globally unique message identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MessageId(pub String);

/// Per-mailbox UID allocated by storage/core (never by protocols).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MessageUid(pub u64);

impl std::fmt::Display for MessageUid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Metadata associated with a stored message, persisted as `metadata/{uid}.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MessageMetadata {
    pub uid: MessageUid,
    pub modseq: u64,
    pub flags: MessageFlags,
    pub internal_date: DateTime<Utc>,
    pub size: u64,
    pub message_id: Option<String>,
}

impl MessageMetadata {
    pub fn new(
        uid: MessageUid,
        modseq: u64,
        flags: MessageFlags,
        internal_date: DateTime<Utc>,
        size: u64,
        message_id: Option<String>,
    ) -> Self {
        Self {
            uid,
            modseq,
            flags,
            internal_date,
            size,
            message_id,
        }
    }
}

/// A message plus its metadata, returned from fetch operations.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredMessage {
    pub metadata: MessageMetadata,
    pub raw: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn metadata_serializes_and_deserializes() {
        let meta = MessageMetadata::new(
            MessageUid(42),
            17,
            MessageFlags::from_iter([crate::flags::Flag::System(crate::flags::SystemFlag::Seen)]),
            Utc.with_ymd_and_hms(2026, 8, 31, 12, 0, 0).unwrap(),
            18273,
            Some("<abc@example.com>".to_string()),
        );
        let json = serde_json::to_string(&meta).unwrap();
        let back: MessageMetadata = serde_json::from_str(&json).unwrap();
        assert_eq!(back, meta);
    }
}
