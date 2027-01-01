//! The sums an administrator's game client asks for (`docs/administration.md`
//! §"From the game client (25 December 2026)"). They read more than any other
//! question, and the store has few connections, which sign-ins and matches
//! need: so one sum is counted at a time, whoever asks, and is kept for a
//! while. Whether the asker administers is asked of the store each time, for a
//! kept answer as well.
use super::{Error, IdentityService, Response, Token};
use central_api::admin::client::{Answer, Ask};
use central_postgres::AdminSession;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long an answer about at most [`SHORT`] days is given again.
const KEPT: Duration = Duration::from_secs(60);
/// And one about more.
const KEPT_LONG: Duration = Duration::from_secs(600);
const SHORT: u16 = 31;
/// How many answers are kept: more than there are sums and periods
/// (`central_api::admin::client::PERIODS`), so none pushes out another.
const ANSWERS: usize = 32;
/// How long a question waits for those before it.
const TURN: Duration = Duration::from_secs(20);

/// Which sum, of how many days.
type Which = (&'static str, u16);

#[derive(Default)]
pub(super) struct Sums {
    /// Held by the one that counts.
    counting: tokio::sync::Mutex<()>,
    kept: Mutex<Kept>,
}

/// The answers given last, each with when it was counted.
#[derive(Default)]
struct Kept(BTreeMap<Which, (Instant, Arc<Answer>)>);

impl Kept {
    fn get(&self, which: Which, now: Instant) -> Option<Arc<Answer>> {
        self.0
            .get(&which)
            .filter(|(at, _)| fresh(which, *at, now))
            .map(|(_, answer)| answer.clone())
    }

    fn put(&mut self, which: Which, now: Instant, answer: Arc<Answer>) {
        self.0.retain(|which, (at, _)| fresh(*which, *at, now));
        if self.0.len() >= ANSWERS {
            let oldest = self.0.iter().min_by_key(|(_, (at, _))| *at);
            if let Some(oldest) = oldest.map(|(which, _)| *which) {
                self.0.remove(&oldest);
            }
        }
        self.0.insert(which, (now, answer));
    }
}

fn fresh((_, days): Which, at: Instant, now: Instant) -> bool {
    let kept = if days <= SHORT { KEPT } else { KEPT_LONG };
    now.saturating_duration_since(at) < kept
}

/// Which sum `ask` is; none for every other question.
fn which(ask: &Ask) -> Option<Which> {
    Some(match *ask {
        Ask::Statistics { days } => ("statistics", days),
        Ask::Ladder { days } => ("ladder", days),
        Ask::AiResults { days } => ("ai_results", days),
        Ask::Challenges { days } => ("challenges", days),
        Ask::ChatMedia {} => ("chat_media", 30),
        Ask::ChatHealth { days } => ("chat_health", days),
        Ask::Seasons {} => ("seasons", 0),
        _ => return None,
    })
}

impl IdentityService {
    pub(super) async fn sum_turn(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, Error> {
        tokio::time::timeout(TURN, self.sums.counting.lock())
            .await
            .map_err(|_| Error::Busy)
    }
    /// The sum `ask` is about; none when it is about no sum.
    pub(super) async fn client_sum(
        &self,
        ask: &Ask,
        client: &Token,
    ) -> Result<Option<Response>, Error> {
        let Some(which) = which(ask) else {
            return Ok(None);
        };
        self.store.client_administrator(client).await?;
        let kept = || {
            let kept = self.sums.kept.lock().map_err(|_| Error::Unavailable)?;
            Ok::<_, Error>(kept.get(which, Instant::now()))
        };
        if let Some(answer) = kept()? {
            return answer.response().map(Some);
        }
        let _turn = tokio::time::timeout(TURN, self.sums.counting.lock())
            .await
            .map_err(|_| Error::Busy)?;
        // Whoever was before may have asked the same.
        if let Some(answer) = kept()? {
            return answer.response().map(Some);
        }
        let answer = Arc::new(self.count_sum(ask, client).await?);
        self.sums.kept.lock().map_err(|_| Error::Unavailable)?.put(
            which,
            Instant::now(),
            answer.clone(),
        );
        answer.response().map(Some)
    }

    async fn count_sum(&self, ask: &Ask, client: &Token) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        Ok(match *ask {
            Ask::Statistics { days } => Answer::Statistics {
                statistics: Box::new(self.store.admin_statistics(by, days).await?),
            },
            Ask::Ladder { days } => Answer::Ladder {
                ladder: Box::new(self.store.admin_ladder(by, days).await?),
            },
            Ask::AiResults { days } => Answer::AiResults {
                players: self.store.admin_ai_results(by, days).await?,
            },
            Ask::Challenges { days } => Answer::Challenges {
                challenges: Box::new(self.store.admin_challenges(by, days).await?),
            },
            Ask::Seasons {} => Answer::Seasons {
                calendar: Box::new(self.store.admin_calendar(by).await?),
            },
            Ask::ChatMedia {} => Answer::ChatMedia {
                totals: self.media_totals(by).await?,
            },
            Ask::ChatHealth { days } => {
                self.write_chat_counts().await;
                Answer::ChatHealth {
                    chat: self.store.admin_chat_health(by, days).await?,
                }
            }
            _ => return Err(Error::Rejected),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_given_again_for_a_while_and_few_are_kept() {
        let began = Instant::now();
        let after = |seconds| began + Duration::from_secs(seconds);
        let mut kept = Kept::default();
        let told = || Arc::new(Answer::Done {});
        kept.put(("ladder", 7), began, told());
        kept.put(("ladder", 365), began, told());
        assert!(kept.get(("ladder", 7), after(59)).is_some());
        assert!(kept.get(("ladder", 7), after(60)).is_none());
        assert!(
            kept.get(("ladder", 30), after(1)).is_none(),
            "another period"
        );
        assert!(kept.get(("ai_results", 7), after(1)).is_none());
        assert!(kept.get(("ladder", 365), after(599)).is_some());
        assert!(kept.get(("ladder", 365), after(600)).is_none());

        for days in 1..=100 {
            kept.put(("ladder", days), after(u64::from(days)), told());
            assert!(kept.0.len() <= ANSWERS);
        }
        assert!(kept.get(("ladder", 100), after(100)).is_some());
    }

    #[test]
    fn only_the_sums_wait_for_each_other() {
        assert_eq!(which(&Ask::Statistics { days: 7 }), Some(("statistics", 7)));
        assert_eq!(
            which(&Ask::ChatHealth { days: 90 }),
            Some(("chat_health", 90))
        );
        assert_eq!(which(&Ask::Overview {}), None);
        assert_eq!(which(&Ask::Countries {}), None);
    }
}
