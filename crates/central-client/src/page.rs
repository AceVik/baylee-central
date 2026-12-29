//! Signing in from Baylee's own page (`docs/page-sign-in.md`): the page's half,
//! and a signed-in session as bytes for the page's reload.
//!
//! The page asks with a public key and a challenge and leaves for the website.
//! What it needs for the answer is put away meanwhile, sealed by the browser.
//! The website's answer comes in the address's fragment: a code, the seal's
//! secret and the state the page began with. The page redeems the code once with
//! its verifier and opens the master key with its private key and the secret,
//! exactly as a paired client does ([`crate::Pairing`]).
//!
//! Every value put away here is a secret. The caller seals it before it is
//! stored and forgets it with the answer or after ten minutes; this library
//! writes nothing and reads no clock.
use super::{
    Endpoint, Error, MasterKey, PairedAccount, Request, Response, Session, Token, Transport,
    context,
};
use central_api::{
    Bearer, SignedToken,
    page::{PageSocket, SITE_PATH},
    tower_access::Identity as TowerIdentity,
    wire::Identity,
};
use central_crypto::pairing::{ClientPairing, PairingSecret, SealBinding};
use zeroize::Zeroizing;

/// The first byte of either form put away, so that a page of another version
/// takes up nothing it would misread.
const VERSION: u8 = 1;
/// A sign-in put away: version, issuer, state, private key and verifier.
const SIGN_IN: usize = 1 + 4 * 32;
/// A session put away before its token's text: version, issuer, account, epoch
/// and master key.
const SESSION: usize = 1 + 32 + 16 + 8 + 32;

/// A sign-in the page began and has no answer to yet: its key pair, its verifier
/// and its state. All are wiped when it is dropped.
pub struct PageSignIn {
    endpoint: Endpoint,
    state: Zeroizing<[u8; 32]>,
    client: ClientPairing,
}

impl std::fmt::Debug for PageSignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PageSignIn([REDACTED])")
    }
}

impl PageSignIn {
    /// A new sign-in at `endpoint`.
    ///
    /// # Errors
    /// `Unavailable` without randomness; never a predictable fallback.
    pub fn begin(endpoint: &Endpoint) -> Result<Self, Error> {
        Ok(Self {
            endpoint: endpoint.clone(),
            state: Token::generate()?.to_secret_bytes(),
            client: ClientPairing::generate().map_err(|_| Error::Unavailable)?,
        })
    }

    /// Where the browser goes: the website's consent page, with this sign-in's
    /// public halves in the fragment, which no server is sent.
    #[must_use]
    pub fn address(&self) -> String {
        format!(
            "{}{SITE_PATH}#key={}&challenge={}&state={}",
            self.endpoint.site(),
            hex(self.client.public_key()).as_str(),
            hex(&self.client.challenge()).as_str(),
            hex(&self.state).as_str(),
        )
    }

