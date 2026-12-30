//! What a runner reads of its AI's setup at Central and reports about it
//! (`docs/play/ai-setup.md` §11). Everything here is the account's own: a deck of
//! another account is not there for it.
use super::super::league::exchanges;
use super::{Error, column, statement, unavailable};
use crate::accounts::ai::setup::decks::{Author, RESERVE, held, replace, set_reserve};
use crate::accounts::ai::setup::{format_of, json, parsed, rules_of};
use central_api::ranked::ai::list::{DeckCard, moved};
use central_api::ranked::ai::setup::{
    DeckCheck, DeckList, MAX_DECKS, MAX_REPAIRS, MAX_TEMPLATES, MAX_TEMPLATES_A_REPORT, Problem,
    Setup, SetupDeck, Template, Verdict, repairs, reserve_after, valid_minds, valid_note,
};
use central_api::ranked::{Format, Id, ai::Response};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

/// Most cards one repair names as not allowed any more.
const MAX_BANNED: usize = 64;

/// The columns [`rules_of`] reads of the setup `s`, before [`RULES_FROM`].
const RULES: &str = "SELECT x.after_loss, x.after_drop, s.colours, s.card_sets::text AS card_sets,
   s.forbidden::text AS forbidden";
const RULES_FROM: &str = "FROM central_identity.ai_setups s
   LEFT JOIN central_identity.ai_exchange_rules x ON x.account_id = s.account_id";

