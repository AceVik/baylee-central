use super::{
    BrowserReply, Discovery, Error, IdentityService, Place, Request, Response, Seen, Surface,
    Token,
    ai_gate::ForAi,
    browser_only, browser_operation, challenge,
    page::{page, page_only, page_operation},
};
use central_api::admin::countries::{Country, CountryEvent};
use central_api::{
    advent::{AssetScope::Equipped, Request as Advent},
    chat::{ChatRequest, ChatResponse},
    groups::{Change as GroupChange, GroupRequest, GroupResponse},
    social::{ContactAction, SocialRequest, SocialResponse},
};
use central_postgres::Session;
use std::{collections::BTreeSet, time::Instant};

enum Privilege {
    Administration,
    Gateway,
    Watch([u8; 16]),
}

/// One check before any administrator handler, cached answer or permit, on
/// both listeners. The store checks again in the transaction that acts.
fn privilege(request: &Request) -> Option<Privilege> {
    match request {
        Request::Admin { .. } | Request::AdminClient { .. } => Some(Privilege::Administration),
        Request::RegisterGateway { .. }
        | Request::SetGatewayAdmins { .. }
        | Request::GatewayToken {
            purpose: central_api::wire::GatewayPurpose::Admin,
            ..
        }
        | Request::GatewayActToken { .. }
        | Request::GatewayOrderToken { .. } => Some(Privilege::Gateway),
        Request::Advent {
            request:
                Advent::TableLooks { match_id }
                | Advent::Asset {
                    scope: Equipped { match_id, .. },
                    ..
                }
                | Advent::AssetVariant {
                    scope: Equipped { match_id, .. },
                    ..
                }
                | Advent::Variants {
                    scope: Equipped { match_id, .. },
                },
        } => Some(Privilege::Watch(*match_id)),
        _ => None,
    }
}

impl IdentityService {
    // At most one extra statement per active session and UTC day in the usual case.
    // The database still decides which session is live and deduplicates races.
    async fn note_activity(&self, session: central_postgres::Session<'_>) {
        let day = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            / 86400;
        let digest = session.digest();
        if let Ok(mut active) = self.active.lock() {
            if active.0 != day || active.1.len() >= 16384 {
                active.0 = day;
                active.1.clear();
            }
            if active.1.contains(&digest) {
                return;
            }
        }
        if self.store.active_day(session).await.is_ok()
            && let Ok(mut active) = self.active.lock()
            && active.0 == day
            && active.1.len() < 16384
        {
            active.1.insert(digest);
        }
    }

    async fn session_requirements(
        &self,
        request: &Request,
        bearer: Option<&Token>,
        surface: Surface,
        needs_terms: bool,
        refuse_ai: bool,
    ) -> Result<Option<Response>, Error> {
        let Some(right) = privilege(request) else {
            if needs_terms {
                self.require_terms(bearer, surface, refuse_ai).await?;
            }
            return Ok(None);
        };
        let session = surface.session(bearer)?;
        if self.require_terms_of(session, refuse_ai).await?.by_password {
            return Ok(None);
        }
        match right {
            Privilege::Administration => {
                // The client probes for the role. Never prompt an ordinary player.
                if !self.store.admin_prompt(session, None).await? {
                    return Err(Error::Rejected);
                }
                if matches!(request, Request::AdminClient { .. }) {
                    return central_api::admin::client::Answer::ProveAgain {}
                        .response()
                        .map(Some);
                }
            }
            Privilege::Watch(game) => {
                // The same requests show the seated players their own table.
                if !self.store.admin_prompt(session, Some(game)).await? {
                    return Ok(None);
                }
            }
            Privilege::Gateway => {}
        }
        Ok(Some(Response::ProveAgain {}))
    }

