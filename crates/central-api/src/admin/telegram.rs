//! An administrator's own optional notifications. No request names an account or destination.
use serde::{Deserialize, Serialize};

/// The only supported switches, in display order. Each bit selects one event.
pub const EVENTS: [i32; 9] = [1, 2, 4, 8, 16, 32, 64, 128, 256];

/// Reads are separate from writes so a download never issues a code.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum Settings {
    /// Read the two links.
    Read,
    /// Replace the previous one-use code for this slot.
    Issue {
        /// True for a private channel, false for a direct chat.
        channel: bool,
        /// Send in German instead of English.
        german: bool,
    },
    /// Forget the destination and pending code for this slot.
    Unlink {
        /// Which slot.
        channel: bool,
    },
    /// Set all nine switches for one slot.
    Save {
        /// Which slot.
        channel: bool,
        /// Bit mask in the order of [EVENTS].
        switches: i32,
        /// Administrator's current language.
        german: bool,
    },
}

/// A linked chat. Its id is shown to its owner only, for configuring failure notices.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Private channel or direct chat.
    pub channel: bool,
    /// Telegram's signed integer in decimal.
    pub chat: String,
    /// Effective switches.
    pub switches: i32,
    /// Follows the default while true.
    pub automatic: bool,
    /// German when true, English otherwise.
    pub german: bool,
}

/// State on the administrator's page. A code is shown only once.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// Bot username obtained from Telegram.
    pub bot: String,
    /// Zero, one or both slots.
    pub targets: Vec<Target>,
    /// One-time code and whether to post it in a channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issued: Option<(String, bool)>,
}
