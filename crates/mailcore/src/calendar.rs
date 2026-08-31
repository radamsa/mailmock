use crate::account::AccountId;

/// Identifier of a calendar owned by an account.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CalendarId {
    pub account: AccountId,
    pub name: String,
}

impl CalendarId {
    pub fn new(account: AccountId, name: impl Into<String>) -> Self {
        Self {
            account,
            name: name.into(),
        }
    }
}

/// Identifier of a single resource (`.ics` object) within a calendar.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CalendarResourceId {
    pub calendar: CalendarId,
    pub name: String,
}

impl CalendarResourceId {
    pub fn new(calendar: CalendarId, name: impl Into<String>) -> Self {
        Self {
            calendar,
            name: name.into(),
        }
    }
}

/// A calendar resource with its content.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarResource {
    pub id: CalendarResourceId,
    pub etag: String,
    pub data: Vec<u8>,
}
