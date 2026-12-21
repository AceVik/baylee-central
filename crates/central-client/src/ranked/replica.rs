use super::{Error, Session, Token, Transport, api};
use api::replica::relay::{Call, ModelHandoff, Reply, Secret};
use api::replica::{HostRequest, HostResponse, Phase, SeatRequest, SeatResponse};

fn relay_answer(fence: api::replica::Fence, call: &Call, reply: &Reply) -> bool {
    match (call, reply) {
        (Call::ModelHandoff { game, .. }, Reply::ModelHandoff { handoff }) => {
            handoff.game == *game
                && handoff.fence == fence
                && handoff.seat < 2
                && handoff.ticket.is_capability()
        }
        (Call::SocketTicket { .. }, Reply::Socket { ticket }) => ticket.is_capability(),
        (
            Call::Admit { .. } | Call::Play { .. } | Call::Reclaim { .. },
            Reply::Http { status, body },
        ) => (200..=599).contains(status) && (*status == 200 || body.is_none()),
        _ => false,
    }
}

fn table_deck(deck: &api::replica::TableDeck, format: api::Format) -> bool {
    if !deck
        .title
        .as_deref()
        .is_none_or(api::replica::valid_table_title)
    {
        return false;
    }
    let Some(s) = &deck.standing else { return true };
    let summed = |wins: u32, losses, draws| wins.checked_add(losses)?.checked_add(draws);
    let career = s.career;
    s.track == api::Track::Deck
        && s.format == format
        && s.deck.is_none()
        && s.elo >= 150
        && s.wins <= career.wins
        && s.losses <= career.losses
        && s.draws <= career.draws
        && summed(s.wins, s.losses, s.draws) == Some(s.games)
        && summed(career.wins, career.losses, career.draws) == Some(career.games)
        && u32::from(s.placement_games) >= career.games.min(10)
        && s.placement_games <= 10
        && (s.rank.league == api::League::Unranked) == (s.placement_games < 10)
        && s.rank.division.is_none_or(|d| (1..=4).contains(&d))
        && s.rank.champion_place.is_none_or(|p| (1..=100).contains(&p))
}

pub(super) fn responds(
    request: &SeatRequest,
    response: &SeatResponse,
    owner: Option<api::Id>,
) -> bool {
    match (request, response) {
        (SeatRequest::Relay { call, fence }, SeatResponse::Relayed { reply }) => {
            relay_answer(*fence, call, reply)
        }
        (SeatRequest::RelayRoute { .. }, SeatResponse::RelayRoute { seat, .. }) => *seat < 2,
        (
            SeatRequest::Join {
                key, format, deck, ..
            },
            SeatResponse::Queue { state },
        ) => match state {
            api::QueueState::Assigned {
                key: k,
                assignment: a,
            } => {
                k == key
                    && a.format == *format
                    && a.deck == *deck
                    && Some(a.account) == owner
                    && a.seat < 2
            }
            api::QueueState::Waiting {
                key: k, format: f, ..
            }
            | api::QueueState::Finished {
                key: k, format: f, ..
            } => k == key && f == format,
            api::QueueState::Idle => false,
        },
        (
            SeatRequest::Submit {
                command_id,
                expected,
                ..
            },
            SeatResponse::Receipt {
                command_id: actual,
                position,
            },
        ) => actual == command_id && expected.position.checked_add(1) == Some(*position),
        (SeatRequest::Status { match_id }, SeatResponse::Status { status }) => {
            status.fence.match_id == *match_id
        }
        (
            SeatRequest::Presence { fence, .. }
            | SeatRequest::Submit { fence, .. }
            | SeatRequest::DeclineHost { fence, .. },
            SeatResponse::Status { status },
        ) => status.fence.match_id == fence.match_id && status.fence.generation >= fence.generation,
        (SeatRequest::Hosts { match_id }, SeatResponse::Hosts { fence, .. }) => {
            fence.match_id == *match_id
        }
        (
            SeatRequest::ApproveHosts {
                fence,
                hosts: requested,
            },
            SeatResponse::Hosts {
                fence: actual,
                hosts,
            },
        ) => {
            *fence == *actual
                && requested.iter().all(|h| {
                    hosts
                        .iter()
                        .any(|o| o.host == *h && o.approved && !o.needs_gateway_terms)
                })
        }
        (
            SeatRequest::TableDecks { match_id, .. },
            SeatResponse::TableDecks {
                match_id: actual,
                decks,
                format,
            },
        ) => match_id == actual && decks.iter().all(|deck| table_deck(deck, *format)),
        (
            SeatRequest::Participants { match_id },
            SeatResponse::Participants {
                match_id: actual,
                seats,
                ..
            },
        ) => {
            match_id == actual
                && seats
                    .iter()
                    .flatten()
                    .all(|s| s.len() <= 32 && s.chars().all(central_api::gateway::shown_char))
        }
        _ => false,
    }
}

