//! The AIs of the upper leagues (`docs/play/ai-setup.md` §13, §14): made for the
//! places a league has, named by their models and an administrator, found
//! only near their rating, at most ten points for a person while their
//! rating is a guess, their deck changed after a loss alone, finished by
//! another model or the house, set again each season, and the faults they
//! notice kept as one report each.
use super::ai::{ai, count, desk, forget, person, runner, runner_token, sql};
use super::carousel::play_out;
use super::{
    AccountStore, DatabaseConnection, Error, ServerKeys, Token, api, id, queue, ready,
    setup_gateway,
};
use central_api::admin::ai::league::{Board, LeagueAdmin, SeatPlan};
use central_api::admin::ai::{AiAdmin, AiAdminAnswer, AiSetup, MAX_HAND_ELO};
use central_api::assistant::Section;
use central_api::ranked::ai::fault::{Fault, Kind, PER_DAY_ALL, PER_MATCH};
use central_api::ranked::ai::league::{
    Effort, LeaguePlan, Model, NameVerdict, Path, PathReport, PathState,
};
use central_api::ranked::ai::list::DeckCard;
use central_api::ranked::ai::setup::{DeckCheck, DeckOffer, Setup, SetupDeck, Verdict};
use central_api::ranked::ai::{
    AiKind, AiOpponents, BoardPlayers, Request as Ask, Response as Told,
};
use central_api::ranked::{Format, League, QueueState, Request, Track};
use central_postgres::{
    AiPlan, LeagueDeckPlan, RankedHostCredential::Registered, apply_ai_plan, appoint_admin,
};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};
use std::collections::BTreeSet;

/// No other suite plays an AI in this format at the same time.
const FORMAT: Format = Format::Highlander;
/// As far above a person who never played (1,500) as a league AI plays.
const REACH: i32 = 1_850;

struct Upper<'a> {
    store: &'a AccountStore,
    db: &'a DatabaseConnection,
    cookie: Token,
    host: Token,
}

impl Upper<'_> {
    async fn admin(&self, request: AiAdmin) -> Result<Option<AiAdminAnswer>, Error> {
        self.store.ai_setup_admin(&self.cookie, &request).await
    }

    async fn league(&self, request: LeagueAdmin) -> Result<Option<AiAdminAnswer>, Error> {
        self.admin(AiAdmin::League(request)).await
    }

    async fn board(&self) -> Board {
        match self.league(LeagueAdmin::Board).await {
            Ok(Some(AiAdminAnswer::League { board })) => *board,
            other => panic!("{other:?}"),
        }
    }

    /// No league is to have an AI: a fresh Central wants some in each.
    async fn want_none(&self) {
        for league in self.board().await.leagues {
            let plan = LeaguePlan {
                players: 0,
                ..league.plan
            };
            self.league(LeagueAdmin::SetLeague { plan }).await.unwrap();
        }
    }

    async fn fill(&self) -> (u32, u32) {
        match self.league(LeagueAdmin::Fill).await {
            Ok(Some(AiAdminAnswer::Filled { created, decks })) => (created, decks),
            other => panic!("{other:?}"),
        }
    }

    /// Every AI with a place.
    async fn placed(&self) -> Vec<AiSetup> {
        let Ok(Some(AiAdminAnswer::Setups { setups })) = self.admin(AiAdmin::Setups).await else {
            panic!("the setups are read");
        };
        setups.into_iter().filter(|s| s.seat.is_some()).collect()
    }

    async fn setup(&self, account: [u8; 16]) -> AiSetup {
        let placed = self.placed().await;
        placed.into_iter().find(|s| s.account == account).unwrap()
    }

    async fn read(&self, session: &Token) -> Setup {
        match ai(self.store, session, Ask::Setup).await.unwrap() {
            Told::Setup { setup } => setup,
            other => panic!("{other:?}"),
        }
    }

    async fn number(&self, text: &str, account: [u8; 16]) -> i64 {
        count(self.db, text, vec![Uuid::from_bytes(account).into()]).await
    }

    /// The runner finds every deck legal and offers them all.
    async fn offer(&self, session: &Token) -> Result<Told, Error> {
        let mut decks = Vec::new();
        let mut checks = Vec::new();
        for deck in self.read(session).await.decks {
            let commitment = commitment(&deck);
            decks.push(commitment);
            checks.push(DeckCheck {
                deck: deck.id,
                version: deck.version,
                verdict: Verdict::Passed { commitment },
            });
        }
        ai(self.store, session, Ask::Checked { checks })
            .await
            .unwrap();
        let offers = vec![DeckOffer {
            format: FORMAT,
            decks,
        }];
        ai(self.store, session, Ask::OfferDecks { offers }).await
    }

    async fn enable(&self, account: [u8; 16], on: bool) -> Result<(), Error> {
        self.store.set_ai_enabled(&self.cookie, account, on).await
    }
}

fn commitment(deck: &SetupDeck) -> [u8; 32] {
    let mut commitment = [7; 32];
    commitment[..16].copy_from_slice(&deck.id);
    commitment[31] = u8::try_from(deck.version).unwrap();
    commitment
}