    /// This sign-in for the time the browser is away. Secret: seal it at once.
    #[must_use]
    pub fn put_away(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(SIGN_IN));
        bytes.push(VERSION);
        bytes.extend_from_slice(&self.endpoint.issuer());
        bytes.extend_from_slice(self.state.as_ref());
        bytes.extend_from_slice(self.client.put_away().as_ref());
        bytes
    }

    /// The sign-in [`Self::put_away`] gave the bytes of.
    ///
    /// # Errors
    /// `Rejected` for bytes of another version, length or Central.
    pub fn take_up(endpoint: &Endpoint, bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() != SIGN_IN || bytes[0] != VERSION || bytes[1..33] != endpoint.issuer() {
            return Err(Error::Rejected);
        }
        let mut state = Zeroizing::new([0; 32]);
        state.copy_from_slice(&bytes[33..65]);
        Ok(Self {
            endpoint: endpoint.clone(),
            state,
            client: ClientPairing::take_up(&bytes[65..]).map_err(|_| Error::Rejected)?,
        })
    }

    /// The website's answer, `code`, `secret` and `state` once each in the
    /// address's `fragment` (with or without its `#`), redeemed once: the
    /// session, with the master key opened from the seal, and the account for
    /// the client's own question.
    ///
    /// An answer to another question than this one is refused before anything is
    /// sent: a code somebody else had approved would sign this browser in to
    /// their account. A seal that does not open ends the session it came with.
    /// Whatever comes of it, this sign-in is over.
    ///
    /// # Errors
    /// `Rejected` for a fragment that is no answer to this sign-in, a code
    /// Central does not take, a seal that does not open, or a session that
    /// cannot read its document; transport failures.
    pub fn redeem(
        self,
        transport: &impl Transport,
        fragment: &str,
    ) -> Result<(Session, PairedAccount), Error> {
        if transport.endpoint() != &self.endpoint {
            return Err(Error::Rejected);
        }
        let answer = Answer::read(fragment)?;
        // Tokens compare by digest: no byte of the state is compared itself.
        if answer.state.digest() != Token::from_secret_bytes(self.state.clone()).digest() {
            return Err(Error::Rejected);
        }
        let handle = answer.code.to_secret_bytes();
        let Response::PageSession {
            token,
            identity,
            username,
            display_name,
            tag,
            sealed,
            seal_until,
            ..
        } = transport.exchange(
            &Request::PageRedeem {
                code: answer.code,
                verifier: self.client.verifier().to_vec(),
            },
            None,
        )?
        else {
            return Err(Error::Rejected);
        };
        let master = context(&self.endpoint, identity).and_then(|context| {
            let binding = SealBinding {
                context,
                handle: *handle,
                expires_at: seal_until,
            };
            self.client
                .open(&answer.secret, &sealed, &binding)
                .map_err(|_| Error::Rejected)
        });
        let master = match master {
            Ok(master) => master,
            Err(error) => {
                let _ = transport.exchange(&Request::Logout, Some((&token).into()));
                return Err(error);
            }
        };
        let mut session = Session::new(self.endpoint, identity, token, master);
        if let Err(error) = session.refresh(transport) {
            let _ = session.logout(transport);
            return Err(error);
        }
        Ok((
            session,
            PairedAccount {
                username,
                display_name,
                tag,
            },
        ))
    }
}

/// What the website sent back.
struct Answer {
    code: Token,
    secret: PairingSecret,
    state: Token,
}

impl Answer {
    /// Exactly the three fields, once each, in any order.
    fn read(fragment: &str) -> Result<Self, Error> {
        let (mut code, mut secret, mut state) = (None, None, None);
        for field in fragment.strip_prefix('#').unwrap_or(fragment).split('&') {
            let (name, value) = field.split_once('=').ok_or(Error::Rejected)?;
            let slot = match name {
                "code" => &mut code,
                "secret" => &mut secret,
                "state" => &mut state,
                _ => return Err(Error::Rejected),
            };
            if slot.replace(Token::from_hex(value)?).is_some() {
                return Err(Error::Rejected);
            }
        }
        let secret = secret.ok_or(Error::Rejected)?.to_secret_bytes();
        Ok(Self {
            code: code.ok_or(Error::Rejected)?,
            secret: PairingSecret::from_bytes(secret.as_ref()).map_err(|_| Error::Rejected)?,
            state: state.ok_or(Error::Rejected)?,
        })
    }
}

fn hex(bytes: &[u8; 32]) -> Zeroizing<String> {
    Token::from_secret_bytes(Zeroizing::new(*bytes)).hex()
}

/// A one-use ticket for one socket of the page.
#[derive(Debug)]
pub struct SocketTicket {
    /// Where the socket is opened, as an `http` or `https` origin.
    pub origin: String,
    /// The ticket: its 64 hex digits are the socket's first message, one binary
    /// message, never part of an address.
    pub ticket: Token,
    /// Its end, in Unix seconds, half a minute away.
    pub expires_at: i64,
}

