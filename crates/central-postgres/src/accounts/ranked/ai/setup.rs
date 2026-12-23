//! What a runner reads of its AI's setup at Central and reports about it
//! (`docs/ai-players.md` §11). Everything here is the account's own: a deck of
//! another account is not there for it.
use super::{Error, column, statement, unavailable};
use crate::accounts::ai::TODAY;
use crate::accounts::ai::setup::decks::{Author, held, replace};
use crate::accounts::ai::setup::{format_of, json, parsed, rules_of};
use central_api::ranked::ai::list::{DeckCard, moved};
use central_api::ranked::ai::setup::{
    Allowance, DeckCheck, DeckList, MAX_DECKS, MAX_TEMPLATES, MAX_TEMPLATES_A_REPORT, Problem,
    Setup, SetupDeck, Template, Verdict, valid_minds, valid_note,
};
use central_api::ranked::{Format, Id, ai::Response};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// The AI's setup, and the note that its runner has read it.
pub(super) async fn setup(
    db: &DatabaseTransaction,
    me: Uuid,
    kind: &str,
) -> Result<Response, Error> {
    // First its own row: a change under way is waited for, and what follows
    // reads the setup this revision names.
    let row = db
        .query_one_raw(statement(
            "INSERT INTO central_identity.ai_setups AS s (account_id, read_revision, read_at)
             VALUES ($1, 1, pg_catalog.clock_timestamp())
             ON CONFLICT (account_id) DO UPDATE SET read_revision = s.revision,
               read_at = pg_catalog.clock_timestamp()
             RETURNING revision, cards_per_day, colours, card_sets::text AS card_sets,
               forbidden::text AS forbidden",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let decks = db
        .query_all_raw(statement(
            "SELECT id, version, format, name, in_draw FROM central_identity.ai_decks
             WHERE account_id = $1 AND removed_at IS NULL ORDER BY id",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?;
    // The prompt and the rules leave Central for a language model alone.
    let model = kind == "model";
    let guidance = if model {
        db.query_one_raw(statement(
            "SELECT body FROM central_identity.ai_guidance WHERE account_id = $1
             ORDER BY version DESC LIMIT 1",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .map(|row| column::<Option<String>>(&row, "body"))
        .transpose()?
        .flatten()
    } else {
        None
    };
    let changes = match rules_of(&row)? {
        Some(rules) if model => Some(Allowance {
            left_today: left_today(db, me, rules.cards_per_day).await?,
            rules,
        }),
        _ => None,
    };
    let mut drawn = Vec::new();
    for deck in &decks {
        if column(deck, "in_draw")? {
            drawn.push(setup_deck(deck)?);
        }
    }
    Ok(Response::Setup {
        setup: Setup {
            revision: column(&row, "revision")?,
            decks_here: !decks.is_empty(),
            decks: drawn,
            guidance,
            changes,
        },
    })
}

fn setup_deck(row: &QueryResult) -> Result<SetupDeck, Error> {
    Ok(SetupDeck {
        id: column::<Uuid>(row, "id")?.into_bytes(),
        version: u32::try_from(column::<i32>(row, "version")?).map_err(unavailable)?,
        format: format_of(row)?,
        name: column(row, "name")?,
    })
}

/// How many of `daily` cards the model has not changed yet today.
async fn left_today(db: &DatabaseTransaction, me: Uuid, daily: u8) -> Result<u8, Error> {
    let row = db
        .query_one_raw(statement(
            &format!(
                "SELECT COALESCE(sum(v.moved), 0)::bigint AS moved
                 FROM central_identity.ai_deck_versions v
                 JOIN central_identity.ai_decks d ON d.id = v.deck_id
                 WHERE d.account_id = $1 AND v.author = 'model' AND v.created_at >= {TODAY}"
            ),
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    let moved = column::<i64>(&row, "moved")?;
    Ok(u8::try_from(i64::from(daily).saturating_sub(moved).max(0)).unwrap_or(0))
}

fn list(row: &QueryResult) -> Result<DeckList, Error> {
    Ok(DeckList {
        deck: setup_deck(row)?,
        cards: parsed(row, "cards")?,
    })
}

/// One version of one of the account's decks.
pub(super) async fn deck(
    db: &DatabaseTransaction,
    me: Uuid,
    deck: Id,
    version: u32,
) -> Result<Response, Error> {
    let found = db
        .query_one_raw(statement(
            "SELECT d.id, v.version, d.format, d.name, v.cards::text AS cards
             FROM central_identity.ai_decks d
             JOIN central_identity.ai_deck_versions v ON v.deck_id = d.id
             WHERE d.account_id = $1 AND d.id = $2 AND v.version = $3",
            vec![
                me.into(),
                Uuid::from_bytes(deck).into(),
                i32::try_from(version).map_err(|_| Error::Rejected)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    Ok(Response::Deck {
        list: found.as_ref().map(list).transpose()?,
    })
}

/// The account's deck with this commitment, resting and removed ones too,
/// and one that a later check names otherwise or refuses: a match under way
/// is bound to the commitment it began with.
pub(super) async fn recall(
    db: &DatabaseTransaction,
    me: Uuid,
    format: Format,
    commitment: [u8; 32],
) -> Result<Response, Error> {
    let found = db
        .query_one_raw(statement(
            "SELECT d.id, v.version, d.format, d.name, v.cards::text AS cards
             FROM central_identity.ai_deck_versions v
             JOIN central_identity.ai_decks d ON d.id = v.deck_id
             WHERE (v.commitment = $3 OR $3 = ANY(v.earlier))
               AND d.account_id = $1 AND d.format = $2
             ORDER BY d.id DESC, v.version DESC LIMIT 1",
            vec![
                me.into(),
                format.as_str().into(),
                commitment.to_vec().into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    Ok(Response::Deck {
        list: found.as_ref().map(list).transpose()?,
    })
}

/// Keep what the host's check says about versions of the account's decks. A
/// version that is not the account's is passed over: it left meanwhile.
pub(super) async fn checked(
    db: &DatabaseTransaction,
    me: Uuid,
    checks: &[DeckCheck],
) -> Result<Response, Error> {
    if checks.len() > MAX_DECKS || !checks.iter().all(DeckCheck::valid) {
        return Err(Error::Rejected);
    }
    for check in checks {
        let (commitment, problems) = match &check.verdict {
            Verdict::Passed { commitment } => (Some(commitment.to_vec()), None),
            Verdict::Refused { problems } => (None, Some(json(problems)?)),
        };
        db.execute_raw(statement(
            "UPDATE central_identity.ai_deck_versions v SET commitment = $4,
               earlier = CASE WHEN v.commitment <> COALESCE($4::bytea, '')
                 THEN (v.earlier || v.commitment)[GREATEST(1, pg_catalog.cardinality(v.earlier) - 6):]
                 ELSE v.earlier END,
               problems = $5::jsonb, checked_at = pg_catalog.clock_timestamp()
             FROM central_identity.ai_decks d
             WHERE d.id = v.deck_id AND d.account_id = $1 AND v.deck_id = $2 AND v.version = $3",
            vec![
                me.into(),
                Uuid::from_bytes(check.deck).into(),
                i32::try_from(check.version)
                    .map_err(|_| Error::Rejected)?
                    .into(),
                commitment.into(),
                problems.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(Response::Noted)
}

/// A language model's change of one of its own decks; the caller holds the
/// AI's row, so two changes cannot share what is left of today.
///
/// # Errors
/// `Rejected` where it may change nothing, for a forbidden card, a deck that
/// is not its own and a list out of bounds; `Busy` over today's cards;
/// `Conflict` where another version is in force; storage failure.
pub(super) async fn change(
    db: &DatabaseTransaction,
    me: Uuid,
    kind: &str,
    deck: Id,
    base: u32,
    cards: &[DeckCard],
    note: &str,
) -> Result<Response, Error> {
    if kind != "model" || !valid_note(note) {
        return Err(Error::Rejected);
    }
    let rules = db
        .query_one_raw(statement(
            "SELECT cards_per_day, colours, card_sets::text AS card_sets, forbidden::text AS forbidden
             FROM central_identity.ai_setups WHERE account_id = $1",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .map(|row| rules_of(&row))
        .transpose()?
        .flatten()
        .ok_or(Error::Rejected)?;
    let now = held(db, Uuid::from_bytes(deck))
        .await?
        .filter(|held| held.account == me && held.in_draw)
        .ok_or(Error::Conflict)?;
    if i64::from(base) != i64::from(now.version) {
        return Err(Error::Conflict);
    }
    let count = moved(&now.cards, cards);
    if count == 0 || !rules.allows(cards) {
        return Err(Error::Rejected);
    }
    if count > u32::from(left_today(db, me, rules.cards_per_day).await?) {
        return Err(Error::Busy);
    }
    let version = replace(db, &now, cards, Author::Model(note)).await?;
    Ok(Response::Changed {
        version: u32::try_from(version).map_err(unavailable)?,
    })
}

/// Replace the minds this runner can fly.
pub(super) async fn announce(
    db: &DatabaseTransaction,
    me: Uuid,
    minds: &[String],
) -> Result<Response, Error> {
    if !valid_minds(minds) {
        return Err(Error::Rejected);
    }
    db.execute_raw(statement(
        "DELETE FROM central_identity.ai_minds WHERE account_id = $1",
        vec![me.into()],
    ))
    .await
    .map_err(unavailable)?;
    for mind in minds {
        db.execute_raw(statement(
            "INSERT INTO central_identity.ai_minds (account_id, profile) VALUES ($1, $2)",
            vec![me.into(), mind.clone().into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(Response::Noted)
}

/// Keep ready-made decks of a runner's build; those not named for 30 days
/// go. A deck belongs to the AI whose runner named it first, and only that
/// one's runners keep it up to date.
///
/// # Errors
/// `Rejected` for reports out of bounds; `Busy` when a format is full;
/// storage failure.
pub(super) async fn templates(
    db: &DatabaseTransaction,
    me: Uuid,
    templates: &[Template],
) -> Result<Response, Error> {
    if templates.len() > MAX_TEMPLATES_A_REPORT || !templates.iter().all(Template::valid) {
        return Err(Error::Rejected);
    }
    db.execute_raw(statement(
        "DELETE FROM central_identity.ai_templates
         WHERE seen_at < pg_catalog.clock_timestamp() - interval '30 days'",
        vec![],
    ))
    .await
    .map_err(unavailable)?;
    for template in templates {
        // Another's is counted as done: its first runner looks after it.
        let row = db
            .query_one_raw(statement(
                "WITH kept AS (
                   INSERT INTO central_identity.ai_templates AS t
                     (format, source, key, name, cards, account_id)
                   SELECT $1, $2, $3, $4, $5::jsonb, $7
                   WHERE (SELECT count(*) FROM central_identity.ai_templates x
                     WHERE x.format = $1 AND (x.source, x.key) <> ($2, $3)) < $6
                   ON CONFLICT (format, source, key) DO UPDATE SET name = EXCLUDED.name,
                     cards = EXCLUDED.cards, seen_at = pg_catalog.clock_timestamp()
                     WHERE t.account_id = EXCLUDED.account_id
                   RETURNING 1)
                 SELECT EXISTS (SELECT 1 FROM kept) OR EXISTS (
                   SELECT 1 FROM central_identity.ai_templates x
                   WHERE x.format = $1 AND x.source = $2 AND x.key = $3) AS kept",
                vec![
                    template.format.as_str().into(),
                    template.source.as_str().into(),
                    template.key.clone().into(),
                    template.name.clone().into(),
                    json(&template.cards)?.into(),
                    i64::try_from(MAX_TEMPLATES).map_err(unavailable)?.into(),
                    me.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Unavailable)?;
        if !column::<bool>(&row, "kept")? {
            return Err(Error::Busy);
        }
    }
    Ok(Response::Noted)
}

/// Keep why the AI makes no offers, or that nothing is wrong.
pub(super) async fn report(
    db: &DatabaseTransaction,
    me: Uuid,
    problem: Option<Problem>,
) -> Result<Response, Error> {
    let key = problem.map(Problem::as_str);
    db.execute_raw(statement(
        "INSERT INTO central_identity.ai_setups AS s (account_id, problem, problem_at)
         VALUES ($1, $2, CASE WHEN $2::text IS NULL THEN NULL ELSE pg_catalog.clock_timestamp() END)
         ON CONFLICT (account_id) DO UPDATE SET problem = EXCLUDED.problem,
           problem_at = EXCLUDED.problem_at",
        vec![me.into(), key.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(Response::Noted)
}
