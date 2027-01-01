//! How an administrator sets an AI player up (`docs/play/ai-setup.md` §11):
//! decks, the prompt for a language model, what such a model may change in
//! its own decks, and a rating set by hand (`ranked::by_hand`). Every change
//! holds the AI's row, writes the audit and raises the setup's revision, by
//! which its runner sees that something changed.
use super::super::AdminSession;
use super::lifecycle::{lock, make, rename};
use super::{LIVE, audit, get, league, unavailable};
use crate::accounts::ranked::{by_hand, league::exchanges};
use crate::accounts::{AccountStore, Action, Error, statement};
use central_api::admin::ai::league::LeagueAdmin;
use central_api::admin::ai::{
    AiAdmin, AiAdminAnswer, AiSetup, CheckState, DeckLine, DeckVersion, GuidanceVersion, HISTORY,
    Mind, NewAi, RunnerRead, TemplateLine,
};
use central_api::ranked::ai::setup::{DeckChanges, HOUSE_MINDS, Problem, Template, TemplateSource};
use central_api::ranked::{Format, Rank};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};
use serde::{Serialize, de::DeserializeOwned};

pub(crate) mod decks;

/// A value as the text of a `jsonb` column.
pub(crate) fn json(value: &impl Serialize) -> Result<String, Error> {
    String::from_utf8(central_api::encode(value).map_err(|_| Error::Rejected)?).map_err(unavailable)
}

/// A `jsonb` column selected as text.
pub(crate) fn parsed<T: DeserializeOwned>(row: &QueryResult, name: &str) -> Result<T, Error> {
    central_api::decode(get::<String>(row, name)?.as_bytes()).map_err(unavailable)
}

pub(crate) fn format_of(row: &QueryResult) -> Result<Format, Error> {
    get::<String>(row, "format")?.parse().map_err(unavailable)
}

fn number(row: &QueryResult, name: &str) -> Result<u32, Error> {
    u32::try_from(get::<i32>(row, name)?).map_err(unavailable)
}

/// The columns `checked_at`, `passed` and `problems` as what they say.
pub(crate) fn check_of(row: &QueryResult) -> Result<CheckState, Error> {
    Ok(
        if let Some(problems) = get::<Option<String>>(row, "problems")? {
            CheckState::Refused(central_api::decode(problems.as_bytes()).map_err(unavailable)?)
        } else if get(row, "passed")? {
            CheckState::Passed
        } else {
            CheckState::Waiting
        },
    )
}

/// The columns of a version's check, of `v`.
const CHECK: &str = "v.commitment IS NOT NULL AS passed, v.problems::text AS problems";

/// Raise the setup's revision; its first change makes its row.
pub(crate) async fn touch(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_setups AS s (account_id) VALUES ($1)
         ON CONFLICT (account_id) DO UPDATE SET revision = s.revision + 1",
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?;
    Ok(())
}

/// The rules in a row's columns, none where it has none.
pub(crate) fn rules_of(row: &QueryResult) -> Result<Option<DeckChanges>, Error> {
    let (Some(loss), Some(drop)) = (
        get::<Option<i16>>(row, "after_loss")?,
        get::<Option<i16>>(row, "after_drop")?,
    ) else {
        return Ok(None);
    };
    Ok(Some(DeckChanges {
        after_loss: u8::try_from(loss).map_err(unavailable)?,
        after_drop: u8::try_from(drop).map_err(unavailable)?,
        colours: get(row, "colours")?,
        sets: parsed(row, "card_sets")?,
        forbidden: parsed(row, "forbidden")?,
    }))
}

impl AccountStore {
    /// Every rank a rating set by hand can hold once placed, with the lowest
    /// rating that holds it, lowest first.
    ///
    /// # Errors
    /// Only if the ladder named a rank the wire has no word for.
    pub fn hand_ladder() -> Result<Vec<(Rank, i32)>, Error> {
        by_hand::ladder()
    }

