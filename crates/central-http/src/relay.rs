//! The native ranked relay. Only Central chooses the upstream. No client address,
//! ambient headers or Central credential enter the upstream HTTP or socket handshake.
use crate::mcp::{HandoffEvent, Telemetry};
use central_api::{
    Error, SignedToken, Token,
    ranked::{
        self, Id,
        replica::{
            Fence, SeatRequest, SeatResponse,
            relay::{Call, ModelHandoff, Reply, Secret},
        },
    },
    wire::{Request, Response},
};
use central_identity::{Client, IdentityService, Place, Presented};
use std::sync::Arc;
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

mod capabilities;
#[cfg(test)]
mod transport_tests;
mod upstream;

#[derive(PartialEq, Eq)]
struct Route {
    origin: String,
    game: Option<Id>,
    seat: u8,
}

async fn route(
    identity: &IdentityService,
    client: Client,
    session: &Presented,
    place: Option<Place>,
    fence: Fence,
) -> Result<Route, Error> {
    let request = Request::Ranked {
        request: ranked::Request::Replicate {
            request: SeatRequest::RelayRoute { fence },
        },
    };
    match identity
        .handle_client(client, request, Some(session), place)
        .await?
    {
        Response::Ranked {
            response:
                ranked::Response::Replica {
                    response: SeatResponse::RelayRoute { origin, game, seat },
                },
        } if seat < 2 => Ok(Route { origin, game, seat }),
        _ => Err(Error::Rejected),
    }
}

pub(crate) struct Grant {
    pub(crate) origin: String,
    pub(crate) game: Id,
    pub(crate) seat: u8,
    pub(crate) development: bool,
    pub(crate) upstream_ticket: Zeroizing<String>,
    /// The AI account whose runner holds the session, as the store said when
    /// Central issued the ticket (`IdentityService::relay_runner`); `None`
    /// for every other session. Nothing the client sends sets it: the client
    /// holds a random handle, and this stays in Central's memory.
    pub(crate) runner: Option<[u8; 16]>,
    pub(crate) model_handoff: bool,
    /// Whose session it is: the route is asked for again as that client's.
    client: Client,
    fence: Fence,
    // Revalidate the signed session's expiration, revocation and scoped route on each renewal.
    authorization: Zeroizing<String>,
}

impl Grant {
    /// The ranked match the grant is for.
    pub(crate) const fn match_id(&self) -> Id {
        self.fence.match_id
    }

    /// For the relay socket's tests: a grant for seat `seat` of `match_id`,
    /// a runner's when `runner` names an AI account.
    #[cfg(test)]
    pub(crate) fn synthetic(runner: Option<[u8; 16]>, match_id: Id, seat: u8) -> Self {
        Self {
            origin: "https://primary.invalid".into(),
            game: [3; 16],
            seat,
            development: false,
            upstream_ticket: Zeroizing::new("a".repeat(64)),
            runner,
            model_handoff: false,
            client: Client::Installed,
            fence: Fence {
                match_id,
                generation: 0,
            },
            authorization: Zeroizing::new("synthetic".into()),
        }
    }

    pub(crate) async fn current(&self, identity: &IdentityService) -> bool {
        let Ok(session) = identity.present(&self.authorization, None) else {
            return false;
        };
        let Presented::Session(owner) = &session else {
            return false;
        };
        if self.model_handoff
            && !identity
                .model_relay_runner(owner)
                .await
                .is_ok_and(|id| Some(id) == self.runner)
        {
            return false;
        }
        matches!(route(identity, self.client, &session, None, self.fence).await, Ok(route) if route.origin == self.origin && route.game == Some(self.game) && route.seat == self.seat)
    }
}

#[derive(Clone)]
pub(crate) struct Relay {
    pub(crate) telemetry: Telemetry,
    vault: capabilities::Vault,
    requests: Arc<Semaphore>,
    development: bool,
    client: Client,
}

/// The player's token for the host its relay is about to be admitted at.
async fn admission_token(
    identity: &IdentityService,
    client: Client,
    session: &Presented,
    place: Option<Place>,
    origin: &str,
    fence: Fence,
) -> Result<SignedToken, Error> {
    let request = Request::RankedToken {
        gateway: origin.to_owned(),
        fence,
    };
    match identity
        .handle_client(client, request, Some(session), place)
        .await?
    {
        Response::GatewayToken { token, .. } => Ok(token),
        _ => Err(Error::Rejected),
    }
}

/// Authenticate the delegated worker's audience before consuming any seat
/// handle. The existing upstream transport receives an ordinary socket call.
async fn worker_call(
    identity: &IdentityService,
    owner: &Token,
    call: Call,
) -> Result<(Call, Option<Id>), Error> {
    match call {
        Call::ModelHandoff { game, seat_token } => Ok((
            Call::SocketTicket { game, seat_token },
            Some(identity.model_relay_runner(owner).await?),
        )),
        other => Ok((other, None)),
    }
}

