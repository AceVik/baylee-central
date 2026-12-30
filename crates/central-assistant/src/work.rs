//! What a job works on: a player's ask, or an administrator's words about
//! the AI players (`docs/website/assistant.md` §"Drafts for AI players"). Both share
//! the desk's budgets, its call and its log line; neither can be polled as
//! the other.

use crate::prompt::{self, Prompt};
use crate::{Catalog, drafts, read};
use central_api::admin::ai::draft::Drafts;
use central_api::assistant::{Answer, Ask, Cause, Declined, Language, Task};
use central_identity::AssistantDraftAsk as DraftAsk;

/// A job's work.
pub(crate) enum Work {
    /// A player's ask, its notes in the language.
    Player(Ask, Language),
    /// An administrator's words with what Central holds of the AI players.
    Drafts(Box<DraftAsk>),
}

/// What a job found.
pub(crate) enum Found {
    Answer(Answer),
    Drafts(Drafts),
}

const fn task_word(task: Task) -> &'static str {
    match task {
        Task::Search => "search",
        Task::Table | Task::TableLoops => "table",
        Task::Room => "room",
        Task::RoomSteps => "room_steps",
        Task::ZoneHelp => "zone_help",
        Task::GameLog => "game_log",
        Task::LogExplanation => "log_explanation",
        Task::BugReview => "bug_review",
        Task::Deck => "deck",
        Task::DeckLink => "deck_link",
        Task::Other => "other",
    }
}

impl Work {
    /// The task whose limits it has: drafts may hold a deck list and a
    /// prompt, so they have a deck's.
    pub(crate) const fn task(&self) -> Task {
        match self {
            Self::Player(ask, _) => ask.task(),
            Self::Drafts(_) => Task::Deck,
        }
    }

    /// Its word in the log line.
    pub(crate) const fn word(&self) -> &'static str {
        match self {
            Self::Player(ask, _) => task_word(ask.task()),
            Self::Drafts(_) => "ai_drafts",
        }
    }

    /// What the model is told, or why it cannot be asked.
    pub(crate) fn prompt(&self, catalog: Option<&dyn Catalog>) -> Result<Prompt, Declined> {
        match self {
            Self::Player(ask, language) => prompt::prepare(ask, *language, catalog),
            Self::Drafts(ask) => drafts::prepare(ask).ok_or(Declined::NotOffered),
        }
    }

    /// The model's `text`, read as this work's closed shape and checked;
    /// none if it is not one.
    pub(crate) fn read(&self, text: &str, catalog: Option<&dyn Catalog>) -> Option<Found> {
        match self {
            Self::Player(ask, language) => read::answer(ask, text)
                .and_then(|answer| crate::evidence::authorize(answer, ask, catalog))
                .map(|answer| Found::Answer(read::said(answer, ask, *language))),
            Self::Drafts(ask) => drafts::read(ask, text).map(Found::Drafts),
        }
    }

    /// Why `text` is no answer.
    pub(crate) fn why(&self, text: &str) -> Cause {
        match self {
            Self::Player(ask, _) => read::why(ask, text),
            Self::Drafts(_) => Cause::Unreadable,
        }
    }
}
