//! More of the administration's sums (`docs/administration.md` §"From the game
//! client (25 December 2026)"): the ladder, the AI players' results, the tasks
//! and the Tower, and the chat's health. Each period is read beside the one
//! before it, in one transaction, from what play has left behind; only a
//! match's waits and the chat's counts are kept for them (migration 000082).

use super::games::earliest_id;
use super::stats::{count, format, get, rows, today};
use super::{AccountStore, AdminSession, statement};
use central_api::Error;
use central_api::admin::sums::{
    AiRecord, AiResult, ChallengeKind, Challenges, ChatDay, ChatHealth, EloStep, Floor, Ladder,
    LadderDay, LadderFormat, LadderSums, MAX_DAYS, MAX_TASKS, Movement, Refused, Runs, STEP,
    Spread, Tally, Task, Tower, Tries,
};
use central_api::ranked::Format;
use central_api::ranked::ai::AiKind;
use central_api::tower::{FLOORS, coordinates};
use sea_orm::{
    ConnectionTrait, DatabaseTransaction, QueryResult, TransactionTrait, TryGetable, Value,
    prelude::Uuid,
};
use std::collections::BTreeMap;

/// Seconds in a day.
const DAY: i64 = 86_400;

/// A period and the one before it.
#[derive(Clone, Copy)]
struct Period {
    /// The first day of the period before, as days since 1970.
    before: i64,
    /// The first day of the period.
    now: i64,
}

impl Period {
    async fn of(tx: &DatabaseTransaction, days: u16) -> Result<Self, Error> {
        let days = i64::from(days);
        let now = today(tx).await? - days + 1;
        Ok(Self {
            before: now - days,
            now,
        })
    }

    /// The first ids made in each: `$1` and `$2` of a query over what was made.
    fn ids(self) -> Vec<Value> {
        [self.before, self.now]
            .map(|day| earliest_id(day * DAY).into())
            .to_vec()
    }

    /// `$1`, `$2` and `$3` of [`RESULTS`]: a match settles within two days of
    /// being made, so nothing older is read.
    fn results(self) -> Vec<Value> {
        vec![
            earliest_id((self.before - 2) * DAY).into(),
            (self.before * DAY).into(),
            (self.now * DAY).into(),
        ]
    }
}

fn some<T: TryGetable>(row: &QueryResult, column: &str) -> Result<Option<T>, Error> {
    row.try_get("", column).map_err(|_| Error::Unavailable)
}

fn small(row: &QueryResult, column: &str) -> Result<Option<u32>, Error> {
    Ok(some::<i64>(row, column)?.map(|n| u32::try_from(n.max(0)).unwrap_or(u32::MAX)))
}

/// Every settled result of both periods, `r`: whose it is (`ai`), its day, the
/// period it is in (`now`), and where its account stood before and after. A
/// result before the placements are played has no standing before it, so the
/// first league is no promotion.
const RESULTS: &str = "WITH r AS (
    SELECT q.match_id, q.account_id, q.format, q.settled_at, q.delta, q.elo, q.outcome,
        p.account_id IS NOT NULL AS ai, o.account_id IS NOT NULL AS against_ai,
        q.settled_at >= pg_catalog.to_timestamp($3::bigint) AS now,
        ((q.settled_at AT TIME ZONE 'UTC')::date - DATE '1970-01-01')::bigint AS day,
        CASE WHEN q.before_rank->>'league' <> 'unranked' THEN
            sign(pg_catalog.array_position(l.names, q.after_rank->>'league') * 10
                    - COALESCE((q.after_rank->>'division')::integer, 0)
                - pg_catalog.array_position(l.names, q.before_rank->>'league') * 10
                    + COALESCE((q.before_rank->>'division')::integer, 0)) END AS moved
    FROM central_identity.ranked_receipts q
        LEFT JOIN central_identity.ai_players p ON p.account_id = q.account_id
        LEFT JOIN central_identity.ai_players o ON o.account_id = q.opponent_id
        CROSS JOIN (SELECT ARRAY['unranked','paper','wood','iron','bronze','silver','gold','platinum',
            'diamond','master','grandmaster','champion'] AS names) l
    WHERE q.match_id >= $1 AND q.settled_at >= pg_catalog.to_timestamp($2::bigint))";

fn movement(row: &QueryResult) -> Result<Movement, Error> {
    Ok(Movement {
        results: count(row, "results")?,
        gained: get(row, "gained")?,
        mean: some(row, "mean")?,
    })
}