    /// An administrator's request about how AI players play. A change needs a
    /// fresh administrator, is audited, and answers `None`, but a creation.
    ///
    /// # Errors
    /// `Rejected` without an administrator (a fresh one for a change), for
    /// values out of bounds and for an account that is no AI player;
    /// `Conflict` for a deck or prompt that changed meanwhile, a rating of an
    /// AI that is on or plays, a full list or a taken tag; storage failure.
    pub async fn ai_setup_admin(
        &self,
        browser: impl Into<crate::accounts::AdminSession<'_>> + Copy,
        request: &AiAdmin,
    ) -> Result<Option<AiAdminAnswer>, Error> {
        if !request.valid() {
            return Err(Error::Rejected);
        }
        if !request.changes() {
            let tx = self.db.begin().await.map_err(unavailable)?;
            Self::administrator(&tx, browser).await?;
            let reply = read(&tx, request).await?;
            tx.commit().await.map_err(unavailable)?;
            return Ok(Some(reply));
        }
        let (tx, actor) = self.acting_administrator(browser).await?;
        let actor = Some(actor);
        let answer = match request {
            AiAdmin::Create { plan } => Some(self.create(&tx, actor, plan).await?),
            AiAdmin::League(request) => league::apply(self, &tx, actor, request).await?,
            _ => {
                apply(&tx, actor, request).await?;
                None
            }
        };
        tx.commit().await.map_err(unavailable)?;
        Ok(answer)
    }

    /// Every AI's setup, as [`AiAdmin::Setups`] answers it, for the administrator behind
    /// `session`: the one question of this family the game client asks.
    ///
    /// # Errors
    /// `Rejected` without an administrator's live session; storage failure.
    pub async fn admin_ai_setups(
        &self,
        session: impl Into<AdminSession<'_>>,
    ) -> Result<Vec<AiSetup>, Error> {
        Self::administrator(&self.db, session).await?;
        setups(&self.db).await
    }

    /// A new AI with its ratings, decks, prompt and rules, whole or not at all.
    async fn create(
        &self,
        tx: &DatabaseTransaction,
        actor: Option<Uuid>,
        plan: &NewAi,
    ) -> Result<AiAdminAnswer, Error> {
        let (account, tag) = make(self, tx, actor, &plan.settings, plan.tag).await?;
        let id = Uuid::from_bytes(account);
        for start in &plan.ratings {
            by_hand::set(tx, actor, id, start.format, start.elo, true).await?;
        }
        for deck in &plan.decks {
            decks::add(tx, actor, id, deck).await?;
        }
        if let Some(text) = &plan.guidance {
            write_guidance(tx, actor, id, 0, Some(text)).await?;
        }
        if plan.changes.is_some() {
            write_rules(tx, actor, id, plan.changes.as_ref()).await?;
        }
        Ok(AiAdminAnswer::Created { account, tag })
    }
}

/// Apply one change in `tx`.
async fn apply(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    request: &AiAdmin,
) -> Result<(), Error> {
    match request {
        AiAdmin::SetRating {
            account,
            format,
            elo,
        } => {
            let account = Uuid::from_bytes(*account);
            lock(tx, account).await?;
            idle(tx, account).await?;
            let before = by_hand::set(tx, actor, account, *format, *elo, false).await?;
            // Numbers and the format's key.
            let detail = format!(
                "{{\"format\":\"{}\",\"before\":{},\"after\":{elo}}}",
                format.as_str(),
                before.map_or_else(|| "null".into(), |elo| elo.to_string()),
            );
            audit(tx, actor, Action::AiRatingSet, Some(account), Some(detail)).await
        }
        AiAdmin::AddDeck { account, deck } => {
            let account = Uuid::from_bytes(*account);
            lock(tx, account).await?;
            decks::add(tx, actor, account, deck).await
        }
        AiAdmin::ChangeDeck {
            deck,
            base,
            name,
            cards,
        } => decks::change(tx, actor, *deck, *base, name, cards).await,
        AiAdmin::RestoreDeck {
            deck,
            base,
            version,
        } => decks::restore(tx, actor, *deck, *base, *version).await,
        AiAdmin::SetDeckInDraw { deck, in_draw } => {
            decks::set_in_draw(tx, actor, *deck, *in_draw).await
        }
        AiAdmin::RemoveDeck { deck } => decks::remove(tx, actor, *deck).await,
        AiAdmin::SetGuidance {
            account,
            base,
            text,
        } => {
            let account = Uuid::from_bytes(*account);
            language_model(tx, account).await?;
            write_guidance(tx, actor, account, *base, text.as_deref()).await
        }
        AiAdmin::SetDeckChanges { account, rules } => {
            let account = Uuid::from_bytes(*account);
            language_model(tx, account).await?;
            write_rules(tx, actor, account, rules.as_ref()).await
        }
        AiAdmin::SetReserve { deck, cards } => decks::reserve(tx, actor, *deck, cards).await,
        AiAdmin::AskNames { account } => {
            let account = Uuid::from_bytes(*account);
            language_model(tx, account).await?;
            league::ask_names(tx, account).await?;
            audit(tx, actor, Action::AiChanged, Some(account), None).await
        }
        AiAdmin::SetName { account, name } => {
            let account = Uuid::from_bytes(*account);
            lock(tx, account).await?;
            rename(tx, account, name).await?;
            audit(tx, actor, Action::AiChanged, Some(account), None).await
        }
        AiAdmin::League(_)
        | AiAdmin::Create { .. }
        | AiAdmin::Setups
        | AiAdmin::History { .. }
        | AiAdmin::Choices
        | AiAdmin::Template { .. }
        | AiAdmin::Standing { .. }
        | AiAdmin::Deck { .. } => Err(Error::Rejected),
    }
}

