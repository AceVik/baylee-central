//! The official gateway asks by home session for a player's own games,
//! or by public handle for their profile. Both lists stop at its own games.

use super::{Error, api, column, history, host::Host, statement, unavailable, uuid};
use crate::accounts::{profiles, sessions::PLAYS};
use central_api::{profile, ranked::ai::AiKind};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

async fn official(db: &DatabaseTransaction, host: &Host) -> Result<(), Error> {
    db.query_one_raw(statement(
        "SELECT 1 AS official FROM central_identity.gateways g
         WHERE g.id=$1 AND g.official AND g.deleted_at IS NULL",
        vec![host.id.into()],
    ))
    .await
    .map_err(unavailable)?
    .ok_or(Error::Rejected)?;
    Ok(())
}

/// [`api::HostRequest::Played`]: refused for every gateway but the official
/// one. A session that is not, or no longer, a home session there has no
/// matches, which is no fault of the host's.
pub(super) async fn list(
    db: &DatabaseTransaction,
    host: &Host,
    proof: &api::SeatProof,
    before: Option<api::Id>,
) -> Result<api::HostResponse, Error> {
    official(db, host).await?;
    let Some(me) = signed_in(db, host, proof).await? else {
        return Ok(api::HostResponse::Played {
            matches: Vec::new(),
            more: false,
        });
    };
    // One row past the page says whether older ones follow.
    let rows = db
        .query_all_raw(statement(
            "SELECT m.game_id,m.seat,o.display_name,o.tag,p.kind FROM (
               SELECT game_id,0::smallint AS seat,account_b AS other
               FROM central_identity.ranked_matches
               WHERE account_a=$1 AND host_id=$2 AND state='finished' AND ($3::uuid IS NULL OR game_id<$3)
               UNION ALL
               SELECT game_id,1::smallint,account_a
               FROM central_identity.ranked_matches
               WHERE account_b=$1 AND host_id=$2 AND state='finished' AND ($3::uuid IS NULL OR game_id<$3)) m
             JOIN central_identity.accounts o ON o.id=m.other
             LEFT JOIN central_identity.ai_players p ON p.account_id=o.id
             ORDER BY m.game_id DESC LIMIT $4",
            vec![
                me.into(),
                host.id.into(),
                before.map(uuid).into(),
                i64::try_from(api::PLAYED_PAGE + 1).map_err(unavailable)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    let matches = rows
        .iter()
        .take(api::PLAYED_PAGE)
        .map(|row| {
            let (name, tag) = profiles::columns(row)?;
            Ok(api::PlayedMatch {
                game: column::<Uuid>(row, "game_id")?.into_bytes(),
                seat: u8::try_from(column::<i16>(row, "seat")?).map_err(unavailable)?,
                opponent: api::PlayedOpponent {
                    name,
                    tag,
                    ai: column::<Option<String>>(row, "kind")?
                        .map(|kind| AiKind::from_key(&kind).unwrap_or(AiKind::Other)),
                },
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(api::HostResponse::Played {
        matches,
        more: rows.len() > api::PLAYED_PAGE,
    })
}

/// Both switches and the page are read in one statement. A hidden player
/// contributes no rows. A hidden opponent contributes only the AI flag.
pub(super) async fn public(
    db: &DatabaseTransaction,
    host: &Host,
    handle: &str,
    before: Option<api::Id>,
) -> Result<api::HostResponse, Error> {
    official(db, host).await?;
    let (name, tag) = profile::parse_canonical_handle(handle)?;
    let tag = i32::try_from(tag).map_err(|_| Error::Rejected)?;
    let rows = db
        .query_all_raw(statement(
            &format!(
                "WITH player AS ({}), page AS (
                   SELECT m.game_id, (m.account_b=player.id)::int AS seat,
                          r.opponent_id,r.format,r.outcome,r.delta,r.elo,r.settled_at
                   FROM player JOIN central_identity.ranked_matches m
                     ON (m.account_a=player.id OR m.account_b=player.id)
                   JOIN central_identity.ranked_receipts r ON r.match_id=m.id
                     AND r.account_id=player.id AND r.format=m.format
                     AND r.opponent_id=CASE WHEN m.account_a=player.id THEN m.account_b ELSE m.account_a END
                   WHERE m.host_id=$3 AND m.state='finished' AND ($4::uuid IS NULL OR m.game_id<$4)
                   ORDER BY m.game_id DESC LIMIT $5)
                 SELECT page.game_id,page.seat,page.format,page.outcome,page.delta,page.elo,
                   floor(extract(epoch FROM page.settled_at)/{})::bigint AS day,
                   CASE WHEN n.told THEN a.display_name END AS display_name,
                   CASE WHEN n.told THEN a.tag END AS tag,
                   EXISTS (SELECT FROM central_identity.ai_players p WHERE p.account_id=a.id) AS ai
                 FROM page JOIN central_identity.accounts a ON a.id=page.opponent_id
                 CROSS JOIN LATERAL (SELECT {} AS told) n
                 ORDER BY page.game_id DESC",
                profiles::shown_query(), history::DAY, profiles::PUBLIC
            ),
            vec![
                name.into(),
                tag.into(),
                host.id.into(),
                before.map(uuid).into(),
                i64::try_from(api::PLAYED_PAGE + 1).map_err(unavailable)?.into(),
            ],
        ))
        .await
        .map_err(unavailable)?;
    let matches = rows
        .iter()
        .take(api::PLAYED_PAGE)
        .map(public_match)
        .collect::<Result<_, _>>()?;
    Ok(api::HostResponse::PublicPlayed {
        matches,
        more: rows.len() > api::PLAYED_PAGE,
    })
}

fn public_match(row: &QueryResult) -> Result<api::PublicPlayedMatch, Error> {
    let (name, tag) = profiles::columns(row)?;
    Ok(api::PublicPlayedMatch {
        game: column::<Uuid>(row, "game_id")?.into_bytes(),
        seat: u8::try_from(column::<i32>(row, "seat")?).map_err(unavailable)?,
        day: column(row, "day")?,
        format: column::<String>(row, "format")?
            .parse()
            .map_err(unavailable)?,
        result: history::verdict(row)?,
        delta: column(row, "delta")?,
        elo: column(row, "elo")?,
        opponent: api::PublicPlayedOpponent {
            handle: name.zip(tag).map(|(name, tag)| profile::handle(&name, tag)),
            ai: column(row, "ai")?,
        },
    })
}

/// The account whose home session at `host` the proof names: a client's own
/// session there or a browser's play session. A ranked seat's or an
/// administrator's proof is none.
async fn signed_in(
    db: &DatabaseTransaction,
    host: &Host,
    proof: &api::SeatProof,
) -> Result<Option<Uuid>, Error> {
    db.query_one_raw(statement(
        &format!(
            "WITH signed AS (
           SELECT s.account_id,s.credential_revision FROM central_identity.gateway_sids k
           JOIN central_identity.sessions s ON s.digest=k.session_digest
           WHERE k.sid=$1 AND k.purpose='admit' AND k.stream=$2 AND {PLAYS}
             AND s.expires_at>pg_catalog.clock_timestamp()
           UNION ALL
           SELECT p.account_id,p.credential_revision FROM central_identity.play_sessions p
           WHERE p.sid=$1 AND p.gateway_id=$3 AND p.expires_at>pg_catalog.clock_timestamp())
         SELECT a.id FROM signed JOIN central_identity.accounts a ON a.id=signed.account_id
           AND a.credential_revision=signed.credential_revision
         WHERE a.restored"
        ),
        vec![
            proof.as_bytes().to_vec().into(),
            host.origin.as_str().into(),
            host.id.into(),
        ],
    ))
    .await
    .map_err(unavailable)?
    .map(|row| column(&row, "id"))
    .transpose()
}