impl Session {
    /// Delegate the model runner's already assigned, approved seat to a worker.
    /// Its ticket opens only the ranked socket at this session's configured Central.
    ///
    /// # Errors
    /// Refuses unbound or foreign assignments, stale consent, other AI kinds and mismatched replies.
    pub fn model_handoff(
        &self,
        transport: &impl Transport,
        assignment: &api::Assignment,
        fence: api::replica::Fence,
        seat_token: Secret,
    ) -> Result<ModelHandoff, Error> {
        if !self.is_runner()
            || assignment.account != self.identity().account
            || assignment.match_id != fence.match_id
            || assignment.seat > 1
        {
            return Err(Error::Rejected);
        }
        let game = assignment.game.ok_or(Error::Rejected)?;
        let request = SeatRequest::Relay {
            fence,
            call: Call::ModelHandoff { game, seat_token },
        };
        match self.replica(transport, request)? {
            SeatResponse::Relayed {
                reply: Reply::ModelHandoff { handoff },
            } if handoff.seat == assignment.seat => Ok(handoff),
            _ => Err(Error::Rejected),
        }
    }

    /// Use this player's own Central session for a ranked command or a fenced routing read.
    ///
    /// # Errors
    /// Refuses a foreign service, invalid scope or a reply for a different operation.
    pub fn replica(
        &self,
        transport: &impl Transport,
        request: SeatRequest,
    ) -> Result<SeatResponse, Error> {
        let development = transport.endpoint().origin().starts_with("http://");
        request.validate(development)?;
        let api::Response::Replica { response } =
            self.ranked(transport, api::Request::Replicate { request })?
        else {
            return Err(Error::Rejected);
        };
        let valid = match &response {
            SeatResponse::Status { status } => {
                central_api::gateway::validate_origin(&status.origin, development).is_ok()
                    && status.head.position <= api::replica::MAX_POSITION
                    && (status.phase != Phase::Single || status.fence.generation == 0)
            }
            SeatResponse::Hosts { hosts, .. } => {
                matches!(hosts.len(), 1 | 2)
                    && hosts.iter().all(|o| o.host.valid(development))
                    && hosts.windows(2).all(|p| {
                        p[0].host.host_id != p[1].host.host_id
                            && p[0].host.origin != p[1].host.origin
                            && p[0].role != p[1].role
                    })
            }
            _ => true,
        };
        if valid {
            Ok(response)
        } else {
            Err(Error::Rejected)
        }
    }
}

