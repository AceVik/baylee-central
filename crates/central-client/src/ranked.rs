//! Competitive play through the configured Central, independent of the player's home gateway.
use super::{Error, Request, Response, Session, Token, Transport};
use central_api::ranked as api;

mod played;
mod replica;
pub use played::{PublicPlayedPage, public_played};
pub use replica::replica_host;

/// Read a public board, season or profile.
///
/// # Errors
/// Rejects private operations, transport failures and mismatched response types.
pub fn read(transport: &impl Transport, request: api::Request) -> Result<api::Response, Error> {
    if !request.is_public() {
        return Err(Error::Rejected);
    }
    exchange(transport, request, None)
}

fn exchange(
    transport: &impl Transport,
    request: api::Request,
    session: Option<&Session>,
) -> Result<api::Response, Error> {
    let wire = Request::Ranked { request };
    let reply = transport.exchange(&wire, session.map(|owner| (&owner.token).into()))?;
    match (wire, reply) {
        (Request::Ranked { request }, Response::Ranked { response })
            if responds(
                &request,
                &response,
                session.map(|owner| owner.identity().account),
            ) =>
        {
            Ok(response)
        }
        _ => Err(Error::Rejected),
    }
}

fn responds(request: &api::Request, reply: &api::Response, owner: Option<api::Id>) -> bool {
    use api::Request as Q;
    use api::Response as A;
    match (request, reply) {
        (Q::Replicate { request }, A::Replica { response }) => {
            owner.is_some() && replica::responds(request, response, owner)
        }
        (
            Q::OwnProfile { season },
            A::Profile {
                season: actual,
                account,
                ..
            },
        ) => owner == Some(*account) && season.is_none_or(|id| id == actual.id),
        (Q::PreviewDeck { format, .. }, A::DeckPreview { preview }) => preview.format == *format,
        (Q::Join { .. } | Q::Cancel { .. } | Q::Status, A::Queue { .. })
        | (Q::Seasons { .. }, A::Seasons { .. }) => true,
        (Q::Barred, A::Barred { .. }) | (Q::Elsewhere, A::Elsewhere { .. }) => owner.is_some(),
        (Q::BoardPictures { accounts }, A::BoardPictures { pictures }) => {
            pictures.len() <= accounts.len()
                && pictures.iter().all(|p| accounts.contains(&p.account))
        }
        (Q::Ai { request }, A::Ai { response }) => ai_responds(request, response, owner),
        (
            Q::Board {
                season,
                format,
                track,
                league,
                division,
                ..
            },
            A::Board {
                season: actual,
                entries,
                ..
            },
        ) => {
            season.is_none_or(|id| id == actual.id)
                && entries.iter().all(|entry| {
                    let s = &entry.standing;
                    s.format == *format
                        && s.track == *track
                        && s.rank.league == *league
                        && division.is_none_or(|number| s.rank.division == Some(number))
                })
        }
        (
            Q::Profile { target, season },
            A::Profile {
                season: actual,
                account,
                name,
                tag,
                ..
            },
        ) => {
            season.is_none_or(|id| id == actual.id)
                && match target {
                    api::ProfileTarget::Account(id) => account == id,
                    api::ProfileTarget::Handle(handle) => {
                        name.as_deref().zip(*tag).is_some_and(|(n, t)| {
                            central_api::profile::handle(n, t).eq_ignore_ascii_case(handle)
                        })
                    }
                }
        }
        _ => false,
    }
}

