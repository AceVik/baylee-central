//! What an administrator orders at a gateway from the game client: a closed list, each word
//! with the one thing it is about and the value it gives it (`docs/gateways/gateway-registry.md`
//! §"The orders").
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

/// What a gateway calls one of its settings, parts, programs or releases: 1 to
/// [`MAX_ORDER_NAME`] of `A-Z a-z 0-9 . - _`, begun with a letter or a digit. It is
/// compared and never run, and the gateway alone knows which names there are.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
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

/// What an administrator orders at a gateway, with the one thing it is about
/// ([`crate::wire::Request::GatewayOrderToken`]). The ids and names are the gateway's own,
/// and Central knows nothing about them but what a game is. It is written as the token's
/// claim is (`central_crypto::jwt::OrderClaim`), which also holds the bounds of its numbers.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "snake_case", deny_unknown_fields)]
pub enum GatewayOrder {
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
        /// In how many minutes, at most a day's.
        starts_in: u16,
        /// After how many minutes from then it ends by itself, 1 to
        /// 240.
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
        /// For how many minutes, 1 to 60.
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
    /// Look for a newer release now. It changes nothing by itself.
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

impl std::fmt::Debug for GatewayOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GatewayOrder(..)")
    }
}

impl GatewayOrder {
    /// The game it is about, where it is about one.
    #[must_use]
    pub const fn game(&self) -> Option<[u8; 16]> {
        match self {
            Self::Say { game } | Self::StopGame { game } | Self::Remove { game, .. } => Some(*game),
            _ => None,
        }
    }

    /// Whether its text, where it has one, reads the way it was written: no control
    /// character and none that turns or hides the text around it.
    #[must_use]
    pub fn readable(&self) -> bool {
        match self {
            Self::TellPlayer { text, .. } | Self::PlanMaintenance { text, .. } => {
                crate::reports::shown(text, text.len(), false)
            }
            _ => true,
        }
    }

    /// Whether it needs a password sign-in less than 30 minutes old, as
    /// [`crate::admin::client::Change::sign_in`] says of a change at Central: what changes
    /// which programs run on the gateway's machine, starts them anew or makes a backup, what
    /// ends the running games, and what changes how the gateway stands from then on. This is
    /// the one place that decides it (`docs/administration.md` §"What asks for the password
    /// again").
    #[must_use]
    pub const fn fresh(&self) -> bool {
        match self {
            Self::BeginMaintenance {
                end_games: true, ..
            }
            | Self::PlanMaintenance {
                ends_games: true, ..
            }
            | Self::SetSignIn { .. }
            | Self::DeletePlayer { .. }
            | Self::StopGame { .. }
            | Self::SetLimit { .. }
            | Self::SetSwitch { .. }
            | Self::InstallUpdate { .. }
            | Self::AgreeToUpdate { .. }
            | Self::HoldUpdate { .. }
            | Self::GoBack { .. }
            | Self::RestartPart { .. }
            | Self::StartBackup {} => true,
            Self::SignOutPlayer { .. }
            | Self::TellPlayer { .. }
            | Self::DropPlan { .. }
            | Self::PlanMaintenance {
                ends_games: false, ..
            }
            | Self::Ban { .. }
            | Self::LiftBan { .. }
            | Self::BlockCard { .. }
            | Self::LiftBlock { .. }
            | Self::Announce {}
            | Self::EndAnnouncement { .. }
            | Self::Say { .. }
            | Self::Remove { .. }
            | Self::BeginMaintenance {
                end_games: false, ..
            }
            | Self::EndMaintenance {}
            | Self::SetThreshold { .. }
            | Self::RaiseLog { .. }
            | Self::Upkeep { .. }
            | Self::SetProfile { .. }
            | Self::LookForUpdate {} => false,
        }
    }

