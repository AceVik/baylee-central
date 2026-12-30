//! Signing in with a device's own key over the real listeners
//! (`docs/accounts/device-sign-in.md`): the installed client's half is the SDK's,
//! the device's is made here as `baylee-quick` makes it, and the website's as its
//! page asks. What a device gets, that every refusal is the same words, what a
//! failed one costs, and what the key never opens.
use super::{Fixture, Page, copy, refused};
use crate::support::{Http, answered, password};
use central_api::{
    Error, PROTOCOL_HEADER, PROTOCOL_VERSION,
    device::{DeviceInfo, DevicePlatform, PER_ACCOUNT},
    email::{EmailRequest, MailCode},
    owner::{OwnerAnswer, OwnerRequest},
    wire::{GatewayPurpose, Identity, Request, Response},
};
use central_client::{
    Session, Transport,
    device::{AddedDevice, DeviceRecord, sign_in},
};
use central_crypto::device::DeviceHalf;
use ring::signature::{Ed25519KeyPair, KeyPair};
use zeroize::Zeroizing;

mod rights;

/// A device, with its secret released: the signing key and a record that opens with
/// Central's half alone.
struct Device {
    id: [u8; 16],
    identity: Identity,
    origin: String,
    key: Ed25519KeyPair,
    /// The master key under the half; `baylee-quick` seals it, here it only needs one.
    kept: Zeroizing<[u8; 32]>,
}

fn under(key: &[u8; 32], half: &DeviceHalf) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new(*key);
    for (byte, half) in out.iter_mut().zip(half.as_bytes()) {
        *byte ^= half;
    }
    out
}

impl DeviceRecord for Device {
    fn sign(&self, nonce: &[u8; 32]) -> Result<[u8; 64], Error> {
        Ok(self.signs(&self.origin, self.identity.account, self.id, nonce))
    }
    fn open(&self, identity: Identity, half: &DeviceHalf) -> Result<Zeroizing<[u8; 32]>, Error> {
        if (identity.account, identity.epoch) != (self.identity.account, self.identity.epoch) {
            return Err(Error::Rejected);
        }
        Ok(under(&self.kept, half))
    }
}

impl Device {
    /// The message as `docs/accounts/device-sign-in.md` has it, written out: context, length
    /// and origin, account, device, nonce.
    fn signs(
        &self,
        origin: &str,
        account: [u8; 16],
        device: [u8; 16],
        nonce: &[u8; 32],
    ) -> [u8; 64] {
        let mut message = b"baylee/quick/login/v1\0".to_vec();
        message.extend(u16::try_from(origin.len()).unwrap().to_be_bytes());
        message.extend(origin.as_bytes());
        message.extend(account);
        message.extend(device);
        message.extend(nonce);
        self.key.sign(&message).as_ref().try_into().unwrap()
    }
}

/// A key from operating-system randomness, as the device's secret gives one.
fn key() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(DeviceHalf::generate().unwrap().as_bytes()).unwrap()
}

fn public(key: &Ed25519KeyPair) -> [u8; 32] {
    key.public_key().as_ref().try_into().unwrap()
}

/// Add this device to the account of `session`, whose password was just proven.
fn added(http: &Http, session: &Session, label: &str) -> Device {
    let key = key();
    let AddedDevice {
        device,
        identity,
        half,
    } = session
        .enrol_device(http, &public(&key), label, DevicePlatform::Macos)
        .unwrap()
        .expect("the password was just proven");
    Device {
        id: device,
        identity,
        origin: http.endpoint().origin().to_owned(),
        key,
        kept: session
            .lend_master_key(|master| under(master, &half))
            .unwrap(),
    }
}

fn nonce(http: &Http, device: [u8; 16]) -> [u8; 32] {
    let Ok(Response::DeviceChallenge { nonce }) =
        http.exchange(&Request::DeviceChallenge { device }, None)
    else {
        panic!("a challenge for every id");
    };
    nonce.try_into().unwrap()
}

