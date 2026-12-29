//! Every refusal has its own test, and each asserts the exact reason, so that none
//! passes because an earlier rule refused the token for another cause.
use super::*;
use zeroize::Zeroizing;

const CENTRAL: &str = "https://central.baylee.app";
const GATEWAY: &str = "https://gateway.example";
const OTHER: &str = "https://other.example";
const NOW: i64 = 1_800_000_000;
const SID: &str = "0123456789abcdef0123456789abcdef";
const JTI: &str = "fedcba9876543210fedcba9876543210";
const ACCOUNT: &str = "019a0000-0000-7000-8000-000000000001";

fn key(byte: u8) -> SigningKey {
    SigningKey::from_seed(&Zeroizing::new([byte; 32]))
}

fn keys(key: &SigningKey) -> KeySet {
    KeySet::new(vec![key.public().clone()]).unwrap()
}

fn gateway_claims() -> GatewayClaims {
    GatewayClaims {
        iss: CENTRAL.into(),
        aud: GATEWAY.into(),
        sub: ACCOUNT.into(),
        sid: SID.into(),
        jti: JTI.into(),
        iat: NOW,
        nbf: NOW,
        exp: NOW + GATEWAY_TOKEN_SECONDS,
        purpose: Purpose::Admit,
        ranked_match: None,
        ranked_generation: None,
        name: Some("Ace".into()),
        tag: Some(7),
        legacy_id: None,
        legacy_deck_source: None,
        terms: None,
        act: None,
        order: None,
    }
}

const GAME: [u8; 16] = [1, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 2];
const MATCH: [u8; 16] = [1, 0x9a, 0, 0, 0, 0, 0x70, 0, 0x80, 0, 0, 0, 0, 0, 0, 3];

/// An administrator's act on [`GAME`].
fn act_claims() -> GatewayClaims {
    GatewayClaims {
        exp: NOW + GATEWAY_ACT_SECONDS,
        purpose: Purpose::AdminAct,
        name: None,
        tag: None,
        act: Some(ActClaim {
            act: Act::Close,
            game: GAME,
        }),
        ..gateway_claims()
    }
}

fn central_claims() -> CentralClaims {
    CentralClaims {
        iss: CENTRAL.into(),
        aud: CENTRAL.into(),
        sub: ACCOUNT.into(),
        sid: SID.repeat(2),
        jti: JTI.into(),
        iat: NOW,
        nbf: NOW,
        exp: NOW + CENTRAL_TOKEN_SECONDS,
    }
}

