//! The assistant drafts changes of AI players for an administrator
//! (`docs/assistant.md` §"Drafts for AI players"). It answers in words and in
//! at most [`MAX_DRAFTS`] drafts of a closed list; it changes nothing. The
//! page shows each draft, and only the administrator's own confirmation sends
//! the request it stands for ([`Draft::request`]), with the sign-in, the
//! checks and the audit that request always has.
use super::{AiAdmin, NewAi, NewDeck, valid_hand_elo, valid_reason};
use crate::admin::{AdminRequest, AiPlayerSettings};
use crate::assistant::{Cause, Declined};
use crate::ranked::ai::setup::{DeckChanges, valid_guidance};
use crate::ranked::{Format, Id};
use serde::{Deserialize, Serialize};
use std::fmt;

/// The most characters an administrator asks with: room for a pasted deck
/// list or a prompt.
pub const MAX_WORDS_CHARS: usize = 8_000;
/// The most drafts one answer holds.
pub const MAX_DRAFTS: usize = 6;
/// The most characters the assistant says beside its drafts.
pub const MAX_SAID_CHARS: usize = 1_200;

/// An administrator's request to the assistant about AI players.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Whether it can be asked now. Answered with [`Reply::Offer`].
    Offer,
    /// Start a job. Answered with [`Reply::Asked`] or [`Reply::Declined`].
    Ask {
        /// The AI whose page it is asked from, whose prompt the assistant then
        /// reads too; none on the list.
        about: Option<Id>,
        /// What is wanted.
        words: String,
    },
    /// How a job stands.
    Poll {
        /// The job.
        job: Id,
    },
    /// Drop a job.
    Cancel {
        /// The job.
        job: Id,
    },
}

/// What was typed stays out of every log.
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Offer => "Offer",
            Self::Ask { .. } => "Ask",
            Self::Poll { .. } => "Poll",
            Self::Cancel { .. } => "Cancel",
        })
    }
}

impl Request {
    /// Whether the request is in its bounds.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Ask { words, .. } => valid_words(words),
            Self::Offer | Self::Poll { .. } | Self::Cancel { .. } => true,
        }
    }
}

/// Whether `words` may be asked with: 1 to [`MAX_WORDS_CHARS`] characters,
/// line breaks and tabs among them (a pasted list) and no other control
/// character.
#[must_use]
pub fn valid_words(words: &str) -> bool {
    !words.trim().is_empty()
        && words.chars().count() <= MAX_WORDS_CHARS
        && words
            .chars()
            .all(|c| matches!(c, '\n' | '\r' | '\t') || crate::gateway::shown_char(c))
}

/// The answers to [`Request`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    /// Whether it can be asked.
    Offer {
        /// The provider the words go to, as the page names it; empty when
        /// nothing is offered.
        provider: String,
        /// Requests the administrator's account has left today (UTC).
        left: u16,
    },
    /// A job started.
    Asked {
        /// Its handle.
        job: Id,
        /// The longest it takes before it fails.
        within_secs: u16,
    },
    /// No job started.
    Declined {
        /// Why.
        reason: Declined,
    },
    /// The job runs.
    Pending {
        /// Seconds since it started.
        secs: u16,
    },
    /// The job's checked answer.
    Done {
        /// It.
        drafts: Drafts,
        /// Requests left today.
        left: u16,
    },
    /// The job failed.
    Failed {
        /// Why.
        cause: Cause,
    },
    /// No such job of this account.
    Gone,
    /// The job is dropped.
    Cancelled,
}

/// What a model wrote stays out of every log.
impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Offer { .. } => "Offer",
            Self::Asked { .. } => "Asked",
            Self::Declined { .. } => "Declined",
            Self::Pending { .. } => "Pending",
            Self::Done { .. } => "Done",
            Self::Failed { .. } => "Failed",
            Self::Gone => "Gone",
            Self::Cancelled => "Cancelled",
        })
    }
}

/// What the assistant answers: words, drafts, or both.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drafts {
    /// What it says: one paragraph of at most [`MAX_SAID_CHARS`] characters,
    /// never a link.
    pub said: Option<String>,
    /// The drafts in the order they are meant to be confirmed.
    pub drafts: Vec<Draft>,
}

impl Drafts {
    /// Whether the answer is in its bounds and says something.
    #[must_use]
    pub fn valid(&self) -> bool {
        (self.said.is_some() || !self.drafts.is_empty())
            && self.said.as_deref().is_none_or(|said| {
                crate::assistant::one_line(said, MAX_SAID_CHARS)
                    && said.chars().all(crate::gateway::shown_char)
                    && !crate::assistant::link_shaped(said)
            })
            && self.drafts.len() <= MAX_DRAFTS
            && self.drafts.iter().all(Draft::valid)
    }
}

