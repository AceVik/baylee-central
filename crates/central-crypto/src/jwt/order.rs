//! The one order an administrator's token is for: a word of a closed list, with the one
//! thing it is about and the value it gives it. A gateway carries out an order only with a
//! token that says exactly the same, so a token for one value is none for another.
use super::claims::uuid_v7;
use serde::{Deserialize, Serialize};

/// Which players the gateway accepts.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInMode {
    /// Local guests.
    Guests,
    /// Central accounts.
    Central,
    /// Both.
    Mixed,
}

/// The longest [`OrderName`].
pub const MAX_ORDER_NAME: usize = 64;
/// The longest maintenance an order may begin, in minutes.
pub const MAX_MAINTENANCE_MINUTES: u16 = 4 * 60;
/// The longest time until a maintenance begins, in minutes.
pub const MAX_MAINTENANCE_AHEAD: u16 = 24 * 60;
/// The longest time a part logs more than it does by itself, in minutes.
pub const MAX_LOG_MINUTES: u16 = 60;

/// What a gateway calls one of its settings, parts, programs or releases: 1 to
/// [`MAX_ORDER_NAME`] of `A-Z a-z 0-9 . - _`, begun with a letter or a digit. It is
/// compared and never run, and the gateway alone knows which names there are. Like every
/// claim it has no `Debug`.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct OrderName(String);

impl OrderName {
    /// The name `text` is, if it is one.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let named = text.len() <= MAX_ORDER_NAME
            && text.starts_with(|first: char| first.is_ascii_alphanumeric())
            && text
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
        named.then(|| Self(text.to_owned()))
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for OrderName {
    type Error = &'static str;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(&text).ok_or("no name")
    }
}

impl From<OrderName> for String {
    fn from(name: OrderName) -> Self {
        name.0
    }
}

/// The one order a token of [`super::Purpose::AdminOrder`] is for: what is done, and to
/// what. The ids and names are the gateway's own.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case", deny_unknown_fields)]
pub enum OrderClaim {
    /// Ban this account at the gateway.
    Ban {
        /// The account's id at the gateway.
        account: [u8; 16],
    },
    /// Lift this account's ban.
    LiftBan {
        /// The account's id at the gateway.
        account: [u8; 16],
    },
    /// Take this card out of play.
    BlockCard {
        /// The card's index.
        card: u32,
    },
    /// Lift this card block.
    LiftBlock {
        /// The block's id.
        block: [u8; 16],
    },
    /// Make one announcement to everybody at the gateway.
    Announce {},
    /// End this announcement.
    EndAnnouncement {
        /// The announcement's id.
        announcement: [u8; 16],
    },
    /// Say one line to this table.
    Say {
        /// The game's id.
        game: [u8; 16],
    },
    /// Take this person out of this waiting table.
    Remove {
        /// The table's id.
        game: [u8; 16],
        /// The account's id at the gateway.
        account: [u8; 16],
    },
    /// Begin a maintenance: no new game starts until it ends.
    BeginMaintenance {
        /// In how many minutes, at most [`MAX_MAINTENANCE_AHEAD`].
        starts_in: u16,
        /// After how many minutes from then it ends by itself, 1 to
        /// [`MAX_MAINTENANCE_MINUTES`].
        minutes: u16,
        /// Whether the games that run when it begins are ended.
        end_games: bool,
    },
    /// End the maintenance, or call off the one announced.
    EndMaintenance {},
    /// Set this limit to this number.
    SetLimit {
        /// Which.
        limit: OrderName,
        /// The number.
        to: u32,
    },
    /// Turn this switch.
    SetSwitch {
        /// Which.
        switch: OrderName,
        /// How it stands then.
        to: OrderName,
    },
    /// Give this notice from this number on.
    SetThreshold {
        /// Which.
        threshold: OrderName,
        /// The number.
        to: u32,
    },
    /// Let this part log more for a while.
    RaiseLog {
        /// Which.
        part: OrderName,
        /// For how many minutes, 1 to [`MAX_LOG_MINUTES`].
        minutes: u16,
    },
    /// Tidy up the gateway's database.
    Upkeep {
        /// Which task of it.
        task: OrderName,
    },
    /// Offer this model at this seat agent, or no longer.
    SetProfile {
        /// The seat agent.
        host: OrderName,
        /// Its profile.
        profile: OrderName,
        /// Offered.
        enabled: bool,
    },
    /// Look for a newer release now.
    LookForUpdate {},
    /// Install this release as soon as no running game would be lost.
    InstallUpdate {
        /// The release.
        version: OrderName,
    },
    /// This release may be installed although no way leads back from it.
    AgreeToUpdate {
        /// The release.
        version: OrderName,
    },
    /// This release is not installed.
    HoldUpdate {
        /// The release.
        version: OrderName,
    },
    /// Go back to this release, the one before.
    GoBack {
        /// The release.
        version: OrderName,
    },
    /// Start this part of the gateway anew.
    RestartPart {
        /// Which.
        part: OrderName,
    },
    /// Make a backup now.
    StartBackup {},
    /// Close one player's sessions at the gateway.
    SignOutPlayer {
        /// Gateway account id.
        account: [u8; 16],
    },
    /// Deliver one private line.
    TellPlayer {
        /// Gateway account id.
        account: [u8; 16],
        /// Plain text, up to 240 bytes.
        text: String,
    },
    /// Schedule maintenance.
    PlanMaintenance {
        /// Start in Unix seconds.
        begins_at: i64,
        /// Duration in minutes.
        minutes: u16,
        /// End games still running at the start.
        ends_games: bool,
        /// One line for players.
        text: String,
    },
    /// Cancel a scheduled maintenance.
    DropPlan {
        /// Gateway plan id.
        plan: [u8; 16],
    },
    /// Change which players can sign in.
    SetSignIn {
        /// Permitted sign-in methods.
        mode: SignInMode,
    },
    /// Erase a gateway account.
    DeletePlayer {
        /// Gateway account id.
        account: [u8; 16],
    },
    /// Stop one game.
    StopGame {
        /// Game id.
        game: [u8; 16],
    },
}

