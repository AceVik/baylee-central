//! What a player has earned, in display order (`docs/accounts/browser.md`
//! §"Awards"). A Central from before answers both questions `Rejected`: the
//! caller then shows no awards and keeps its session.
use super::{Error, Session, Transport};
use central_api::{
    awards::{Awards, PlayerAwards},
    profile,
    wire::{Request, Response},
};

impl Session {
    /// Everything this session's account has earned.
    ///
    /// # Errors
    /// Another endpoint, an expired session, an older Central or a
    /// transport failure.
    pub fn own_awards(&self, transport: &impl Transport) -> Result<Awards, Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(&Request::OwnAwards {}, Some((&self.token).into()))? {
            Response::OwnAwards { awards } => Ok(*awards),
            _ => Err(Error::Rejected),
        }
    }
}

/// Another player's public showcase by the full handle (`Name#0007`), asked
/// without a session.
///
/// # Errors
/// `Rejected` for a malformed handle and, alike, for an unknown player, one
/// without a public profile and an answer about somebody else; transport
/// failure.
pub fn player_awards(transport: &impl Transport, handle: &str) -> Result<PlayerAwards, Error> {
    let (name, tag) = profile::parse_handle(handle)?;
    match transport.exchange(
        &Request::PlayerAwards {
            handle: handle.to_owned(),
        },
        None,
    )? {
        Response::PlayerAwards { player } if player.display_name == name && player.tag == tag => {
            Ok(*player)
        }
        _ => Err(Error::Rejected),
    }
}
