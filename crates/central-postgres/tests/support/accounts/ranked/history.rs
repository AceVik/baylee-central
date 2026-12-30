//! A player's finished ranked games: whom a stranger is told, whom the
//! player is, whose list there is at all, and that pages lose and repeat
//! nothing.
mod book;
use super::super::profiles::browser;
use super::{AccountStore, DatabaseConnection, Error, Identity, ServerKeys, Token, enroll, login};
use central_api::{
    games::{GAMES_PAGE, Game, GameCursor, GamePage, Opponent},
    profile::handle,
    ranked::{
        Format,
        ai::{AiBadge, AiKind},
        export::Verdict,
    },
};
use central_postgres::Session;
use sea_orm::{ConnectionTrait, DbBackend, Statement, Value, prelude::Uuid};

/// 1 March 2003: a season of this file's own, before every other fixture's.
const FIRST_DAY: i64 = 12_112;
const DAY: i64 = 86_400_000_000;

fn statement(text: &str, values: Vec<Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, text, values)
}

async fn sql(db: &DatabaseConnection, text: &str, values: Vec<Value>) {
    db.execute_raw(statement(text, values)).await.unwrap();
}

async fn made(db: &DatabaseConnection, text: &str, values: Vec<Value>) -> Uuid {
    db.query_one_raw(statement(text, values))
        .await
        .unwrap()
        .unwrap()
        .try_get("", "made")
        .unwrap()
}

#[derive(Clone, Copy)]
struct Person {
    account: Uuid,
    identity: Identity,
    name: &'static str,
    tag: u32,
}

impl Person {
    fn handle(&self) -> String {
        handle(self.name, self.tag)
    }

    fn named(&self) -> Opponent {
        Opponent::Person {
            name: self.name.into(),
            tag: self.tag,
        }
    }
}

struct Fixture<'a> {
    store: &'a AccountStore,
    db: &'a DatabaseConnection,
    keys: &'a ServerKeys,
    host: Uuid,
    seasons: [Uuid; 2],
}

/// A finished game of `seats[0]` against `seats[1]`: `mark` and `elo` are the
/// first one's, the second one's receipt is its mirror.
struct Finished {
    seats: [Uuid; 2],
    season: usize,
    format: Format,
    /// Microseconds from the beginning of [`FIRST_DAY`].
    at: i64,
    mark: i16,
    elo: i32,
}

