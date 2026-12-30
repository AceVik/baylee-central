//! What breaks off, takes long or stays broken.

use super::{done, down, installed, played, refused, release, whole};
use crate::release::{Fault, Release, sql};
use crate::world::{
    TRUSTED, World, by_hand, dumps, gateway_links, give, hook_said, offer, process, remembered,
    run as call, running, settings, unheard, update,
};
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Until it is so, for half a minute.
fn wait_for(what: &str, is: impl Fn() -> bool) {
    for _ in 0..1200 {
        if is() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("never: {what}");
}

/// The updater dies in the middle of the migration, which runs on in a unit of
/// its own.
pub fn killed(world: &World) {
    const STEP: &str = "baylee-central-step.service";
    let old = release('1', 1);
    installed(world, &old);
    let new = Release {
        slow: 8,
        ..release('2', 3)
    };
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    let start = ["start", "--no-block", "baylee-central-update.service"];
    call("systemctl", &start).unwrap();
    let sleeps = || {
        sql("SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep'")
            .is_ok_and(|sleeping| sleeping == "1")
    };
    wait_for("the migration", sleeps);
    let kill = ["kill", "-s", "KILL", "baylee-central-update.service"];
    call("systemctl", &kill).unwrap();
    wait_for("the end of the updater", || {
        call("systemctl", &["is-active", "baylee-central-update"]).is_err()
    });
    assert_eq!(call("systemctl", &["is-active", STEP]).unwrap(), "active");
    assert_eq!(running(), "");
    // Somebody works with the same login meanwhile, and goes on.
    let mut person = Command::new("psql")
        .env("PGAPPNAME", "baylee-central")
        .args(["-X", "-q", "-A", "-t", "-w", "-U", "central_migrator"])
        .args(["-d", "baylee_central", "-f", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the person's session", || {
        sql("SELECT count(*) FROM pg_stat_activity
              WHERE application_name = 'baylee-central' AND pid <> pg_backend_pid()")
        .is_ok_and(|there| there == "1")
    });
    done(update());
    let mut asks = person.stdin.take().unwrap();
    asks.write_all(b"SELECT 'still here';\n").unwrap();
    drop(asks);
    let said = person.wait_with_output().unwrap().stdout;
    assert_eq!(String::from_utf8_lossy(&said).trim(), "still here");
    whole(&new);
    // The migration that was left behind did not go through beside the other.
    let through = format!(
        "SELECT count(*) FROM central_identity.migrated WHERE what = '{}'",
        new.commit
    );
    assert_eq!(sql(&through).unwrap(), "1");
    assert_eq!(played(), 2);
    assert_eq!(world.told(), Vec::<String>::new());
}

/// The machine went down in the middle and brought the old Central up again,
/// and people play on it.
pub fn reboot(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    sql("INSERT INTO central_identity.ranked_matches VALUES ('playing')").unwrap();
    // Its package is unpacked while it waits.
    done(update());
    let cut_off = |phase: &str| {
        remembered(|state| {
            state["under"] = serde_json::json!({
                "tag": new.tag, "commit": new.commit, "phase": phase, "why": "a play",
            });
        });
    };
    let still = |phase: &str| {
        whole(&old);
        assert_eq!(process(), was, "{phase}: Central was stopped");
    };
    for phase in ["changing", "back"] {
        cut_off(phase);
        done(update());
        still(phase);
    }
    // Here nothing was changed yet, so nothing has to be stopped at all.
    cut_off("dumping");
    refused(update(), "cut off before anything changed");
    still("dumping");
    assert_eq!(world.told(), ["Central v0.0.2 was not installed"]);
    cut_off("changing");
    sql("UPDATE central_identity.ranked_matches SET state = 'finished'").unwrap();
    done(update());
    whole(&new);
    assert_eq!(played(), 2);
}

/// Longer than the half minute after which one that died is given up.
pub fn late(world: &World) {
    let old = release('1', 1);
    let new = Release {
        late: 40,
        ..release('2', 2)
    };
    installed(world, &old);
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    done(update());
    whole(&new);
    assert_eq!(world.told(), Vec::<String>::new());
}

/// Two releases fail one after the other. What is dumped before the second has
/// the tables of the first.
pub fn twice(world: &World) {
    let (old, new) = down(world);
    let good = dumps().pop().unwrap();
    let third = Release {
        fault: Fault::Start,
        ..release('3', 4)
    };
    world.publish(&third, &[&new, &old], None, TRUSTED);
    offer(&[&new, &third]);
    refused(update(), "Central: connecting");
    let bad = dumps().pop().unwrap();
    assert_ne!(good, bad);
    assert!(good.contains(&old.commit), "{good}");
    assert!(bad.contains(&new.commit), "{bad}");
    refused(by_hand(&["restore", &bad]), "not a dump of the release");
    assert_eq!(running(), "");
    done(by_hand(&["restore", &good]));
    whole(&old);
}

pub fn installer(world: &World) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::Installer,
        ..release('2', 2)
    };
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    refused(update(), "the new installer");
    whole(&old);
    assert_eq!(process(), was);
}