/// The status, the head without its clock, and the body, as a stranger reads them.
fn answer(http: &Http, device: [u8; 16], nonce: &[u8], signature: &[u8]) -> (u16, String, Vec<u8>) {
    let body = central_api::encode(&Request::DeviceLogin {
        device,
        nonce: nonce.to_vec(),
        signature: signature.to_vec(),
    })
    .unwrap();
    let (status, head, body) = http.raw(
        "POST /v1/native",
        &[
            (PROTOCOL_HEADER, PROTOCOL_VERSION),
            ("Content-Type", "application/json"),
        ],
        &body,
    );
    let head = head
        .to_lowercase()
        .lines()
        .filter(|line| !line.starts_with("date:"))
        .collect::<Vec<_>>()
        .join("\n");
    (status, head, body)
}

pub(super) fn run(f: &Fixture<'_>) {
    a_device_signs_in(f);
    every_refusal_is_the_same(f);
    five_failures_an_hour(f);
    rights::run(f);
    what_the_key_never_opens(f);
    the_address_is_read_and_not_changed(f);
    the_website_sees_and_removes(f);
    a_new_password_removes_it(f);
    one_too_many(f);
    each_listener_its_own(f);
}

fn a_device_signs_in(f: &Fixture<'_>) {
    let person = f.person("device-first", "198.51.100.121");
    let document = person.native.document().to_vec();
    let device = added(f.http, &person.native, "Ada's Mac");
    let (mut session, account) = sign_in(f.http, device.id, &device).unwrap();
    assert_eq!(account.username, "device-first");
    assert_eq!(account.display_name.as_deref(), Some("Pass_Web"));
    // The same account, opened with the same master key.
    assert_eq!(session.identity().account, person.account.identity.account);
    assert_eq!(session.document(), document);
    let scope = [9; 32];
    assert_eq!(
        session.local_vault_key(&scope).unwrap(),
        person.native.local_vault_key(&scope).unwrap()
    );
    // It took the place of the session before, and is renewed like one.
    assert_eq!(refused(person.native.check_active(f.http)), Error::Rejected);
    session.check_active(f.http).unwrap();
    session.renew(f.http).unwrap();
    session.confirm_restored(f.http).unwrap();
    let [listed] = session.devices(f.http).unwrap().try_into().unwrap();
    assert_eq!(
        (listed.id, listed.label.as_str(), listed.platform),
        (device.id, "Ada's Mac", DevicePlatform::Macos)
    );
    assert!(
        listed
            .last_used_at
            .is_some_and(|used| used >= listed.added_at)
    );
    // Signing out leaves the device, and it signs in again.
    session.logout(f.http).unwrap();
    let (session, _) = sign_in(f.http, device.id, &device).unwrap();
    // Removed by its own session, that session ends with it.
    session.remove_device(f.http, device.id).unwrap();
    assert_eq!(refused(session.check_active(f.http)), Error::Rejected);
    assert_eq!(
        refused(sign_in(f.http, device.id, &device)),
        Error::Rejected
    );
}