impl Fixture<'_> {
    async fn person(&self, name: &'static str, tag: u32) -> Person {
        let identity = enroll(self.store, self.keys, name, name).await;
        self.called(name, tag, identity).await
    }

    /// A player of the official gateway who has not moved yet: a name and a
    /// tag, and nobody who could sign in.
    async fn reserved(&self, name: &'static str, tag: u32) -> Person {
        let ticket = Token::generate().unwrap();
        let reserved = self.store.reserve_legacy(name, name, None, None, &ticket);
        self.called(name, tag, reserved.await.unwrap()).await
    }

    async fn called(&self, name: &'static str, tag: u32, identity: Identity) -> Person {
        let account = Uuid::from_bytes(identity.account);
        sql(
            self.db,
            "UPDATE central_identity.accounts SET display_name=$2,tag=$3,display_name_at=now() WHERE id=$1",
            vec![
                account.into(),
                name.into(),
                i32::try_from(tag).unwrap().into(),
            ],
        )
        .await;
        Person {
            account,
            identity,
            name,
            tag,
        }
    }

    async fn plays(&self, game: Finished) -> Uuid {
        let matched = made(
            self.db,
            "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
               claimed_a,claimed_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,outcome,finished_at)
             VALUES ($1,$2,$3,$4,$5,$5,true,true,$5,$6,0,'https://history.example','finished',
               pg_catalog.uuidv7(),CASE $7::smallint WHEN 1 THEN 1 WHEN -1 THEN 2 ELSE 0 END,now()) RETURNING id AS made",
            vec![
                self.seasons[game.season].into(),
                game.format.as_str().into(),
                game.seats[0].into(),
                game.seats[1].into(),
                vec![0x5a_u8; 32].into(),
                self.host.into(),
                game.mark.into(),
            ],
        )
        .await;
        for (seat, mark, elo) in [(0, game.mark, game.elo), (1, -game.mark, 3000 - game.elo)] {
            sql(
                self.db,
                "INSERT INTO central_identity.ranked_receipts(match_id,account_id,format,opponent_id,opponent_established,
                   elo_gap,outcome,delta,elo,before_rank,after_rank,deck_result,settled_at)
                 VALUES ($1,$2,$3,$4,true,0,$5,$6,$7,'{\"private\":\"rank\"}','{}','{\"private\":\"deck\"}',
                   to_timestamp(0)+$8::bigint*interval '1 microsecond')",
                vec![
                    matched.into(),
                    game.seats[seat].into(),
                    game.format.as_str().into(),
                    game.seats[1 - seat].into(),
                    mark.into(),
                    (i32::from(mark) * 12).into(),
                    elo.into(),
                    (FIRST_DAY * DAY + game.at).into(),
                ],
            )
            .await;
        }
        matched
    }

    async fn show(&self, person: &Person, shown: bool) {
        sql(
            self.db,
            "UPDATE central_identity.accounts SET public_profile=$2 WHERE id=$1",
            vec![person.account.into(), shown.into()],
        )
        .await;
    }

    async fn public(&self, person: &Person) -> Vec<Game> {
        let shown = self.store.player_games(&person.handle(), None).await;
        let shown = shown.unwrap();
        assert_eq!(
            (shown.display_name.as_str(), shown.tag),
            (person.name, person.tag)
        );
        assert!(shown.page.valid());
        shown.page.games
    }

    async fn own(&self, session: &Token) -> Vec<Game> {
        let page = self.store.own_games(Session::Native(session), None).await;
        let page = page.unwrap();
        assert!(page.valid());
        page.games
    }
}

fn opponents(games: &[Game]) -> Vec<Opponent> {
    games.iter().map(|game| game.opponent.clone()).collect()
}

pub(super) async fn run(store: &AccountStore, db: &DatabaseConnection, keys: &ServerKeys) {
    let season = async |from: &str, to: &str, name: Option<&str>| {
        made(
            db,
            "INSERT INTO central_identity.ranked_seasons(starts_at,ends_at,name)
             VALUES ($1::timestamptz,$2::timestamptz,$3) RETURNING id AS made",
            vec![from.into(), to.into(), name.into()],
        )
        .await
    };
    let f = Fixture {
        store,
        db,
        keys,
        host: made(db, "SELECT pg_catalog.uuidv7() AS made", vec![]).await,
        seasons: [
            season("2003-01-01 UTC", "2003-03-02 UTC", Some("Early era")).await,
            season("2003-03-02 UTC", "2004-01-01 UTC", None).await,
        ],
    };
    let me = f.person("Teller", 0x51_0001).await;
    let friend = f.person("Shown", 0x51_0002).await;
    let shy = f.person("Hidden", 0x51_0003).await;
    let robot = f.person("Laurel", 0x51_0004).await;
    let session = login(store, keys, me.identity).await;
    f.show(&shy, false).await;

    who_is_named(&f, &me, &session, [&friend, &shy, &robot]).await;
    asked_at_the_time(&f, &me, &friend, &session).await;
    refused_alike(&f, &me, &session).await;
    a_block_changes_nothing(&f, &me, &friend).await;
    pages(&f, &me, &friend, &session).await;
    a_day_past_the_count(&f, &friend).await;
    book::exercise(&f, &me, &friend, &session).await;
    gone_with_the_opponent(&f, &me, &friend, &session).await;

    for person in [&me, &shy, &robot] {
        sql(
            db,
            "DELETE FROM central_identity.accounts WHERE id=$1",
            vec![person.account.into()],
        )
        .await;
    }
    book::deleted(&f, &me).await;
    for season in f.seasons {
        sql(
            db,
            "DELETE FROM central_identity.ranked_seasons WHERE id=$1",
            vec![season.into()],
        )
        .await;
    }
}

