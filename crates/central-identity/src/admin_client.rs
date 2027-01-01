//! Administration from the game client (`docs/administration.md` §"From the game client
//! (25 December 2026)"): on the native listener only, with a client's session whose
//! account holds the administrator role, read again by the store in the statement or
//! transaction that acts.
//!
//! The questions and the changes are a closed list of their own
//! ([`central_api::admin::client`]), and what the store reads is copied field by field into
//! an operation-specific answer. Only a successful carry can answer a new secret.
//!
//! A change is asked for first and made with the permit that answers. The permit belongs to
//! the session that asked and to that exact change, is taken once, and is kept in memory
//! alone, for [`PERMIT_SECONDS`]: a restart forgets it, and nothing was done.
mod fields;
mod operations;
use super::{Error, IdentityService, Response, Token};
use central_api::admin::client::{
    Account, AiPlayer, AiRating, Answer, Ask, Change, Event, Gateway, Note, Overview,
    PERMIT_SECONDS, PERMITS_PER_MINUTE, Report, ReportPage, Runner, Who,
};
use central_api::admin::{self, AccountQuery, RankedHosting, ai};
use central_api::ranked::bar::Bar;
use central_api::reports::{ReportChange, ReportDetail, ReportSummary};
use central_postgres::{AdminSession, ReportCaller};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// Permits held at once, over all sessions.
const PERMITS: usize = 256;
/// Sessions whose permits are counted at once.
const COUNTED: usize = 256;
const MINUTE: Duration = Duration::from_secs(60);

/// The permits that wait to be used, and how many each session was given.
#[derive(Default)]
pub(super) struct Permits {
    waiting: BTreeMap<[u8; 32], Waiting>,
    given: BTreeMap<[u8; 32], (Instant, u32)>,
}

struct Waiting {
    session: [u8; 32],
    change: Change,
    until: Instant,
}

impl Permits {
    /// A permit for `session` to make `change` once.
    fn give(&mut self, session: &Token, change: Change, now: Instant) -> Result<Token, Error> {
        self.waiting.retain(|_, waiting| waiting.until > now);
        self.given
            .retain(|_, (since, _)| now.saturating_duration_since(*since) < MINUTE);
        let session = session.digest();
        if self.waiting.len() >= PERMITS
            || (self.given.len() >= COUNTED && !self.given.contains_key(&session))
        {
            return Err(Error::Busy);
        }
        let (_, given) = self.given.entry(session).or_insert((now, 0));
        if *given >= PERMITS_PER_MINUTE {
            return Err(Error::Busy);
        }
        let permit = Token::generate()?;
        *given += 1;
        self.waiting.insert(
            permit.digest(),
            Waiting {
                session,
                change,
                until: now + Duration::from_secs(PERMIT_SECONDS),
            },
        );
        Ok(permit)
    }

    /// Take `permit`, whatever becomes of it: whether `session` may make `change` with it.
    fn take(&mut self, permit: &Token, session: &Token, change: &Change, now: Instant) -> bool {
        self.waiting.remove(&permit.digest()).is_some_and(|held| {
            held.session == session.digest() && held.change == *change && held.until > now
        })
    }
}

impl IdentityService {
    /// An administrator's request from the game client; dispatch refuses it on the
    /// website's listener.
    pub(super) async fn admin_client(
        &self,
        request: Ask,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        let client = bearer.ok_or(Error::Rejected)?;
        if !request.valid() {
            return Err(Error::Rejected);
        }
        if let Some(sum) = self.client_sum(&request, client).await? {
            return Ok(sum);
        }
        let answer = match request {
            Ask::Permit { change } => self.permit(client, change).await?,
            Ask::Carry { permit, change } => {
                let taken = self.permits.lock().map_err(|_| Error::Unavailable)?.take(
                    &permit,
                    client,
                    &change,
                    Instant::now(),
                );
                if !taken {
                    return Err(Error::Rejected);
                }
                if !self
                    .store
                    .client_signed_in(client, change.sign_in())
                    .await?
                {
                    return Answer::ProveAgain {}.response();
                }
                self.carry(client, change).await?
            }
            request @ (Ask::AiPlayers {}
            | Ask::AiSettings {}
            | Ask::Reports { .. }
            | Ask::Report { .. }) => self.client_work(request, client).await?,
            request => self.client_read(request, client).await?,
        };
        answer.response()
    }

