//! Signing in with a device's own key (migration 000087,
//! `docs/accounts/device-sign-in.md`): who may add a device and how many, what its
//! session is and is not, that it never counts as a password just proven, and
//! everything that removes it. What the device signs is `central-identity`'s and
//! `central-client`'s to test.
use super::{
    AccountStore, Error, Identity, ServerKeys, Token,
    deletion::{admin_revision, count, gateway, id, sql},
    enroll, login,
    password::upload,
    profiles::{browser, registration},
    reset::vault,
};
use central_api::{
    admin::client::SignIn,
    device::{DeviceInfo, DevicePlatform, PER_ACCOUNT},
    gateway::GatewayMetadata,
    gateway_order::GatewayOrder,
    reset_code::ResetCode,
    wire::{GatewayPurpose, ResetVault},
};
use central_postgres::{
    AdminSession, DeviceKey, DeviceSignIn, Enrolment, Session, SessionOf, appoint_admin, sweep,
};
use sea_orm::DatabaseConnection;

/// What the service keeps with a device, sealed by it.
const HALF: [u8; 73] = [0x54; 73];

/// An id for a session at a gateway that no other scenario of the suite has.
fn sid() -> [u8; 16] {
    let random = Token::generate().unwrap().to_secret_bytes();
    random[..16].try_into().unwrap()
}

struct Devices<'a> {
    store: &'a AccountStore,
    operator: &'a DatabaseConnection,
    keys: &'a ServerKeys,
}

impl Devices<'_> {
    /// An account, signed in with the installed client just now.
    async fn player(&self, name: &str) -> (Identity, Token) {
        let identity = registration(self.store, self.keys, name, Some("Player")).await;
        let native = login(self.store, self.keys, identity).await;
        self.store.confirm_restore(&native, 1).await.unwrap();
        (identity, native)
    }

    async fn enrol(&self, session: &Token, key: u8) -> Result<Enrolment, Error> {
        self.store
            .enrol_device(
                session,
                &[key; 32],
                "A phone",
                DevicePlatform::Android,
                |_| Ok(HALF.to_vec()),
            )
            .await
    }

    /// A device added with the fresh session `native`.
    async fn added(&self, native: &Token, key: u8) -> [u8; 16] {
        match self.enrol(native, key).await.unwrap() {
            Enrolment::Added { device, .. } => device,
            Enrolment::ProveAgain => panic!("the password was just proven"),
        }
    }

    /// The session of `device`, its signature checked.
    async fn sign_in(&self, device: [u8; 16]) -> Result<(Token, DeviceSignIn), Error> {
        let known = self
            .store
            .device_key(device)
            .await?
            .ok_or(Error::Rejected)?;
        let token = Token::generate().unwrap();
        self.store
            .issue_device_session(device, &known, &token)
            .await
            .map(|made| (token, made))
    }

    async fn list(&self, session: Session<'_>) -> Vec<DeviceInfo> {
        self.store.owner_devices(session).await.unwrap()
    }

    async fn rows(&self, identity: Identity) -> i64 {
        count(
            self.operator,
            "SELECT count(*) AS n FROM central_identity.sign_in_devices WHERE account_id = $1",
            vec![id(identity)],
        )
        .await
    }

    async fn stands(&self, session: &Token) -> bool {
        self.store
            .session_account(Session::Native(session))
            .await
            .unwrap()
            .is_some()
    }

    /// The device is gone with its half, and signs nobody in.
    async fn gone(&self, identity: Identity, device: [u8; 16], session: &Token, why: &str) {
        assert_eq!(self.rows(identity).await, 0, "{why}: deleted, not refused");
        assert!(
            self.store.device_key(device).await.unwrap().is_none(),
            "{why}"
        );
        assert!(!self.stands(session).await, "{why}: its session ended");
    }

    /// Move the account's sessions and devices `ago` into the past.
    async fn aged(&self, identity: Identity, ago: &str) {
        for change in [
            "sessions SET created_at = created_at - $2::interval,
                 proven_at = CASE WHEN device IS NULL THEN proven_at - $2::interval
                                  ELSE proven_at END,
                 expires_at = expires_at - $2::interval",
            "sign_in_devices SET created_at = created_at - $2::interval,
                 last_used_at = last_used_at - $2::interval",
        ] {
            sql(
                self.operator,
                &format!("UPDATE central_identity.{change} WHERE account_id = $1"),
                vec![id(identity), ago.into()],
            )
            .await;
        }
    }
}

pub(super) async fn run(store: &AccountStore, operator: &DatabaseConnection, keys: &ServerKeys) {
    let devices = Devices {
        store,
        operator,
        keys,
    };
    who_may_add_one(&devices).await;
    five_and_no_more(&devices).await;
    its_session_is_the_client_s_own(&devices).await;
    only_the_account_itself_sees_and_removes(&devices).await;
    administration_needs_the_password(&devices).await;
    it_never_counts_as_a_password_just_proven(&devices).await;
    it_never_changes_the_address(&devices).await;
    the_table_keeps_what_the_code_promises(&devices).await;
    twelve_hours_and_no_more(&devices).await;
    a_new_password_a_reset_and_a_deletion_remove_it(&devices).await;
    signing_out_everywhere_removes_it(&devices).await;
    a_race_leaves_no_session_of_a_removed_device(&devices).await;
    a_race_with_the_end_of_every_session(&devices).await;
    unused_ones_are_deleted(&devices).await;
}