/// Makes `robot` an AI player, and two people a stranger cannot be told the
/// name of.
async fn cast(f: &Fixture<'_>, robot: &Person) -> (Person, Person) {
    let db = f.db;
    // One has a name and no profile, another a profile and no name yet.
    let moved = f.reserved("Unmoved", 0x51_0005).await;
    let nameless = f.person("Nameless", 0x51_0006).await;
    sql(
        db,
        "UPDATE central_identity.accounts SET display_name=NULL,display_name_at=NULL WHERE id=$1",
        vec![nameless.account.into()],
    )
    .await;
    sql(
        db,
        "INSERT INTO central_identity.ai_players(account_id,kind,profile,label,daily_games)
         VALUES ($1,'model','model:synthetic','Synthetic mind',1)",
        vec![robot.account.into()],
    )
    .await;
    // The switch is a person's: an AI player is on the boards by name, and here.
    f.show(robot, false).await;
    (moved, nameless)
}

/// The house finished `taken` in the model's seat.
async fn house_finished(f: &Fixture<'_>, taken: Uuid) {
    for text in [
        "INSERT INTO central_identity.ai_matches(match_id,arranged,ai_seats) VALUES($1,'fill_in',2)",
        "INSERT INTO central_identity.ai_match_houses(match_id,label,elo) VALUES($1,'Haus-KI · Expert',1500)",
    ] {
        sql(f.db, text, vec![taken.into()]).await;
    }
}

/// Six games, each with something of its own, read by a stranger, by the
/// player and from the other side of the table.
async fn who_is_named(
    f: &Fixture<'_>,
    me: &Person,
    session: &Token,
    [friend, shy, robot]: [&Person; 3],
) {
    let (store, db) = (f.store, f.db);
    let (moved, nameless) = cast(f, robot).await;
    let game = |other: &Person, season, format, at, mark, elo| Finished {
        seats: [me.account, other.account],
        season,
        format,
        at,
        mark,
        elo,
    };
    let (standard, highlander, commander) =
        (Format::Standard, Format::Highlander, Format::Commander);
    // The last microsecond of a day and the first of the next.
    f.plays(game(friend, 0, standard, DAY - 1, 1, 1512)).await;
    f.plays(game(shy, 1, commander, DAY, -1, 1488)).await;
    f.plays(game(robot, 1, highlander, 2 * DAY, 0, 1500)).await;
    f.plays(game(&moved, 1, standard, 3 * DAY, 1, 1524)).await;
    f.plays(game(&nameless, 1, standard, 4 * DAY, 1, 1536))
        .await;
    let taken = f.plays(game(robot, 1, standard, 5 * DAY, 1, 1548)).await;
    house_finished(f, taken).await;

    let ai = |kind, label: &str| Opponent::Ai {
        name: robot.name.into(),
        tag: robot.tag,
        badge: AiBadge {
            kind,
            label: label.into(),
        },
    };
    let expected = |named: bool| {
        let person = |person: &Person, public: bool| {
            if named || public {
                person.named()
            } else {
                Opponent::Unnamed
            }
        };
        let told = |day, format, season: &str, result, delta, elo, opponent| Game {
            day: FIRST_DAY + day,
            format,
            season: season.into(),
            result,
            delta,
            elo,
            opponent,
        };
        // A season nobody named is called by its first day.
        let (early, late) = ("Early era", "2003-03-02");
        let (won, lost, drawn) = (Verdict::Won, Verdict::Lost, Verdict::Drawn);
        vec![
            told(
                5,
                standard,
                late,
                won,
                12,
                1548,
                ai(AiKind::House, "Haus-KI · Expert"),
            ),
            told(4, standard, late, won, 12, 1536, Opponent::Unnamed),
            told(3, standard, late, won, 12, 1524, person(&moved, false)),
            told(
                2,
                highlander,
                late,
                drawn,
                0,
                1500,
                ai(AiKind::Model, "Synthetic mind"),
            ),
            told(1, commander, late, lost, -12, 1488, person(shy, false)),
            told(0, standard, early, won, 12, 1512, person(friend, true)),
        ]
    };
    assert_eq!(f.public(me).await, expected(false));
    assert_eq!(f.own(session).await, expected(true));
    let cookie = browser(store, me.identity).await;
    let page = store.own_games(Session::Browser(&cookie), None).await;
    assert_eq!(page.unwrap().games, expected(true));

    nothing_else(f, me, [&moved, shy, &nameless], taken).await;

    across(f, me, [friend, robot]).await;
    unfinished(f, [me, friend]).await;
    assert_eq!(f.public(me).await, expected(false));
    for person in [&moved, &nameless] {
        sql(
            db,
            "DELETE FROM central_identity.accounts WHERE id=$1",
            vec![person.account.into()],
        )
        .await;
    }
}

