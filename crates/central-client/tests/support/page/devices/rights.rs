//! Every administration request with the session of an administrator's device.
//! The website has a cookie of its own. No native bearer can stand in for it.
use super::{Device, Fixture, added, nonce};
use crate::support::{admin_client::every_game, email, password};
use central_api::{
    Error, Token,
    admin::{
        AdminRequest, AiPlayerSettings, AiSettings, ai,
        client::{Ask, Change, prove_again},
        telegram,
    },
    assistant::settings::{KeyChange, Settings},
    email::{EmailRequest, MailCode},
    gateway::GatewayMetadata,
    picture::PictureAdmin,
    ranked::ai::AiKind,
    report_tokens::ReportScopes,
    reports::{BulkAction, ReportChange, ReportFilter, ReportSort, ReportStatus},
    wire::{GatewayAct, GatewayOrder, GatewayPurpose, Request, Response},
};
use central_client::{Transport, device::DeviceRecord};
use central_identity::{
    Delivery, Presented,
    mail::{Outcome, What},
};
use central_postgres::appoint_admin;

// The same list constructs the requests and matches the enum without a fallback.
// A new variant must have a case here before the suite builds.
macro_rules! cases {
    ($kind:ident; $($variant:ident $fields:tt),+ $(,)?) => {{
        let named = |request: &$kind| match request {
            $($kind::$variant { .. } => stringify!($variant)),+
        };
        vec![$($kind::$variant $fields),+].into_iter().map(move |case| (named(&case), case))
    }};
}

fn settings() -> AiSettings {
    AiSettings {
        fill_in: false,
        fill_in_after: 60,
        drain_minutes: 60,
        global_seats: 0,
        host_reserve: 0,
        carousel_games: 0,
        carousel_daily: 0,
    }
}

fn website(account: [u8; 16]) -> impl Iterator<Item = (&'static str, AdminRequest)> {
    let player = || AiPlayerSettings {
        kind: AiKind::House,
        profile: "house:expert".into(),
        label: "Expert".into(),
        max_games: 1,
        daily_games: None,
        display_name: "KI-Test".into(),
    };
    let report = account;
    let gateway = account;
    cases!(AdminRequest;
        Accounts {query: None, before: None}, Account {account},
        SetAdmin {account, admin: true}, ResetLogin {account},
        Audit {account: None, before: None}, Gateways {state: None, before: None},
        Gateway {gateway}, SetGatewayApproval {gateway, enabled: true},
        SetRankedVerification {gateway, verified: true}, RevokeGatewayToken {token: account},
        SetTag {account, tag: 1234}, LegacyAccounts {}, Overview {},
        Reports {filter: ReportFilter::default(), sort: ReportSort::Received, descending: true, offset: 0, limit: 1},
        ReportFacets {filter: ReportFilter::default()}, Report {report},
        ReportNeighbours {report, filter: ReportFilter::default(), sort: ReportSort::Received, descending: true},
        CrashGroups {filter: ReportFilter::default()}, ReportStats {}, ReportAdmins {},
        SetReport {report, change: ReportChange::default(), expected_revision: None},
        ReportsBulk {reports: vec![report], bulk: BulkAction::Trash},
        TrashReport {report}, RestoreReport {report}, PurgeReport {report},
        AddReportNote {report, text: "note".into()}, RemoveReportNote {report, note: account},
        ReportViews {}, SaveReportView {name: "view".into(), query: String::new()},
        DeleteReportView {view: account}, SetReportsSeen {reports: vec![report], seen: true},
        ReportTokens {}, CreateReportToken {name: "test".into(), scopes: ReportScopes::READ_AND_EDIT, days: 1},
        RevokeReportToken {token: account}, Registration {}, SetRegistration {open: false},
        Picture {request: PictureAdmin::Case {account}}, Ai {request: ai::AiAdmin::Setups},
        AiDrafts {request: ai::draft::Request::Offer}, AiPlayers {},
        CreateAiPlayer {settings: player(), tag: None}, SetAiPlayer {account, settings: player()},
        RemoveAiPlayer {account}, SetAiEnabled {account, enabled: true}, AiSettings {},
        SetAiSettings {settings: settings()}, StopAllAi {}, AiRunnerTokens {},
        CreateAiRunnerToken {name: "test".into(), accounts: vec![account], days: 1},
        RevokeAiRunnerToken {token: account}, AssistantSettings {},
        SetAssistantSettings {settings: Settings::default(), key: KeyChange::Keep},
        AccountGames {account, before: None}, Games {filter: every_game(), before: None},
        Statistics {days: 7}, Countries {},
        Telegram {settings: telegram::Settings::Issue {channel: false, german: false}},
    )
}

