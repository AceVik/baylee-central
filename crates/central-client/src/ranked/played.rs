//! A public profile's finished ranked games at the official gateway.
use super::{Error, Request, Response, Token, Transport, api};
use crate::book::known;
use central_api::{games::GameCursor, profile::parse_canonical_handle};

/// One verified page. For older games pass the last game's id as `before`.
#[derive(Debug, Eq, PartialEq)]
pub struct PublicPlayedPage {
    /// Newest game first.
    pub matches: Vec<api::PublicPlayedMatch>,
    /// Whether there are older games.
    pub more: bool,
}

fn game_id(id: api::Id) -> bool {
    id[6] >> 4 == 7 && id[8] >> 6 == 2
}

/// Ask as the official gateway. A private or unknown handle gives an empty
/// page. A refusal, including from an older Central, gives `None`. Check the
/// recording's eligibility again at the gateway before showing it.
///
/// # Errors
/// Invalid handle or cursor, malformed page or transport failure.
pub fn public_played(
    transport: &impl Transport,
    credential: &Token,
    handle: &str,
    before: Option<api::Id>,
) -> Result<Option<PublicPlayedPage>, Error> {
    parse_canonical_handle(handle)?;
    if before.is_some_and(|id| !game_id(id)) {
        return Err(Error::Rejected);
    }
    let request = Request::RankedHost {
        request: api::HostRequest::PublicPlayed {
            handle: handle.into(),
            before,
        },
    };
    known(
        transport.exchange(&request, Some(credential.into())),
        |reply| {
            let Response::RankedHost {
                response: api::HostResponse::PublicPlayed { matches, more },
            } = reply
            else {
                return None;
            };
            if matches.len() > api::PLAYED_PAGE || (more && matches.len() != api::PLAYED_PAGE) {
                return None;
            }
            let mut previous = before;
            for row in &matches {
                if !game_id(row.game)
                    || previous.is_some_and(|id| row.game >= id)
                    || row.seat > 1
                    || !(0..=GameCursor::LAST_DAY).contains(&row.day)
                    || row.elo.checked_sub(row.delta).is_none()
                {
                    return None;
                }
                if let Some(other) = &row.opponent.handle {
                    parse_canonical_handle(other).ok()?;
                    if other == handle {
                        return None;
                    }
                }
                previous = Some(row.game);
            }
            Some(PublicPlayedPage { matches, more })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::{
        Bearer, Endpoint,
        ranked::{HostRequest, HostResponse, PublicPlayedMatch},
    };

    const HANDLE: &str = "Synthetic#0007";
    const BEFORE: api::Id = [1, 0, 0, 0, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, 9];

    struct Central(Result<HostResponse, Error>);
    impl Transport for Central {
        fn endpoint(&self) -> &Endpoint {
            unreachable!()
        }

        fn exchange(
            &self,
            request: &Request,
            bearer: Option<Bearer<'_>>,
        ) -> Result<Response, Error> {
            assert!(matches!(bearer, Some(Bearer::Capability(_))));
            assert!(matches!(request, Request::RankedHost {
                request: HostRequest::PublicPlayed { handle, before: Some(BEFORE) }
            } if handle == HANDLE));
            self.0
                .clone()
                .map(|response| Response::RankedHost { response })
        }
    }

    fn game(n: u8) -> PublicPlayedMatch {
        let mut game = BEFORE;
        game[15] = n;
        PublicPlayedMatch {
            game,
            seat: 0,
            day: 20811,
            format: api::Format::Commander,
            result: api::export::Verdict::Won,
            delta: 9,
            elo: 1609,
            opponent: api::PublicPlayedOpponent {
                handle: Some("Other#000a".into()),
                ai: true,
            },
        }
    }

    #[test]
    fn refusal_and_empty_page_are_distinct() {
        let token = Token::generate().unwrap();
        let call = |answer| public_played(&Central(answer), &token, HANDLE, Some(BEFORE));
        assert_eq!(call(Err(Error::Rejected)), Ok(None));
        assert_eq!(call(Err(Error::Unavailable)), Err(Error::Unavailable));
        assert_eq!(
            call(Ok(HostResponse::Played {
                matches: vec![],
                more: false
            })),
            Err(Error::Rejected)
        );
        for matches in [vec![], vec![game(8), game(6)]] {
            let page = call(Ok(HostResponse::PublicPlayed {
                matches: matches.clone(),
                more: false,
            }))
            .unwrap()
            .unwrap();
            assert_eq!(page.matches, matches);
            assert!(!page.more);
        }
        let central = Central(Err(Error::Unavailable));
        assert_eq!(
            public_played(&central, &token, "Synthetic#000A", None),
            Err(Error::Rejected)
        );
        assert_eq!(
            public_played(&central, &token, HANDLE, Some([0; 16])),
            Err(Error::Rejected)
        );
    }

    #[test]
    fn a_hostile_page_cannot_add_names_seats_or_repeat_a_game() {
        let token = Token::generate().unwrap();
        let reject = |matches, more| {
            let server = Central(Ok(HostResponse::PublicPlayed { matches, more }));
            assert_eq!(
                public_played(&server, &token, HANDLE, Some(BEFORE)),
                Err(Error::Rejected)
            );
        };
        reject(vec![game(8)], true);
        reject(vec![game(9)], false);
        reject(vec![game(1), game(2)], false);
        reject(vec![game(2), game(2)], false);
        reject(vec![game(2); api::PLAYED_PAGE + 1], false);
        let changes: [fn(&mut PublicPlayedMatch); 7] = [
            |g| g.seat = 2,
            |g| g.game[6] = 0,
            |g| g.day = -1,
            |g| g.day = GameCursor::LAST_DAY + 1,
            |g| g.delta = i32::MIN,
            |g| g.opponent.handle = Some("Other#000A".into()),
            |g| g.opponent.handle = Some(HANDLE.into()),
        ];
        for change in changes {
            let mut row = game(1);
            change(&mut row);
            reject(vec![row], false);
        }
    }
}
