//! How an administrator sets AI players up (`docs/play/ai-setup.md` §11, §12):
//! decks Central holds and the runner checks, one drawn evenly for each match
//! and before its opponent is known; a rating set by hand for an AI alone;
//! the prompt and the deck changes of a language model.
use super::ai::{ai, count, desk, forget, person, runner, runner_token, settings, sql};
use super::carousel::play_out;
use super::{
    AccountStore, DatabaseConnection, Error, ServerKeys, Token, api, ready, setup_gateway,
};
use central_api::admin::AiPlayerSettings;
use central_api::admin::ai::{
    AiAdmin, AiAdminAnswer, AiSetup, CheckState, DeckSource, DeckVersion, NewAi, NewDeck,
    RunnerRead, StartRating,
};
use central_api::assistant::Section;
use central_api::ranked::ai::list::DeckCard;
use central_api::ranked::ai::setup::{
    DeckChanges, DeckCheck, DeckList, DeckOffer, Problem, Setup, SetupDeck, Template,
    TemplateSource, Verdict,
};
use central_api::ranked::ai::{AiKind, Offer, Request as Ask, Response as Told};
use central_api::ranked::{Format, HostRequest, League};
use central_postgres::{RankedHostCredential::Registered, appoint_admin, sweep};
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value, prelude::Uuid};
use std::collections::BTreeSet;

/// No other suite plays an AI in this format at the same time.
const FORMAT: Format = Format::Highlander;

fn cards(name: &str) -> Vec<DeckCard> {
    vec![
        DeckCard {
            count: 40,
            name: "Island".into(),
            section: Section::Main,
        },
        DeckCard {
            count: 20,
            name: name.into(),
            section: Section::Main,
        },
    ]
}

fn list(name: &str) -> NewDeck {
    NewDeck {
        format: FORMAT,
        name: Some(name.into()),
        source: DeckSource::List { cards: cards(name) },
    }
}

fn rules(after_loss: u8) -> DeckChanges {
    DeckChanges {
        after_loss,
        after_drop: 3,
        colours: Some("UR".into()),
        sets: vec!["m11".into()],
        forbidden: vec!["Sol Ring".into()],
    }
}

/// The fixture's administrator and the two AIs with their runner sessions.
struct Desk<'a> {
    store: &'a AccountStore,
    db: &'a DatabaseConnection,
    cookie: Token,
    /// A language model with three own decks.
    model: [u8; 16],
    model_runner: Token,
    /// A house AI.
    house: [u8; 16],
    house_runner: Token,
}

impl Desk<'_> {
    async fn admin(&self, request: AiAdmin) -> Result<Option<AiAdminAnswer>, Error> {
        self.store.ai_setup_admin(&self.cookie, &request).await
    }

    async fn done(&self, request: AiAdmin) {
        assert_eq!(self.admin(request.clone()).await, Ok(None), "{request:?}");
    }

    async fn setup(&self, account: [u8; 16]) -> AiSetup {
        let Ok(Some(AiAdminAnswer::Setups { setups })) = self.admin(AiAdmin::Setups).await else {
            panic!("the setups are read");
        };
        setups.into_iter().find(|s| s.account == account).unwrap()
    }

    async fn versions(&self, deck: [u8; 16]) -> Vec<DeckVersion> {
        match self.admin(AiAdmin::Deck { deck }).await.unwrap() {
            Some(AiAdminAnswer::Deck { versions, .. }) => versions,
            other => panic!("{other:?}"),
        }
    }

    /// What the runner of `session` reads.
    async fn read(&self, session: &Token) -> Setup {
        match ai(self.store, session, Ask::Setup).await.unwrap() {
            Told::Setup { setup } => setup,
            other => panic!("{other:?}"),
        }
    }

    /// The runner of `session` finds every deck of the draw legal, each under
    /// a commitment of its own, which it answers.
    async fn pass(&self, session: &Token) -> Vec<(SetupDeck, [u8; 32])> {
        let decks: Vec<_> = self
            .read(session)
            .await
            .decks
            .into_iter()
            .map(|deck| {
                let mut commitment = [0; 32];
                commitment[..16].copy_from_slice(&deck.id);
                commitment[31] = u8::try_from(deck.version).unwrap();
                (deck, commitment)
            })
            .collect();
        let checks = decks
            .iter()
            .map(|(deck, commitment)| DeckCheck {
                deck: deck.id,
                version: deck.version,
                verdict: Verdict::Passed {
                    commitment: *commitment,
                },
            })
            .collect();
        assert_eq!(
            ai(self.store, session, Ask::Checked { checks }).await,
            Ok(Told::Noted)
        );
        decks
    }

    async fn offer(&self, session: &Token, decks: &[[u8; 32]]) -> Result<Told, Error> {
        ai(
            self.store,
            session,
            Ask::OfferDecks {
                offers: vec![DeckOffer {
                    format: FORMAT,
                    decks: decks.to_vec(),
                }],
            },
        )
        .await
    }

    /// What a runner from before the setup asks: one deck of its machine.
    async fn single(&self, session: &Token, deck: [u8; 32]) -> Result<Told, Error> {
        let offers = vec![Offer {
            format: FORMAT,
            deck,
        }];
        ai(self.store, session, Ask::Offer { offers }).await
    }

    /// The list the runner of `session` finds again by its commitment.
    async fn recall(&self, session: &Token, commitment: [u8; 32]) -> Option<DeckList> {
        let format = FORMAT;
        match ai(self.store, session, Ask::Recall { format, commitment }).await {
            Ok(Told::Deck { list }) => list,
            other => panic!("{other:?}"),
        }
    }

    /// The deck drawn for the AI's next match, if it offers one.
    async fn drawn(&self, account: [u8; 16]) -> Option<[u8; 32]> {
        self.db
            .query_one_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "SELECT commitment FROM central_identity.ai_offers
                 WHERE account_id = $1 AND format = $2",
                vec![Uuid::from_bytes(account).into(), FORMAT.as_str().into()],
            ))
            .await
            .unwrap()
            .map(|row| {
                row.try_get::<Vec<u8>>("", "commitment")
                    .unwrap()
                    .try_into()
                    .unwrap()
            })
    }

    async fn enable(&self, account: [u8; 16], on: bool) {
        self.store
            .set_ai_enabled(&self.cookie, account, on)
            .await
            .unwrap();
    }
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let (owner, _, _) = person(store, keys, "as-fixture-owner").await;
    let (_, admin_id, admin) = person(store, keys, "as-fixture-admin").await;
    let (_, pia, pia_identity) = person(store, keys, "as-fixture-pia").await;
    appoint_admin(db, "as-fixture-admin").await.unwrap();
    let cookie = desk(store, admin).await;
    let nobody = desk(store, pia_identity).await;
    assert_eq!(
        store.ai_setup_admin(&nobody, &AiAdmin::Setups).await,
        Err(Error::Rejected),
        "only an administrator"
    );
    let (model, house) = creating(store, db, &cookie).await;
    let token = runner_token(store, &cookie, &[model, house]).await;
    let desk = Desk {
        store,
        db,
        model_runner: runner(store, &token, model).await,
        house_runner: runner(store, &token, house).await,
        cookie,
        model,
        house,
    };
    let (_, host, _) = setup_gateway(store, db, &owner).await;
    store
        .ranked_host(Registered(&host), ready(8))
        .await
        .unwrap();
    sql(
        db,
        "UPDATE central_identity.ai_settings SET carousel_games = 4, carousel_daily = 10000,
           global_seats = 16, host_reserve = 0",
        vec![],
    )
    .await;

    choosing(&desk).await;
    checking(&desk).await;
    offering(&desk).await;
    drawing(&desk, &host).await;
    changing(&desk).await;
    improving(&desk).await;
    rating(&desk, &host, pia).await;
    moving_a_rating(&desk).await;
    carrying(&desk).await;
    starting(&desk, &host).await;
    leaving(&desk).await;
    forgetting(&desk, pia).await;

    // Clean up: this suite shares the instance, and the administration's
    // suite pages through every event.
    sql(
        db,
        "UPDATE central_identity.ai_settings SET carousel_games = 0, carousel_daily = 0,
           global_seats = 8, host_reserve = 2",
        vec![],
    )
    .await;
    let named: Vec<Uuid> = [admin_id, model, house]
        .iter()
        .map(|account| Uuid::from_bytes(*account))
        .collect();
    sql(
        db,
        "DELETE FROM central_identity.audit_events
         WHERE actor_account = ANY($1) OR account_id = ANY($1)",
        vec![named.into()],
    )
    .await;
    sql(db, "DELETE FROM central_identity.ai_templates", vec![]).await;
    forget(db, &[model, house]).await;
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE username_key LIKE 'as-fixture-%'",
        vec![],
    )
    .await;
}