/// How the ratings of the running season are spread.
async fn spreads(tx: &DatabaseTransaction) -> Result<Vec<LadderFormat>, Error> {
    let rated = "FROM central_identity.ranked_ratings r
            LEFT JOIN central_identity.ai_players p ON p.account_id = r.account_id
        WHERE r.games > 0 AND r.season_id = (SELECT id FROM central_identity.ranked_seasons
            WHERE starts_at <= pg_catalog.clock_timestamp() ORDER BY starts_at DESC LIMIT 1)";
    let mut formats: BTreeMap<String, LadderFormat> = BTreeMap::new();
    for row in rows(
        tx,
        &format!(
            "SELECT r.format, p.account_id IS NOT NULL AS ai, count(*) AS accounts,
                percentile_disc(0.5) WITHIN GROUP (ORDER BY r.elo) AS median,
                round(avg(r.elo))::integer AS mean
             {rated} GROUP BY 1, 2 ORDER BY 1, 2"
        ),
        vec![],
    )
    .await?
    {
        let shown = formats.entry(get(&row, "format")?).or_insert(LadderFormat {
            format: format(&row)?,
            people: Spread::default(),
            ais: Spread::default(),
        });
        *side(shown, &row)? = Spread {
            accounts: count(&row, "accounts")?,
            median: some(&row, "median")?,
            mean: some(&row, "mean")?,
            steps: Vec::new(),
        };
    }
    for row in rows(
        tx,
        &format!(
            "SELECT r.format, p.account_id IS NOT NULL AS ai, count(*) AS accounts,
                (floor(r.elo::double precision / $1::integer) * $1::integer)::integer AS step
             {rated} GROUP BY 1, 2, 4 ORDER BY 4"
        ),
        vec![STEP.into()],
    )
    .await?
    {
        if let Some(shown) = formats.get_mut(&get::<String>(&row, "format")?) {
            side(shown, &row)?.steps.push(EloStep {
                from: get(&row, "step")?,
                accounts: count(&row, "accounts")?,
            });
        }
    }
    Ok(formats.into_values().collect())
}

fn side<'a>(shown: &'a mut LadderFormat, row: &QueryResult) -> Result<&'a mut Spread, Error> {
    Ok(if get(row, "ai")? {
        &mut shown.ais
    } else {
        &mut shown.people
    })
}

/// How the ratings moved on each day of the period.
async fn days(tx: &DatabaseTransaction, period: Period) -> Result<Vec<LadderDay>, Error> {
    let mut days: Vec<LadderDay> = Vec::new();
    for row in rows(
        tx,
        &format!(
            "{RESULTS}, last AS (
                SELECT DISTINCT ON (day, format, account_id) day, format, ai, elo FROM r WHERE now
                ORDER BY day, format, account_id, settled_at DESC, match_id DESC),
             mean AS (SELECT day, format, ai, round(avg(elo))::integer AS mean FROM last GROUP BY 1, 2, 3)
             SELECT r.day, r.format, r.ai, count(*) AS results, sum(r.delta)::bigint AS gained,
                min(m.mean) AS mean, count(*) FILTER (WHERE r.moved > 0) AS up,
                count(*) FILTER (WHERE r.moved < 0) AS down
             FROM r JOIN mean m USING (day, format, ai) WHERE r.now
             GROUP BY 1, 2, 3 ORDER BY 1, 2, 3"
        ),
        period.results(),
    )
    .await?
    {
        let (day, format): (i64, Format) = (get(&row, "day")?, format(&row)?);
        if days.last().is_none_or(|last| (last.day, last.format) != (day, format)) {
            days.push(LadderDay {
                day,
                format,
                people: Movement::default(),
                ais: Movement::default(),
                up: 0,
                down: 0,
            });
        }
        let last = days.last_mut().ok_or(Error::Unavailable)?;
        if get(&row, "ai")? {
            last.ais = movement(&row)?;
        } else {
            last.people = movement(&row)?;
            last.up = count(&row, "up")?;
            last.down = count(&row, "down")?;
        }
    }
    Ok(days)
}