    /// The administrator is asked for before a permit is made, and again by the change.
    async fn permit(&self, client: &Token, change: Change) -> Result<Answer, Error> {
        if !self
            .store
            .client_signed_in(client, change.sign_in())
            .await?
        {
            return Ok(Answer::ProveAgain {});
        }
        let permit = self.permits.lock().map_err(|_| Error::Unavailable)?.give(
            client,
            change,
            Instant::now(),
        )?;
        Ok(Answer::Permit {
            permit,
            seconds: PERMIT_SECONDS,
        })
    }

    /// Make the change: the store checks the role, and the sign-in's age where the change
    /// needs it, in the transaction that acts, and writes the audit or the history.
    async fn carry(&self, client: &Token, change: Change) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        match change {
            Change::SetAiEnabled { account, enabled } => {
                self.store.set_ai_enabled(by, account, enabled).await
            }
            Change::SetAiSettings { settings } => {
                self.store.set_ai_settings(by, Some(&settings)).await
            }
            Change::StopAllAi {} => self.store.set_ai_settings(by, None).await,
            Change::SetReportStatus {
                report,
                status,
                expected_revision,
            } => {
                let change = ReportChange {
                    status: Some(status),
                    ..ReportChange::default()
                };
                self.store
                    .set_report(
                        ReportCaller::Client(client),
                        report,
                        &change,
                        expected_revision,
                    )
                    .await
                    .map(drop)
            }
            Change::AddReportNote { report, text } => self
                .store
                .add_report_note(ReportCaller::Client(client), report, &text)
                .await
                .map(drop),
            Change::SetGatewayApproval { gateway, enabled } => {
                self.store.set_gateway_approval(by, gateway, enabled).await
            }
            Change::SignOut { account } => {
                self.store.sign_out_everywhere(by, account).await?;
                self.sessions_changed(&account);
                Ok(())
            }
            Change::BarRanked {
                account,
                days,
                reason,
            } => self.store.bar_ranked(by, account, days, &reason).await,
            Change::LiftRankedBar { account } => self.store.lift_ranked_bar(by, account).await,
            Change::SetAiDailyGames { account, games } => {
                self.store.set_ai_daily_games(by, account, games).await
            }
            Change::StopRankedHosting { gateway } => {
                self.store.set_ranked_verification(by, gateway, false).await
            }
            other => return self.more_changes(client, other).await,
        }?;
        Ok(Answer::Done {})
    }

    /// Accounts, games, gateways and the audit trail.
    async fn client_read(&self, request: Ask, client: &Token) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        Ok(match request {
            Ask::Overview {} => {
                let seen = self.store.admin_overview(by).await?;
                Answer::Overview {
                    overview: Overview {
                        accounts: seen.accounts,
                        accounts_week: seen.accounts_week,
                        moved: seen.moved,
                        gateways_pending: seen.pending,
                        gateways_approved: seen.approved,
                        gateways_disabled: seen.disabled,
                        gateways_online: seen.online,
                    },
                }
            }
            Ask::Countries {} => Answer::Countries {
                counts: self.store.admin_countries(by).await?,
            },
            Ask::Games { filter, before } => {
                let (games, next) = self.store.admin_games(by, &filter, before).await?;
                Answer::Games { games, next }
            }
            Ask::AccountGames { account, before } => {
                let (games, next) = self.store.admin_account_games(by, account, before).await?;
                Answer::Games { games, next }
            }
            Ask::Seated { games } => {
                let games = self.store.admin_seated(by, &games).await?;
                Answer::Seated {
                    switched_off: games.is_none(),
                    games: games.unwrap_or_default(),
                }
            }
            request @ (Ask::Accounts { .. } | Ask::Account { .. }) => {
                self.client_accounts(request, by).await?
            }
            Ask::Gateways { state, before } => {
                let (gateways, more) = self.store.admin_gateways(by, state, before).await?;
                let ids: Vec<_> = gateways.iter().map(|gateway| gateway.id).collect();
                let load = self.store.admin_ranked_load(by, &ids).await?;
                Answer::Gateways {
                    gateways: gateways
                        .into_iter()
                        .map(|seen| {
                            let load = load.get(&seen.id).copied().unwrap_or_default();
                            gateway(seen, load)
                        })
                        .collect(),
                    more,
                }
            }
            Ask::Audit { account, before } => {
                let page = self.store.admin_audit(by, account, before).await?;
                let who = |id: Option<[u8; 16]>| {
                    page.accounts
                        .iter()
                        .find(|account| Some(account.id) == id)
                        .map(|account| Who {
                            id: account.id,
                            display_name: account.display_name.clone(),
                            tag: account.tag,
                        })
                };
                Answer::Audit {
                    events: page
                        .events
                        .iter()
                        .map(|event| Event {
                            id: event.id,
                            at: event.at,
                            action: event.action.clone(),
                            actor: who(event.actor),
                            account: who(event.account),
                            gateway: page
                                .gateways
                                .iter()
                                .find(|gateway| Some(gateway.id) == event.gateway)
                                .map(|gateway| gateway.name.clone()),
                        })
                        .collect(),
                    more: page.more,
                }
            }
            other => return self.more_reads(client, other).await,
        })
    }

    /// Accounts, each with until when it is kept out of ranked matches, and one of them
    /// with the reason.
    async fn client_accounts(&self, request: Ask, by: AdminSession<'_>) -> Result<Answer, Error> {
        Ok(match request {
            Ask::Accounts { query, before } => {
                let query = query
                    .as_deref()
                    .map(AccountQuery::parse_shown)
                    .transpose()?;
                let (accounts, more) = self
                    .store
                    .admin_accounts(by, query.as_ref(), before)
                    .await?;
                let ids: Vec<_> = accounts.iter().map(|account| account.id).collect();
                let bars = self.store.admin_bars(by, &ids).await?;
                Answer::Accounts {
                    accounts: accounts
                        .into_iter()
                        .map(|seen| {
                            let bar = bars.get(&seen.id);
                            account(seen, bar)
                        })
                        .collect(),
                    more,
                }
            }
            Ask::Account { account: id } => {
                let (seen, _, gateways, _) = self.store.admin_account(by, id).await?;
                let bar = self.store.admin_bars(by, &[id]).await?.remove(&id);
                Answer::Account {
                    account: account(seen, bar.as_ref()),
                    gateways,
                    bar,
                }
            }
            _ => return Err(Error::Rejected),
        })
    }

    /// The AI players and the bug reports.
    async fn client_work(&self, request: Ask, client: &Token) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        Ok(match request {
            Ask::AiPlayers {} => {
                let players = self.store.admin_ai_players(by).await?;
                let setups = self.store.admin_ai_setups(by).await?;
                Answer::AiPlayers {
                    players: players
                        .into_iter()
                        .map(|player| {
                            let setup = setups.iter().find(|s| s.account == player.account);
                            ai_player(player, setup)
                        })
                        .collect(),
                    most_daily_games: admin::MAX_DAILY_GAMES,
                }
            }
            Ask::AiSettings {} => {
                let (settings, changed_at) = self.store.admin_ai_settings(by).await?;
                Answer::AiSettings {
                    settings,
                    changed_at,
                }
            }
            Ask::Reports {
                filter,
                sort,
                descending,
                offset,
                limit,
            } => {
                let (reports, total) = self
                    .store
                    .reports(
                        ReportCaller::Client(client),
                        &filter,
                        sort,
                        descending,
                        offset,
                        limit,
                    )
                    .await?;
                Answer::Reports {
                    reports: reports.into_iter().map(report).collect(),
                    total,
                }
            }
            Ask::Report { report: id } => {
                let (asker, _) = self.store.client_administrator(client).await?;
                let seen = self
                    .store
                    .report_detail(ReportCaller::Client(client), id)
                    .await?;
                Answer::Report {
                    report: Box::new(report_page(seen, asker)),
                }
            }
            _ => return Err(Error::Rejected),
        })
    }
}