/// An AI is created with everything it needs in one step, or not at all.
async fn creating(
    store: &AccountStore,
    db: &DatabaseConnection,
    cookie: &Token,
) -> ([u8; 16], [u8; 16]) {
    let plan = NewAi {
        settings: AiPlayerSettings {
            kind: AiKind::Model,
            profile: "model:haiku-high".into(),
            label: "Claude Haiku · Hoch".into(),
            max_games: 2,
            daily_games: Some(5_000),
            display_name: "KI-Einrichtung-M".into(),
        },
        tag: None,
        ratings: vec![StartRating {
            format: FORMAT,
            elo: 1_800,
        }],
        decks: vec![list("Opt"), list("Shock"), list("Duress")],
        guidance: Some("Spiele fair.\nKeine Kombos.".into()),
        changes: Some(rules(1)),
    };
    let create = |plan: NewAi| async {
        store
            .ai_setup_admin(
                cookie,
                &AiAdmin::Create {
                    plan: Box::new(plan),
                },
            )
            .await
    };
    let made = async |plan: NewAi| match create(plan).await {
        Ok(Some(AiAdminAnswer::Created { account, .. })) => account,
        other => panic!("{other:?}"),
    };
    // One part that cannot be made takes the whole AI with it.
    let accounts = "SELECT count(*) AS n FROM central_identity.ai_players";
    let before = count(db, accounts, vec![]).await;
    let mut wrong = plan.clone();
    wrong.decks.push(NewDeck {
        format: FORMAT,
        name: None,
        source: DeckSource::Template {
            source: TemplateSource::House,
            key: "nobody-reported-it".into(),
        },
    });
    assert_eq!(create(wrong).await, Err(Error::Conflict));
    assert_eq!(count(db, accounts, vec![]).await, before);

    let model = made(plan).await;
    let house = made(NewAi {
        settings: AiPlayerSettings {
            max_games: 2,
            ..settings("house:expert", "KI-Einrichtung-H")
        },
        tag: None,
        ratings: vec![StartRating {
            format: FORMAT,
            elo: 1_800,
        }],
        decks: vec![],
        guidance: None,
        changes: None,
    })
    .await;
    // Switched off, and the rating it starts with is what the search reads.
    assert_eq!(
        count(
            db,
            "SELECT count(*) AS n FROM central_identity.ranked_ratings r
             JOIN central_identity.ai_players p USING (account_id)
             WHERE p.account_id = ANY($1) AND NOT p.enabled AND r.format = 'highlander'
               AND r.elo = 1800 AND r.queue_elo = 1800 AND r.score = 1800 AND r.placement = 1800
               AND r.games = 0",
            vec![vec![Uuid::from_bytes(model), Uuid::from_bytes(house)].into()],
        )
        .await,
        2
    );
    (model, house)
}

