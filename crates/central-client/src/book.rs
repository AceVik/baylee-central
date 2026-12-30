//! A refusal of a new question can mean an older Central. In that case the
//! answer is unknown (`None`), never an empty collection or a lost session.
use super::{Error, Session, Token, Transport};
use central_api::{
    book::{
        DeckCover, DeckCovers, GatewayPlayer, PlayerDecks, PlayerSeasons, valid_accounts,
        valid_covers,
    },
    profile,
    ranked::Id,
    wire::{Request, Response},
};

fn known<T>(
    reply: Result<Response, Error>,
    read: impl FnOnce(Response) -> Option<T>,
) -> Result<Option<T>, Error> {
    match reply {
        Err(Error::Rejected) => Ok(None),
        other => read(other?).map(Some).ok_or(Error::Rejected),
    }
}

/// Public seasons, newest first. A private or unknown handle also gives `None`.
///
/// # Errors
/// Malformed handle, unrelated or invalid answer, or transport failure.
pub fn player_seasons(
    transport: &impl Transport,
    handle: &str,
) -> Result<Option<PlayerSeasons>, Error> {
    profile::parse_handle(handle)?;
    known(
        transport.exchange(
            &Request::PlayerSeasons {
                handle: handle.into(),
            },
            None,
        ),
        |reply| match reply {
            Response::PlayerSeasons { player } if player.valid_for(handle) => Some(player),
            _ => None,
        },
    )
}

/// The player's published covers. A private or unknown handle also gives `None`.
///
/// # Errors
/// Malformed handle, unrelated or invalid answer, or transport failure.
pub fn player_decks(
    transport: &impl Transport,
    handle: &str,
) -> Result<Option<PlayerDecks>, Error> {
    profile::parse_handle(handle)?;
    known(
        transport.exchange(
            &Request::PlayerDecks {
                handle: handle.into(),
            },
            None,
        ),
        |reply| match reply {
            Response::PlayerDecks { player } if player.valid_for(handle) => Some(player),
            _ => None,
        },
    )
}

impl Session {
    /// This session's cover list, including its local keys, for editing or export.
    /// A refusal gives `None`, so a caller never guesses the initial revision.
    ///
    /// # Errors
    /// Endpoint mismatch, invalid answer or transport failure.
    pub fn own_deck_covers(&self, transport: &impl Transport) -> Result<Option<DeckCovers>, Error> {
        self.same_endpoint(transport)?;
        known(
            transport.exchange(&Request::OwnDeckCovers {}, Some((&self.token).into())),
            |reply| match reply {
                Response::OwnDeckCovers { decks } if decks.valid() => Some(decks),
                _ => None,
            },
        )
    }

    /// Replace all published covers at the revision just read. Only `Some`
    /// confirms the write. Never retry a conflict without reading again.
    ///
    /// # Errors
    /// Invalid list, endpoint mismatch, conflict, invalid acknowledgement or transport failure.
    pub fn put_deck_covers(
        &self,
        transport: &impl Transport,
        revision: u64,
        covers: &[DeckCover],
    ) -> Result<Option<u64>, Error> {
        self.same_endpoint(transport)?;
        if !valid_covers(covers) || !i64::try_from(revision).is_ok_and(|value| value < i64::MAX) {
            return Err(Error::Rejected);
        }
        let request = Request::PutDeckCovers {
            revision,
            covers: covers.to_vec(),
        };
        known(
            transport.exchange(&request, Some((&self.token).into())),
            |reply| match reply {
                Response::PutDeckCovers { revision: new } if new == revision + 1 => Some(new),
                _ => None,
            },
        )
    }
}

/// A host's public names for one table. Use a generic seat name for every
/// omission, refusal or failure. Never carry names over to the next viewing.
///
/// # Errors
/// An invalid set, a foreign, duplicate or malformed answer, or transport failure.
pub fn gateway_players(
    transport: &impl Transport,
    credential: &Token,
    accounts: &[Id],
) -> Result<Option<Vec<GatewayPlayer>>, Error> {
    if !valid_accounts(accounts) {
        return Err(Error::Rejected);
    }
    let request = Request::GatewayPlayers {
        accounts: accounts.to_vec(),
    };
    known(
        transport.exchange(&request, Some(credential.into())),
        |reply| {
            let Response::GatewayPlayers { players } = reply else {
                return None;
            };
            let mut asked = accounts.iter();
            for player in &players {
                asked.find(|id| **id == player.account)?;
                let (name, tag) = profile::parse_handle(&player.handle).ok()?;
                if profile::handle(name, tag) != player.handle {
                    return None;
                }
            }
            Some(players)
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::{Bearer, Endpoint};

    struct Central(fn() -> Result<Response, Error>);

    impl Transport for Central {
        fn endpoint(&self) -> &Endpoint {
            unreachable!()
        }
        fn exchange(&self, _: &Request, _: Option<Bearer<'_>>) -> Result<Response, Error> {
            (self.0)()
        }
    }

    fn id(n: u8) -> Id {
        let mut id = [n; 16];
        id[6] = 0x70;
        id[8] = 0x80;
        id
    }

    #[test]
    fn old_servers_leave_questions_open() {
        let server = Central(|| Err(Error::Rejected));
        let key = Token::generate().unwrap();
        assert!(gateway_players(&server, &key, &[id(1)]).unwrap().is_none());
        assert!(player_seasons(&server, "Synthetic#0007").unwrap().is_none());
        assert!(player_decks(&server, "Synthetic#0007").unwrap().is_none());
        let lost = Central(|| Err(Error::Unavailable));
        assert!(matches!(
            player_decks(&lost, "Synthetic#0007"),
            Err(Error::Unavailable)
        ));
    }

    #[test]
    fn a_server_cannot_add_seats_or_substitute_another_player() {
        let key = Token::generate().unwrap();
        let server = Central(|| {
            Ok(Response::GatewayPlayers {
                players: vec![GatewayPlayer {
                    account: id(2),
                    handle: "Synthetic#0007".into(),
                }],
            })
        });
        assert!(gateway_players(&server, &key, &[id(1)]).is_err());
        let repeated = Central(|| {
            Ok(Response::GatewayPlayers {
                players: vec![
                    GatewayPlayer {
                        account: id(1),
                        handle: "Synthetic#0007".into()
                    };
                    2
                ],
            })
        });
        assert!(gateway_players(&repeated, &key, &[id(1), id(2)]).is_err());
        let wrong = Central(|| {
            Ok(Response::PlayerDecks {
                player: PlayerDecks {
                    display_name: "Synthetic".into(),
                    tag: 8,
                    covers: vec![],
                },
            })
        });
        assert!(player_decks(&wrong, "Synthetic#0007").is_err());
        assert!(player_seasons(&wrong, "Synthetic#0007").is_err());
    }
}