fn row(count: u16, name: &str) -> DeckCard {
    DeckCard {
        count,
        name: name.into(),
        section: Section::Main,
    }
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let (owner, _, _) = person(store, keys, "al-fixture-owner").await;
    let (_, admin_id, admin) = person(store, keys, "al-fixture-admin").await;
    let (pia, pia_id, _) = person(store, keys, "al-fixture-pia").await;
    appoint_admin(db, "al-fixture-admin").await.unwrap();
    let cookie = desk(store, admin).await;
    let (_, host, _) = setup_gateway(store, db, &owner).await;
    store
        .ranked_host(Registered(&host), ready(8))
        .await
        .unwrap();
    sql(
        db,
        "UPDATE central_identity.ai_settings SET fill_in = true, global_seats = 16, host_reserve = 0",
        vec![],
    )
    .await;
    let upper = Upper {
        store,
        db,
        cookie,
        host,
    };

    let both = making(&upper).await;
    let token = runner_token(store, &upper.cookie, &both).await;
    let bot = both[0];
    let session = runner(store, &token, bot).await;
    let other = runner(store, &token, both[1]).await;
    naming(&upper, (bot, &session), (both[1], &other), pia_id).await;
    dealing(&upper, bot).await;
    saying(&upper, bot, &session).await;
    let lost = reaching(&upper, bot, &session, &pia, pia_id).await;
    exchanging(&upper, &session, lost).await;
    repairing(&upper, &session).await;
    let second = finishing(&upper, bot, &session, &pia, pia_id).await;
    noticing(&upper, &session, second).await;
    waiting(&upper, &session, &pia, pia_id).await;
    listing(&upper, bot).await;
    renewing(&upper, bot, &session).await;
    changing(&upper, bot).await;

    upper.want_none().await;
    sql(
        db,
        "UPDATE central_identity.ai_settings SET global_seats = 8, host_reserve = 2",
        vec![],
    )
    .await;
    sql(db, "DELETE FROM central_identity.ai_league_decks", vec![]).await;
    sql(
        db,
        "DELETE FROM central_identity.reports r USING central_identity.ai_faults f WHERE f.report_id = r.id",
        vec![],
    )
    .await;
    let named: Vec<Uuid> = [admin_id, both[0], both[1]]
        .iter()
        .map(|account| Uuid::from_bytes(*account))
        .collect();
    sql(
        db,
        "DELETE FROM central_identity.audit_events
         WHERE actor_account = ANY($1) OR account_id = ANY($1) OR action = 'ai.league_changed'",
        vec![named.into()],
    )
    .await;
    forget(db, &both).await;
    sql(
        db,
        "DELETE FROM central_identity.accounts WHERE username_key LIKE 'al-fixture-%'",
        vec![],
    )
    .await;
}

/// The places a league has are filled once: switched off, each with another
/// model, without a name of its own, and rated in its league.
async fn making(upper: &Upper<'_>) -> Vec<[u8; 16]> {
    assert_eq!(upper.board().await.missing(), 20, "four in each of five");
    upper.want_none().await;
    assert_eq!(upper.fill().await, (0, 0), "no league has a place yet");
    let plan = LeaguePlan {
        league: League::Platinum,
        players: 2,
        effort: Effort::Low,
    };
    upper.league(LeagueAdmin::SetLeague { plan }).await.unwrap();
    assert_eq!(upper.board().await.missing(), 2);
    assert_eq!(upper.fill().await, (2, 0), "and no deck to deal yet");
    assert_eq!(upper.fill().await, (0, 0));
    let placed = upper.placed().await;
    let models: BTreeSet<_> = placed
        .iter()
        .map(|setup| setup.seat.as_ref().unwrap().plan.model.clone())
        .collect();
    assert_eq!((placed.len(), models.len()), (2, 2));
    for setup in &placed {
        let seat = setup.seat.as_ref().unwrap();
        assert!(!seat.named && setup.name_wanted && seat.mind_since.is_some());
        assert_eq!(setup.ratings.len(), 3, "in every format");
        assert!(setup.ratings.iter().all(|rating| {
            rating.elo == seat.plan.start_elo
                && rating.rank.league == League::Platinum
                && (rating.games, rating.first_games) == (0, Some(0))
        }));
        assert_eq!(
            upper
                .number(
                    "SELECT count(*) AS n FROM central_identity.ranked_badge_peaks WHERE account_id = $1",
                    setup.account
                )
                .await,
            0,
            "a place earns no badge"
        );
    }
    placed.into_iter().map(|setup| setup.account).collect()
}

