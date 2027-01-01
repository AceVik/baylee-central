//! What a credential of one deployment does when it is asked to go to the other:
//! nothing leaves the program (`docs/operations.md` §"Running staging").
use super::*;
use central_api::{
    Bearer, Deployment, LEGACY_ORIGIN, Token,
    tower_access::Grant,
    wire::{Discovery, GatewayAct, GatewayOrder, GatewayPurpose},
};
use std::cell::{Cell, RefCell};

const PASSWORD: &str = "synthetic old password";

/// A Central that answers whatever it was given, and counts what reached it.
struct Central {
    endpoint: Endpoint,
    answer: RefCell<Option<Response>>,
    sent: Cell<usize>,
}

impl Central {
    fn at(endpoint: impl Into<Endpoint>, answer: Option<Response>) -> Self {
        Self {
            endpoint: endpoint.into(),
            answer: RefCell::new(answer),
            sent: Cell::new(0),
        }
    }
}

impl Transport for Central {
    fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }
    fn exchange(&self, _: &Request, _: Option<Bearer<'_>>) -> Result<Response, Error> {
        self.sent.set(self.sent.get() + 1);
        self.answer.borrow_mut().take().ok_or(Error::Unavailable)
    }
}

fn restored(endpoint: Endpoint) -> Session {
    let mut account = [7; 16];
    account[6] = 0x77;
    account[8] = 0x87;
    let mut session = Session::new(
        endpoint,
        Identity { account, epoch: 1 },
        SignedToken::new(Zeroizing::new("synthetic.signed.token".into())).unwrap(),
        MasterKey::generate().unwrap(),
    );
    session.confirmed = true;
    session
}

fn other(own: Deployment) -> Deployment {
    match own {
        Deployment::Live => Deployment::Staging,
        Deployment::Staging => Deployment::Live,
    }
}

/// The old password is refused before anything is sent, whatever staging's
/// Central said before; live and development still send it once.
#[test]
fn an_old_password_never_leaves_for_staging() {
    let sends = |endpoint: Endpoint| {
        let central = Central::at(endpoint, None);
        let refused = crate::legacy_login(&central, "synthetic".into(), PASSWORD);
        (refused.err(), central.sent.get())
    };
    assert_eq!(sends(Endpoint::staging()), (Some(Error::Rejected), 0));
    for endpoint in [
        Endpoint::live(),
        Endpoint::development("http://127.0.0.1:9000").unwrap(),
    ] {
        assert_eq!(sends(endpoint), (Some(Error::Unavailable), 1));
    }
    let said = |endpoint: Endpoint| {
        let answer = Response::Discovery {
            discovery: Discovery::Legacy,
        };
        crate::discover(&Central::at(endpoint, Some(answer)), "synthetic".into())
    };
    assert!(matches!(said(Endpoint::live()), Ok(Discovery::Legacy)));
    assert_eq!(said(Endpoint::staging()).err(), Some(Error::Rejected));
}

/// Central is asked for no token for a name of the other deployment, by any of
/// the three ways, so none can be handed there.
#[test]
fn no_gateway_token_is_asked_for_across_deployments() {
    for own in Deployment::ALL {
        let session = restored(own.into());
        let sends = |gateway: &str| {
            let central = Central::at(own, None);
            let name = || gateway.to_owned();
            let _ = session.gateway_token(&central, name(), GatewayPurpose::Admit);
            let _ = session.gateway_act_token(&central, name(), GatewayAct::Watch, [7; 16]);
            let _ =
                session.gateway_order_token(&central, name(), GatewayOrder::BlockCard { card: 7 });
            central.sent.get()
        };
        let foreign = other(own);
        for name in [foreign.gateway(), foreign.central(), foreign.play()] {
            assert_eq!(sends(name), 0, "{name}");
        }
        assert_eq!(sends(own.gateway()), 3);
        assert_eq!(sends("https://somebody.example"), 3);
    }
    let staging = restored(Endpoint::staging());
    let live = Central::at(Deployment::Live, None);
    let gateway = Deployment::Live.gateway().to_owned();
    assert!(
        staging
            .gateway_token(&live, gateway, GatewayPurpose::Admit)
            .is_err()
    );
    assert_eq!(live.sent.get(), 0, "a session keeps to its own Central");
}

/// A Tower credential comes with its destination. One that names the other
/// deployment's Tower is thrown away, and staging takes its own alone.
#[test]
fn a_tower_credential_goes_to_no_other_deployment_s_tower() {
    let goes = |own: Deployment, origin: &str| {
        let grant = Grant {
            origin: origin.into(),
            token: Token::generate().unwrap(),
            expires_at: 1,
        };
        let central = Central::at(own, Some(Response::TowerToken { grant }));
        restored(own.into()).tower_token(&central).is_ok()
    };
    for own in Deployment::ALL {
        assert!(goes(own, own.tower()));
        assert!(!goes(own, other(own).tower()));
        assert!(!goes(own, "http://127.0.0.1:9000"));
    }
    assert!(goes(Deployment::Live, "https://tower.example.invalid"));
    assert!(!goes(Deployment::Staging, "https://tower.example.invalid"));
    for asks in [
        |central: &Central, origin: &str| {
            crate::tower_identity(central, &Token::generate().unwrap(), origin).is_ok()
        },
        |central: &Central, origin: &str| {
            crate::page::tower_socket(central, &Token::generate().unwrap(), origin).is_ok()
        },
    ] {
        let central = Central::at(Deployment::Staging, None);
        assert!(!asks(&central, Deployment::Live.tower()));
        assert!(!asks(&central, LEGACY_ORIGIN));
        assert_eq!(central.sent.get(), 0);
        assert!(!asks(&central, Deployment::Staging.tower()));
        assert_eq!(central.sent.get(), 1);
    }
}
