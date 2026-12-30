//! An account's own sessions, public page and gateways (`docs/accounts/browser.md`
//! §"The account area" and §"From the game client"): the session is checked
//! again by the store in the transaction that acts. Its sessions, its devices
//! and its public page the game client's session may ask for too; its gateways and
//! tokens only the website's cookie, and minting one needs a password sign-in
//! less than 30 minutes old.
use super::{Error, IdentityService, Response, Token};
use central_api::owner::{OwnerAnswer, OwnerRequest};
use central_postgres::{Session, SessionOf};

impl IdentityService {
    pub(super) async fn owner_request(
        &self,
        request: OwnerRequest,
        session: Session<'_>,
    ) -> Result<Response, Error> {
        let answer = match (request, session) {
            (OwnerRequest::Sessions, _) => OwnerAnswer::Sessions {
                sessions: self.store.owner_sessions(session).await?,
            },
            (OwnerRequest::PageSession, _) => OwnerAnswer::PageSession {
                session: self.store.owner_page_session(session).await?,
            },
            // Each ends another's; its own ends with `Logout`. The page ends no
            // installed client's: its list does not have it (`page.rs`).
            (OwnerRequest::EndClientSession, Session::Browser(_)) => {
                return self.end_session(session, SessionOf::Native).await;
            }
            (OwnerRequest::EndBrowserSession, Session::Native(_) | Session::Page(_)) => {
                return self.end_session(session, SessionOf::Browser).await;
            }
            (OwnerRequest::EndPageSession, Session::Browser(_) | Session::Native(_)) => {
                return self.end_session(session, SessionOf::Page).await;
            }
            (OwnerRequest::PlaySessions, _) => OwnerAnswer::PlaySessions {
                sessions: self.store.owner_play_sessions(session).await?,
            },
            (OwnerRequest::EndPlaySession { session: play }, _) => {
                self.store.end_owner_play(session, play).await?;
                return Ok(Response::Done);
            }
            // The devices that sign in with a key of their own, for the installed
            // client and the website; the page's list has none (`page.rs`).
            (OwnerRequest::Devices {}, Session::Browser(_) | Session::Native(_)) => {
                OwnerAnswer::Devices {
                    devices: self.store.owner_devices(session).await?,
                }
            }
            (OwnerRequest::RemoveDevice { device }, Session::Browser(_) | Session::Native(_)) => {
                return self.remove_devices(session, Some(device)).await;
            }
            (OwnerRequest::RemoveDevices {}, Session::Browser(_) | Session::Native(_)) => {
                return self.remove_devices(session, None).await;
            }
            (OwnerRequest::PublicPage, _) => OwnerAnswer::PublicPage {
                shown: self.store.profile_shown(session).await?,
            },
            (OwnerRequest::ShowPublicPage { shown }, _) => {
                self.store.show_profile(session, shown).await?;
                return Ok(Response::Done);
            }
            (request, Session::Browser(cookie)) => {
                return self.owned_gateways(request, cookie).await;
            }
            (_, Session::Native(_) | Session::Page(_) | Session::PageOf(_)) => {
                return Err(Error::Rejected);
            }
        };
        Ok(Response::Owner { answer })
    }

    async fn end_session(&self, asked_by: Session<'_>, of: SessionOf) -> Result<Response, Error> {
        let account = self.store.end_session_of(asked_by, of).await?;
        self.sessions_changed(&account);
        Ok(Response::Done)
    }

    async fn remove_devices(
        &self,
        session: Session<'_>,
        device: Option<[u8; 16]>,
    ) -> Result<Response, Error> {
        let account = self.store.remove_devices(session, device).await?;
        // The session a removed device made is over.
        self.sessions_changed(&account);
        Ok(Response::Done)
    }

    /// The gateways an account owns and their tokens, on the website alone.
    async fn owned_gateways(
        &self,
        request: OwnerRequest,
        cookie: &Token,
    ) -> Result<Response, Error> {
        let answer = match request {
            OwnerRequest::Gateways => OwnerAnswer::Gateways {
                gateways: self.store.owner_gateways(cookie).await?,
            },
            OwnerRequest::AddGateway { origin, name } => {
                // the official gateway's origins are the bridge's alone
                if self.is_official(&origin) {
                    return Err(Error::Conflict);
                }
                OwnerAnswer::GatewayAdded {
                    gateway: self
                        .store
                        .add_gateway(cookie, &origin, &name, self.development)
                        .await?,
                }
            }
            OwnerRequest::UpdateGateway { gateway, name } => {
                self.store
                    .update_own_gateway(cookie, gateway, &name)
                    .await?;
                return Ok(Response::Done);
            }
            OwnerRequest::DeleteGateway { gateway } => {
                self.store.delete_own_gateway(cookie, gateway).await?;
                return Ok(Response::Done);
            }
            OwnerRequest::CreateToken {
                gateway,
                name,
                scopes,
                days,
            } => {
                let token = Token::generate()?;
                let (id, expires_at) = self
                    .store
                    .create_gateway_token(cookie, gateway, &name, scopes, days, &token)
                    .await?;
                OwnerAnswer::TokenCreated {
                    id,
                    token,
                    expires_at,
                }
            }
            OwnerRequest::RevokeToken { token } => {
                self.store.revoke_own_gateway_token(cookie, token).await?;
                return Ok(Response::Done);
            }
            _ => return Err(Error::Rejected),
        };
        Ok(Response::Owner { answer })
    }
}