/// The model proposes, Central says what is wrong with a name but never whose
/// it is, and an administrator takes one. Until then it stays off.
async fn naming(
    upper: &Upper<'_>,
    (bot, session): ([u8; 16], &Token),
    (second, other): ([u8; 16], &Token),
    pia: [u8; 16],
) {
    sql(
        upper.db,
        "UPDATE central_identity.accounts SET display_name = 'Pia-Fixture', display_name_at = pg_catalog.clock_timestamp() WHERE id = $1",
        vec![Uuid::from_bytes(pia).into()],
    )
    .await;
    assert!(upper.read(session).await.name_wanted);
    let names = |names: &[&str]| Ask::Names {
        names: names.iter().map(|name| (*name).to_owned()).collect(),
    };
    let proposed = names(&["Mira-Quell", "Baylee-Team", "pia_fixture", "mira_quell"]);
    assert_eq!(
        ai(upper.store, session, proposed.clone()).await,
        Ok(Told::Noted)
    );
    assert_eq!(
        ai(upper.store, session, proposed).await,
        Err(Error::Rejected),
        "asked once"
    );
    let said: Vec<_> = upper
        .setup(bot)
        .await
        .names
        .into_iter()
        .map(|idea| idea.verdict)
        .collect();
    assert_eq!(said[0], NameVerdict::Fine);
    assert_eq!(said[1], NameVerdict::Office);
    assert_eq!(said[3], NameVerdict::Taken, "twice in one list");
    assert_eq!(said[2], NameVerdict::Taken, "a person's");
    let take = |account, name: &str| AiAdmin::SetName {
        account,
        name: name.into(),
    };
    upper.admin(take(bot, "Mira-Quell")).await.unwrap();
    let now = upper.setup(bot).await;
    assert!(now.seat.unwrap().named && now.names.is_empty() && !now.name_wanted);
    // Nobody else gets it, whether the model asks or the administrator.
    ai(upper.store, other, names(&["MIRA-QUELL", "Tarn"]))
        .await
        .unwrap();
    let ideas = upper.setup(second).await.names;
    assert_eq!(
        (ideas[0].verdict, ideas[1].verdict),
        (NameVerdict::Taken, NameVerdict::Fine)
    );
    assert_eq!(
        upper.enable(second, true).await,
        Err(Error::Conflict),
        "it still has its working name"
    );
    upper.admin(take(second, "Tarn")).await.unwrap();
    upper
        .admin(AiAdmin::AskNames { account: second })
        .await
        .unwrap();
    assert!(upper.read(other).await.name_wanted);
}