/// The sums of both periods, the period first.
async fn ladder_sums(tx: &DatabaseTransaction, period: Period) -> Result<[LadderSums; 2], Error> {
    let mut sums = [LadderSums::default(); 2];
    let which = |row: &QueryResult| Ok::<_, Error>(usize::from(!get::<bool>(row, "now")?));
    for row in rows(
        tx,
        &format!(
            "{RESULTS}, last AS (
                SELECT DISTINCT ON (now, format, account_id) now, ai, elo FROM r
                ORDER BY now, format, account_id, settled_at DESC, match_id DESC),
             mean AS (SELECT now, ai, round(avg(elo))::integer AS mean FROM last GROUP BY 1, 2)
             SELECT r.now, r.ai, count(*) AS results, sum(r.delta)::bigint AS gained,
                min(m.mean) AS mean, count(*) FILTER (WHERE r.moved > 0) AS up,
                count(*) FILTER (WHERE r.moved < 0) AS down
             FROM r JOIN mean m USING (now, ai) GROUP BY 1, 2"
        ),
        period.results(),
    )
    .await?
    {
        let sum = &mut sums[which(&row)?];
        if get(&row, "ai")? {
            sum.ais = movement(&row)?;
        } else {
            sum.people = movement(&row)?;
            sum.up = count(&row, "up")?;
            sum.down = count(&row, "down")?;
        }
    }
    for row in rows(
        tx,
        "SELECT m.id >= $2 AS now, count(*) AS matches,
            count(*) FILTER (WHERE a.arranged = 'fill_in') AS filled
         FROM central_identity.ranked_matches m
            LEFT JOIN central_identity.ai_matches a ON a.match_id = m.id
         WHERE m.id >= $1 AND a.arranged IS DISTINCT FROM 'carousel' GROUP BY 1",
        period.ids(),
    )
    .await?
    {
        let sum = &mut sums[which(&row)?];
        sum.matches = count(&row, "matches")?;
        sum.filled = count(&row, "filled")?;
    }
    for row in rows(
        tx,
        "SELECT m.match_id >= $2 AS now, count(*) AS waits,
            percentile_disc(0.5) WITHIN GROUP (ORDER BY w.secs)::bigint AS median,
            percentile_disc(0.9) WITHIN GROUP (ORDER BY w.secs)::bigint AS p90
         FROM central_identity.ranked_waits m
            CROSS JOIN LATERAL (VALUES (m.waited_a), (m.waited_b)) AS w(secs)
         WHERE m.match_id >= $1 AND w.secs IS NOT NULL GROUP BY 1",
        period.ids(),
    )
    .await?
    {
        let sum = &mut sums[which(&row)?];
        sum.waits = count(&row, "waits")?;
        sum.median_wait_secs = small(&row, "median")?;
        sum.p90_wait_secs = small(&row, "p90")?;
    }
    Ok(sums)
}

/// Each AI player's results in both periods, those that played most first.
async fn ai_results(tx: &DatabaseTransaction, period: Period) -> Result<Vec<AiResult>, Error> {
    let mut players: BTreeMap<Uuid, AiResult> = BTreeMap::new();
    for row in rows(
        tx,
        "SELECT p.account_id, p.kind, p.label, a.display_name, a.tag::bigint AS tag
         FROM central_identity.ai_players p
            JOIN central_identity.accounts a ON a.id = p.account_id",
        vec![],
    )
    .await?
    {
        let account: Uuid = get(&row, "account_id")?;
        players.insert(
            account,
            AiResult {
                account: account.into_bytes(),
                display_name: some(&row, "display_name")?,
                tag: small(&row, "tag")?,
                kind: AiKind::from_key(&get::<String>(&row, "kind")?).ok_or(Error::Unavailable)?,
                label: get(&row, "label")?,
                now: AiRecord::default(),
                before: AiRecord::default(),
            },
        );
    }
    for row in rows(
        tx,
        &format!(
            "{RESULTS} SELECT account_id, now, against_ai, count(*) AS games,
                count(*) FILTER (WHERE outcome = 1) AS won,
                count(*) FILTER (WHERE outcome = 0) AS drawn
             FROM r WHERE ai GROUP BY 1, 2, 3"
        ),
        period.results(),
    )
    .await?
    {
        if let Some(record) = record(&mut players, &row)? {
            let tally = Tally {
                games: count(&row, "games")?,
                won: count(&row, "won")?,
                drawn: count(&row, "drawn")?,
            };
            if get(&row, "against_ai")? {
                record.ais = tally;
            } else {
                record.people = tally;
            }
        }
    }
    for row in rows(
        tx,
        &format!(
            "{RESULTS} SELECT r.account_id, r.now, percentile_disc(0.5) WITHIN GROUP (ORDER BY
                    extract(epoch FROM m.finished_at - m.created_at)::bigint) AS median
             FROM r JOIN central_identity.ranked_matches m ON m.id = r.match_id
             WHERE r.ai AND m.finished_at IS NOT NULL GROUP BY 1, 2"
        ),
        period.results(),
    )
    .await?
    {
        if let Some(record) = record(&mut players, &row)? {
            record.median_secs = small(&row, "median")?;
        }
    }
    let mut players: Vec<_> = players.into_values().collect();
    let games = |of: &AiRecord| of.people.games + of.ais.games;
    players.sort_by_key(|player| {
        std::cmp::Reverse((games(&player.now), games(&player.before), player.account))
    });
    Ok(players)
}

