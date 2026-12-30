//! `central-load`: synthetic players, the official gateway and visitors
//! against a running `central-service` in its deployed mode
//! (`--accounts-stdin`), on loopback, as Caddy hands their requests on.
//! `cargo xtask pgo` trains the service's profile with it and measures the
//! profiled build against a plain release build with it (`docs/operations/release.md`
//! §"Profile-guided builds (pgo)").
//!
//! The plan arrives as one JSON document on standard input, since it holds
//! the bridge credential:
//!
//! ```json
//! {"native":"127.0.0.1:28790","browser":"127.0.0.1:28791","bridge":[32 bytes],
//!  "prefix":"pgo-1a2b","players":16,"rounds":6,"pause_ms":500,"visitors":2}
//! ```
//!
//! Every name, password, message and deck is made up here; the addresses
//! the proxy would append are from the benchmarking range 198.18.0.0/15.
//! Standard output gets one JSON line per request kind (answered, refused by
//! kind, median and 90th percentile time) and a last line with the totals.
//! The status is 1 when a player could not finish its evening: the service
//! then did not do what the training says it did.
#![forbid(unsafe_code)]

mod http;
mod others;
mod player;
mod socket;
mod tally;

use std::io::Read;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use central_api::Token;
use serde::Deserialize;

use crate::player::Table;
use crate::tally::Tally;

/// The plan on standard input.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    native: SocketAddr,
    browser: SocketAddr,
    bridge: Token,
    /// Every account's name starts with it: one run's accounts are its own.
    prefix: String,
    players: usize,
    rounds: usize,
    pause_ms: u64,
    visitors: usize,
}

/// The most players: each is a place of its own and four threads at most.
const MOST_PLAYERS: usize = 200;
/// The most visitors: each takes a thousand addresses of its own below the
/// official gateway's (`others.rs`).
const MOST_VISITORS: usize = 8;

fn read_plan() -> Result<Plan, String> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .lock()
        .take(64 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|_| "the plan could not be read".to_owned())?;
    let plan: Plan =
        serde_json::from_slice(&bytes).map_err(|_| "the plan is not one".to_owned())?;
    let prefix_ok = (3..=20).contains(&plan.prefix.len())
        && plan
            .prefix
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !prefix_ok
        || !(2..=MOST_PLAYERS).contains(&plan.players)
        || plan.visitors > MOST_VISITORS
        || plan.rounds == 0
        || !plan.native.ip().is_loopback()
        || !plan.browser.ip().is_loopback()
    {
        return Err("the plan is out of its bounds".into());
    }
    Ok(plan)
}

fn main() -> ExitCode {
    let plan = match read_plan() {
        Ok(plan) => plan,
        Err(why) => {
            eprintln!("central-load: {why}");
            return ExitCode::FAILURE;
        }
    };
    let table = Arc::new(Table {
        native: plan.native,
        browser: plan.browser,
        prefix: plan.prefix,
        players: plan.players,
        rounds: plan.rounds,
        pause: Duration::from_millis(plan.pause_ms),
        tally: Arc::new(Tally::default()),
        tags: Mutex::new(vec![None; plan.players]),
        barrier: Barrier::new(plan.players),
    });
    let started = Instant::now();
    let done = Arc::new(AtomicBool::new(false));
    let bridge = Arc::new(plan.bridge);
    let mut others = Vec::new();
    {
        let (table, done, bridge) = (Arc::clone(&table), Arc::clone(&done), Arc::clone(&bridge));
        others.push(thread::spawn(move || {
            others::official(&table, &bridge, &done);
        }));
    }
    for index in 0..plan.visitors {
        let (table, done) = (Arc::clone(&table), Arc::clone(&done));
        others.push(thread::spawn(move || others::visitor(&table, index, &done)));
    }
    let players: Vec<_> = (0..plan.players)
        .map(|index| {
            let table = Arc::clone(&table);
            thread::spawn(move || player::run(index, &table))
        })
        .collect();
    let mut failures = Vec::new();
    for (index, handle) in players.into_iter().enumerate() {
        match handle.join() {
            Ok(Ok(())) => {}
            Ok(Err(step)) => failures.push(format!("player {index}: {step}")),
            Err(_) => failures.push(format!("player {index}: panicked")),
        }
    }
    done.store(true, Ordering::Release);
    for handle in others {
        let _ = handle.join();
    }
    for line in table.tally.report() {
        println!("{line}");
    }
    let (answered, refused) = table.tally.totals();
    println!(
        "{}",
        serde_json::json!({
            "total": {
                "answered": answered,
                "refused": refused,
                "busy": table.tally.refusals("busy"),
                "unavailable": table.tally.refusals("unavailable"),
                "seconds": started.elapsed().as_secs_f64(),
                "failed_players": failures.len(),
            }
        })
    );
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        for failure in failures {
            eprintln!("central-load: {failure}");
        }
        ExitCode::FAILURE
    }
}