/// The operator's plan brings each league its decks; every AI gets some, no
/// two of the league the same first.
async fn dealing(upper: &Upper<'_>, bot: [u8; 16]) {
    let plan = |name: &str, card: &str, reserve: &str| LeagueDeckPlan {
        league: League::Platinum,
        format: FORMAT,
        name: name.into(),
        cards: format!("56 Island\n4 {card}"),
        reserve: reserve.into(),
    };
    let applied = apply_ai_plan(
        upper.db,
        &AiPlan {
            league_decks: vec![
                plan("Welle", "Opt", "5 Shock\n1 Duress"),
                plan("Funke", "Shock", "5 Opt\n1 Duress"),
            ],
            ..AiPlan::default()
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(applied.league_decks, 2);
    assert_eq!(upper.board().await.leagues[0].decks[1], (FORMAT, 2));
    assert_eq!(upper.fill().await, (0, 4), "two each");
    assert_eq!(upper.fill().await, (0, 0));
    let decks = upper.setup(bot).await.decks;
    assert!(decks.iter().all(|deck| deck.in_draw && deck.reserve > 0));
}

/// What the runner says of its ways is shown at the AI and at the provider.
async fn saying(upper: &Upper<'_>, bot: [u8; 16], session: &Token) {
    let seat = upper.read(session).await.seat.unwrap();
    assert_eq!(
        (seat.league, seat.mind.effort),
        (League::Platinum, Effort::Low)
    );
    let paths = vec![PathReport {
        path: Path::Key,
        state: PathState::SpendLimit,
        until: None,
        games_today: Some(3),
        month_cents: Some(1_234),
    }];
    assert_eq!(
        ai(upper.store, session, Ask::Paths { paths }).await,
        Ok(Told::Noted)
    );
    let line = upper.setup(bot).await.seat.unwrap();
    assert_eq!(line.paths.len(), 1);
    let board = upper.board().await;
    let model = board
        .models
        .iter()
        .find(|m| m.key == line.plan.model)
        .unwrap();
    let provider = board
        .providers
        .iter()
        .find(|p| p.provider() == model.provider)
        .unwrap();
    assert_eq!(provider.paths, line.paths);
}

fn search(key: u8) -> Request {
    Request::Replicate {
        request: api::replica::SeatRequest::Join {
            key: id(key),
            format: FORMAT,
            deck: [key; 32],
            ai: AiOpponents::Any,
        },
    }
}

async fn at(upper: &Upper<'_>, bot: [u8; 16], elo: i32) {
    let seat = upper.setup(bot).await.seat.unwrap().plan;
    let seat = Some(SeatPlan {
        start_elo: elo,
        ..seat
    });
    upper
        .league(LeagueAdmin::SetSeat { account: bot, seat })
        .await
        .unwrap();
}

/// The match of a person's search, once it waited; none while it waits.
async fn found(upper: &Upper<'_>, person: &Token, id: [u8; 16]) -> Option<api::Assignment> {
    // Its earlier searches too, so that this one stays the newest.
    sql(
        upper.db,
        "UPDATE central_identity.ranked_tickets SET created_at = created_at - interval '61 seconds'
         WHERE account_id = $1",
        vec![Uuid::from_bytes(id).into()],
    )
    .await;
    match queue(upper.store, person, Request::Status).await.unwrap() {
        QueueState::Assigned { assignment, .. } => Some(assignment),
        QueueState::Waiting { .. } => None,
        other => panic!("{other:?}"),
    }
}

/// The deck the AI's seat in the match is bound to.
async fn bound(upper: &Upper<'_>, bot: [u8; 16], matched: [u8; 16]) -> [u8; 32] {
    upper
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            "SELECT CASE WHEN account_a = $1 THEN commitment_a ELSE commitment_b END AS deck
             FROM central_identity.ranked_matches WHERE id = $2",
            vec![
                Uuid::from_bytes(bot).into(),
                Uuid::from_bytes(matched).into(),
            ],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get::<Vec<u8>>("", "deck")
        .unwrap()
        .try_into()
        .unwrap()
}

/// A person finds a league AI 350 points away and none a point farther, wins,
/// and gains at most ten points, for their deck too. The AI's own rating
/// moves as the ladder says.
async fn reaching(
    upper: &Upper<'_>,
    bot: [u8; 16],
    session: &Token,
    pia: &Token,
    pia_id: [u8; 16],
) -> [u8; 32] {
    // The ladder itself takes ten from a favourite for a loss to somebody new.
    sql(
        upper.db,
        "INSERT INTO central_identity.ranked_ratings (season_id, format, account_id, games, wins, losses)
         SELECT id, 'highlander', $1, 20, 10, 10 FROM central_identity.ranked_seasons WHERE ends_at IS NULL",
        vec![Uuid::from_bytes(pia_id).into()],
    )
    .await;
    at(upper, bot, REACH + 1).await;
    // A check of its decks comes before the switch.
    assert_eq!(upper.offer(session).await, Err(Error::Rejected), "off");
    upper.enable(bot, true).await.unwrap();
    upper.offer(session).await.unwrap();
    let rating = |setup: AiSetup| {
        let rating = setup.ratings.into_iter().find(|r| r.format == FORMAT);
        rating.unwrap()
    };
    assert_eq!(rating(upper.setup(bot).await).in_reach, Some(0));
    queue(upper.store, pia, search(201)).await.unwrap();
    assert!(found(upper, pia, pia_id).await.is_none(), "out of reach");
    upper.enable(bot, false).await.unwrap();
    at(upper, bot, REACH).await;
    upper.enable(bot, true).await.unwrap();
    upper.offer(session).await.unwrap();
    let assignment = found(upper, pia, pia_id).await.expect("within reach");
    let badge = assignment.opponent_ai.clone().unwrap();
    assert_eq!(badge.kind, AiKind::Model);
    let deck = bound(upper, bot, assignment.match_id).await;
    let person = Uuid::from_bytes(pia_id);
    play_out(
        upper.store,
        upper.db,
        &upper.host,
        |account| {
            if account == person {
                (pia, [201; 32])
            } else {
                (session, deck)
            }
        },
        assignment.match_id,
        (221, person),
    )
    .await;
    let gained = |account: [u8; 16]| {
        count(
            upper.db,
            "SELECT delta::bigint AS n FROM central_identity.ranked_receipts
             WHERE match_id = $1 AND account_id = $2",
            vec![
                Uuid::from_bytes(assignment.match_id).into(),
                Uuid::from_bytes(account).into(),
            ],
        )
    };
    assert_eq!(gained(pia_id).await, 10);
    let own = gained(bot).await;
    assert!(own < -10, "its own rating keeps no cap: {own}");
    assert_eq!(
        count(
            upper.db,
            "SELECT (deck_result->>'delta')::bigint AS n FROM central_identity.ranked_receipts
             WHERE match_id = $1 AND account_id = $2",
            vec![Uuid::from_bytes(assignment.match_id).into(), person.into()],
        )
        .await
        .max(0),
        10
    );
    assert_eq!(rating(upper.setup(bot).await).first_games, Some(1));
    deck
}

/// By the loss the AI fell a division, so its model exchanges up to three cards
/// of that deck for those of its reserve, and what it took out waits there.
/// After a loss without a fall it is one (`ai_setup.rs`).
async fn exchanging(upper: &Upper<'_>, session: &Token, lost: [u8; 32]) {
    let decks = upper.read(session).await.decks;
    let deck = decks
        .iter()
        .find(|deck| commitment(deck) == lost)
        .unwrap()
        .clone();
    assert_eq!(deck.exchanges, 3);
    assert!(
        decks
            .iter()
            .all(|other| other.id == deck.id || other.exchanges == 0),
        "only the deck that lost"
    );
    let (own, spare) = if deck.name == "Welle" {
        ("Opt", "Shock")
    } else {
        ("Shock", "Opt")
    };
    let change = async |base, moved: u16, name: &str| {
        let cards = vec![row(56, "Island"), row(4 - moved, own), row(moved, name)];
        ai(
            upper.store,
            session,
            Ask::ChangeDeck {
                deck: deck.id,
                base,
                cards,
                note: "Sie gewinnt früh.".into(),
                banned: vec![],
            },
        )
        .await
    };
    assert_eq!(change(1, 4, spare).await, Err(Error::Busy));
    assert_eq!(
        change(1, 1, "Ponder").await,
        Err(Error::Rejected),
        "not in its reserve"
    );
    assert_eq!(change(1, 1, spare).await, Ok(Told::Changed { version: 2 }));
    let Ok(Some(AiAdminAnswer::Deck { reserve, .. })) =
        upper.admin(AiAdmin::Deck { deck: deck.id }).await
    else {
        panic!("the deck is read");
    };
    assert!(reserve.iter().any(|card| card.name == own));
    assert_eq!(change(2, 4, spare).await, Err(Error::Busy), "one is used");
}

/// A deck the host refuses since a ban list changed is mended by its model,
/// the banned cards alone, whatever it may change otherwise.
async fn repairing(upper: &Upper<'_>, session: &Token) {
    let decks = upper.read(session).await.decks;
    let deck = decks.iter().find(|deck| deck.version == 1).unwrap().clone();
    let (own, spare) = if deck.name == "Welle" {
        ("Opt", "Shock")
    } else {
        ("Shock", "Opt")
    };
    let mend = async |base, cards: Vec<DeckCard>, banned: &str| {
        ai(
            upper.store,
            session,
            Ask::ChangeDeck {
                deck: deck.id,
                base,
                cards,
                note: "Die gebannte Karte ist ersetzt.".into(),
                banned: vec![banned.into()],
            },
        )
        .await
    };
    let refused = async |version, name: &str| {
        let checks = vec![DeckCheck {
            deck: deck.id,
            version,
            verdict: Verdict::Refused {
                problems: vec![format!("{name} is banned")],
            },
        }];
        ai(upper.store, session, Ask::Checked { checks })
            .await
            .unwrap();
    };
    let reserve = async |name: Option<&str>| {
        let id: sea_orm::Value = Uuid::from_bytes(deck.id).into();
        sql(
            upper.db,
            "DELETE FROM central_identity.ai_deck_reserves WHERE deck_id = $1",
            vec![id.clone()],
        )
        .await;
        if let Some(name) = name {
            sql(
                upper.db,
                "INSERT INTO central_identity.ai_deck_reserves (deck_id, cards) VALUES ($1,
                   jsonb_build_array(jsonb_build_object('count', 8, 'name', $2::text, 'section', 'main')))",
                vec![id, name.into()],
            )
            .await;
        }
    };
    let with = |name: &str| vec![row(56, "Island"), row(4, name)];
    assert_eq!(
        mend(1, with(spare), own).await,
        Err(Error::Rejected),
        "no host refused it"
    );
    refused(1, own).await;
    assert_eq!(
        mend(1, vec![row(55, "Island"), row(5, spare)], own).await,
        Err(Error::Rejected),
        "another card moved"
    );
    reserve(None).await;
    assert_eq!(
        mend(1, with(spare), own).await,
        Err(Error::Rejected),
        "no reserve to mend it from"
    );
    // Twice in a row at most, whatever the host goes on refusing.
    for (version, out, come) in [(1, own, spare), (2, spare, own)] {
        reserve(Some(come)).await;
        refused(version, out).await;
        let done = mend(version, with(come), out).await;
        assert_eq!(
            done,
            Ok(Told::Changed {
                version: version + 1
            })
        );
    }
    reserve(Some(spare)).await;
    refused(3, own).await;
    assert_eq!(mend(3, with(spare), own).await, Err(Error::Busy));
}

/// In the middle of a match another model takes over, then the house: each is
/// shown, and a match the house finished is one against the house.
async fn finishing(
    upper: &Upper<'_>,
    bot: [u8; 16],
    session: &Token,
    pia: &Token,
    pia_id: [u8; 16],
) -> [u8; 16] {
    upper.offer(session).await.unwrap();
    queue(upper.store, pia, search(203)).await.unwrap();
    let assignment = found(upper, pia, pia_id).await.expect("its second game");
    let matched = assignment.match_id;
    let label = async || {
        let state = queue(upper.store, pia, Request::Status).await.unwrap();
        let QueueState::Assigned { assignment, .. } = state else {
            panic!("the match stands");
        };
        assignment.opponent_ai.unwrap()
    };
    let own = label().await;
    let stands_in = |model: &str| Ask::Substituted {
        match_id: matched,
        turn: 3,
        model: model.into(),
        path: Path::Key,
    };
    assert_eq!(
        ai(upper.store, session, stands_in("nova-mini")).await,
        Ok(Told::Noted)
    );
    assert_eq!(label().await.label, own.label, "a model in no list");
    let known =
        "SELECT label AS name FROM central_identity.ai_models WHERE model = 'gpt-6.1-terra'";
    let known: String = upper
        .db
        .query_one_raw(Statement::from_string(DbBackend::Postgres, known))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "name")
        .unwrap();
    assert_eq!(
        ai(upper.store, session, stands_in("gpt-6.1-terra")).await,
        Ok(Told::Noted)
    );
    assert_eq!(label().await.label, known);
    let house = |match_id| Ask::HouseTook {
        match_id,
        profile: "house:expert".into(),
    };
    assert_eq!(
        ai(upper.store, session, house([9; 16])).await,
        Err(Error::Rejected),
        "no match of its own"
    );
    let kind = async |kind: &str| {
        sql(
            upper.db,
            "UPDATE central_identity.ai_players SET kind = $2 WHERE account_id = $1",
            vec![Uuid::from_bytes(bot).into(), kind.into()],
        )
        .await;
    };
    kind("house").await;
    assert_eq!(
        ai(upper.store, session, house(matched)).await,
        Err(Error::Rejected),
        "only a language model hands a match over"
    );
    kind("model").await;
    placeless(
        upper,
        bot,
        session,
        [stands_in("gpt-6.1-terra"), house(matched)],
    )
    .await;
    for _ in 0..2 {
        assert_eq!(
            ai(upper.store, session, house(matched)).await,
            Ok(Told::Noted)
        );
    }
    let seat = upper.setup(bot).await.seat.unwrap();
    assert_eq!((seat.others_today, seat.house_today), (1, 1));
    let now = label().await;
    assert_eq!(now.kind, AiKind::House);
    assert_ne!(now.label, own.label);
    assert_eq!(
        ai(upper.store, session, stands_in("nova-mini")).await,
        Err(Error::Rejected),
        "the house plays it to its end"
    );
    counting(upper, bot, session, (pia, pia_id), matched).await;
    matched
}