fn record<'a>(
    players: &'a mut BTreeMap<Uuid, AiResult>,
    row: &QueryResult,
) -> Result<Option<&'a mut AiRecord>, Error> {
    let now: bool = get(row, "now")?;
    Ok(players.get_mut(&get(row, "account_id")?).map(|player| {
        if now {
            &mut player.now
        } else {
            &mut player.before
        }
    }))
}

/// The columns of [`Tries`] over the attempts `a` that began.
const TRIES: &str = "count(*) AS begun, count(DISTINCT a.account_id) AS players,
    count(*) FILTER (WHERE a.state = 'won') AS won,
    count(*) FILTER (WHERE a.state = 'lost') AS lost,
    count(*) FILTER (WHERE a.state = 'abandoned') AS given_up,
    count(*) FILTER (WHERE a.state = 'void') AS void,
    percentile_disc(0.5) WITHIN GROUP (ORDER BY a.turn) FILTER (WHERE a.state = 'won')::bigint AS turn";

fn tries(row: &QueryResult) -> Result<Tries, Error> {
    Ok(Tries {
        begun: count(row, "begun")?,
        players: count(row, "players")?,
        won: count(row, "won")?,
        lost: count(row, "lost")?,
        given_up: count(row, "given_up")?,
        void: count(row, "void")?,
        median_turn: small(row, "turn")?,
    })
}

/// The Daily and the Weekly of both periods, and the tasks of the period.
async fn tasks(
    tx: &DatabaseTransaction,
    period: Period,
) -> Result<(Vec<ChallengeKind>, Vec<Task>), Error> {
    let mut kinds: Vec<ChallengeKind> = ["daily", "weekly"]
        .map(|kind| ChallengeKind {
            kind: kind.into(),
            now: Tries::default(),
            before: Tries::default(),
        })
        .into();
    for row in rows(
        tx,
        &format!(
            "SELECT a.kind, a.id >= $2 AS now, {TRIES} FROM central_identity.challenge_attempts a
             WHERE a.id >= $1 AND a.kind <> 'tower' AND a.started_at IS NOT NULL GROUP BY 1, 2"
        ),
        period.ids(),
    )
    .await?
    {
        let kind: String = get(&row, "kind")?;
        if let Some(shown) = kinds.iter_mut().find(|of| of.kind == kind) {
            if get(&row, "now")? {
                shown.now = tries(&row)?;
            } else {
                shown.before = tries(&row)?;
            }
        }
    }
    let tasks = rows(
        tx,
        &format!(
            "SELECT c.id, c.kind, c.starts_at::bigint AS starts_at, {TRIES}
             FROM central_identity.challenge_attempts a
                JOIN central_identity.challenges c ON c.id = a.challenge_id
             WHERE a.id >= $1 AND a.kind <> 'tower' AND a.started_at IS NOT NULL
             GROUP BY 1, 2, 3 ORDER BY 3 DESC, 1 DESC LIMIT $2"
        ),
        vec![
            earliest_id(period.now * DAY).into(),
            i64::from(MAX_TASKS).into(),
        ],
    )
    .await?
    .iter()
    .map(|row| {
        Ok(Task {
            id: get::<Uuid>(row, "id")?.into_bytes(),
            kind: get(row, "kind")?,
            starts_at: get(row, "starts_at")?,
            tries: tries(row)?,
        })
    })
    .collect::<Result<_, Error>>()?;
    Ok((kinds, tasks))
}

