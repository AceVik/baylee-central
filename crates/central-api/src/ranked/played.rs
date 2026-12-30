//! The official gateway's finished matches for the player's own replay
//! list and for a public profile. Only the former takes a session.

use super::{Format, Id, ai::AiKind, export::Verdict};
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

/// One settled game, from the public player's side.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicPlayedMatch {
    /// The host's own engine game.
    pub game: Id,
    /// The player's seat, 0 or 1.
    pub seat: u8,
    /// UTC settlement day since 1 January 1970, as in [`crate::games::Game`].
    pub day: i64,
    /// Ranked format.
    pub format: Format,
    /// The player's result.
    pub result: Verdict,
    /// Change to the player's rating.
    pub delta: i32,
    /// The player's rating after the game.
    pub elo: i32,
    /// Who sat opposite.
    pub opponent: PublicPlayedOpponent,
}

/// All a public recording may say about the opposing seat.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicPlayedOpponent {
    /// Canonical handle only while that profile is public.
    pub handle: Option<String>,
    /// Whether an AI player held the seat.
    pub ai: bool,
}

#[cfg(test)]
mod tests {
    use super::{
        Format, PLAYED_PAGE, PlayedMatch, PlayedOpponent, PublicPlayedMatch, PublicPlayedOpponent,
        Verdict,
    };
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

    #[test]
    fn own_and_public_questions_and_answers_stay_separate() {
        let ask = br#"{"played":{"proof":[7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7],"before":null}}"#;
        let reply = br#"{"played":{"matches":[{"game":[1,1,1,1,1,1,112,1,128,1,1,1,1,1,1,1],"seat":0,"opponent":{"name":"Synthetic","tag":7,"ai":null}}],"more":false}}"#;
        let public = br#"{"public_played":{"handle":"Synthetic#0007","before":null}}"#;
        let page = br#"{"public_played":{"matches":[{"game":[1,1,1,1,1,1,112,1,128,1,1,1,1,1,1,1],"seat":1,"day":20811,"format":"standard","result":"lost","delta":-12,"elo":1700,"opponent":{"handle":null,"ai":false}}],"more":false}}"#;
        for bytes in [ask.as_slice(), public] {
            assert_eq!(
                crate::encode(&crate::decode::<HostRequest>(bytes).unwrap()).unwrap(),
                bytes
            );
        }
        for bytes in [reply.as_slice(), page] {
            assert_eq!(
                crate::encode(&crate::decode::<HostResponse>(bytes).unwrap()).unwrap(),
                bytes
            );
        }
        for extra in ["proof", "account", "limit"] {
            let mut question = serde_json::from_slice::<serde_json::Value>(public).unwrap();
            question["public_played"][extra] = serde_json::json!([]);
            assert!(serde_json::from_value::<HostRequest>(question).is_err());
        }
        for extra in ["account", "tag", "name", "kind"] {
            let mut answer = serde_json::from_slice::<serde_json::Value>(page).unwrap();
            answer["public_played"]["matches"][0]["opponent"][extra] = serde_json::json!(1);
            assert!(serde_json::from_value::<HostResponse>(answer).is_err());
        }
    }

    #[test]
    fn a_full_public_page_fits_the_wire() {
        let row = PublicPlayedMatch {
            game: [255; 16],
            seat: 1,
            day: crate::games::GameCursor::LAST_DAY,
            format: Format::Highlander,
            result: Verdict::Drawn,
            delta: i32::MIN,
            elo: i32::MIN,
            opponent: PublicPlayedOpponent {
                handle: Some(crate::profile::handle(
                    &"x".repeat(16),
                    crate::profile::MAX_TAG,
                )),
                ai: false,
            },
        };
        let page = HostResponse::PublicPlayed {
            matches: vec![row; PLAYED_PAGE],
            more: true,
        };
        let bytes = crate::encode(&page).unwrap();
        assert!(bytes.len() <= crate::MAX_WIRE_BYTES / 2);
        assert_eq!(crate::decode::<HostResponse>(&bytes).unwrap(), page);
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