fn line(text: &str) -> bool {
    !text.trim().is_empty()
        && text.len() <= 240
        && !text
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

impl OrderClaim {
    /// The game it is about, where it is about one. Only such an order may name a ranked
    /// match.
    #[must_use]
    pub const fn game(&self) -> Option<[u8; 16]> {
        match self {
            Self::Say { game } | Self::StopGame { game } | Self::Remove { game, .. } => Some(*game),
            _ => None,
        }
    }

    /// What it is about is named, not left empty, and its numbers are within their bounds.
    /// The signer and the verifier refuse any other.
    #[must_use]
    pub fn well_formed(&self) -> bool {
        let named = |id: &[u8; 16]| id.iter().any(|byte| *byte != 0);
        match self {
            Self::Ban { account }
            | Self::LiftBan { account }
            | Self::SignOutPlayer { account }
            | Self::DeletePlayer { account } => named(account),
            Self::TellPlayer { account, text } => named(account) && line(text),
            Self::PlanMaintenance {
                begins_at,
                minutes,
                text,
                ..
            } => {
                *begins_at > 0
                    && *begins_at <= 253_402_300_799
                    && (1..=MAX_MAINTENANCE_MINUTES).contains(minutes)
                    && line(text)
            }
            Self::DropPlan { plan } => named(plan),

            Self::LiftBlock { block } => named(block),
            Self::EndAnnouncement { announcement } => named(announcement),
            Self::StopGame { game } | Self::Say { game } => uuid_v7(*game),
            Self::Remove { game, account } => uuid_v7(*game) && named(account),
            Self::BeginMaintenance {
                starts_in, minutes, ..
            } => {
                *starts_in <= MAX_MAINTENANCE_AHEAD
                    && (1..=MAX_MAINTENANCE_MINUTES).contains(minutes)
            }
            Self::RaiseLog { minutes, .. } => (1..=MAX_LOG_MINUTES).contains(minutes),
            // A name is one by its type, and what a number may be is the gateway's to say.
            Self::SetSignIn { .. }
            | Self::BlockCard { .. }
            | Self::Announce {}
            | Self::EndMaintenance {}
            | Self::SetLimit { .. }
            | Self::SetSwitch { .. }
            | Self::SetThreshold { .. }
            | Self::Upkeep { .. }
            | Self::SetProfile { .. }
            | Self::LookForUpdate {}
            | Self::InstallUpdate { .. }
            | Self::AgreeToUpdate { .. }
            | Self::HoldUpdate { .. }
            | Self::GoBack { .. }
            | Self::RestartPart { .. }
            | Self::StartBackup {} => true,
        }
    }
}