/// The Tower's expeditions of both periods and its duels by floor.
async fn tower(tx: &DatabaseTransaction, period: Period) -> Result<Tower, Error> {
    let mut tower = Tower::default();
    for row in rows(
        tx,
        "SELECT t.id >= $2 AS now, count(*) AS begun, count(DISTINCT t.account_id) AS players,
            count(*) FILTER (WHERE t.progress->>'phase' = 'conquered') AS conquered,
            count(*) FILTER (WHERE t.progress->>'phase' = 'exhausted') AS exhausted,
            count(*) FILTER (WHERE t.progress->>'phase' = 'abandoned') AS given_up
         FROM central_identity.tower_runs t WHERE t.id >= $1 GROUP BY 1",
        period.ids(),
    )
    .await?
    {
        let mut runs = Runs {
            begun: count(&row, "begun")?,
            players: count(&row, "players")?,
            conquered: count(&row, "conquered")?,
            exhausted: count(&row, "exhausted")?,
            given_up: count(&row, "given_up")?,
            ..Runs::default()
        };
        runs.open = runs.begun - runs.conquered - runs.exhausted - runs.given_up;
        if get(&row, "now")? {
            tower.now = runs;
        } else {
            tower.before = runs;
        }
    }
    for runs in [&mut tower.now, &mut tower.before] {
        if runs.begun > 0 {
            runs.cleared = vec![0; usize::from(FLOORS) + 1];
        }
    }
    for row in rows(
        tx,
        "SELECT t.id >= $2 AS now, (t.progress->>'cleared')::bigint AS cleared, count(*) AS runs
         FROM central_identity.tower_runs t WHERE t.id >= $1 GROUP BY 1, 2",
        period.ids(),
    )
    .await?
    {
        let runs = if get(&row, "now")? {
            &mut tower.now
        } else {
            &mut tower.before
        };
        if let Some(slot) = usize::try_from(get::<i64>(&row, "cleared")?)
            .ok()
            .and_then(|cleared| runs.cleared.get_mut(cleared))
        {
            *slot = count(&row, "runs")?;
        }
    }
    let floors: Vec<i32> = coordinates()
        .iter()
        .map(|node| 1 + node.iter().map(|&n| i32::from(n)).sum::<i32>())
        .collect();
    for row in rows(
        tx,
        &format!(
            "SELECT ($2::integer[])[n.node + 1]::bigint AS floor, {TRIES}
             FROM central_identity.challenge_attempts a
                JOIN central_identity.tower_nodes n ON n.challenge_id = a.challenge_id
             WHERE a.id >= $1 AND a.kind = 'tower' AND a.started_at IS NOT NULL
             GROUP BY 1 ORDER BY 1"
        ),
        vec![earliest_id(period.now * DAY).into(), floors.into()],
    )
    .await?
    {
        tower.floors.push(Floor {
            floor: u8::try_from(get::<i64>(&row, "floor")?).map_err(|_| Error::Unavailable)?,
            tries: tries(&row)?,
        });
    }
    Ok(tower)
}

/// The answer under which a message that was taken is counted.
const SENT: &str = "sent";

/// What the chat's counts say of both periods.
async fn chat(tx: &DatabaseTransaction, period: Period) -> Result<ChatHealth, Error> {
    let found = rows(
        tx,
        "SELECT (SELECT count(*) FROM central_identity.chat_devices) AS devices,
            (SELECT count(DISTINCT account_id) FROM central_identity.chat_devices) AS accounts,
            (SELECT (min(day) - DATE '1970-01-01')::bigint * 86400 FROM central_identity.chat_days) AS since",
        vec![],
    )
    .await?;
    let row = found.first().ok_or(Error::Unavailable)?;
    let mut health = ChatHealth {
        accounts: count(row, "accounts")?,
        devices: count(row, "devices")?,
        since: some(row, "since")?,
        ..ChatHealth::default()
    };
    for row in rows(
        tx,
        "SELECT (c.day - DATE '1970-01-01')::bigint AS day, c.answer, c.messages
         FROM central_identity.chat_days c WHERE c.day >= DATE '1970-01-01' + $1::integer
         ORDER BY c.day, c.answer",
        vec![
            i32::try_from(period.before)
                .map_err(|_| Error::Unavailable)?
                .into(),
        ],
    )
    .await?
    {
        let day: i64 = get(&row, "day")?;
        let answer: String = get(&row, "answer")?;
        let messages = count(&row, "messages")?;
        let now = day >= period.now;
        let sums = if now {
            &mut health.now
        } else {
            &mut health.before
        };
        if now && health.days.last().is_none_or(|last| last.day != day) {
            health.days.push(ChatDay {
                day,
                accepted: 0,
                refused: 0,
            });
        }
        let today = health.days.last_mut().filter(|_| now);
        if answer == SENT {
            sums.accepted += messages;
            if let Some(today) = today {
                today.accepted += messages;
            }
        } else {
            match sums.refused.iter_mut().find(|of| of.reason == answer) {
                Some(of) => of.count += messages,
                None => sums.refused.push(Refused {
                    reason: answer,
                    count: messages,
                }),
            }
            if let Some(today) = today {
                today.refused += messages;
            }
        }
    }
    for sums in [&mut health.now, &mut health.before] {
        sums.refused
            .sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.reason.cmp(&b.reason)));
    }
    Ok(health)
}