pub fn told(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    // Not even the settings are understood, and still somebody hears of it.
    settings("AUTO_UPDATES=on");
    for run in 1..=5 {
        refused(update(), "is no setting");
        let mails = world.told();
        assert_eq!(mails.len(), usize::from(run == 3), "run {run}: {mails:?}");
        assert!(mails.iter().all(|mail| mail.contains("stuck")), "{mails:?}");
    }
    // Where nobody would hear of a failure, only a person installs.
    unheard("");
    refused(update(), "MAIL_TO is not set");
    whole(&old);
    assert_eq!(process(), was);
    done(by_hand(&["install", &new.tag]));
    whole(&new);
    // It works again: the next trouble is a new one.
    settings("");
    done(update());
    assert!(!std::path::Path::new("/var/lib/baylee-central-deploy/trouble.json").exists());
}

pub fn ownership(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    let still = |case: &str| {
        whole(&old);
        assert_eq!(process(), was, "{case}: Central was stopped");
    };
    for folder in [
        "/opt/baylee-central",
        "/opt/baylee-central/bin",
        "/opt/baylee-central/state",
        "/opt/baylee-central/staged",
        "/opt/baylee-central/packages",
        "/opt/baylee-app",
        "/opt/baylee-app/bin",
        "/opt/baylee-app/site",
    ] {
        give(folder, "deploy");
        refused(update(), &format!("{folder} is not root's alone"));
        give(folder, "root");
        still(folder);
    }
    // Root would follow a link, wherever it leads.
    let (bin, aside) = ("/opt/baylee-app/bin", "/opt/baylee-app/aside");
    std::fs::rename(bin, aside).unwrap();
    symlink(aside, bin).unwrap();
    refused(update(), &format!("{bin} is a link"));
    std::fs::remove_file(bin).unwrap();
    std::fs::rename(aside, bin).unwrap();
    still("a link");
    // One file among root's.
    let page = "/opt/baylee-app/site/commit.txt";
    give(page, "deploy");
    refused(update(), "is no plain file of root's alone");
    give(page, "root");
    still("a page");
    done(update());
    whole(&new);
}

/// Each of these failures belongs to the copy alone. Even a reboot must
/// leave the old process and its recovery point alone.
pub fn trial(world: &World, fault: Fault) {
    let old = release('1', 1);
    installed(world, &old);
    let was = process();
    let kept = dumps();
    let rows = played();
    let new = Release {
        fault,
        ..release('2', 2)
    };
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    let root = std::path::Path::new("/var/lib/baylee-central-deploy");
    if fault == Fault::Interrupted {
        call(
            "systemctl",
            &["start", "--no-block", "baylee-central-update.service"],
        )
        .unwrap();
        wait_for("the private cluster", || {
            root.join("rehearsal/name").exists()
        });
        assert_eq!(process(), was);
        call(
            "systemctl",
            &["kill", "-s", "KILL", "baylee-central-update.service"],
        )
        .unwrap();
        wait_for("the updater to die", || {
            call("systemctl", &["is-active", "baylee-central-update"]).is_err()
        });
    }
    let failure = if fault == Fault::NoRoom {
        let df = "/usr/local/bin/df";
        std::fs::copy(std::env::current_exe().unwrap(), df).unwrap();
        let result = update();
        std::fs::remove_file(df).unwrap();
        refused(result, "no room for rehearsal");
        None
    } else {
        Some(update())
    };
    if let Some(result) = failure {
        refused(result, "failed its rehearsal");
    }
    assert_eq!(world.told(), ["Central v0.0.2 failed its rehearsal"]);
    assert!(!root.join("rehearsal").exists());
    assert!(!root.join("rehearsal.dump").exists());
    done(update());
    assert_eq!(world.told(), Vec::<String>::new());
    assert_eq!(process(), was);
    assert_eq!(dumps(), kept);
    assert_eq!(
        sql("SELECT count(*) FROM public.seaql_migrations").unwrap(),
        "1"
    );
    assert_eq!(played(), rows);
    assert_eq!(
        sql("SELECT count(*) FROM central_identity.ranked_pause").unwrap(),
        "0"
    );
    whole(&old);
    // The gateway that waits for this release hears what became of it.
    let baylee = gateway_links(&new);
    unheard("");
    let (answer, said) = hook_said("prepare", &baylee);
    assert_eq!(answer, 75);
    assert!(said.contains("the update to v0.0.2 failed"), "{said}");
}

/// The dump before the migration is cut short, and the program that made it
/// does not know. Nothing is migrated on it.
pub fn unreadable(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let (kept, rows) = (dumps(), played());
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    let stand_in = "/usr/local/bin/pg_dump";
    std::fs::copy(std::env::current_exe().unwrap(), stand_in).unwrap();
    let went = update();
    std::fs::remove_file(stand_in).unwrap();
    refused(went, "the dump does not read");
    whole(&old);
    assert_eq!(dumps(), kept);
    assert_eq!(world.told(), ["Central v0.0.2 was not installed"]);
    done(by_hand(&["retry"]));
    done(update());
    whole(&new);
    assert_eq!(played(), rows);
}