/// What the administrator reads, and what each runner is told: the prompt
/// and the rules leave Central for a language model alone.
async fn choosing(desk: &Desk<'_>) {
    let model = desk.setup(desk.model).await;
    assert_eq!(model.decks.len(), 3);
    assert!(
        model
            .decks
            .iter()
            .all(|d| d.check == CheckState::Waiting && d.in_draw && d.copies == 60)
    );
    assert_eq!((model.guidance, model.runner), (Some(1), RunnerRead::Never));
    let [rating] = model.ratings.as_slice() else {
        panic!("one rating");
    };
    assert_eq!(
        (rating.elo, rating.games, rating.rank.league),
        (1_800, 0, League::Unranked)
    );
    assert_eq!(rating.by_hand.map(|hand| hand.elo), Some(1_800));

    let told = desk.read(&desk.model_runner).await;
    assert!(told.decks_here && told.decks.len() == 3);
    assert_eq!(
        told.guidance.as_deref(),
        Some("Spiele fair.\nKeine Kombos.")
    );
    assert_eq!(told.changes, Some(rules(1)));
    assert!(told.seat.is_none() && !told.name_wanted);
    assert!(
        told.decks.iter().all(|deck| deck.exchanges == 0),
        "nothing lost, nothing to exchange"
    );
    assert_eq!(desk.setup(desk.model).await.runner, RunnerRead::Current);
    // The house AI has no deck here and no prompt: its runner plays what its
    // machine holds. Not even a stray row reaches it.
    for request in [
        AiAdmin::SetGuidance {
            account: desk.house,
            base: 0,
            text: Some("x".into()),
        },
        AiAdmin::SetDeckChanges {
            account: desk.house,
            rules: Some(rules(1)),
        },
    ] {
        assert_eq!(desk.admin(request).await, Err(Error::Rejected));
    }
    sql(
        desk.db,
        "INSERT INTO central_identity.ai_guidance (account_id, version, body) VALUES ($1, 1, 'x')",
        vec![Uuid::from_bytes(desk.house).into()],
    )
    .await;
    let told = desk.read(&desk.house_runner).await;
    assert!(!told.decks_here && told.guidance.is_none() && told.changes.is_none());

    // A prompt is changed from the newest version only, and none is one too.
    let prompt = |base, text: Option<&str>| AiAdmin::SetGuidance {
        account: desk.model,
        base,
        text: text.map(str::to_owned),
    };
    assert_eq!(
        desk.admin(prompt(0, Some("late"))).await,
        Err(Error::Conflict)
    );
    desk.done(prompt(1, None)).await;
    assert_eq!(desk.setup(desk.model).await.runner, RunnerRead::Behind);
    assert_eq!(desk.read(&desk.model_runner).await.guidance, None);
    desk.done(prompt(2, Some("Neu."))).await;
    let Ok(Some(AiAdminAnswer::History { guidance, ratings })) = desk
        .admin(AiAdmin::History {
            account: desk.model,
        })
        .await
    else {
        panic!("the history is read");
    };
    assert_eq!(
        guidance.iter().map(|g| g.version).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert_eq!(guidance[0].text.as_deref(), Some("Neu."));
    assert_eq!((ratings[0].before, ratings[0].at_start), (None, true));
}

/// A deck is played once the runner's check passed, never before; ready-made
/// decks and minds are what the runners reported.
async fn checking(desk: &Desk<'_>) {
    let store = desk.store;
    let first = desk.read(&desk.model_runner).await.decks[0].clone();
    let check = |verdict| Ask::Checked {
        checks: vec![DeckCheck {
            deck: first.id,
            version: first.version,
            verdict,
        }],
    };
    let state = async || {
        let setup = desk.setup(desk.model).await;
        setup
            .decks
            .into_iter()
            .find(|d| d.id == first.id)
            .unwrap()
            .check
    };
    // Another AI's runner says nothing about this deck, and reads none of it.
    let passed = || Verdict::Passed {
        commitment: [9; 32],
    };
    assert_eq!(
        ai(store, &desk.house_runner, check(passed())).await,
        Ok(Told::Noted)
    );
    assert_eq!(state().await, CheckState::Waiting);
    let asked = Ask::Deck {
        deck: first.id,
        version: 1,
    };
    assert_eq!(
        ai(store, &desk.house_runner, asked.clone()).await,
        Ok(Told::Deck { list: None })
    );
    let Ok(Told::Deck { list: Some(found) }) = ai(store, &desk.model_runner, asked).await else {
        panic!("its own deck");
    };
    assert_eq!((found.deck, found.cards), (first.clone(), cards("Opt")));

    let problems = vec!["«Opt» is not legal in highlander".to_owned()];
    ai(
        store,
        &desk.model_runner,
        check(Verdict::Refused {
            problems: problems.clone(),
        }),
    )
    .await
    .unwrap();
    assert_eq!(state().await, CheckState::Refused(problems));
    // None of its decks passed: it stays off. One without decks here plays
    // its runner's.
    assert_eq!(
        store.set_ai_enabled(&desk.cookie, desk.model, true).await,
        Err(Error::Conflict)
    );
    desk.enable(desk.house, true).await;
    ai(store, &desk.model_runner, check(passed()))
        .await
        .unwrap();
    assert_eq!(state().await, CheckState::Passed);
    desk.enable(desk.model, true).await;
    // Its decks are here, so nothing else is offered.
    assert_eq!(
        desk.offer(&desk.model_runner, &[[8; 32]]).await,
        Err(Error::Conflict)
    );
    assert_eq!(
        desk.single(&desk.model_runner, [8; 32]).await,
        Err(Error::Conflict),
        "nor by a runner that never reads the setup"
    );
    assert!(desk.single(&desk.model_runner, [9; 32]).await.is_ok());
    assert!(desk.offer(&desk.model_runner, &[[9; 32]]).await.is_ok());
    // Without a deck here its runner's machine decides.
    assert!(desk.single(&desk.house_runner, [7; 32]).await.is_ok());
    assert_eq!(desk.drawn(desk.house).await, Some([7; 32]));
    assert_eq!(
        desk.offer(&desk.model_runner, &[[9; 32], [8; 32]]).await,
        Err(Error::Conflict)
    );
}

/// Ready-made decks and minds are what the runners reported; a ready-made
/// deck and another AI's become a copy of its own.
async fn offering(desk: &Desk<'_>) {
    let store = desk.store;
    let first = desk.read(&desk.model_runner).await.decks[0].id;
    let template = Template {
        source: TemplateSource::House,
        key: "azure-tempo".into(),
        format: FORMAT,
        name: "Azure Tempo".into(),
        cards: cards("Ponder"),
    };
    for request in [
        Ask::Templates {
            templates: vec![template.clone()],
        },
        Ask::Announce {
            minds: vec!["house:expert".into(), "net:sample".into()],
        },
        Ask::Report {
            problem: Some(Problem::MindNotReady),
        },
    ] {
        assert_eq!(
            ai(store, &desk.house_runner, request).await,
            Ok(Told::Noted)
        );
    }
    assert_eq!(
        desk.setup(desk.house).await.problem,
        Some(Problem::MindNotReady)
    );
    // A ready-made deck is looked after by the runner that named it first.
    let other = Template {
        cards: cards("Shock"),
        ..template.clone()
    };
    let again = Ask::Templates {
        templates: vec![other],
    };
    assert_eq!(ai(store, &desk.model_runner, again).await, Ok(Told::Noted));
    let asked = AiAdmin::Template {
        format: FORMAT,
        source: TemplateSource::House,
        key: "azure-tempo".into(),
    };
    assert_eq!(
        desk.admin(asked).await,
        Ok(Some(AiAdminAnswer::Template {
            template: template.clone()
        }))
    );
    let Ok(Some(AiAdminAnswer::Choices { minds, templates })) = desk.admin(AiAdmin::Choices).await
    else {
        panic!("the choices are read");
    };
    let seen = |name: &str| {
        minds
            .iter()
            .find(|m| m.profile == name)
            .map(|m| m.seen_at.is_some())
    };
    assert_eq!(seen("net:sample"), Some(true));
    assert_eq!(seen("house:novice"), Some(false));
    assert_eq!(seen("model:haiku-high"), Some(false), "an AI plays it here");
    assert!(templates.iter().any(|t| t.key == "azure-tempo"));
    for source in [
        DeckSource::Template {
            source: TemplateSource::House,
            key: "azure-tempo".into(),
        },
        DeckSource::Copy { deck: first },
    ] {
        desk.done(AiAdmin::AddDeck {
            account: desk.house,
            deck: NewDeck {
                format: FORMAT,
                name: None,
                source,
            },
        })
        .await;
    }
    let names: Vec<_> = desk
        .setup(desk.house)
        .await
        .decks
        .into_iter()
        .map(|d| d.name)
        .collect();
    assert_eq!(names, ["Azure Tempo", "Opt"]);
    // From the first deck here on, the machine's is offered no more: neither
    // the offer that stood nor one made again.
    assert_eq!(desk.drawn(desk.house).await, None);
    assert_eq!(
        desk.single(&desk.house_runner, [7; 32]).await,
        Err(Error::Conflict)
    );
    assert_eq!(desk.drawn(desk.house).await, None);
}

/// One deck is drawn when the offer is made and stays while it is renewed;
/// the match takes exactly that one, and the next is drawn with it. Over
/// many matches every deck comes up.
async fn drawing(desk: &Desk<'_>, host: &Token) {
    let store = desk.store;
    let ours: Vec<[u8; 32]> = desk
        .pass(&desk.model_runner)
        .await
        .into_iter()
        .map(|(_, commitment)| commitment)
        .collect();
    let theirs: Vec<[u8; 32]> = desk
        .pass(&desk.house_runner)
        .await
        .into_iter()
        .map(|(_, commitment)| commitment)
        .collect();
    assert_eq!((ours.len(), theirs.len()), (3, 2));
    desk.offer(&desk.model_runner, &ours).await.unwrap();
    desk.offer(&desk.house_runner, &theirs).await.unwrap();
    assert_eq!(
        desk.setup(desk.house).await.problem,
        None,
        "an offer is the end of a problem"
    );
    // Asking again never draws again: with three decks, thirty renewals that
    // drew would keep one with a chance of one in 3^30.
    let first = desk.drawn(desk.model).await.unwrap();
    assert!(ours.contains(&first));
    for _ in 0..30 {
        desk.offer(&desk.model_runner, &ours).await.unwrap();
        assert_eq!(desk.drawn(desk.model).await, Some(first));
    }
    let mut played = BTreeSet::new();
    let mut partners = BTreeSet::new();
    for round in 0..48 {
        let (before, partner) = (
            desk.drawn(desk.model).await.unwrap(),
            desk.drawn(desk.house).await.unwrap(),
        );
        let Ok(Told::Seated { assignment }) =
            ai(store, &desk.model_runner, Ask::Carousel { format: FORMAT }).await
        else {
            panic!("the carousel seats round {round}");
        };
        // The seat is bound to the deck that was drawn before it existed.
        assert_eq!(assignment.deck, before);
        assert_eq!(
            count(
                desk.db,
                "SELECT count(*) AS n FROM central_identity.ranked_matches
                 WHERE id = $1 AND $2 IN (commitment_a, commitment_b)
                   AND $3 IN (commitment_a, commitment_b)",
                vec![
                    Uuid::from_bytes(assignment.match_id).into(),
                    before.to_vec().into(),
                    partner.to_vec().into(),
                ],
            )
            .await,
            1
        );
        played.insert(before);
        partners.insert(partner);
        void(store, host, assignment.match_id).await;
    }
    // A fair draw misses one of three in 48 matches once in 10^8.
    assert_eq!(played, ours.iter().copied().collect());
    assert_eq!(partners, theirs.iter().copied().collect());
    drawing_again(desk, host, &ours).await;
}

/// Two matches at once each have the deck drawn for them; a deck that left
/// the set is not kept; an older runner's single deck is taken as it is.
async fn drawing_again(desk: &Desk<'_>, host: &Token, ours: &[[u8; 32]]) {
    let store = desk.store;
    let mut both = Vec::new();
    for _ in 0..2 {
        let before = desk.drawn(desk.model).await.unwrap();
        let Ok(Told::Seated { assignment }) =
            ai(store, &desk.model_runner, Ask::Carousel { format: FORMAT }).await
        else {
            panic!("two at once");
        };
        assert_eq!(assignment.deck, before);
        both.push(assignment.match_id);
    }
    for match_id in both {
        void(store, host, match_id).await;
    }
    let kept = desk.drawn(desk.model).await.unwrap();
    let others: Vec<_> = ours.iter().copied().filter(|d| *d != kept).collect();
    desk.offer(&desk.model_runner, &others).await.unwrap();
    assert!(others.contains(&desk.drawn(desk.model).await.unwrap()));
    desk.single(&desk.model_runner, kept).await.unwrap();
    let Ok(Told::Seated { assignment }) =
        ai(store, &desk.model_runner, Ask::Carousel { format: FORMAT }).await
    else {
        panic!("the single deck plays");
    };
    void(store, host, assignment.match_id).await;
    assert_eq!(assignment.deck, kept);
    assert_eq!(desk.drawn(desk.model).await, Some(kept));
}

async fn void(store: &AccountStore, host: &Token, match_id: api::Id) {
    store
        .ranked_host(Registered(host), HostRequest::Void { match_id })
        .await
        .unwrap();
}

/// The same version checked again while a match may be under way with it:
/// refused, or passed under another commitment, it is still found by the one
/// the match is bound to. The last eight are kept.
async fn rechecking(desk: &Desk<'_>, drawn: &SetupDeck, old: [u8; 32]) {
    let check = async |verdict| {
        let asked = Ask::Checked {
            checks: vec![DeckCheck {
                deck: drawn.id,
                version: drawn.version,
                verdict,
            }],
        };
        let told = ai(desk.store, &desk.model_runner, asked).await;
        assert_eq!(told, Ok(Told::Noted));
    };
    let found = async |commitment| desk.recall(&desk.model_runner, commitment).await.is_some();
    check(Verdict::Refused {
        problems: vec!["«Opt» is banned in highlander".into()],
    })
    .await;
    assert!(found(old).await, "refused now, and the match goes on");
    assert_eq!(
        desk.single(&desk.model_runner, old).await,
        Err(Error::Conflict),
        "but no new one begins with it"
    );
    for other in 100..108 {
        check(Verdict::Passed {
            commitment: [other; 32],
        })
        .await;
        assert!(found([other; 32]).await);
    }
    assert!(found(old).await && found([100; 32]).await);
    check(Verdict::Passed { commitment: old }).await;
    assert!(found(old).await && found([107; 32]).await && !found([1; 32]).await);
}

/// Who changed a setup goes with that account, and after three years; the
/// setup itself stays.
async fn forgetting(desk: &Desk<'_>, person: [u8; 16]) {
    let model: Value = Uuid::from_bytes(desk.model).into();
    let known = async |version: i32| {
        let kept = "SELECT count(*) AS n FROM central_identity.ai_guidance
             WHERE account_id = $1 AND version = $2 AND changed_by IS NOT NULL";
        count(desk.db, kept, vec![model.clone(), version.into()]).await == 1
    };
    assert!(known(1).await && known(2).await && known(3).await);
    sql(
        desk.db,
        "UPDATE central_identity.ai_guidance SET created_at = clock_timestamp()
           - CASE version WHEN 1 THEN interval '3 years 1 day' ELSE interval '3 years' - interval '1 day' END
         WHERE account_id = $1 AND version < 3",
        vec![model.clone()],
    )
    .await;
    sweep(desk.db).await.unwrap();
    assert!(!known(1).await && known(2).await && known(3).await);
    let who: Value = Uuid::from_bytes(person).into();
    let theirs = "UPDATE central_identity.ai_guidance SET changed_by = $2
         WHERE account_id = $1 AND version = 3";
    sql(desk.db, theirs, vec![model.clone(), who.clone()]).await;
    let gone = "DELETE FROM central_identity.accounts WHERE id = $1";
    sql(desk.db, gone, vec![who]).await;
    assert!(known(2).await && !known(3).await);
    let all = "SELECT count(*) AS n FROM central_identity.ai_guidance WHERE account_id = $1";
    assert_eq!(count(desk.db, all, vec![model]).await, 3);
}

/// A changed deck waits for its check again and leaves the draw at once; a
/// match made with the version before still finds its cards.
async fn changing(desk: &Desk<'_>) {
    let decks = desk.pass(&desk.model_runner).await;
    let all: Vec<_> = decks.iter().map(|(_, commitment)| *commitment).collect();
    desk.offer(&desk.model_runner, &all).await.unwrap();
    let (first, old) = decks[0].clone();
    rechecking(desk, &first, old).await;
    let change = |base, name: &str, list: &str| AiAdmin::ChangeDeck {
        deck: first.id,
        base,
        name: name.into(),
        cards: cards(list),
    };
    assert_eq!(
        desk.admin(change(2, "Opt", "Ponder")).await,
        Err(Error::Conflict)
    );
    // A name alone keeps version, check and offer.
    desk.done(change(1, "Optionen", "Opt")).await;
    assert!(desk.drawn(desk.model).await.is_some());
    desk.done(change(1, "Optionen", "Ponder")).await;
    assert_eq!(desk.drawn(desk.model).await, None);
    let setup = desk.setup(desk.model).await;
    let now = setup.decks.iter().find(|d| d.id == first.id).unwrap();
    assert_eq!(
        (now.version, now.name.as_str(), &now.check),
        (2, "Optionen", &CheckState::Waiting)
    );
    assert_eq!(
        desk.offer(&desk.model_runner, &all).await,
        Err(Error::Conflict)
    );
    desk.offer(&desk.model_runner, &all[1..]).await.unwrap();
    let found = desk.recall(&desk.model_runner, old).await;
    let found = found.expect("the match under way finds its deck");
    assert_eq!((found.deck.version, found.cards), (1, cards("Opt")));
    // Taken back: the older cards as a new version, checked anew.
    desk.done(AiAdmin::RestoreDeck {
        deck: first.id,
        base: 2,
        version: 1,
    })
    .await;
    let versions = desk.versions(first.id).await;
    assert_eq!(
        versions.iter().map(|v| v.version).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    assert_eq!((&versions[0].cards, versions[0].moved), (&cards("Opt"), 20));
    assert_eq!(versions[0].check, CheckState::Waiting);
    // A resting deck is neither told nor offered.
    desk.pass(&desk.model_runner).await;
    desk.done(AiAdmin::SetDeckInDraw {
        deck: first.id,
        in_draw: false,
    })
    .await;
    assert_eq!(desk.read(&desk.model_runner).await.decks.len(), 2);
    let mut resting = old;
    resting[31] = 3;
    assert_eq!(
        desk.single(&desk.model_runner, resting).await,
        Err(Error::Conflict)
    );
    assert_eq!(
        desk.offer(&desk.model_runner, &[resting]).await,
        Err(Error::Conflict)
    );
    desk.done(AiAdmin::SetDeckInDraw {
        deck: first.id,
        in_draw: true,
    })
    .await;
    assert!(desk.offer(&desk.model_runner, &[resting]).await.is_ok());
}

/// A language model changes its own deck within the administrator's rules.
#[expect(
    clippy::too_many_lines,
    reason = "one deck from its loss to the last refusal"
)]
async fn improving(desk: &Desk<'_>) {
    let store = desk.store;
    let decks = desk.pass(&desk.model_runner).await;
    let (own, _) = decks[1].clone();
    let swap = |moved: u16, into: &str| {
        let mut list = cards("Shock");
        list[1].count -= moved;
        list.push(DeckCard {
            count: moved,
            name: into.into(),
            section: Section::Main,
        });
        list
    };
    let ask = |deck: [u8; 16], base, cards| Ask::ChangeDeck {
        deck,
        base,
        cards,
        note: "Mehr Karten nach drei Niederlagen.".into(),
        banned: vec![],
    };
    let change = async |deck: [u8; 16], base, cards| {
        ai(store, &desk.model_runner, ask(deck, base, cards)).await
    };
    assert_eq!(
        change(own.id, 1, swap(1, "Opt")).await,
        Err(Error::Busy),
        "not lost yet"
    );
    // The deck's last match, lost, and by it a division.
    let lost = lost_match(desk, own.id).await;
    assert_eq!(
        change(own.id, 1, swap(4, "Opt")).await,
        Err(Error::Busy),
        "three cards after a fall"
    );
    assert_eq!(
        change(own.id, 1, swap(1, "Sol Ring")).await,
        Err(Error::Rejected),
        "a forbidden card"
    );
    assert_eq!(
        change(own.id, 2, swap(1, "Opt")).await,
        Err(Error::Conflict)
    );
    assert_eq!(
        change(own.id, 1, cards("Shock")).await,
        Err(Error::Rejected),
        "no change"
    );
    assert_eq!(
        change(own.id, 1, swap(2, "Opt")).await,
        Ok(Told::Changed { version: 2 })
    );
    let setup = desk.setup(desk.model).await;
    let now = setup.decks.iter().find(|d| d.id == own.id).unwrap();
    assert!(now.by_model && now.check == CheckState::Waiting);
    let to_exchange = async || {
        let told = desk.read(&desk.model_runner).await;
        let mine = told.decks.into_iter().find(|one| one.id == own.id);
        mine.unwrap().exchanges
    };
    assert_eq!((now.exchanges, to_exchange().await), (1, 1));
    assert_eq!(
        change(own.id, 2, cards("Shock")).await,
        Err(Error::Busy),
        "what it changed counts, also back"
    );
    // A loss without a fall is worth one card, which is used; a win none.
    for what in [
        "after_rank = before_rank",
        "outcome = 1, after_rank = before_rank",
    ] {
        sql(
            desk.db,
            &format!("UPDATE central_identity.ranked_receipts SET {what} WHERE match_id = $1"),
            vec![lost.into()],
        )
        .await;
        assert_eq!(to_exchange().await, 0, "{what}");
    }
    unlost(desk, lost).await;
    let versions = desk.versions(own.id).await;
    assert_eq!(
        versions[0].note.as_deref(),
        Some("Mehr Karten nach drei Niederlagen.")
    );
    assert!(versions[0].by.is_none() && versions[1].by.is_some());
    // The administrator takes it back, and the model may change nothing more.
    desk.done(AiAdmin::RestoreDeck {
        deck: own.id,
        base: 2,
        version: 1,
    })
    .await;
    desk.done(AiAdmin::SetDeckChanges {
        account: desk.model,
        rules: None,
    })
    .await;
    assert!(desk.read(&desk.model_runner).await.changes.is_none());
    assert_eq!(
        change(own.id, 3, swap(1, "Opt")).await,
        Err(Error::Rejected)
    );
    // No other mind changes a deck, whatever the rules' row holds.
    let theirs = desk.read(&desk.house_runner).await.decks[0].clone();
    sql(
        desk.db,
        "INSERT INTO central_identity.ai_exchange_rules (account_id, after_loss, after_drop)
         VALUES ($1, 1, 3)",
        vec![Uuid::from_bytes(desk.house).into()],
    )
    .await;
    assert_eq!(
        ai(store, &desk.house_runner, ask(theirs.id, 1, cards("Shock"))).await,
        Err(Error::Rejected)
    );
}