/// Lock the AI's row; `Rejected` unless a language model plays it.
async fn language_model(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    let (kind, _) = lock(tx, account).await?;
    if kind == "model" {
        Ok(())
    } else {
        Err(Error::Rejected)
    }
}

/// `Conflict` while the AI is switched on or a match of its may still settle:
/// a result would be worked out from the rating before the change. A match
/// past its lease can no longer be settled; the minute covers a settlement
/// that began just before.
pub(super) async fn idle(tx: &DatabaseTransaction, account: Uuid) -> Result<(), Error> {
    let busy = tx
        .query_one_raw(statement(
            &format!(
                "SELECT p.enabled OR EXISTS (SELECT 1 FROM central_identity.ranked_matches m
                   WHERE $1 IN (m.account_a, m.account_b) AND ({LIVE}
                     OR (m.state IN ('reserved','playing')
                       AND m.lease_until > pg_catalog.clock_timestamp() - interval '1 minute'))) AS busy
                 FROM central_identity.ai_players p WHERE p.account_id = $1"
            ),
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Rejected)?;
    if get(&busy, "busy")? {
        Err(Error::Conflict)
    } else {
        Ok(())
    }
}

async fn write_guidance(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    base: u32,
    text: Option<&str>,
) -> Result<(), Error> {
    let newest = tx
        .query_one_raw(statement(
            "SELECT COALESCE(max(version), 0) AS version FROM central_identity.ai_guidance
             WHERE account_id = $1",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    if number(&newest, "version")? != base {
        return Err(Error::Conflict);
    }
    let version = i32::try_from(base).map_err(unavailable)? + 1;
    tx.execute_raw(statement(
        "INSERT INTO central_identity.ai_guidance (account_id, version, body, changed_by)
         VALUES ($1, $2, $3, $4)",
        vec![
            account.into(),
            version.into(),
            text.map(str::to_owned).into(),
            actor.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    touch(tx, account).await?;
    audit(
        tx,
        actor,
        Action::AiPromptChanged,
        Some(account),
        Some(format!("{{\"version\":{version}}}")),
    )
    .await
}

pub(super) async fn write_rules(
    tx: &DatabaseTransaction,
    actor: Option<Uuid>,
    account: Uuid,
    rules: Option<&DeckChanges>,
) -> Result<(), Error> {
    touch(tx, account).await?;
    let none = Vec::new();
    tx.execute_raw(statement(
        "UPDATE central_identity.ai_setups SET colours = $2, card_sets = $3::jsonb,
           forbidden = $4::jsonb WHERE account_id = $1",
        vec![
            account.into(),
            rules.and_then(|r| r.colours.clone()).into(),
            json(rules.map_or(&none, |r| &r.sets))?.into(),
            json(rules.map_or(&none, |r| &r.forbidden))?.into(),
        ],
    ))
    .await
    .map_err(unavailable)?;
    let exchanges = match rules {
        Some(rules) => statement(
            "INSERT INTO central_identity.ai_exchange_rules (account_id, after_loss, after_drop)
             VALUES ($1, $2, $3) ON CONFLICT (account_id) DO UPDATE SET
               after_loss = EXCLUDED.after_loss, after_drop = EXCLUDED.after_drop",
            vec![
                account.into(),
                i16::from(rules.after_loss).into(),
                i16::from(rules.after_drop).into(),
            ],
        ),
        None => statement(
            "DELETE FROM central_identity.ai_exchange_rules WHERE account_id = $1",
            vec![account.into()],
        ),
    };
    tx.execute_raw(exchanges).await.map_err(unavailable)?;
    audit(
        tx,
        actor,
        Action::AiDeckRulesChanged,
        Some(account),
        Some(format!(
            "{{\"after_loss\":{},\"after_drop\":{}}}",
            rules.map_or(0, |r| r.after_loss),
            rules.map_or(0, |r| r.after_drop)
        )),
    )
    .await
}

/// Answer a read.
async fn read(db: &impl ConnectionTrait, request: &AiAdmin) -> Result<AiAdminAnswer, Error> {
    Ok(match request {
        AiAdmin::Setups => AiAdminAnswer::Setups {
            setups: setups(db).await?,
        },
        AiAdmin::History { account } => {
            let account = Uuid::from_bytes(*account);
            AiAdminAnswer::History {
                guidance: guidance(db, account).await?,
                ratings: by_hand::history(db, account).await?,
            }
        }
        AiAdmin::Choices => AiAdminAnswer::Choices {
            minds: minds(db).await?,
            templates: templates(db).await?,
        },
        AiAdmin::Template {
            format,
            source,
            key,
        } => match template(db, *format, *source, key).await? {
            Some(template) => AiAdminAnswer::Template { template },
            None => AiAdminAnswer::Gone,
        },
        AiAdmin::Standing { format, elo } => {
            let (rank, place, players) = by_hand::standing(db, *format, *elo).await?;
            AiAdminAnswer::Standing {
                rank,
                place,
                players,
            }
        }
        AiAdmin::Deck { deck } => {
            let deck = Uuid::from_bytes(*deck);
            let versions = versions(db, deck).await?;
            match decks::held(db, deck).await? {
                Some(held) if !versions.is_empty() => AiAdminAnswer::Deck {
                    versions,
                    reserve: held.reserve,
                },
                _ => AiAdminAnswer::Gone,
            }
        }
        AiAdmin::League(LeagueAdmin::Board) => AiAdminAnswer::League {
            board: Box::new(league::board(db).await?),
        },
        _ => return Err(Error::Rejected),
    })
}

/// Every AI's setup, in the order the administration lists the AIs.
async fn setups(db: &impl ConnectionTrait) -> Result<Vec<AiSetup>, Error> {
    let rows = db
        .query_all_raw(statement(
            &format!(
                "SELECT p.account_id, s.revision, s.read_revision, s.problem, x.after_loss,
                   x.after_drop, COALESCE(n.wanted, false) AS name_wanted,
                   COALESCE(n.ideas, '[]')::text AS names, s.colours, COALESCE(s.card_sets, '[]')::text AS card_sets,
                   COALESCE(s.forbidden, '[]')::text AS forbidden,
                   floor(extract(epoch FROM s.read_at))::bigint AS read_at,
                   (SELECT CASE WHEN g.body IS NULL THEN NULL ELSE g.version END
                      FROM central_identity.ai_guidance g WHERE g.account_id = p.account_id
                      ORDER BY g.version DESC LIMIT 1) AS guidance
                 FROM central_identity.ai_players p
                 LEFT JOIN central_identity.ai_setups s ON s.account_id = p.account_id
                 LEFT JOIN central_identity.ai_exchange_rules x ON x.account_id = p.account_id
                 LEFT JOIN central_identity.ai_names n ON n.account_id = p.account_id
                 ORDER BY p.set_at, p.account_id LIMIT {}",
                central_api::admin::AI_PLAYERS
            ),
            vec![],
        ))
        .await
        .map_err(unavailable)?;
    let mut lines = decks::lines(db).await?;
    let mut ratings = by_hand::ratings(db).await?;
    let mut seats = league::seats(db).await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let account: Uuid = get(row, "account_id")?;
        let revision: Option<i64> = get(row, "revision")?;
        let changes = rules_of(row)?;
        let mut decks = taken(&mut lines, account);
        if let Some(rules) = &changes {
            for deck in &mut decks {
                deck.exchanges = exchanges(db, account, Uuid::from_bytes(deck.id), rules)
                    .await?
                    .into();
            }
        }
        out.push(AiSetup {
            account: account.into_bytes(),
            decks,
            ratings: taken(&mut ratings, account),
            guidance: get::<Option<i32>>(row, "guidance")?
                .map(u32::try_from)
                .transpose()
                .map_err(unavailable)?,
            changes,
            name_wanted: get(row, "name_wanted")?,
            names: parsed(row, "names")?,
            seat: taken(&mut seats, account).pop(),
            runner: match get::<Option<i64>>(row, "read_revision")? {
                None => RunnerRead::Never,
                read if read == revision => RunnerRead::Current,
                Some(_) => RunnerRead::Behind,
            },
            read_at: get(row, "read_at")?,
            problem: get::<Option<String>>(row, "problem")?
                .as_deref()
                .map(Problem::from_key),
        });
    }
    Ok(out)
}

/// What belongs to `account`, taken out in its order.
fn taken<T>(rows: &mut Vec<(Uuid, T)>, account: Uuid) -> Vec<T> {
    rows.extract_if(.., |(owner, _)| *owner == account)
        .map(|(_, row)| row)
        .collect()
}

async fn guidance(db: &impl ConnectionTrait, account: Uuid) -> Result<Vec<GuidanceVersion>, Error> {
    db.query_all_raw(statement(
        &format!(
            "SELECT version, body, changed_by, floor(extract(epoch FROM created_at))::bigint AS at
             FROM central_identity.ai_guidance WHERE account_id = $1
             ORDER BY version DESC LIMIT {HISTORY}"
        ),
        vec![account.into()],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        Ok(GuidanceVersion {
            version: number(row, "version")?,
            text: get(row, "body")?,
            by: get::<Option<Uuid>>(row, "changed_by")?.map(Uuid::into_bytes),
            at: get(row, "at")?,
        })
    })
    .collect()
}

/// The house's levels, what the runners announced, and what the AIs here
/// play already, each once, by name.
async fn minds(db: &impl ConnectionTrait) -> Result<Vec<Mind>, Error> {
    let mut minds: std::collections::BTreeMap<String, Option<i64>> = HOUSE_MINDS
        .iter()
        .map(|profile| ((*profile).to_owned(), None))
        .collect();
    for row in db
        .query_all_raw(statement(
            "SELECT x.profile, floor(extract(epoch FROM max(x.seen_at)))::bigint AS seen FROM (
               SELECT profile, seen_at FROM central_identity.ai_minds
               UNION ALL SELECT profile, NULL FROM central_identity.ai_players) x
             GROUP BY x.profile ORDER BY x.profile",
            vec![],
        ))
        .await
        .map_err(unavailable)?
    {
        minds.insert(get(&row, "profile")?, get(&row, "seen")?);
    }
    Ok(minds
        .into_iter()
        .map(|(profile, seen_at)| Mind { profile, seen_at })
        .collect())
}

fn source_of(row: &QueryResult) -> Result<TemplateSource, Error> {
    TemplateSource::from_key(&get::<String>(row, "source")?).ok_or(Error::Unavailable)
}

async fn templates(db: &impl ConnectionTrait) -> Result<Vec<TemplateLine>, Error> {
    db.query_all_raw(statement(
        "SELECT format, source, key, name FROM central_identity.ai_templates
         ORDER BY format, source, pg_catalog.lower(name), key",
        vec![],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        Ok(TemplateLine {
            source: source_of(row)?,
            key: get(row, "key")?,
            format: format_of(row)?,
            name: get(row, "name")?,
        })
    })
    .collect()
}

pub(super) async fn template(
    db: &impl ConnectionTrait,
    format: Format,
    source: TemplateSource,
    key: &str,
) -> Result<Option<Template>, Error> {
    db.query_one_raw(statement(
        "SELECT name, cards::text AS cards FROM central_identity.ai_templates
         WHERE format = $1 AND source = $2 AND key = $3",
        vec![format.as_str().into(), source.as_str().into(), key.into()],
    ))
    .await
    .map_err(unavailable)?
    .map(|row| {
        Ok(Template {
            source,
            key: key.to_owned(),
            format,
            name: get(&row, "name")?,
            cards: parsed(&row, "cards")?,
        })
    })
    .transpose()
}

async fn versions(db: &impl ConnectionTrait, deck: Uuid) -> Result<Vec<DeckVersion>, Error> {
    db.query_all_raw(statement(
        &format!(
            "SELECT v.version, v.cards::text AS cards, v.moved, v.author = 'model' AS by_model,
               v.changed_by, v.note, floor(extract(epoch FROM v.created_at))::bigint AS at, {CHECK}
             FROM central_identity.ai_deck_versions v
             JOIN central_identity.ai_decks d ON d.id = v.deck_id AND d.removed_at IS NULL
             WHERE v.deck_id = $1 ORDER BY v.version DESC LIMIT {HISTORY}"
        ),
        vec![deck.into()],
    ))
    .await
    .map_err(unavailable)?
    .iter()
    .map(|row| {
        Ok(DeckVersion {
            version: number(row, "version")?,
            cards: parsed(row, "cards")?,
            moved: number(row, "moved")?,
            by_model: get(row, "by_model")?,
            by: get::<Option<Uuid>>(row, "changed_by")?.map(Uuid::into_bytes),
            note: get(row, "note")?,
            at: get(row, "at")?,
            check: check_of(row)?,
        })
    })
    .collect()
}

fn line(row: &QueryResult) -> Result<(Uuid, DeckLine), Error> {
    Ok((
        get(row, "account_id")?,
        DeckLine {
            id: get::<Uuid>(row, "id")?.into_bytes(),
            format: format_of(row)?,
            name: get(row, "name")?,
            version: number(row, "version")?,
            copies: number(row, "copies")?,
            in_draw: get(row, "in_draw")?,
            check: check_of(row)?,
            changed_at: get(row, "changed_at")?,
            by_model: get(row, "by_model")?,
            reserve: number(row, "reserve")?,
            exchanges: 0,
        },
    ))
}

/// Clear who changed an AI's setup where that is older than `years`, as the
/// operator's daily sweep does with the audit.
///
/// # Errors
/// Storage failure.
pub(crate) async fn sweep(tx: &DatabaseTransaction, years: i32) -> Result<(), Error> {
    for (table, who, at) in [
        ("ai_decks", "created_by", "created_at"),
        ("ai_deck_versions", "changed_by", "created_at"),
        ("ai_guidance", "changed_by", "created_at"),
        ("ai_rating_changes", "changed_by", "changed_at"),
        ("ai_mind_changes", "changed_by", "changed_at"),
        ("ai_models", "changed_by", "changed_at"),
        ("ai_leagues", "changed_by", "changed_at"),
        ("ai_providers", "changed_by", "changed_at"),
    ] {
        tx.execute_raw(statement(
            &format!(
                "UPDATE central_identity.{table} SET {who} = NULL WHERE {who} IS NOT NULL
                 AND {at} < pg_catalog.clock_timestamp() - pg_catalog.make_interval(years => $1)"
            ),
            vec![years.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(())
}

/// Whether the AI has something to play: a deck in the draw that passed the
/// host's check, or no deck here at all (its runner then plays its own).
///
/// # Errors
/// Storage failure.
pub(super) async fn playable(db: &impl ConnectionTrait, account: Uuid) -> Result<bool, Error> {
    let row = db
        .query_one_raw(statement(
            "SELECT count(*) = 0 OR bool_or(d.in_draw AND v.commitment IS NOT NULL) AS playable
             FROM central_identity.ai_decks d
             JOIN central_identity.ai_deck_versions v ON v.deck_id = d.id AND v.version = d.version
             WHERE d.account_id = $1 AND d.removed_at IS NULL",
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?
        .ok_or(Error::Unavailable)?;
    get(&row, "playable")
}
