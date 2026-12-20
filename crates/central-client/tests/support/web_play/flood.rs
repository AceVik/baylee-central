//! One player's account against everyone's sign-in at gateways: the capability in a
//! desktop token, sent bare, is no gateway's credential. Asked with it as fast as one
//! address can, the gateway's requests hold up nobody. Measured at the service's
//! boundary, all in one second, and through the real listener with connections side by
//! side, while the official gateway goes on with its own requests.
use super::{
    super::browser::Browser, Fixture, OFFICIAL, OLD, Token, approve, copy, end, password, redeem,
    refresh,
};
use central_api::{
    Error,
    wire::{Request, Response},
};
use central_client::Transport;
use central_identity::{IdentityService, Place, Presented};
use std::{
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
    task::Poll,
    time::Duration,
};

/// Sessions of one account an answer vouched for within the half hour.
const HELD: usize = 4;
/// Where the account's requests come from, and where the official gateway's do.
const CROWD: &str = "203.0.113.77";
const GATEWAY: &str = "192.0.2.1";
/// A second and a little: no window of one measurement reaches into the next.
const APART: Duration = Duration::from_millis(1_100);

type Asked<'a> = Pin<Box<dyn Future<Output = Result<Response, Error>> + 'a>>;

/// Every request at once, each begun in the order given, so that the limiter sees them in
/// that order and in one second.
async fn in_order(asked: Vec<Asked<'_>>) -> Vec<Result<Response, Error>> {
    let mut asked: Vec<_> = asked.into_iter().map(|request| (request, None)).collect();
    std::future::poll_fn(|context| {
        let mut waiting = false;
        for (request, answer) in &mut asked {
            if answer.is_none() {
                match request.as_mut().poll(context) {
                    Poll::Ready(ready) => *answer = Some(ready),
                    Poll::Pending => waiting = true,
                }
            }
        }
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    asked
        .into_iter()
        .map(|(_, answer)| answer.unwrap())
        .collect()
}

fn bare<'a>(
    service: &'a IdentityService,
    request: &Request,
    bearer: &Token,
    from: Place,
) -> Asked<'a> {
    let request = central_api::decode(&central_api::encode(request).unwrap()).unwrap();
    let presented = Presented::Credential(copy(bearer));
    Box::pin(async move {
        service
            .handle_from(request, Some(&presented), Some(from))
            .await
    })
}

/// What a flood did: how many requests it sent, how many of them met a used-up budget,
/// and the same of the official gateway beside it.
#[derive(Debug)]
struct Measured {
    asked: u32,
    busy: u32,
    official: u32,
    held_up: u32,
}

/// `each` of the account's sessions asks `request` `count` times, then the official
/// gateway once, all in one second at the service's boundary.
fn at_the_boundary(
    fixture: &Fixture<'_>,
    held: &[Token],
    count: usize,
    request: &Request,
    theirs: &Request,
) -> Measured {
    let service = &fixture.http.identity;
    let crowd = Place::V4([203, 0, 113, 77]);
    std::thread::sleep(APART);
    let mut answers = fixture.runtime.block_on(async {
        let mut asked = Vec::new();
        for capability in held {
            for _ in 0..count {
                asked.push(bare(service, request, capability, crowd));
            }
        }
        asked.push(bare(
            service,
            theirs,
            fixture.bridge,
            Place::V4([192, 0, 2, 1]),
        ));
        in_order(asked).await
    });
    let official = answers.pop().unwrap();
    let busy = |answer: &Result<Response, Error>| matches!(answer, Err(Error::Busy));
    Measured {
        asked: u32::try_from(answers.len()).unwrap(),
        busy: u32::try_from(answers.iter().filter(|answer| busy(answer)).count()).unwrap(),
        official: 1,
        held_up: u32::from(busy(&official)),
    }
}

/// The same through the socket: a connection for each session, side by side from one
/// address for two and a half seconds, while the official gateway asks from its own.
fn through_the_listener(
    fixture: &Fixture<'_>,
    held: &[Token],
    request: &Request,
    theirs: &Request,
) -> Measured {
    let http = fixture.http;
    let (over, asked, busy) = (AtomicBool::new(false), AtomicU32::new(0), AtomicU32::new(0));
    std::thread::sleep(APART);
    let (official, held_up) = std::thread::scope(|scope| {
        for capability in held {
            scope.spawn(|| {
                while !over.load(Ordering::Acquire) {
                    let answer = http.at_once(request, capability, CROWD);
                    asked.fetch_add(1, Ordering::AcqRel);
                    if matches!(answer, Err(Error::Busy)) {
                        busy.fetch_add(1, Ordering::AcqRel);
                    }
                }
            });
        }
        // The flood is under way before the gateway is looked at.
        std::thread::sleep(Duration::from_millis(500));
        let mut held_up = 0;
        for _ in 0..20 {
            if matches!(
                http.at_once(theirs, fixture.bridge, GATEWAY),
                Err(Error::Busy)
            ) {
                held_up += 1;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        over.store(true, Ordering::Release);
        (20, held_up)
    });
    Measured {
        asked: asked.into_inner(),
        busy: busy.into_inner(),
        official,
        held_up,
    }
}

/// A play session at the official gateway, then the flood on each of its three requests.
pub(super) fn one_account_holds_up_no_gateway(fixture: &Fixture<'_>) {
    let Fixture {
        http,
        browser,
        bridge,
        store,
        runtime,
        ..
    } = fixture;
    let page = &Browser {
        address: browser.address,
        client: "198.51.100.96",
    };
    let identity = runtime
        .block_on(store.discover("play-web"))
        .unwrap()
        .unwrap();
    let context = password::context(http, identity);
    let cookie = password::browser_sign_in(page, identity, context, OLD);
    let Response::WebPlayApproved { code, .. } =
        page.answer(&approve(OFFICIAL), Some(&cookie)).unwrap()
    else {
        panic!("a code");
    };
    let Response::WebPlaySession { token, .. } = http
        .exchange(&redeem(&code), Some((*bridge).into()))
        .unwrap()
    else {
        panic!("a play session");
    };
    let sid = http.gateway_claims(&token, OFFICIAL).sid;
    let held: Vec<Token> = (0..HELD)
        .map(|_| {
            let (signed, _) = password::sign_in(http, identity, OLD);
            let Ok(Presented::Session(capability)) = http.identity.present(&signed.bearer(), None)
            else {
                panic!("a session's capability");
            };
            capability
        })
        .collect();
    let nobody = "ab".repeat(16);
    for (what, count, request, theirs) in [
        ("refresh", 64, refresh(&nobody), refresh(&sid)),
        ("end", 16, end(&nobody), end(&nobody)),
        (
            "redeem",
            16,
            redeem(&Token::generate().unwrap()),
            redeem(&Token::generate().unwrap()),
        ),
    ] {
        let boundary = at_the_boundary(fixture, &held, count, &request, &theirs);
        println!("flood of {what} at the boundary: {boundary:?}");
        let listener = through_the_listener(fixture, &held, &request, &theirs);
        println!("flood of {what} through the listener: {listener:?}");
        for measured in [&boundary, &listener] {
            assert_eq!(
                measured.held_up, 0,
                "{what}: of the official gateway's {}",
                measured.official
            );
            assert!(measured.asked >= 64, "a flood: {measured:?}");
        }
        // Turned away, and not for want of a budget: nothing was drawn on. (Through the
        // socket the listener's own caps may refuse as well, on a slow machine.)
        assert_eq!(boundary.busy, 0, "{what}");
    }
}
