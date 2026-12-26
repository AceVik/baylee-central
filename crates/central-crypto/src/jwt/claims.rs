//! What each token says. Every type refuses unknown and duplicate fields, and none
//! implements `Debug`, so that no claim set reaches a log by accident.
use super::{GATEWAY_ACT_SECONDS, Kind, MAX_SIDS};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// The registered claims every token carries.
pub struct Registered<'a> {
    /// Issuer.
    pub iss: &'a str,
    /// Audience: exactly one origin.
    pub aud: &'a str,
    /// Issued at, Unix seconds.
    pub iat: i64,
    /// Not before, Unix seconds.
    pub nbf: i64,
    /// Expiry, Unix seconds.
    pub exp: i64,
}

/// A claim set of one [`Kind`].
pub trait Claims: Serialize + DeserializeOwned {
    /// The kind whose `typ` these claims travel under.
    const KIND: Kind;
    /// The registered claims.
    fn registered(&self) -> Registered<'_>;
    /// The token's own unique identifier.
    fn jti(&self) -> &str;
    /// Every claim is inside its range.
    fn well_formed(&self) -> bool;
}

fn lower_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A hyphenated lowercase UUID.
fn uuid_text(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(index, b)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
}

/// A session identifier as a gateway sees it: 32 lowercase hex digits.
#[must_use]
pub fn valid_sid(text: &str) -> bool {
    lower_hex(text, 32)
}

/// What a gateway token admits to.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    /// Play at this gateway.
    Admit,
    /// Administer this gateway; Central checked current membership at issue.
    Admin,
    /// Use a pseudonymous seat at this host for the signed match. The former
    /// identity-bearing ranked token has a distinct, unrecognized wire value.
    #[serde(rename = "ranked_seat")]
    Ranked,
    /// One act of an administrator on one game, which [`GatewayClaims::act`] names. It
    /// opens and renews no session.
    AdminAct,
    /// One order of an administrator at this gateway, which [`GatewayClaims::order`] names
    /// with the one thing it is about. It opens and renews no session.
    AdminOrder,
}

/// What an administrator does to a running game.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    /// End it.
    Close,
    /// Follow it unseen.
    Watch,
}

/// The one act a token of [`Purpose::AdminAct`] is for.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActClaim {
    /// What is done.
    pub act: Act,
    /// The `UUIDv7` of the one game at this gateway it is done to.
    pub game: [u8; 16],
}

/// The one order a token of [`Purpose::AdminOrder`] is for: what is done, and to what. The
/// ids are the gateway's own.
#[derive(Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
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
}

impl OrderClaim {
    /// The game it is about, where it is about one. Only such an order may name a ranked
    /// match.
    #[must_use]
    pub const fn game(&self) -> Option<[u8; 16]> {
        match self {
            Self::Say { game } | Self::Remove { game, .. } => Some(*game),
            _ => None,
        }
    }

    /// What it is about is named, not left empty.
    fn names_its_object(&self) -> bool {
        let named = |id: &[u8; 16]| id.iter().any(|byte| *byte != 0);
        match self {
            Self::Ban { account } | Self::LiftBan { account } => named(account),
            Self::LiftBlock { block } => named(block),
            Self::EndAnnouncement { announcement } => named(announcement),
            Self::Say { game } => uuid_v7(*game),
            Self::Remove { game, account } => uuid_v7(*game) && named(account),
            Self::BlockCard { .. } | Self::Announce {} => true,
        }
    }
}

/// The gateway's terms an account accepted last.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TermsClaim {
    /// The published version.
    pub version: String,
    /// 64 lowercase hex digits: the digest of the version's texts.
    pub digest: String,
}

/// The client's session at Central. `sid` is the session's random capability, of which
/// Central keeps only a digest: the signing key alone forges no session. It is secret,
/// so these claims are wiped when dropped.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct CentralClaims {
    /// Central's origin.
    pub iss: String,
    /// Central's origin again: no one else reads this token.
    pub aud: String,
    /// The account's UUID.
    pub sub: String,
    /// The session's capability, 64 lowercase hex digits.
    pub sid: String,
    /// 32 lowercase hex digits, unique.
    pub jti: String,
    /// Issued at.
    pub iat: i64,
    /// Not before.
    pub nbf: i64,
    /// The session's cap; the session's row decides whether it is still live.
    pub exp: i64,
}

impl Claims for CentralClaims {
    const KIND: Kind = Kind::Central;
    fn registered(&self) -> Registered<'_> {
        Registered {
            iss: &self.iss,
            aud: &self.aud,
            iat: self.iat,
            nbf: self.nbf,
            exp: self.exp,
        }
    }
    fn jti(&self) -> &str {
        &self.jti
    }
    fn well_formed(&self) -> bool {
        uuid_text(&self.sub) && lower_hex(&self.sid, 64) && lower_hex(&self.jti, 32)
    }
}

