//! A player's finished ranked games, newest first (`docs/accounts/browser.md`
//! §"Ranked games of a player"). A Central from before answers both
//! questions `Rejected`: the caller then shows no games and keeps its session.
use super::{Error, Session, Transport};
use central_api::{
    games::{GameCursor, GamePage, PlayerGames},
    profile,
    wire::{Request, Response},
};

impl Session {
    /// A page of this session's account's own games, the newest without
    /// `after` and the older ones with the `next` of the page before.
    ///
    /// # Errors
    /// `Rejected` for a cursor no page came with and an answer out of
    /// bounds; another endpoint, an expired session, an older Central or a
    /// transport failure.
    pub fn own_games(
        &self,
        transport: &impl Transport,
        after: Option<GameCursor>,
    ) -> Result<GamePage, Error> {
        self.same_endpoint(transport)?;
        asked(after)?;
        match transport.exchange(&Request::OwnGames { after }, Some((&self.token).into()))? {
            Response::OwnGames { page } if page.valid() => Ok(page),
            _ => Err(Error::Rejected),
        }
    }
}

/// A page of another player's games by the full handle (`Name#0007`), asked
/// without a session; `after` as for [`Session::own_games`].
///
/// # Errors
/// `Rejected` for a malformed handle and, alike, for an unknown player, one
/// without a public profile and an answer about somebody else or out of
/// bounds; transport failure.
pub fn player_games(
    transport: &impl Transport,
    handle: &str,
    after: Option<GameCursor>,
) -> Result<PlayerGames, Error> {
    let (name, tag) = profile::parse_handle(handle)?;
    asked(after)?;
    match transport.exchange(
        &Request::PlayerGames {
            handle: handle.to_owned(),
            after,
        },
        None,
    )? {
        Response::PlayerGames { player }
            if player.display_name == name && player.tag == tag && player.page.valid() =>
        {
            Ok(player)
        }
        _ => Err(Error::Rejected),
    }
}

/// Central refuses such a cursor; it is not sent there.
fn asked(after: Option<GameCursor>) -> Result<(), Error> {
    if after.is_some_and(|cursor| !cursor.valid()) {
        return Err(Error::Rejected);
    }
    Ok(())
}
