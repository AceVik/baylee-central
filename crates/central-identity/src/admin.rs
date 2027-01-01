//! Central administration (`docs/administration.md`): on the browser listener
//! only, with a browser session whose account holds the administrator role,
//! checked again by the store in the statement or transaction that acts.
use super::{Error, IdentityService, Response, Surface, Token, email::ISSUED_HOURS};
use central_api::admin::{AccountQuery, AdminAnswer, AdminRequest};
use central_api::reset_code::ResetCode;
use central_mail::Mail;

impl IdentityService {
    async fn change_gateway(
        &self,
        cookie: &Token,
        change: AdminRequest,
    ) -> Result<Response, Error> {
        match change {
            AdminRequest::SetGatewayApproval { gateway, enabled } => {
                self.store
                    .set_gateway_approval(cookie, gateway, enabled)
                    .await?;
            }
            AdminRequest::SetRankedVerification { gateway, verified } => {
                self.store
                    .set_ranked_verification(cookie, gateway, verified)
                    .await?;
            }
            AdminRequest::RevokeGatewayToken { token } => {
                self.store.admin_revoke_gateway_token(cookie, token).await?;
            }
            _ => return Err(Error::Rejected),
        }
        Ok(Response::Done)
    }

    pub(super) async fn admin_request(
        &self,
        request: AdminRequest,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        let (Surface::Browser, Some(cookie)) = (surface, bearer) else {
            return Err(Error::Rejected);
        };
        let answer = match request {
            AdminRequest::ChatMedia {} => AdminAnswer::ChatMedia {
                totals: self.media_totals(cookie.into()).await?,
            },
            AdminRequest::MediaReport { report } => self.store.media_review(cookie, report).await?,
            AdminRequest::WithdrawMedia { report } => {
                let id = self.store.media_withdraw(cookie, report).await?;
                self.unlink(vec![id]).await?;
                return Ok(Response::Done);
            }
            AdminRequest::Telegram { settings } => AdminAnswer::Telegram {
                state: self.store.telegram_settings(cookie, settings).await?,
            },
            // The reads of accounts, the audit, gateways, the legacy store
            // and ranked games.
            request @ (AdminRequest::Accounts { .. }
            | AdminRequest::Account { .. }
            | AdminRequest::Audit { .. }
            | AdminRequest::Overview
            | AdminRequest::Gateways { .. }
            | AdminRequest::Gateway { .. }
            | AdminRequest::LegacyAccounts
            | AdminRequest::AccountGames { .. }
            | AdminRequest::Games { .. }
            | AdminRequest::Statistics { .. }
            | AdminRequest::About { .. }
            | AdminRequest::People { .. }
            | AdminRequest::Registrations { .. }
            | AdminRequest::Countries) => self.read_answer(request, cookie).await?,
            request @ (AdminRequest::Registration | AdminRequest::SetRegistration { .. }) => {
                return self.registration_admin(request, cookie).await;
            }
            // Reports and report tokens (`docs/operations/reports.md`, `reports.rs`): the
            // store checks the administrator, the fresh sign-in of a purge and of a
            // token's making or revocation, and writes the history or the audit.
            request @ (AdminRequest::Reports { .. }
            | AdminRequest::ReportFacets { .. }
            | AdminRequest::Report { .. }
            | AdminRequest::ReportNeighbours { .. }
            | AdminRequest::CrashGroups { .. }
            | AdminRequest::ReportStats
            | AdminRequest::ReportAdmins
            | AdminRequest::SetReport { .. }
            | AdminRequest::ReportsBulk { .. }
            | AdminRequest::TrashReport { .. }
            | AdminRequest::RestoreReport { .. }
            | AdminRequest::PurgeReport { .. }
            | AdminRequest::AddReportNote { .. }
            | AdminRequest::RemoveReportNote { .. }
            | AdminRequest::ReportViews
            | AdminRequest::SaveReportView { .. }
            | AdminRequest::DeleteReportView { .. }
            | AdminRequest::SetReportsSeen { .. }
            | AdminRequest::ReportTokens
            | AdminRequest::CreateReportToken { .. }
            | AdminRequest::RevokeReportToken { .. }) => {
                return self.report_admin(request, cookie).await;
            }
            // Changes: the store checks the sign-in's age and writes the audit.
            AdminRequest::ResetLogin { account } => self.admin_reset_login(cookie, account).await?,
            AdminRequest::SetAdmin { account, admin } => {
                self.store.set_admin(cookie, account, admin).await?;
                return Ok(Response::Done);
            }
            change @ (AdminRequest::SetGatewayApproval { .. }
            | AdminRequest::SetRankedVerification { .. }
            | AdminRequest::RevokeGatewayToken { .. }) => {
                return self.change_gateway(cookie, change).await;
            }
            // Profile pictures (`docs/accounts/profile-pictures.md`, `pictures.rs`).
            AdminRequest::Picture { request } => return self.picture_admin(request, cookie).await,
            // How AI players play (`docs/play/ai-setup.md` §11, §12): the store checks
            // the administrator, a change's fresh sign-in, and writes the audit.
            AdminRequest::Ai { request } => {
                return Ok(match self.store.ai_setup_admin(cookie, &request).await? {
                    Some(reply) => Response::Admin {
                        answer: AdminAnswer::Ai { reply },
                    },
                    None => Response::Done,
                });
            }
            // Drafts of such changes (`docs/website/assistant.md`, `drafts.rs`): they
            // change nothing, so the store checks the administrator alone.
            AdminRequest::AiDrafts { request } => return self.ai_drafts(request, cookie).await,
            // AI players (`docs/play/ai-players.md`): the store checks the
            // administrator, the fresh sign-in where one is needed, and audits.
            request @ (AdminRequest::AiPlayers
            | AdminRequest::CreateAiPlayer { .. }
            | AdminRequest::SetAiPlayer { .. }
            | AdminRequest::RemoveAiPlayer { .. }
            | AdminRequest::SetAiEnabled { .. }
            | AdminRequest::AiSettings
            | AdminRequest::SetAiSettings { .. }
            | AdminRequest::StopAllAi) => return self.ai_admin(request, cookie).await,
            // AI runner tokens (`docs/play/ai-players.md` §2): making one needs the
            // fresh sign-in, revoking one does not; the store checks both.
            // The assistant (`docs/website/assistant-settings.md` §8): a save always needs
            // the fresh sign-in, and its key is sealed before the store.
            request @ (AdminRequest::AssistantSettings
            | AdminRequest::SetAssistantSettings { .. }) => {
                return self.assistant_admin(request, cookie).await;
            }
            request @ (AdminRequest::AiRunnerTokens
            | AdminRequest::CreateAiRunnerToken { .. }
            | AdminRequest::RevokeAiRunnerToken { .. }) => {
                return self.runner_admin(request, cookie).await;
            }
            AdminRequest::SetTag { account, tag } => {
                return self.set_tag(cookie, account, tag).await;
            }
        };
        Ok(Response::Admin { answer })
    }