fn account(seen: admin::AdminAccount, bar: Option<&Bar>) -> Account {
    Account {
        id: seen.id,
        display_name: seen.display_name,
        tag: seen.tag,
        source: seen.source,
        state: seen.state,
        created_at: seen.created_at,
        last_sign_in_at: seen.last_sign_in_at,
        barred_until: bar.map(|bar| bar.until),
    }
}

fn gateway(seen: admin::AdminGateway, (matches, matches_alone): (u32, u32)) -> Gateway {
    Gateway {
        id: seen.id,
        origin: seen.origin,
        name: seen.metadata.name,
        version: seen.metadata.version,
        official: seen.official,
        owner_name: seen.owner_name,
        owner_tag: seen.owner_tag,
        state: seen.state,
        ranked: seen.ranked_hosting == RankedHosting::Verified,
        matches,
        matches_alone,
        online: seen.online,
        last_seen: seen.last_seen,
        created_at: seen.created_at,
    }
}

fn ai_player(seen: admin::AdminAiPlayer, setup: Option<&ai::AiSetup>) -> AiPlayer {
    AiPlayer {
        set_at: seen.set_at,
        account: seen.account,
        display_name: seen.display_name,
        tag: seen.tag,
        kind: seen.settings.kind,
        profile: seen.settings.profile,
        label: seen.settings.label,
        enabled: seen.enabled,
        max_games: seen.settings.max_games,
        daily_games: seen.settings.daily_games,
        live_matches: seen.live_matches,
        games_today: seen.games_today,
        ratings: setup.map_or_default(|setup| {
            setup
                .ratings
                .iter()
                .map(|rating| AiRating {
                    format: rating.format,
                    elo: rating.elo,
                    games: rating.games,
                    wins: rating.wins,
                    losses: rating.losses,
                    draws: rating.draws,
                })
                .collect()
        }),
        runner: Runner {
            offers: seen.offers,
            last_sign_in: seen.last_sign_in,
            read_at: setup.and_then(|setup| setup.read_at),
            setup: setup.map_or(ai::RunnerRead::Never, |setup| setup.runner),
            problem: setup.and_then(|setup| setup.problem),
        },
    }
}