/// One change the assistant suggests. The list is closed: whatever a model
/// writes, it can suggest nothing that is not about AI players.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "draft", rename_all = "snake_case", deny_unknown_fields)]
pub enum Draft {
    /// A new AI, switched off.
    Create {
        /// It.
        plan: Box<NewAi>,
    },
    /// An AI's name, label and limits.
    Settings {
        /// The AI's account.
        account: Id,
        /// All of its settings, its kind and mind as they are.
        settings: AiPlayerSettings,
    },
    /// Switch an AI on or off.
    Switch {
        /// The AI's account.
        account: Id,
        /// On.
        enabled: bool,
    },
    /// A rating set by hand.
    Rating {
        /// The AI's account.
        account: Id,
        /// The format.
        format: Format,
        /// The rating.
        elo: i32,
        /// Why.
        reason: String,
    },
    /// Another deck.
    AddDeck {
        /// The AI's account.
        account: Id,
        /// The deck, always with its name.
        deck: NewDeck,
    },
    /// Put a deck into the draw or let it rest.
    InDraw {
        /// The AI's account, for the page to name it.
        account: Id,
        /// The deck.
        deck: Id,
        /// Whether matches may draw it.
        in_draw: bool,
    },
    /// The prompt.
    Guidance {
        /// The AI's account.
        account: Id,
        /// The version it was drafted from.
        base: u32,
        /// The whole prompt, or none.
        text: Option<String>,
    },
    /// What a language model may change in its decks.
    Changes {
        /// The AI's account.
        account: Id,
        /// The rules, or none.
        rules: Option<DeckChanges>,
    },
}

impl Draft {
    /// The AI it is about; none for a new one.
    #[must_use]
    pub const fn account(&self) -> Option<Id> {
        match self {
            Self::Create { .. } => None,
            Self::Settings { account, .. }
            | Self::Switch { account, .. }
            | Self::Rating { account, .. }
            | Self::AddDeck { account, .. }
            | Self::InDraw { account, .. }
            | Self::Guidance { account, .. }
            | Self::Changes { account, .. } => Some(*account),
        }
    }

    /// Whether every value is in the bounds of the request it stands for.
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Create { plan } => plan.valid(),
            Self::Settings { settings, .. } => settings.valid(),
            Self::Switch { .. } | Self::InDraw { .. } => true,
            Self::Rating { elo, reason, .. } => valid_hand_elo(*elo) && valid_reason(reason),
            Self::AddDeck { deck, .. } => deck.name.is_some() && deck.valid(),
            Self::Guidance { text, .. } => text.as_deref().is_none_or(valid_guidance),
            Self::Changes { rules, .. } => rules.as_ref().is_none_or(DeckChanges::valid),
        }
    }

    /// The request the administrator's confirmation sends.
    #[must_use]
    pub fn request(self) -> AdminRequest {
        let request = match self {
            Self::Settings { account, settings } => {
                return AdminRequest::SetAiPlayer { account, settings };
            }
            Self::Switch { account, enabled } => {
                return AdminRequest::SetAiEnabled { account, enabled };
            }
            Self::Create { plan } => AiAdmin::Create { plan },
            Self::Rating {
                account,
                format,
                elo,
                reason,
            } => AiAdmin::SetRating {
                account,
                format,
                elo,
                reason,
            },
            Self::AddDeck { account, deck } => AiAdmin::AddDeck { account, deck },
            Self::InDraw { deck, in_draw, .. } => AiAdmin::SetDeckInDraw { deck, in_draw },
            Self::Guidance {
                account,
                base,
                text,
            } => AiAdmin::SetGuidance {
                account,
                base,
                text,
            },
            Self::Changes { account, rules } => AiAdmin::SetDeckChanges { account, rules },
        };
        AdminRequest::Ai { request }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rating(elo: i32) -> Draft {
        Draft::Rating {
            account: [3; 16],
            format: Format::Standard,
            elo,
            reason: "Plays above its league.".into(),
        }
    }

    #[test]
    fn a_draft_stands_for_a_change_that_needs_the_usual_proof() {
        let all = [
            rating(1_700),
            Draft::Guidance {
                account: [3; 16],
                base: 2,
                text: Some("Play red.\nNo counterspells.".into()),
            },
            Draft::Changes {
                account: [3; 16],
                rules: None,
            },
            Draft::InDraw {
                account: [3; 16],
                deck: [4; 16],
                in_draw: false,
            },
            Draft::Switch {
                account: [3; 16],
                enabled: true,
            },
        ];
        for draft in all {
            assert!(draft.valid());
            assert_eq!(draft.account(), Some([3; 16]));
            let request = draft.request();
            assert!(request.changes());
            assert!(request.fresh());
        }
    }

    #[test]
    fn an_answer_keeps_its_bounds() {
        let said = |said: &str| Drafts {
            said: Some(said.into()),
            drafts: vec![],
        };
        assert!(said("Two of its decks are being checked.").valid());
        assert!(!Drafts::default().valid());
        for bad in [
            "",
            "one\ntwo",
            "see https://example.invalid",
            "a\u{202e}b",
            &"x".repeat(MAX_SAID_CHARS + 1),
        ] {
            assert!(!said(bad).valid());
        }
        let with = |drafts| Drafts { said: None, drafts };
        assert!(with(vec![rating(1_700); MAX_DRAFTS]).valid());
        assert!(!with(vec![rating(1_700); MAX_DRAFTS + 1]).valid());
        // Master is played for, for the assistant too.
        assert!(!with(vec![rating(2_240)]).valid());
    }

    #[test]
    fn what_is_typed_and_what_a_model_wrote_reach_no_log() {
        let ask = Request::Ask {
            about: None,
            words: "a prompt nobody else reads".into(),
        };
        assert!(ask.valid());
        assert_eq!(format!("{ask:?}"), "Ask");
        let done = Reply::Done {
            drafts: Drafts {
                said: Some("private".into()),
                drafts: vec![],
            },
            left: 1,
        };
        assert_eq!(format!("{done:?}"), "Done");
        assert!(!valid_words(" \n"));
        assert!(!valid_words("a\u{0}b"));
        assert!(!valid_words(&"x".repeat(MAX_WORDS_CHARS + 1)));
    }
}