/// The AI's setup, and the note that its runner has read it.
pub(super) async fn setup(
    db: &DatabaseTransaction,
    me: Uuid,
    kind: &str,
) -> Result<Response, Error> {
    // First its own row: a change under way is waited for, and what follows
    // reads the setup this revision names.
    let revision: i64 = db
        .query_one_raw(statement(
            "INSERT INTO central_identity.ai_setups AS s (account_id, read_revision, read_at)
             VALUES ($1, 1, pg_catalog.clock_timestamp())
             ON CONFLICT (account_id) DO UPDATE SET read_revision = s.revision,
               read_at = pg_catalog.clock_timestamp()
             RETURNING revision",
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)
        .and_then(|row| column(&row, "revision"))?;
    let row = db
        .query_one_raw(statement(
            &format!(
                "{RULES}, COALESCE(n.wanted, false) AS name_wanted {RULES_FROM}
             LEFT JOIN central_identity.ai_names n ON n.account_id = s.account_id
             WHERE s.account_id = $1"
            ),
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
    let changes = rules_of(&row)?.filter(|_| model);
    let mut drawn = Vec::new();
    for deck in &decks {
        if column(deck, "in_draw")? {
            let mut line = setup_deck(deck)?;
            if let Some(rules) = &changes {
                line.exchanges = exchanges(db, me, column(deck, "id")?, rules).await?;
            }
            drawn.push(line);
        }
    }
    Ok(Response::Setup {
        setup: Setup {
            revision,
            decks_here: !decks.is_empty(),
            decks: drawn,
            guidance,
            changes,
            seat: super::minds::seat(db, me).await?.map(Box::new),
            name_wanted: model && column(&row, "name_wanted")?,
        },
    })
}

fn setup_deck(row: &QueryResult) -> Result<SetupDeck, Error> {
    Ok(SetupDeck {
        id: column::<Uuid>(row, "id")?.into_bytes(),
        version: u32::try_from(column::<i32>(row, "version")?).map_err(unavailable)?,
        format: format_of(row)?,
        name: column(row, "name")?,
        exchanges: 0,
    })
}

fn list(row: &QueryResult) -> Result<DeckList, Error> {
    Ok(DeckList {
        deck: setup_deck(row)?,
        cards: parsed(row, "cards")?,
        reserve: parsed(row, "reserve")?,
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
            &format!(
                "SELECT d.id, v.version, d.format, d.name, v.cards::text AS cards,
                   {RESERVE}::text AS reserve
                 FROM central_identity.ai_decks d
                 JOIN central_identity.ai_deck_versions v ON v.deck_id = d.id
                 WHERE d.account_id = $1 AND d.id = $2 AND v.version = $3"
            ),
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
            &format!(
                "SELECT d.id, v.version, d.format, d.name, v.cards::text AS cards,
                   {RESERVE}::text AS reserve
                 FROM central_identity.ai_deck_versions v
                 JOIN central_identity.ai_decks d ON d.id = v.deck_id
                 WHERE (v.commitment = $3 OR $3 = ANY(v.earlier))
                   AND d.account_id = $1 AND d.format = $2
                 ORDER BY d.id DESC, v.version DESC LIMIT 1"
            ),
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

/// A language model's change of one of its own decks.
pub(super) struct Change<'a> {
    pub(super) deck: Uuid,
    pub(super) base: u32,
    pub(super) cards: &'a [DeckCard],
    pub(super) note: &'a str,
    /// The cards the host's check does not allow any more; with them it is a
    /// repair.
    pub(super) banned: &'a [String],
}

/// Put a model's change in force; the caller holds the AI's row, so two
/// changes cannot share what a deck's last match earned it.
///
/// # Errors
/// `Rejected` where it may change nothing, for a forbidden card or one from
/// outside the deck's reserve, a deck that is not its own, a list out of
/// bounds, and a repair of a version that the host's check did not refuse, of a
/// deck without a reserve or that moves another card; `Busy` over what the last
/// match earned and past [`MAX_REPAIRS`];
/// `Conflict` where another version is in force; storage failure.
pub(super) async fn change(
    db: &DatabaseTransaction,
    me: Uuid,
    kind: &str,
    change: &Change<'_>,
) -> Result<Response, Error> {
    let Change {
        cards,
        note,
        banned,
        ..
    } = *change;
    if kind != "model" || !valid_note(note) || banned.len() > MAX_BANNED {
        return Err(Error::Rejected);
    }
    let rules = db
        .query_one_raw(statement(
            &format!("{RULES} {RULES_FROM} WHERE s.account_id = $1"),
            vec![me.into()],
        ))
        .await
        .map_err(unavailable)?
        .map(|row| rules_of(&row))
        .transpose()?
        .flatten();
    let now = held(db, change.deck)
        .await?
        .filter(|held| held.account == me && held.in_draw)
        .ok_or(Error::Conflict)?;
    if i64::from(change.base) != i64::from(now.version) {
        return Err(Error::Conflict);
    }
    let count = moved(&now.cards, cards);
    if count == 0 || rules.as_ref().is_some_and(|rules| !rules.allows(cards)) {
        return Err(Error::Rejected);
    }
    let repair = !banned.is_empty();
    if repair {
        // Every language model may keep a deck with a reserve allowed, also one
        // that may change nothing else.
        if !now.refused || now.reserve.is_empty() || !repairs(&now.cards, cards, banned) {
            return Err(Error::Rejected);
        }
        if repaired(db, now.id).await? >= MAX_REPAIRS {
            return Err(Error::Busy);
        }
    } else {
        let rules = rules.as_ref().ok_or(Error::Rejected)?;
        if count > u32::from(exchanges(db, me, now.id, rules).await?) {
            return Err(Error::Busy);
        }
    }
    if !now.reserve.is_empty() {
        let reserve =
            reserve_after(&now.reserve, &now.cards, cards, banned).ok_or(Error::Rejected)?;
        set_reserve(db, now.id, &reserve).await?;
    }
    let version = replace(db, &now, cards, Author::Model { note, repair }).await?;
    Ok(Response::Changed {
        version: u32::try_from(version).map_err(unavailable)?,
    })
}

/// How often in a row a model repaired the deck: since the last version that
/// was no repair.
async fn repaired(db: &DatabaseTransaction, deck: Uuid) -> Result<i64, Error> {
    db.query_one_raw(statement(
        "SELECT count(*) AS n FROM central_identity.ai_deck_versions v
         WHERE v.deck_id = $1 AND v.repair AND NOT EXISTS (SELECT 1
           FROM central_identity.ai_deck_versions w
           WHERE w.deck_id = $1 AND NOT w.repair AND w.version > v.version)",
        vec![deck.into()],
    ))
    .await
    .map_err(unavailable)?
    .ok_or(Error::Unavailable)
    .and_then(|row| column(&row, "n"))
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