/// Exchange a verified gateway's narrowly scoped replication operation with Central.
///
/// # Errors
/// Refuses invalid input, authentication failures and a mismatched or oversized reply.
pub fn replica_host(
    transport: &impl Transport,
    credential: &Token,
    request: HostRequest,
) -> Result<HostResponse, Error> {
    request.validate()?;
    let wire = crate::Request::RankedHost {
        request: api::HostRequest::Replicate { request },
    };
    let response = transport.exchange(&wire, Some(credential.into()))?;
    let (
        crate::Request::RankedHost {
            request: api::HostRequest::Replicate { request },
        },
        crate::Response::RankedHost {
            response: api::HostResponse::Replica { response },
        },
    ) = (wire, response)
    else {
        return Err(Error::Rejected);
    };
    let valid = match (request, &response) {
        (HostRequest::Work, HostResponse::Work { items, pending }) => {
            u8::try_from(items.len() + pending.len()).is_ok()
        }
        (
            HostRequest::Read { after, .. } | HostRequest::Tail { after, .. },
            HostResponse::Page {
                opening,
                setup,
                pools,
                entries,
                certified,
                ..
            },
        ) => {
            opening.position == 0
                && certified.position <= api::replica::MAX_POSITION
                && entries.len() <= api::replica::PAGE
                && setup.is_some() == pools.is_some()
                && (after == 0 || setup.is_none())
                && entries
                    .iter()
                    .zip(after + 1..)
                    .all(|(e, pos)| e.head.position == pos && pos <= api::replica::MAX_POSITION)
        }
        (HostRequest::Inspect { match_id }, HostResponse::Assignment { work }) => {
            work.fence.match_id == match_id
        }
        (HostRequest::Inspect { match_id }, HostResponse::AwaitingConsent { fence, .. }) => {
            fence.match_id == match_id
        }
        (
            HostRequest::Pulse { fence } | HostRequest::Promote { fence },
            HostResponse::Assignment { work },
        ) => fence.match_id == work.fence.match_id && work.fence.generation >= fence.generation,
        (
            HostRequest::Pulse { fence } | HostRequest::Promote { fence },
            HostResponse::AwaitingConsent { fence: actual, .. },
        ) => fence.match_id == actual.match_id && actual.generation >= fence.generation,
        (
            HostRequest::Presence { .. }
            | HostRequest::Ready { .. }
            | HostRequest::Setup { .. }
            | HostRequest::Attest { .. }
            | HostRequest::Pulse { .. }
            | HostRequest::Promote { .. },
            HostResponse::Done,
        )
        | (HostRequest::Inspect { .. }, HostResponse::Single) => true,
        _ => false,
    };
    if valid {
        Ok(response)
    } else {
        Err(Error::Rejected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api::replica::{CommandBytes, ConsentState, Fence, Head, SeatStatus};

    #[test]
    fn pending_submit_can_return_authority_status_but_never_acknowledges_another_command() {
        let fence = Fence {
            match_id: [1; 16],
            generation: 3,
        };
        let expected = Head {
            position: 7,
            chain: [8; 32],
        };
        let r = SeatRequest::Submit {
            fence,
            expected,
            command_id: [3; 16],
            body: CommandBytes::new(vec![5]).unwrap(),
        };
        let reply = |fence| SeatResponse::Status {
            status: SeatStatus {
                fence,
                phase: Phase::Paused,
                host_id: [2; 16],
                origin: "https://gate.example".into(),
                game: Some([4; 16]),
                consent: ConsentState::Ready,
                head: expected,
                clock: None,
            },
        };
        for term in [3, 4] {
            assert!(responds(
                &r,
                &reply(Fence {
                    generation: term,
                    ..fence
                }),
                Some([5; 16])
            ));
        }
        assert!(!responds(
            &r,
            &reply(Fence {
                generation: 2,
                ..fence
            }),
            Some([5; 16])
        ));
        assert!(!responds(
            &r,
            &reply(Fence {
                match_id: [9; 16],
                ..fence
            }),
            Some([5; 16])
        ));
        assert!(responds(
            &r,
            &SeatResponse::Receipt {
                command_id: [3; 16],
                position: 8
            },
            Some([5; 16])
        ));
        assert!(!responds(
            &r,
            &SeatResponse::Receipt {
                command_id: [9; 16],
                position: 8
            },
            Some([5; 16])
        ));
        assert!(!responds(
            &r,
            &SeatResponse::Receipt {
                command_id: [3; 16],
                position: 9
            },
            Some([5; 16])
        ));
    }

    const FENCE: Fence = Fence {
        match_id: [1; 16],
        generation: 3,
    };
    const OWNER: api::Id = [5; 16];

    fn answered(request: &SeatRequest, response: &SeatResponse) -> bool {
        responds(request, response, Some(OWNER))
    }

    #[test]
    fn both_table_decks_are_bound_to_the_requested_match_and_format() {
        let query = SeatRequest::TableDecks {
            placement_credit: true,
            match_id: FENCE.match_id,
            title: None,
        };
        let deck = api::replica::TableDeck {
            title: Some("Moon".into()),
            standing: Some(api::Standing {
                format: api::Format::Commander,
                track: api::Track::Deck,
                deck: None,
                elo: 1550,
                games: 1,
                wins: 1,
                losses: 0,
                draws: 0,
                career: api::Record {
                    games: 1,
                    wins: 1,
                    ..Default::default()
                },
                placement_games: 1,
                rank: api::Rank {
                    league: api::League::Unranked,
                    division: None,
                    champion_place: None,
                },
            }),
        };
        let reply = |match_id, format, second| SeatResponse::TableDecks {
            match_id,
            format,
            decks: [api::replica::TableDeck::default(), second],
        };
        let commander = api::Format::Commander;
        let valid = |d| answered(&query, &reply(FENCE.match_id, commander, d));
        assert!(valid(deck.clone()));
        let mut edited = deck.clone();
        let standing = edited.standing.as_mut().unwrap();
        standing.placement_games = 10;
        standing.rank.league = api::League::Silver;
        standing.rank.division = Some(2);
        assert!(valid(edited.clone()));
        edited.standing.as_mut().unwrap().placement_games = 11;
        assert!(!valid(edited));
        let mut missing = deck.clone();
        missing.standing.as_mut().unwrap().placement_games = 0;
        assert!(!valid(missing));
        assert!(!answered(&query, &reply([9; 16], commander, deck.clone())));
        assert!(!answered(
            &query,
            &reply(FENCE.match_id, api::Format::Standard, deck.clone())
        ));
        let mut bad = deck.clone();
        bad.title = Some("A\u{202e}B".into());
        assert!(!valid(bad));
        let mut bad = deck.clone();
        bad.standing.as_mut().unwrap().track = api::Track::Player;
        assert!(!valid(bad));
        let mut bad = deck.clone();
        bad.standing.as_mut().unwrap().deck = Some([5; 32]);
        assert!(!valid(bad));
        let mut bad = deck;
        bad.standing.as_mut().unwrap().career.losses = u32::MAX;
        assert!(!valid(bad));
    }

    #[test]
    fn an_assignment_is_this_account_s_own_for_the_deck_it_queued() {
        let join = SeatRequest::Join {
            key: [2; 16],
            format: api::Format::Standard,
            deck: [7; 32],
            ai: api::ai::AiOpponents::None,
        };
        let base = || api::Assignment {
            match_id: [1; 16],
            host_id: [3; 16],
            origin: "https://play.example".into(),
            format: api::Format::Standard,
            account: OWNER,
            seat: 1,
            deck: [7; 32],
            game: None,
            opponent_ai: None,
        };
        let reply = |key, assignment| SeatResponse::Queue {
            state: api::QueueState::Assigned { key, assignment },
        };
        assert!(answered(&join, &reply([2; 16], base())));
        assert!(!responds(&join, &reply([2; 16], base()), None));
        assert!(!responds(&join, &reply([2; 16], base()), Some([6; 16])));
        assert!(!answered(&join, &reply([9; 16], base())));
        let changes: [fn(&mut api::Assignment); 4] = [
            |a| a.format = api::Format::Commander,
            |a| a.account = [6; 16],
            |a| a.seat = 2,
            |a| a.deck[31] ^= 1,
        ];
        for change in changes {
            let mut assignment = base();
            change(&mut assignment);
            assert!(
                !answered(&join, &reply([2; 16], assignment.clone())),
                "{assignment:?}"
            );
        }
        let waiting = |key, format| SeatResponse::Queue {
            state: api::QueueState::Waiting {
                key,
                format,
                queued_at: 1,
                ai_fill_in_at: None,
            },
        };
        assert!(answered(&join, &waiting([2; 16], api::Format::Standard)));
        assert!(!answered(&join, &waiting([9; 16], api::Format::Standard)));
        assert!(!answered(&join, &waiting([2; 16], api::Format::Commander)));
        // A join that leads to no queue was not answered.
        assert!(!answered(
            &join,
            &SeatResponse::Queue {
                state: api::QueueState::Idle
            }
        ));
    }

    #[test]
    fn a_consent_counts_only_for_the_hosts_and_generation_that_were_approved() {
        use api::replica::{HostApproval, HostConsentOffer, Role};
        let host = |n: u8| HostApproval {
            epoch: 1,
            host_id: [n; 16],
            origin: format!("https://host{n}.example"),
            terms: None,
        };
        let offer = |host, approved, needs_gateway_terms| HostConsentOffer {
            host,
            role: Role::Primary,
            approved,
            needs_gateway_terms,
        };
        let request = SeatRequest::ApproveHosts {
            fence: FENCE,
            hosts: vec![host(1), host(2)],
        };
        let reply = |fence, hosts| SeatResponse::Hosts { fence, hosts };
        assert!(answered(
            &request,
            &reply(
                FENCE,
                vec![offer(host(2), true, false), offer(host(1), true, false)]
            )
        ));
        for hosts in [
            vec![],
            vec![offer(host(1), true, false)],
            vec![offer(host(1), true, false), offer(host(2), false, false)],
            vec![offer(host(1), true, false), offer(host(2), true, true)],
            vec![offer(host(1), true, false), offer(host(3), true, false)],
            // The same operator at another epoch is another disclosure.
            vec![
                offer(host(1), true, false),
                offer(
                    HostApproval {
                        epoch: 2,
                        ..host(2)
                    },
                    true,
                    false,
                ),
            ],
        ] {
            assert!(
                !answered(&request, &reply(FENCE, hosts.clone())),
                "{hosts:?}"
            );
        }
        let both = vec![offer(host(1), true, false), offer(host(2), true, false)];
        for fence in [
            Fence {
                generation: 4,
                ..FENCE
            },
            Fence {
                match_id: [9; 16],
                ..FENCE
            },
        ] {
            assert!(!answered(&request, &reply(fence, both.clone())));
        }
        let hosts = SeatRequest::Hosts { match_id: [1; 16] };
        assert!(answered(&hosts, &reply(FENCE, vec![])));
        let other = Fence {
            match_id: [9; 16],
            ..FENCE
        };
        assert!(!answered(&hosts, &reply(other, vec![])));
    }

    #[test]
    fn a_relayed_answer_fits_its_call_and_a_refusal_carries_no_body() {
        use api::replica::relay::{Call, HttpBytes, Reply, Secret};
        let secret = |text: &str| Secret::new(text.into()).unwrap();
        let good = "a".repeat(64);
        let relay = |call| SeatRequest::Relay { fence: FENCE, call };
        let admit = relay(Call::Admit {});
        let reclaim = relay(Call::Reclaim {
            bearer: secret(&good),
            game: [4; 16],
        });
        let ticket = relay(Call::SocketTicket {
            game: [4; 16],
            seat_token: secret(&good),
        });
        let http = |status, body: Option<&[u8]>| SeatResponse::Relayed {
            reply: Reply::Http {
                status,
                body: body.map(|bytes| HttpBytes::new(bytes.to_vec()).unwrap()),
            },
        };
        let socket = |text: &str| SeatResponse::Relayed {
            reply: Reply::Socket {
                ticket: secret(text),
            },
        };
        for request in [&admit, &reclaim] {
            assert!(answered(request, &http(200, Some(b"{}"))));
            for status in [202, 400, 599] {
                assert!(answered(request, &http(status, None)), "{status}");
                assert!(!answered(request, &http(status, Some(b"{}"))), "{status}");
            }
            for status in [0, 101, 199, 600] {
                assert!(!answered(request, &http(status, None)), "{status}");
            }
            assert!(!answered(request, &socket(&good)));
        }
        assert!(answered(&ticket, &socket(&good)));
        assert!(!answered(&ticket, &socket(&good[1..])));
        assert!(!answered(&ticket, &socket(&good.to_uppercase())));
        assert!(!answered(&ticket, &http(200, Some(b"{}"))));
    }

    #[test]
    fn a_model_handoff_matches_every_requested_binding_and_contains_no_upstream_identity() {
        let token = Secret::new("b".repeat(64)).unwrap();
        let request = SeatRequest::Relay {
            fence: FENCE,
            call: Call::ModelHandoff {
                game: [3; 16],
                seat_token: token.clone(),
            },
        };
        let check = |fence, game, seat, ticket| {
            let handoff = ModelHandoff {
                fence,
                game,
                seat,
                ticket,
            };
            answered(
                &request,
                &SeatResponse::Relayed {
                    reply: Reply::ModelHandoff { handoff },
                },
            )
        };
        assert!(check(FENCE, [3; 16], 1, token.clone()));
        assert!(!check(
            Fence {
                generation: FENCE.generation + 1,
                ..FENCE
            },
            [3; 16],
            1,
            token.clone()
        ));
        assert!(!check(
            Fence {
                match_id: [5; 16],
                ..FENCE
            },
            [3; 16],
            1,
            token.clone()
        ));
        assert!(!check(FENCE, [4; 16], 1, token.clone()));
        assert!(!check(FENCE, [3; 16], 2, token.clone()));
        assert!(!check(
            FENCE,
            [3; 16],
            1,
            Secret::new("opaque".into()).unwrap()
        ));
        assert!(!answered(
            &request,
            &SeatResponse::Relayed {
                reply: Reply::Socket {
                    ticket: token.clone()
                }
            }
        ));
        let handoff = ModelHandoff {
            fence: FENCE,
            game: [3; 16],
            seat: 1,
            ticket: token,
        };
        let mut wire = serde_json::to_value(&handoff).unwrap();
        assert_eq!(wire.as_object().unwrap().len(), 4);
        assert!(!format!("{handoff:?}").contains(handoff.ticket.expose()));
        wire["origin"] = serde_json::json!("https://unrelated.invalid");
        assert!(serde_json::from_value::<ModelHandoff>(wire).is_err());
    }

    #[test]
    fn a_route_and_the_names_at_a_table_are_bounded_before_they_are_shown() {
        let route = SeatRequest::RelayRoute { fence: FENCE };
        for (seat, accepted) in [(0, true), (1, true), (2, false), (255, false)] {
            let reply = SeatResponse::RelayRoute {
                origin: "https://play.example".into(),
                game: None,
                seat,
            };
            assert_eq!(answered(&route, &reply), accepted, "{seat}");
        }
        let names = SeatRequest::Participants { match_id: [1; 16] };
        let reply = |match_id, name: &str| SeatResponse::Participants {
            match_id,
            seats: [None, Some(name.into())],
            ai: [None, None],
        };
        assert!(answered(&names, &reply([1; 16], &"x".repeat(32))));
        assert!(!answered(&names, &reply([9; 16], "x")));
        for name in [
            "x".repeat(33).as_str(),
            "two\nlines",
            "over\u{202e}ride",
            "\u{feff}",
            "bell\u{7}",
        ] {
            assert!(!answered(&names, &reply([1; 16], name)), "{name:?}");
        }
    }

    #[test]
    fn no_answer_serves_a_request_of_another_kind() {
        let requests = [
            SeatRequest::RelayRoute { fence: FENCE },
            SeatRequest::Hosts { match_id: [1; 16] },
            SeatRequest::Participants { match_id: [1; 16] },
        ];
        let replies = [
            SeatResponse::RelayRoute {
                origin: "https://play.example".into(),
                game: None,
                seat: 0,
            },
            SeatResponse::Hosts {
                fence: FENCE,
                hosts: vec![],
            },
            SeatResponse::Participants {
                match_id: [1; 16],
                seats: [None, None],
                ai: [None, None],
            },
            SeatResponse::Receipt {
                command_id: [1; 16],
                position: 1,
            },
        ];
        for (i, request) in requests.iter().enumerate() {
            for (j, reply) in replies.iter().enumerate() {
                assert_eq!(answered(request, reply), i == j, "{i} {j}");
            }
        }
    }
}
