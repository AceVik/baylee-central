//! The administration of league AIs (`docs/play/ai-setup.md` §13): the models,
//! the places in the leagues, what a provider may be used for, and who holds
//! a place. Central keeps no key and no sign-in; it says what the runner may
//! do and shows what the runner said.
use super::lifecycle::{lock, make};
use super::setup::decks;
use super::setup::{idle, json, parsed, touch};
use super::{TODAY, audit, get, unavailable};
use crate::accounts::ranked::by_hand;
use crate::accounts::{AccountStore, Action, Error, statement};
use central_api::admin::AiPlayerSettings;
use central_api::admin::ai::league::{
    Board, LeagueAdmin, LeagueLine, MAX_LEAGUE_ELO, PathLine, ProviderLine, SeatLine, SeatPlan,
};
use central_api::admin::ai::{AiAdminAnswer, MAX_HAND_ELO};
use central_api::ranked::ai::AiKind;
use central_api::ranked::ai::league::{
    Effort, LEAGUES, LeaguePlan, Limits, MAX_MODELS, Model, Path, PathState, Provider,
};
use central_api::ranked::ai::list::DeckCard;
use central_api::ranked::ai::setup::DeckChanges;
use central_api::ranked::{Format, League};
use central_api::reports::hex;
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};
use std::collections::BTreeMap;

/// Decks a new league AI is dealt in each format, of those its league has.
const DEALT: usize = 3;

/// A league as its column holds it.
pub(crate) fn number(league: League) -> Result<i16, Error> {
    League::PLACED
        .iter()
        .position(|placed| *placed == league)
        .and_then(|at| i16::try_from(at).ok())
        .ok_or(Error::Rejected)
}

pub(crate) fn league_of(row: &QueryResult) -> Result<League, Error> {
    usize::try_from(get::<i16>(row, "league")?)
        .ok()
        .and_then(|at| League::PLACED.get(at).copied())
        .ok_or(Error::Unavailable)
}

fn effort_of(row: &QueryResult) -> Result<Effort, Error> {
    Effort::from_key(&get::<String>(row, "effort")?).ok_or(Error::Unavailable)
}

fn provider_of(row: &QueryResult) -> Result<Provider, Error> {
    Provider::from_key(&get::<String>(row, "provider")?).ok_or(Error::Unavailable)
}

/// A row of `ai_models`.
pub(crate) fn model_of(row: &QueryResult) -> Result<Model, Error> {
    let from = usize::try_from(get::<i16>(row, "from_league")?)
        .ok()
        .and_then(|at| League::PLACED.get(at).copied())
        .ok_or(Error::Unavailable)?;
    Ok(Model {
        key: get(row, "key")?,
        provider: provider_of(row)?,
        model: get(row, "model")?,
        label: get(row, "label")?,
        from,
        paths: get::<String>(row, "paths")?
            .split(',')
            .map(|path| Path::from_key(path).ok_or(Error::Unavailable))
            .collect::<Result<_, _>>()?,
        plays: get(row, "plays")?,
        substitute: get::<Option<i16>>(row, "substitute")?
            .map(u8::try_from)
            .transpose()
            .map_err(unavailable)?,
    })
}

/// A row of `ai_providers`.
pub(crate) fn limits_of(row: &QueryResult) -> Result<Limits, Error> {
    let cents = |name| -> Result<Option<u32>, Error> {
        get::<Option<i32>>(row, name)?
            .map(u32::try_from)
            .transpose()
            .map_err(unavailable)
    };
    Ok(Limits {
        provider: provider_of(row)?,
        subscription_daily: get::<Option<i16>>(row, "subscription_daily")?
            .map(u16::try_from)
            .transpose()
            .map_err(unavailable)?,
        subscription_at_once: u8::try_from(get::<i16>(row, "subscription_at_once")?)
            .map_err(unavailable)?,
        month_cents: cents("month_cents")?,
        day_cents: cents("day_cents")?,
    })
}

/// The columns of a way as its runner last reported it, of `p`.
const PATH: &str = "p.path, p.state, p.games_today, p.month_cents,
    floor(extract(epoch FROM p.until))::bigint AS until,
    floor(extract(epoch FROM p.seen_at))::bigint AS at";