/// A native session whose password was proven in the last ten minutes, and no other.
async fn who_may_add_one(devices: &Devices<'_>) {
    let (identity, native) = devices.player("device-add").await;
    let cookie = browser(devices.store, identity).await;
    for stranger in [&cookie, &Token::generate().unwrap()] {
        assert!(matches!(
            devices.enrol(stranger, 1).await,
            Err(Error::Rejected)
        ));
    }
    devices.aged(identity, "9 minutes 50 seconds").await;
    let first = devices.added(&native, 1).await;
    devices.aged(identity, "20 seconds").await;
    assert!(matches!(
        devices.enrol(&native, 2).await,
        Ok(Enrolment::ProveAgain)
    ));
    assert_eq!(devices.rows(identity).await, 1, "nothing was stored");
    // The same key again names the same device anew: a lost answer costs nothing.
    let again = login(devices.store, devices.keys, identity).await;
    let second = devices.added(&again, 1).await;
    assert_ne!(first, second);
    assert_eq!(devices.rows(identity).await, 1);
    assert!(devices.store.device_key(first).await.unwrap().is_none());
    // An AI player's account has none, whatever session it holds.
    sql(
        devices.operator,
        "INSERT INTO central_identity.ai_players
             (account_id, kind, profile, label)
         VALUES ($1, 'house', 'house:synthetic', 'Synthetic')",
        vec![id(identity)],
    )
    .await;
    assert!(matches!(
        devices.enrol(&again, 3).await,
        Err(Error::Rejected)
    ));
    assert!(devices.store.device_key(second).await.unwrap().is_none());
    sql(
        devices.operator,
        "DELETE FROM central_identity.ai_players WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    assert!(devices.store.device_key(second).await.unwrap().is_some());
}

/// Five at once, also when they come together; one that signs in no more makes room.
async fn five_and_no_more(devices: &Devices<'_>) {
    let (identity, native) = devices.player("device-five").await;
    let more = |key| devices.enrol(&native, key);
    let at_once = tokio::join!(
        more(1),
        more(2),
        more(3),
        more(4),
        more(5),
        more(6),
        more(7),
        more(8)
    );
    let at_once: [_; 8] = at_once.into();
    let added = at_once
        .iter()
        .filter(|answer| matches!(answer, Ok(Enrolment::Added { .. })))
        .count();
    let full = at_once
        .iter()
        .filter(|answer| matches!(answer, Err(Error::Conflict)))
        .count();
    assert_eq!((added, full), (PER_ACCOUNT, at_once.len() - PER_ACCOUNT));
    let listed = devices.list(Session::Native(&native)).await;
    assert_eq!(listed.len(), PER_ACCOUNT);
    // Removing one makes room for one.
    devices
        .store
        .remove_devices(Session::Native(&native), Some(listed[0].id))
        .await
        .unwrap();
    devices.added(&native, 40).await;
    assert!(matches!(
        devices.enrol(&native, 41).await,
        Err(Error::Conflict)
    ));
    // and so does one that was not used for 90 days
    sql(
        devices.operator,
        "UPDATE central_identity.sign_in_devices SET created_at = created_at - interval '91 days'
         WHERE account_id = $1 AND public_key = $2",
        vec![id(identity), vec![40_u8; 32].into()],
    )
    .await;
    devices.added(&native, 41).await;
}

/// It takes the place of the client's session as a password sign-in does, tells the
/// gateway that had it, and reads what the account reads. The website's stays.
#[expect(clippy::too_many_lines, reason = "one session read from every side")]
async fn its_session_is_the_client_s_own(devices: &Devices<'_>) {
    let (identity, native) = devices.player("device-session").await;
    let cookie = browser(devices.store, identity).await;
    let origin = "https://device-session.example";
    gateway(devices.store, devices.operator, &native, origin).await;
    let grant = |session: Token| async move {
        devices
            .store
            .gateway_grant(&session, &[origin], true, GatewayPurpose::Admit, sid())
            .await
    };
    let copy = |token: &Token| Token::from_secret_bytes(token.to_secret_bytes());
    let before = devices.store.last_revocation(origin).await.unwrap();
    let sid = grant(copy(&native)).await.unwrap().sid;
    let device = devices.added(&native, 1).await;
    assert_eq!(
        devices.list(Session::Browser(&cookie)).await[0].last_used_at,
        None
    );
    let (token, made) = devices.sign_in(device).await.unwrap();
    assert_eq!(
        (made.identity.account, made.identity.epoch),
        (identity.account, identity.epoch)
    );
    assert_eq!(made.username, "device-session");
    assert_eq!(made.display_name.as_deref(), Some("Player"));
    assert_eq!(
        (made.half.as_slice(), made.public_key),
        (&HALF[..], [1; 32])
    );
    assert!(devices.stands(&token).await && !devices.stands(&native).await);
    assert_eq!(
        devices
            .store
            .revocation_page(origin, before)
            .await
            .unwrap()
            .sids,
        [sid]
    );
    assert!(
        devices
            .store
            .session_account(Session::Browser(&cookie))
            .await
            .unwrap()
            .is_some()
    );
    // It plays: a gateway's token, the account's settings.
    let played = grant(copy(&token)).await.unwrap().sid;
    devices.store.document(&token).await.unwrap();
    let listed = devices.list(Session::Native(&token)).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, device);
    assert_eq!(listed[0].label, "A phone");
    assert_eq!(listed[0].platform, DevicePlatform::Android);
    assert!(listed[0].last_used_at.is_some());
    // A password sign-in takes its place again and leaves the device.
    let before = devices.store.last_revocation(origin).await.unwrap();
    let again = login(devices.store, devices.keys, identity).await;
    assert!(!devices.stands(&token).await && devices.stands(&again).await);
    assert_eq!(devices.rows(identity).await, 1);
    assert_eq!(
        devices
            .store
            .revocation_page(origin, before)
            .await
            .unwrap()
            .sids,
        [played]
    );
    // Ending the client's session leaves the device; removing the device ends the
    // session it made, tells the gateway, and leaves one a password made.
    let (token, _) = devices.sign_in(device).await.unwrap();
    devices
        .store
        .end_session_of(Session::Browser(&cookie), SessionOf::Native)
        .await
        .unwrap();
    assert!(!devices.stands(&token).await);
    let (token, _) = devices.sign_in(device).await.unwrap();
    let before = devices.store.last_revocation(origin).await.unwrap();
    let sid = grant(copy(&token)).await.unwrap().sid;
    devices
        .store
        .remove_devices(Session::Browser(&cookie), Some(device))
        .await
        .unwrap();
    devices.gone(identity, device, &token, "removed").await;
    assert_eq!(
        devices
            .store
            .revocation_page(origin, before)
            .await
            .unwrap()
            .sids,
        [sid]
    );
    let native = login(devices.store, devices.keys, identity).await;
    let device = devices.added(&native, 2).await;
    devices
        .store
        .remove_devices(Session::Browser(&cookie), None)
        .await
        .unwrap();
    assert!(devices.stands(&native).await);
    assert!(matches!(
        devices.sign_in(device).await,
        Err(Error::Rejected)
    ));
}