/// A settled match the deck lost, and by it a division: only what the
/// exchanges read of it.
async fn lost_match(desk: &Desk<'_>, with: [u8; 16]) -> Uuid {
    let row = desk
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "WITH played AS (SELECT commitment FROM central_identity.ai_deck_versions
                 WHERE deck_id = $3 AND commitment IS NOT NULL ORDER BY version DESC LIMIT 1),
               m AS (INSERT INTO central_identity.ranked_matches (season_id, format, account_a,
                   account_b, commitment_a, commitment_b, host_id, ranked_epoch, origin, state,
                   finished_at)
                 SELECT s.id, 'highlander', $1, $2, played.commitment, played.commitment, $1, 1,
                   'https://nowhere.example', 'void', pg_catalog.clock_timestamp()
                 FROM central_identity.ranked_seasons s, played
                 WHERE s.ends_at IS NULL RETURNING id)
             SELECT id FROM m",
            vec![
                Uuid::from_bytes(desk.model).into(),
                Uuid::from_bytes(desk.house).into(),
                Uuid::from_bytes(with).into(),
            ],
        ))
        .await
        .unwrap()
        .unwrap();
    let id: Uuid = row.try_get("", "id").unwrap();
    let rank = |division: u8| {
        String::from_utf8(
            central_api::encode(&api::Rank {
                league: League::Platinum,
                division: Some(division),
                champion_place: None,
            })
            .unwrap(),
        )
        .unwrap()
    };
    sql(
        desk.db,
        "INSERT INTO central_identity.ranked_receipts (match_id, account_id, format, opponent_id,
           opponent_established, elo_gap, outcome, delta, elo, before_rank, after_rank, deck_result,
           settled_at)
         VALUES ($1, $2, 'highlander', $3, true, 0, -1, -10, 1900, $4::jsonb, $5::jsonb, '{}',
           pg_catalog.clock_timestamp())",
        vec![
            id.into(),
            Uuid::from_bytes(desk.model).into(),
            Uuid::from_bytes(desk.house).into(),
            rank(2).into(),
            rank(3).into(),
        ],
    )
    .await;
    id
}