fn path_of(row: &QueryResult) -> Result<PathLine, Error> {
    let small = |name| -> Result<Option<u32>, Error> {
        get::<Option<i32>>(row, name)?
            .map(u32::try_from)
            .transpose()
            .map_err(unavailable)
    };
    Ok(PathLine {
        path: Path::from_key(&get::<String>(row, "path")?).ok_or(Error::Unavailable)?,
        state: PathState::from_key(&get::<String>(row, "state")?),
        until: get(row, "until")?,
        games_today: small("games_today")?,
        month_cents: small("month_cents")?,
        at: get(row, "at")?,
    })
}

async fn models(db: &impl ConnectionTrait) -> Result<Vec<Model>, Error> {
    db.query_all_raw(statement(
        "SELECT * FROM central_identity.ai_models ORDER BY from_league, pg_catalog.lower(label), key",
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(model_of)
    .collect()
}

/// Everything about league AIs but the AIs themselves.
pub(super) async fn board(db: &impl ConnectionTrait) -> Result<Board, Error> {
    let decks = db
        .query_all_raw(statement(
            "SELECT league, format, count(*)::integer AS decks FROM central_identity.ai_league_decks
             GROUP BY league, format",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| {
            Ok((
                league_of(row)?,
                super::setup::format_of(row)?,
                u32::try_from(get::<i32>(row, "decks")?).map_err(unavailable)?,
            ))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let leagues = db
        .query_all_raw(statement(
            "SELECT l.league, l.players, l.effort, (SELECT count(*)::integer
               FROM central_identity.ai_league_players p WHERE p.league = l.league) AS present
             FROM central_identity.ai_leagues l ORDER BY l.league",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| {
            let league = league_of(row)?;
            Ok(LeagueLine {
                plan: LeaguePlan {
                    league,
                    players: u8::try_from(get::<i16>(row, "players")?).map_err(unavailable)?,
                    effort: effort_of(row)?,
                },
                present: u32::try_from(get::<i32>(row, "present")?).map_err(unavailable)?,
                decks: Format::ALL
                    .into_iter()
                    .map(|format| {
                        let held = decks
                            .iter()
                            .find(|(l, f, _)| (*l, *f) == (league, format))
                            .map_or(0, |(_, _, count)| *count);
                        (format, held)
                    })
                    .collect(),
            })
        })
        .collect::<Result<_, Error>>()?;
    // Each runner knows only what its own machine did: the newest word counts.
    let mut said = db
        .query_all_raw(statement(
            &format!(
                "SELECT DISTINCT ON (m.provider, p.path) m.provider, {PATH}
                 FROM central_identity.ai_paths p
                 JOIN central_identity.ai_league_players lp ON lp.account_id = p.account_id
                 JOIN central_identity.ai_models m ON m.key = lp.model
                 ORDER BY m.provider, p.path DESC, p.seen_at DESC"
            ),
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| Ok((provider_of(row)?, path_of(row)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let providers = db
        .query_all_raw(statement(
            "SELECT * FROM central_identity.ai_providers ORDER BY provider",
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| {
            let limits = limits_of(row)?;
            Ok(ProviderLine {
                limits,
                paths: said
                    .extract_if(.., |(provider, _)| *provider == limits.provider)
                    .map(|(_, line)| line)
                    .collect(),
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(Board {
        leagues,
        models: models(db).await?,
        providers,
    })
}

/// Every league AI's place.
pub(super) async fn seats(db: &impl ConnectionTrait) -> Result<Vec<(Uuid, SeatLine)>, Error> {
    let mut paths = db
        .query_all_raw(statement(
            &format!(
                "SELECT p.account_id, {PATH} FROM central_identity.ai_paths p ORDER BY p.path DESC"
            ),
            vec![],
        ))
        .await
        .map_err(unavailable)?
        .iter()
        .map(|row| Ok((get(row, "account_id")?, path_of(row)?)))
        .collect::<Result<Vec<(Uuid, PathLine)>, Error>>()?;
    db.query_all_raw(statement(
        &format!(
            "SELECT lp.*, (SELECT floor(extract(epoch FROM max(c.changed_at)))::bigint
               FROM central_identity.ai_mind_changes c WHERE c.account_id = lp.account_id) AS since,
               (SELECT count(DISTINCT x.match_id)::integer
                 FROM central_identity.ai_match_substitutes x
                 JOIN central_identity.ranked_matches m ON m.id = x.match_id
                 WHERE x.since >= {TODAY} AND lp.account_id IN (m.account_a, m.account_b)) AS others,
               (SELECT count(*)::integer FROM central_identity.ai_match_houses h
                 JOIN central_identity.ranked_matches m ON m.id = h.match_id
                 WHERE h.since >= {TODAY} AND lp.account_id IN (m.account_a, m.account_b)) AS house
             FROM central_identity.ai_league_players lp"
        ),
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        let account: Uuid = get(row, "account_id")?;
        Ok((
            account,
            SeatLine {
                plan: SeatPlan {
                    league: league_of(row)?,
                    model: get(row, "model")?,
                    start_elo: get(row, "start_elo")?,
                },
                named: get(row, "named")?,
                mind_since: get(row, "since")?,
                others_today: get::<i32>(row, "others")?.try_into().map_err(unavailable)?,
                house_today: get::<i32>(row, "house")?.try_into().map_err(unavailable)?,
                paths: paths
                    .extract_if(.., |(owner, _)| *owner == account)
                    .map(|(_, line)| line)
                    .collect(),
            },
        ))
    })
    .collect()
}

/// Apply one change in `tx`; only [`LeagueAdmin::Fill`] has an answer.
pub(super) async fn apply(
    store: &AccountStore,
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    request: &LeagueAdmin,
) -> Result<Option<AiAdminAnswer>, Error> {
    // One change of the leagues at a time: what a change reads of the
    // others' rows holds until it commits.
    tx.execute_raw(statement(
        "SELECT 1 FROM central_identity.ai_settings FOR UPDATE",
        vec![],
    ))
    .await
    .map_err(unavailable)?;
    // The account, or the key and the numbers, for the audit.
    let (account, detail) = match request {
        LeagueAdmin::Board => return Err(Error::Rejected),
        LeagueAdmin::SetModel { model } => {
            set_model(tx, actor, model).await?;
            read_again(tx).await?;
            (None, json(model)?)
        }
        LeagueAdmin::RemoveModel { key } => {
            remove_model(tx, key).await?;
            read_again(tx).await?;
            (None, json(&BTreeMap::from([("removed", key)]))?)
        }
        LeagueAdmin::SetLeague { plan } => {
            tx.execute_raw(statement(
                "UPDATE central_identity.ai_leagues SET players = $2, effort = $3,
                   changed_at = pg_catalog.clock_timestamp(), changed_by = $4 WHERE league = $1",
                vec![
                    number(plan.league)?.into(),
                    i16::from(plan.players).into(),
                    plan.effort.as_str().into(),
                    actor.into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
            (None, json(plan)?)
        }
        LeagueAdmin::SetLimits { limits } => {
            set_limits(tx, actor, limits).await?;
            read_again(tx).await?;
            (None, json(limits)?)
        }
        LeagueAdmin::Fill => return fill(store, tx, actor).await.map(Some),
        LeagueAdmin::SetSeat { account, seat } => {
            let account = Uuid::from_bytes(*account);
            set_seat(tx, actor, account, seat.as_ref()).await?;
            (Some(account), json(&BTreeMap::from([("seat", seat)]))?)
        }
    };
    minds_changed(tx, actor).await?;
    audit(tx, actor, Action::AiLeagueChanged, account, Some(detail)).await?;
    Ok(None)
}

async fn set_model(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    model: &Model,
) -> Result<(), Error> {
    if !model.valid() {
        return Err(Error::Rejected);
    }
    let paths: Vec<_> = model.paths.iter().map(|path| path.as_str()).collect();
    // The provider of a model never changes: its AIs' records would speak of
    // another one's.
    let done = tx
        .execute_raw(statement(
            "INSERT INTO central_identity.ai_models AS m
               (key, provider, model, label, from_league, paths, plays, substitute, changed_by)
             SELECT $1, $2, $3, $4, $5, $6, $7, $8, $9
             WHERE EXISTS (SELECT 1 FROM central_identity.ai_models x WHERE x.key = $1)
                OR (SELECT count(*) FROM central_identity.ai_models) < $10
             ON CONFLICT (key) DO UPDATE SET model = EXCLUDED.model, label = EXCLUDED.label,
               from_league = EXCLUDED.from_league, paths = EXCLUDED.paths, plays = EXCLUDED.plays,
               substitute = EXCLUDED.substitute, changed_at = pg_catalog.clock_timestamp(),
               changed_by = EXCLUDED.changed_by WHERE m.provider = EXCLUDED.provider",
            vec![
                model.key.clone().into(),
                model.provider.as_str().into(),
                model.model.clone().into(),
                model.label.clone().into(),
                number(model.from)?.into(),
                paths.join(",").into(),
                model.plays.into(),
                model.substitute.map(i16::from).into(),
                actor.into(),
                i64::try_from(MAX_MODELS).map_err(unavailable)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    if done.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    // What stands beside the name is the model's label everywhere.
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_players p SET label = $2
         FROM central_identity.ai_league_players lp
         WHERE lp.account_id = p.account_id AND lp.model = $1 AND p.label <> $2",
        vec![model.key.clone().into(), model.label.clone().into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

async fn remove_model(tx: &DatabaseTransaction, key: &str) -> Result<(), Error> {
    let gone = tx
        .execute_raw(statement(
            "DELETE FROM central_identity.ai_models m WHERE m.key = $1
               AND NOT EXISTS (SELECT 1 FROM central_identity.ai_league_players p WHERE p.model = m.key)",
            vec![key.into()],
        ))
        .await
        .map_err(unavailable)?;
    if gone.rows_affected() == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}

async fn set_limits(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    limits: &Limits,
) -> Result<(), Error> {
    let cents = |cents: Option<u32>| cents.map(i32::try_from).transpose().map_err(unavailable);
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_providers SET subscription_daily = $2,
           subscription_at_once = $3, month_cents = $4, day_cents = $5,
           changed_at = pg_catalog.clock_timestamp(), changed_by = $6 WHERE provider = $1",
        vec![
            limits.provider.as_str().into(),
            limits
                .subscription_daily
                .map(i16::try_from)
                .transpose()
                .map_err(unavailable)?
                .into(),
            i16::from(limits.subscription_at_once).into(),
            cents(limits.month_cents)?.into(),
            cents(limits.day_cents)?.into(),
            actor.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Let every league AI's runner read its setup again: a model's ways, the
/// substitutes and the limits stand in each of them.
async fn read_again(tx: &DatabaseTransaction) -> Result<(), Error> {
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_setups s SET revision = revision + 1
         FROM central_identity.ai_league_players lp WHERE lp.account_id = s.account_id",
        vec![],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Write down every league AI whose model or effort is not what its newest
/// line says, and let its runner read the setup again: from here on it plays
/// its first games anew.
async fn minds_changed(tx: &DatabaseTransaction, actor: Option<Uuid>) -> Result<(), Error> {
    let changed = tx
        .query_all_raw(statement(
            "INSERT INTO central_identity.ai_mind_changes (account_id, model, effort, changed_by)
             SELECT lp.account_id, m.model, l.effort, $1
             FROM central_identity.ai_league_players lp
             JOIN central_identity.ai_models m ON m.key = lp.model
             JOIN central_identity.ai_leagues l ON l.league = lp.league
             WHERE (m.model, l.effort) IS DISTINCT FROM (SELECT ROW(c.model, c.effort)
               FROM central_identity.ai_mind_changes c WHERE c.account_id = lp.account_id
               ORDER BY c.id DESC LIMIT 1)
             RETURNING account_id",
            vec![actor.into()],
        ))
        .await
        .map_err(unavailable)?;
    for row in changed {
        touch(tx, get(&row, "account_id")?).await?;
    }
    Ok(())
}

/// Give the AI a place, change it or take it away. A new place, another
/// league and another start set its ratings again.
async fn set_seat(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    seat: Option<&SeatPlan>,
) -> Result<(), Error> {
    let (kind, _) = lock(tx, account).await?;
    idle(tx, account).await?;
    if kind != "model" {
        return Err(Error::Rejected);
    }
    let Some(seat) = seat else {
        // Its rating stays, and holds the rank anybody's would; one that only a
        // league AI may be set to comes down to what others may.
        tx.execute_raw(statement(
            "DELETE FROM central_identity.ai_league_players WHERE account_id = $1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
        for (_, rating) in by_hand::ratings(tx)
            .await?
            .into_iter()
            .filter(|(owner, rating)| *owner == account && rating.elo > MAX_HAND_ELO)
        {
            by_hand::set(tx, actor, account, rating.format, MAX_HAND_ELO, false).await?;
        }
        return touch(tx, account).await;
    };
    let before = tx
        .query_one_raw(statement(
            "SELECT league, start_elo FROM central_identity.ai_league_players WHERE account_id = $1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
    let league = number(seat.league)?;
    let same = match &before {
        Some(row) => {
            get::<i16>(row, "league")? == league && get::<i32>(row, "start_elo")? == seat.start_elo
        }
        None => false,
    };
    // An AI that plays already has its name.
    place(tx, account, seat, before.is_none()).await?;
    if !same {
        for format in Format::ALL {
            by_hand::set(tx, actor, account, format, seat.start_elo, before.is_none()).await?;
        }
    }
    touch(tx, account).await
}

/// Write the place itself; `Conflict` for a model that is not here or does
/// not play so low.
async fn place(
    tx: &DatabaseTransaction,
    account: Uuid,
    seat: &SeatPlan,
    named: bool,
) -> Result<(), Error> {
    if !seat.valid() {
        return Err(Error::Rejected);
    }
    let done = tx
        .execute_raw(statement(
            "WITH fit AS (SELECT m.key, m.label FROM central_identity.ai_models m
               WHERE m.key = $3 AND m.from_league <= $2),
             labelled AS (UPDATE central_identity.ai_players p SET label = fit.label FROM fit
               WHERE p.account_id = $1)
             INSERT INTO central_identity.ai_league_players (account_id, league, model, start_elo, named)
             SELECT $1, $2, fit.key, $4, $5 FROM fit
             ON CONFLICT (account_id) DO UPDATE SET league = EXCLUDED.league,
               model = EXCLUDED.model, start_elo = EXCLUDED.start_elo",
            vec![
                account.into(),
                number(seat.league)?.into(),
                seat.model.clone().into(),
                seat.start_elo.into(),
                named.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    if done.rows_affected() == 1 {
        Ok(())
    } else {
        Err(Error::Conflict)
    }
}

/// Where the `at`th of `of` AIs of a league starts: spread evenly over the
/// league's own points.
fn start(league: League, at: u32, of: u32) -> Result<i32, Error> {
    let ladder = by_hand::ladder()?;
    let points = |league: League| {
        ladder
            .iter()
            .filter(|(rank, _)| rank.league == league)
            .map(|(_, elo)| *elo)
            .min()
            .ok_or(Error::Rejected)
    };
    let low = points(league)?;
    let above = LEAGUES.iter().find(|next| **next > league);
    let high = above.map_or(Ok(MAX_LEAGUE_ELO), |next| points(*next))?;
    let step = |n: u32| i32::try_from(n).map_err(unavailable);
    Ok(low + (high - low) * step(at + 1)? / step(of.max(at + 1) + 1)?)
}

/// Create the AIs the leagues still miss, and deal decks.
async fn fill(
    store: &AccountStore,
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
) -> Result<AiAdminAnswer, Error> {
    let board = board(tx).await?;
    let mut created = 0;
    for line in &board.leagues {
        for at in line.present..u32::from(line.plan.players) {
            let model = next_model(tx, line.plan.league).await?;
            let seat = SeatPlan {
                league: line.plan.league,
                model: model.key.clone(),
                start_elo: start(line.plan.league, at, u32::from(line.plan.players))?,
            };
            create(store, tx, actor, &model, &seat).await?;
            created += 1;
        }
    }
    minds_changed(tx, actor).await?;
    let decks = deal(tx, actor).await?;
    if created > 0 || decks > 0 {
        let detail = json(&BTreeMap::from([("created", created), ("decks", decks)]))?;
        audit(tx, actor, Action::AiLeagueChanged, None, Some(detail)).await?;
    }
    Ok(AiAdminAnswer::Filled { created, decks })
}

/// The model the league's next AI takes: of those that may play there, one
/// that plays there least, and least at all.
async fn next_model(tx: &DatabaseTransaction, league: League) -> Result<Model, Error> {
    let row = tx
        .query_one_raw(statement(
            "SELECT m.* FROM central_identity.ai_models m
             WHERE m.plays AND m.from_league <= $1
             ORDER BY (SELECT count(*) FROM central_identity.ai_league_players p
                 WHERE p.model = m.key AND p.league = $1),
               (SELECT count(*) FROM central_identity.ai_league_players p WHERE p.model = m.key),
               m.from_league DESC, m.key LIMIT 1",
            vec![number(league)?.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Conflict)?;
    model_of(&row)
}

/// One new league AI: switched off, with a working name nobody plays under.
async fn create(
    store: &AccountStore,
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    model: &Model,
    seat: &SeatPlan,
) -> Result<(), Error> {
    let settings = AiPlayerSettings {
        kind: AiKind::Model,
        profile: format!("model:{}", model.key),
        label: model.label.clone(),
        max_games: 1,
        daily_games: None,
        display_name: format!(
            "Neu-{}",
            hex(&crate::accounts::Token::generate()?.to_secret_bytes()[..4])
        ),
    };
    let (account, _) = make(store, tx, actor, &settings, None).await?;
    let account = Uuid::from_bytes(account);
    place(tx, account, seat, false).await?;
    for format in Format::ALL {
        by_hand::set(tx, actor, account, format, seat.start_elo, true).await?;
    }
    super::setup::write_rules(
        tx,
        actor,
        account,
        Some(&DeckChanges {
            after_loss: 1,
            after_drop: 3,
            colours: None,
            sets: vec![],
            forbidden: vec![],
        }),
    )
    .await?;
    ask_names(tx, account).await
}

/// Let the AI's runner ask its model for names; those proposed before go.
pub(super) async fn ask_names(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    touch(tx, account).await?;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_names (account_id, wanted) VALUES ($1, true)
         ON CONFLICT (account_id) DO UPDATE SET wanted = true, ideas = '[]'",
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// Give each league AI without a deck in a format some of its league's,
/// drawn so that the league's AIs hold different ones: those held least
/// first, and by chance among them.
async fn deal(tx: &DatabaseTransaction, actor: Option<Uuid>) -> Result<u32, Error> {
    let needy = tx
        .query_all_raw(statement(
            "SELECT lp.account_id, lp.league, f.format FROM central_identity.ai_league_players lp
             CROSS JOIN (VALUES ('standard'), ('highlander'), ('commander')) f(format)
             WHERE NOT EXISTS (SELECT 1 FROM central_identity.ai_decks d
               WHERE d.account_id = lp.account_id AND d.format = f.format AND d.removed_at IS NULL)
             ORDER BY lp.league, lp.account_id, f.format",
            vec![],
        ))
        .await
        .map_err(unavailable)?;
    let mut dealt = 0;
    for row in needy {
        let account: Uuid = get(&row, "account_id")?;
        let format = super::setup::format_of(&row)?;
        let found = tx
            .query_all_raw(statement(
                "SELECT k.name, k.cards::text AS cards, k.reserve::text AS reserve
                 FROM central_identity.ai_league_decks k
                 WHERE k.league = $1 AND k.format = $2
                 ORDER BY (SELECT count(*) FROM central_identity.ai_decks d
                     JOIN central_identity.ai_league_players lp ON lp.account_id = d.account_id
                     WHERE d.format = k.format AND d.name = k.name AND lp.league = k.league
                       AND d.removed_at IS NULL),
                   pg_catalog.random() LIMIT $3",
                vec![
                    get::<i16>(&row, "league")?.into(),
                    format.as_str().into(),
                    i64::try_from(DEALT).map_err(unavailable)?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        for deck in &found {
            let cards: Vec<DeckCard> = parsed(deck, "cards")?;
            let reserve: Vec<DeckCard> = parsed(deck, "reserve")?;
            let name: String = get(deck, "name")?;
            let id = decks::give(tx, actor, account, format, &name, &cards).await?;
            decks::set_reserve(tx, id, &reserve).await?;
            dealt += 1;
        }
    }
    Ok(dealt)
}

/// Keep a league's ready deck, for the operator's plan: one of the same name
/// is replaced; decks dealt from it stay as they are.
///
/// # Errors
/// Storage failure.
pub(super) async fn keep_deck(
    tx: &DatabaseTransaction,
    league: League,
    format: Format,
    name: &str,
    cards: &[DeckCard],
    reserve: &[DeckCard],
) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_league_decks (league, format, name, cards, reserve)
         VALUES ($1, $2, $3, $4::jsonb, $5::jsonb)
         ON CONFLICT (league, format, name) DO UPDATE SET cards = EXCLUDED.cards,
           reserve = EXCLUDED.reserve",
        vec![
            number(league)?.into(),
            format.as_str().into(),
            name.into(),
            json(&cards)?.into(),
            json(&reserve)?.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leagues_ais_start_spread_over_it() {
        let starts =
            |league, of| -> Vec<i32> { (0..of).map(|at| start(league, at, of).unwrap()).collect() };
        assert_eq!(starts(League::Platinum, 4), [1872, 1904, 1936, 1968]);
        assert_eq!(starts(League::Champion, 2), [2560, 2630]);
        // One more than planned still starts inside.
        assert!(start(League::Diamond, 7, 4).unwrap() < 2240);
        assert_eq!(number(League::Platinum).unwrap(), 6);
        assert_eq!(number(League::Champion).unwrap(), 10);
    }
}