/// An AI without a place in a league hands no match over.
async fn placeless(upper: &Upper<'_>, bot: [u8; 16], session: &Token, asks: [Ask; 2]) {
    let away = "WITH away AS (DELETE FROM central_identity.ai_league_players
           WHERE account_id = $1 RETURNING *)
         INSERT INTO al_fixture_place SELECT * FROM away";
    sql(
        upper.db,
        "CREATE TABLE al_fixture_place AS SELECT * FROM central_identity.ai_league_players WITH NO DATA",
        vec![],
    )
    .await;
    sql(upper.db, away, vec![Uuid::from_bytes(bot).into()]).await;
    for ask in asks {
        assert_eq!(
            ai(upper.store, session, ask).await,
            Err(Error::Rejected),
            "only an AI with a place in a league"
        );
    }
    sql(
        upper.db,
        "INSERT INTO central_identity.ai_league_players SELECT * FROM al_fixture_place",
        vec![],
    )
    .await;
    sql(upper.db, "DROP TABLE al_fixture_place", vec![]).await;
}

/// What a match counts that the house finished: nothing for the AI, and for
/// the person at most what the cap leaves.
async fn counting(
    upper: &Upper<'_>,
    bot: [u8; 16],
    session: &Token,
    (pia, pia_id): (&Token, [u8; 16]),
    matched: [u8; 16],
) {
    let before = upper.setup(bot).await.ratings;
    let deck = bound(upper, bot, matched).await;
    let person = Uuid::from_bytes(pia_id);
    play_out(
        upper.store,
        upper.db,
        &upper.host,
        |account| {
            if account == person {
                (pia, [203; 32])
            } else {
                (session, deck)
            }
        },
        matched,
        (223, person),
    )
    .await;
    let after = upper.setup(bot).await.ratings;
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(before.elo, after.elo, "the AI's rating is not the house's");
    }
    assert_eq!(
        upper
            .number(
                &format!(
                    "SELECT count(*) AS n FROM central_identity.ranked_receipts
                     WHERE account_id = $1 AND match_id = '{}' AND delta BETWEEN 0 AND 10",
                    Uuid::from_bytes(matched)
                ),
                pia_id
            )
            .await,
        1,
        "the person's gain keeps the cap"
    );
    assert!(
        upper
            .read(session)
            .await
            .decks
            .iter()
            .all(|other| commitment(other) != deck || other.exchanges == 0),
        "nothing to learn from the house's game"
    );
}