fn client(account: [u8; 16], gateway: [u8; 16]) -> Vec<(&'static str, Ask)> {
    let report = account;
    let permit = || Token::generate().unwrap();
    let mut asks = cases!(Ask;
        Overview {}, Statistics {days: 7}, Countries {}, Ladder {days: 7},
        AiResults {days: 7}, Challenges {days: 7}, ChatHealth {days: 7}, Seasons {},
        Games {filter: every_game(), before: None}, Seated {games: vec![account]},
        Accounts {query: None, before: None}, Account {account}, AccountGames {account, before: None},
        AiPlayers {}, AiSettings {},
        Reports {filter: Box::default(), sort: ReportSort::Received, descending: true, offset: 0, limit: 1},
        Report {report}, Gateways {state: None, before: None}, Audit {account: None, before: None},
        Permit {change: Change::StopAllAi {}}, Carry {permit: permit(), change: Change::StopAllAi {}},
    ).collect::<Vec<_>>();
    for (name, change) in cases!(Change;
        SetAiEnabled {account, enabled: false}, SetAiSettings {settings: settings()}, StopAllAi {},
        SetReportStatus {report, status: ReportStatus::Triaged, expected_revision: None},
        AddReportNote {report, text: "note".into()}, SetGatewayApproval {gateway, enabled: true},
        SignOut {account}, BarRanked {account, days: 1, reason: "test".into()},
        LiftRankedBar {account}, SetAiDailyGames {account, games: None}, StopRankedHosting {gateway},
    ) {
        asks.push((
            name,
            Ask::Permit {
                change: change.clone(),
            },
        ));
        asks.push((
            name,
            Ask::Carry {
                permit: permit(),
                change,
            },
        ));
    }
    asks
}

const ORIGIN: &str = "http://127.0.0.1:29235";

fn metadata() -> GatewayMetadata {
    GatewayMetadata {
        name: "Test gateway".into(),
        version: "1".into(),
        website: format!("{ORIGIN}/"),
    }
}

