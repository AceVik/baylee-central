//! Who sits in the ranked games of a host, for an administrator
//! (`central_api::admin::client::Ask::Seated`, `docs/administration.md` §"Who
//! sits in a ranked game"). A host knows a pseudonym for each player; this names
//! them by the id the host gave the game.
//!
//! What is read is what the two players see of each other: name and tag, an AI
//! player's badge, the ratings, and of the deck its title and its own rating
//! while the game runs. The cards of a deck are read for its version, as for the
//! players, and never answered.
use super::super::{AdminSession, games::sits};
use super::{AccountStore, Error, boards, column, scoring, statement, unavailable};
use central_api::admin::games::{MAX_SEATED, Rated, SeatedDeck, SeatedGame, SeatedPlayer};
use central_api::ranked::{Format, Rank, Standing};
use sea_orm::{ConnectionTrait as _, Value};
use sea_orm::{DatabaseTransaction, QueryResult, TransactionTrait, prelude::Uuid};

const SEATED: &str =
    "SELECT m.id, m.game_id, m.format, m.season_id, m.state = 'playing' AS playing,
        m.deck_a::text, m.deck_b::text,
        m.account_a, a.display_name AS a_name, a.tag AS a_tag, pa.kind AS a_kind,
        pa.label AS a_label, ra.elo - ra.delta AS a_elo, ra.before_rank::text AS a_rank,
        ta.title AS a_title,
        m.account_b, b.display_name AS b_name, b.tag AS b_tag, pb.kind AS b_kind,
        pb.label AS b_label, rb.elo - rb.delta AS b_elo, rb.before_rank::text AS b_rank,
        tb.title AS b_title
    FROM central_identity.ranked_matches m
    JOIN central_identity.accounts a ON a.id = m.account_a
    JOIN central_identity.accounts b ON b.id = m.account_b
    LEFT JOIN central_identity.ai_players pa ON pa.account_id = m.account_a
    LEFT JOIN central_identity.ai_players pb ON pb.account_id = m.account_b
    LEFT JOIN central_identity.ranked_receipts ra
        ON ra.match_id = m.id AND ra.account_id = m.account_a
    LEFT JOIN central_identity.ranked_receipts rb
        ON rb.match_id = m.id AND rb.account_id = m.account_b
    LEFT JOIN central_identity.ranked_table_titles ta ON ta.match_id = m.id AND ta.seat = 0
    LEFT JOIN central_identity.ranked_table_titles tb ON tb.match_id = m.id AND tb.seat = 1
    WHERE m.game_id = ANY($1) ORDER BY m.id DESC";

const fn rated(standing: &Standing) -> Rated {
    Rated {
        elo: standing.elo,
        rank: standing.rank,
    }
}

/// Who has the seat `a` or `b` of the row, and with what.
async fn player(
    db: &DatabaseTransaction,
    row: &QueryResult,
    format: Format,
    seat: &str,
) -> Result<SeatedPlayer, Error> {
    let (account, display_name, tag, ai) = sits(row, seat)?;
    let of = |what: &str| format!("{seat}_{what}");
    let (rating, deck) = if column(row, "playing")? {
        let (season, id) = (column(row, "season_id")?, Uuid::from_bytes(account));
        let now = boards::table_player(db, season, id, format).await?;
        let pool: String = column(row, &format!("deck_{seat}"))?;
        let version = scoring::table_version(&pool)?;
        let deck = boards::table_deck(db, season, id, format, version).await?;
        let deck = SeatedDeck {
            title: column(row, &of("title"))?,
            rating: deck.as_ref().map(rated),
        };
        (Some(rated(&now)), Some(deck))
    } else {
        // What it left says where it began.
        let elo: Option<i32> = column(row, &of("elo"))?;
        let rank = column::<Option<String>>(row, &of("rank"))?
            .map(|rank| central_api::decode::<Rank>(rank.as_bytes()).map_err(unavailable))
            .transpose()?;
        let rating = elo.zip(rank).map(|(elo, rank)| Rated { elo, rank });
        (rating, None)
    };
    Ok(SeatedPlayer {
        account,
        display_name,
        tag,
        ai,
        rating,
        deck,
    })
}

impl AccountStore {
    /// Who sits in those of `games`, by their ids at their host, that are or were
    /// ranked, the latest first, for the administrator behind `session`. `None`
    /// while the operator has not switched it on
    /// ([`Self::with_ranked_players_shown`]).
    ///
    /// # Errors
    /// `Rejected` for none or more than [`MAX_SEATED`] and without an
    /// administrator's live session; storage failure.
    pub async fn admin_seated(
        &self,
        session: impl Into<AdminSession<'_>>,
        games: &[[u8; 16]],
    ) -> Result<Option<Vec<SeatedGame>>, Error> {
        if games.is_empty() || games.len() > MAX_SEATED {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(unavailable)?;
        Self::administrator(&tx, session).await?;
        if !self.ranked_players_shown {
            return Ok(None);
        }
        let ids: Vec<Uuid> = games.iter().copied().map(Uuid::from_bytes).collect();
        let rows = tx
            .query_all_raw(statement(SEATED, vec![Value::from(ids)]))
            .await
            .map_err(unavailable)?;
        let mut seated = Vec::with_capacity(rows.len());
        for row in &rows {
            let format = column::<String>(row, "format")?
                .parse()
                .map_err(unavailable)?;
            seated.push(SeatedGame {
                game: column::<Uuid>(row, "game_id")?.into_bytes(),
                id: column::<Uuid>(row, "id")?.into_bytes(),
                format,
                players: [
                    player(&tx, row, format, "a").await?,
                    player(&tx, row, format, "b").await?,
                ],
            });
        }
        tx.commit().await.map_err(unavailable)?;
        Ok(Some(seated))
    }
}