/// The same fault is one report, however often and by whoever it is seen,
/// without the opponent's name; what is done opens again in a newer version.
async fn noticing(upper: &Upper<'_>, session: &Token, matched: [u8; 16]) {
    let fault = |turn, version: &str| Fault {
        match_id: matched,
        turn,
        kind: Kind::Rules,
        question: "choose_targets".into(),
        cards: vec!["Shock".into()],
        expected: "Pia-Fixture should lose two life.".into(),
        rule: "120.3".into(),
        happened: "Pia-Fixture lost none.".into(),
        untested: false,
        model: "Pia-Fixture".into(),
        version: version.into(),
    };
    let tell = async |fault: Fault| {
        ai(
            upper.store,
            session,
            Ask::Fault {
                fault: Box::new(fault),
            },
        )
        .await
    };
    assert_eq!(tell(fault(4, "0.5.0")).await, Ok(Told::Noted));
    assert_eq!(tell(fault(6, "0.5.0")).await, Ok(Told::Noted));
    let mut elsewhere = fault(4, "0.5.0");
    elsewhere.match_id = [9; 16];
    assert_eq!(tell(elsewhere).await, Err(Error::Rejected));
    let reports = "SELECT count(*) AS n FROM central_identity.reports r
         JOIN central_identity.ai_faults f ON f.report_id = r.id WHERE 'ai' = ANY(r.labels)";
    assert_eq!(count(upper.db, reports, vec![]).await, 1);
    assert_eq!(
        count(
            upper.db,
            "SELECT count(*) AS n FROM central_identity.ai_fault_sightings",
            vec![]
        )
        .await,
        2
    );
    assert_eq!(
        count(
            upper.db,
            "SELECT count(*) AS n FROM central_identity.ai_fault_sightings
             WHERE concat(text, model, version) ILIKE '%pia%'",
            vec![],
        )
        .await,
        0,
        "no opponent's name"
    );
    let open = "SELECT count(*) AS n FROM central_identity.reports r
         JOIN central_identity.ai_faults f ON f.report_id = r.id WHERE r.status = 'new'";
    sql(
        upper.db,
        "UPDATE central_identity.reports r SET status = 'resolved', done_at = now()
         FROM central_identity.ai_faults f WHERE f.report_id = r.id",
        vec![],
    )
    .await;
    tell(fault(7, "0.5.0")).await.unwrap();
    assert_eq!(count(upper.db, open, vec![]).await, 0, "an old version");
    let labels = async |labels: &str| {
        sql(
            upper.db,
            &format!(
                "UPDATE central_identity.reports r SET labels = {labels}
                 FROM central_identity.ai_faults f WHERE f.report_id = r.id"
            ),
            vec![],
        )
        .await;
    };
    labels("array_remove(r.labels, 'ai')").await;
    tell(fault(7, "0.5.1")).await.unwrap();
    assert_eq!(count(upper.db, open, vec![]).await, 0, "a person's report");
    labels("array_append(r.labels, 'ai')").await;
    tell(fault(7, "0.5.2")).await.unwrap();
    assert_eq!(count(upper.db, open, vec![]).await, 1, "a newer one");
    crowding(upper, async || tell(fault(8, "0.5.2")).await).await;
    for _ in 6..PER_MATCH {
        tell(fault(8, "0.5.2")).await.unwrap();
    }
    assert_eq!(tell(fault(9, "0.5.2")).await, Err(Error::Busy));
}

