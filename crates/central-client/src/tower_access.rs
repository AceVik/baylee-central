use crate::{Error, Request, Response, Transport};
use central_api::{Endpoint, Token, tower_access::Identity};

/// The one Tower authority a Tower credential of `endpoint`'s may be for: `https`
/// outside development, and never the other deployment's.
pub(crate) fn destination(endpoint: &Endpoint, origin: &str) -> Result<(), Error> {
    central_api::gateway::validate_origin(origin, !endpoint.is_deployed())?;
    if endpoint.takes_tower(origin) {
        Ok(())
    } else {
        Err(Error::Rejected)
    }
}

/// Introspect a Tower bearer through the configured Central transport. The caller
/// supplies its own configured origin, never an origin from the incoming request.
/// Call before every account operation; an expiry is not permission to cache logout.
/// # Errors
/// Wrong credential scope/origin, stale session, current terms missing or transport failure.
pub fn tower_identity(
    transport: &impl Transport,
    token: &Token,
    own_origin: &str,
) -> Result<Identity, Error> {
    destination(transport.endpoint(), own_origin)?;
    match transport.exchange(&Request::TowerIdentity {}, Some(token.into()))? {
        Response::TowerIdentity { identity } if identity.origin == own_origin => Ok(identity),
        _ => Err(Error::Rejected),
    }
}