/// The same games as the lists of `me`'s opponents tell them.
async fn across(f: &Fixture<'_>, me: &Person, [friend, robot]: [&Person; 2]) {
    // The other side of the table: the mirror of the same game, and none of
    // the player's others.
    let across = f.public(friend).await;
    assert_eq!(across.len(), 1);
    assert_eq!(
        (across[0].result, across[0].delta, across[0].elo),
        (Verdict::Lost, -12, 1488)
    );
    assert_eq!(across[0].opponent, me.named());
    // An AI has a public page even with the human switch off.
    assert_eq!(opponents(&f.public(robot).await), [me.named(), me.named()]);
    assert!(f.store.public_profile(&robot.handle()).await.is_ok());
    assert!(f.store.player_seasons(&robot.handle()).await.is_ok());
    assert!(f.store.player_decks(&robot.handle()).await.is_ok());
    f.show(robot, true).await;
    assert_eq!(opponents(&f.public(robot).await), [me.named(), me.named()]);
}

/// The whole text of a stranger's answer: no hidden name, no account, match,
/// season or gateway by id, no deck, no rank and nothing of the hour.
async fn nothing_else(f: &Fixture<'_>, me: &Person, hidden: [&Person; 3], matched: Uuid) {
    let shown = f.store.player_games(&me.handle(), None).await.unwrap();
    let text = String::from_utf8(central_api::encode(&shown).unwrap()).unwrap();
    for person in hidden {
        assert!(!text.contains(person.name), "{text}");
        assert!(!text.contains(&person.tag.to_string()), "{text}");
    }
    let ids = [me.account, matched, f.host, f.seasons[0], f.seasons[1]];
    for id in ids.into_iter().chain(hidden.map(|person| person.account)) {
        let bytes: Vec<String> = id.as_bytes().iter().map(ToString::to_string).collect();
        assert!(!text.contains(&bytes.join(",")), "{text}");
        assert!(!text.contains(&id.to_string()), "{text}");
        assert!(!text.contains(&id.simple().to_string()), "{text}");
    }
    for word in ["private", "deck", "rank", "history.example", "account"] {
        assert!(!text.contains(word), "{word} in {text}");
    }
    assert!(
        !text.contains(&(FIRST_DAY * 86_400).to_string()[..6]),
        "{text}"
    );
}

/// A game still played and one that came to nothing are no games of anyone.
async fn unfinished(f: &Fixture<'_>, [me, other]: [&Person; 2]) {
    for (state, over) in [("playing", false), ("void", true)] {
        sql(
            f.db,
            "INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
               claimed_a,claimed_b,deck_a,deck_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,finished_at)
             VALUES ($1,'standard',$2,$3,$4,$4,true,true,CASE WHEN $7 THEN NULL ELSE '[]'::jsonb END,
               CASE WHEN $7 THEN NULL ELSE '[]'::jsonb END,$4,$5,0,'https://history.example',$6,
               pg_catalog.uuidv7(),CASE WHEN $7 THEN now() END)",
            vec![
                f.seasons[1].into(),
                me.account.into(),
                other.account.into(),
                vec![0x5a_u8; 32].into(),
                f.host.into(),
                state.into(),
                over.into(),
            ],
        )
        .await;
    }
}

