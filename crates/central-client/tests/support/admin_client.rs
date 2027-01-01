//! Administration from the game client over the real listeners (`docs/administration.md`
//! §"From the game client (25 December 2026)"): who is let in, what the answers leave
//! out, and that a change needs a permit of its own, a right that still holds and, where
//! it starts something, a recent password.
use super::{
    Http,
    browser::Browser,
    password::{OLD, browser_sign_in, close, context, moved},
};
use central_api::{
    Error, Token,
    admin::{
        AdminAnswer, AdminRequest, AiPlayerSettings, AiSettings,
        client::{Ask, Change, Json, permit},
        games::{GameFilter, GameSeats},
    },
    gateway::GatewayMetadata,
    ranked::{self, ai::AiKind},
    reports::{Announced, ReportFilter, ReportSort, ReportStatus},
    wire::{Identity, Request, Response},
};
use central_client::{Session, Transport};
use central_postgres::{Appointed, appoint_admin};
use sea_orm::{ConnectionTrait, DatabaseConnection, prelude::Uuid};
use tokio::runtime::Runtime;

const USERNAME: &str = "deskless-one";
const NAME: &str = "Desk_Client";
const TAG: u32 = 0xde51;
const GATEWAY: &str = "http://127.0.0.1:29231";

/// The administrator, signed in at the game client and at the website.
struct Desk<'a> {
    http: &'a Http,
    browser: &'a Browser,
    identity: Identity,
    session: &'a Session,
    cookie: Token,
    runtime: &'a Runtime,
    operator: &'a DatabaseConnection,
}

impl Desk<'_> {
    fn ask(&self, ask: Ask) -> Result<Json, Error> {
        self.session.administration(self.http, ask)
    }

    fn read(&self, ask: Ask) -> Json {
        let answer = self.ask(ask).unwrap();
        tells_no_secret(&answer);
        answer
    }

    fn change(&self, change: Change) -> Result<bool, Error> {
        self.session.administer(self.http, change)
    }

    /// Let this much time pass since the sign-in at the game client.
    fn later(&self, minutes: u32) {
        self.runtime
            .block_on(self.operator.execute_unprepared(&format!(
                "UPDATE central_identity.sessions SET created_at = created_at - interval '{minutes} minutes'
                 WHERE account_id = '{}' AND kind = 'native'",
                Uuid::from_bytes(self.identity.account)
            )))
            .unwrap();
    }
}

pub(crate) fn run(
    http: &Http,
    browser: &Browser,
    bridge: &Token,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let browser = Browser {
        address: browser.address,
        client: "198.51.100.47",
    };
    let (identity, session) = moved(http, bridge, USERNAME);
    http.exchange(
        &Request::LegacyProfile {
            legacy_id: USERNAME.into(),
            display_name: Some(NAME.into()),
            tag: TAG,
        },
        Some(bridge.into()),
    )
    .unwrap();
    close(http, bridge, USERNAME, identity);
    let desk = Desk {
        cookie: browser_sign_in(&browser, identity, context(http, identity), OLD),
        http,
        browser: &browser,
        identity,
        session: &session,
        runtime,
        operator,
    };
    // Everybody else is refused, for a question and for a permit alike.
    for ask in questions(identity) {
        assert_eq!(desk.ask(ask).err(), Some(Error::Rejected));
    }
    assert_eq!(
        desk.change(Change::StopAllAi {}).err(),
        Some(Error::Rejected)
    );
    assert_eq!(
        runtime.block_on(appoint_admin(operator, USERNAME)),
        Ok(Appointed::Appointed)
    );
    // The website has its own door, and this one is not open there.
    assert!(browser.refused(
        &Request::AdminClient {
            request: Ask::Overview {}
        },
        Some(&desk.cookie)
    ));
    reads(&desk);
    let (registered, gateway) = approves(&desk);
    triages(&desk, &gateway);
    orders(&desk, bridge, registered);
    switches(&desk);
    permits(&desk);
    loses_the_right(&desk);
    extended(&desk, bridge, registered);
}

fn questions(identity: Identity) -> Vec<Ask> {
    vec![
        Ask::Overview {},
        Ask::Statistics { days: 7 },
        Ask::Countries {},
        Ask::Ladder { days: 7 },
        Ask::AiResults { days: 7 },
        Ask::Challenges { days: 7 },
        Ask::ChatHealth { days: 7 },
        Ask::ChatMedia {},
        Ask::Seasons {},
        Ask::Games {
            filter: every_game(),
            before: None,
        },
        Ask::Accounts {
            query: None,
            before: None,
        },
        Ask::Account {
            account: identity.account,
        },
        Ask::AccountGames {
            account: identity.account,
            before: None,
        },
        Ask::Seated {
            games: vec![identity.account],
        },
        Ask::AiPlayers {},
        Ask::AiSettings {},
        reports(ReportFilter::default()),
        Ask::Gateways {
            state: None,
            before: None,
        },
        Ask::Audit {
            account: None,
            before: None,
        },
    ]
}