    /// Tell the account's confirmed address only that a reset was issued. The
    /// code itself is returned to the administrator after the store commits.
    async fn admin_reset_login(
        &self,
        cookie: &Token,
        account: [u8; 16],
    ) -> Result<AdminAnswer, Error> {
        let (code, expires_at) = self.issue_code(cookie, account).await?;
        Ok(AdminAnswer::ResetCode { code, expires_at })
    }

    pub(super) async fn issue_code(
        &self,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
        account: [u8; 16],
    ) -> Result<(ResetCode, i64), Error> {
        let code = ResetCode::generate()?;
        let done = self
            .store
            .issue_reset(cookie, account, &code.digest())
            .await;
        let expires_at = self.mails.committed(done, account, |to, account, lang| {
            Mail::reset_issued(to, account, lang, ISSUED_HOURS)
        })?;
        Ok((code, expires_at))
    }

    /// An account's tag (`docs/administration.md`): the store checks the
    /// administrator and writes the audit; whoever counts the account among
    /// their friends is told, and sees the new tag in their presence.
    pub(super) async fn set_tag(
        &self,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
        account: [u8; 16],
        tag: u32,
    ) -> Result<Response, Error> {
        let concerns = self.store.set_tag_concerning(cookie, account, tag).await?;
        self.live.retagged(&account, tag);
        self.tell(&concerns);
        Ok(Response::Done)
    }

