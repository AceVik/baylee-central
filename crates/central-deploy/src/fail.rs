//! One error for every step: a sentence for the operator's log. It names what
//! was being done and what the system answered, never a file's contents, a
//! configuration or a token.

use std::any::Any;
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

/// What may pass by itself still may, whatever was being done.
impl<T, E: fmt::Display + 'static> During<T> for std::result::Result<T, E> {
    fn during(self, what: &str) -> Result<T> {
        self.map_err(|error| Fail {
            message: format!("{what}: {error}"),
            passing: (&error as &dyn Any)
                .downcast_ref::<Fail>()
                .is_some_and(|fail| fail.passing),
        })
    }
}

impl<T> During<T> for Option<T> {
    fn during(self, what: &str) -> Result<T> {
        self.ok_or_else(|| Fail::new(what))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_pass_by_itself_still_may_when_it_is_told_further() {
        let late: Result<()> = Err(Fail::passing("psql took longer than 60 s"));
        let told = late.during("the database").during("the way back");
        let told = told.unwrap_err();
        assert!(told.passing);
        assert_eq!(
            told.to_string(),
            "the way back: the database: psql took longer than 60 s"
        );
        let broken: Result<()> = Err(Fail::new("refused"));
        assert!(!broken.during("the database").unwrap_err().passing);
        let other: std::result::Result<(), _> = Err(std::io::Error::other("full"));
        assert!(!other.during("the disk").unwrap_err().passing);
        assert!(!None::<()>.during("nothing").unwrap_err().passing);
    }
}
