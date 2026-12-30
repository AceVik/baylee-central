//! A profile uses the board's league, placement, public id and career
//! subtraction. It never carries an idle format into a later season.
use super::super::{SEASONS, column, season, statement, unavailable, wire_rank};
use super::{Source, standing};
use central_api::{
    Error,
    book::{MAX_DECKS, MAX_SEASONS, PlayedSeason, PublishedCover, SeasonDeck, SeasonFormat},
    ranked::{Format, Track},
};
use sea_orm::{ConnectionTrait, DatabaseTransaction, QueryResult, prelude::Uuid};

pub(in crate::accounts) async fn played_seasons(
    tx: &DatabaseTransaction,
    account: Uuid,
    covers: Vec<PublishedCover>,
) -> Result<Vec<PlayedSeason>, Error> {
    let rows = tx
        .query_all_raw(statement(
            &format!(
                "{SEASONS} AND EXISTS (SELECT FROM central_identity.ranked_ratings r
             WHERE r.season_id=s.id AND r.account_id=$1 AND r.games>0)
         ORDER BY s.starts_at DESC LIMIT {MAX_SEASONS}"
            ),
            vec![account.into()],
        ))
        .await
        .map_err(unavailable)?;
    let mut seasons = Vec::new();
    for row in &rows {
        let season = season(row)?;
        let id = Uuid::from_bytes(season.id);
        let mut formats = players(tx, id, account).await?;
        if !formats.is_empty() {
            decks(tx, id, account, &mut formats, &covers).await?;
            seasons.push(PlayedSeason { season, formats });
        }
    }
    Ok(seasons)
}

// The current overall order follows the board, from Champion down through
// placement. Neither the size nor the overall place at closing was frozen.
// A league AI has no numbered place in the combined board.
async fn players(
    tx: &DatabaseTransaction,
    id: Uuid,
    account: Uuid,
) -> Result<Vec<SeasonFormat>, Error> {
    let src = Source::new(Track::Player);
    let own = src.rows(
        Track::Player,
        "r.season_id=$1 AND r.account_id=$2 AND r.games>0",
    );
    let board = src.rows(
        Track::Player,
        "r.season_id=$1 AND r.games>0 AND lp.account_id IS NULL
         AND (s.ends_at IS NULL OR s.ends_at>transaction_timestamp())
         AND r.format IN (SELECT format FROM mine)",
    );
    let sql = format!(
        "WITH mine AS MATERIALIZED ({own}), positions AS (
             SELECT account_id,format,row_number() OVER (PARTITION BY format ORDER BY
                 public_league DESC,public_division,place NULLS LAST,elo DESC,account_id) AS position,
                 count(*) OVER (PARTITION BY format) AS players
             FROM ({board}) ladder)
         SELECT mine.*,p.position,p.players,b.league AS best_league,b.division AS best_division,b.place AS best_place
         FROM mine LEFT JOIN positions p USING(account_id,format)
         LEFT JOIN LATERAL (
           SELECT league,division,place FROM central_identity.ranked_badge_peaks
           WHERE account_id=$2 AND season_id=$1 AND track='player' AND format=mine.format
           ORDER BY league DESC,division,place NULLS LAST LIMIT 1
         ) b ON true LIMIT 3"
    );
    let rows = tx
        .query_all_raw(statement(
            &src.finish(&sql, "b.format"),
            vec![id.into(), account.into()],
        ))
        .await
        .map_err(unavailable)?;
    let mut formats = Vec::new();
    for row in &rows {
        let player = standing(row, Track::Player)?;
        if player.games == 0 {
            continue;
        }
        let number = |name| {
            column::<Option<i64>>(row, name)?
                .map(u32::try_from)
                .transpose()
                .map_err(unavailable)
        };
        formats.push(SeasonFormat {
            player,
            place: number("position")?,
            players: number("players")?,
            best: best(row)?,
            decks: Vec::new(),
        });
    }
    formats.sort_by_key(|f| f.player.format);
    Ok(formats)
}

fn best(row: &QueryResult) -> Result<Option<central_api::ranked::Rank>, Error> {
    let Some(league) = column::<Option<i16>>(row, "best_league")? else {
        return Ok(None);
    };
    let place = column::<Option<i16>>(row, "best_place")?
        .map(u8::try_from)
        .transpose()
        .map_err(unavailable)?;
    wire_rank(league, column(row, "best_division")?, 10, place).map(Some)
}

async fn decks(
    tx: &DatabaseTransaction,
    id: Uuid,
    account: Uuid,
    formats: &mut [SeasonFormat],
    covers: &[PublishedCover],
) -> Result<(), Error> {
    let src = Source::new(Track::Deck);
    let ladder = src.rows(
        Track::Deck,
        "r.season_id=$1 AND r.account_id=$2 AND r.season_games>0",
    );
    let order = "public_league DESC,public_division,place NULLS LAST,elo DESC,deck";
    let page = format!(
        "SELECT * FROM (SELECT d.*,row_number() OVER (PARTITION BY format ORDER BY {order}) AS n
         FROM ({ladder}) d) top_decks WHERE n<={MAX_DECKS} ORDER BY format,n LIMIT {}",
        Format::ALL.len() * MAX_DECKS
    );
    let rows = tx
        .query_all_raw(statement(
            &src.finish(&page, "b.format,b.n"),
            vec![id.into(), account.into()],
        ))
        .await
        .map_err(unavailable)?;
    for row in &rows {
        let standing = standing(row, Track::Deck)?;
        if standing.games == 0 {
            continue;
        }
        if let Some(format) = formats
            .iter_mut()
            .find(|f| f.player.format == standing.format)
        {
            // Several local decks may share a version. Use the first in the owner's order.
            let cover = covers
                .iter()
                .find(|c| c.deck == standing.deck && c.cover.format == standing.format.as_str())
                .map(|c| c.cover.clone());
            format.decks.push(SeasonDeck { standing, cover });
        }
    }
    Ok(())
}