/// Another account's device is not in the list and not removed, and a key that is not
/// the one the signature was checked against gets no session.
async fn only_the_account_itself_sees_and_removes(devices: &Devices<'_>) {
    let (mine, native) = devices.player("device-mine").await;
    let (_, other) = devices.player("device-other").await;
    let device = devices.added(&native, 1).await;
    assert_eq!(devices.list(Session::Native(&other)).await, []);
    for named in [Some(device), None] {
        devices
            .store
            .remove_devices(Session::Native(&other), named)
            .await
            .unwrap();
    }
    assert_eq!(devices.rows(mine).await, 1);
    let stranger = Token::generate().unwrap();
    for session in [Session::Native(&stranger), Session::Browser(&native)] {
        assert_eq!(
            devices.store.owner_devices(session).await.err(),
            Some(Error::Rejected)
        );
        assert_eq!(
            devices
                .store
                .remove_devices(session, Some(device))
                .await
                .err(),
            Some(Error::Rejected)
        );
    }
    let known = devices.store.device_key(device).await.unwrap().unwrap();
    assert_eq!((known.account, known.public_key), (mine.account, [1; 32]));
    for wrong in [
        DeviceKey {
            public_key: [2; 32],
            ..known
        },
        DeviceKey {
            account: identity_of(devices, "device-other").await,
            ..known
        },
    ] {
        let token = Token::generate().unwrap();
        assert_eq!(
            devices
                .store
                .issue_device_session(device, &wrong, &token)
                .await
                .err(),
            Some(Error::Rejected)
        );
        assert!(!devices.stands(&token).await);
    }
    assert!(devices.stands(&native).await, "the session before stays");
}

async fn identity_of(devices: &Devices<'_>, name: &str) -> [u8; 16] {
    devices.store.discover(name).await.unwrap().unwrap().account
}

