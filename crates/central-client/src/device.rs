//! Signing in with a device's own key (`docs/accounts/device-sign-in.md`): the
//! installed client's half.
//!
//! The device keeps 32 random bytes that only its system's check of a finger or a
//! face releases, and a record that opens the master key under those bytes and a
//! half Central keeps. This library sees neither the bytes nor the record: the
//! caller has them ([`DeviceRecord`]), and with them whatever asks for the finger.
//!
//! **Release the secret first, then call [`sign_in`]**: a nonce is good for a
//! minute, and a person takes longer than that to find the right finger.
//!
//! The session is the installed client's like any other, and the one it takes the
//! place of ends. It rests on no password: what asks for a recent one
//! (`docs/accounts/device-sign-in.md` §"What still asks for the password")
//! refuses it, and the client asks for the password then.
use super::{Endpoint, Error, PairedAccount, Request, Response, Session, Transport};
pub use central_api::device::{
    DeviceInfo, DevicePlatform, MAX_LABEL, PER_ACCOUNT, PROOF_MINUTES, UNUSED_DAYS, label,
    label_from,
};
use central_api::{
    owner::{OwnerAnswer, OwnerRequest},
    wire::Identity,
};
use central_crypto::{device::DeviceHalf, vault::MasterKey};
use zeroize::Zeroizing;

/// A device Central knows from now on: what the client's record is made of,
/// beside the device's secret and the master key ([`Session::lend_master_key`]).
pub struct AddedDevice {
    /// Its id.
    pub device: [u8; 16],
    /// The account and the epoch the record is for.
    pub identity: Identity,
    /// Central's half. The caller wraps the master key under it and keeps it
    /// nowhere.
    pub half: DeviceHalf,
}

/// A device's record with its secret released: what [`sign_in`] asks of the
/// client.
pub trait DeviceRecord {
    /// The signature over Central's `nonce`, bound to this record's origin, account
    /// and device: `central_crypto::device::login_message`.
    ///
    /// # Errors
    /// A secret that does not sign.
    fn sign(&self, nonce: &[u8; 32]) -> Result<[u8; 64], Error>;

    /// The master key, from the record and Central's half.
    ///
    /// # Errors
    /// A record for another account or epoch than `identity`, and one that does not
    /// open.
    fn open(&self, identity: Identity, half: &DeviceHalf) -> Result<Zeroizing<[u8; 32]>, Error>;
}