/// Whatever is wrong, a stranger reads the same: status, headers and body.
fn every_refusal_is_the_same(f: &Fixture<'_>) {
    let person = f.person("device-refused", "198.51.100.122");
    let other = f.person("device-refused-other", "198.51.100.123");
    let device = added(f.http, &person.native, "One");
    let beside = added(f.http, &person.native, "Two");
    let theirs = added(f.http, &other.native, "Theirs");
    let gone = added(f.http, &person.native, "Gone");
    person.native.remove_device(f.http, gone.id).unwrap();

    let origin = f.http.endpoint().origin();
    let account = device.identity.account;
    let signed = |by: &Device, origin: &str, account, id, nonce: &[u8; 32]| {
        by.signs(origin, account, id, nonce).to_vec()
    };
    let mut answers = Vec::new();
    let mut tried = |why: &'static str, id, nonce: &[u8], signature: &[u8]| {
        answers.push((why, answer(f.http, id, nonce, signature)));
    };
    // A device that signs in, once, and the same request again.
    let given = nonce(f.http, device.id);
    let good = signed(&device, origin, account, device.id, &given);
    let (status, _, body) = answer(f.http, device.id, &given, &good);
    assert_eq!(status, 200);
    let Ok(Response::DeviceSession { half, .. }) = central_api::decode(&body) else {
        panic!("a session");
    };
    assert_eq!(half.len(), 32);
    tried("a nonce used once already", device.id, &given, &good);
    // A nonce nobody was given.
    tried(
        "a made-up nonce",
        device.id,
        &[7; 32],
        &signed(&device, origin, account, device.id, &[7; 32]),
    );
    // Another device's nonce, of the same account.
    let given = nonce(f.http, beside.id);
    tried(
        "another device's nonce",
        device.id,
        &given,
        &signed(&device, origin, account, device.id, &given),
    );
    // Another device's key, of the same account and of another.
    for by in [&beside, &theirs] {
        let given = nonce(f.http, device.id);
        tried(
            "another device's signature",
            device.id,
            &given,
            &signed(by, origin, account, device.id, &given),
        );
    }
    // The rest on the second device: a device has five failures an hour.
    for (why, origin, account, id) in [
        (
            "another origin",
            "https://central.example",
            account,
            beside.id,
        ),
        (
            "another account",
            origin,
            theirs.identity.account,
            beside.id,
        ),
        ("another device", origin, account, device.id),
    ] {
        let given = nonce(f.http, beside.id);
        tried(
            why,
            beside.id,
            &given,
            &signed(&beside, origin, account, id, &given),
        );
    }
    let given = nonce(f.http, beside.id);
    let mut altered = signed(&beside, origin, account, beside.id, &given);
    altered[63] ^= 1;
    tried("one bit of the signature", beside.id, &given, &altered);
    // Not even one: nothing of the right length.
    tried("no nonce", theirs.id, &[], &[0; 64]);
    let given = nonce(f.http, theirs.id);
    tried("no signature", theirs.id, &given, &[]);
    // A device that was removed, and one that never was.
    for (why, id) in [("removed", gone.id), ("never there", [0x5a; 16])] {
        let given = nonce(f.http, id);
        tried(why, id, &given, &signed(&gone, origin, account, id, &given));
    }
    let (_, first) = &answers[0];
    assert_eq!(first.0, 401);
    assert!(answers.len() > 10);
    for (why, answer) in &answers {
        assert_eq!(answer, first, "{why}");
    }
    // A refused attempt spends the nonce too: the right signature comes too late.
    let given = nonce(f.http, theirs.id);
    let good = signed(&theirs, origin, theirs.identity.account, theirs.id, &given);
    assert_eq!(answer(f.http, theirs.id, &given, &[0; 64]).0, 401);
    assert_eq!(&answer(f.http, theirs.id, &given, &good), first);
    // Nothing of all this ended the session the device made.
    let (session, _) = sign_in(f.http, theirs.id, &theirs).unwrap();
    session.check_active(f.http).unwrap();
}

/// Five, and then the sixth is refused before it is looked at, a good one as well, and
/// in the same words for an id nobody has.
fn five_failures_an_hour(f: &Fixture<'_>) {
    let person = f.person("device-budget", "198.51.100.124");
    let device = added(f.http, &person.native, "One");
    let beside = added(f.http, &person.native, "Two");
    let mut over = Vec::new();
    for id in [device.id, [0x6b; 16]] {
        for _ in 0..5 {
            let given = nonce(f.http, id);
            assert_eq!(answer(f.http, id, &given, &[1; 64]).0, 401);
        }
        let given = nonce(f.http, id);
        let good = device.sign(&given).unwrap();
        over.push(answer(f.http, id, &given, &good));
    }
    assert_eq!(over[0].0, 429);
    assert_eq!(over[0], over[1]);
    // The client hears it is to wait, and keeps its record.
    assert_eq!(refused(sign_in(f.http, device.id, &device)), Error::Busy);
    // The account's other device, and its password, are not kept out by it.
    sign_in(f.http, beside.id, &beside).unwrap();
    central_client::login(f.http, device.identity, password::OLD.into()).unwrap();
}

