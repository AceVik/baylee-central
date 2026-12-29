//! Who sits in a ranked game, for an administrator: asked by the id the host
//! gave the game, answered with what the two players see of each other, and
//! nothing of it to anybody else.
use super::super::super::admin::browser;
use super::{Error, Table, Token, api, enroll, login};
use central_api::admin::games::{MAX_SEATED, SeatedGame};
use central_api::wire::Identity;
use central_postgres::{AdminSession, appoint_admin};
use sea_orm::{ConnectionTrait, DbBackend, Statement, prelude::Uuid};

/// An administrator's session on the website and one of the game client.
pub(super) struct Office {
    identity: Identity,
    website: Token,
    client: Token,
}

impl Office {
    pub(super) async fn open(
        store: &super::AccountStore,
        db: &super::DatabaseConnection,
        keys: &super::ServerKeys,
    ) -> Self {
        let name = "rankedseatedoffice";
        let identity = enroll(store, keys, "ranked-seated-office", name).await;
        appoint_admin(db, name).await.unwrap();
        Self {
            identity,
            website: browser(store, identity).await,
            client: login(store, keys, identity).await,
        }
    }

    pub(super) const fn account(&self) -> [u8; 16] {
        self.identity.account
    }
}

async fn text(table: &Table<'_>, what: &str, id: api::Id) -> Option<Uuid> {
    table
        .db
        .query_one_raw(Statement::from_sql_and_values(
            DbBackend::Postgres,
            format!("SELECT {what} AS v FROM central_identity.ranked_matches WHERE id=$1"),
            [Uuid::from_bytes(id).into()],
        ))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "v")
        .unwrap()
}

/// The one game Central has for the match `id`, asked for among others.
pub(super) async fn read(table: &Table<'_>, id: api::Id) -> SeatedGame {
    let game = text(table, "game_id", id).await.unwrap().into_bytes();
    let asked = [super::super::id(251), game, game];
    let office = &table.office;
    let client = AdminSession::Client(&office.client);
    // Nobody is named until the operator says so.
    let told = table.store.admin_seated(client, &asked).await;
    assert_eq!(told, Ok(None));
    let on = table.store.clone().with_ranked_players_shown(true);
    let told = on.admin_seated(&office.website, &asked).await.unwrap();
    assert_eq!(on.admin_seated(client, &asked).await.unwrap(), told);
    let mut seated = told.expect("it is switched on");
    // Neither player, though they see the same of each other, nor a stranger.
    for (_, token) in table.seats.into_iter().chain([([0; 16], table.observer)]) {
        for session in [AdminSession::Client(token), AdminSession::Website(token)] {
            for store in [table.store, &on] {
                let told = store.admin_seated(session, &asked).await;
                assert_eq!(told, Err(Error::Rejected));
            }
        }
    }
    for games in [vec![], vec![game; MAX_SEATED + 1]] {
        assert_eq!(
            on.admin_seated(&office.website, &games).await,
            Err(Error::Rejected)
        );
    }
    assert_eq!(seated.len(), 1, "one Central knows, once");
    let seated = seated.remove(0);
    assert_eq!((seated.game, seated.id), (game, id));
    assert_eq!(seated.format, api::Format::Highlander);
    let accounts = [
        text(table, "account_a", id).await,
        text(table, "account_b", id).await,
    ];
    let shown = seated.players.each_ref().map(|player| player.account);
    assert_eq!(shown.map(|id| Some(Uuid::from_bytes(id))), accounts);
    seated
}

/// While it runs: the ratings as they stand, the decks by their titles.
pub(super) async fn playing(table: &Table<'_>, id: api::Id, titles: [&str; 2], rated: bool) {
    let seated = read(table, id).await;
    for player in &seated.players {
        let account = table.seats.iter().position(|(id, _)| *id == player.account);
        let deck = player.deck.as_ref().expect("the game runs");
        assert_eq!(deck.title.as_deref(), Some(titles[account.unwrap()]));
        assert_eq!(deck.rating.is_some(), rated);
        assert!(player.ai.is_none());
        let rating = player.rating.expect("everyone has one");
        assert_eq!(rating.elo != 1500, rated, "{rating:?}");
    }
    // The names are today's: the first is "Birch", the second has none.
    for (account, name) in [(0, Some("Birch")), (1, None)] {
        let of = |player: &&_| {
            let player: &central_api::admin::games::SeatedPlayer = player;
            player.account == table.seats[account].0
        };
        let player = seated.players.iter().find(of).unwrap();
        assert_eq!(player.display_name.as_deref(), name);
        assert!(player.tag.is_some());
    }
}

/// Once it is over: the ratings it began with, and no deck.
pub(super) async fn finished(table: &Table<'_>, id: api::Id) {
    let seated = read(table, id).await;
    for player in &seated.players {
        assert_eq!(player.deck, None);
        let rating = player.rating.expect("it was rated");
        assert_eq!(rating.elo, 1500, "this was the first of both");
        assert_eq!(rating.rank.league, api::League::Unranked);
    }
}