/// What counts is the opponent's switch when the question is asked.
async fn asked_at_the_time(f: &Fixture<'_>, me: &Person, friend: &Person, session: &Token) {
    let oldest = async || f.public(me).await.pop().unwrap().opponent;
    assert_eq!(oldest().await, friend.named());
    f.show(friend, false).await;
    assert_eq!(oldest().await, Opponent::Unnamed);
    assert_eq!(
        f.own(session).await.pop().unwrap().opponent,
        friend.named(),
        "the player keeps every name"
    );
    f.show(friend, true).await;
    assert_eq!(oldest().await, friend.named());
}

/// A private, an unknown and a deleted player, one without a profile and a
/// handle that is none get the same answer, with and without a cursor; the
/// player's own list does not ask for the switch.
async fn refused_alike(f: &Fixture<'_>, me: &Person, session: &Token) {
    let own = f.own(session).await;
    let gone = f.person("Deleted", 0x51_0007).await;
    f.plays(Finished {
        seats: [gone.account, me.account],
        season: 1,
        format: Format::Standard,
        at: 6 * DAY,
        mark: 1,
        elo: 1500,
    })
    .await;
    let gone_session = login(f.store, f.keys, gone.identity).await;
    assert_eq!(f.own(&gone_session).await.len(), 1);
    assert_eq!(f.public(&gone).await.len(), 1);
    sql(
        f.db,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![gone.account.into()],
    )
    .await;
    f.show(me, false).await;
    let cursor = GameCursor {
        day: FIRST_DAY,
        left: 0,
    };
    for after in [None, Some(cursor)] {
        for handle in [
            me.handle(),
            gone.handle(),
            handle("Nobody", 0x51_00ff),
            // The right tag under another name, the right name under another tag.
            handle("Teller", 0x51_0002),
            handle("teller", me.tag),
            "Teller".into(),
            "Teller#".into(),
            String::new(),
            "x".repeat(4096),
        ] {
            assert_eq!(
                f.store.player_games(&handle, after).await,
                Err(Error::Rejected),
                "{handle:.40}"
            );
            // Nobody has a list whose page does not answer, nor a page alone.
            assert_eq!(
                f.store.public_profile(&handle).await.err(),
                Some(Error::Rejected)
            );
        }
    }
    assert_eq!(f.own(session).await, own);
    // A list of one's own needs a session, and the session's own kind.
    let stranger = Token::generate().unwrap();
    for refused in [
        Session::Native(&gone_session),
        Session::Native(&stranger),
        Session::Browser(&stranger),
        Session::Browser(session),
    ] {
        assert_eq!(f.store.own_games(refused, None).await, Err(Error::Rejected));
    }
    f.show(me, true).await;
}

/// The public page knows no reader, so a block changes neither it nor the
/// list, whoever blocked whom.
async fn a_block_changes_nothing(f: &Fixture<'_>, me: &Person, friend: &Person) {
    let before = f.public(me).await;
    for [owner, blocked] in [[me, friend], [friend, me]] {
        sql(
            f.db,
            "INSERT INTO central_identity.social_blocks(owner,blocked) VALUES($1,$2)",
            vec![owner.account.into(), blocked.account.into()],
        )
        .await;
        assert_eq!(f.public(me).await, before);
        assert!(f.store.public_profile(&me.handle()).await.is_ok());
    }
    sql(
        f.db,
        "DELETE FROM central_identity.social_blocks WHERE owner=$1 OR blocked=$1",
        vec![me.account.into()],
    )
    .await;
}

