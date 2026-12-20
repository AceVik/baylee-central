//! An account's own sessions and gateways on the website (`docs/web-accounts.md`
//! §"The account area"): on the browser listener only, with the cookie's
//! session, checked again by the store in the transaction that acts. Minting
//! a token needs a password sign-in less than 30 minutes old.
use super::{Error, IdentityService, Response, Token};
use central_api::owner::{OwnerAnswer, OwnerRequest};

impl IdentityService {
    pub(super) async fn owner_request(
        &self,
        request: OwnerRequest,
        cookie: &Token,
    ) -> Result<Response, Error> {
        let answer = match request {
            OwnerRequest::Sessions => OwnerAnswer::Sessions {
                sessions: self.store.owner_sessions(cookie).await?,
            },
            OwnerRequest::EndClientSession => {
                let account = self.store.end_client_session(cookie).await?;
                self.sessions_changed(&account);
                return Ok(Response::Done);
            }
            OwnerRequest::PlaySessions => OwnerAnswer::PlaySessions {
                sessions: self.store.owner_play_sessions(cookie).await?,
            },
            OwnerRequest::EndPlaySession { session } => {
                self.store.end_owner_play(cookie, session).await?;
                return Ok(Response::Done);
            }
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
        };
        Ok(Response::Owner { answer })
    }
}
