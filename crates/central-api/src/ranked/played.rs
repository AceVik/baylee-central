//! What the official gateway is told of a person's own finished matches, so
//! that person finds them in the replay list there
//! ([`HostRequest::Played`](super::HostRequest::Played)).

use super::{Id, ai::AiKind};
use serde::{Deserialize, Serialize};

/// Matches in one answer, newest first; an older one is asked for with
/// `before`.
pub const PLAYED_PAGE: usize = 512;

/// One finished match of the person whose session was presented.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct PlayedMatch {
    /// The host's own engine game.
    pub game: Id,
    /// The seat the person played, 0 or 1.
    pub seat: u8,
    /// Who sat opposite.
    pub opponent: PlayedOpponent,
}

/// The opponent, by the public profile both players saw at the table: no
/// account ID, rating or deck.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct PlayedOpponent {
    /// Public display name if set.
    pub name: Option<String>,
    /// Public discriminator if set.
    pub tag: Option<u32>,
    /// What plays an AI account; absent for a person.
    pub ai: Option<AiKind>,
}

#[cfg(test)]
mod tests {
    use super::{PLAYED_PAGE, PlayedMatch, PlayedOpponent};
    use crate::ranked::{HostRequest, HostResponse, SeatProof, ai::AiKind};

    fn game(name: &str) -> PlayedMatch {
        PlayedMatch {
            game: [255; 16],
            seat: 1,
            opponent: PlayedOpponent {
                name: Some(name.into()),
                tag: Some(u32::MAX),
                ai: Some(AiKind::Model),
            },
        }
    }

    /// The question and its answer are variants of their own, so no older
    /// request changes its bytes; a Central built before it refuses it.
    #[test]
    fn the_question_and_its_answer_round_trip() {
        let ask = HostRequest::Played {
            proof: SeatProof::from_bytes([7; 16]),
            before: Some([1; 16]),
        };
        let bytes = crate::encode(&ask).unwrap();
        assert!(bytes.starts_with(b"{\"played\":{\"proof\":"));
        assert_eq!(crate::decode::<HostRequest>(&bytes).unwrap(), ask);
        let answer = HostResponse::Played {
            matches: vec![game("Synthetic")],
            more: false,
        };
        let bytes = crate::encode(&answer).unwrap();
        assert_eq!(crate::decode::<HostResponse>(&bytes).unwrap(), answer);
    }

    /// The session is in the bytes that carry it and in nothing that is
    /// printed of them: a log line or a panic says `[REDACTED]`. The wire's
    /// own `Request`, which holds this one, cannot be printed at all.
    #[test]
    fn the_session_is_never_printed() {
        let ask = HostRequest::Played {
            proof: SeatProof::from_bytes([0xa7; 16]),
            before: None,
        };
        for printed in [format!("{ask:?}"), format!("{ask:#?}")] {
            assert!(printed.contains("[REDACTED]"), "{printed}");
            for form in ["167", "a7a7", "A7A7", "0xa7"] {
                assert!(!printed.contains(form), "{printed}");
            }
        }
    }

    /// A full page of the longest names fits one message with room to spare.
    #[test]
    fn a_full_page_fits_the_wire() {
        let longest = "x".repeat(16);
        assert!(crate::profile::valid_display_name(&longest));
        assert!(!crate::profile::valid_display_name(&format!("{longest}x")));
        let answer = HostResponse::Played {
            matches: vec![game(&longest); PLAYED_PAGE],
            more: true,
        };
        let bytes = crate::encode(&answer).unwrap();
        assert!(bytes.len() <= crate::MAX_WIRE_BYTES / 2, "{}", bytes.len());
    }
}
