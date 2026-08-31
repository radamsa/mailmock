use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// IMAP/application flags. System flags are protocol-defined; keywords are
/// client-defined and stored verbatim (may contain UTF-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Flag {
    System(SystemFlag),
    Keyword(String),
}

impl Flag {
    /// Wire/string form of the flag (e.g. `\Seen` or a raw keyword).
    pub fn as_str(&self) -> String {
        match self {
            Flag::System(f) => f.as_str().to_string(),
            Flag::Keyword(k) => k.clone(),
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        match s {
            "\\Seen" => Some(Flag::System(SystemFlag::Seen)),
            "\\Answered" => Some(Flag::System(SystemFlag::Answered)),
            "\\Flagged" => Some(Flag::System(SystemFlag::Flagged)),
            "\\Deleted" => Some(Flag::System(SystemFlag::Deleted)),
            "\\Draft" => Some(Flag::System(SystemFlag::Draft)),
            "\\Recent" => Some(Flag::System(SystemFlag::Recent)),
            other => Some(Flag::Keyword(other.to_string())),
        }
    }
}

impl Serialize for Flag {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_str())
    }
}

impl<'de> Deserialize<'de> for Flag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Flag::from_str(&s).ok_or_else(|| serde::de::Error::custom("unknown flag"))
    }
}

/// Well-known system flags as defined by IMAP4rev2 (RFC 9051).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SystemFlag {
    Seen,
    Answered,
    Flagged,
    Deleted,
    Draft,
    Recent,
}

impl SystemFlag {
    /// The wire form as used in metadata and protocol responses, e.g. `\Seen`.
    pub fn as_str(self) -> &'static str {
        match self {
            SystemFlag::Seen => "\\Seen",
            SystemFlag::Answered => "\\Answered",
            SystemFlag::Flagged => "\\Flagged",
            SystemFlag::Deleted => "\\Deleted",
            SystemFlag::Draft => "\\Draft",
            SystemFlag::Recent => "\\Recent",
        }
    }
}

impl Flag {
    pub fn is_seen(&self) -> bool {
        matches!(self, Flag::System(SystemFlag::Seen))
    }

    pub fn is_deleted(&self) -> bool {
        matches!(self, Flag::System(SystemFlag::Deleted))
    }
}

/// An ordered collection of flags with no duplicates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageFlags {
    flags: Vec<Flag>,
}

impl MessageFlags {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains(&self, flag: &Flag) -> bool {
        self.flags.contains(flag)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Flag> {
        self.flags.iter()
    }

    pub fn len(&self) -> usize {
        self.flags.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flags.is_empty()
    }

    pub fn is_seen(&self) -> bool {
        self.flags.iter().any(Flag::is_seen)
    }

    pub fn is_deleted(&self) -> bool {
        self.flags.iter().any(Flag::is_deleted)
    }

    /// Add a flag if not already present.
    pub fn add(&mut self, flag: Flag) {
        if !self.flags.contains(&flag) {
            self.flags.push(flag);
        }
    }

    /// Remove a flag if present. Returns whether it was present.
    pub fn remove(&mut self, flag: &Flag) -> bool {
        let before = self.flags.len();
        self.flags.retain(|f| f != flag);
        self.flags.len() != before
    }
}

impl FromIterator<Flag> for MessageFlags {
    fn from_iter<I: IntoIterator<Item = Flag>>(iter: I) -> Self {
        let mut flags = Vec::new();
        for flag in iter {
            if !flags.contains(&flag) {
                flags.push(flag);
            }
        }
        Self { flags }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_flags() {
        let f = MessageFlags::from_iter([
            Flag::System(SystemFlag::Seen),
            Flag::System(SystemFlag::Seen),
            Flag::Keyword("abc".to_string()),
        ]);
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn add_is_idempotent() {
        let mut f = MessageFlags::new();
        f.add(Flag::System(SystemFlag::Seen));
        f.add(Flag::System(SystemFlag::Seen));
        assert_eq!(f.len(), 1);
        assert!(f.is_seen());
    }

    #[test]
    fn remove_returns_whether_present() {
        let mut f = MessageFlags::from_iter([Flag::System(SystemFlag::Deleted)]);
        assert!(f.remove(&Flag::System(SystemFlag::Deleted)));
        assert!(!f.remove(&Flag::System(SystemFlag::Deleted)));
        assert!(!f.is_deleted());
    }

    #[test]
    fn system_flag_wire_form() {
        assert_eq!(SystemFlag::Seen.as_str(), "\\Seen");
        assert_eq!(SystemFlag::Flagged.as_str(), "\\Flagged");
    }
}