/// Check the store independently of dispatch, including a retry of a reservation
/// (which would rotate its credentials) and a grant at a registered gateway.
async fn administration_needs_the_password(devices: &Devices<'_>) {
    let store = devices.store;
    let (identity, native) = devices.player("device-admin").await;
    appoint_admin(devices.operator, "device-admin")
        .await
        .unwrap();
    let origin = "https://device-admin.example";
    let own = gateway(store, devices.operator, &native, origin).await;
    let pending = "https://device-pending.example";
    let reserve = async |token: &Token| {
        store
            .register_gateway(
                token,
                pending,
                &GatewayMetadata {
                    name: "Test".into(),
                    version: "1".into(),
                    website: format!("{pending}/"),
                },
                &Token::generate().unwrap(),
                &Token::generate().unwrap(),
                false,
            )
            .await
    };
    let reserved = reserve(&native).await.unwrap();
    store
        .set_gateway_admins(&native, own, 1, &[identity.account])
        .await
        .unwrap();
    let name = async |token: &Token| {
        store
            .set_gateway_admins(token, own, 2, &[identity.account])
            .await
    };
    let grant = async |token: &Token| {
        store
            .gateway_grant(token, &[origin], true, GatewayPurpose::Admin, sid())
            .await
    };
    let device = devices.added(&native, 1).await;
    let (token, _) = devices.sign_in(device).await.unwrap();
    let by = AdminSession::Client(&token);
    let mut allowed = Vec::new();
    for (what, error) in [
        ("read", store.admin_overview(by).await.err()),
        (
            "permit",
            store.client_signed_in(&token, SignIn::Any).await.err(),
        ),
        ("change", store.set_ai_settings(by, None).await.err()),
        ("grant", grant(&token).await.err()),
        ("registration", reserve(&token).await.err()),
        ("administrators", name(&token).await.err()),
    ] {
        if error != Some(Error::Rejected) {
            allowed.push(what);
        }
    }
    assert!(allowed.is_empty(), "expected refusal for {allowed:?}");
    assert_eq!(admin_revision(devices.operator, own).await, 2);
    assert!(devices.stands(&token).await);

    // The password suffices even after the stricter thirty-minute window.
    let old = Token::generate().unwrap();
    let credential = store.credential(identity).await.unwrap().unwrap();
    let (_, foreign) = devices.player("device-foreign").await;
    for wrong in [&native, &foreign] {
        assert_eq!(
            store
                .issue_native_session(&credential, &old, Some(wrong))
                .await
                .err(),
            Some(Error::Rejected)
        );
    }
    assert!(devices.stands(&token).await && devices.stands(&foreign).await);
    store
        .issue_native_session(&credential, &old, Some(&token))
        .await
        .unwrap();
    assert!(!devices.stands(&token).await);
    sql(
        devices.operator,
        "UPDATE central_identity.sessions
        SET created_at = created_at - interval '1 hour' WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    store
        .admin_overview(AdminSession::Client(&old))
        .await
        .unwrap();
    assert!(store.client_signed_in(&old, SignIn::Any).await.unwrap());
    assert!(!store.client_signed_in(&old, SignIn::Young).await.unwrap());
    assert_eq!(reserve(&old).await.unwrap(), reserved);
    assert_eq!(name(&old).await.unwrap(), 3);
    grant(&old).await.unwrap();
}

/// The table of `docs/accounts/device-sign-in.md` §"What still asks for the
/// password", each row with a session a password just made first, so that the row
/// refuses for the proof and for nothing else. The rows only the website may ask
/// take no native session at all, and no device's session can be the website's.
#[expect(
    clippy::too_many_lines,
    reason = "one table, read from top to bottom, with one line of it left out nowhere"
)]
async fn it_never_counts_as_a_password_just_proven(devices: &Devices<'_>) {
    let store = devices.store;
    let (identity, native) = devices.player("device-proof").await;
    appoint_admin(devices.operator, "device-proof")
        .await
        .unwrap();
    let origin = "https://device-proof.example";
    let own = gateway(store, devices.operator, &native, origin).await;
    store
        .set_gateway_admins(&native, own, 1, &[identity.account])
        .await
        .unwrap();
    let order = GatewayOrder::StartBackup {};
    assert!(order.fresh());
    let ordered = async |session: &Token| {
        store
            .gateway_grant(session, &[origin], true, GatewayPurpose::Admin, sid())
            .await
            .unwrap();
        store
            .gateway_order_grant(session, &[origin], true, &order)
            .await
            .unwrap()
            .is_some()
    };
    let summary = async |session: &Token| {
        store
            .account_summary(Session::Native(session))
            .await
            .unwrap()
            .signed_in_at
    };

    // With the password: every row opens.
    let device = devices.added(&native, 1).await;
    assert!(ordered(&native).await);
    assert!(store.client_administrator(&native).await.unwrap().1);
    assert!(store.email(Session::Native(&native)).await.unwrap().fresh);
    store
        .account_export(Session::Native(&native))
        .await
        .unwrap();
    assert!(summary(&native).await > 0);
    let (_, bare) = devices.player("device-proof-check").await;
    store
        .set_key_check(Session::Native(&bare), &[7; 32])
        .await
        .unwrap();

    // With the device, in the same second: none does.
    let (token, _) = devices.sign_in(device).await.unwrap();
    assert!(matches!(
        devices.enrol(&token, 2).await,
        Ok(Enrolment::ProveAgain)
    ));
    assert_eq!(
        store
            .gateway_grant(&token, &[origin], true, GatewayPurpose::Admin, sid())
            .await
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store
            .gateway_order_grant(&token, &[origin], true, &order)
            .await
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store.client_administrator(&token).await,
        Err(Error::Rejected)
    );
    assert!(
        !store
            .account_summary(Session::Native(&token))
            .await
            .unwrap()
            .admin
    );
    assert!(!store.email(Session::Native(&token)).await.unwrap().fresh);
    assert_eq!(
        store
            .email_pending(Session::Native(&token), "a@example.org", "en", &[1; 32])
            .await
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store
            .clone()
            .with_about_you(true)
            .download_about(Session::Native(&token))
            .await
            .err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store.account_export(Session::Native(&token)).await.err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        store.set_key_check(Session::Native(&token), &[7; 32]).await,
        Err(Error::Rejected),
        "no check is set, so it is the proof that is missing"
    );
    assert_eq!(summary(&token).await, 0, "nothing to count minutes from");

    // The website's rows, and its two that hand a proof on.
    let code = Token::generate().unwrap();
    for (row, refused) in [
        (
            "recovery code",
            store.set_recovery(&token, &[1; 73]).await.err(),
        ),
        (
            "gateway token",
            store
                .create_gateway_token(
                    &token,
                    [1; 16],
                    "x",
                    central_api::owner::GatewayScopes {
                        sso: true,
                        listing: false,
                        ranked: false,
                    },
                    7,
                    &code,
                )
                .await
                .err(),
        ),
        (
            "own gateway's deletion",
            store.delete_own_gateway(&token, [1; 16]).await.err(),
        ),
        (
            "profile details' export",
            store.export_profile_details(&token).await.err(),
        ),
        (
            "recovery backup",
            store
                .prepare_recovery_backup(&token, "a@example.org", "en")
                .await
                .err(),
        ),
        (
            "recovery backup's address",
            store
                .save_recovery_backup_pending(&token, "a@example.org", "en", &[1; 32])
                .await
                .err(),
        ),
        (
            "the page's sign-in",
            store
                .start_page_code(&token, "https://page.invalid", &code, &[1; 32], &[2; 32])
                .await
                .err(),
        ),
        (
            "a pairing",
            store.start_pairing(&token, &[1; 32]).await.err(),
        ),
        (
            "a browser at a gateway",
            store
                .play_target(
                    &token,
                    central_postgres::PlayAt {
                        origins: &[origin.to_owned()],
                        official: false,
                    },
                )
                .await
                .err(),
        ),
        (
            "an administrator's change",
            store.set_registration(&token, true).await.err(),
        ),
    ] {
        assert_eq!(refused, Some(Error::Rejected), "{row}");
    }
    sql(
        devices.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
}

/// The e-mail address opens the account's reset by mail, so a device's session reads it
/// and changes nothing of it. A session whose password was proven, however long ago,
/// changes what `docs/accounts/email.md` lets it.
async fn it_never_changes_the_address(devices: &Devices<'_>) {
    let store = devices.store;
    let (identity, native) = devices.player("device-address").await;
    let device = devices.added(&native, 1).await;
    let session = Session::Native(&native);
    store
        .email_pending(session, "own@example.org", "en", &[1; 32])
        .await
        .unwrap();
    store
        .email_confirm(session, identity.account, &[1; 32])
        .await
        .unwrap();
    store
        .email_pending(session, "next@example.org", "en", &[2; 32])
        .await
        .unwrap();

    let (token, _) = devices.sign_in(device).await.unwrap();
    let session = Session::Native(&token);
    for (row, refused) in [
        (
            "a new code",
            store
                .email_renew(session, "next@example.org", "en", &[3; 32])
                .await
                .err(),
        ),
        (
            "the code",
            store
                .email_confirm(session, identity.account, &[2; 32])
                .await
                .err(),
        ),
        ("withdrawing", store.email_withdraw(session).await.err()),
        ("removing", store.email_remove(session).await.err()),
    ] {
        assert_eq!(refused, Some(Error::Rejected), "{row}");
    }
    let held = store.email(session).await.unwrap();
    assert!(!held.fresh && !held.password);
    assert_eq!(held.address.as_deref(), Some("own@example.org"));
    assert_eq!(held.pending.as_deref(), Some("next@example.org"));

    // The password's session, too old to name an address.
    let native = login(store, devices.keys, identity).await;
    devices.aged(identity, "20 minutes").await;
    let session = Session::Native(&native);
    let held = store.email(session).await.unwrap();
    assert!(!held.fresh && held.password);
    store
        .email_renew(session, "next@example.org", "en", &[4; 32])
        .await
        .unwrap();
    let (held, _) = store
        .email_confirm(session, identity.account, &[4; 32])
        .await
        .unwrap();
    assert_eq!(held.address.as_deref(), Some("next@example.org"));
    store.email_withdraw(session).await.unwrap();
    let (held, told) = store.email_remove(session).await.unwrap();
    assert!(held.address.is_none() && told.is_some());
}

/// What the constraints refuse even of a statement that is wrong.
async fn the_table_keeps_what_the_code_promises(devices: &Devices<'_>) {
    use sea_orm::ConnectionTrait as _;
    let (identity, native) = devices.player("device-table").await;
    let (other, _) = devices.player("device-table-other").await;
    let device = devices.added(&native, 1).await;
    let (_, _) = devices.sign_in(device).await.unwrap();
    for (why, change) in [
        ("a proof", "proven_at = clock_timestamp()"),
        ("no proof at all", "proven_at = NULL"),
        ("the website's kind", "kind = 'browser'"),
        ("the page's kind", "kind = 'page'"),
        (
            "more than twelve hours",
            "created_at = created_at - interval '11 hours 45 minutes'",
        ),
        (
            "the renewal of the release before, as it was written",
            "expires_at = LEAST(clock_timestamp() + interval '30 minutes',
                 COALESCE(proven_at, created_at) + interval '12 hours')",
        ),
    ] {
        let refused = devices
            .operator
            .execute_raw(sea_orm::Statement::from_sql_and_values(
                sea_orm::DbBackend::Postgres,
                format!("UPDATE central_identity.sessions SET {change} WHERE account_id = $1"),
                vec![id(identity)],
            ))
            .await;
        assert!(refused.is_err(), "{why}");
    }
    // and its reading of a recent password, as that was written
    let recent = count(
        devices.operator,
        "SELECT count(*)::bigint AS n FROM central_identity.sessions
         WHERE account_id = $1 AND COALESCE(proven_at, created_at)
             > clock_timestamp() - interval '30 minutes'",
        vec![id(identity)],
    )
    .await;
    assert_eq!(recent, 0, "no password was proven for it there either");
    // another account's device, for a session a password made
    let refused = devices
        .operator
        .execute_raw(sea_orm::Statement::from_sql_and_values(
            sea_orm::DbBackend::Postgres,
            "UPDATE central_identity.sessions SET device = $2,
                 proven_at = '1970-01-01 00:00:00+00' WHERE account_id = $1",
            vec![id(other), sea_orm::prelude::Uuid::from_bytes(device).into()],
        ))
        .await;
    assert!(refused.is_err(), "another account's device");
}