/// Keep what the host says about a returning player's seat.
async fn seat_answered(
    identity: &IdentityService,
    client: Client,
    owner: &Token,
    match_id: Id,
    answer: &upstream::ResultBody,
) -> Result<(), Error> {
    let seated = match answer {
        upstream::ResultBody::Seat { .. } => true,
        upstream::ResultBody::NoSeat => false,
        _ => return Ok(()),
    };
    identity
        .ranked_seat_answered(client, owner, match_id, seated)
        .await
}

impl Relay {
    /// Identify an ordinary relay for shared capacity. A delegated relay must
    /// still have the same model runner it proved before the upstream request.
    async fn confirmed_runner(
        identity: &IdentityService,
        owner: &Token,
        model: Option<Id>,
    ) -> Result<Option<Id>, Error> {
        if let Some(expected) = model {
            if identity.model_relay_runner(owner).await? != expected {
                return Err(Error::Rejected);
            }
            return Ok(Some(expected));
        }
        Ok(identity.relay_runner(owner).await.unwrap_or(None))
    }

    pub(crate) fn new(development: bool, telemetry: Telemetry, client: Client) -> Self {
        Self {
            telemetry,
            vault: capabilities::Vault::default(),
            requests: Arc::new(Semaphore::new(64)),
            development,
            client,
        }
    }

    pub(crate) fn take(&self, bytes: &[u8]) -> Result<Grant, Error> {
        self.vault.take(bytes)
    }

    pub(crate) async fn forward(
        &self,
        identity: &IdentityService,
        presented: Option<&Presented>,
        authorization: &str,
        place: Option<Place>,
        fence: Fence,
        call: Call,
    ) -> Result<Response, Error> {
        if matches!(call, Call::ModelHandoff { .. }) {
            self.telemetry.handoff(HandoffEvent::Request);
        }
        let Some(session @ Presented::Session(owner)) = presented else {
            return Err(Error::Rejected);
        };
        let slot = self
            .requests
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Busy)?;
        let client = self.client;
        let before = route(identity, client, session, place, fence).await?;
        let (call, model_runner) = worker_call(identity, owner, call).await?;
        let scope = capabilities::Scope::new(owner, fence, &before);
        let call = self.vault.authorize(&scope, before.game, call)?;
        let admission = if matches!(call, Call::Admit { .. }) {
            Some(admission_token(identity, client, session, place, &before.origin, fence).await?)
        } else {
            None
        };
        // The vault let it through only for the game Central holds for the match.
        let reclaims = matches!(call, Call::Reclaim { .. });
        let request = upstream::prepare(call, fence, before.game, admission.as_ref())?;
        let (development, origin) = (self.development, before.origin.clone());
        let result = tokio::task::spawn_blocking(move || {
            let _slot = slot;
            upstream::send(&origin, development, &request)
        })
        .await
        .map_err(|_| Error::Unavailable)??;
        let after = route(identity, client, session, place, fence).await?;
        // Registering the second deck may create the game during the request.
        if before.origin != after.origin
            || before.seat != after.seat
            || before.game.is_some() && before.game != after.game
        {
            return Err(Error::Conflict);
        }
        if reclaims {
            seat_answered(identity, client, owner, fence.match_id, &result).await?;
        }
        let reply = match result {
            upstream::ResultBody::Status(status) => upstream::refused(status),
            upstream::ResultBody::NoSeat => upstream::refused(403),
            upstream::ResultBody::Admitted { token, renew_in } => {
                upstream::admitted(self.vault.admission(&scope, token, renew_in)?, renew_in)?
            }
            upstream::ResultBody::Seat { token, game, seat } => {
                let id = after
                    .game
                    .filter(|id| game_id(id) == game && seat == after.seat)
                    .ok_or(Error::Conflict)?;
                upstream::seated(self.vault.seat(&scope, id, token)?, id, seat)?
            }
            upstream::ResultBody::Socket { ticket, ttl, game } => {
                if after.game != Some(game) {
                    return Err(Error::Conflict);
                }
                let runner = Self::confirmed_runner(identity, owner, model_runner).await?;
                let grant = Grant {
                    origin: after.origin,
                    game,
                    seat: after.seat,
                    development,
                    upstream_ticket: Zeroizing::new(ticket.expose().to_owned()),
                    runner,
                    model_handoff: model_runner.is_some(),
                    client,
                    fence,
                    authorization: Zeroizing::new(authorization.to_owned()),
                };
                let ticket = self.vault.issue(grant, ttl)?;
                if model_runner.is_some() {
                    self.telemetry.handoff(HandoffEvent::Issued);
                    Reply::ModelHandoff {
                        handoff: ModelHandoff {
                            fence,
                            game,
                            seat: after.seat,
                            ticket,
                        },
                    }
                } else {
                    Reply::Socket { ticket }
                }
            }
        };
        Ok(Response::Ranked {
            response: ranked::Response::Replica {
                response: SeatResponse::Relayed { reply },
            },
        })
    }
}

pub(crate) fn game_id(id: &Id) -> String {
    let s = central_api::reports::hex(id);
    format!(
        "{}-{}-{}-{}-{}",
        &s[..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..]
    )
}