async fn unlost(desk: &Desk<'_>, matched: Uuid) {
    for table in ["ranked_receipts WHERE match_id", "ranked_matches WHERE id"] {
        sql(
            desk.db,
            &format!("DELETE FROM central_identity.{table} = $1"),
            vec![matched.into()],
        )
        .await;
    }
}

/// A rating is set by hand for an AI alone, while it is off and plays
/// nothing; its games stay, and no badge comes of it.
async fn rating(desk: &Desk<'_>, host: &Token, person: [u8; 16]) {
    let set = |account, elo| AiAdmin::SetRating {
        account,
        format: FORMAT,
        elo,
    };
    assert_eq!(
        desk.admin(set(desk.model, 1_900)).await,
        Err(Error::Conflict),
        "switched on"
    );
    let decks: Vec<_> = desk
        .pass(&desk.model_runner)
        .await
        .into_iter()
        .map(|(_, commitment)| commitment)
        .collect();
    desk.offer(&desk.model_runner, &decks).await.unwrap();
    let decks: Vec<_> = desk
        .pass(&desk.house_runner)
        .await
        .into_iter()
        .map(|(_, commitment)| commitment)
        .collect();
    desk.offer(&desk.house_runner, &decks).await.unwrap();
    let Ok(Told::Seated { assignment }) = ai(
        desk.store,
        &desk.model_runner,
        Ask::Carousel { format: FORMAT },
    )
    .await
    else {
        panic!("a match");
    };
    desk.enable(desk.model, false).await;
    desk.enable(desk.house, false).await;
    assert_eq!(
        desk.admin(set(desk.model, 1_900)).await,
        Err(Error::Conflict),
        "its match still settles"
    );
    void(desk.store, host, assignment.match_id).await;
    // Never a person, by the store and by the table's own reference.
    let changes = "SELECT count(*) AS n FROM central_identity.ai_rating_changes";
    let before = count(desk.db, changes, vec![]).await;
    assert_eq!(
        desk.admin(set(person, 1_900)).await,
        Err(Error::Rejected),
        "a person"
    );
    assert_eq!(count(desk.db, changes, vec![]).await, before);
    assert!(
        desk.db
            .execute_raw(Statement::from_sql_and_values(
                DbBackend::Postgres,
                "INSERT INTO central_identity.ai_rating_changes
                   (account_id, season_id, format, after_elo, games)
                 SELECT $1, id, 'highlander', 1900, 0 FROM central_identity.ranked_seasons LIMIT 1",
                vec![Uuid::from_bytes(person).into()],
            ))
            .await
            .is_err()
    );
}