fn reports(filter: ReportFilter) -> Ask {
    Ask::Reports {
        filter: Box::new(filter),
        sort: ReportSort::Received,
        descending: true,
        offset: 0,
        limit: 50,
    }
}

/// The original summaries still omit private fields. Detailed reads use separate requests.
fn tells_no_secret(answer: &Json) {
    fn walk(value: &Json, at: &str) {
        match value {
            Json::Object(fields) => {
                for (key, value) in fields {
                    assert!(
                        ![
                            "username",
                            "admin",
                            "admins",
                            "reset_until",
                            "recovery",
                            "token",
                            "tokens",
                            "live_tokens",
                            "credential_pair",
                            "reporter",
                            "email",
                        ]
                        .contains(&key.as_str()),
                        "{at}.{key}"
                    );
                    walk(value, &format!("{at}.{key}"));
                }
            }
            Json::Array(values) => values.iter().for_each(|value| walk(value, at)),
            Json::String(text) => assert!(!text.contains(USERNAME), "{at}: a sign-in name"),
            _ => {}
        }
    }
    walk(answer, "answer");
}

fn reads(desk: &Desk<'_>) {
    for (ask, answer) in questions(desk.identity).into_iter().zip([
        "overview",
        "statistics",
        "countries",
        "ladder",
        "ai_results",
        "challenges",
        "chat_health",
        "chat_media",
        "seasons",
        "games",
        "accounts",
        "account",
        "games",
        "seated",
        "ai_players",
        "ai_settings",
        "reports",
        "gateways",
        "audit",
    ]) {
        assert_eq!(desk.read(ask)["answer"], answer);
    }
    let found = |query: &str| {
        desk.read(Ask::Accounts {
            query: Some(query.into()),
            before: None,
        })["accounts"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(found(NAME), 1);
    assert_eq!(found(USERNAME), 0, "a sign-in name finds nobody here");
    let page = desk.read(Ask::Account {
        account: desk.identity.account,
    });
    assert_eq!(page["account"]["display_name"], NAME);
    let own = page["account"]["tag"].as_u64().unwrap();
    assert_eq!(found(&format!("#{own:x}")), 1);
    // Out of bounds, whoever asks.
    for ask in [
        Ask::Statistics { days: 0 },
        Ask::Statistics { days: 8 },
        Ask::Ladder { days: 14 },
        Ask::ChatHealth { days: 366 },
        Ask::Accounts {
            query: Some("#zz".into()),
            before: None,
        },
        reports(ReportFilter {
            trash: true,
            ..Default::default()
        }),
    ] {
        assert_eq!(desk.ask(ask).err(), Some(Error::Rejected));
    }
}

/// Its own gateway, approved and disabled again from the client.
fn approves(desk: &Desk<'_>) -> ([u8; 16], Token) {
    let registered = desk
        .session
        .register_gateway(
            desk.http,
            GATEWAY.into(),
            GatewayMetadata {
                name: "Desk gateway".into(),
                version: "1".into(),
                website: format!("{GATEWAY}/"),
            },
        )
        .unwrap();
    let state = || {
        let page = desk.read(Ask::Gateways {
            state: None,
            before: None,
        });
        page["gateways"]
            .as_array()
            .unwrap()
            .iter()
            .find(|gateway| gateway["origin"] == GATEWAY)
            .unwrap()["state"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let approve = |enabled| Change::SetGatewayApproval {
        gateway: registered.gateway,
        enabled,
    };
    assert_eq!(state(), "pending");
    assert_eq!(desk.change(approve(true)), Ok(true));
    assert_eq!(state(), "approved");
    assert_eq!(desk.change(approve(false)), Ok(true));
    assert_eq!(state(), "disabled");
    assert_eq!(desk.change(approve(true)), Ok(true));
    assert_eq!(
        desk.change(Change::SetGatewayApproval {
            gateway: [9; 16],
            enabled: true,
        })
        .err(),
        Some(Error::Rejected)
    );
    (registered.gateway, registered.credential)
}

fn triages(desk: &Desk<'_>, gateway: &Token) {
    let filed = super::reports::filed(
        desk.http,
        gateway,
        &Announced {
            bytes: 9,
            sha256: [7; 32],
        },
    );
    let id: [u8; 16] =
        std::array::from_fn(|i| u8::from_str_radix(&filed[i * 2..i * 2 + 2], 16).unwrap());
    let page = || desk.read(Ask::Report { report: id })["report"].clone();
    let revision = u32::try_from(page()["report"]["revision"].as_u64().unwrap()).unwrap();
    let set = |status, expected_revision| Change::SetReportStatus {
        report: id,
        status,
        expected_revision,
    };
    assert_eq!(
        desk.change(set(ReportStatus::Triaged, Some(revision))),
        Ok(true)
    );
    assert_eq!(page()["report"]["status"], "triaged");
    assert_eq!(
        desk.change(set(ReportStatus::Resolved, Some(revision)))
            .err(),
        Some(Error::Conflict),
        "somebody was faster"
    );
    let note = Change::AddReportNote {
        report: id,
        text: "Seen at the desk.".into(),
    };
    assert_eq!(desk.change(note), Ok(true));
    let page = page();
    assert_eq!(page["notes"][0]["text"], "Seen at the desk.");
    assert_eq!(page["notes"][0]["own"], true);
    let listed = desk.read(reports(ReportFilter {
        statuses: vec![ReportStatus::Triaged],
        ..Default::default()
    }));
    assert!(
        listed["reports"]
            .as_array()
            .unwrap()
            .iter()
            .any(|report| report["excerpt"] == page["report"]["excerpt"])
    );
}

/// A player signed out everywhere, kept out of ranked matches and let in again, and a
/// gateway's ranked hosting. What is refused is the store's to test: a session has
/// twenty permits a minute, and this test comes near them.
fn orders(desk: &Desk<'_>, bridge: &Token, gateway: [u8; 16]) {
    let (player, _) = moved(desk.http, bridge, "deskless-two");
    close(desk.http, bridge, "deskless-two", player);
    let session = central_client::login(desk.http, player, OLD.into()).unwrap();
    let account = player.account;
    let bar = Change::BarRanked {
        account,
        days: 7,
        reason: "Left on purpose.".into(),
    };
    let page = || desk.read(Ask::Account { account });
    let asked = |session: &Session| session.ranked(desk.http, ranked::Request::Barred);
    assert!(page()["bar"].is_null() && page()["account"]["barred_until"].is_null());
    assert!(matches!(
        asked(&session),
        Ok(ranked::Response::Barred { bar: None })
    ));
    assert_eq!(desk.change(bar), Ok(true));
    let read = page();
    assert_eq!(read["bar"]["reason"], "Left on purpose.");
    assert_eq!(read["account"]["barred_until"], read["bar"]["until"]);
    let Ok(ranked::Response::Barred { bar: Some(told) }) = asked(&session) else {
        panic!("the player is told");
    };
    assert_eq!(told.reason, "Left on purpose.");
    assert_eq!(read["bar"]["until"], told.until);
    assert_eq!(desk.change(Change::LiftRankedBar { account }), Ok(true));
    assert!(page()["bar"].is_null());

    session.check_active(desk.http).unwrap();
    assert_eq!(desk.change(Change::SignOut { account }), Ok(true));
    assert!(session.check_active(desk.http).is_err());
    desk.session.check_active(desk.http).unwrap();

    let hosts = || {
        let page = desk.read(Ask::Gateways {
            state: None,
            before: None,
        });
        let gateways = page["gateways"].as_array().unwrap();
        let of = gateways.iter().find(|gateway| gateway["origin"] == GATEWAY);
        of.unwrap().clone()
    };
    desk.runtime
        .block_on(desk.operator.execute_unprepared(&format!(
            "UPDATE central_identity.gateway_approvals SET ranked_verified = true
             WHERE gateway_id = '{}'",
            Uuid::from_bytes(gateway)
        )))
        .unwrap();
    assert_eq!(hosts()["ranked"], true);
    assert_eq!(
        (&hosts()["matches"], &hosts()["matches_alone"]),
        (&0.into(), &0.into())
    );
    let stop = || Change::StopRankedHosting { gateway };
    assert_eq!(desk.change(stop()), Ok(true));
    assert_eq!(hosts()["ranked"], false);
}

/// One AI, made at the website: on and off, the settings, everything stopped.
fn switches(desk: &Desk<'_>) {
    let Response::Admin {
        answer: AdminAnswer::AiPlayerCreated { account, .. },
    } = desk
        .browser
        .answer(
            &Request::Admin {
                request: AdminRequest::CreateAiPlayer {
                    settings: AiPlayerSettings {
                        kind: AiKind::House,
                        profile: "house:expert".into(),
                        label: "Expert".into(),
                        max_games: 1,
                        daily_games: None,
                        display_name: "KI-Desk".into(),
                    },
                    tag: None,
                },
            },
            Some(&desk.cookie),
        )
        .unwrap()
    else {
        panic!("an AI player");
    };
    let player = || {
        desk.read(Ask::AiPlayers {})["players"]
            .as_array()
            .unwrap()
            .iter()
            .find(|player| player["display_name"] == "KI-Desk")
            .unwrap()
            .clone()
    };
    assert_eq!(player()["runner"]["setup"], "never");
    let before = player()["enabled"].as_bool().unwrap();
    for enabled in [!before, before] {
        assert_eq!(
            desk.change(Change::SetAiEnabled { account, enabled }),
            Ok(true)
        );
        assert_eq!(player()["enabled"], enabled);
    }
    let games = Change::SetAiDailyGames {
        account,
        games: Some(12),
    };
    assert!(player()["daily_games"].is_null());
    assert_eq!(desk.change(games), Ok(true));
    assert_eq!(player()["daily_games"], 12);
    // A person is no AI player.
    assert_eq!(
        desk.change(Change::SetAiEnabled {
            account: desk.identity.account,
            enabled: false,
        })
        .err(),
        Some(Error::Rejected)
    );
    let now: AiSettings =
        serde_json::from_value(desk.read(Ask::AiSettings {})["settings"].clone()).unwrap();
    let next = AiSettings {
        global_seats: 3,
        ..now
    };
    assert_eq!(
        desk.change(Change::SetAiSettings { settings: next }),
        Ok(true)
    );
    assert_eq!(desk.read(Ask::AiSettings {})["settings"]["global_seats"], 3);
    // Half an hour after the password, what starts something asks for it again and is not
    // done; what stops something is.
    desk.later(31);
    assert_eq!(
        desk.change(Change::SetAiSettings { settings: now }),
        Ok(false)
    );
    assert_eq!(desk.read(Ask::AiSettings {})["settings"]["global_seats"], 3);
    assert_eq!(desk.change(Change::StopAllAi {}), Ok(true));
    assert_eq!(desk.read(Ask::AiSettings {})["settings"]["global_seats"], 0);
    let audit = desk.read(Ask::Audit {
        account: None,
        before: None,
    });
    let line = &audit["events"][0];
    assert!(
        line["action"].as_str().unwrap().starts_with("ai."),
        "{line}"
    );
    assert_eq!(line["actor"]["display_name"], NAME);
}

/// A permit is good for the change it was asked for, once.
fn permits(desk: &Desk<'_>) {
    let stop = || Change::StopAllAi {};
    let answer = desk.ask(Ask::Permit { change: stop() }).unwrap();
    let given = permit(&answer).unwrap();
    let bytes = given.to_secret_bytes();
    let carry = |change| {
        desk.ask(Ask::Carry {
            permit: Token::from_secret_bytes(bytes.clone()),
            change,
        })
    };
    assert_eq!(carry(stop()).unwrap()["answer"], "done");
    assert_eq!(carry(stop()).err(), Some(Error::Rejected), "once");
    assert_eq!(
        desk.ask(Ask::Carry {
            permit: Token::generate().unwrap(),
            change: stop(),
        })
        .err(),
        Some(Error::Rejected)
    );
}

/// The right ends with the role: a permit from before it is worth nothing.
fn loses_the_right(desk: &Desk<'_>) {
    let answer = desk
        .ask(Ask::Permit {
            change: Change::StopAllAi {},
        })
        .unwrap();
    desk.runtime
        .block_on(desk.operator.execute_unprepared(&format!(
            "DELETE FROM central_identity.account_roles WHERE account_id = '{}'",
            Uuid::from_bytes(desk.identity.account)
        )))
        .unwrap();
    assert_eq!(
        desk.ask(Ask::Carry {
            permit: permit(&answer).unwrap(),
            change: Change::StopAllAi {},
        })
        .err(),
        Some(Error::Rejected)
    );
    for ask in questions(desk.identity) {
        assert_eq!(desk.ask(ask).err(), Some(Error::Rejected));
    }
    // The session is a player's as before.
    desk.session.check_active(desk.http).unwrap();
}

fn extended(desk: &Desk<'_>, bridge: &Token, gateway: [u8; 16]) {
    let http = desk.http;
    let (target, _) = moved(http, bridge, "desk-target");
    close(http, bridge, "desk-target", target);
    let account = target.account;
    desk.runtime
        .block_on(appoint_admin(desk.operator, USERNAME))
        .unwrap();
    let mut admin = central_client::login(http, desk.identity, OLD.into()).unwrap();
    admin.confirm_restored(http).unwrap();
    let ask = |request| admin.administration(http, request).unwrap();
    let carry = |change| admin.administer_with_reply(http, change).unwrap().unwrap();
    assert_eq!(
        ask(Ask::AccountAccess { account })["access"]["username"],
        "desk-target"
    );
    for (index, request) in [
        Ask::Service {},
        Ask::ReportTokens {},
        Ask::AiRunnerTokens {},
        Ask::Registration {},
        Ask::Heartbeats {
            gateway,
            before: None,
        },
        Ask::Gateway { gateway },
        Ask::Announcements {},
        Ask::ReportFacets {
            filter: Box::default(),
        },
        Ask::ReportStats {},
        Ask::ReportAdmins {},
        Ask::ReportViews {},
        Ask::CrashGroups {
            filter: Box::default(),
        },
    ]
    .into_iter()
    .enumerate()
    {
        let answer = admin
            .administration(http, request)
            .unwrap_or_else(|e| panic!("read {index} failed {e:?}"));
        assert!(answer["answer"].is_string());
    }
    secret_once(http, &admin);
    notices(http, &admin);
    carry(Change::Rename {
        account,
        name: "Other_Player".into(),
    });
    let suspend = Change::Suspend {
        account,
        reason: "Test notice".into(),
        until: None,
    };
    carry(suspend);
    let mut received = None;
    assert!(
        central_client::login_with_notice(http, target, OLD.into(), |notice| received =
            Some(notice.reason))
        .is_err()
    );
    assert_eq!(received.as_deref(), Some("Test notice"));
    carry(Change::Reinstate { account });
    assert!(central_client::login(http, target, OLD.into()).is_ok());
    let code = carry(Change::ResetLogin { account });
    assert!(code.get("code").is_some());
    let access = ask(Ask::AccountAccess { account });
    assert!(access["access"]["reset_until"].is_number());
    assert!(access["access"].get("code").is_none());
    carry(Change::Erase {
        account,
        confirmation: "desk-target".into(),
    });
    assert!(
        admin
            .administration(http, Ask::AccountAccess { account })
            .is_err()
    );
    desk.runtime
        .block_on(desk.operator.execute_unprepared(&format!(
            "DELETE FROM central_identity.account_roles WHERE account_id = '{}'",
            Uuid::from_bytes(desk.identity.account)
        )))
        .unwrap();
}

fn notices(http: &Http, admin: &Session) {
    let carry = |change| admin.administer_with_reply(http, change).unwrap().unwrap();
    let posted = carry(Change::Announce {
        begins_at: 1,
        ends_at: 2_000_000_000,
        languages: vec!["de".into()],
        important: true,
        text: "A notice".into(),
    });
    let announcement = serde_json::from_value(posted["id"].clone()).unwrap();
    let published = || {
        central_client::announcements(http)
            .unwrap()
            .iter()
            .any(|item| item.id == announcement)
    };
    assert!(published());
    carry(Change::Recall { announcement });
    assert!(!published());
}

fn secret_once(http: &Http, admin: &Session) {
    let ask = |request| admin.administration(http, request).unwrap();
    let carry = |change| admin.administer_with_reply(http, change).unwrap().unwrap();
    let create = Change::CreateReportToken {
        name: "Reader".into(),
        scopes: central_api::report_tokens::ReportScopes::ONLY_READ,
        days: 1,
    };
    assert_eq!(admin.administer(http, create.clone()), Err(Error::Rejected));
    let grant = ask(Ask::Permit {
        change: create.clone(),
    });
    let issued = ask(Ask::Carry {
        permit: permit(&grant).unwrap(),
        change: create.clone(),
    });
    assert!(issued.get("token").is_some());
    assert_eq!(
        admin
            .administration(
                http,
                Ask::Carry {
                    permit: permit(&grant).unwrap(),
                    change: create
                }
            )
            .err(),
        Some(Error::Rejected)
    );
    let token = serde_json::from_value(issued["id"].clone()).unwrap();
    assert!(
        ask(Ask::ReportTokens {})["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row.get("token").is_none())
    );
    carry(Change::RevokeReportToken { token });
    assert!(
        ask(Ask::ReportTokens {})["tokens"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == issued["id"]
                && row["revoked_at"].is_number()
                && row.get("token").is_none())
    );
}

pub(super) fn every_game() -> GameFilter {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let now = i64::try_from(now).unwrap();
    GameFilter {
        format: None,
        seats: GameSeats::Everyone,
        from: now - 30 * 86_400,
        until: now + 60,
    }
}