/// Renewal goes on for twelve hours from the sign-in and not a minute longer.
async fn twelve_hours_and_no_more(devices: &Devices<'_>) {
    let (identity, native) = devices.player("device-hours").await;
    let device = devices.added(&native, 1).await;
    let (token, _) = devices.sign_in(device).await.unwrap();
    let renewed = async || devices.store.renew_session(Session::Native(&token)).await;
    let now = crate::scalar(
        devices.operator,
        "SELECT floor(extract(epoch FROM clock_timestamp()))::bigint AS value",
    )
    .await;
    let near = |end: i64, expected: i64| (end - now - expected).abs() <= 60;
    assert!(near(renewed().await.unwrap(), 30 * 60));
    // Eleven hours and fifty minutes in, still live: ten minutes are left.
    sql(
        devices.operator,
        "UPDATE central_identity.sessions SET created_at = created_at - interval '11 hours 50 minutes',
             expires_at = expires_at - interval '25 minutes' WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    assert!(near(renewed().await.unwrap(), 10 * 60));
    sql(
        devices.operator,
        "UPDATE central_identity.sessions SET created_at = created_at - interval '10 minutes',
             expires_at = created_at - interval '10 minutes' + interval '12 hours' WHERE account_id = $1",
        vec![id(identity)],
    )
    .await;
    assert!(!devices.stands(&token).await);
    // The device itself goes on: it signs in anew.
    let (again, _) = devices.sign_in(device).await.unwrap();
    assert!(devices.stands(&again).await);
}

#[expect(clippy::too_many_lines, reason = "each end in turn, on one account")]
async fn a_new_password_a_reset_and_a_deletion_remove_it(devices: &Devices<'_>) {
    let store = devices.store;
    // A new password.
    let (identity, native) = devices.player("device-every-end").await;
    let device = devices.added(&native, 1).await;
    let (token, _) = devices.sign_in(device).await.unwrap();
    let cookie = browser(store, identity).await;
    let credential = store
        .password_credential(Session::Browser(&cookie))
        .await
        .unwrap();
    let ((record, wrapped), next) = (upload(devices.keys, identity), Token::generate().unwrap());
    store
        .change_password(
            Session::Browser(&cookie),
            &credential,
            &record,
            &wrapped,
            Session::Browser(&next),
        )
        .await
        .unwrap();
    devices
        .gone(identity, device, &token, "a new password")
        .await;

    // Both resets: one that keeps the vault and one that begins another.
    let (admin, admin_cookie) = {
        let (admin, _) = devices.player("device-resets").await;
        appoint_admin(devices.operator, "device-resets")
            .await
            .unwrap();
        (admin, browser(store, admin).await)
    };
    let mut identity = identity;
    let new = vault(
        devices.keys,
        Identity {
            epoch: identity.epoch + 1,
            ..identity
        },
    );
    for vault in [
        ResetVault::Keep,
        ResetVault::New {
            document: new.document,
            recovery: Some(new.recovery),
        },
    ] {
        let native = login_again(devices, "device-every-end").await;
        let device = devices.added(&native, 1).await;
        let (token, _) = devices.sign_in(device).await.unwrap();
        let code = ResetCode::generate().unwrap().digest();
        store
            .issue_reset(&admin_cookie, identity.account, &code)
            .await
            .unwrap();
        assert!(devices.stands(&token).await, "a code alone ends nothing");
        let (credential, _) = store
            .reset_credential("device-every-end", &code)
            .await
            .unwrap();
        let after = Identity {
            epoch: match vault {
                ResetVault::Keep => identity.epoch,
                ResetVault::New { .. } => identity.epoch + 1,
            },
            ..identity
        };
        let (record, wrapped) = upload(devices.keys, after);
        store
            .finish_reset(&credential, &code, &record, &wrapped, &vault)
            .await
            .unwrap();
        devices.gone(identity, device, &token, "a reset").await;
        identity = after;
    }
    sql(
        devices.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(admin)],
    )
    .await;

    // The account's deletion.
    let native = login_again(devices, "device-every-end").await;
    let device = devices.added(&native, 1).await;
    let (token, _) = devices.sign_in(device).await.unwrap();
    let cookie = browser(store, identity).await;
    let (credential, _) = store
        .deletion_start(Session::Browser(&cookie))
        .await
        .unwrap();
    store
        .delete_account(Session::Browser(&cookie), &credential)
        .await
        .unwrap();
    devices.gone(identity, device, &token, "deletion").await;

    // A row a statement left behind signs nobody in: it is older than the password.
    let (identity, native) = devices.player("device-left").await;
    let device = devices.added(&native, 1).await;
    for (column, value) in [("credential_revision", 9_i64), ("epoch", 9)] {
        let known = devices.store.device_key(device).await.unwrap().unwrap();
        sql(
            devices.operator,
            &format!(
                "UPDATE central_identity.sign_in_devices SET {column} = $2 WHERE account_id = $1"
            ),
            vec![id(identity), value.into()],
        )
        .await;
        assert!(
            store.device_key(device).await.unwrap().is_none(),
            "{column}"
        );
        assert_eq!(
            store
                .issue_device_session(device, &known, &Token::generate().unwrap())
                .await
                .err(),
            Some(Error::Rejected),
            "{column}"
        );
        assert_eq!(devices.list(Session::Native(&native)).await, []);
        sql(
            devices.operator,
            &format!(
                "UPDATE central_identity.sign_in_devices d SET {column} = a.{}
                 FROM central_identity.accounts a WHERE a.id = d.account_id AND a.id = $1",
                if column == "epoch" {
                    "vault_epoch"
                } else {
                    column
                }
            ),
            vec![id(identity)],
        )
        .await;
    }
    assert!(store.device_key(device).await.unwrap().is_some());
}