/// Thirty games played: the rating moves, the record stays, and the badge
/// they earned is the only one.
async fn moving_a_rating(desk: &Desk<'_>) {
    let set = |account, elo| AiAdmin::SetRating {
        account,
        format: FORMAT,
        elo,
    };
    let played = "UPDATE central_identity.ranked_ratings SET games = 30, wins = 20, losses = 9,
          draws = 1, league = 6, division = 4, allowance = 12, score = 1801.5,
          last_at = last_at - interval '2 days'
        WHERE account_id = $1 AND format = 'highlander'";
    let badges =
        "SELECT count(*) AS n FROM central_identity.ranked_badge_peaks WHERE account_id = $1";
    sql(desk.db, played, vec![Uuid::from_bytes(desk.model).into()]).await;
    let earned = count(desk.db, badges, vec![Uuid::from_bytes(desk.model).into()]).await;
    assert_eq!(earned, 1, "a rating played for earns its badge");
    desk.done(set(desk.model, 2_100)).await;
    assert_eq!(
        count(desk.db, badges, vec![Uuid::from_bytes(desk.model).into()]).await,
        earned,
        "one set by hand does not"
    );
    let setup = desk.setup(desk.model).await;
    let [now] = setup.ratings.as_slice() else {
        panic!("one rating");
    };
    assert_eq!((now.elo, now.games, now.wins), (2_100, 30, 20));
    assert_eq!(now.rank.league, League::Diamond);
    assert_eq!(now.by_hand.map(|hand| hand.elo), Some(2_100));
    assert_eq!(
        count(
            desk.db,
            "SELECT count(*) AS n FROM central_identity.ranked_ratings
             WHERE account_id = $1 AND queue_elo = 2100 AND score = 2100 AND placement = 2100
               AND allowance = 0 AND last_at < now() - interval '1 day'",
            vec![Uuid::from_bytes(desk.model).into()],
        )
        .await,
        1
    );
    // The audit names it as set by hand, in numbers.
    assert_eq!(
        count(
            desk.db,
            "SELECT count(*) AS n FROM central_identity.audit_events
             WHERE action = 'ai.rating_set' AND account_id = $1 AND actor_account IS NOT NULL
               AND detail = '{\"format\":\"highlander\",\"before\":1800,\"after\":2100}'::jsonb",
            vec![Uuid::from_bytes(desk.model).into()],
        )
        .await,
        1
    );
    let Ok(Some(AiAdminAnswer::Standing {
        rank,
        place,
        players,
    })) = desk
        .admin(AiAdmin::Standing {
            format: FORMAT,
            elo: 2_099,
        })
        .await
    else {
        panic!("a place");
    };
    assert_eq!(rank.league, League::Diamond);
    assert!(place >= 2 && players >= 1);
}

