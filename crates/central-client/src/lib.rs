//! Native account SDK with injected transport. No database, server keys or UI dependency.
#![forbid(unsafe_code)]

use central_api::{
    Bearer, Endpoint, Error, SignedToken, Token,
    wire::{Discovery, Identity, Request, Response},
};
use central_crypto::{
    Context,
    opaque::{Enrollment, Login},
    vault::{MasterKey, ObjectContext, WrappedMasterKey},
};
use zeroize::Zeroizing;

mod about;
mod account;
pub mod advent;
pub mod ai_runner;
pub mod assistant;
mod awards;
mod book;
pub mod challenges;
pub mod chat;
mod deletion;
pub mod device;
mod email;
mod export;
mod games;
mod gateways;
mod legacy;
mod objects;
pub mod page;
mod pairing;
mod password;
mod pictures;
mod presence;
pub mod ranked;
mod reset;
mod session;
mod social;
mod terms;
mod tower_access;
mod tower_awards;
pub use account::AccountSummary;
pub use ai_runner::ai_runner_session;
pub use awards::player_awards;
pub use book::{gateway_players, player_decks, player_seasons};
pub use central_crypto::pairing::PairingSecret;
pub use deletion::Deletion;
pub use email::reset_mail;
pub use games::player_games;
pub use gateways::{
    GatewayRegistration, PublicFigures, gateway_directory, gateway_pulse, public_figures,
    public_population,
};
pub use legacy::{LegacyEnrollment, legacy_login};
pub use objects::ObjectDocument;
pub use pairing::{PairedAccount, Pairing, claim};
pub use password::MIN_PASSWORD_CHARS;
pub use pictures::{OwnPicture, PictureFile, picture_path};
pub use presence::{read_presence, read_table};
pub use reset::{ResetData, reset};
pub use session::Session;
pub use terms::{TermsStatus, central_terms, gateway_terms};
pub use tower_access::tower_identity;
pub use tower_awards::deliver_tower_award;