/// All AIs together report 300 faults a day: after five of this one and those
/// of another there is place for one more.
async fn crowding(upper: &Upper<'_>, tell: impl AsyncFn() -> Result<Told, Error>) {
    let others = "INSERT INTO central_identity.ai_fault_sightings
           (report_id, match_id, account_id, turn, model, version)
         SELECT s.report_id, s.match_id, p.account_id, 1, 'other', '0.5.0'
         FROM (SELECT * FROM central_identity.ai_fault_sightings LIMIT 1) s,
           (SELECT p.account_id FROM central_identity.ai_players p
             WHERE NOT EXISTS (SELECT 1 FROM central_identity.ai_fault_sightings t
               WHERE t.account_id = p.account_id) LIMIT 1) p,
           generate_series(1, $1)";
    let most = i32::try_from(PER_DAY_ALL).unwrap() - 6;
    sql(upper.db, others, vec![most.into()]).await;
    tell().await.unwrap();
    assert_eq!(tell().await, Err(Error::Busy), "all AIs");
    sql(
        upper.db,
        "DELETE FROM central_identity.ai_fault_sightings WHERE model = 'other'",
        vec![],
    )
    .await;
}

/// The same person meets the same league AI twice in six hours, not more.
async fn waiting(upper: &Upper<'_>, session: &Token, pia: &Token, pia_id: [u8; 16]) {
    upper.offer(session).await.unwrap();
    queue(upper.store, pia, search(205)).await.unwrap();
    assert!(found(upper, pia, pia_id).await.is_none());
    sql(
        upper.db,
        "UPDATE central_identity.ranked_matches SET created_at = created_at - interval '6 hours 1 minute',
           finished_at = finished_at - interval '6 hours 1 minute'
         WHERE $1 IN (account_a, account_b) AND state = 'finished'",
        vec![Uuid::from_bytes(pia_id).into()],
    )
    .await;
    let again = found(upper, pia, pia_id).await;
    assert!(again.is_some(), "after six hours");
    queue(upper.store, pia, Request::Cancel { key: id(205) })
        .await
        .ok();
    sql(
        upper.db,
        "UPDATE central_identity.ranked_matches SET state = 'void', finished_at = now()
         WHERE $1 IN (account_a, account_b) AND state = 'reserved'",
        vec![Uuid::from_bytes(pia_id).into()],
    )
    .await;
}

/// A league AI stands in its league from its first game on, among the AIs
/// and never among everyone, and holds no numbered place.
async fn listing(upper: &Upper<'_>, bot: [u8; 16]) {
    let listed = async |among| {
        let request = Request::Board {
            season: None,
            format: FORMAT,
            track: Track::Player,
            league: League::Champion,
            division: None,
            after: None,
            players: among,
        };
        match upper.store.ranked(None, request).await.unwrap() {
            api::Response::Board { entries, .. } => {
                entries.into_iter().find(|row| row.account == bot)
            }
            other => panic!("{other:?}"),
        }
    };
    upper.enable(bot, false).await.unwrap();
    upper
        .admin(AiAdmin::SetRating {
            account: bot,
            format: FORMAT,
            elo: 2_600,
        })
        .await
        .unwrap();
    let own = listed(BoardPlayers::Ai).await.expect("among the AIs");
    assert_eq!(own.standing.rank.league, League::Champion);
    assert_eq!(own.standing.rank.champion_place, None);
    assert!(listed(BoardPlayers::Everyone).await.is_none());
}