/// In a new season the career comes along as its first match would bring it,
/// and the decks' references are frozen as that match would freeze them.
async fn carrying(desk: &Desk<'_>) {
    let account = Uuid::from_bytes(desk.model);
    sql(
        desk.db,
        "WITH old AS (INSERT INTO central_identity.ranked_seasons (starts_at, ends_at)
           VALUES ('2001-01-01', '2001-02-01') RETURNING id),
         moved AS (UPDATE central_identity.ranked_ratings r SET season_id = old.id FROM old
           WHERE r.account_id = $1 RETURNING r.season_id),
         version AS (INSERT INTO central_identity.ranked_deck_versions
             (account_id, format, version, cards, copies, elo, initial_pool, first_season)
           SELECT $1, 'highlander', '\\x4141414141414141414141414141414141414141414141414141414141414141',
             '{}', 60, 1700, false, old.id FROM old RETURNING account_id)
         SELECT 1 FROM moved, version",
        vec![account.into()],
    )
    .await;
    sql(
        desk.db,
        "INSERT INTO central_identity.ranked_deck_ratings
           (season_id, account_id, format, version, elo, games, season_games, wins)
         SELECT s.id, v.account_id, v.format, v.version, 1850, 41, 41, 41
         FROM central_identity.ranked_deck_versions v, central_identity.ranked_seasons s
         WHERE v.account_id = $1 AND s.starts_at = '2001-01-01'",
        vec![account.into()],
    )
    .await;
    desk.done(AiAdmin::SetRating {
        account: desk.model,
        format: FORMAT,
        elo: 1_600,
    })
    .await;
    let setup = desk.setup(desk.model).await;
    assert_eq!(
        (setup.ratings[0].elo, setup.ratings[0].games),
        (1_600, 30),
        "the newest row is this season's"
    );
    assert_eq!(
        count(
            desk.db,
            "SELECT count(*) AS n FROM central_identity.ranked_ratings r
             JOIN central_identity.ranked_seasons s ON s.id = r.season_id
             WHERE r.account_id = $1 AND ((s.starts_at = '2001-01-01' AND r.elo = 2100)
               OR (s.ends_at IS NULL AND r.elo = 1600 AND r.wins = 20))",
            vec![account.into()],
        )
        .await,
        2,
        "the season before keeps what it was"
    );
    assert_eq!(
        count(
            desk.db,
            "SELECT count(*) AS n FROM central_identity.ranked_deck_versions
             WHERE account_id = $1 AND anchor = 1700",
            vec![account.into()],
        )
        .await,
        1
    );
}

