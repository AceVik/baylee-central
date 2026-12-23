//! What a league AI's runner reads about its model and says about the ways to
//! it, and the names a language model proposes (`docs/ai-players.md` §13).
use super::{Error, column, statement, unavailable};
use crate::accounts::ai::league::{league_of, limits_of, model_of};
use crate::accounts::ai::setup::json;
use central_api::ranked::ai::Response;
use central_api::ranked::ai::league::{
    Effort, Limits, Mind, NameIdea, NameVerdict, PathReport, Seat, valid_paths,
};
use central_api::ranked::ai::name::{alike, kept, valid_names, verdict};
use sea_orm::{ConnectionTrait, DatabaseTransaction, prelude::Uuid};

/// What the account plays with, none for one without a place in a league.
pub(super) async fn seat(db: &DatabaseTransaction, me: Uuid) -> Result<Option<Seat>, Error> {
    let Some(row) = db
        .query_one_raw(statement(
            "SELECT lp.league, l.effort, m.* FROM central_identity.ai_league_players lp
             JOIN central_identity.ai_leagues l ON l.league = lp.league
             JOIN central_identity.ai_models m ON m.key = lp.model
             WHERE lp.account_id = $1",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
    else {
        return Ok(None);
    };
    let own = model_of(&row)?;
    let effort = Effort::from_key(&column::<String>(&row, "effort")?).ok_or(Error::Unavailable)?;
    // Whoever only finishes a match thinks briefly: it is to end it well, not
    // to win it for the league.
    let mut substitutes = Vec::new();
    for row in db
        .query_all_raw(statement(
            "SELECT * FROM central_identity.ai_models
             WHERE substitute IS NOT NULL AND key <> $1 ORDER BY substitute, key",
            vec![own.key.clone().into()],
        ))
        .await
        .map_err(unavailable)?
    {
        let model = model_of(&row)?;
        substitutes.push(Mind {
            provider: model.provider,
            model: model.model,
            effort: Effort::Low,
            paths: model.paths,
        });
    }
    let mut limits: Vec<Limits> = Vec::new();
    for row in db
        .query_all_raw(statement(
            "SELECT * FROM central_identity.ai_providers ORDER BY provider",
            vec![],
        ))
        .await
        .map_err(unavailable)?
    {
        let limit = limits_of(&row)?;
        if limit.provider == own.provider
            || substitutes.iter().any(|m| m.provider == limit.provider)
        {
            limits.push(limit);
        }
    }
    Ok(Some(Seat {
        league: league_of(&row)?,
        mind: Mind {
            provider: own.provider,
            model: own.model,
            effort,
            paths: own.paths,
        },
        substitutes,
        limits,
    }))
}

/// Keep how the ways to the account's own model stand.
///
/// # Errors
/// `Rejected` for an account without a place in a league and for a report
/// out of bounds; storage failure.
pub(super) async fn paths(
    db: &DatabaseTransaction,
    me: Uuid,
    paths: &[PathReport],
) -> Result<Response, Error> {
    if !valid_paths(paths) {
        return Err(Error::Rejected);
    }
    for report in paths {
        let written = db
            .execute_raw(statement(
                "INSERT INTO central_identity.ai_paths AS p
                   (account_id, path, state, until, games_today, month_cents)
                 SELECT lp.account_id, $2, $3, pg_catalog.to_timestamp($4::bigint), $5, $6
                 FROM central_identity.ai_league_players lp WHERE lp.account_id = $1
                 ON CONFLICT (account_id, path) DO UPDATE SET state = EXCLUDED.state,
                   until = EXCLUDED.until, games_today = EXCLUDED.games_today,
                   month_cents = EXCLUDED.month_cents, seen_at = pg_catalog.clock_timestamp()",
                vec![
                    me.into(),
                    report.path.as_str().into(),
                    report.state.as_str().into(),
                    report.until.into(),
                    small(report.games_today)?.into(),
                    small(report.month_cents)?.into(),
                ],
            ))
            .await
            .map_err(unavailable)?;
        if written.rows_affected() != 1 {
            return Err(Error::Rejected);
        }
    }
    Ok(Response::Noted)
}

fn small(number: Option<u32>) -> Result<Option<i32>, Error> {
    number
        .map(i32::try_from)
        .transpose()
        .map_err(|_| Error::Rejected)
}

/// Whether somebody else has this name, or one a reader would take for it.
/// Asked of the names that begin or end alike, so that no name of a person
/// is weighed one by one for every proposal.
async fn taken(db: &DatabaseTransaction, me: Uuid, name: &str) -> Result<bool, Error> {
    let rows = db
        .query_all_raw(statement(
            "SELECT DISTINCT a.display_name FROM central_identity.accounts a
             WHERE a.display_name IS NOT NULL AND a.id <> $1
               AND pg_catalog.char_length(a.display_name) BETWEEN $2 AND $3",
            vec![
                me.into(),
                i32::try_from(name.len().saturating_sub(5))
                    .map_err(unavailable)?
                    .into(),
                i32::try_from(name.len() + 5).map_err(unavailable)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    for row in rows {
        if alike(name, &column::<String>(&row, "display_name")?) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Keep the names the account's model proposed, each with what Central says
/// about it, and ask no more. A refusal never says whose name one is like.
///
/// # Errors
/// `Rejected` where no names are wanted and for a list out of bounds;
/// storage failure.
pub(super) async fn names(
    db: &DatabaseTransaction,
    me: Uuid,
    names: &[String],
) -> Result<Response, Error> {
    if !valid_names(names) {
        return Err(Error::Rejected);
    }
    let wanted = db
        .query_one_raw(statement(
            "SELECT 1 AS one FROM central_identity.ai_setups s
             JOIN central_identity.ai_players p ON p.account_id = s.account_id
             WHERE s.account_id = $1 AND s.name_wanted AND p.kind = 'model'",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .is_some();
    if !wanted {
        return Err(Error::Rejected);
    }
    let mut labels = Vec::new();
    for row in db
        .query_all_raw(statement(
            "SELECT key, label FROM central_identity.ai_models",
            vec![],
        ))
        .await
        .map_err(unavailable)?
    {
        labels.push(column::<String>(&row, "key")?);
        labels.push(column::<String>(&row, "label")?);
    }
    let mut ideas: Vec<NameIdea> = Vec::with_capacity(names.len());
    for name in names {
        let name = name.trim();
        let mut said = verdict(name, labels.iter().map(String::as_str));
        if said == NameVerdict::Fine
            && (ideas.iter().any(|idea| alike(&idea.name, name)) || taken(db, me, name).await?)
        {
            said = NameVerdict::Taken;
        }
        ideas.push(kept(name, said));
    }
    db.execute_raw(statement(
        "UPDATE central_identity.ai_setups SET name_wanted = false, names = $2::jsonb
         WHERE account_id = $1",
        vec![me.into(), json(&ideas)?.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(Response::Noted)
}
