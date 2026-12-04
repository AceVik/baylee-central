//! Who else asks Central while players play: the official gateway beside
//! it, with the bridge credential (the key set, its revocations, the
//! challenges' inventory), and visitors of the
//! website and of the client's start screen, without a session (the public
//! figures, the gateway directory, the ladders, the tasks, public profiles,
//! names that are no account and passwords that are wrong).

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use central_api::{
    Token, challenges as challenge_api,
    ranked::{self as ranked_api, Format, League, Track},
    wire::{Discovery, Request},
};
use central_client::Transport;
use central_crypto::{Context, opaque::Login};

use crate::http::Native;
use crate::player::Table;

fn unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0))
}

/// The official gateway's polling until `done`: what its timers ask.
pub fn official(table: &Table, bridge: &Token, done: &AtomicBool) {
    let gateway = Native::new(table.native, crate::http::place(20_000), &table.tally);
    let mut after = 0_u64;
    while !done.load(Ordering::Acquire) {
        let _ = gateway.get("/.well-known/jwks.json");
        if let Ok(central_api::wire::Response::GatewayRevocations { last, .. }) =
            gateway.exchange(&Request::GatewayRevocations { after }, Some(bridge.into()))
        {
            after = last;
        }
        let now = unix();
        let _ = gateway.exchange(
            &Request::ChallengeHost {
                request: challenge_api::HostRequest::Inventory {
                    from: now,
                    until: now + 86_400,
                },
            },
            Some(bridge.into()),
        );
        thread::sleep(Duration::from_millis(500));
    }
}

/// Visitor `index` until `done`: the pages and the start screen.
pub fn visitor(table: &Table, index: usize, done: &AtomicBool) {
    let mut round = 0_usize;
    while !done.load(Ordering::Acquire) {
        // Each round is another person, from another address, as the
        // service's budget for one address (600 a minute) expects.
        let place = crate::http::place(10_000 + index * 1_000 + round % 1_000);
        let visitor = Native::new(table.native, place, &table.tally);
        let _ = visitor.get("/health/live");
        let _ = central_client::public_figures(&visitor, None);
        let _ = central_client::public_population(&visitor);
        let _ = visitor.exchange(&Request::PublicFunding {}, None);
        let _ = central_client::gateway_directory(&visitor, None);
        let _ = central_client::central_terms(&visitor);
        let _ =
            central_client::ranked::read(&visitor, ranked_api::Request::Seasons { before: None });
        for format in [Format::Standard, Format::Highlander, Format::Commander] {
            let _ = central_client::ranked::read(
                &visitor,
                ranked_api::Request::Board {
                    season: None,
                    format,
                    track: Track::Player,
                    league: [League::Gold, League::Silver, League::Bronze][round % 3],
                    division: None,
                    after: None,
                    players: ranked_api::ai::BoardPlayers::Everyone,
                },
            );
        }
        let _ = central_client::challenges::read(
            &visitor,
            challenge_api::Request::Catalogue { before: None },
        );
        let tags = table.tags.lock().map_or_else(|_| Vec::new(), |t| t.clone());
        if let Some(Some(tag)) = tags.get(round % tags.len().max(1)) {
            let handle =
                central_api::profile::handle(&format!("Trainer{}", round % tags.len()), *tag);
            let _ = visitor.exchange(&Request::PublicProfile { handle }, None);
        }
        // A name that is no account, and a known one with a wrong password,
        // as the start screen meets them.
        let _ = central_client::discover(&visitor, format!("{}-nobody{round}", table.prefix));
        if round.is_multiple_of(3)
            && let Ok(Discovery::Central { identity }) = central_client::discover(
                &visitor,
                format!("{}-p{}", table.prefix, round % table.players),
            )
            && let Ok(context) = Context::new(
                visitor.endpoint().issuer(),
                identity.account,
                identity.epoch,
            )
            && let Ok((_, message)) = Login::start("not the password".into(), context)
        {
            let _ = visitor.exchange(&Request::LoginStart { identity, message }, None);
        }
        round += 1;
        // A person reads what the page shows before the next one comes.
        thread::sleep(Duration::from_millis(1_000));
    }
}