    /// `place` is where the request came from, for the starts that test a
    /// guessed password (`guesses.rs`); nothing else reads it.
    pub(super) async fn dispatch(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
        seen: Seen,
        place: Option<Place>,
    ) -> Result<BrowserReply, Error> {
        if surface == Surface::Browser && !browser_operation(&request) {
            return Err(Error::Rejected);
        }
        // Before the terms are looked at: the native listener has no such operation.
        if surface == Surface::Native && browser_only(&request) {
            return Err(Error::Rejected);
        }
        let the_page_s = surface == Surface::Page;
        if (the_page_s && !page_operation(&request)) || (!the_page_s && page_only(&request)) {
            return Err(Error::Rejected);
        }
        // An AI account's session makes its runner's operations alone
        // (`ai_gate.rs`). Where the terms are read below, the same statement
        // says whether the account is an AI; elsewhere it is asked here,
        // before anything is done or spent for the operation.
        let for_ai = ForAi::of(&request);
        let needs_terms = super::terms::needs_acceptance(&request);
        if for_ai == ForAi::Refused && !needs_terms {
            self.refuse_ai(bearer, surface).await?;
        }
        if let Request::LoginFinish { attempt, message } = request {
            let reply = self
                .finish(&attempt, message, surface, bearer, seen.country)
                .await;
            if let (Ok(answer), Some(country)) = (&reply, seen.country)
                && !matches!(answer.response, Response::Suspended { .. })
            {
                self.counted(country, CountryEvent::SignIn).await;
            }
            return reply;
        }
        // A runner's exchange needs no terms: like a sign-in, it has no
        // session yet whose account could have accepted them.
        if let Request::AiRunnerSession { token, account } = request {
            return self
                .ai_runner_session(&token, account, bearer, surface)
                .await;
        }
        if let Request::ChangePasswordFinish {
            attempt,
            proof,
            record,
            wrapped_master,
        } = request
        {
            // The start needed the terms accepted, and the attempt is bound to
            // its session; acceptances are never withdrawn, and a new version
            // comes with a restart, which forgets every pending attempt.
            return self
                .change_password_finish(bearer, surface, &attempt, proof, &record, &wrapped_master)
                .await;
        }
        if matches!(request, Request::RefreshSession) {
            if surface != Surface::Browser {
                return Err(Error::Rejected);
            }
            return self.refresh_access(bearer).await;
        }
        // A choice's budget is spent before the terms are read for it.
        self.presence_budget(&request, bearer)?;
        // The approval ended the website's session with it.
        let signs_out = matches!(request, Request::PageApprove { sign_out: true, .. });
        let record = self.offers_about() && (needs_terms || super::uses_session(&request));
        let response = match self
            .session_requirements(
                &request,
                bearer,
                surface,
                needs_terms,
                for_ai != ForAi::Allowed,
            )
            .await?
        {
            Some(prompt) => prompt,
            None => self.respond(request, bearer, surface, seen, place).await?,
        };
        if record && let Ok(session) = surface.session(bearer) {
            self.note_activity(session).await;
        }
        Ok(BrowserReply {
            response,
            session: None,
            refresh: None,
            clear_cookies: signs_out,
        })
    }

    async fn refresh_access(&self, bearer: Option<&Token>) -> Result<BrowserReply, Error> {
        let refresh = bearer.ok_or(Error::Rejected)?;
        let next_access = super::Token::generate()?;
        let next_refresh = super::Token::generate()?;
        match self
            .store
            .refresh_browser_session(refresh, &next_access, &next_refresh)
            .await?
        {
            central_postgres::RefreshOutcome::Refreshed {
                expires_at,
                previous_digest,
            } => {
                self.issued(&next_access);
                let next_digest = central_postgres::Session::Browser(&next_access).digest();
                self.live.rotated(&previous_digest, next_digest);
                Ok(BrowserReply {
                    response: Response::Renewed { expires_at },
                    session: Some(next_access),
                    refresh: Some(next_refresh),
                    clear_cookies: false,
                })
            }
            central_postgres::RefreshOutcome::Rejected { revoked_digest } => {
                if let Some(digest) = revoked_digest {
                    self.live.ended(&digest);
                }
                Err(Error::Rejected)
            }
            central_postgres::RefreshOutcome::Reused { revoked_digest } => {
                self.live.ended(&revoked_digest);
                Err(Error::Rejected)
            }
        }
    }