fn gateways(account: [u8; 16], gateway: [u8; 16]) -> [(&'static str, Request); 5] {
    let official = || "http://127.0.0.1:28766".to_owned();
    [
        (
            "RegisterGateway",
            Request::RegisterGateway {
                origin: ORIGIN.into(),
                metadata: metadata(),
            },
        ),
        (
            "SetGatewayAdmins",
            Request::SetGatewayAdmins {
                gateway,
                expected_revision: 1,
                accounts: vec![account],
            },
        ),
        (
            "GatewayToken",
            Request::GatewayToken {
                gateway: official(),
                purpose: GatewayPurpose::Admin,
            },
        ),
        (
            "GatewayActToken",
            Request::GatewayActToken {
                gateway: official(),
                act: GatewayAct::Watch,
                game: account,
            },
        ),
        (
            "GatewayOrderToken",
            Request::GatewayOrderToken {
                gateway: official(),
                order: GatewayOrder::Announce {},
            },
        ),
    ]
}

// An administrator asking to see another table must prove the password
// before Central even says whether the game exists.
fn watching(match_id: [u8; 16]) -> impl Iterator<Item = (&'static str, Request)> {
    use central_api::advent::{AssetScope, Kind, Request as Q};
    let scope = AssetScope::Equipped {
        match_id,
        seat: 0,
        kind: Kind::Sleeve,
    };
    [
        ("TableLooks", Q::TableLooks { match_id }),
        (
            "Asset",
            Q::Asset {
                scope,
                offset: 0,
                cached: None,
            },
        ),
        ("Variants", Q::Variants { scope }),
        (
            "AssetVariant",
            Q::AssetVariant {
                scope,
                digest: [1; 32],
                offset: 0,
                cached: None,
            },
        ),
    ]
    .into_iter()
    .map(|(name, request)| (name, Request::Advent { request }))
}

fn check_requests(f: &Fixture<'_>, device: &Device, gateway: [u8; 16]) -> Vec<&'static str> {
    let account = device.identity.account;
    let given = nonce(f.http, device.id);
    let Ok(Response::DeviceSession { token, .. }) = f.http.exchange(
        &Request::DeviceLogin {
            device: device.id,
            nonce: given.to_vec(),
            signature: device.sign(&given).unwrap().to_vec(),
        },
        None,
    ) else {
        panic!("device sign-in")
    };
    let Presented::Session(native) = f.http.identity.present(&token.bearer(), None).unwrap() else {
        panic!("native session")
    };
    let ask = |request| f.http.exchange(&request, Some((&token).into()));
    for (name, request) in website(account) {
        let request = Request::Admin { request };
        assert_eq!(
            f.browser.answer(&request, Some(&native)).err(),
            Some(Error::Rejected),
            "{name}"
        );
        assert_eq!(ask(request).err(), Some(Error::Rejected), "{name}");
        ask(Request::SessionStatus).unwrap();
    }
    let mut missing = Vec::new();
    for (name, request) in client(account, gateway) {
        assert!(request.valid(), "{name}");
        if !matches!(ask(Request::AdminClient {request}), Ok(Response::AdminClient {answer}) if prove_again(&answer))
        {
            missing.push(name);
        }
        ask(Request::SessionStatus).unwrap();
    }
    for (name, request) in gateways(account, gateway)
        .into_iter()
        .chain(watching(account))
    {
        if !matches!(ask(request), Ok(Response::ProveAgain {})) {
            missing.push(name);
        }
    }
    ask(Request::SessionStatus).unwrap();
    missing
}

pub(super) fn run(f: &Fixture<'_>) {
    let name = "device-rights";
    let person = f.person(name, "198.51.100.134");
    f.runtime.block_on(appoint_admin(f.operator, name)).unwrap();
    let gateway = person
        .native
        .register_gateway(f.http, ORIGIN.into(), metadata())
        .unwrap()
        .gateway;
    // Warm a cached admin answer before the device signs in.
    person
        .native
        .administration(f.http, Ask::Statistics { days: 7 })
        .unwrap();
    let deliver = || f.runtime.block_on(f.http.identity.deliver_mail());
    let address = "device-notice@example.org";
    let set = |address: &str| EmailRequest::Set {
        address: address.into(),
        lang: "de".into(),
    };
    person.native.email(f.http, set(address)).unwrap();
    added(f.http, &person.native, "Pending");
    assert_eq!(deliver(), None);
    person
        .native
        .email(
            f.http,
            EmailRequest::Confirm {
                code: MailCode::parse(&f.mailer.code()).unwrap(),
            },
        )
        .unwrap();
    person
        .native
        .email(f.http, set("next@example.org"))
        .unwrap();
    let before = f.mailer.count();
    let device = added(f.http, &person.native, "Laptop <&>");
    assert_eq!(f.mailer.count(), before, "the request never sends mail");
    f.mailer.next(Outcome::Unavailable);
    assert_eq!(deliver(), Some(Delivery::Failed));
    email::noticed(
        f.mailer,
        (address, "de", device.identity.account, What::DeviceAdded),
    );
    assert_eq!(deliver(), None);
    let missing = check_requests(f, &device, gateway);
    assert!(missing.is_empty(), "missing proof requests {missing:?}");
    assert_eq!(deliver(), None);
    prove(f, &device, gateway);
}

fn prove(f: &Fixture<'_>, device: &Device, gateway: [u8; 16]) {
    let http = f.http;
    let (mut client, _) = central_client::device::sign_in(http, device.id, device).unwrap();
    client.confirm_restored(http).unwrap();
    let document = client.document().to_vec();
    let revision = client.revision();
    let account = device.identity.account;
    let official = || "http://127.0.0.1:28766".to_owned();
    assert!(
        client
            .try_advent(
                http,
                central_api::advent::Request::TableLooks { match_id: account }
            )
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .try_register_gateway(http, ORIGIN.into(), metadata())
            .unwrap()
            .is_none()
    );
    assert_eq!(
        client.try_set_gateway_admins(http, gateway, 1, vec![account]),
        Ok(None)
    );
    assert!(
        client
            .try_gateway_token(http, official(), GatewayPurpose::Admin)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .try_gateway_act_token(http, official(), GatewayAct::Close, account)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .gateway_order_token(http, official(), GatewayOrder::Announce {})
            .unwrap()
            .is_none()
    );
    assert_eq!(
        client.prove_password(http, password::NEW.into()),
        Err(Error::Rejected)
    );
    assert!(!client.administer(http, Change::StopAllAi {}).unwrap());
    assert_eq!(client.account_summary(http).unwrap().signed_in_at, 0);
    client.prove_password(http, password::OLD.into()).unwrap();
    assert_eq!(client.revision(), revision);
    assert_eq!(client.document(), document);
    assert!(client.account_summary(http).unwrap().signed_in_at > 0);
    assert!(client.administer(http, Change::StopAllAi {}).unwrap());
    assert_eq!(
        client.administration(http, Ask::Overview {}).unwrap()["answer"],
        "overview"
    );
    assert_eq!(
        client.set_gateway_admins(http, gateway, 1, vec![account]),
        Ok(2)
    );
    assert_eq!(
        client
            .register_gateway(http, ORIGIN.into(), metadata())
            .unwrap()
            .gateway,
        gateway
    );
    client
        .gateway_token(http, official(), GatewayPurpose::Admin)
        .unwrap();
    let (newer, _) = central_client::device::sign_in(http, device.id, device).unwrap();
    assert_eq!(
        client.prove_password(http, password::OLD.into()),
        Err(Error::Rejected)
    );
    newer.check_active(http).unwrap();
}