impl AccountStore {
    /// An administrator's transaction and the period of `days` in it.
    async fn period(
        &self,
        session: AdminSession<'_>,
        days: u16,
    ) -> Result<(DatabaseTransaction, Period), Error> {
        if !(1..=MAX_DAYS).contains(&days) {
            return Err(Error::Rejected);
        }
        let tx = self.db.begin().await.map_err(|_| Error::Unavailable)?;
        Self::administrator(&tx, session).await?;
        let period = Period::of(&tx, days).await?;
        Ok((tx, period))
    }

    /// The ladder in the last `days` UTC days, today among them, and in the
    /// same number of days before them.
    ///
    /// # Errors
    /// `Rejected` for a period that is no real one or without an
    /// administrator's live session; storage failure.
    pub async fn admin_ladder(&self, session: AdminSession<'_>, of: u16) -> Result<Ladder, Error> {
        let (tx, period) = self.period(session, of).await?;
        let formats = spreads(&tx).await?;
        let days = days(&tx, period).await?;
        let [now, before] = ladder_sums(&tx, period).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(Ladder {
            formats,
            days,
            now,
            before,
        })
    }

    /// Each AI player's results, as [`Self::admin_ladder`] counts.
    ///
    /// # Errors
    /// As [`Self::admin_ladder`].
    pub async fn admin_ai_results(
        &self,
        session: AdminSession<'_>,
        days: u16,
    ) -> Result<Vec<AiResult>, Error> {
        let (tx, period) = self.period(session, days).await?;
        let players = ai_results(&tx, period).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(players)
    }

    /// The tasks and the Tower, as [`Self::admin_ladder`] counts.
    ///
    /// # Errors
    /// As [`Self::admin_ladder`].
    pub async fn admin_challenges(
        &self,
        session: AdminSession<'_>,
        days: u16,
    ) -> Result<Challenges, Error> {
        let (tx, period) = self.period(session, days).await?;
        let (kinds, tasks) = tasks(&tx, period).await?;
        let tower = tower(&tx, period).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(Challenges {
            kinds,
            tasks,
            tower,
        })
    }

    /// The chat's counts, as [`Self::admin_ladder`] counts.
    ///
    /// # Errors
    /// As [`Self::admin_ladder`].
    pub async fn admin_chat_health(
        &self,
        session: AdminSession<'_>,
        days: u16,
    ) -> Result<ChatHealth, Error> {
        let (tx, period) = self.period(session, days).await?;
        let health = chat(&tx, period).await?;
        tx.commit().await.map_err(|_| Error::Unavailable)?;
        Ok(health)
    }

    /// Adds `counts` to today's: how many messages were taken (`sent`) or
    /// refused, by the word for the answer. Nothing about a message is in it.
    ///
    /// # Errors
    /// Storage failure.
    pub async fn count_chat(&self, counts: &[(&'static str, i64)]) -> Result<(), Error> {
        for (answer, messages) in counts {
            self.db
                .execute_raw(statement(
                    "INSERT INTO central_identity.chat_days (day, answer, messages)
                     VALUES ((pg_catalog.clock_timestamp() AT TIME ZONE 'UTC')::date, $1, $2)
                     ON CONFLICT (day, answer)
                         DO UPDATE SET messages = chat_days.messages + EXCLUDED.messages",
                    vec![(*answer).into(), (*messages).into()],
                ))
                .await
                .map_err(|_| Error::Unavailable)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::RESULTS;
    use central_api::ranked::League;

    #[test]
    fn a_promotion_goes_by_the_leagues_in_their_order() {
        let names = std::iter::once(League::Unranked)
            .chain(League::PLACED)
            .map(|league| format!("'{}'", format!("{league:?}").to_lowercase()))
            .collect::<Vec<_>>()
            .join(",");
        let written: String = RESULTS.split_whitespace().collect();
        assert!(written.contains(&format!("ARRAY[{names}]")), "{names}");
    }
}