/// An AI runner's answer fits its question: offers answered as offers;
/// work only for this account's own seats, at most [`api::ai::MAX_GAMES`] of
/// them: an administrator who lowers `max_games` below the live matches
/// does not shorten the list, whose matches still have to be played; and a
/// carousel seat only this account's, in the format asked for and against
/// an AI.
fn ai_responds(
    request: &api::ai::Request,
    reply: &api::ai::Response,
    owner: Option<api::Id>,
) -> bool {
    use api::ai::{Request as Q, Response as A};
    match (request, reply) {
        (Q::Offer { offers }, A::Offered { until }) => offers.is_empty() == until.is_none(),
        (
            Q::Work,
            A::Work {
                assignments,
                finished,
                ..
            },
        ) => {
            owner.is_some()
                && assignments.len() <= usize::from(api::ai::MAX_GAMES)
                && finished.len() <= usize::from(api::ai::FINISHED)
                && finished.iter().all(|f| f.seat < 2)
                && assignments
                    .iter()
                    .all(|a| Some(a.account) == owner && a.seat < 2)
        }
        (Q::Carousel { format }, A::Seated { assignment }) => {
            owner == Some(assignment.account)
                && assignment.seat < 2
                && assignment.format == *format
                && assignment.opponent_ai.is_some()
        }
        (Q::Carousel { .. }, A::Unseated { .. })
        | (
            Q::Checked { .. }
            | Q::Announce { .. }
            | Q::Templates { .. }
            | Q::Report { .. }
            | Q::Paths { .. }
            | Q::Names { .. }
            | Q::Substituted { .. }
            | Q::HouseTook { .. }
            | Q::Fault { .. },
            A::Noted,
        )
        | (Q::Deck { .. } | Q::Recall { .. }, A::Deck { list: None }) => true,
        (Q::OfferDecks { offers }, A::Offered { until }) => offers.is_empty() == until.is_none(),
        (Q::Setup, A::Setup { setup }) => sound(setup),
        (Q::Deck { deck, version }, A::Deck { list: Some(list) }) => {
            list.deck.id == *deck && list.deck.version == *version && kept(list)
        }
        (Q::Recall { format, .. }, A::Deck { list: Some(list) }) => {
            list.deck.format == *format && kept(list)
        }
        (Q::ChangeDeck { base, .. }, A::Changed { version }) => {
            base.checked_add(1) == Some(*version)
        }
        _ => false,
    }
}

/// Whether Central can take the request: what it refuses for its size is not sent.
fn fits(request: &api::ai::Request) -> bool {
    use api::ai::{Request as Q, list::valid_cards, setup};
    match request {
        Q::Offer { offers } => offers.len() <= api::ai::MAX_OFFERS,
        Q::OfferDecks { offers } => setup::DeckOffer::all_valid(offers),
        Q::Checked { checks } => {
            checks.len() <= setup::MAX_DECKS && checks.iter().all(setup::DeckCheck::valid)
        }
        Q::ChangeDeck { cards, note, .. } => valid_cards(cards) && setup::valid_note(note),
        Q::Paths { paths } => api::ai::league::valid_paths(paths),
        Q::Names { names } => api::ai::name::valid_names(names),
        Q::Fault { fault } => fault.valid(),
        Q::Announce { minds } => setup::valid_minds(minds),
        Q::Templates { templates } => {
            templates.len() <= setup::MAX_TEMPLATES_A_REPORT
                && templates.iter().all(setup::Template::valid)
        }
        Q::Work
        | Q::Substituted { .. }
        | Q::HouseTook { .. }
        | Q::Carousel { .. }
        | Q::Setup
        | Q::Deck { .. }
        | Q::Recall { .. }
        | Q::Report { .. } => true,
    }
}

/// A setup within the bounds Central keeps: decks of their own, a prompt and
/// rules in range, so a runner never holds more than it was promised.
fn sound(setup: &api::ai::setup::Setup) -> bool {
    use api::ai::setup::{MAX_DECKS, valid_guidance};
    let ids: std::collections::BTreeSet<_> = setup.decks.iter().map(|deck| deck.id).collect();
    setup.decks.len() <= MAX_DECKS * api::Format::ALL.len()
        && ids.len() == setup.decks.len()
        && (setup.decks_here || setup.decks.is_empty())
        && setup
            .decks
            .iter()
            .all(|deck| api::ai::list::valid_deck_name(&deck.name))
        && setup.guidance.as_deref().is_none_or(valid_guidance)
        && setup
            .changes
            .as_ref()
            .is_none_or(api::ai::setup::DeckChanges::valid)
        && setup.seat.as_ref().is_none_or(|seat| seat.valid())
}