/// A new season sets it into its league again with its next offer.
async fn renewing(upper: &Upper<'_>, bot: [u8; 16], session: &Token) {
    upper.enable(bot, true).await.unwrap();
    sql(
        upper.db,
        "WITH old AS (INSERT INTO central_identity.ranked_seasons (starts_at, ends_at)
           VALUES ('2001-03-01', '2001-04-01') RETURNING id)
         UPDATE central_identity.ranked_ratings r SET season_id = old.id FROM old
         WHERE r.account_id = $1",
        vec![Uuid::from_bytes(bot).into()],
    )
    .await;
    upper.offer(session).await.unwrap();
    assert_eq!(
        upper
            .number(
                "SELECT count(*) AS n FROM central_identity.ranked_ratings r
                 JOIN central_identity.ranked_seasons s ON s.id = r.season_id
                 WHERE r.account_id = $1 AND s.ends_at IS NULL AND r.elo = 1850",
                bot
            )
            .await,
        3,
        "every format, at its start"
    );
}

/// Another model ID is another mind: written down with its day, and its first
/// games begin anew. A model somebody plays stays.
async fn changing(upper: &Upper<'_>, bot: [u8; 16]) {
    let seat = upper.setup(bot).await.seat.unwrap();
    let board = upper.board().await;
    let model = board.models.iter().find(|m| m.key == seat.plan.model);
    let model = model.unwrap().clone();
    assert_eq!(
        upper
            .league(LeagueAdmin::RemoveModel {
                key: model.key.clone()
            })
            .await,
        Err(Error::Conflict)
    );
    let minds = "SELECT count(*) AS n FROM central_identity.ai_mind_changes WHERE account_id = $1";
    let before = upper.number(minds, bot).await;
    let write = async |model: Model| upper.league(LeagueAdmin::SetModel { model }).await;
    // Another model's ways and its turn as a substitute stand in every setup.
    let revision =
        "SELECT revision::bigint AS n FROM central_identity.ai_setups WHERE account_id = $1";
    let read = upper.number(revision, bot).await;
    let other = Model {
        key: "nova-spare".into(),
        model: "nova-spare".into(),
        substitute: Some(9),
        ..model.clone()
    };
    write(other.clone()).await.unwrap();
    let with = upper.number(revision, bot).await;
    assert!(with > read, "a new substitute");
    upper
        .league(LeagueAdmin::RemoveModel { key: other.key })
        .await
        .unwrap();
    assert!(upper.number(revision, bot).await > with, "and without it");
    write(Model {
        label: "Nova".into(),
        ..model.clone()
    })
    .await
    .unwrap();
    assert_eq!(upper.number(minds, bot).await, before, "a label is no mind");
    write(Model {
        model: "nova-next".into(),
        ..model.clone()
    })
    .await
    .unwrap();
    assert_eq!(upper.number(minds, bot).await, before + 1);
    write(model.clone()).await.unwrap();
    upper.enable(bot, false).await.unwrap();
    upper
        .admin(AiAdmin::SetRating {
            account: bot,
            format: FORMAT,
            elo: MAX_HAND_ELO + 60,
        })
        .await
        .unwrap();
    upper
        .league(LeagueAdmin::SetSeat {
            account: bot,
            seat: None,
        })
        .await
        .unwrap();
    assert!(upper.placed().await.iter().all(|s| s.account != bot));
    let highest = "SELECT max(r.elo)::bigint AS n FROM central_identity.ranked_ratings r
         JOIN central_identity.ranked_seasons s ON s.id = r.season_id
         WHERE r.account_id = $1 AND s.ends_at IS NULL";
    assert_eq!(
        upper.number(highest, bot).await,
        i64::from(MAX_HAND_ELO),
        "what any AI may be set to"
    );
    // Who changed what stands in the audit: the account, or the key and numbers.
    let said = "SELECT count(*) AS n FROM central_identity.audit_events
         WHERE action = 'ai.league_changed' AND account_id = $1 AND detail::jsonb ? 'seat'
           AND detail::jsonb ->> 'seat' IS NULL";
    assert_eq!(upper.number(said, bot).await, 1);
    let said = "SELECT count(*) AS n FROM central_identity.audit_events
         WHERE action = 'ai.league_changed' AND detail::jsonb ->> 'key' = $1
           AND detail::jsonb ->> 'model' = 'nova-next'";
    assert_eq!(count(upper.db, said, vec![model.key.into()]).await, 1);
    let bare = "SELECT count(*) AS n FROM central_identity.audit_events
         WHERE action = 'ai.league_changed' AND detail IS NULL";
    assert_eq!(count(upper.db, bare, vec![]).await, 0);
}