/// Every page of `ask` from the newest game on.
async fn all(ask: impl AsyncFn(Option<GameCursor>) -> GamePage) -> (Vec<Game>, Vec<GameCursor>) {
    let (mut games, mut cursors) = (Vec::new(), Vec::new());
    loop {
        let page = ask(cursors.last().copied()).await;
        assert!(page.valid());
        games.extend(page.games);
        let Some(next) = page.next else {
            return (games, cursors);
        };
        assert_eq!(games.len() % GAMES_PAGE, 0, "only the last page is short");
        assert!(cursors.len() < 20, "the pages end");
        cursors.push(next);
    }
}

/// Four pages over two days, many games at the same instant and in every
/// format: each game once, in one order, for a stranger as for the player.
async fn pages(f: &Fixture<'_>, me: &Person, friend: &Person, session: &Token) {
    let day = 10 * DAY;
    let count = i32::try_from(3 * GAMES_PAGE + 9).unwrap();
    let before = f.own(session).await;
    for nth in 0..count {
        let odd = nth % 2 == 1;
        let mut seats = [me.account, friend.account];
        if odd {
            seats.reverse();
        }
        f.plays(Finished {
            seats,
            season: 1,
            format: Format::ALL[usize::try_from(nth % 3).unwrap()],
            // Seven to a moment, the first forty on the first day.
            at: if nth < 40 { day } else { day + DAY } + i64::from(nth / 7) * 1_000_000,
            mark: 1,
            // The rating tells a game from the next: it is 2000 + nth.
            elo: if odd { 1000 - nth } else { 2000 + nth },
        })
        .await;
    }
    let mut expected: Vec<i32> = (0..count).rev().map(|nth| 2000 + nth).collect();
    expected.extend(before.iter().map(|game| game.elo));

    let public = async |after| {
        let shown = f.store.player_games(&me.handle(), after).await;
        shown.unwrap().page
    };
    let own = async |after| {
        let page = f.store.own_games(Session::Native(session), after).await;
        page.unwrap()
    };
    let (shown, cursors) = all(public).await;
    let elos = |games: &[Game]| games.iter().map(|game| game.elo).collect::<Vec<_>>();
    assert_eq!(elos(&shown), expected);
    assert_eq!(cursors.len(), 3);
    assert_eq!(cursors[0].day, FIRST_DAY + 11);
    // 84 games, 44 of them on the second day: 19 of those are left after the
    // first page, and the second page ends among the first day's 40.
    assert_eq!(cursors[0].left, 19);
    assert_eq!((cursors[1].day, cursors[1].left), (FIRST_DAY + 10, 34));
    assert_eq!(elos(&all(own).await.0), expected);

    a_cursor_is_a_place_alone(f, me, friend, &shown, &cursors).await;

    // A game that ends while somebody reads moves none of the older pages.
    let second = public(Some(cursors[0])).await;
    f.plays(Finished {
        seats: [me.account, friend.account],
        season: 1,
        format: Format::Standard,
        at: day + DAY + 3_600_000_000,
        mark: 1,
        elo: 2999,
    })
    .await;
    assert_eq!(public(None).await.games[0].elo, 2999);
    assert_eq!(public(Some(cursors[0])).await, second);
}