    async fn respond(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
        seen: Seen,
        place: Option<Place>,
    ) -> Result<Response, Error> {
        match request {
            Request::TowerToken {} => self.tower_token(bearer, surface).await,
            Request::TowerIdentity {} => self.tower_identity(bearer).await,
            Request::TowerAward { delivery } => self.tower_award(&delivery, bearer).await,
            Request::TowerProgress {} => self.tower_progress(bearer, surface).await,
            Request::TowerAwardExport { after } => {
                self.tower_award_export(after, bearer, surface).await
            }
            Request::Challenges { request } => self.challenges(request, bearer, surface).await,
            Request::Advent { request } => self.advent(request, bearer, surface).await,
            Request::Assistant { request } => self.assistant(request, bearer, surface).await,
            Request::AdventHost { request } => self.advent_host(request, bearer).await,
            Request::Ranked { request } => self.ranked(request, bearer, surface).await,
            Request::RankedHost { request } => self.ranked_host(request, bearer).await,
            Request::RankedWatch(request) => self.ranked_watch(&request, bearer).await,
            Request::ChallengeHost { request } => self.challenge_host(request, bearer).await,
            Request::Notifications { request } => self.notifications(request, bearer).await,
            Request::ChatMedia { request } if surface == Surface::Native => {
                self.media_request(bearer.ok_or(Error::Rejected)?, request)
                    .await
            }
            Request::ChatMedia { .. } => Err(Error::Rejected),
            Request::Call { request } => self.call_request(request, bearer, surface).await,
            Request::Social { request } => self.social(request, bearer, surface).await,
            request @ (Request::Presence
            | Request::SetPresence { .. }
            | Request::ReportPresence { .. }) => {
                self.presence_request(request, bearer, surface).await
            }
            Request::PublicFunding {} => self.public_funding(),
            Request::PublicProfile { handle } => Ok(Response::PublicProfile {
                profile: Box::new(self.store.public_profile(&handle).await?),
            }),
            Request::PlayerAwards { handle } => Ok(Response::PlayerAwards {
                player: Box::new(self.store.player_awards(&handle).await?),
            }),
            Request::OwnAwards {} => Ok(Response::OwnAwards {
                awards: Box::new(self.store.own_awards(surface.session(bearer)?).await?),
            }),
            Request::PlayerSeasons { handle } => Ok(Response::PlayerSeasons {
                player: self.store.player_seasons(&handle).await?,
            }),
            Request::PlayerDecks { handle } => Ok(Response::PlayerDecks {
                player: self.store.player_decks(&handle).await?,
            }),
            Request::Announcements {} => Ok(Response::Announcements {
                items: self.store.announcements(None).await?,
            }),
            Request::AboutOffered {} => Ok(Response::AboutOffered {
                enabled: self.offers_about(),
            }),
            Request::AboutYou {} => Ok(Response::AboutYou {
                answers: self.store.answers(surface.session(bearer)?).await?,
            }),
            Request::SaveAbout { answers } => Ok(
                match self
                    .store
                    .save_answers(surface.session(bearer)?, answers)
                    .await?
                {
                    central_api::about::Age::Valid => Response::Done,
                    central_api::about::Age::Invalid => Response::InvalidAnswer {},
                    central_api::about::Age::TooYoung => Response::TooYoung {},
                },
            ),
            Request::DownloadAbout {} => Ok(Response::DownloadAbout {
                details: Box::new(self.store.download_about(surface.session(bearer)?).await?),
            }),
            Request::ClientInfo { client } => {
                self.store
                    .client_info(surface.session(bearer)?, client)
                    .await?;
                Ok(Response::Done)
            }
            Request::OwnDeckCovers {} => Ok(Response::OwnDeckCovers {
                decks: self.store.own_deck_covers(surface.session(bearer)?).await?,
            }),
            Request::PutDeckCovers { revision, covers } => Ok(Response::PutDeckCovers {
                revision: self
                    .store
                    .put_deck_covers(surface.session(bearer)?, revision, &covers)
                    .await?,
            }),
            Request::PlayerGames { handle, after } => Ok(Response::PlayerGames {
                player: self.store.player_games(&handle, after).await?,
            }),
            Request::OwnGames { after } => Ok(Response::OwnGames {
                page: self
                    .store
                    .own_games(surface.session(bearer)?, after)
                    .await?,
            }),
            Request::FriendInviteInfo { code } => self.friend_invite_info(&code).await,
            other => {
                self.account_dispatch(other, bearer, surface, seen, place)
                    .await
            }
        }
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one line for each operation, so that none is left out"
    )]
    async fn account_dispatch(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
        seen: Seen,
        place: Option<Place>,
    ) -> Result<Response, Error> {
        match request {
            request @ (Request::Terms
            | Request::GatewayTerms { .. }
            | Request::TermsStatus
            | Request::AcceptTerms { .. }
            | Request::PublishGatewayTerms { .. }) => {
                self.terms_request(request, bearer, surface).await
            }
            request @ (Request::CreateObject
            | Request::ReadObject { .. }
            | Request::ListObjects { .. }
            | Request::WriteObject { .. }
            | Request::DeleteObject { .. }) => self.object_request(request, bearer, surface).await,
            request @ (Request::SessionStatus | Request::RenewSession | Request::Logout) => {
                self.session_request(&request, bearer, surface).await
            }
            Request::Email { request } => self.email_request(request, bearer, surface).await,
            Request::ResetMail { username, lang } => self.reset_mail(username, lang),
            Request::SendRecoveryBackupMail {
                email,
                attachment_base64,
                encrypted,
                lang,
            } => {
                self.send_recovery_backup_mail(bearer, &email, attachment_base64, encrypted, &lang)
                    .await
            }
            Request::AdminClient { request } if surface == Surface::Native => {
                self.admin_client(request, bearer).await
            }
            Request::AdminClient { .. } => Err(Error::Rejected),
            request @ (Request::AccountSummary
            | Request::SetRecovery { .. }
            | Request::SetDisplayName { .. }
            | Request::ProfileDetails
            | Request::SetProfileDetails { .. }
            | Request::OwnBadges
            | Request::Admin { .. }
            | Request::Owner { .. }
            | Request::Picture { .. }) => self.account_request(request, bearer, surface).await,
            request @ (Request::LegacyReserve { .. }
            | Request::LegacyInvalidate { .. }
            | Request::LegacyClose { .. }
            | Request::LegacyProfile { .. }
            | Request::LegacyStatus { .. }
            | Request::LegacyLogin { .. }
            | Request::LegacyExport
            | Request::LegacySourcePage { .. }
            | Request::LegacyFinishArchive { .. }
            | Request::LegacyLink { .. }) => self.legacy(request, bearer, surface, place).await,
            request @ (Request::RegisterGateway { .. }
            | Request::GatewayDirectory { .. }
            | Request::GatewayHeartbeat { .. }
            | Request::GatewayPulse { .. }
            | Request::PublicFigures { .. }
            | Request::PublicPopulation {}
            | Request::SetGatewayAdmins { .. }
            | Request::GatewayToken { .. }
            | Request::GatewayActToken { .. }
            | Request::GatewayOrderToken { .. }
            | Request::RankedToken { .. }
            | Request::RegisterInvalidate { .. }
            | Request::GatewayRevocations { .. }
            | Request::GatewayStatus
            | Request::GatewayPlayers { .. }
            | Request::GatewayAdministrator { .. }) => {
                self.gateway_request(request, bearer, surface).await
            }
            request @ (Request::AccountExport
            | Request::ExportProfileDetails
            | Request::DeleteAccountStart { .. }
            | Request::DeleteAccountFinish { .. }) => {
                self.lifecycle_request(request, bearer, surface, place)
                    .await
            }
            request @ (Request::KeyCheckStatus
            | Request::SetKeyCheck { .. }
            | Request::PairStart
            | Request::PairStatus { .. }
            | Request::PairApprove { .. }
            | Request::PairCancel { .. }
            | Request::PairClaim { .. }
            | Request::PairPoll { .. }
            | Request::PairRedeem { .. }) => self.pairing_request(request, bearer, surface).await,
            request if super::web_play::web_play(&request) => {
                self.web_play_request(request, bearer).await
            }
            request if page(&request) => self.page_request(request, bearer).await,
            request @ (Request::DeviceEnroll { .. }
            | Request::DeviceChallenge { .. }
            | Request::DeviceLogin { .. }) => self.device_request(request, bearer, surface).await,
            Request::Discover { username } => self.discover(&username).await,
            request @ (Request::LoginStart { .. }
            | Request::ChangePasswordStart { .. }
            | Request::ResetStart { .. }
            | Request::ResetFinish { .. }
            | Request::LoginFinish { .. }
            | Request::ChangePasswordFinish { .. }) => {
                self.credential_request(request, bearer, surface, place)
                    .await
            }
            request @ (Request::RegisterChallenge
            | Request::RegisterChallengeFor { .. }
            | Request::RegisterInviteChallenge { .. }
            | Request::Register { .. }
            | Request::RegisterAbout { .. }
            | Request::EnrollmentStart { .. }
            | Request::EnrollmentFinish { .. }) => self.enrollment(request, surface, seen).await,
            request @ (Request::ReadDocument
            | Request::WriteDocument { .. }
            | Request::ConfirmRestore { .. }) => {
                self.document_request(request, bearer, surface).await
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Registration challenges, proof of work and credential enrollment.
    async fn enrollment(
        &self,
        request: Request,
        surface: Surface,
        seen: Seen,
    ) -> Result<Response, Error> {
        let (request, visit) = match request {
            Request::RegisterAbout {
                username,
                display_name,
                nonce,
                counters,
                invite_code,
                visit,
            } if self.offers_about() => (
                Request::Register {
                    username,
                    display_name,
                    nonce,
                    counters,
                    invite_code,
                },
                Some(*visit),
            ),
            other => (other, None),
        };
        match request {
            Request::RegisterChallenge => Self::older_challenge(surface),
            Request::RegisterChallengeFor { signals } => {
                self.register_challenge(surface, seen, signals, None).await
            }
            Request::RegisterInviteChallenge {
                signals,
                invite_code,
            } => {
                self.register_challenge(surface, seen, signals, Some(&invite_code))
                    .await
            }
            Request::Register {
                username,
                display_name,
                nonce,
                counters,
                invite_code,
            } => {
                let proof = (nonce.as_str(), counters.as_slice());
                let made = self
                    .register(
                        &username,
                        display_name.as_deref(),
                        proof,
                        invite_code.as_deref(),
                        (surface, seen, visit),
                    )
                    .await;
                if let (Ok(Response::Enrollment { .. }), Some(country)) = (&made, seen.country) {
                    self.counted(country, CountryEvent::Registration).await;
                }
                made
            }
            Request::EnrollmentStart { ticket, message } => {
                self.enrollment_challenge(&ticket, message).await
            }
            request @ Request::EnrollmentFinish { .. } => self.enrollment_finish(request).await,
            _ => Err(Error::Rejected),
        }
    }

    async fn social(
        &self,
        request: SocialRequest,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        if surface != Surface::Browser && native_refuses(&request) {
            return Err(Error::Rejected);
        }
        if matches!(
            &request,
            SocialRequest::FriendInvites
                | SocialRequest::CreateFriendInvite { .. }
                | SocialRequest::RevokeFriendInvite { .. }
                | SocialRequest::RedeemFriendInvite { .. }
        ) {
            return self.social_operation(request, bearer, surface).await;
        }
        let session = surface.session(bearer)?;
        let hint = social_hint(&request);
        let message = matches!(hint, SocialHint::ChatSend { .. });
        let answered = self.store.social_concerning(session, request).await;
        // Committed: the push sockets of exactly the accounts it concerns are
        // told, whichever listener the change came from (`live.rs`).
        if let Ok((response, concerns)) = &answered {
            self.tell_social(session, hint, response, concerns).await;
        }
        // Its reader has been told, so nobody waits for the count but the sender.
        if message {
            self.count_chat(&answered).await;
        }
        let (response, _) = answered?;
        Ok(Response::Social { response })
    }

    async fn caller_for(
        &self,
        session: central_postgres::Session<'_>,
        targets: &BTreeSet<[u8; 16]>,
    ) -> Option<([u8; 16], u32)> {
        if !self.has_structured(targets) {
            return None;
        }
        if let Some(cached) = self.caller_tag_cached(&session.digest()) {
            return Some(cached);
        }
        self.store.session_account_tag(session).await.ok().flatten()
    }

    async fn tell_social(
        &self,
        session: central_postgres::Session<'_>,
        hint: SocialHint,
        response: &SocialResponse,
        concerns: &central_postgres::Concerns,
    ) {
        match (hint, response) {
            (
                SocialHint::ChatSend { conv },
                SocialResponse::Chat {
                    response: ChatResponse::Sent { id, at },
                },
            ) if !concerns.chat.is_empty() => {
                let caller = self.caller_for(session, &concerns.chat).await;
                self.tell_chat_message(
                    &concerns.chat,
                    &conv,
                    id,
                    *at,
                    caller.map(|(_, tag)| tag),
                    &concerns.social,
                );
            }
            (
                SocialHint::GroupCreate,
                SocialResponse::Group {
                    response: GroupResponse::Created { id },
                },
            ) if !concerns.social.is_empty() => {
                self.tell_thread(&concerns.social, "created", id);
            }
            (
                SocialHint::GroupChange { id, action },
                SocialResponse::Group {
                    response: GroupResponse::Done,
                },
            ) if !concerns.social.is_empty() => {
                self.tell_thread(&concerns.social, action, &id);
            }
            (SocialHint::Contact { tag, action }, _) => {
                let caller = self.caller_for(session, &concerns.social).await;
                self.tell_contact(&concerns.social, concerns.pair, tag, action, caller);
            }
            _ => self.tell(concerns),
        }
    }

    async fn notifications(
        &self,
        request: central_api::notifications::NotificationRequest,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        if matches!(
            &request,
            central_api::notifications::NotificationRequest::Subscribe { .. }
        ) && self.push_key.is_none()
        {
            return Err(Error::Unavailable);
        }
        let mut state = self
            .store
            .notifications(bearer.ok_or(Error::Rejected)?, request)
            .await?;
        state.public_key.clone_from(&self.push_key);
        Ok(Response::Notifications { state })
    }

    /// The session's own requests, on either listener: its status, its
    /// renewal (up to 12 hours after the sign-in) and its end.
    async fn session_request(
        &self,
        request: &Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        let session = surface.session(bearer)?;
        match request {
            Request::RenewSession => Ok(Response::Renewed {
                expires_at: self.store.renew_session(session).await?,
            }),
            Request::Logout => {
                self.store.logout(session).await?;
                // Every push socket ends with its session.
                self.live.ended(&session.digest());
                Ok(Response::Done)
            }
            Request::SessionStatus => {
                let status = self.store.session_status(session).await?;
                Ok(match surface {
                    Surface::Native | Surface::Page => Response::SessionStatus {
                        identity: status.identity,
                        expires_at: status.expires_at,
                        migration_closed: status.migration_closed,
                    },
                    // The page shows the name; the native answer stays as old
                    // clients decode it.
                    Surface::Browser => Response::BrowserStatus {
                        identity: status.identity,
                        username: status.username,
                        expires_at: status.expires_at,
                    },
                })
            }
            _ => Err(Error::Rejected),
        }
    }

    /// The account page's requests (`docs/accounts/web-accounts.md`): on either
    /// listener what the game client's account page has too, the session's
    /// account, its picture, a display name for an account without one, its
    /// sessions and its public page; on the browser listener alone
    /// ([`browser_only`]) the rest and administration
    /// (`docs/administration.md`).
    async fn account_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        let session = surface.session(bearer)?;
        let request = match request {
            // An account's own picture (`docs/accounts/profile-pictures.md`).
            Request::Picture { request } => return self.picture_request(request, session).await,
            Request::Owner { request } => return self.owner_request(request, session).await,
            Request::AccountSummary => {
                let summary = self.store.account_summary(session).await?;
                return Ok(Response::AccountSummary {
                    identity: summary.identity,
                    username: summary.username,
                    display_name: summary.display_name,
                    tag: summary.tag,
                    source: summary.source,
                    recovery: summary.recovery,
                    // Administration is the website's: a client's bearer is
                    // not told that it is an administrator's.
                    admin: summary.admin && surface == Surface::Browser,
                    signed_in_at: summary.signed_in_at,
                    expires_at: summary.expires_at,
                });
            }
            Request::SetDisplayName { display_name } => {
                self.store.set_display_name(session, &display_name).await?;
                return Ok(Response::Done);
            }
            request => request,
        };
        let Session::Browser(cookie) = session else {
            return Err(Error::Rejected);
        };
        match request {
            Request::Admin { request } => self.admin_request(request, bearer, surface).await,
            Request::SetRecovery { recovery } => {
                self.store.set_recovery(cookie, &recovery).await?;
                Ok(Response::Done)
            }
            Request::ProfileDetails => Ok(Response::ProfileDetails {
                details: self.store.profile_details(cookie).await?,
            }),
            Request::SetProfileDetails { details } => {
                self.store.set_profile_details(cookie, &details).await?;
                Ok(Response::Done)
            }
            Request::OwnBadges => Ok(Response::OwnBadges {
                badges: Box::new(self.store.own_badges(cookie).await?),
            }),
            _ => Err(Error::Rejected),
        }
    }

    async fn discover(&self, username: &str) -> Result<Response, Error> {
        let discovery = if let Some(identity) = self.store.discover(username).await? {
            Discovery::Central { identity }
        } else if self.legacy_discovery {
            Discovery::Legacy
        } else {
            return Err(Error::Rejected);
        };
        Ok(Response::Discovery { discovery })
    }

    /// A proof-of-work challenge for one registration
    /// (`docs/accounts/registration-abuse.md`), or word that an administrator closed
    /// registration. What the listener saw of the request and what the page
    /// reported of its browser (`signals`) only make it harder: no request
    /// is ever refused for its look.
    async fn register_challenge(
        &self,
        surface: Surface,
        seen: Seen,
        signals: u8,
        invite_code: Option<&str>,
    ) -> Result<Response, Error> {
        if surface != Surface::Browser {
            return Err(Error::Rejected);
        }
        let allowed = if self.store.registration_open().await? {
            true
        } else if let Some(code) = invite_code {
            self.store.invite_can_register(code).await?
        } else {
            false
        };
        if !allowed {
            return Ok(Response::RegistrationClosed);
        }
        let issued = self
            .challenges
            .lock()
            .map_err(|_| Error::Unavailable)?
            .issue(Instant::now(), challenge::points(seen, signals))?;
        Ok(Response::RegisterWork {
            nonce: issued.nonce,
            parts: issued.work.parts,
            difficulty: issued.work.difficulty,
            memory: issued.work.memory,
            passes: issued.work.passes,
            expires_at: issued.expires_at,
        })
    }

    /// The request for the older, SHA-256 proof: this service issues none,
    /// so no nonce comes of it and nothing is kept. The answer is the one
    /// a page from before has words for, registration is paused; a page of
    /// this build never asks this of a Central that answers its own
    /// request (`docs/accounts/registration-abuse.md` §"A proof that costs memory").
    fn older_challenge(surface: Surface) -> Result<Response, Error> {
        if surface != Surface::Browser {
            return Err(Error::Rejected);
        }
        Ok(Response::RegistrationClosed)
    }

    async fn register(
        &self,
        username: &str,
        display_name: Option<&str>,
        (nonce, counters): (&str, &[u64]),
        invite_code: Option<&str>,
        (surface, seen, visit): (Surface, Seen, Option<central_api::about::Visit>),
    ) -> Result<Response, Error> {
        // Registration has the browser listener's per-address budget; the
        // native surface has none and does not register yet (M6).
        if surface != Surface::Browser {
            return Err(Error::Rejected);
        }
        // The proof of work is checked and spent first, whatever follows,
        // before the name is looked at; the store refuses while registration
        // is closed (unless a live invite code authorises enrollment).
        challenge::prove(
            &self.challenges,
            &self.workers,
            nonce,
            counters,
            Instant::now(),
        )
        .await?;
        let mut visit = self.offers_about().then(|| visit.unwrap_or_default());
        if let Some(v) = &mut visit {
            match self.store.check_answers(&mut v.answers).await? {
                central_api::about::Age::TooYoung => return Ok(Response::TooYoung {}),
                central_api::about::Age::Invalid => return Ok(Response::InvalidAnswer {}),
                central_api::about::Age::Valid => {}
            }
        }
        let browser = std::str::from_utf8(&seen.language)
            .ok()
            .map(|s| s.trim_end_matches('\0').to_owned());
        let ticket = Token::generate()?;
        let identity = self
            .store
            .register_visit(
                username,
                display_name,
                &ticket,
                invite_code,
                visit.map(|v| (v, seen.country, browser)),
            )
            .await?;
        self.challenges
            .lock()
            .map_err(|_| Error::Unavailable)?
            .registered(Instant::now());
        Ok(Response::Enrollment { identity, ticket })
    }

    async fn document_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        let session = surface.session(bearer)?;
        match request {
            Request::ReadDocument => {
                let (revision, document) = self.store.document(session).await?;
                Ok(Response::Document { revision, document })
            }
            Request::WriteDocument {
                expected_revision,
                document,
            } => {
                self.store
                    .write_document(session, expected_revision, &document)
                    .await?;
                Ok(Response::Done)
            }
            Request::ConfirmRestore { revision } => {
                self.store.confirm_restore(session, revision).await?;
                Ok(Response::Done)
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Every legacy operation: the legacy store's sign-in and move
    /// (`legacy.rs`), and the bridge's own, which only a Central without the
    /// store serves. A deployment without the move knows none of them, the
    /// bridge's included.
    async fn legacy(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
        place: Option<Place>,
    ) -> Result<Response, Error> {
        if !self.endpoint.has_legacy_move() {
            return Err(Error::Rejected);
        }
        match request {
            Request::LegacyLogin { username, password } => {
                self.legacy_login(&username, password, surface, place).await
            }
            request @ (Request::LegacyExport
            | Request::LegacyLink { .. }
            | Request::LegacySourcePage { .. }
            | Request::LegacyFinishArchive { .. }) => {
                self.legacy_request(request, bearer, surface).await
            }
            Request::LegacyStatus { legacy_id } => {
                self.bridge(bearer)?;
                if self.legacy.is_some() {
                    return Err(Error::Rejected);
                }
                let (identity, state) = self.store.legacy_status(&legacy_id).await?;
                Ok(Response::LegacyStatus { identity, state })
            }
            request => self.legacy_mutation(request, bearer).await,
        }
    }

    async fn legacy_mutation(
        &self,
        request: Request,
        bearer: Option<&Token>,
    ) -> Result<Response, Error> {
        self.bridge(bearer)?;
        // Central is the source once it holds the legacy store: the bridge
        // reserves, invalidates, closes and carries nothing any more.
        if self.legacy.is_some() {
            return Err(Error::Rejected);
        }
        match request {
            Request::LegacyReserve {
                legacy_id,
                username,
                display_name,
                tag,
            } => {
                let ticket = Token::generate()?;
                let identity = self
                    .store
                    .reserve_legacy(&legacy_id, &username, display_name.as_deref(), tag, &ticket)
                    .await?;
                return Ok(Response::Enrollment { identity, ticket });
            }
            Request::LegacyInvalidate { legacy_id } => {
                self.store.invalidate_legacy(&legacy_id).await?;
            }
            Request::LegacyClose {
                legacy_id,
                identity,
            } => self.store.close_legacy(&legacy_id, identity).await?,
            Request::LegacyProfile {
                legacy_id,
                display_name,
                tag,
            } => {
                self.store
                    .legacy_profile(&legacy_id, display_name.as_deref(), tag)
                    .await?;
            }
            _ => return Err(Error::Rejected),
        }
        Ok(Response::Done)
    }

    async fn enrollment_challenge(
        &self,
        ticket: &Token,
        message: Vec<u8>,
    ) -> Result<Response, Error> {
        let identity = self.store.enrollment(ticket).await?;
        let context = self.context(identity)?;
        let permit = self
            .workers
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Busy)?;
        let keys = self.keys.clone();
        let message = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            keys.enrollment_response(context, &message)
                .map_err(|_| Error::Rejected)
        })
        .await
        .map_err(|_| Error::Unavailable)??;
        Ok(Response::EnrollmentChallenge { message })
    }

    async fn enrollment_finish(&self, request: Request) -> Result<Response, Error> {
        let Request::EnrollmentFinish {
            ticket,
            record,
            wrapped_master,
            document,
            recovery,
        } = request
        else {
            return Err(Error::Rejected);
        };
        let concerns = self
            .store
            .enroll_concerning(
                &ticket,
                &record,
                &wrapped_master,
                &document,
                recovery.as_deref(),
            )
            .await?;
        self.tell(&concerns);
        Ok(Response::Done)
    }
}

