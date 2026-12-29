//! One error for every step: a sentence for the operator's log. It names what
//! was being done and what the system answered, never a file's contents, a
//! configuration or a token.

use std::fmt;

/// A step that did not succeed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fail {
    message: String,
    /// It may well pass by itself: something took too long, or was not reached.
    pub passing: bool,
}

impl Fail {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            passing: false,
        }
    }

    /// One that asking again later may be all it needs.
    pub fn passing(message: impl Into<String>) -> Self {
        Self {
            passing: true,
            ..Self::new(message)
        }
    }
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Fail {}

pub type Result<T> = std::result::Result<T, Fail>;

/// Says what was being done when something failed.
pub trait During<T> {
    /// The value, or `what` and the reason.
    fn during(self, what: &str) -> Result<T>;
}

impl<T, E: fmt::Display> During<T> for std::result::Result<T, E> {
    fn during(self, what: &str) -> Result<T> {
        self.map_err(|error| Fail::new(format!("{what}: {error}")))
    }
}

impl<T> During<T> for Option<T> {
    fn during(self, what: &str) -> Result<T> {
        self.ok_or_else(|| Fail::new(what))
    }
}