/// A native session for the account as it is now, whatever its document opens with.
async fn login_again(devices: &Devices<'_>, name: &str) -> Token {
    let identity = devices.store.discover(name).await.unwrap().unwrap();
    let credential = devices.store.credential(identity).await.unwrap().unwrap();
    let token = Token::generate().unwrap();
    devices
        .store
        .issue_session(&credential, &token)
        .await
        .unwrap();
    token
}

async fn signing_out_everywhere_removes_it(devices: &Devices<'_>) {
    let (identity, native) = devices.player("device-out").await;
    let device = devices.added(&native, 1).await;
    let (token, _) = devices.sign_in(device).await.unwrap();
    let (admin, _) = devices.player("device-out-admin").await;
    appoint_admin(devices.operator, "device-out-admin")
        .await
        .unwrap();
    let cookie = browser(devices.store, admin).await;
    devices
        .store
        .sign_out_everywhere(AdminSession::Website(&cookie), identity.account)
        .await
        .unwrap();
    devices.gone(identity, device, &token, "signed out").await;
    // With a device and no session it is still a change, and it is noted.
    let native = login(devices.store, devices.keys, identity).await;
    devices.added(&native, 1).await;
    devices
        .store
        .logout(Session::Native(&native))
        .await
        .unwrap();
    let noted = || {
        count(
            devices.operator,
            "SELECT count(*) AS n FROM central_identity.audit_events WHERE actor_account = $1",
            vec![id(admin)],
        )
    };
    let before = noted().await;
    devices
        .store
        .sign_out_everywhere(AdminSession::Website(&cookie), identity.account)
        .await
        .unwrap();
    assert_eq!(devices.rows(identity).await, 0);
    assert_eq!(noted().await, before + 1);
    sql(
        devices.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(admin)],
    )
    .await;
}