/// A deck an administrator gave an AI starts as anybody's new deck does
/// (`docs/gateways/ranked.md`), although its account has played another before: the
/// Elo the administrator chose is the AI's own and no deck's.
async fn starting(desk: &Desk<'_>, host: &Token) {
    desk.done(AiAdmin::SetRating {
        account: desk.model,
        format: FORMAT,
        elo: 1_800,
    })
    .await;
    for (account, session) in [
        (desk.model, &desk.model_runner),
        (desk.house, &desk.house_runner),
    ] {
        let decks = desk.pass(session).await;
        desk.enable(account, true).await;
        let decks: Vec<_> = decks
            .into_iter()
            .map(|(_, commitment)| commitment)
            .collect();
        desk.offer(session, &decks).await.unwrap();
    }
    let drawn = [
        desk.drawn(desk.model).await.unwrap(),
        desk.drawn(desk.house).await.unwrap(),
    ];
    let Ok(Told::Seated { assignment }) = ai(
        desk.store,
        &desk.model_runner,
        Ask::Carousel { format: FORMAT },
    )
    .await
    else {
        panic!("a match");
    };
    let model = Uuid::from_bytes(desk.model);
    play_out(
        desk.store,
        desk.db,
        host,
        |account| {
            if account == model {
                (&desk.model_runner, drawn[0])
            } else {
                (&desk.house_runner, drawn[1])
            }
        },
        assignment.match_id,
        (220, model),
    )
    .await;
    let began = "SELECT count(*) AS n FROM central_identity.ranked_receipts
         WHERE match_id = $1 AND elo - delta = 1800
           AND (deck_result->>'elo')::int - (deck_result->>'delta')::int = 1750
           AND (deck_result->>'placement_games')::int = 1";
    assert_eq!(
        count(
            desk.db,
            began,
            vec![Uuid::from_bytes(assignment.match_id).into()]
        )
        .await,
        2
    );
}

/// A removed deck is gone for the administrator and the draw; without a deck
/// here the runner plays its machine's again.
async fn leaving(desk: &Desk<'_>) {
    let decks = desk.setup(desk.house).await.decks;
    for deck in &decks {
        desk.done(AiAdmin::RemoveDeck { deck: deck.id }).await;
    }
    assert_eq!(
        desk.admin(AiAdmin::Deck { deck: decks[0].id }).await,
        Ok(Some(AiAdminAnswer::Gone))
    );
    assert_eq!(
        desk.admin(AiAdmin::RemoveDeck { deck: decks[0].id }).await,
        Err(Error::Conflict)
    );
    let told = desk.read(&desk.house_runner).await;
    assert!(!told.decks_here && told.decks.is_empty());
    for table in [
        "ranked_badge_peaks",
        "ranked_ratings",
        "ranked_deck_versions",
        "ai_rating_changes",
    ] {
        sql(
            desk.db,
            &format!("DELETE FROM central_identity.{table} WHERE account_id = $1"),
            vec![Uuid::from_bytes(desk.model).into()],
        )
        .await;
    }
    sql(
        desk.db,
        "DELETE FROM central_identity.ranked_seasons WHERE starts_at = '2001-01-01'",
        vec![],
    )
    .await;
}
