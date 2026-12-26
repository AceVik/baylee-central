//! How many chat messages were taken and how many refused, by the error the
//! sender was answered: counts for the administration, and nothing about a
//! message or who wrote it.
//!
//! They are gathered here and written once a minute, with the message that
//! comes after it, or when an administrator asks. A restart loses at most the
//! ones since the last writing.
use super::{Error, IdentityService};
use central_api::chat::ChatResponse;
use central_api::social::SocialResponse;
use central_postgres::Concerns;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// How long counts are gathered before they are written.
const GATHER: Duration = Duration::from_secs(60);

/// The counts that are not written yet.
pub(super) struct ChatCounts {
    waiting: BTreeMap<&'static str, i64>,
    written: Instant,
}

impl Default for ChatCounts {
    fn default() -> Self {
        Self {
            waiting: BTreeMap::new(),
            written: Instant::now(),
        }
    }
}

impl ChatCounts {
    /// Counts one more `answer`; everything gathered, when it is time to write.
    fn note(&mut self, answer: &'static str, now: Instant) -> Vec<(&'static str, i64)> {
        *self.waiting.entry(answer).or_default() += 1;
        if now.saturating_duration_since(self.written) < GATHER {
            return Vec::new();
        }
        self.take(now)
    }

    fn take(&mut self, now: Instant) -> Vec<(&'static str, i64)> {
        self.written = now;
        std::mem::take(&mut self.waiting).into_iter().collect()
    }
}

/// The word for the answer a sender got; none for a message that had been taken
/// before, which reaches nobody again.
fn answered(result: &Result<(SocialResponse, Concerns), Error>) -> Option<&'static str> {
    match result {
        Ok((
            SocialResponse::Chat {
                response: ChatResponse::Sent { .. },
            },
            concerns,
        )) => (!concerns.chat.is_empty()).then_some("sent"),
        Ok(_) => None,
        Err(error) => Some(match error {
            Error::Rejected => "rejected",
            Error::Unavailable => "unavailable",
            Error::Conflict => "conflict",
            Error::Busy => "busy",
            Error::TermsRequired => "terms_required",
            Error::UpdateRequired => "update_required",
        }),
    }
}

impl IdentityService {
    /// Counts what a message's sender was answered.
    pub(super) async fn count_chat(&self, result: &Result<(SocialResponse, Concerns), Error>) {
        let Some(answer) = answered(result) else {
            return;
        };
        let counts = self
            .chat_counts
            .lock()
            .map_or_default(|mut counts| counts.note(answer, Instant::now()));
        self.keep(&counts).await;
    }

    /// Writes what was gathered, so that an administrator reads all of it.
    pub(super) async fn write_chat_counts(&self) {
        let counts = self
            .chat_counts
            .lock()
            .map_or_default(|mut counts| counts.take(Instant::now()));
        self.keep(&counts).await;
    }

    /// A count that cannot be written is lost: a message was answered all the same.
    async fn keep(&self, counts: &[(&'static str, i64)]) {
        if !counts.is_empty() {
            let _ = self.store.count_chat(counts).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_gathered_for_a_minute_and_given_once() {
        const NONE: [(&str, i64); 0] = [];
        let mut counts = ChatCounts::default();
        let began = counts.written;
        assert_eq!(counts.note("sent", began), NONE);
        assert_eq!(counts.note("sent", began + Duration::from_secs(59)), NONE);
        let due = began + Duration::from_secs(60);
        assert_eq!(counts.note("busy", due), [("busy", 1), ("sent", 2)]);
        assert_eq!(counts.note("sent", due), NONE);
        assert_eq!(counts.take(due), [("sent", 1)]);
        assert_eq!(counts.take(due), NONE);
    }

    #[test]
    fn a_refusal_is_counted_by_its_word_and_a_repeated_message_not_at_all() {
        let sent = |chat: &[[u8; 16]]| {
            let mut concerns = Concerns::default();
            concerns.chat = chat.iter().copied().collect();
            Ok((
                SocialResponse::Chat {
                    response: ChatResponse::Sent {
                        id: "m".into(),
                        at: 1,
                    },
                },
                concerns,
            ))
        };
        assert_eq!(answered(&sent(&[[1; 16]])), Some("sent"));
        assert_eq!(answered(&sent(&[])), None);
        assert_eq!(answered(&Err(Error::Busy)), Some("busy"));
        assert_eq!(answered(&Err(Error::Rejected)), Some("rejected"));
    }
}
