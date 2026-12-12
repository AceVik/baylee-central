//! Suggestions only. The client owns the roster and resolves every reference
//! again before showing it and before a host confirms it.
use super::{Fault, MAX_CARD_NAME_CHARS, MAX_NAME_CHARS, MAX_PROMPT_CHARS, line, unlinked};
use serde::{Deserialize, Serialize};

/// No handles, deck catalogue, credentials, or room identifiers are required.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomAsk {
    /// Explicit input, one line.
    pub prompt: String,
    /// Number of places at the table.
    pub chairs: u8,
}

impl RoomAsk {
    pub(super) fn check(&self) -> Result<(), Fault> {
        line(&self.prompt, MAX_PROMPT_CHARS, "prompt")?;
        if !(2..=8).contains(&self.chairs) {
            return Err(Fault::Range("chairs"));
        }
        Ok(())
    }
}

/// A control that needs no target. Access settings open the private form.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableControl {
    /// Open game and access settings.
    Rules,
    /// Browse banlists.
    Lists,
    /// Remove the banlist.
    ClearList,
    /// Copy an invitation.
    Invite,
    /// Start a ready table.
    Start,
    /// Ask to leave.
    Leave,
    /// Save a pending draft.
    Save,
    /// Remove access protection.
    RemovePassword,
    /// Open the teams editor.
    Teams,
    /// Open the seating editor.
    Seating,
    /// Open the position editor.
    Presets,
    /// No safe or unambiguous interpretation.
    Decline,
}

/// References to the client's existing seat controls.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatControl {
    /// Fix the current occupant.
    Lock,
    /// Release a fixed seat.
    Unlock,
    /// Give the table to this person.
    TransferHost,
    /// Return a house seat to the pool.
    Open,
    /// Seat a house opponent.
    House,
    /// Choose a saved deck.
    Deck,
    /// Edit starting cards.
    Position,
    /// Configure a local model.
    Model,
    /// Choose an offered hosted model.
    Hosted,
    /// Cancel an order.
    CancelHosted,
    /// Prepare a companion pairing.
    Pair,
    /// Copy the companion command.
    CopyPair,
    /// Copy configuration.
    CopyConfig,
    /// Review a pending pairing.
    Approve,
    /// Revoke the current pairing.
    Revoke,
}

/// Only choices meaningful to a seated host. The server checks consent.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Exchange {
    /// Ask for an exchange.
    Request,
    /// Move and fix a player.
    Assign,
    /// Exchange starting positions only.
    SwapSetup,
    /// Duplicate the source position.
    CopySetup,
    /// Agree to an offer.
    Accept,
    /// Withdraw or refuse.
    Cancel,
    /// Keep both positions at their chairs.
    Keep,
    /// Take positions along.
    Follow,
    /// Use the source position for both.
    CopyFrom,
    /// Use the destination position for both.
    CopyTo,
}

/// Exactly one proposal. Seat numbers and card positions start at one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum RoomPlan {
    /// A table-wide control.
    Table {
        /// Target control.
        control: TableControl,
    },
    /// A seat control with an optional literal name for an offered choice.
    Seat {
        /// Target chair.
        seat: u8,
        /// Target control.
        control: SeatControl,
        /// Literal choice in the request.
        choice: Option<String>,
    },
    /// A pair of different chairs in the specified order.
    Move {
        /// Source chair.
        from: u8,
        /// Destination chair.
        to: u8,
        /// Requested change.
        operation: Exchange,
    },
    /// Zero dissolves the teams.
    Balance {
        /// Number of teams.
        teams: u8,
    },
    /// Zero removes this seat from its team.
    Team {
        /// Target chair.
        seat: u8,
        /// Team number.
        team: u8,
    },
    /// Only changed fields. A password is never part of a suggestion.
    Rules {
        /// Literal title.
        name: Option<String>,
        /// New chair count.
        players: Option<u8>,
        /// Shared life.
        life: Option<u16>,
        /// Shared free redraws.
        mulligans: Option<u8>,
    },
    /// Empty targets use the client's selection. Cards are one name per copy.
    Position {
        /// Target chair numbers.
        #[serde(default)]
        seats: Vec<u8>,
        /// Initial life.
        life: Option<u16>,
        /// Add the five basics.
        #[serde(default)]
        lands: bool,
        /// Additional permanents.
        #[serde(default)]
        cards: Vec<String>,
        /// Clear instead of adding.
        #[serde(default)]
        reset: bool,
    },
    /// Choose a locally known list by its literal title.
    List {
        /// Literal banlist name.
        name: String,
    },
    /// Edit a starting permanent. The client checks its current identity.
    Card {
        /// Target chair.
        seat: u8,
        /// Starting permanent number.
        card: u8,
        /// Requested control.
        operation: CardControl,
    },
}

/// Per-card controls for the selected starting board.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardControl {
    /// Show details.
    Edit,
    /// Choose a printing.
    Print,
    /// Remove from draft.
    Remove,
    /// Start editing a counter.
    AddCounter,
}

fn literal(ask: &RoomAsk, value: &str) -> Result<(), Fault> {
    unlinked(Some(value), MAX_NAME_CHARS, "choice")?;
    if !ask.prompt.to_lowercase().contains(&value.to_lowercase()) {
        return Err(Fault::Line("choice"));
    }
    Ok(())
}

impl RoomPlan {
    pub(super) fn check(&self, ask: &RoomAsk) -> Result<(), Fault> {
        ask.check()?;
        let valid = |seat: &u8| (1..=ask.chairs).contains(seat);
        let life_ok = |life: &Option<u16>| life.is_none_or(|n| (1..=999).contains(&n));
        let ok = match self {
            Self::Table { .. } => true,
            Self::Seat {
                seat,
                control,
                choice,
            } => {
                if let Some(text) = choice {
                    if !matches!(
                        control,
                        SeatControl::Deck
                            | SeatControl::House
                            | SeatControl::Hosted
                            | SeatControl::Model
                    ) {
                        return Err(Fault::Kind);
                    }
                    literal(ask, text)?;
                }
                valid(seat)
            }
            Self::Move { from, to, .. } => valid(from) && valid(to) && from != to,
            Self::Team { seat, team } => valid(seat) && *team <= ask.chairs,
            Self::Balance { teams } => *teams == 0 || (2..=ask.chairs.min(8)).contains(teams),
            Self::Rules {
                name,
                players,
                life,
                mulligans,
            } => {
                if let Some(value) = name {
                    literal(ask, value)?;
                }
                (name.is_some() || players.is_some() || life.is_some() || mulligans.is_some())
                    && players.is_none_or(|n| (2..=8).contains(&n))
                    && life_ok(life)
                    && mulligans.is_none_or(|n| n <= 7)
            }
            Self::Position {
                seats,
                life,
                lands,
                cards,
                reset,
            } => {
                if seats.len() > usize::from(ask.chairs)
                    || cards.len() + usize::from(*lands) * 5 > 32
                {
                    return Err(Fault::List("position"));
                }
                for name in cards {
                    unlinked(Some(name), MAX_CARD_NAME_CHARS, "card")?;
                }
                seats
                    .iter()
                    .enumerate()
                    .all(|(i, n)| valid(n) && !seats[..i].contains(n))
                    && life_ok(life)
                    && (*reset != (life.is_some() || *lands || !cards.is_empty()))
            }
            Self::List { name } => {
                literal(ask, name)?;
                true
            }
            Self::Card { seat, card, .. } => valid(seat) && (1..=32).contains(card),
        };
        if !ok {
            return Err(Fault::Range("room"));
        }
        Ok(())
    }
}