impl Session {
    /// This session for the page's own reload: its bearer, account and master
    /// key. Secret: the caller seals it at once under a key the browser's
    /// scripts cannot read, and forgets it when the player signs out.
    ///
    /// # Errors
    /// `Rejected` for a runner's session, which has no master key.
    pub fn put_away(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        let master = self.master()?.put_away();
        let token = self.token.expose().as_bytes();
        let mut bytes = Zeroizing::new(Vec::with_capacity(SESSION + token.len()));
        bytes.push(VERSION);
        bytes.extend_from_slice(&self.endpoint.issuer());
        bytes.extend_from_slice(&self.identity.account);
        bytes.extend_from_slice(&self.identity.epoch.to_be_bytes());
        bytes.extend_from_slice(master.as_ref());
        bytes.extend_from_slice(token);
        Ok(bytes)
    }

    /// The session [`Self::put_away`] gave the bytes of, after asking Central
    /// whether it still lives: its settings are read and opened, as after a
    /// sign-in. As there, it asks for no gateway's token before
    /// [`Self::confirm_restored`].
    ///
    /// # Errors
    /// `Rejected` for bytes of another version or Central, and once the session
    /// ended: the caller forgets the bytes. `Unavailable` and `Busy` say nothing
    /// about the session, and the bytes stay good for another try.
    pub fn take_up(transport: &impl Transport, bytes: &[u8]) -> Result<Self, Error> {
        let endpoint = transport.endpoint().clone();
        let (head, token) = bytes.split_at_checked(SESSION).ok_or(Error::Rejected)?;
        if head[0] != VERSION || head[1..33] != endpoint.issuer() {
            return Err(Error::Rejected);
        }
        let identity = Identity {
            account: head[33..49].try_into().map_err(|_| Error::Rejected)?,
            epoch: u64::from_be_bytes(head[49..57].try_into().map_err(|_| Error::Rejected)?),
        };
        let master = MasterKey::take_up(&head[57..]).map_err(|_| Error::Rejected)?;
        let token = std::str::from_utf8(token).map_err(|_| Error::Rejected)?;
        let token = SignedToken::new(Zeroizing::new(token.to_owned()))?;
        let mut session = Self::new(endpoint, identity, token, master);
        session.refresh(transport)?;
        Ok(session)
    }

    /// A ticket for one of the page's sockets, since a page can send no header
    /// with one.
    ///
    /// # Errors
    /// `Rejected` once the session ended, and for every session but a page's;
    /// `Busy` with too many tickets open; `Unavailable` for the Tower where
    /// Central knows none; transport failures.
    pub fn socket_ticket(
        &self,
        transport: &impl Transport,
        socket: PageSocket,
    ) -> Result<SocketTicket, Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(
            &Request::SocketTicket { socket },
            Some((&self.token).into()),
        )? {
            Response::SocketTicket {
                socket: opened,
                origin,
                ticket,
                expires_at,
            } if opened == socket => Ok(SocketTicket {
                origin,
                ticket,
                expires_at,
            }),
            _ => Err(Error::Rejected),
        }
    }
}

/// For the Tower service: exchange the `ticket` a page showed as its socket's
/// first message for a Tower token of that page's session and the account behind
/// it. `own_origin` is the service's configured one. The token is from then on
/// asked about as an installed client's is ([`crate::tower_identity`]), and the
/// ticket is spent whatever comes of it.
///
/// # Errors
/// A ticket that opens nothing here, a stale session, terms not accepted, or
/// transport failure.
pub fn tower_socket(
    transport: &impl Transport,
    ticket: &Token,
    own_origin: &str,
) -> Result<(Token, TowerIdentity), Error> {
    central_api::gateway::validate_origin(
        own_origin,
        transport.endpoint().legacy_origin().is_none(),
    )?;
    match transport.exchange(&Request::TowerSocket {}, Some(Bearer::from(ticket)))? {
        Response::TowerSocket { token, identity } if identity.origin == own_origin => {
            Ok((token, identity))
        }
        _ => Err(Error::Rejected),
    }
}

#[cfg(test)]
mod tests;