/// A sign-in and what removes the device, at once: whichever comes first, no session of
/// a device that is gone is left, and nothing waits for the other for ever.
async fn a_race_leaves_no_session_of_a_removed_device(devices: &Devices<'_>) {
    let (identity, _) = devices.player("device-race").await;
    let cookie = browser(devices.store, identity).await;
    for round in 0..12_u8 {
        let native = login(devices.store, devices.keys, identity).await;
        let device = devices.added(&native, round + 1).await;
        let known = devices.store.device_key(device).await.unwrap().unwrap();
        let tokens = [(); 2].map(|()| Token::generate().unwrap());
        let (first, removed, second) = tokio::join!(
            devices
                .store
                .issue_device_session(device, &known, &tokens[0]),
            async {
                if round % 2 == 0 {
                    devices
                        .store
                        .remove_devices(Session::Browser(&cookie), Some(device))
                        .await
                        .map(|_| ())
                } else {
                    sweep_unused(devices, identity).await;
                    Ok(())
                }
            },
            devices
                .store
                .issue_device_session(device, &known, &tokens[1]),
        );
        removed.unwrap();
        for answer in [&first, &second] {
            assert!(matches!(answer, Ok(_) | Err(Error::Rejected)));
        }
        if round % 2 == 0 {
            assert_eq!(devices.rows(identity).await, 0);
            for token in &tokens {
                assert!(!devices.stands(token).await, "round {round}");
            }
        } else {
            assert_eq!(devices.rows(identity).await, 1, "a used one stays");
            assert_eq!(
                count(
                    devices.operator,
                    "SELECT count(*) AS n FROM central_identity.sessions
                     WHERE account_id = $1 AND kind = 'native'",
                    vec![id(identity)],
                )
                .await,
                1,
                "one session of the installed client's, whoever asks at once"
            );
            devices
                .store
                .remove_devices(Session::Browser(&cookie), None)
                .await
                .unwrap();
        }
    }
}

