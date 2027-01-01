//! Native operations share store transactions with the website. No browser dispatch.
use super::fields;
use super::{
    AdminSession, Answer, Ask, Change, Error, IdentityService, ReportCaller, Token, gateway,
};
use central_api::{admin::telegram::Settings, picture::PictureAdmin, reports::BulkAction};

impl IdentityService {
    pub(super) async fn more_changes(
        &self,
        client: &Token,
        change: Change,
    ) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        match change {
            Change::SetAdmin { account, admin } => self.store.set_admin(by, account, admin).await?,
            Change::ResetLogin { account } => {
                let (code, expires_at) = self.issue_code(by, account).await?;
                return Ok(Answer::ResetCode { code, expires_at });
            }
            Change::SetTag { account, tag } => {
                self.set_tag(by, account, tag).await?;
            }
            Change::SetRankedVerification { gateway, verified } => {
                self.store
                    .set_ranked_verification(by, gateway, verified)
                    .await?;
            }
            Change::RevokeGatewayToken { token } => {
                self.store.admin_revoke_gateway_token(by, token).await?;
            }
            Change::SetRegistration { open } => self.store.set_registration(by, open).await?,
            Change::Telegram { settings } => {
                return Ok(Answer::Telegram {
                    state: self.store.telegram_settings(by, settings).await?,
                });
            }
            Change::Picture {
                request:
                    PictureAdmin::Decide {
                        account,
                        sha256,
                        decision,
                    },
            } => {
                self.store
                    .decide_picture(by, account, sha256, &decision)
                    .await?;
            }
            Change::Picture {
                request: PictureAdmin::LiftBlock { account },
            } => self.store.lift_picture_block(by, account).await?,
            Change::CreateAiPlayer { settings, tag } => {
                let (account, tag) = self.store.create_ai_player(by, &settings, tag).await?;
                return Ok(Answer::AiPlayerCreated { account, tag });
            }
            Change::SetAiPlayer { account, settings } => {
                self.store.set_ai_player(by, account, &settings).await?;
            }
            Change::RemoveAiPlayer { account } => {
                for digest in self.store.remove_ai_player(by, account).await? {
                    self.live.ended(&digest);
                }
                self.changed(account, None);
                self.live.deleted(&account);
            }
            Change::Ai { request } => {
                if let Some(reply) = self.store.ai_setup_admin(by, &request).await? {
                    return Ok(Answer::Ai {
                        reply: Box::new(reply),
                    });
                }
            }
            Change::CreateAiRunnerToken {
                name,
                accounts,
                days,
            } => {
                let token = Token::generate()?;
                let (id, expires_at) = self
                    .store
                    .create_ai_runner_token(by, &name, &accounts, days, &token)
                    .await?;
                return Ok(Answer::TokenCreated {
                    id,
                    token,
                    expires_at,
                });
            }
            Change::RevokeAiRunnerToken { token } => {
                for digest in self.store.revoke_ai_runner_token(by, token).await? {
                    self.live.ended(&digest);
                }
            }
            Change::SetAssistantSettings { settings, key } => {
                self.change_assistant(by, &settings, key).await?;
            }
            other => return self.manage(client, other).await,
        }
        Ok(Answer::Done {})
    }

    async fn manage(&self, client: &Token, change: Change) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        match &change {
            Change::Suspend { account, .. }
            | Change::Reinstate { account }
            | Change::Erase { account, .. }
            | Change::Rename { account, .. } => {
                self.store.moderate(by, &change).await?;
                if matches!(change, Change::Suspend { .. } | Change::Erase { .. }) {
                    self.sessions_changed(account);
                }
                if matches!(change, Change::Rename { .. }) {
                    self.live.renamed(account);
                }
                if matches!(change, Change::Erase { .. }) {
                    self.changed(*account, None);
                    self.live.deleted(account);
                }
            }
            Change::Announce { .. }
            | Change::Recall { .. }
            | Change::BeginSeason { .. }
            | Change::EndSeason { .. }
            | Change::WithdrawTask { .. } => {
                if let Some(id) = self.store.publish_change(by, &change).await? {
                    return Ok(Answer::Created { id });
                }
            }
            _ => return self.change_reports(client, change).await,
        }
        Ok(Answer::Done {})
    }

    async fn change_reports(&self, client: &Token, change: Change) -> Result<Answer, Error> {
        let caller = ReportCaller::Client(client);
        let by = AdminSession::Client(client);
        match change {
            Change::SetReport {
                report,
                patch,
                expected_revision,
            } => {
                self.store
                    .set_report(caller, report, &patch, expected_revision)
                    .await?;
            }
            Change::ReportsBulk { reports, bulk } => {
                return Ok(Answer::Changed {
                    changed: self.store.reports_bulk(caller, &reports, &bulk).await?,
                });
            }
            Change::TrashReport { report } => {
                self.store
                    .bin_report(caller, report, &BulkAction::Trash)
                    .await?;
            }
            Change::RestoreReport { report } => {
                self.store
                    .bin_report(caller, report, &BulkAction::Restore)
                    .await?;
            }
            Change::PurgeReport { report } => {
                self.store
                    .bin_report(caller, report, &BulkAction::Purge)
                    .await?;
            }
            Change::RemoveReportNote { report, note } => {
                self.store.remove_report_note(caller, report, note).await?;
            }
            Change::SaveReportView { name, query } => {
                self.store.save_report_view(by, &name, &query).await?;
            }
            Change::DeleteReportView { view } => {
                self.store.delete_report_view(by, view).await?;
            }
            Change::SetReportsSeen { reports, seen } => {
                self.store.set_reports_seen(by, &reports, seen).await?;
            }
            Change::CreateReportToken { name, scopes, days } => {
                let token = Token::generate()?;
                let (id, expires_at) = self
                    .store
                    .create_report_token(by, &name, scopes, days, &token)
                    .await?;
                return Ok(Answer::TokenCreated {
                    id,
                    token,
                    expires_at,
                });
            }
            Change::RevokeReportToken { token } => {
                self.store.revoke_report_token(by, token).await?;
            }
            _ => return Err(Error::Rejected),
        }
        Ok(Answer::Done {})
    }

    pub(super) async fn more_reads(&self, client: &Token, request: Ask) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        self.store.client_administrator(client).await?;
        let _turn = if counted(&request) {
            Some(self.sum_turn().await?)
        } else {
            None
        };
        Ok(match request {
            Ask::Gateway { gateway: id } => {
                let (item, tokens) = self.store.admin_gateway(by, id).await?;
                let load = self
                    .store
                    .admin_ranked_load(by, &[id])
                    .await?
                    .remove(&id)
                    .unwrap_or_default();
                Answer::Gateway {
                    website: item.metadata.website.clone(),
                    owner: item.owner,
                    live_tokens: item.live_tokens,
                    credential_pair: item.credential_pair,
                    gateway: Box::new(gateway(item, load)),
                    tokens: tokens.into_iter().map(fields::gateway_token).collect(),
                }
            }
            Ask::Registration {} => {
                let (open, changed_at) = self.store.admin_registration(by).await?;
                Answer::Registration { open, changed_at }
            }
            Ask::AiRunnerTokens {} => Answer::AiRunnerTokens {
                tokens: self
                    .store
                    .admin_ai_runner_tokens(by)
                    .await?
                    .into_iter()
                    .map(fields::runner_token)
                    .collect(),
            },
            Ask::Telegram {} => Answer::Telegram {
                state: self
                    .store
                    .telegram_settings(by, Settings::Read)
                    .await?
                    .map(fields::telegram),
            },
            Ask::AssistantSettings {} => {
                let found = self.store.admin_assistant_settings(by).await?;
                Answer::AssistantSettings {
                    settings: Box::new(found.settings),
                    key_set: found.key.is_some(),
                    changed_at: found.changed_at,
                    usage: self.assistant.usage(),
                }
            }
            Ask::Ai { request } => Answer::Ai {
                reply: Box::new(
                    self.store
                        .ai_setup_admin(by, &request)
                        .await?
                        .ok_or(Error::Rejected)?,
                ),
            },
            Ask::AiDrafts { request } => Answer::AiDrafts {
                reply: Box::new(self.drafts_for(request, by).await?),
            },
            Ask::Picture {
                request: PictureAdmin::Reports { state, before },
            } => {
                let (reports, more) = self.store.admin_picture_reports(by, state, before).await?;
                Answer::PictureReports { reports, more }
            }
            Ask::Picture {
                request: PictureAdmin::Case { account },
            } => {
                let case = self.store.admin_picture_case(by, account).await?;
                Answer::PictureCase {
                    account: case.account,
                    picture: case.own.picture,
                    reports: case.reports,
                    notice: case.own.notice,
                    block: case.own.block,
                }
            }
            other => return self.inspect(client, other).await,
        })
    }

    async fn inspect(&self, client: &Token, request: Ask) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        Ok(match request {
            Ask::LegacyAccounts {} => {
                let listing = self.transfer_listing().await?;
                self.store.client_administrator(client).await?;
                Answer::LegacyAccounts {
                    deadline: listing.deadline,
                    accounts: listing.accounts.into_iter().map(fields::transfer).collect(),
                }
            }
            Ask::Registrations { days } => Answer::Registrations {
                groups: self
                    .store
                    .registrations(by, days)
                    .await?
                    .into_iter()
                    .map(fields::group)
                    .collect(),
            },
            Ask::People { filter } => {
                let (people, more) = self.store.people(by, &filter).await?;
                Answer::People {
                    people: people.into_iter().map(fields::person).collect(),
                    more,
                }
            }
            Ask::About { account } => Answer::About {
                details: Box::new(fields::details(self.store.admin_about(by, account).await?)),
            },
            Ask::AccountAccess { account } => Answer::AccountAccess {
                access: Box::new(self.store.access(by, account).await?),
            },
            Ask::Heartbeats { gateway, before } => {
                let (samples, more) = self.store.heartbeats(by, gateway, before).await?;
                Answer::Heartbeats { samples, more }
            }
            Ask::Announcements {} => Answer::Announcements {
                items: self.store.announcements(Some(by)).await?,
            },
            Ask::Attachment {
                report,
                part,
                offset,
            } => {
                let (bytes, total) = self
                    .store
                    .report_chunk(ReportCaller::Client(client), report, part, offset)
                    .await?;
                Answer::Attachment { bytes, total }
            }
            Ask::Service {} => {
                let mut status = self.store.service_status(by).await?;
                status.push_connections = self.live.connections();
                self.diagnostics.fill(&mut status)?;
                Answer::Service {
                    status: Box::new(status),
                }
            }
            other => return self.read_reports(client, other).await,
        })
    }

    async fn read_reports(&self, client: &Token, request: Ask) -> Result<Answer, Error> {
        let by = AdminSession::Client(client);
        let caller = ReportCaller::Client(client);
        Ok(match request {
            Ask::ReportList {
                filter,
                sort,
                descending,
                offset,
                limit,
            } => {
                let (reports, total) = self
                    .store
                    .reports(caller, &filter, sort, descending, offset, limit)
                    .await?;
                Answer::ReportList {
                    reports: reports.into_iter().map(fields::summary).collect(),
                    total,
                }
            }
            Ask::ReportTokens {} => Answer::ReportTokens {
                tokens: self
                    .store
                    .admin_report_tokens(by)
                    .await?
                    .into_iter()
                    .map(fields::report_token)
                    .collect(),
            },
            Ask::ReportFacets { filter } => Answer::ReportFacets {
                facets: Box::new(fields::facets(
                    self.store.report_facets(caller, &filter).await?,
                )),
            },
            Ask::ReportDetails { report } => Answer::ReportDetails {
                report: Box::new(fields::report(
                    self.store.report_detail(caller, report).await?,
                )),
            },
            Ask::ReportNeighbours {
                report,
                filter,
                sort,
                descending,
            } => Answer::Neighbours {
                neighbours: fields::neighbours(
                    self.store
                        .report_neighbours(by, report, &filter, sort, descending)
                        .await?,
                ),
            },
            Ask::CrashGroups { filter } => Answer::CrashGroups {
                groups: self
                    .store
                    .crash_groups(caller, &filter)
                    .await?
                    .into_iter()
                    .map(fields::crash)
                    .collect(),
            },
            Ask::ReportStats {} => Answer::ReportStats {
                days: self
                    .store
                    .report_stats(caller)
                    .await?
                    .into_iter()
                    .map(fields::day)
                    .collect(),
            },
            Ask::ReportAdmins {} => Answer::ReportAdmins {
                admins: self
                    .store
                    .report_admins(caller)
                    .await?
                    .into_iter()
                    .map(fields::assignee)
                    .collect(),
            },
            Ask::ReportViews {} => Answer::ReportViews {
                views: self
                    .store
                    .report_views(by)
                    .await?
                    .into_iter()
                    .map(fields::view)
                    .collect(),
            },
            _ => return Err(Error::Rejected),
        })
    }
}

fn counted(request: &Ask) -> bool {
    matches!(
        request,
        Ask::Registrations { .. }
            | Ask::Service {}
            | Ask::LegacyAccounts {}
            | Ask::AiDrafts { .. }
            | Ask::Picture { .. }
            | Ask::ReportDetails { .. }
            | Ask::Heartbeats { .. }
            | Ask::Attachment { .. }
            | Ask::People { .. }
            | Ask::ReportFacets { .. }
            | Ask::ReportList { .. }
            | Ask::ReportNeighbours { .. }
            | Ask::ReportStats {}
            | Ask::CrashGroups { .. }
            | Ask::Ai { .. }
    )
}