/// Social requests the native listener refuses. A picture's report is the
/// website's: the game client reads keys, not reports. The keys of tags
/// (`Pictures`) are served on both listeners by the same rules since M6
/// (19.11.2026, `docs/accounts/profile-pictures.md`), so the game client can show
/// the pictures of the people it lists.
enum SocialHint {
    ChatSend { conv: String },
    GroupCreate,
    GroupChange { id: String, action: &'static str },
    Contact { tag: u32, action: ContactAction },
    Other,
}

const fn group_action(change: &GroupChange) -> &'static str {
    match change {
        GroupChange::Rename { .. } => "renamed",
        GroupChange::SetDescription { .. } => "description",
        GroupChange::SetAdmin { .. } => "admin",
        GroupChange::RemovePicture => "picture",
        GroupChange::Invite { .. } => "invited",
        GroupChange::Join => "accepted",
        GroupChange::Withdraw { .. } => "withdrawn",
        GroupChange::Remove { .. } => "removed",
        GroupChange::Transfer { .. } => "transferred",
        GroupChange::Delete => "deleted",
    }
}

fn social_hint(request: &SocialRequest) -> SocialHint {
    match request {
        SocialRequest::Chat {
            request: ChatRequest::Send { conv, .. },
        } => SocialHint::ChatSend { conv: conv.clone() },
        SocialRequest::Group {
            request: GroupRequest::Create { .. },
        } => SocialHint::GroupCreate,
        SocialRequest::Group {
            request: GroupRequest::Change { id, change },
        } => SocialHint::GroupChange {
            id: id.clone(),
            action: group_action(change),
        },
        SocialRequest::Contact { tag, change } => SocialHint::Contact {
            tag: *tag,
            action: *change,
        },
        _ => SocialHint::Other,
    }
}

