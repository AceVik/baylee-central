//! The assistant's desk (`docs/website/assistant.md`): what answers a player's ask
//! once an administrator has set a provider.
//!
//! A job runs on its own thread, beside the request path: the ask is held
//! to its budgets (§5), the player's words go into a fenced prompt compiled
//! here (§3), one call goes to the provider in the chat-completions dialect
//! through `central-outbound` (§2), and the model's text is read as the
//! task's closed shape and checked against the ask before a poll hands it
//! out. Nothing a job holds is logged but its task, tier, outcome, duration
//! and the provider's token counts (§6).
#![forbid(unsafe_code)]

mod desk;
mod drafts;
mod evidence;
pub use evidence::{Catalog, Printing};
mod fake;
mod model;
mod prompt;
mod provider;
mod read;
mod room;
mod work;
mod zone;

pub use desk::Desk;
pub use fake::Fake;
pub use model::{Call, Model, Outbound, Reply, Transport};
