use super::tools::Tool;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Mutex;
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
    tool_calls: [u64; 6],
}
#[derive(Default)]
pub(super) struct Stats(Mutex<[Counts; 2]>);
impl Stats {
    pub(super) fn observe(
        &self,
        operator: bool,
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
        let counts = &mut both[usize::from(operator)];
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
        let names: Vec<_> = Tool::allowed(false)
            .iter()
            .chain(Tool::allowed(true))
            .map(|tool| tool.name())
            .collect();
        json!({"public":both[0],"operator":both[1],"latency_us_upper_bounds":MICROS,"tool_order":names})
    }
}