fn native_refuses(request: &SocialRequest) -> bool {
    matches!(
        request,
        central_api::social::SocialRequest::ReportPicture { .. }
    )
}

impl IdentityService {
    /// One more `event` from `country` this month (`docs/administration.md`
    /// §"Countries (18 December 2026)"): the listener looked the country
    /// up, and only its two letters came in, and only while the operator
    /// named a table. Never a refusal: what was done stands, and a count
    /// that could not be written is lost.
    async fn counted(&self, country: Country, event: CountryEvent) {
        let _ = self.store.count_country(country, event).await;
    }
}

#[cfg(test)]
mod tests {
    use super::{Privilege, Request, native_refuses, privilege};
    use central_api::picture::{MAX_PICTURE_TAGS, PictureReason};
    use central_api::social::SocialRequest;

    #[test]
    fn both_administration_listeners_use_the_password_check() {
        for request in [
            Request::Admin {
                request: central_api::admin::AdminRequest::Overview,
            },
            Request::AdminClient {
                request: central_api::admin::client::Ask::Overview {},
            },
        ] {
            assert!(matches!(
                privilege(&request),
                Some(Privilege::Administration)
            ));
        }
    }

    #[test]
    fn the_native_listener_reads_picture_keys_and_files_no_report() {
        for tags in [vec![], vec![0x1a2b], vec![7; MAX_PICTURE_TAGS]] {
            assert!(!native_refuses(&SocialRequest::Pictures { tags }));
        }
        assert!(native_refuses(&SocialRequest::ReportPicture {
            tag: 0x1a2b,
            key: [1; 16],
            reason: PictureReason::Hate,
            note: None,
        }));
        assert!(!native_refuses(&SocialRequest::Contacts));
        assert!(!native_refuses(&SocialRequest::Lookup { tag: 0x1a2b }));
    }
}