/// A new password or an administrator's sign-out, while the device signs in twice, a
/// second one is added and a gateway asks for the old session: nothing waits for the
/// other for ever, and whatever came first, no device and no session of one is left.
async fn a_race_with_the_end_of_every_session(devices: &Devices<'_>) {
    let (store, name) = (devices.store, "device-race-end");
    let (identity, native) = devices.player(name).await;
    let origin = "https://device-race.example";
    gateway(store, devices.operator, &native, origin).await;
    let (admin, _) = devices.player("device-race-admin").await;
    appoint_admin(devices.operator, "device-race-admin")
        .await
        .unwrap();
    let admin_cookie = browser(store, admin).await;
    for round in 0..16_u8 {
        let native = login_again(devices, name).await;
        let device = devices.added(&native, round + 1).await;
        let known = store.device_key(device).await.unwrap().unwrap();
        let grant = |session: Token| async move {
            store
                .gateway_grant(&session, &[origin], true, GatewayPurpose::Admit, sid())
                .await
        };
        grant(copy(&native)).await.unwrap();
        let cookie = browser(store, identity).await;
        let credential = store
            .password_credential(Session::Browser(&cookie))
            .await
            .unwrap();
        let (record, wrapped) = upload(devices.keys, identity);
        let next = Token::generate().unwrap();
        let tokens = [(); 2].map(|()| Token::generate().unwrap());
        let (first, ended, second, added, granted) = tokio::join!(
            store.issue_device_session(device, &known, &tokens[0]),
            async {
                if round % 2 == 0 {
                    store
                        .change_password(
                            Session::Browser(&cookie),
                            &credential,
                            &record,
                            &wrapped,
                            Session::Browser(&next),
                        )
                        .await
                        .map(|_| ())
                } else {
                    store
                        .sign_out_everywhere(AdminSession::Website(&admin_cookie), identity.account)
                        .await
                }
            },
            store.issue_device_session(device, &known, &tokens[1]),
            devices.enrol(&native, 100 + round),
            grant(copy(&native)),
        );
        ended.unwrap();
        for answer in [first.err(), second.err(), added.err(), granted.err()] {
            assert!(
                matches!(answer, None | Some(Error::Rejected)),
                "round {round}: {answer:?}"
            );
        }
        assert_eq!(devices.rows(identity).await, 0, "round {round}");
        for token in tokens.iter().chain([&native]) {
            assert!(!devices.stands(token).await, "round {round}");
        }
    }
    sql(
        devices.operator,
        "DELETE FROM central_identity.account_roles WHERE account_id = $1",
        vec![id(admin)],
    )
    .await;
}

fn copy(token: &Token) -> Token {
    Token::from_secret_bytes(token.to_secret_bytes())
}

async fn sweep_unused(devices: &Devices<'_>, _: Identity) {
    sweep(devices.operator).await.unwrap();
}

/// 90 days from the last sign-in with it, or from its addition; a used one stays.
async fn unused_ones_are_deleted(devices: &Devices<'_>) {
    let (over, native) = devices.player("device-unused").await;
    let unused = devices.added(&native, 1).await;
    let (kept, native) = devices.player("device-used").await;
    let used = devices.added(&native, 1).await;
    for (identity, ago) in [(over, "90 days"), (kept, "89 days")] {
        devices.aged(identity, ago).await;
    }
    assert!(devices.store.device_key(unused).await.unwrap().is_none());
    let (session, _) = devices.sign_in(used).await.unwrap();
    // Used a moment ago, so another 89 days change nothing.
    sql(
        devices.operator,
        "UPDATE central_identity.sign_in_devices SET created_at = created_at - interval '89 days',
             last_used_at = last_used_at - interval '89 days' WHERE account_id = $1",
        vec![id(kept)],
    )
    .await;
    assert!(sweep(devices.operator).await.unwrap().devices >= 1);
    assert_eq!((devices.rows(over).await, devices.rows(kept).await), (0, 1));
    assert!(devices.stands(&session).await);
    // One of a session that lives on goes with it when nothing signs in with it.
    sql(
        devices.operator,
        "UPDATE central_identity.sign_in_devices SET created_at = created_at - interval '2 days',
             last_used_at = last_used_at - interval '2 days' WHERE account_id = $1",
        vec![id(kept)],
    )
    .await;
    sweep(devices.operator).await.unwrap();
    devices.gone(kept, used, &session, "90 days unused").await;
    // An account that moved in from the old store is held to the same.
    let moved = enroll(devices.store, devices.keys, "device-moved", "device-moved").await;
    let native = login(devices.store, devices.keys, moved).await;
    devices.added(&native, 1).await;
}