    /// What Central's audit keeps of it when it signs it, as JSON: the order as it is
    /// written, without the account it is about. That id is the gateway's own, so Central
    /// could not take it away when the account is deleted; the gateway's audit names it.
    /// None for an order that changes nothing.
    ///
    /// # Errors
    /// `Rejected` for one that cannot be written.
    pub fn audited(&self) -> Result<Option<String>, crate::Error> {
        if matches!(self, Self::LookForUpdate {}) {
            return Ok(None);
        }
        let mut written = serde_json::to_value(self).map_err(|_| crate::Error::Rejected)?;
        let event = written.as_object_mut().ok_or(crate::Error::Rejected)?;
        event.remove("account");
        event.remove("text");
        Ok(Some(written.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_a_name_and_never_words() {
        for good in [
            "updates",
            "0.6.0-beta.o1",
            "guests_at_once",
            "A",
            &"x".repeat(64),
        ] {
            assert_eq!(
                OrderName::new(good).map(String::from).as_deref(),
                Some(good)
            );
            assert!(serde_json::from_value::<OrderName>(good.into()).is_ok());
        }
        for bad in [
            "",
            " ",
            "a b",
            "a;b",
            "../x",
            "-rf",
            ".hidden",
            "a/b",
            "a\nb",
            "$HOME",
            "ü",
            &"x".repeat(65),
        ] {
            assert_eq!(OrderName::new(bad), None, "{bad:?}");
            assert!(serde_json::from_value::<OrderName>(bad.into()).is_err());
        }
    }

    #[test]
    fn an_order_is_read_strictly() {
        for bad in [
            r#"{"order":"run","command":"ls"}"#,
            r#"{"order":"restart_part"}"#,
            r#"{"order":"restart_part","part":"a b"}"#,
            r#"{"order":"restart_part","part":"agent","argument":"x"}"#,
            r#"{"order":"set_limit","limit":"tables","to":-1}"#,
            r#"{"order":"set_limit","limit":"tables","to":"9"}"#,
            r#"{"order":"start_backup","to":"elsewhere"}"#,
        ] {
            assert!(serde_json::from_str::<GatewayOrder>(bad).is_err(), "{bad}");
        }
        let read: GatewayOrder =
            serde_json::from_str(r#"{"order":"set_limit","limit":"tables","to":9}"#).unwrap();
        assert!(read.fresh() && read.game().is_none());
    }

    #[test]
    fn a_text_for_players_hides_nothing() {
        let tell = |text: &str| GatewayOrder::TellPlayer {
            account: [7; 16],
            text: text.into(),
        };
        let plan = |text: &str| GatewayOrder::PlanMaintenance {
            begins_at: 1_900_000_000,
            minutes: 20,
            ends_games: false,
            text: text.into(),
        };
        for text in [
            "Back at 8 pm",
            "Bis gleich \u{1F44B}",
            "\u{5E9}\u{5DC}\u{5D5}\u{5DD}",
        ] {
            assert!(tell(text).readable() && plan(text).readable(), "{text:?}");
        }
        for text in [
            "a\nb",
            "a\u{2028}b",
            "a\u{202E}b",
            "\u{2066}a",
            "a\u{200B}b",
        ] {
            assert!(!tell(text).readable() && !plan(text).readable(), "{text:?}");
        }
        assert!(GatewayOrder::StartBackup {}.readable());
    }

    /// Central keeps which order and which value it signed, and nobody's account.
    #[test]
    fn the_audit_keeps_the_order_and_no_account() {
        let kept = |text: &str| {
            let order: GatewayOrder = serde_json::from_str(text).unwrap();
            order.audited().unwrap()
        };
        assert_eq!(kept(r#"{"order":"look_for_update"}"#), None);
        for order in [
            r#"{"limit":"tables","order":"set_limit","to":9}"#,
            r#"{"order":"set_switch","switch":"guests","to":"off"}"#,
            r#"{"end_games":true,"minutes":60,"order":"begin_maintenance","starts_in":0}"#,
            r#"{"order":"start_backup"}"#,
        ] {
            assert_eq!(kept(order).as_deref(), Some(order));
        }
        let account = serde_json::to_string(&[7_u8; 16]).unwrap();
        let game = serde_json::to_string(&[9_u8; 16]).unwrap();
        for (order, left) in [
            (
                format!(r#"{{"order":"ban","account":{account}}}"#),
                r#"{"order":"ban"}"#.to_owned(),
            ),
            (
                format!(r#"{{"order":"lift_ban","account":{account}}}"#),
                r#"{"order":"lift_ban"}"#.to_owned(),
            ),
            (
                format!(r#"{{"order":"remove","game":{game},"account":{account}}}"#),
                format!(r#"{{"game":{game},"order":"remove"}}"#),
            ),
        ] {
            assert_eq!(kept(&order), Some(left));
        }
        // The longest fits the audit's 1,024 bytes.
        let name = OrderName::new(&"x".repeat(MAX_ORDER_NAME)).unwrap();
        let longest = GatewayOrder::SetProfile {
            host: name.clone(),
            profile: name,
            enabled: false,
        };
        assert!(longest.audited().unwrap().unwrap().len() < 512);
    }

    /// Looking for a release changes nothing; putting one in does. A maintenance that ends
    /// no game, its end and a glance are nobody's loss; a limit and a switch stay.
    #[test]
    fn what_stays_or_ends_games_needs_a_young_sign_in() {
        let read = |text: &str| serde_json::from_str::<GatewayOrder>(text).unwrap();
        for order in [
            r#"{"order":"look_for_update"}"#,
            r#"{"order":"begin_maintenance","starts_in":0,"minutes":60,"end_games":false}"#,
            r#"{"order":"end_maintenance"}"#,
            r#"{"order":"announce"}"#,
        ] {
            assert!(!read(order).fresh(), "{order}");
        }
        for order in [
            r#"{"order":"begin_maintenance","starts_in":0,"minutes":60,"end_games":true}"#,
            r#"{"order":"set_limit","limit":"tables","to":9}"#,
            r#"{"order":"set_switch","switch":"guests","to":"off"}"#,
            r#"{"order":"install_update","version":"0.5.6"}"#,
            r#"{"order":"agree_to_update","version":"0.5.6"}"#,
            r#"{"order":"hold_update","version":"0.5.6"}"#,
            r#"{"order":"go_back","version":"0.5.4"}"#,
            r#"{"order":"restart_part","part":"agent"}"#,
            r#"{"order":"start_backup"}"#,
        ] {
            assert!(read(order).fresh(), "{order}");
        }
    }
}
