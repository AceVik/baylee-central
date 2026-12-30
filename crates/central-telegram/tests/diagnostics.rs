//! Isolated process because the log facade's logger is global.
#![forbid(unsafe_code)]
use central_telegram::{Client, Error, Token};
use std::sync::Mutex;

struct Capture(Mutex<Vec<String>>);
impl log::Log for Capture {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &log::Record<'_>) {
        self.0.lock().unwrap().push(record.args().to_string());
    }
    fn flush(&self) {}
}
static LOG: Capture = Capture(Mutex::new(Vec::new()));

#[test]
fn logging_prevents_even_building_the_sensitive_path() {
    log::set_logger(&LOG).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let secret = format!("12345:{}", "synthetic".repeat(4));
    let client = Client::new(Token::new(secret.clone()).unwrap());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| client.send(42, "test")));
    assert!(matches!(result, Ok(Err(Error::Unavailable))));
    assert!(
        LOG.0
            .lock()
            .unwrap()
            .iter()
            .all(|line| !line.contains(&secret))
    );
}