fn report(seen: ReportSummary) -> Report {
    Report {
        id: seen.id,
        created_at: seen.created_at,
        updated_at: seen.updated_at,
        gateway: seen.gateway,
        gateway_version: seen.gateway_version,
        channel: seen.channel,
        kind: seen.kind,
        status: seen.status,
        excerpt: seen.excerpt,
        build: seen.build,
        crash: seen.crash,
        has_record: seen.has_record,
        priority: seen.priority,
        labels: seen.labels,
        issue: seen.issue,
        revision: seen.revision,
        notes: seen.notes,
    }
}

fn report_page(seen: ReportDetail, asker: [u8; 16]) -> ReportPage {
    ReportPage {
        report: report(seen.summary),
        text: seen.text,
        game: seen.game_id,
        commit: seen.commit,
        crash_location: seen.crash_location,
        notes: seen
            .notes
            .into_iter()
            .map(|note| Note {
                at: note.at,
                own: note.token.is_none() && note.author == asker,
                by_token: note.token.is_some(),
                text: note.text,
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop() -> Change {
        Change::StopAllAi {}
    }

    fn switch(enabled: bool) -> Change {
        Change::SetAiEnabled {
            account: [1; 16],
            enabled,
        }
    }

    #[test]
    fn a_permit_is_for_one_session_one_change_and_one_time() {
        let now = Instant::now();
        let (mine, other) = (Token::generate().unwrap(), Token::generate().unwrap());
        let mut permits = Permits::default();
        let permit = permits.give(&mine, stop(), now).unwrap();
        assert!(permits.take(&permit, &mine, &stop(), now));
        assert!(!permits.take(&permit, &mine, &stop(), now), "a second time");
        let permit = permits.give(&mine, switch(false), now).unwrap();
        assert!(
            !permits.take(&permit, &mine, &switch(true), now),
            "another change"
        );
        assert!(
            !permits.take(&permit, &mine, &switch(false), now),
            "spent by it"
        );
        let permit = permits.give(&mine, stop(), now).unwrap();
        assert!(
            !permits.take(&permit, &other, &stop(), now),
            "another session"
        );
        let permit = permits.give(&mine, stop(), now).unwrap();
        let late = now + Duration::from_secs(PERMIT_SECONDS);
        assert!(!permits.take(&permit, &mine, &stop(), late), "too late");
        assert!(!permits.take(&other, &mine, &stop(), now), "no permit");
        assert!(permits.waiting.is_empty());
    }

    #[test]
    fn a_session_is_given_few_permits_and_the_store_of_them_is_bounded() {
        let now = Instant::now();
        let mine = Token::generate().unwrap();
        let mut permits = Permits::default();
        for _ in 0..PERMITS_PER_MINUTE {
            permits.give(&mine, stop(), now).unwrap();
        }
        assert_eq!(permits.give(&mine, stop(), now).err(), Some(Error::Busy));
        permits.give(&mine, stop(), now + MINUTE).unwrap();
        for _ in 0..PERMITS + COUNTED {
            let _ = permits.give(&Token::generate().unwrap(), stop(), now + MINUTE);
        }
        assert_eq!(permits.waiting.len(), PERMITS);
        assert!(permits.given.len() <= COUNTED);
        // All of it is forgotten with time.
        permits.give(&mine, stop(), now + 3 * MINUTE).unwrap();
        assert_eq!((permits.waiting.len(), permits.given.len()), (1, 1));
    }
}