#[test]
fn only_the_ranked_purpose_can_bind_an_assigned_match() {
    let signing = key(3);
    let mut claims = gateway_claims();
    let mut id = [0; 16];
    id[6] = 0x70;
    id[8] = 0x80;
    claims.ranked_match = Some(id);
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.purpose = Purpose::Ranked;
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.name = None;
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.tag = None;
    assert!(signing.sign(&claims).is_ok());
    claims.legacy_id = Some("old".into());
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.legacy_id = None;
    claims.terms = Some(TermsClaim {
        version: "release".into(),
        digest: "00".repeat(32),
    });
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.terms = None;
    assert!(serde_json::from_str::<Purpose>(r#""ranked""#).is_err());
    assert_eq!(
        serde_json::to_string(&Purpose::Ranked).unwrap(),
        r#""ranked_seat""#
    );
    claims.ranked_match = Some([0; 16]);
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
    claims.ranked_match = None;
    assert_eq!(signing.sign(&claims).err(), Some(JwtError::Claims));
}

#[test]
fn a_token_for_one_act_names_the_act_and_the_game() {
    let key = key(1);
    for act in [Act::Close, Act::Watch] {
        for ranked_match in [None, Some(MATCH)] {
            let mut claims = act_claims();
            claims.act = Some(ActClaim { act, game: GAME });
            claims.ranked_match = ranked_match;
            let token = key.sign(&claims).unwrap();
            let read: GatewayClaims = verify(&token, &keys(&key), AT_GATEWAY).unwrap();
            assert!(read.purpose == Purpose::AdminAct);
            assert!(read.act == Some(ActClaim { act, game: GAME }));
            assert_eq!(read.ranked_match, ranked_match);
            assert_eq!(read.sid, SID);
        }
    }
    let payload = serde_json::to_string(&act_claims()).unwrap();
    assert!(payload.contains(r#""purpose":"admin_act""#));
    assert!(payload.contains(r#""act":{"act":"close","game":[1,154,"#));
}

/// Signs what this module's signer refuses, and says what a verifier makes of it.
fn read_unchecked(claims: &GatewayClaims) -> Option<JwtError> {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let payload = serde_json::to_string(claims).unwrap();
    verify::<GatewayClaims>(&forged(&key, &header, &payload), &keys(&key), AT_GATEWAY).err()
}

#[test]
fn neither_the_signer_nor_a_verifier_takes_a_malformed_act() {
    assert_eq!(read_unchecked(&act_claims()), None);
    let with = |change: fn(&mut GatewayClaims)| {
        let mut claims = act_claims();
        change(&mut claims);
        claims
    };
    let act = Some(ActClaim {
        act: Act::Close,
        game: GAME,
    });
    let ranked = |act| GatewayClaims {
        purpose: Purpose::Ranked,
        ranked_match: Some(MATCH),
        name: None,
        tag: None,
        act,
        ..gateway_claims()
    };
    assert_eq!(read_unchecked(&ranked(None)), None);
    for (why, claims) in [
        ("no act", with(|c| c.act = None)),
        ("no game", with(|c| c.act.as_mut().unwrap().game = [0; 16])),
        (
            "a game of another version",
            with(|c| c.act.as_mut().unwrap().game[6] = 0x40),
        ),
        (
            "a game of another variant",
            with(|c| c.act.as_mut().unwrap().game[8] = 0xc0),
        ),
        ("no match", with(|c| c.ranked_match = Some([0; 16]))),
        ("a generation", with(|c| c.ranked_generation = Some(1))),
        (
            "a match's generation",
            with(|c| {
                c.ranked_match = Some(MATCH);
                c.ranked_generation = Some(1);
            }),
        ),
        ("a name", with(|c| c.name = Some("Ace".into()))),
        ("a tag", with(|c| c.tag = Some(7))),
        ("an old id", with(|c| c.legacy_id = Some("old".into()))),
        (
            "an old id's decks",
            with(|c| {
                c.legacy_id = Some("old".into());
                c.legacy_deck_source = Some([1; 32]);
            }),
        ),
        (
            "terms",
            with(|c| {
                c.terms = Some(TermsClaim {
                    version: "release".into(),
                    digest: "00".repeat(32),
                });
            }),
        ),
        (
            "a second too long",
            with(|c| c.exp = NOW + GATEWAY_ACT_SECONDS + 1),
        ),
        // And no session's token carries an act, nor is one made of an act's.
        (
            "to play",
            GatewayClaims {
                act,
                ..gateway_claims()
            },
        ),
        (
            "to administer",
            GatewayClaims {
                purpose: Purpose::Admin,
                act,
                ..gateway_claims()
            },
        ),
        ("for a ranked seat", ranked(act)),
        ("an act to play", with(|c| c.purpose = Purpose::Admit)),
        ("an act to administer", with(|c| c.purpose = Purpose::Admin)),
        (
            "an act for a ranked seat",
            with(|c| {
                c.purpose = Purpose::Ranked;
                c.ranked_match = Some(MATCH);
            }),
        ),
    ] {
        assert_eq!(key(1).sign(&claims).err(), Some(JwtError::Claims), "{why}");
        assert_eq!(read_unchecked(&claims), Some(JwtError::Claims), "{why}");
    }
}

#[test]
fn an_act_is_read_strictly() {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let payload = serde_json::to_string(&act_claims()).unwrap();
    let act = r#""act":{"act":"close","#;
    assert!(payload.contains(act));
    for changed in [
        payload.replace(act, r#""act":{"act":"close","seat":1,"#),
        payload.replace(act, r#""act":{"act":"close","act":"watch","#),
        payload.replace(act, r#""act":{"act":"admit","#),
        payload.replace(act, r#""act":{"#),
        payload.replace(act, r#""act":{"act":["close","watch"],"#),
        payload.replace("admin_act", "admin-act"),
    ] {
        assert_ne!(changed, payload);
        assert_eq!(
            refusal::<GatewayClaims>(&forged(&key, &header, &changed), &keys(&key), AT_GATEWAY),
            JwtError::Claims,
            "{changed}"
        );
    }
}

/// A gateway built before the acts refuses such a token twice over, by the purpose and by
/// the claim it does not know, and reads every other token as before.
#[test]
fn an_older_gateway_refuses_an_act_and_reads_the_rest() {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Before {
        Admit,
        Admin,
        #[serde(rename = "ranked_seat")]
        Ranked,
    }
    for known in ["admit", "admin", "ranked_seat"] {
        let read: Before = serde_json::from_str(&format!("\"{known}\"")).unwrap();
        assert!(matches!(
            (known, read),
            ("admit", Before::Admit) | ("admin", Before::Admin) | ("ranked_seat", Before::Ranked)
        ));
    }
    let purpose = serde_json::to_string(&Purpose::AdminAct).unwrap();
    assert!(serde_json::from_str::<Before>(&purpose).is_err());
    let claims = |claims: &GatewayClaims| {
        let value = serde_json::to_value(claims).unwrap();
        value.as_object().unwrap().contains_key("act")
    };
    assert!(claims(&act_claims()));
    assert!(!claims(&gateway_claims()), "no other token carries it");
    let act = serde_json::to_value(act_claims()).unwrap();
    assert!(
        !act.as_object().unwrap().contains_key("order"),
        "a gateway from before orders reads an act as before"
    );
}

const OBJECT: [u8; 16] = [9; 16];

/// An administrator's order at the gateway.
fn order_claims(order: OrderClaim) -> GatewayClaims {
    GatewayClaims {
        purpose: Purpose::AdminOrder,
        act: None,
        order: Some(order),
        ..act_claims()
    }
}

fn name(text: &str) -> OrderName {
    OrderName::new(text).unwrap()
}

/// Every order there is.
fn orders() -> Vec<OrderClaim> {
    let version = || name("0.5.6-beta.o1");
    vec![
        OrderClaim::Ban { account: OBJECT },
        OrderClaim::LiftBan { account: OBJECT },
        OrderClaim::BlockCard { card: 0 },
        OrderClaim::LiftBlock { block: OBJECT },
        OrderClaim::Announce {},
        OrderClaim::EndAnnouncement {
            announcement: OBJECT,
        },
        OrderClaim::Say { game: GAME },
        OrderClaim::Remove {
            game: GAME,
            account: OBJECT,
        },
        OrderClaim::BeginMaintenance {
            starts_in: 0,
            minutes: MAX_MAINTENANCE_MINUTES,
            end_games: false,
        },
        OrderClaim::EndMaintenance {},
        OrderClaim::SetLimit {
            limit: name("tables"),
            to: 0,
        },
        OrderClaim::SetSwitch {
            switch: name("updates"),
            to: name("tell"),
        },
        OrderClaim::SetThreshold {
            threshold: name("disk"),
            to: 85,
        },
        OrderClaim::RaiseLog {
            part: name("central"),
            minutes: MAX_LOG_MINUTES,
        },
        OrderClaim::Upkeep {
            task: name("vacuum"),
        },
        OrderClaim::SetProfile {
            host: name("seats-1"),
            profile: name("a.model"),
            enabled: true,
        },
        OrderClaim::LookForUpdate {},
        OrderClaim::InstallUpdate { version: version() },
        OrderClaim::AgreeToUpdate { version: version() },
        OrderClaim::HoldUpdate { version: version() },
        OrderClaim::GoBack { version: version() },
        OrderClaim::RestartPart {
            part: name("agent"),
        },
        OrderClaim::StartBackup {},
    ]
}

#[test]
fn a_token_for_one_order_names_the_order_and_its_object() {
    let key = key(1);
    let mut about_a_game = 0;
    for order in orders() {
        about_a_game += usize::from(order.game().is_some());
        for ranked_match in [None, Some(MATCH)] {
            let mut claims = order_claims(order.clone());
            claims.ranked_match = ranked_match;
            if ranked_match.is_some() && order.game().is_none() {
                assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
                assert_eq!(read_unchecked(&claims), Some(JwtError::Claims));
                continue;
            }
            let token = key.sign(&claims).unwrap();
            let read: GatewayClaims = verify(&token, &keys(&key), AT_GATEWAY).unwrap();
            assert!(read.purpose == Purpose::AdminOrder);
            assert!(read.order.as_ref() == Some(&order) && read.act.is_none());
            assert_eq!(read.ranked_match, ranked_match);
        }
    }
    assert_eq!(about_a_game, 2);
    let payload = serde_json::to_string(&order_claims(orders().remove(0))).unwrap();
    assert!(payload.contains(r#""purpose":"admin_order""#));
    assert!(payload.contains(r#""order":{"order":"ban","account":[9,9,"#));
}

/// A gateway compares the whole order: another value, name or word is another order.
#[test]
fn an_order_is_equal_to_itself_alone() {
    let mut all = orders();
    all.extend([
        OrderClaim::BeginMaintenance {
            starts_in: 0,
            minutes: MAX_MAINTENANCE_MINUTES,
            end_games: true,
        },
        OrderClaim::SetLimit {
            limit: name("tables"),
            to: 1,
        },
        OrderClaim::SetLimit {
            limit: name("guests"),
            to: 0,
        },
        OrderClaim::SetSwitch {
            switch: name("updates"),
            to: name("off"),
        },
        OrderClaim::SetProfile {
            host: name("seats-1"),
            profile: name("a.model"),
            enabled: false,
        },
        OrderClaim::GoBack {
            version: name("0.5.6-beta.o2"),
        },
        OrderClaim::RestartPart {
            part: name("gateway"),
        },
    ]);
    for (at, one) in all.iter().enumerate() {
        for (other_at, other) in all.iter().enumerate() {
            assert!((one == other) == (at == other_at), "{at} and {other_at}");
        }
    }
}

#[test]
fn neither_the_signer_nor_a_verifier_takes_a_malformed_order() {
    let nobody = [0; 16];
    let with = |change: fn(&mut GatewayClaims)| {
        let mut claims = order_claims(OrderClaim::Announce {});
        change(&mut claims);
        claims
    };
    let order = || Some(OrderClaim::Announce {});
    for (why, claims) in [
        ("no order", with(|c| c.order = None)),
        ("an act too", with(|c| c.act = act_claims().act)),
        ("an order in an act's token", {
            let mut claims = act_claims();
            claims.order = order();
            claims
        }),
        ("only an order in an act's token", {
            let mut claims = act_claims();
            claims.act = None;
            claims.order = order();
            claims
        }),
        ("only an act in an order's token", {
            let mut claims = act_claims();
            claims.purpose = Purpose::AdminOrder;
            claims
        }),
        (
            "to play",
            GatewayClaims {
                order: order(),
                ..gateway_claims()
            },
        ),
        (
            "to administer",
            GatewayClaims {
                purpose: Purpose::Admin,
                order: order(),
                ..gateway_claims()
            },
        ),
        ("a name", with(|c| c.name = Some("Ace".into()))),
        ("a tag", with(|c| c.tag = Some(7))),
        ("an old id", with(|c| c.legacy_id = Some("old".into()))),
        ("a generation", with(|c| c.ranked_generation = Some(1))),
        (
            "a second too long",
            with(|c| c.exp = NOW + GATEWAY_ACT_SECONDS + 1),
        ),
        (
            "a ban of nobody",
            order_claims(OrderClaim::Ban { account: nobody }),
        ),
        (
            "a lift of nobody's ban",
            order_claims(OrderClaim::LiftBan { account: nobody }),
        ),
        (
            "a lift of no block",
            order_claims(OrderClaim::LiftBlock { block: nobody }),
        ),
        (
            "an end of no announcement",
            order_claims(OrderClaim::EndAnnouncement {
                announcement: nobody,
            }),
        ),
        (
            "a line to no game",
            order_claims(OrderClaim::Say { game: OBJECT }),
        ),
        (
            "a removal from no game",
            order_claims(OrderClaim::Remove {
                game: nobody,
                account: OBJECT,
            }),
        ),
        (
            "a removal of nobody",
            order_claims(OrderClaim::Remove {
                game: GAME,
                account: nobody,
            }),
        ),
    ] {
        assert_eq!(key(1).sign(&claims).err(), Some(JwtError::Claims), "{why}");
        assert_eq!(read_unchecked(&claims), Some(JwtError::Claims), "{why}");
    }
}

#[test]
fn an_orders_numbers_have_their_bounds() {
    for (why, order) in [
        (
            "a maintenance of no length",
            OrderClaim::BeginMaintenance {
                starts_in: 5,
                minutes: 0,
                end_games: false,
            },
        ),
        (
            "a maintenance without an end",
            OrderClaim::BeginMaintenance {
                starts_in: 5,
                minutes: MAX_MAINTENANCE_MINUTES + 1,
                end_games: false,
            },
        ),
        (
            "a maintenance of another day",
            OrderClaim::BeginMaintenance {
                starts_in: MAX_MAINTENANCE_AHEAD + 1,
                minutes: 60,
                end_games: false,
            },
        ),
        (
            "a log raised for good",
            OrderClaim::RaiseLog {
                part: name("central"),
                minutes: MAX_LOG_MINUTES + 1,
            },
        ),
        (
            "a log raised for no time",
            OrderClaim::RaiseLog {
                part: name("central"),
                minutes: 0,
            },
        ),
    ] {
        let claims = order_claims(order);
        assert_eq!(key(1).sign(&claims).err(), Some(JwtError::Claims), "{why}");
        assert_eq!(read_unchecked(&claims), Some(JwtError::Claims), "{why}");
    }
}

#[test]
fn an_order_is_read_strictly() {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let payload = serde_json::to_string(&order_claims(orders().remove(0))).unwrap();
    let order = r#""order":{"order":"ban","#;
    assert!(payload.contains(order));
    for changed in [
        payload.replace(order, r#""order":{"order":"ban","until":1,"#),
        payload.replace(order, r#""order":{"order":"announce","#),
        payload.replace(order, r#""order":{"order":"make_admin","#),
        payload.replace(order, r#""order":{"#),
        payload.replace("admin_order", "admin_act"),
        payload.replace("admin_order", "admin"),
    ] {
        assert_ne!(changed, payload);
        assert_eq!(
            refusal::<GatewayClaims>(&forged(&key, &header, &changed), &keys(&key), AT_GATEWAY),
            JwtError::Claims,
            "{changed}"
        );
    }
}

#[test]
fn a_name_in_an_order_is_a_name() {
    for good in [
        "agent",
        "0.5.5-beta.o1",
        "guests_at_once",
        &"x".repeat(MAX_ORDER_NAME),
    ] {
        assert_eq!(OrderName::new(good).unwrap().as_str(), good);
    }
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let claims = order_claims(OrderClaim::RestartPart {
        part: name("agent"),
    });
    let payload = serde_json::to_string(&claims).unwrap();
    for bad in [
        "",
        "a b",
        "-rf",
        ".x",
        "../agent",
        "a/b",
        "agent;reboot",
        "$(reboot)",
        "a\\nb",
        "ü",
        &"x".repeat(MAX_ORDER_NAME + 1),
    ] {
        assert!(OrderName::new(bad).is_none(), "{bad:?}");
        let changed = payload.replace(r#""agent""#, &format!("\"{bad}\""));
        assert_ne!(changed, payload);
        assert_eq!(
            refusal::<GatewayClaims>(&forged(&key, &header, &changed), &keys(&key), AT_GATEWAY),
            JwtError::Claims,
            "{bad:?}"
        );
    }
}

/// Fixed vectors, computed apart from this crate (RFC 8032, RFC 7638): a claim that one
/// purpose has changes no byte of any other token.
#[test]
fn every_other_token_is_fixed_to_the_byte() {
    fn check(claims: &impl Claims, typ: &str, payload: &str, seal: &str) {
        let header = format!(
            r#"{{"alg":"EdDSA","typ":"{typ}","kid":"UDDReOZl1ipXAfp9wYsm13sDBMK5og--QWdBjzuf6o4"}}"#
        );
        let expected = format!(
            "{}.{}.{seal}",
            encode(header.as_bytes()),
            encode(payload.as_bytes())
        );
        assert_eq!(*key(1).sign(claims).unwrap(), expected, "{payload}");
    }
    check(
        &gateway_claims(),
        "baylee-gateway+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://gateway.example","sub":"019a0000-0000-7000-8000-000000000001","sid":"0123456789abcdef0123456789abcdef","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800003600,"purpose":"admit","name":"Ace","tag":7}"#,
        "hOh4XVcDHl0YibiHP-0INRMfAMzsoH8GyLxqU8r6TFPc8rMprSYZnjrw5L-YzaqkqeZca7xOurBvkfJWmkEBCg",
    );
    check(
        &GatewayClaims {
            legacy_id: Some("old".into()),
            legacy_deck_source: Some([1; 32]),
            terms: Some(TermsClaim {
                version: "release".into(),
                digest: "00".repeat(32),
            }),
            ..gateway_claims()
        },
        "baylee-gateway+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://gateway.example","sub":"019a0000-0000-7000-8000-000000000001","sid":"0123456789abcdef0123456789abcdef","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800003600,"purpose":"admit","name":"Ace","tag":7,"legacy_id":"old","legacy_deck_source":[1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1],"terms":{"version":"release","digest":"0000000000000000000000000000000000000000000000000000000000000000"}}"#,
        "qql1Ql4kDPHl0wqHCw5KuEc2B6ZNVlhh_9tdNfPKKgirK89oxgPdvVtXiYts2cUrzg38B5mhIaVxhsw9yK7_Dw",
    );
    check(
        &GatewayClaims {
            purpose: Purpose::Admin,
            ..gateway_claims()
        },
        "baylee-gateway+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://gateway.example","sub":"019a0000-0000-7000-8000-000000000001","sid":"0123456789abcdef0123456789abcdef","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800003600,"purpose":"admin","name":"Ace","tag":7}"#,
        "OEIV37JIbjuGeOp48ps9J-ejmVXmJNm2QYaIUiBZOoYeV-l-e1163KIzwV-pac7B6P2gK3iGPQJO7HRm9dx9AA",
    );
    check(
        &GatewayClaims {
            purpose: Purpose::Ranked,
            ranked_match: Some(MATCH),
            ranked_generation: Some(2),
            name: None,
            tag: None,
            ..gateway_claims()
        },
        "baylee-gateway+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://gateway.example","sub":"019a0000-0000-7000-8000-000000000001","sid":"0123456789abcdef0123456789abcdef","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800003600,"purpose":"ranked_seat","ranked_match":[1,154,0,0,0,0,112,0,128,0,0,0,0,0,0,3],"ranked_generation":2}"#,
        "Sp-HuKnjBeCYHwda0YkP3TbRnLM-lw3oZLWIWYFzUpdEa8n6a9DAJ-uan9v1PgXm7WYCpByXlTZeofTqJbjtBg",
    );
    check(
        &revocation_claims(),
        "baylee-revocation+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://gateway.example","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800000060,"from":4,"seq":4,"sids":["0123456789abcdef0123456789abcdef"]}"#,
        "Ysxbpoisy79BWr_ksAXjt4TrRj9G5vAHdj6OMqqstlBaP2tLR_m5J0qho40lFyetngPNgarbq457WV9dDI2UCg",
    );
    check(
        &central_claims(),
        "baylee-central+jwt",
        r#"{"iss":"https://central.baylee.app","aud":"https://central.baylee.app","sub":"019a0000-0000-7000-8000-000000000001","sid":"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef","jti":"fedcba9876543210fedcba9876543210","iat":1800000000,"nbf":1800000000,"exp":1800043200}"#,
        "fJg9abQO5l7AYXdAMT3Kc60r-HYoyOHwSoE-rPBVBdMI7rRsM-daYNkyVznUYEtRlFUstj2wMxsRBkn5kokkDQ",
    );
}

fn revocation_claims() -> RevocationClaims {
    RevocationClaims {
        iss: CENTRAL.into(),
        aud: GATEWAY.into(),
        jti: JTI.into(),
        iat: NOW,
        nbf: NOW,
        exp: NOW + REVOCATION_SECONDS,
        from: 4,
        seq: 4,
        sids: vec![SID.into()],
    }
}

const AT_GATEWAY: Expected<'static> = Expected {
    issuer: CENTRAL,
    audience: GATEWAY,
    now: NOW,
};

fn refusal<C: Claims>(token: &str, keys: &KeySet, expected: Expected<'_>) -> JwtError {
    verify::<C>(token, keys, expected).err().expect("refused")
}

/// A token signed by `key` with these exact header and payload bytes: what an attacker
/// holding the key, or a buggy issuer, could send.
fn forged(key: &SigningKey, header: &str, payload: &str) -> String {
    use ed25519_dalek::Signer as _;
    let signed = format!(
        "{}.{}",
        encode(header.as_bytes()),
        encode(payload.as_bytes())
    );
    let signature = key.raw().sign(signed.as_bytes());
    format!("{signed}.{}", encode(&signature.to_bytes()))
}

fn gateway_payload() -> String {
    serde_json::to_string(&gateway_claims()).unwrap()
}

#[test]
fn each_kind_round_trips() {
    let key = key(1);
    let set = keys(&key);
    let token = key.sign(&gateway_claims()).unwrap();
    let claims: GatewayClaims = verify(&token, &set, AT_GATEWAY).unwrap();
    assert_eq!(claims.sid, SID);
    assert_eq!(claims.name.as_deref(), Some("Ace"));
    assert_eq!(claims.account().unwrap()[0], 0x01);
    let token = key.sign(&revocation_claims()).unwrap();
    let claims: RevocationClaims = verify(&token, &set, AT_GATEWAY).unwrap();
    assert_eq!((claims.from, claims.seq), (4, 4));
    let token = key.sign(&central_claims()).unwrap();
    let at_central = Expected {
        issuer: CENTRAL,
        audience: CENTRAL,
        now: NOW,
    };
    let claims: CentralClaims = verify(&token, &set, at_central).unwrap();
    assert_eq!(claims.sid, SID.repeat(2));
}

#[test]
fn refuses_the_wrong_audience() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let elsewhere = Expected {
        audience: OTHER,
        ..AT_GATEWAY
    };
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key), elsewhere),
        JwtError::Audience
    );
    let token = key.sign(&revocation_claims()).unwrap();
    assert_eq!(
        refusal::<RevocationClaims>(&token, &keys(&key), elsewhere),
        JwtError::Audience
    );
}

#[test]
fn refuses_an_audience_that_is_a_list() {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let payload = gateway_payload().replace(
        &format!(r#""aud":"{GATEWAY}""#),
        &format!(r#""aud":["{GATEWAY}"]"#),
    );
    assert_eq!(
        refusal::<GatewayClaims>(&forged(&key, &header, &payload), &keys(&key), AT_GATEWAY),
        JwtError::Claims
    );
}

#[test]
fn refuses_the_wrong_issuer() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let elsewhere = Expected {
        issuer: OTHER,
        ..AT_GATEWAY
    };
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key), elsewhere),
        JwtError::Issuer
    );
}

#[test]
fn refuses_an_expired_token_after_the_tolerance_only() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let exp = NOW + GATEWAY_TOKEN_SECONDS;
    let at = |now| Expected { now, ..AT_GATEWAY };
    assert!(verify::<GatewayClaims>(&token, &keys(&key), at(exp + LEEWAY_SECONDS - 1)).is_ok());
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key), at(exp + LEEWAY_SECONDS)),
        JwtError::Expired
    );
}

#[test]
fn refuses_a_token_not_yet_valid_past_the_tolerance_only() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let at = |now| Expected { now, ..AT_GATEWAY };
    assert!(verify::<GatewayClaims>(&token, &keys(&key), at(NOW - LEEWAY_SECONDS)).is_ok());
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key), at(NOW - LEEWAY_SECONDS - 1)),
        JwtError::NotYetValid
    );
}

#[test]
fn refuses_every_other_algorithm_whatever_the_signature() {
    let key = key(1);
    let kid = key.public().kid().to_owned();
    for alg in ["none", "HS256", "RS256", "ES256", "eddsa", "EdDSA "] {
        let header = format!(r#"{{"alg":"{alg}","typ":"baylee-gateway+jwt","kid":"{kid}"}}"#);
        assert_eq!(
            refusal::<GatewayClaims>(
                &forged(&key, &header, &gateway_payload()),
                &keys(&key),
                AT_GATEWAY
            ),
            JwtError::Algorithm,
            "{alg}"
        );
    }
    // `alg: none` with an empty signature, the classic form.
    let header =
        encode(format!(r#"{{"alg":"none","typ":"baylee-gateway+jwt","kid":"{kid}"}}"#).as_bytes());
    let token = format!("{header}.{}.", encode(gateway_payload().as_bytes()));
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key), AT_GATEWAY),
        JwtError::Algorithm
    );
}

#[test]
fn refuses_a_header_with_anything_more_or_in_another_order() {
    let key = key(1);
    let kid = key.public().kid().to_owned();
    for (header, why) in [
        (
            format!(r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{kid}","jwk":{{}}}}"#),
            JwtError::Malformed,
        ),
        (
            format!(r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{kid}","crit":["x"]}}"#),
            JwtError::Malformed,
        ),
        (
            format!(r#"{{"typ":"baylee-gateway+jwt","alg":"EdDSA","kid":"{kid}"}}"#),
            JwtError::Algorithm,
        ),
        (
            format!(r#"{{ "alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{kid}"}}"#),
            JwtError::Algorithm,
        ),
    ] {
        assert_eq!(
            refusal::<GatewayClaims>(
                &forged(&key, &header, &gateway_payload()),
                &keys(&key),
                AT_GATEWAY
            ),
            why,
            "{header}"
        );
    }
}

#[test]
fn refuses_an_unknown_kid() {
    let signer = key(1);
    let token = signer.sign(&gateway_claims()).unwrap();
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&key(2)), AT_GATEWAY),
        JwtError::UnknownKey
    );
}

#[test]
fn refuses_a_key_named_by_another_kid() {
    // The token claims the trusted key's `kid` but was signed by another key.
    let trusted = key(1);
    let attacker = key(2);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        trusted.public().kid()
    );
    assert_eq!(
        refusal::<GatewayClaims>(
            &forged(&attacker, &header, &gateway_payload()),
            &keys(&trusted),
            AT_GATEWAY
        ),
        JwtError::Signature
    );
}

#[test]
fn refuses_a_changed_payload_or_signature() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let parts: Vec<&str> = token.split('.').collect();
    let mut claims = gateway_claims();
    claims.sub = "019a0000-0000-7000-8000-000000000002".into();
    let other = encode(serde_json::to_string(&claims).unwrap().as_bytes());
    let swapped = format!("{}.{other}.{}", parts[0], parts[2]);
    assert_eq!(
        refusal::<GatewayClaims>(&swapped, &keys(&key), AT_GATEWAY),
        JwtError::Signature
    );
    let zero = encode(&[0; 64]);
    let blank = format!("{}.{}.{zero}", parts[0], parts[1]);
    assert_eq!(
        refusal::<GatewayClaims>(&blank, &keys(&key), AT_GATEWAY),
        JwtError::Signature
    );
}

#[test]
fn refuses_one_kind_read_as_another() {
    let key = key(1);
    let set = keys(&key);
    let gateway = key.sign(&gateway_claims()).unwrap();
    let revocation = key.sign(&revocation_claims()).unwrap();
    let central = key.sign(&central_claims()).unwrap();
    let at_central = Expected {
        issuer: CENTRAL,
        audience: CENTRAL,
        now: NOW,
    };
    // A gateway token offered at Central, and Central's token offered at a gateway.
    assert_eq!(
        refusal::<CentralClaims>(&gateway, &set, at_central),
        JwtError::Kind
    );
    assert_eq!(
        refusal::<GatewayClaims>(&central, &set, AT_GATEWAY),
        JwtError::Kind
    );
    assert_eq!(
        refusal::<GatewayClaims>(&revocation, &set, AT_GATEWAY),
        JwtError::Kind
    );
    assert_eq!(
        refusal::<RevocationClaims>(&gateway, &set, AT_GATEWAY),
        JwtError::Kind
    );
}

#[test]
fn refuses_a_gateway_token_relabelled_as_central() {
    // Even under a valid signature the claims of another kind do not parse.
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-central+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let at_central = Expected {
        issuer: CENTRAL,
        audience: GATEWAY,
        now: NOW,
    };
    assert_eq!(
        refusal::<CentralClaims>(
            &forged(&key, &header, &gateway_payload()),
            &keys(&key),
            at_central
        ),
        JwtError::Claims
    );
}

#[test]
fn refuses_unknown_missing_and_duplicate_claims() {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let payload = gateway_payload();
    let body = payload.strip_suffix('}').unwrap();
    for changed in [
        format!(r#"{body},"admin":true}}"#),
        format!(r#"{body},"sid":"{SID}"}}"#),
        payload.replace(r#""exp":"#, r#""expires":"#),
        payload.replace(&format!(r#""nbf":{NOW},"#), ""),
        payload.replace(&format!(r#""iss":"{CENTRAL}","#), ""),
        payload.replace(r#""purpose":"admit""#, r#""purpose":"export""#),
    ] {
        assert_eq!(
            refusal::<GatewayClaims>(&forged(&key, &header, &changed), &keys(&key), AT_GATEWAY),
            JwtError::Claims,
            "{changed}"
        );
    }
}

#[test]
fn refuses_a_lifetime_longer_than_its_kind() {
    let key = key(1);
    let header = format!(
        r#"{{"alg":"EdDSA","typ":"baylee-gateway+jwt","kid":"{}"}}"#,
        key.public().kid()
    );
    let mut claims = gateway_claims();
    claims.exp = NOW + GATEWAY_TOKEN_SECONDS + 1;
    let payload = serde_json::to_string(&claims).unwrap();
    assert_eq!(
        refusal::<GatewayClaims>(&forged(&key, &header, &payload), &keys(&key), AT_GATEWAY),
        JwtError::Claims
    );
    let mut claims = gateway_claims();
    claims.nbf = claims.exp;
    let payload = serde_json::to_string(&claims).unwrap();
    assert_eq!(
        refusal::<GatewayClaims>(&forged(&key, &header, &payload), &keys(&key), AT_GATEWAY),
        JwtError::Claims
    );
}

#[test]
fn refuses_malformed_input_before_it_is_read() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    let padded = format!("{}=", token.as_str());
    let spaced = format!(" {}", token.as_str());
    let four = format!("{}.AAAA", token.as_str());
    let long = "a".repeat(Kind::Gateway.max_bytes() + 1);
    for text in [
        "",
        ".",
        "..",
        "a.b",
        padded.as_str(),
        spaced.as_str(),
        four.as_str(),
        long.as_str(),
    ] {
        assert_eq!(
            refusal::<GatewayClaims>(text, &keys(&key), AT_GATEWAY),
            JwtError::Malformed,
            "{text}"
        );
    }
}

#[test]
fn refuses_a_noncanonical_signature_encoding() {
    let key = key(1);
    let token = key.sign(&gateway_claims()).unwrap();
    // 64 bytes leave four unused bits in the last character: setting one writes the
    // same bytes under a second spelling, which must not verify.
    let (head, last) = token.rsplit_once('.').unwrap();
    let mut signature = last.to_owned();
    let end = signature.pop().unwrap();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let index = alphabet.iter().position(|b| char::from(*b) == end).unwrap();
    signature.push(char::from(alphabet[index | 1]));
    assert_ne!(signature, last);
    assert_eq!(
        refusal::<GatewayClaims>(&format!("{head}.{signature}"), &keys(&key), AT_GATEWAY),
        JwtError::Malformed
    );
}

#[test]
fn signing_refuses_what_a_verifier_would() {
    let key = key(1);
    let mut claims = gateway_claims();
    claims.sid = "not a sid".into();
    assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
    let mut claims = gateway_claims();
    claims.name = Some("n".repeat(Kind::Gateway.max_bytes()));
    assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
    let mut claims = revocation_claims();
    claims.sids.push(SID.into());
    assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
    let mut claims = revocation_claims();
    claims.from = 0;
    claims.seq = 0;
    assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
}

#[test]
fn a_full_page_of_sids_fits_a_message() {
    let key = key(1);
    let mut claims = revocation_claims();
    claims.from = 1;
    claims.seq = MAX_SIDS as u64;
    claims.sids = vec![SID.into(); MAX_SIDS];
    let token = key.sign(&claims).unwrap();
    assert!(verify::<RevocationClaims>(&token, &keys(&key), AT_GATEWAY).is_ok());
    claims.seq += 1;
    claims.sids.push(SID.into());
    assert_eq!(key.sign(&claims).err(), Some(JwtError::Claims));
}

#[test]
fn a_replayed_message_is_refused_and_a_retry_is_not() {
    let mut cache = ReplayCache::new(8);
    let message = revocation_claims();
    cache.take(&message, NOW).unwrap();
    assert_eq!(cache.take(&message, NOW), Err(JwtError::Replayed));
    // A retry of the same numbers is signed afresh, under a new `jti`.
    let mut retry = revocation_claims();
    retry.jti = "00000000000000000000000000000001".into();
    cache.take(&retry, NOW).unwrap();
}

#[test]
fn the_replay_cache_refuses_rather_than_forgets_a_live_message() {
    let mut cache = ReplayCache::new(1);
    cache.take(&revocation_claims(), NOW).unwrap();
    let mut second = revocation_claims();
    second.jti = "00000000000000000000000000000001".into();
    assert_eq!(cache.take(&second, NOW), Err(JwtError::Full));
    // Past the message's last valid second the entry may go: it can no longer verify.
    let later = NOW + REVOCATION_SECONDS + LEEWAY_SECONDS;
    cache.take(&second, later).unwrap();
    assert_eq!(cache.take(&second, later), Err(JwtError::Replayed));
}

#[test]
fn a_full_replay_cache_keeps_every_message_to_its_last_valid_second() {
    let key = key(1);
    let live = key.sign(&revocation_claims()).unwrap();
    let mut cache = ReplayCache::new(1);
    cache.take(&revocation_claims(), NOW).unwrap();
    let mut other = revocation_claims();
    other.jti = "00000000000000000000000000000001".into();
    let last = NOW + REVOCATION_SECONDS + LEEWAY_SECONDS - 1;
    // While the message still verifies, no other one may push it out.
    let at = |now| Expected { now, ..AT_GATEWAY };
    assert!(verify::<RevocationClaims>(&live, &keys(&key), at(last)).is_ok());
    assert_eq!(cache.take(&other, last), Err(JwtError::Full));
    assert_eq!(
        cache.take(&revocation_claims(), last),
        Err(JwtError::Replayed)
    );
    // From the second it no longer verifies, its place is free.
    assert!(verify::<RevocationClaims>(&live, &keys(&key), at(last + 1)).is_err());
    cache.take(&other, last + 1).unwrap();
}

#[test]
fn a_replay_cache_without_room_takes_nothing_and_a_refusal_takes_no_room() {
    let mut none = ReplayCache::new(0);
    assert_eq!(none.take(&revocation_claims(), NOW), Err(JwtError::Full));
    let with = |n: u32| {
        let mut claims = revocation_claims();
        claims.jti = format!("{n:032x}");
        claims
    };
    let mut cache = ReplayCache::new(2);
    cache.take(&with(1), NOW).unwrap();
    for _ in 0..5 {
        assert_eq!(cache.take(&with(1), NOW), Err(JwtError::Replayed));
    }
    cache.take(&with(2), NOW).unwrap();
    assert_eq!(cache.take(&with(3), NOW), Err(JwtError::Full));
    // Neither refusal displaced what was taken.
    for taken in [1, 2] {
        assert_eq!(cache.take(&with(taken), NOW), Err(JwtError::Replayed));
    }
}

#[test]
fn rotation_keeps_old_tokens_valid_while_their_key_is_listed() {
    let old = key(1);
    let new = key(2);
    let token = old.sign(&gateway_claims()).unwrap();
    let both = KeySet::new(vec![new.public().clone(), old.public().clone()]).unwrap();
    assert!(verify::<GatewayClaims>(&token, &both, AT_GATEWAY).is_ok());
    assert_eq!(
        refusal::<GatewayClaims>(&token, &keys(&new), AT_GATEWAY),
        JwtError::UnknownKey
    );
}

#[test]
fn a_key_set_round_trips_through_its_document() {
    let set = KeySet::new(vec![key(1).public().clone(), key(2).public().clone()]).unwrap();
    let read = KeySet::from_jwks(&set.to_jwks().unwrap()).unwrap();
    assert_eq!(read.keys().len(), 2);
    assert!(read.find(key(2).public().kid()).is_some());
}

#[test]
fn a_document_is_refused_for_any_departure() {
    let good = String::from_utf8(keys(&key(1)).to_jwks().unwrap()).unwrap();
    let kid = key(1).public().kid().to_owned();
    let mut other = kid.clone();
    other.replace_range(0..1, if other.starts_with('A') { "B" } else { "A" });
    let long = " ".repeat(MAX_JWKS_BYTES + 1);
    for document in [
        r#"{"keys":[]}"#.to_owned(),
        "not json".to_owned(),
        long,
        good.replace("OKP", "EC"),
        good.replace("Ed25519", "Ed448"),
        good.replace("EdDSA", "ES256"),
        good.replace(r#""use":"sig""#, r#""use":"enc""#),
        good.replace(&kid, &other),
        good.replace(r#""kty""#, r#""d":"AAAA","kty""#),
    ] {
        assert_eq!(
            KeySet::from_jwks(document.as_bytes()).err(),
            Some(JwtError::Malformed),
            "{document}"
        );
    }
    let nine: Vec<_> = (1..=9).map(|byte| key(byte).public().clone()).collect();
    assert!(KeySet::new(nine).is_err());
    assert!(KeySet::new(vec![key(1).public().clone(), key(1).public().clone()]).is_err());
}

#[test]
fn a_small_order_key_is_refused() {
    let mut identity = [0; 32];
    identity[0] = 1;
    assert_eq!(
        PublicKey::from_bytes(&identity).err(),
        Some(JwtError::Malformed)
    );
}

#[test]
fn rfc_8037_vectors_hold() {
    use base64ct::{Base64UrlUnpadded, Encoding as _};
    use ed25519_dalek::Signer as _;
    // RFC 8037 appendix A.1 to A.4.
    let d = Base64UrlUnpadded::decode_vec("nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A").unwrap();
    let seed: [u8; 32] = d.try_into().unwrap();
    let key = SigningKey::from_seed(&Zeroizing::new(seed));
    assert_eq!(
        key.public().kid(),
        "kPrK_qmxVWaYVA9wwBF6Iuo3vVzz7TxHCTwXBygrS4k"
    );
    assert_eq!(
        encode(&key.public().to_bytes()),
        "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"
    );
    let signature = key
        .raw()
        .sign(b"eyJhbGciOiJFZERTQSJ9.RXhhbXBsZSBvZiBFZDI1NTE5IHNpZ25pbmc");
    assert_eq!(
        encode(&signature.to_bytes()),
        "hgyY0il_MGCjP0JzlnLWG1PPOt7-09PGcvMg3AIbQR6dWbhijcNR4ki4iylGjg5BhVsPt9g7sVvpAr_MuM0KAg"
    );
}

#[test]
fn nothing_prints_a_key_or_a_token() {
    let key = key(1);
    let printed = format!("{key:?} {:?}", key.public());
    assert!(printed.contains(key.public().kid()));
    assert!(!printed.contains(&encode(&[1; 32])));
    assert_eq!(JwtError::Signature.to_string(), "token rejected");
}
