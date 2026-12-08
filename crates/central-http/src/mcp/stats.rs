use super::{Audience, tools::Tool};
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const MICROS: [u64; 8] = [50, 100, 250, 1_000, 5_000, 25_000, 100_000, 1_000_000];

#[derive(Default, Serialize)]
struct Outcomes {
    success: u64,
    denied: u64,
    invalid: u64,
    busy: u64,
    unavailable: u64,
}
#[derive(Clone, Copy)]
pub(super) enum Outcome {
    Success,
    Denied,
    Invalid,
    Busy,
    Unavailable,
}
#[derive(Default, Serialize)]
struct Counts {
    requests: u64,
    input_bytes: u64,
    output_bytes: u64,
    outcomes: Outcomes,
    latency_us_buckets: [u64; 9],
    tool_calls: [u64; 7],
}
#[derive(Default)]
pub(super) struct Stats(Mutex<[Counts; 3]>, Handoffs);

#[derive(Default, Serialize)]
struct Handoffs {
    requests: AtomicU64,
    tickets_issued: AtomicU64,
    sockets_opened: AtomicU64,
    authorization_ended: AtomicU64,
}

#[derive(Clone, Copy)]
pub(crate) enum HandoffEvent {
    Request,
    Issued,
    Opened,
    AuthorizationEnded,
}

impl Stats {
    pub(super) fn handoff(&self, event: HandoffEvent) {
        let counter = match event {
            HandoffEvent::Request => &self.1.requests,
            HandoffEvent::Issued => &self.1.tickets_issued,
            HandoffEvent::Opened => &self.1.sockets_opened,
            HandoffEvent::AuthorizationEnded => &self.1.authorization_ended,
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }
    pub(super) fn observe<R>(
        &self,
        audience: &Audience<R>,
        outcome: Outcome,
        tool: Option<Tool>,
        elapsed: Duration,
        input: usize,
        output: usize,
    ) {
        let mut both = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let counts = match audience {
            Audience::Public(_) => &mut both[0],
            Audience::Operator(_) => &mut both[1],
            Audience::Account(_) => &mut both[2],
        };
        counts.requests += 1;
        counts.input_bytes += input as u64;
        counts.output_bytes += output as u64;
        let counter = match outcome {
            Outcome::Success => &mut counts.outcomes.success,
            Outcome::Denied => &mut counts.outcomes.denied,
            Outcome::Invalid => &mut counts.outcomes.invalid,
            Outcome::Busy => &mut counts.outcomes.busy,
            Outcome::Unavailable => &mut counts.outcomes.unavailable,
        };
        *counter += 1;
        if let Some(tool) = tool {
            counts.tool_calls[tool as usize] += 1;
        }
        let bucket = MICROS.partition_point(|&limit| u128::from(limit) < elapsed.as_micros());
        counts.latency_us_buckets[bucket] += 1;
    }
    pub(super) fn snapshot(&self) -> Value {
        let both = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let names: Vec<_> = Tool::PUBLIC
            .iter()
            .chain([&Tool::Stats, &Tool::Account])
            .map(|tool| tool.name())
            .collect();
        json!({"public":both[0],"operator":both[1],"account":both[2],"latency_us_upper_bounds":MICROS,"tool_order":names,"model_handoffs":self.1})
    }
}