fn kept(list: &api::ai::setup::DeckList) -> bool {
    api::ai::list::valid_deck_name(&list.deck.name)
        && api::ai::list::valid_cards(&list.cards)
        && (list.reserve.is_empty() || api::ai::setup::valid_reserve(&list.reserve))
}

impl Session {
    /// An AI runner's operation on this account, which an administrator
    /// created as an AI player (`docs/play/ai-matches.md` section 4): its standing
    /// offers, or its settings and live matches.
    ///
    /// # Errors
    /// Rejects foreign endpoints, a person's account, offers beyond one per
    /// format or while switched off, and mismatched replies.
    pub fn ai(
        &self,
        transport: &impl Transport,
        request: api::ai::Request,
    ) -> Result<api::ai::Response, Error> {
        if !fits(&request) {
            return Err(Error::Rejected);
        }
        let api::Response::Ai { response } =
            self.ranked(transport, api::Request::Ai { request })?
        else {
            return Err(Error::Rejected);
        };
        Ok(response)
    }

    /// Ask the carousel for a match between this AI account and another AI
    /// in `format` now (`docs/play/ai-matches.md` section 7): its seat in the
    /// match made, which [`Self::ai`]'s work lists from now on too, or why
    /// none was made, which says when asking again can help.
    ///
    /// # Errors
    /// Rejects foreign endpoints, a person's account and mismatched replies,
    /// a seat against a person among them.
    pub fn ai_carousel(
        &self,
        transport: &impl Transport,
        format: api::Format,
    ) -> Result<Result<api::Assignment, api::ai::Unseated>, Error> {
        match self.ai(transport, api::ai::Request::Carousel { format })? {
            api::ai::Response::Seated { assignment } => Ok(Ok(assignment)),
            api::ai::Response::Unseated { reason } => Ok(Err(reason)),
            _ => Err(Error::Rejected),
        }
    }

    /// Preview the explicitly selected pool in this account's private deck history.
    ///
    /// # Errors
    /// Rejects foreign endpoints, invalid pools, expired sessions and mismatched replies.
    pub fn preview_ranked_deck(
        &self,
        transport: &impl Transport,
        format: api::Format,
        pool: Vec<api::PoolEntry>,
    ) -> Result<api::DeckPreview, Error> {
        if !api::valid_pool(&pool) {
            return Err(Error::Rejected);
        }
        let api::Response::DeckPreview { preview } =
            self.ranked(transport, api::Request::PreviewDeck { format, pool })?
        else {
            return Err(Error::Rejected);
        };
        Ok(preview)
    }
    /// Who has this account's place in the ranked queue, if it is its other
    /// client: the installed one or Baylee's own page, whichever queued first.
    /// While it has the place this session's ranked requests are refused.
    ///
    /// # Errors
    /// As [`Self::ranked`]; `Rejected` by a Central that knows one client only.
    pub fn ranked_elsewhere(
        &self,
        transport: &impl Transport,
    ) -> Result<Option<api::Elsewhere>, Error> {
        match self.ranked(transport, api::Request::Elsewhere)? {
            api::Response::Elsewhere { held } => Ok(held),
            _ => Err(Error::Rejected),
        }
    }

    /// Manage this account's private queue entry or read the ladder.
    ///
    /// # Errors
    /// Requires this session's configured endpoint and a valid Central reply.
    pub fn ranked(
        &self,
        transport: &impl Transport,
        request: api::Request,
    ) -> Result<api::Response, Error> {
        self.same_endpoint(transport)?;
        exchange(transport, request, Some(self))
    }
}