/// Sign in as `device` with its `record`: the session, its settings read, and whom
/// it is for.
///
/// A refusal is tried once more with another nonce before it is given back, since a
/// nonce also ends with its minute and with a restart of Central's.
///
/// # Errors
/// `Rejected` means that this record signs in no more, whatever the reason: the
/// caller deletes it and asks for the password. The session it was given, if there
/// was one, is ended. `Busy` and `Unavailable` say nothing about the record, and the
/// caller keeps it: `Unavailable` is also what a Central from before this feature
/// comes to.
pub fn sign_in(
    transport: &impl Transport,
    device: [u8; 16],
    record: &impl DeviceRecord,
) -> Result<(Session, PairedAccount), Error> {
    let answer = match login(transport, device, record) {
        Err(Error::Rejected) => login(transport, device, record)?,
        answer => answer?,
    };
    let Response::DeviceSession {
        token,
        identity,
        username,
        display_name,
        tag,
        half,
        ..
    } = answer
    else {
        return Err(Error::Rejected);
    };
    let half = Zeroizing::new(half);
    let master = DeviceHalf::from_bytes(&half)
        .map_err(|_| Error::Rejected)
        .and_then(|half| record.open(identity, &half))
        .and_then(|key| MasterKey::from_device(&key).map_err(|_| Error::Rejected));
    let master = match master {
        Ok(master) => master,
        Err(error) => {
            let _ = transport.exchange(&Request::Logout, Some((&token).into()));
            return Err(error);
        }
    };
    let endpoint: Endpoint = transport.endpoint().clone();
    let mut session = Session::new(endpoint, identity, token, master);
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

/// One nonce and one signature.
fn login(
    transport: &impl Transport,
    device: [u8; 16],
    record: &impl DeviceRecord,
) -> Result<Response, Error> {
    // A Central that has this feature gives every id a nonce, so a refusal here is
    // one of a Central from before it. It says nothing about the device.
    let challenged = transport
        .exchange(&Request::DeviceChallenge { device }, None)
        .map_err(|error| match error {
            Error::Rejected => Error::Unavailable,
            error => error,
        })?;
    let Response::DeviceChallenge { nonce } = challenged else {
        return Err(Error::Rejected);
    };
    let nonce: [u8; 32] = nonce.try_into().map_err(|_| Error::Rejected)?;
    let signature = record.sign(&nonce)?;
    match transport.exchange(
        &Request::DeviceLogin {
            device,
            nonce: nonce.to_vec(),
            signature: signature.to_vec(),
        },
        None,
    )? {
        answer @ Response::DeviceSession { .. } => Ok(answer),
        _ => Err(Error::Rejected),
    }
}

impl Session {
    /// Let this device sign in with a key of its own from now on: `public_key` is
    /// made from the secret its system seals, `label` is what its holder reads in
    /// the list ([`label_from`] makes one of the system's name for the device).
    ///
    /// None when the session's password was proven more than [`PROOF_MINUTES`]
    /// minutes ago, or never: the client signs in with the password and asks again.
    /// The same key may be sent again when the answer was lost.
    ///
    /// The device can sign in as soon as this answers, so the caller removes it
    /// ([`Self::remove_device`]) when it then fails to keep the record.
    ///
    /// # Errors
    /// `Conflict` with [`PER_ACCOUNT`] devices already there; `Rejected` for a
    /// label or a key that is none, for an AI runner's session and without a live
    /// one; `TermsRequired`; transport failures.
    pub fn enrol_device(
        &self,
        transport: &impl Transport,
        public_key: &[u8; 32],
        label: &str,
        platform: DevicePlatform,
    ) -> Result<Option<AddedDevice>, Error> {
        self.same_endpoint(transport)?;
        self.master()?;
        match transport.exchange(
            &Request::DeviceEnroll {
                public_key: public_key.to_vec(),
                label: central_api::device::label(label)?.to_owned(),
                platform,
            },
            Some((&self.token).into()),
        )? {
            Response::DeviceEnrolled {
                device,
                identity,
                half,
            } if identity.account == self.identity().account
                && identity.epoch == self.identity().epoch =>
            {
                let half = Zeroizing::new(half);
                Ok(Some(AddedDevice {
                    device,
                    identity,
                    half: DeviceHalf::from_bytes(&half).map_err(|_| Error::Rejected)?,
                }))
            }
            Response::ProveAgain {} => Ok(None),
            _ => Err(Error::Rejected),
        }
    }

    /// Lend the master key to `keep`, which wraps it for this device under the
    /// device's secret and Central's half. It copies the key nowhere else and never
    /// logs it. Not there in a browser build, as in `central-crypto`.
    ///
    /// # Errors
    /// `Rejected` for an AI runner's session, which has none.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn lend_master_key<T>(&self, keep: impl FnOnce(&[u8; 32]) -> T) -> Result<T, Error> {
        Ok(self.master()?.lend_to_device(keep))
    }

    /// The devices that may sign in to the account, the newest first.
    ///
    /// # Errors
    /// `Rejected` without a session and for an unexpected answer.
    pub fn devices(&self, transport: &impl Transport) -> Result<Vec<DeviceInfo>, Error> {
        match self.owner(transport, OwnerRequest::Devices {})? {
            Response::Owner {
                answer: OwnerAnswer::Devices { devices },
            } => Ok(devices),
            _ => Err(Error::Rejected),
        }
    }

    /// Remove one of them, also when it is gone already. The session it made ends,
    /// this one with it when it is this device's.
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub fn remove_device(&self, transport: &impl Transport, device: [u8; 16]) -> Result<(), Error> {
        self.done(transport, OwnerRequest::RemoveDevice { device })
    }

    /// Remove them all.
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub fn remove_devices(&self, transport: &impl Transport) -> Result<(), Error> {
        self.done(transport, OwnerRequest::RemoveDevices {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::{Bearer, SignedToken};
    use std::{cell::RefCell, collections::VecDeque};

    const DEVICE: [u8; 16] = [3; 16];
    const ME: Identity = Identity {
        account: [7; 16],
        epoch: 1,
    };

    /// Answers in turn, and what was asked.
    struct Scripted {
        endpoint: Endpoint,
        answers: RefCell<VecDeque<Result<Response, Error>>>,
        asked: RefCell<Vec<&'static str>>,
    }

    impl Scripted {
        fn new(answers: impl IntoIterator<Item = Result<Response, Error>>) -> Self {
            Self {
                endpoint: Endpoint::live(),
                answers: RefCell::new(answers.into_iter().collect()),
                asked: RefCell::default(),
            }
        }
    }

    impl Transport for Scripted {
        fn endpoint(&self) -> &Endpoint {
            &self.endpoint
        }
        fn exchange(
            &self,
            request: &Request,
            bearer: Option<Bearer<'_>>,
        ) -> Result<Response, Error> {
            let (name, signed_in) = match request {
                Request::DeviceChallenge { device } => {
                    assert_eq!(*device, DEVICE);
                    ("challenge", false)
                }
                Request::DeviceLogin {
                    device,
                    nonce,
                    signature,
                } => {
                    assert_eq!(*device, DEVICE);
                    assert_eq!(signature[..32], nonce[..], "the nonce it was given");
                    ("login", false)
                }
                Request::DeviceEnroll { .. } => ("enrol", true),
                Request::Owner { .. } => ("owner", true),
                Request::Logout => ("logout", true),
                Request::ReadDocument => ("document", true),
                _ => ("another", true),
            };
            assert_eq!(bearer.is_some(), signed_in, "{name}");
            self.asked.borrow_mut().push(name);
            self.answers
                .borrow_mut()
                .pop_front()
                .unwrap_or(Err(Error::Unavailable))
        }
    }

    /// Signs by repeating the nonce; opens for one account and epoch.
    struct Record(Identity);

    impl DeviceRecord for Record {
        fn sign(&self, nonce: &[u8; 32]) -> Result<[u8; 64], Error> {
            let mut signature = [0; 64];
            signature[..32].copy_from_slice(nonce);
            Ok(signature)
        }
        fn open(
            &self,
            identity: Identity,
            half: &DeviceHalf,
        ) -> Result<Zeroizing<[u8; 32]>, Error> {
            if (identity.account, identity.epoch) != (self.0.account, self.0.epoch) {
                return Err(Error::Rejected);
            }
            Ok(Zeroizing::new(*half.as_bytes()))
        }
    }

    fn token() -> SignedToken {
        SignedToken::new(Zeroizing::new("synthetic.signed.token".into())).unwrap()
    }

    fn nonce(byte: u8) -> Response {
        Response::DeviceChallenge {
            nonce: vec![byte; 32],
        }
    }

    fn signed_in(identity: Identity, half: usize) -> Response {
        Response::DeviceSession {
            token: token(),
            identity,
            username: "synthetic".into(),
            display_name: None,
            tag: None,
            half: vec![5; half],
            expires_at: 9,
        }
    }

    #[test]
    fn a_refusal_is_tried_once_more_and_nothing_else_is() {
        for (answers, error, asked) in [
            (
                vec![
                    Ok(nonce(1)),
                    Err(Error::Rejected),
                    Ok(nonce(2)),
                    Err(Error::Rejected),
                ],
                Error::Rejected,
                &["challenge", "login", "challenge", "login"][..],
            ),
            (
                vec![Ok(nonce(1)), Err(Error::Busy)],
                Error::Busy,
                &["challenge", "login"],
            ),
            (vec![Err(Error::Busy)], Error::Busy, &["challenge"]),
            // a Central from before: the record stays
            (
                vec![Err(Error::Rejected)],
                Error::Unavailable,
                &["challenge"],
            ),
            (
                vec![Ok(nonce(1)), Err(Error::Rejected), Err(Error::Unavailable)],
                Error::Unavailable,
                &["challenge", "login", "challenge"],
            ),
        ] {
            let central = Scripted::new(answers);
            assert_eq!(sign_in(&central, DEVICE, &Record(ME)).err(), Some(error));
            assert_eq!(*central.asked.borrow(), asked);
        }
    }

    /// A record of another account or epoch, and a half that is none: the session
    /// that came with it is ended and not handed out.
    #[test]
    fn a_session_whose_record_does_not_open_is_ended() {
        let later = Identity { epoch: 2, ..ME };
        for (identity, half) in [(later, 32), (ME, 31)] {
            let central = Scripted::new([
                Ok(nonce(1)),
                Ok(signed_in(identity, half)),
                Ok(Response::Done),
            ]);
            assert_eq!(
                sign_in(&central, DEVICE, &Record(ME)).err(),
                Some(Error::Rejected)
            );
            assert_eq!(*central.asked.borrow(), ["challenge", "login", "logout"]);
        }
        // and so is one whose settings cannot be read
        let central = Scripted::new([
            Ok(nonce(1)),
            Ok(signed_in(ME, 32)),
            Err(Error::Unavailable),
            Ok(Response::Done),
        ]);
        assert_eq!(
            sign_in(&central, DEVICE, &Record(ME)).err(),
            Some(Error::Unavailable)
        );
        assert_eq!(
            *central.asked.borrow(),
            ["challenge", "login", "document", "logout"]
        );
    }

    #[test]
    fn a_device_is_added_for_the_account_that_asked() {
        let session = Session::new(
            Endpoint::live(),
            ME,
            token(),
            MasterKey::from_device(&[9; 32]).unwrap(),
        );
        let added = |identity| {
            Ok(Response::DeviceEnrolled {
                device: DEVICE,
                identity,
                half: vec![5; 32],
            })
        };
        let enrol = |answer, label| {
            session.enrol_device(
                &Scripted::new([answer]),
                &[1; 32],
                label,
                DevicePlatform::Macos,
            )
        };
        let device = enrol(added(ME), "A Mac").unwrap().unwrap();
        assert_eq!((device.device, device.half.as_bytes()), (DEVICE, &[5; 32]));
        assert!(
            enrol(Ok(Response::ProveAgain {}), "A Mac")
                .unwrap()
                .is_none()
        );
        let other = Identity {
            account: [8; 16],
            epoch: 1,
        };
        assert_eq!(enrol(added(other), "A Mac").err(), Some(Error::Rejected));
        assert_eq!(enrol(added(ME), " ").err(), Some(Error::Rejected));
        assert_eq!(
            enrol(Err(Error::Conflict), "A Mac").err(),
            Some(Error::Conflict)
        );
        assert_eq!(session.lend_master_key(|key| *key).unwrap(), [9; 32]);
        let runner = Session::runner(Endpoint::live(), ME, token());
        assert_eq!(
            runner.lend_master_key(|_| ()).err(),
            Some(Error::Rejected),
            "it has none"
        );
        assert_eq!(
            runner
                .enrol_device(
                    &Scripted::new([added(ME)]),
                    &[1; 32],
                    "A Mac",
                    DevicePlatform::Macos
                )
                .err(),
            Some(Error::Rejected)
        );
    }
}