/// A client's admission at the one gateway named by `aud`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GatewayClaims {
    /// Central's origin.
    pub iss: String,
    /// The gateway's origin.
    pub aud: String,
    /// A match/host-scoped seat alias for ranked, the account UUID otherwise.
    pub sub: String,
    /// The session as this gateway knows it; ranked and ordinary sessions are separate.
    pub sid: String,
    /// 32 lowercase hex digits, unique.
    pub jti: String,
    /// Issued at.
    pub iat: i64,
    /// Not before.
    pub nbf: i64,
    /// Expiry.
    pub exp: i64,
    /// What the token admits to.
    pub purpose: Purpose,
    /// Central's match ID. Required for a ranked seat. With an administrator's act it is
    /// there exactly when the game is that ranked match's. Absent for every other purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked_match: Option<[u8; 16]>,
    /// Leadership term of a mirrored ranked match. Single-host grants omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked_generation: Option<u64>,
    /// The account's display name, while it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The account's tag, while it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<u32>,
    /// The official gateway's old account id, for a closed move only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_id: Option<String>,
    /// Verified original oversized source at the official gateway's closed move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_deck_source: Option<[u8; 32]>,
    /// This gateway's terms the account accepted last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terms: Option<TermsClaim>,
    /// The one act on one game. Required for [`Purpose::AdminAct`] and absent for every
    /// other purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<ActClaim>,
    /// The one order. Required for [`Purpose::AdminOrder`] and absent for every other purpose,
    /// so a gateway from before it reads every other token as it always did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<OrderClaim>,
}

/// The version and variant bits of a `UUIDv7`.
const fn uuid_v7(id: [u8; 16]) -> bool {
    id[6] >> 4 == 7 && id[8] >> 6 == 2
}

impl GatewayClaims {
    /// The signed subject as 16 bytes. A ranked subject identifies one host's match seat.
    #[must_use]
    pub fn account(&self) -> Option<[u8; 16]> {
        let digits = self.sub.replace('-', "");
        let mut bytes = [0; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(digits.get(index * 2..index * 2 + 2)?, 16).ok()?;
        }
        (digits.len() == 32).then_some(bytes)
    }

    /// Nothing in the token says who the subject is beyond `sub`.
    const fn names_nobody(&self) -> bool {
        self.name.is_none()
            && self.tag.is_none()
            && self.legacy_id.is_none()
            && self.legacy_deck_source.is_none()
            && self.terms.is_none()
    }

    /// It lives no longer than a token for one act may.
    fn lives_for_one_act(&self) -> bool {
        self.exp
            .checked_sub(self.iat)
            .is_some_and(|life| life <= GATEWAY_ACT_SECONDS)
    }
}

impl Claims for GatewayClaims {
    const KIND: Kind = Kind::Gateway;
    fn registered(&self) -> Registered<'_> {
        Registered {
            iss: &self.iss,
            aud: &self.aud,
            iat: self.iat,
            nbf: self.nbf,
            exp: self.exp,
        }
    }
    fn jti(&self) -> &str {
        &self.jti
    }
    fn well_formed(&self) -> bool {
        uuid_text(&self.sub)
            && valid_sid(&self.sid)
            && lower_hex(&self.jti, 32)
            && self.tag != Some(0)
            && self
                .ranked_generation
                .is_none_or(|term| self.purpose == Purpose::Ranked && term > 0)
            && (self.legacy_deck_source.is_none() || self.legacy_id.is_some())
            && match (self.purpose, self.ranked_match, self.act, self.order) {
                (Purpose::Ranked, Some(id), None, None) => {
                    uuid_v7(id)
                        && self.sub.as_bytes()[14] == b'7'
                        && matches!(self.sub.as_bytes()[19], b'8' | b'9' | b'a' | b'b')
                        && self.names_nobody()
                }
                (Purpose::AdminAct, matched, Some(act), None) => {
                    uuid_v7(act.game)
                        && matched.is_none_or(uuid_v7)
                        && self.names_nobody()
                        && self.lives_for_one_act()
                }
                (Purpose::AdminOrder, matched, None, Some(order)) => {
                    order.names_its_object()
                        && matched.is_none_or(|id| uuid_v7(id) && order.game().is_some())
                        && self.names_nobody()
                        && self.lives_for_one_act()
                }
                (Purpose::Admit | Purpose::Admin, None, None, None) => true,
                _ => false,
            }
            && self
                .terms
                .as_ref()
                .is_none_or(|terms| !terms.version.is_empty() && lower_hex(&terms.digest, 64))
    }
}

/// Central's message to one gateway: the sessions numbered `from` to `seq` ended. It
/// names only `sid`s this gateway was given, and never a token.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevocationClaims {
    /// Central's origin.
    pub iss: String,
    /// The gateway's canonical origin.
    pub aud: String,
    /// 32 lowercase hex digits, new for every send.
    pub jti: String,
    /// Issued at.
    pub iat: i64,
    /// Not before.
    pub nbf: i64,
    /// Expiry, a minute after `iat`.
    pub exp: i64,
    /// The first number covered, from 1.
    pub from: u64,
    /// The last number covered.
    pub seq: u64,
    /// One `sid` for each number from `from` to `seq`, in order.
    pub sids: Vec<String>,
}

impl Claims for RevocationClaims {
    const KIND: Kind = Kind::Revocation;
    fn registered(&self) -> Registered<'_> {
        Registered {
            iss: &self.iss,
            aud: &self.aud,
            iat: self.iat,
            nbf: self.nbf,
            exp: self.exp,
        }
    }
    fn jti(&self) -> &str {
        &self.jti
    }
    fn well_formed(&self) -> bool {
        lower_hex(&self.jti, 32)
            && self.from >= 1
            && self.seq >= self.from
            && !self.sids.is_empty()
            && self.sids.len() <= MAX_SIDS
            && u64::try_from(self.sids.len()).is_ok_and(|count| self.seq - self.from + 1 == count)
            && self.sids.iter().all(|sid| valid_sid(sid))
    }
}