/// Send an availability update or match operation using a gateway credential.
///
/// # Errors
/// Central rejects unverified hosts, stale assignments and conflicting results.
pub fn host(
    transport: &impl Transport,
    credential: &Token,
    request: api::HostRequest,
) -> Result<api::HostResponse, Error> {
    match transport.exchange(&Request::RankedHost { request }, Some(credential.into()))? {
        Response::RankedHost { response } => Ok(response),
        _ => Err(Error::Rejected),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_projection_binds_the_session_and_season() {
        let owner = [1; 16];
        let season = [2; 16];
        let request = api::Request::OwnProfile {
            season: Some(season),
        };
        let reply = api::Response::Profile {
            season: api::Season {
                id: season,
                name: String::new(),
                starts: 0,
                ends: None,
            },
            account: owner,
            name: None,
            tag: None,
            formats: vec![],
            awards: vec![],
            ai: None,
        };
        assert!(responds(&request, &reply, Some(owner)));
        assert!(!responds(&request, &reply, None));
        assert!(!responds(&request, &reply, Some([9; 16])));
        assert!(!responds(
            &api::Request::OwnProfile {
                season: Some([4; 16])
            },
            &reply,
            Some(owner)
        ));
    }

    #[test]
    fn whoever_is_kept_out_is_told_and_nobody_else() {
        let told = api::Response::Barred { bar: None };
        assert!(responds(&api::Request::Barred, &told, Some([1; 16])));
        assert!(!responds(&api::Request::Barred, &told, None));
        assert!(!responds(&api::Request::Status, &told, Some([1; 16])));
    }

    /// An administrator lowered `max_games` to one under two live matches:
    /// the runner still reads both, and never more than the hard maximum.
    #[test]
    fn work_lists_every_live_match_up_to_the_hard_maximum() {
        let owner = [1; 16];
        let seat = |n: u8| api::Assignment {
            match_id: [n; 16],
            host_id: [2; 16],
            origin: "https://play.example".into(),
            format: api::Format::Standard,
            account: owner,
            seat: n % 2,
            deck: [3; 32],
            game: None,
            opponent_ai: None,
        };
        let work = |count: u8| api::Response::Ai {
            response: api::ai::Response::Work {
                settings: api::ai::Settings {
                    badge: api::ai::AiBadge {
                        kind: api::ai::AiKind::House,
                        label: "Haus-KI".into(),
                    },
                    profile: "house:expert".into(),
                    enabled: true,
                    max_games: 1,
                },
                assignments: (0..count).map(seat).collect(),
                finished: Vec::new(),
            },
        };
        let request = api::Request::Ai {
            request: api::ai::Request::Work,
        };
        for count in [0, 2, api::ai::MAX_GAMES] {
            assert!(responds(&request, &work(count), Some(owner)), "{count}");
        }
        assert!(!responds(
            &request,
            &work(api::ai::MAX_GAMES + 1),
            Some(owner)
        ));
        assert!(!responds(&request, &work(2), Some([9; 16])));
        assert!(!responds(&request, &work(2), None));
    }

    /// A deck answered is the one asked for, a setup is within its bounds, and
    /// a change is the next version; no answer of one answers another.
    #[test]
    fn a_setup_and_its_decks_answer_their_own_question() {
        use api::ai::{Request as Q, Response as A, list::DeckCard, setup};
        let ask = |request: Q, reply: A| {
            responds(
                &api::Request::Ai { request },
                &api::Response::Ai { response: reply },
                Some([1; 16]),
            )
        };
        let deck = setup::SetupDeck {
            id: [2; 16],
            version: 3,
            format: api::Format::Standard,
            name: "Inseln".into(),
            exchanges: 0,
        };
        let held = |deck: &setup::SetupDeck, count| A::Deck {
            list: Some(setup::DeckList {
                deck: deck.clone(),
                cards: vec![DeckCard {
                    count,
                    name: "Island".into(),
                    section: central_api::assistant::Section::Main,
                }],
                reserve: vec![],
            }),
        };
        let asked = |version| Q::Deck {
            deck: [2; 16],
            version,
        };
        assert!(ask(asked(3), held(&deck, 60)) && ask(asked(3), A::Deck { list: None }));
        assert!(!ask(asked(2), held(&deck, 60)) && !ask(asked(3), held(&deck, 0)));
        assert!(!ask(
            Q::Recall {
                format: api::Format::Commander,
                commitment: [0; 32]
            },
            held(&deck, 60)
        ));
        let held = |decks_here, decks| A::Setup {
            setup: setup::Setup {
                revision: 1,
                decks_here,
                decks,
                guidance: None,
                changes: None,
                seat: None,
                name_wanted: false,
            },
        };
        assert!(ask(Q::Setup, held(true, vec![deck.clone()])));
        assert!(!ask(Q::Setup, held(false, vec![deck.clone()])));
        assert!(!ask(Q::Setup, held(true, vec![deck.clone(), deck])));
        assert!(!ask(Q::Work, held(true, vec![])) && !ask(Q::Setup, A::Noted));
        let change = Q::ChangeDeck {
            deck: [2; 16],
            base: 3,
            cards: vec![],
            note: "n".into(),
            banned: vec![],
        };
        assert!(ask(change.clone(), A::Changed { version: 4 }));
        assert!(!ask(change, A::Changed { version: 5 }));
    }

    /// A carousel seat is this account's, in the format it asked for, and
    /// against an AI; a reason is read as it comes; the carousel's answers
    /// answer no other request.
    #[test]
    fn a_carousel_seat_is_the_account_s_own_against_an_ai() {
        let owner = [1; 16];
        let assignment = api::Assignment {
            match_id: [7; 16],
            host_id: [2; 16],
            origin: "https://play.example".into(),
            format: api::Format::Highlander,
            account: owner,
            seat: 1,
            deck: [3; 32],
            game: None,
            opponent_ai: Some(api::ai::AiBadge {
                kind: api::ai::AiKind::Net,
                label: "Netz".into(),
            }),
        };
        let request = api::Request::Ai {
            request: api::ai::Request::Carousel {
                format: api::Format::Highlander,
            },
        };
        let seated = |assignment: api::Assignment| api::Response::Ai {
            response: api::ai::Response::Seated { assignment },
        };
        assert!(responds(&request, &seated(assignment.clone()), Some(owner)));
        for wrong in [
            api::Assignment {
                account: [9; 16],
                ..assignment.clone()
            },
            api::Assignment {
                seat: 2,
                ..assignment.clone()
            },
            api::Assignment {
                format: api::Format::Standard,
                ..assignment.clone()
            },
            api::Assignment {
                opponent_ai: None,
                ..assignment.clone()
            },
        ] {
            assert!(!responds(&request, &seated(wrong), Some(owner)));
        }
        assert!(!responds(&request, &seated(assignment.clone()), None));
        for reason in [
            api::ai::Unseated::Off,
            api::ai::Unseated::Offer,
            api::ai::Unseated::Tomorrow,
            api::ai::Unseated::Later,
        ] {
            let reply = api::Response::Ai {
                response: api::ai::Response::Unseated { reason },
            };
            assert!(responds(&request, &reply, Some(owner)));
            let work = api::Request::Ai {
                request: api::ai::Request::Work,
            };
            assert!(!responds(&work, &reply, Some(owner)));
        }
        let offered = api::Response::Ai {
            response: api::ai::Response::Offered { until: None },
        };
        assert!(!responds(&request, &offered, Some(owner)));
        let work = api::Request::Ai {
            request: api::ai::Request::Work,
        };
        assert!(!responds(&work, &seated(assignment), Some(owner)));
    }
}