/// Transport contract: verified HTTPS in live mode, no redirects, bounded bodies/timeouts,
/// no ambient proxy credentials and no logging of headers, bodies or remote diagnostics.
/// A transport is constructed for exactly one [`Endpoint`], never supplied by a gateway.
/// The installed client's sends to [`Endpoint::native_url`]; the one of Baylee's own page
/// to [`Endpoint::page_url`], without credentials of the browser's.
pub trait Transport {
    /// Endpoint selected by the client/operator configuration.
    fn endpoint(&self) -> &Endpoint;
    /// Exchange exactly one protocol request, with the [`central_api::PROTOCOL_HEADER`] header,
    /// and answer [`Error::UpdateRequired`] to [`central_api::UPDATE_REQUIRED_STATUS`]. Errors
    /// must not authorize legacy fallback.
    ///
    /// # Errors
    /// Returns redacted transport, authentication, conflict or capacity errors.
    fn exchange(&self, request: &Request, bearer: Option<Bearer<'_>>) -> Result<Response, Error>;

    /// Send one file (`PUT`) to the native route `path` with its media type as
    /// `Content-Type`, its length as `Content-Length`, the
    /// [`central_api::PROTOCOL_HEADER`] header and `bearer`, and answer the
    /// `200`'s JSON body, at most 64 KiB. Every other status is the error it is
    /// for [`Self::exchange`]. Central reads the file within 20 seconds and
    /// converts it before it answers, which can take 50 in all.
    ///
    /// The transport of Baylee's own page sends the same file as a `POST` to
    /// [`Endpoint::page_picture_url`] instead, the one upload it has.
    ///
    /// A transport that sends no files keeps this answer.
    ///
    /// # Errors
    /// As [`Self::exchange`].
    fn upload(
        &self,
        _path: &'static str,
        _media_type: &'static str,
        _file: &[u8],
        _bearer: Bearer<'_>,
    ) -> Result<Vec<u8>, Error> {
        Err(Error::Unavailable)
    }
}

fn context(endpoint: &Endpoint, identity: Identity) -> Result<Context, Error> {
    Context::new(endpoint.issuer(), identity.account, identity.epoch).map_err(|_| Error::Rejected)
}

/// Resolve the login mapping. `Legacy` permits [`legacy_login`] at this same
/// Central, live or the explicit development endpoint; never another
/// destination for the password. Staging has no such move, so the answer is a
/// refusal there.
///
/// # Errors
/// Rejects malformed mappings and unavailable transports.
pub fn discover(transport: &impl Transport, username: String) -> Result<Discovery, Error> {
    let Response::Discovery { discovery } =
        transport.exchange(&Request::Discover { username }, None)?
    else {
        return Err(Error::Rejected);
    };
    match &discovery {
        Discovery::Central { identity } => {
            context(transport.endpoint(), *identity)?;
        }
        Discovery::Legacy if !transport.endpoint().has_legacy_move() => {
            return Err(Error::Rejected);
        }
        Discovery::Legacy => {}
    }
    Ok(discovery)
}

/// Complete OPAQUE before issuing an SDK session, unwrap its key, then restore its document.
/// Application schema validation must finish before [`Session::confirm_restored`] is called.
///
/// # Errors
/// Wrong password, substituted identity/wrapper, corrupt document and transport failure all reject.
pub fn login(
    transport: &impl Transport,
    identity: Identity,
    password: String,
) -> Result<Session, Error> {
    login_with_notice(transport, identity, password, |_| {})
}

/// Sign in and pass a suspension notice only after a correct password.
/// Treat the reason as plain text and never log it.
/// # Errors
/// As [`login`]. A suspension returns `Rejected` after the callback.
pub fn login_with_notice(
    transport: &impl Transport,
    identity: Identity,
    password: String,
    notice: impl FnOnce(central_api::admin::client::Suspension),
) -> Result<Session, Error> {
    let mut session = password_session(transport, identity, password, None, notice)?;
    if let Err(error) = session.refresh(transport) {
        let _ = session.logout(transport);
        return Err(error);
    }
    Ok(session)
}

/// A first sign-in or a new proof for the live session presented at the finish.
fn password_session(
    transport: &impl Transport,
    identity: Identity,
    password: String,
    previous: Option<&Session>,
    notice: impl FnOnce(central_api::admin::client::Suspension),
) -> Result<Session, Error> {
    let context = context(transport.endpoint(), identity)?;
    let (login, message) = Login::start(password, context).map_err(|_| Error::Rejected)?;
    let Response::LoginChallenge { attempt, message } =
        transport.exchange(&Request::LoginStart { identity, message }, None)?
    else {
        return Err(Error::Rejected);
    };
    let result = login.finish(&message).map_err(|_| Error::Rejected)?;
    let answer = transport.exchange(
        &Request::LoginFinish {
            attempt,
            message: result.finalization,
        },
        previous.map(|session| (&session.token).into()),
    )?;
    if let Response::Suspended { suspension } = answer {
        notice(suspension);
        return Err(Error::Rejected);
    }
    let Response::Session {
        token,
        identity: answered,
        wrapped_master,
    } = answer
    else {
        return Err(Error::Rejected);
    };
    let master = (|| {
        if answered.account != identity.account || answered.epoch != identity.epoch {
            return Err(Error::Rejected);
        }
        let wrapped = WrappedMasterKey::from_bytes(&wrapped_master).map_err(|_| Error::Rejected)?;
        let master = result
            .wrapping_key
            .unwrap(&wrapped)
            .map_err(|_| Error::Rejected)?;
        if let Some(session) = previous {
            let check = |key: &MasterKey| key.key_check(context).map_err(|_| Error::Rejected);
            if check(&master)?.as_bytes() != check(session.master()?)?.as_bytes() {
                return Err(Error::Rejected);
            }
        }
        Ok(master)
    })();
    let master = match master {
        Ok(master) => master,
        Err(error) => {
            let _ = transport.exchange(&Request::Logout, Some((&token).into()));
            return Err(error);
        }
    };
    Ok(Session::new(
        transport.endpoint().clone(),
        identity,
        token,
        master,
    ))
}

/// Enroll only with a bridge-authorized capability and a fully prepared initial document.
/// The SDK never grants ownership or deletes the legacy source. Login/restore follows separately.
///
/// # Errors
/// Rejects malformed enrollment, oversized data, encryption errors and failed/ambiguous commits.
pub fn enroll(
    transport: &impl Transport,
    identity: Identity,
    ticket: Token,
    password: String,
    document: &[u8],
) -> Result<(), Error> {
    let context = context(transport.endpoint(), identity)?;
    let (enrollment, message) =
        Enrollment::start(password, context).map_err(|_| Error::Rejected)?;
    let start = Request::EnrollmentStart { ticket, message };
    let Response::EnrollmentChallenge { message } = transport.exchange(&start, None)? else {
        return Err(Error::Rejected);
    };
    let result = enrollment.finish(&message).map_err(|_| Error::Rejected)?;
    let master = MasterKey::generate().map_err(|_| Error::Unavailable)?;
    let wrapped = result
        .wrapping_key
        .wrap(&master)
        .map_err(|_| Error::Unavailable)?;
    let object = ObjectContext::new(context, identity.account, 1).map_err(|_| Error::Rejected)?;
    let document = master
        .seal_object(object, document)
        .map_err(|_| Error::Rejected)?;
    let Request::EnrollmentStart { ticket, .. } = start else {
        return Err(Error::Rejected);
    };
    let request = Request::EnrollmentFinish {
        ticket,
        record: result.upload,
        wrapped_master: wrapped.as_bytes().to_vec(),
        document,
        recovery: None,
    };
    match transport.exchange(&request, None)? {
        Response::Done => Ok(()),
        _ => Err(Error::Rejected),
    }
}

/// Zeroizing plaintext account document returned only after authentication/decryption.
pub type Document = Zeroizing<Vec<u8>>;

/// Active announcements in order of importance. Display matching languages as plain
/// text. A service without this request has no announcements to show.
/// # Errors
/// Invalid response or transport failure.
pub fn announcements(
    transport: &impl Transport,
) -> Result<Vec<central_api::admin::client::Notice>, Error> {
    Ok(book::known(
        transport.exchange(&Request::Announcements {}, None),
        |r| match r {
            Response::Announcements { items } => Some(items),
            _ => None,
        },
    )?
    .unwrap_or_default())
}