/// What asks for the password, over the wire, with a session the device made a moment
/// ago; the whole table is the store's (`central-postgres`, `devices.rs`).
fn what_the_key_never_opens(f: &Fixture<'_>) {
    let person = f.person("device-proof", "198.51.100.125");
    let device = added(f.http, &person.native, "One");
    person.native.export(f.http).unwrap();
    assert!(person.native.account_summary(f.http).unwrap().signed_in_at > 0);
    let (mut session, _) = sign_in(f.http, device.id, &device).unwrap();
    session.confirm_restored(f.http).unwrap();
    // The client probes for the role. A player has nothing to prove.
    assert_eq!(
        session
            .administration(f.http, central_api::admin::client::Ask::Overview {})
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(refused(session.export(f.http)), Error::Rejected);
    assert_eq!(
        session.account_summary(f.http).unwrap().signed_in_at,
        0,
        "no password was proven"
    );
    assert!(
        session
            .enrol_device(f.http, &public(&key()), "Another", DevicePlatform::Other,)
            .unwrap()
            .is_none(),
        "a device adds no device"
    );
    // It plays like any other: the terms, the settings, a gateway's token.
    assert!(session.sessions(f.http).unwrap()[0].signed_in_at > 0);
    assert_ne!(
        session
            .gateway_token(
                f.http,
                "http://127.0.0.1:28766".into(),
                GatewayPurpose::Admit
            )
            .err(),
        Some(Error::Busy)
    );
}

/// Who may change the e-mail address can take the account by a reset code, so a device's
/// session reads the address, and no mail goes out for what else it asks.
fn the_address_is_read_and_not_changed(f: &Fixture<'_>) {
    let person = f.person("device-address", "198.51.100.132");
    let device = added(f.http, &person.native, "One");
    let lang = || "en".to_owned();
    let set = |address: &str| EmailRequest::Set {
        address: address.into(),
        lang: lang(),
    };
    let code = || MailCode::parse(&f.mailer.code()).unwrap();
    let own = "device-own@example.org";
    let next = "device-next@example.org";
    person.native.email(f.http, set(own)).unwrap();
    let confirm = EmailRequest::Confirm { code: code() };
    person.native.email(f.http, confirm).unwrap();
    person.native.email(f.http, set(next)).unwrap();
    let mails = f.mailer.count();

    let (session, _) = sign_in(f.http, device.id, &device).unwrap();
    // Renewed, it is still a device's.
    session.renew(f.http).unwrap();
    for request in [
        set("device-other@example.org"),
        EmailRequest::Resend { lang: lang() },
        EmailRequest::Withdraw,
        EmailRequest::Confirm { code: code() },
        EmailRequest::Remove,
    ] {
        assert_eq!(refused(session.email(f.http, request)), Error::Rejected);
        // What the budget of refusals counts against the bearer ends with an answer.
        session.check_active(f.http).unwrap();
    }
    let held = session.email(f.http, EmailRequest::Status).unwrap();
    assert_eq!(held.address.as_deref(), Some(own));
    assert_eq!(held.pending.as_deref(), Some(next));
    assert_eq!(f.mailer.count(), mails, "no mail for any of it");
}

/// The website lists the same devices, removes one and all, and learns no key.
fn the_website_sees_and_removes(f: &Fixture<'_>) {
    let person = f.person("device-website", "198.51.100.126");
    let (one, two) = (
        added(f.http, &person.native, "One"),
        added(f.http, &person.native, "Two"),
    );
    let owner = |request| f.asked(&person, &Request::Owner { request });
    let listed = || -> Vec<DeviceInfo> {
        let Ok(Response::Owner {
            answer: OwnerAnswer::Devices { devices },
        }) = owner(OwnerRequest::Devices {})
        else {
            panic!("the list");
        };
        devices
    };
    let ids = |devices: Vec<DeviceInfo>| devices.iter().map(|d| d.id).collect::<Vec<_>>();
    assert_eq!(ids(listed()), [two.id, one.id], "the newest first");
    assert!(listed().iter().all(|device| device.last_used_at.is_none()));
    let (session, _) = sign_in(f.http, two.id, &two).unwrap();
    assert!(matches!(
        owner(OwnerRequest::RemoveDevice { device: two.id }),
        Ok(Response::Done)
    ));
    assert_eq!(refused(session.check_active(f.http)), Error::Rejected);
    assert!(matches!(
        owner(OwnerRequest::RemoveDevice { device: two.id }),
        Ok(Response::Done)
    ));
    assert_eq!(ids(listed()), [one.id]);
    assert!(matches!(
        owner(OwnerRequest::RemoveDevices {}),
        Ok(Response::Done)
    ));
    assert_eq!(listed(), []);
    assert_eq!(refused(sign_in(f.http, one.id, &one)), Error::Rejected);
}

fn a_new_password_removes_it(f: &Fixture<'_>) {
    let mut person = f.person("device-password", "198.51.100.127");
    let device = added(f.http, &person.native, "One");
    person
        .native
        .change_password(f.http, password::OLD.into(), password::NEW.into())
        .unwrap();
    assert_eq!(person.native.devices(f.http).unwrap(), []);
    assert_eq!(
        refused(sign_in(f.http, device.id, &device)),
        Error::Rejected
    );
}

fn one_too_many(f: &Fixture<'_>) {
    let person = f.person("device-five", "198.51.100.128");
    let mut last = None;
    for number in 1..=PER_ACCOUNT {
        last = Some(added(f.http, &person.native, &format!("Number {number}")));
    }
    let another = |public_key: &[u8; 32]| {
        person
            .native
            .enrol_device(f.http, public_key, "Another", DevicePlatform::Windows)
            .err()
    };
    assert_eq!(another(&public(&key())), Some(Error::Conflict));
    // The same key again is the same device, whose answer may have been lost.
    let last = last.unwrap();
    assert_eq!(another(&public(&last.key)), None);
    assert_eq!(person.native.devices(f.http).unwrap().len(), PER_ACCOUNT);
    // A key anybody can sign for is none.
    let mut weak = [0; 32];
    weak[0] = 1;
    person.native.remove_devices(f.http).unwrap();
    assert_eq!(another(&weak), Some(Error::Rejected));
    assert_eq!(another(&[0xff; 32]), Some(Error::Rejected));
}

/// The three requests are the installed client's listener's, and the page's session has
/// no list of devices.
fn each_listener_its_own(f: &Fixture<'_>) {
    let person = f.person("device-listeners", "198.51.100.129");
    let device = added(f.http, &person.native, "One");
    let page = f.signed_in(&person);
    let (public_key, given) = (public(&key()), nonce(f.http, device.id));
    for request in [
        Request::DeviceEnroll {
            public_key: public_key.to_vec(),
            label: "Another".into(),
            platform: DevicePlatform::Other,
        },
        Request::DeviceChallenge { device: device.id },
        Request::DeviceLogin {
            device: device.id,
            nonce: given.to_vec(),
            signature: device.sign(&given).unwrap().to_vec(),
        },
    ] {
        for cookie in [None, Some(&person.cookie)] {
            assert!(f.browser.refused(&request, cookie), "the website");
        }
        assert_eq!(on_the_page(f.page, &request), Error::Rejected, "the page");
    }
    assert_eq!(refused(page.devices(f.page)), Error::Rejected);
    assert_eq!(refused(page.remove_devices(f.page)), Error::Rejected);
    // Neither of the two spent the nonce, and nobody without a session adds one.
    let good = device.sign(&given).unwrap();
    assert_eq!(answer(f.http, device.id, &given, &good).0, 200);
    let enrol = Request::DeviceEnroll {
        public_key: public_key.to_vec(),
        label: "Another".into(),
        platform: DevicePlatform::Other,
    };
    assert_eq!(refused(f.http.exchange(&enrol, None)), Error::Rejected);
    let stranger = copy(&person.cookie);
    assert_eq!(
        refused(f.http.exchange(&enrol, Some((&stranger).into()))),
        Error::Rejected,
        "the website's session is not the client's"
    );
    assert!(answered("401").is_err());
}

fn on_the_page(page: &Page, request: &Request) -> Error {
    refused(page.exchange(request, None))
}