/// A cursor names a day and a place in it, no player: with one that came
/// from somebody else's list the answer is the asked player's own games and
/// theirs alone. One no list gave out is refused or names some other place.
async fn a_cursor_is_a_place_alone(
    f: &Fixture<'_>,
    me: &Person,
    friend: &Person,
    shown: &[Game],
    cursors: &[GameCursor],
) {
    let ask = async |person: &Person, day, left| {
        let after = Some(GameCursor { day, left });
        let shown = f.store.player_games(&person.handle(), after).await;
        shown.map(|shown| shown.page.games)
    };
    // The friend has 84 games against the player and the one of the first day.
    let theirs = ask(friend, cursors[1].day, cursors[1].left).await.unwrap();
    assert_eq!(theirs.len(), GAMES_PAGE);
    assert!(theirs.iter().all(|game| game.opponent == me.named()));
    // A hidden player stays hidden, whoever's cursor it is.
    f.show(friend, false).await;
    assert_eq!(
        ask(friend, cursors[1].day, cursors[1].left).await,
        Err(Error::Rejected)
    );
    f.show(friend, true).await;
    for day in [i64::MIN, -1, GameCursor::LAST_DAY + 1, i64::MAX] {
        assert_eq!(ask(me, day, 0).await, Err(Error::Rejected), "{day}");
    }
    for left in [GameCursor::MOST_LEFT + 1, u32::MAX] {
        let refused = ask(me, FIRST_DAY + 11, left).await;
        assert_eq!(refused, Err(Error::Rejected), "{left}");
    }
    let page = |from: usize| shown[from..].iter().take(GAMES_PAGE).cloned().collect();
    // Before the first game there is none, long after the last there are all,
    // and more of a day than it had is the whole day.
    assert_eq!(ask(me, 0, 0).await, Ok(Vec::new()));
    assert_eq!(ask(me, 0, GameCursor::MOST_LEFT).await, Ok(Vec::new()));
    assert_eq!(ask(me, GameCursor::LAST_DAY, 0).await, Ok(page(0)));
    assert_eq!(
        ask(me, FIRST_DAY + 11, GameCursor::MOST_LEFT).await,
        Ok(page(0))
    );
    assert_eq!(ask(me, FIRST_DAY + 11, 0).await, Ok(page(44)));
}

/// A day with more games than a cursor counts still gives an answer a reader
/// takes: the pages go on at the last ones it can name.
async fn a_day_past_the_count(f: &Fixture<'_>, friend: &Person) {
    let tireless = f.person("Tireless", 0x51_0007).await;
    let most = i64::from(GameCursor::MOST_LEFT);
    sql(
        f.db,
        "WITH played AS (
           INSERT INTO central_identity.ranked_matches(season_id,format,account_a,account_b,commitment_a,commitment_b,
             claimed_a,claimed_b,start_fingerprint,host_id,ranked_epoch,origin,state,game_id,outcome,finished_at)
           SELECT $1,'standard',$2,$3,$4,$4,true,true,$4,$5,0,'https://history.example','finished',
             pg_catalog.uuidv7(),1,now() FROM generate_series(1,$6::bigint) RETURNING id)
         INSERT INTO central_identity.ranked_receipts(match_id,account_id,format,opponent_id,opponent_established,
           elo_gap,outcome,delta,elo,before_rank,after_rank,deck_result,settled_at)
         SELECT id,$2,'standard',$3,true,0,1,0,row_number() OVER (ORDER BY id),'{}','{}','{}',
           to_timestamp($7::bigint)+row_number() OVER (ORDER BY id)*interval '1 ms' FROM played",
        vec![
            f.seasons[1].into(),
            tireless.account.into(),
            friend.account.into(),
            vec![0x5a_u8; 32].into(),
            f.host.into(),
            (most + 30).into(),
            ((FIRST_DAY + 30) * 86_400).into(),
        ],
    )
    .await;
    let ask = async |after| {
        let shown = f.store.player_games(&tireless.handle(), after).await;
        shown.unwrap().page
    };
    let first = ask(None).await;
    assert!(first.valid());
    assert_eq!(i64::from(first.games[0].elo), most + 30);
    let next = first.next.unwrap();
    assert_eq!(next.left, GameCursor::MOST_LEFT);
    let second = ask(Some(next)).await;
    assert!(second.valid());
    assert_eq!(i64::from(second.games[0].elo), most);
    assert_eq!(i64::from(second.next.unwrap().left), most - 25);
    sql(
        f.db,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![tireless.account.into()],
    )
    .await;
}

/// An opponent who deletes the account takes the games with it, as every
/// other record of them.
async fn gone_with_the_opponent(f: &Fixture<'_>, me: &Person, friend: &Person, session: &Token) {
    sql(
        f.db,
        "DELETE FROM central_identity.accounts WHERE id=$1",
        vec![friend.account.into()],
    )
    .await;
    for games in [f.public(me).await, f.own(session).await] {
        assert_eq!(games.len(), 3);
        assert!(!opponents(&games).contains(&friend.named()));
    }
}
