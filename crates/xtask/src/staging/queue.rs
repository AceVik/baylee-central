//! The running push holds a turn through installation and the trial. A
//! newer ticket replaces any waiting push. Closing ssh releases the turn.
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Child, ChildStdin, Stdio};

use super::remote::Host;
use crate::fail::{Fail, OrFail, Result};

pub(super) struct Turn {
    input: Option<ChildStdin>,
    holder: Child,
}

impl Turn {
    pub fn take(host: &Host, dir: &str) -> Result<Self> {
        let failure = "the builder's lock could not be taken";
        let mut holder = host
            .command(&["flock", &format!("{dir}/queue.lock"), "cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .or_fail(failure)?;
        let mut turn = Self {
            input: holder.stdin.take(),
            holder,
        };
        turn.input
            .as_mut()
            .or_fail(failure)?
            .write_all(b"mine\n")
            .or_fail(failure)?;
        let mut reply = String::new();
        BufReader::new(turn.holder.stdout.take().or_fail(failure)?)
            .read_line(&mut reply)
            .or_fail(failure)?;
        if reply != "mine\n" {
            return Err(Fail::new(failure));
        }
        Ok(turn)
    }

    pub fn push(host: &Host, dir: &str, head: &str) -> Result<Option<Self>> {
        let wanted = format!("{dir}/wanted");
        let ticket = format!("{} {head}", crate::random::hex(8)?);
        host.note(&wanted, &ticket)?;
        let turn = Self::take(host, dir)?;
        if host.need(&["cat", &wanted], "cannot read the queue")? == ticket {
            Ok(Some(turn))
        } else {
            eprintln!("staging: a newer push replaced this one");
            Ok(None)
        }
    }

    pub fn held(&mut self) -> Result<()> {
        let failure = "lost the builder's lock";
        if self.holder.try_wait().or_fail(failure)?.is_some() {
            return Err(Fail::new(failure));
        }
        Ok(())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.holder.wait();
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn the_latest_waiter_gets_the_next_turn() {
    use std::time::{Duration, Instant};
    let temp = crate::owned::OwnedDir::new("central-queue-").unwrap();
    let dir = temp.path().to_str().unwrap();
    let host = Host::here();
    let first = Turn::push(&host, dir, "one").unwrap().unwrap();
    std::thread::scope(|scope| {
        let wait_for = |name| {
            let at = Instant::now();
            while !std::fs::read_to_string(temp.path().join("wanted"))
                .unwrap()
                .ends_with(name)
            {
                assert!(at.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        let second = scope.spawn(|| Turn::push(&host, dir, "two").unwrap().is_some());
        wait_for("two");
        let third = scope.spawn(|| Turn::push(&host, dir, "three").unwrap().is_some());
        wait_for("three");
        drop(first);
        assert!(!second.join().unwrap());
        assert!(third.join().unwrap());
    });
}
