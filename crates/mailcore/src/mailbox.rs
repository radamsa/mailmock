/// A mailbox identifier within an account. Names are UTF-8 and use the IMAP
/// hierarchy separator semantics; no ASCII-only assumptions.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MailboxId {
    pub account: crate::account::AccountId,
    pub name: String,
}

impl MailboxId {
    pub fn new(account: crate::account::AccountId, name: impl Into<String>) -> Self {
        Self {
            account,
            name: name.into(),
        }
    }
}