    /// The registration switch (`docs/accounts/registration-abuse.md`): the store
    /// checks the administrator, a change's fresh sign-in, and writes the
    /// audit.
    async fn registration_admin(
        &self,
        request: AdminRequest,
        cookie: &Token,
    ) -> Result<Response, Error> {
        match request {
            AdminRequest::Registration => {
                let (open, changed_at) = self.store.admin_registration(cookie).await?;
                Ok(Response::Admin {
                    answer: AdminAnswer::Registration { open, changed_at },
                })
            }
            AdminRequest::SetRegistration { open } => {
                self.store.set_registration(cookie, open).await?;
                Ok(Response::Done)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// AI players (`docs/play/ai-players.md`): the store checks the administrator,
    /// the fresh sign-in where one is needed, and writes the audit.
    async fn ai_admin(&self, request: AdminRequest, cookie: &Token) -> Result<Response, Error> {
        let answer = match request {
            AdminRequest::AiPlayers => AdminAnswer::AiPlayers {
                players: self.store.admin_ai_players(cookie).await?,
            },
            AdminRequest::AiSettings => {
                let (settings, changed_at) = self.store.admin_ai_settings(cookie).await?;
                AdminAnswer::AiSettings {
                    settings,
                    changed_at,
                }
            }
            AdminRequest::CreateAiPlayer { settings, tag } => {
                let (account, tag) = self.store.create_ai_player(cookie, &settings, tag).await?;
                AdminAnswer::AiPlayerCreated { account, tag }
            }
            AdminRequest::SetAiPlayer { account, settings } => {
                self.store.set_ai_player(cookie, account, &settings).await?;
                return Ok(Response::Done);
            }
            AdminRequest::RemoveAiPlayer { account } => {
                // Its runner sessions went by cascade: their push sockets end
                // as a revoked token's do, and what was kept of where the
                // account signed in and who followed it goes with it.
                for digest in self.store.remove_ai_player(cookie, account).await? {
                    self.live.ended(&digest);
                }
                self.changed(account, None);
                self.live.deleted(&account);
                return Ok(Response::Done);
            }
            AdminRequest::SetAiEnabled { account, enabled } => {
                self.store.set_ai_enabled(cookie, account, enabled).await?;
                return Ok(Response::Done);
            }
            AdminRequest::SetAiSettings { settings } => {
                self.store.set_ai_settings(cookie, Some(&settings)).await?;
                return Ok(Response::Done);
            }
            AdminRequest::StopAllAi => {
                self.store.set_ai_settings(cookie, None).await?;
                return Ok(Response::Done);
            }
            _ => return Err(Error::Rejected),
        };
        Ok(Response::Admin { answer })
    }

    /// AI runner tokens (`docs/play/ai-players.md` §2): the store checks the
    /// administrator, the fresh sign-in of a making, and writes the audit. A
    /// revocation ends the sessions the token minted, and their push sockets
    /// are told, as a sign-out's are.
    async fn runner_admin(&self, request: AdminRequest, cookie: &Token) -> Result<Response, Error> {
        let answer = match request {
            AdminRequest::AiRunnerTokens => AdminAnswer::AiRunnerTokens {
                tokens: self.store.admin_ai_runner_tokens(cookie).await?,
            },
            AdminRequest::CreateAiRunnerToken {
                name,
                accounts,
                days,
            } => {
                let token = Token::generate()?;
                let (id, expires_at) = self
                    .store
                    .create_ai_runner_token(cookie, &name, &accounts, days, &token)
                    .await?;
                AdminAnswer::AiRunnerTokenCreated {
                    id,
                    token,
                    expires_at,
                }
            }
            AdminRequest::RevokeAiRunnerToken { token } => {
                for digest in self.store.revoke_ai_runner_token(cookie, token).await? {
                    self.live.ended(&digest);
                }
                return Ok(Response::Done);
            }
            _ => return Err(Error::Rejected),
        };
        Ok(Response::Admin { answer })
    }

    /// The administration's reads: the store checks the administrator in
    /// each read's transaction. Ranked games (`docs/administration.md`
    /// §"Ranked games (18 December 2026)") are finished matches, and the
    /// statistics (§"Statistics (18 December 2026)") counts; a filter's
    /// period, and the statistics' days, are checked before the store is
    /// asked.
    async fn read_answer(
        &self,
        request: AdminRequest,
        cookie: &Token,
    ) -> Result<AdminAnswer, Error> {
        Ok(match request {
            AdminRequest::Accounts { query, before } => {
                let query = query.as_deref().map(AccountQuery::parse).transpose()?;
                let (accounts, more) = self
                    .store
                    .admin_accounts(cookie, query.as_ref(), before)
                    .await?;
                AdminAnswer::Accounts { accounts, more }
            }
            AdminRequest::Account { account } => self.account_answer(cookie, account).await?,
            AdminRequest::Audit { account, before } => {
                self.audit_answer(cookie, account, before).await?
            }
            AdminRequest::Overview => AdminAnswer::Overview {
                overview: self.store.admin_overview(cookie).await?,
            },
            AdminRequest::Gateways { state, before } => {
                let (gateways, more) = self.store.admin_gateways(cookie, state, before).await?;
                AdminAnswer::Gateways { gateways, more }
            }
            AdminRequest::Gateway { gateway } => {
                let (gateway, tokens) = self.store.admin_gateway(cookie, gateway).await?;
                AdminAnswer::Gateway { gateway, tokens }
            }
            AdminRequest::LegacyAccounts => self.admin_legacy(cookie).await?,
            AdminRequest::AccountGames { account, before } => {
                let (games, next) = self
                    .store
                    .admin_account_games(cookie, account, before)
                    .await?;
                AdminAnswer::Games { games, next }
            }
            AdminRequest::Games { filter, before } if filter.valid() => {
                let (games, next) = self.store.admin_games(cookie, &filter, before).await?;
                AdminAnswer::Games { games, next }
            }
            AdminRequest::Statistics { days } if central_api::admin::stats::valid_days(days) => {
                AdminAnswer::Statistics {
                    statistics: Box::new(self.store.admin_statistics(cookie, days).await?),
                }
            }
            AdminRequest::About { account } => AdminAnswer::About {
                details: Box::new(self.store.admin_about(cookie, account).await?),
            },
            AdminRequest::People { filter } => {
                let (people, more) = self.store.people(cookie, &filter).await?;
                AdminAnswer::People { people, more }
            }
            AdminRequest::Registrations { days } => {
                let _turn = self.sum_turn().await?;
                AdminAnswer::Registrations {
                    groups: self.store.registrations(cookie, days).await?,
                }
            }
            AdminRequest::Countries => AdminAnswer::Countries {
                counts: self.store.admin_countries(cookie).await?,
            },
            _ => return Err(Error::Rejected),
        })
    }

    /// A page of the audit, with what its events name.
    async fn audit_answer(
        &self,
        cookie: &Token,
        account: Option<[u8; 16]>,
        before: Option<[u8; 16]>,
    ) -> Result<AdminAnswer, Error> {
        let page = self.store.admin_audit(cookie, account, before).await?;
        Ok(AdminAnswer::Audit {
            events: page.events,
            more: page.more,
            accounts: page.accounts,
            gateways: page.gateways,
            report_tokens: page.report_tokens,
        })
    }

    /// One account as the administration shows it.
    async fn account_answer(
        &self,
        cookie: &Token,
        account: [u8; 16],
    ) -> Result<AdminAnswer, Error> {
        let (account, recovery, gateways, audit) =
            self.store.admin_account(cookie, account).await?;
        Ok(AdminAnswer::Account {
            account,
            recovery,
            gateways,
            audit,
        })
    }
}
