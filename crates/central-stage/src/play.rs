//! The scenes: one accident each, on a server that is made anew before it.

mod broken;
mod real;

use crate::release::{Fault, Release, sql};
use crate::site;
use crate::world::{
    STRANGER, TRUSTED, World, by_hand, deployed, dumps, gateway, gateway_links, hook as phase_of,
    hook_said, lock, offer, process, remembered, run as call, running, settings, sign,
    site as pages, unheard, update, website, write,
};
use central_package::Names;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// A release that does everything right, named by one digit.
fn release(digit: char, migrations: u32) -> Release {
    Release {
        tag: format!("v0.0.{digit}"),
        commit: digit.to_string().repeat(40),
        migrations,
        fault: Fault::None,
        slow: 0,
        late: 0,
        real: false,
    }
}

type Scene = (&'static str, &'static str, fn(&World));

// Balance the four independent servers by measured time. The real upgrade
// and the gateway and backup locks take more than two minutes each.
const SCENES: [Scene; 34] = [
    (
        "--d",
        "a staging push can move back until a migration intervenes",
        staging,
    ),
    (
        "--c",
        "a live machine refuses a staging package signed by its own key",
        live,
    ),
    (
        "--b",
        "the real service goes in, back, stands still and is restored",
        real::real,
    ),
    (
        "--a",
        "the first package goes over a Central compiled here",
        first_by_hand,
    ),
    (
        "--d",
        "the first package goes onto an empty server",
        onto_nothing,
    ),
    ("--a", "a newer release is installed by itself", by_itself),
    (
        "--c",
        "a package without the right signature is refused",
        signatures,
    ),
    ("--d", "an older release is refused", older),
    ("--b", "a package for another machine is refused", elsewhere),
    (
        "--a",
        "a release that does not take the configuration changes nothing",
        configuration,
    ),
    ("--d", "a release that does not start is taken back", back),
    (
        "--b",
        "without a way back Central stops, and the dump brings it back",
        restore,
    ),
    (
        "--c",
        "without a way back Central stops, and a newer release brings it back",
        corrected,
    ),
    ("--a", "a migration fails only live", migration),
    ("--a", "operator alerts work while Central is down", alerts),
    ("--b", "a migration fails in the rehearsal", |world| {
        broken::trial(world, Fault::Migration);
    }),
    ("--c", "a rehearsal loses a row", |world| {
        broken::trial(world, Fault::LostRow);
    }),
    (
        "--d",
        "a rehearsal misses a role the server lacks",
        |world| {
            broken::trial(world, Fault::Role);
        },
    ),
    (
        "--d",
        "a dump that does not read is no way back",
        broken::unreadable,
    ),
    (
        "--c",
        "a rehearsal runs out of room before the dump",
        |world| {
            broken::trial(world, Fault::NoRoom);
        },
    ),
    ("--d", "a rehearsal is cut off", |world| {
        broken::trial(world, Fault::Interrupted);
    }),
    (
        "--d",
        "a website that does not start is taken back alone",
        web_alone,
    ),
    (
        "--a",
        "a gateway deploy and a backup are waited for",
        others,
    ),
    (
        "--b",
        "a ranked match is waited for, and then nobody is paired",
        matches,
    ),
    ("--d", "the switch turns it off", switch),
    ("--c", "the gateway's hook asks and never installs", hook),
    (
        "--a",
        "a run that is killed is ended by the next one",
        broken::killed,
    ),
    (
        "--b",
        "a match that began after a reboot is not cut off",
        broken::reboot,
    ),
    ("--c", "a slow start is waited for", broken::late),
    (
        "--c",
        "a dump belongs to the release whose tables it has",
        broken::twice,
    ),
    (
        "--b",
        "a release whose installer does not run here is refused",
        broken::installer,
    ),
    ("--c", "what stays broken is told once", broken::told),
    (
        "--d",
        "somebody else's folders and links are refused",
        broken::ownership,
    ),
    (
        "--c",
        "a first staging push installs the units together",
        bootstrap,
    ),
];

fn selected(group: &str, name: &str, part: &str) -> bool {
    if part.starts_with("--") {
        part == group
    } else {
        name.contains(part)
    }
}

/// Plays the scenes whose name holds `part`, or one group on a CI server.
pub fn run(installer: &str, ops: &str, part: &str) -> ExitCode {
    site::releases("/stage/github".into());
    let world = World::build(installer, ops, site::mailer());
    let (mut played, mut failed) = (0, 0);
    for (group, name, scene) in SCENES {
        if !selected(group, name, part) {
            continue;
        }
        played += 1;
        let began = Instant::now();
        world.clear();
        let went = catch_unwind(AssertUnwindSafe(|| scene(&world)));
        let took = began.elapsed().as_secs();
        if went.is_ok() {
            println!("ok    {took:>3} s  {name}");
        } else {
            failed += 1;
            println!("FAILS {took:>3} s  {name}");
            for unit in [
                "baylee-central-update",
                "baylee-central",
                "baylee-central-rehearsal",
            ] {
                let args = ["-u", unit, "-n", "25", "--no-pager", "-o", "cat"];
                println!("{}", call("journalctl", &args).unwrap_or_default());
            }
        }
    }
    println!("{played} scenes, {failed} failed");
    if failed == 0 && played > 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// A server that runs `release` from its package.
fn installed(world: &World, release: &Release) {
    world.compiled(release);
    let folder = world.publish(release, &[], None, TRUSTED);
    let folder = folder.display().to_string();
    done(by_hand(&["install", "--from", &folder]));
    assert_eq!(running(), release.commit);
    sql("INSERT INTO central_identity.played VALUES ('installed')").unwrap();
    world.told();
}

/// It went through.
fn done(ended: Result<(), String>) {
    if let Err(why) = ended {
        panic!("{why}");
    }
}

/// It failed for this reason and no other.
fn refused(ended: Result<(), String>, why: &str) {
    let said = ended.err().unwrap_or_default();
    assert!(said.contains(why), "{said:?} is not about {why:?}");
}

/// Everything on the server is this release's.
fn whole(release: &Release) {
    assert_eq!(running(), release.commit, "the service");
    assert_eq!(website(), release.commit, "the website");
    assert_eq!(pages(), release.commit, "its files");
    assert_eq!(deployed(), release.commit, "the record");
}

/// How many rows the players' table has: nothing of it may get lost.
fn played() -> u32 {
    let said = sql("SELECT count(*) FROM central_identity.played").unwrap();
    said.parse().unwrap()
}

fn first_by_hand(world: &World) {
    let old = release('1', 2);
    world.compiled(&old);
    // Nobody but a person makes the step from a compiled Central.
    let same = world.publish(&old, &[], None, TRUSTED);
    let same = same.display().to_string();
    done(by_hand(&["list", "--from", &same]));
    done(by_hand(&["install", "--from", &same]));
    whole(&old);
    let was = process();
    done(by_hand(&["install", "--from", &same]));
    assert_eq!(process(), was, "installed twice");
    assert_eq!(played(), 1);
}

fn onto_nothing(world: &World) {
    let first = release('1', 2);
    let folder = world.publish(&first, &[], None, TRUSTED);
    offer(&[&first]);
    // By itself nothing is installed where nothing is.
    done(update());
    assert_eq!(running(), "");
    let folder = folder.display().to_string();
    done(by_hand(&["install", "--from", &folder]));
    whole(&first);
}

fn quick(digit: char, migrations: u32) -> Release {
    let mut build = release(digit, migrations);
    build.tag = format!("{}+quick.{}", build.tag, build.commit);
    build
}

fn bootstrap(world: &World) {
    use std::fs;
    use std::path::Path;
    let build = Release {
        real: true,
        ..quick('1', 0)
    };
    let path = world.publish(&build, &[], None, TRUSTED);
    settings("DEPLOYMENT=staging");
    let unit = "/etc/systemd/system/baylee-central.service";
    let deployer = "/opt/baylee-central/bin/central-deploy";
    let web = "/etc/baylee-app/web.json";
    for folder in ["/opt/baylee-central", "/opt/baylee-app"] {
        fs::remove_dir_all(folder).unwrap();
    }
    for file in [unit, web, "/etc/systemd/system/baylee-app-web.service"] {
        fs::remove_file(file).unwrap();
    }
    call("systemctl", &["daemon-reload"]).unwrap();
    let push = || {
        call(
            world.installer.to_str().unwrap(),
            &["install", "--from", path.to_str().unwrap()],
        )
    };
    assert!(push().unwrap_err().contains(web));
    assert!(!Path::new(unit).exists() && !Path::new(deployer).exists());
    write(web, "{}", 0o600);
    let refused = push().unwrap_err();
    for file in [
        "/etc/baylee-central/central.json",
        "/etc/baylee-central/migrate.json",
    ] {
        assert!(refused.contains(file));
    }
    for folder in ["/opt/baylee-central", "/opt/baylee-app"] {
        assert!(!Path::new(folder).exists());
    }
    assert!(!Path::new(unit).exists() && !Path::new(deployer).exists());
    World::configure(true);
    push().unwrap();
    assert!(Path::new(deployer).is_file());
    let status = call(deployer, &["status"]).unwrap();
    assert!(
        status.contains(&format!("running: {}", build.commit)),
        "{status}"
    );
    assert_eq!(deployed(), build.commit);
    assert_eq!(website(), build.commit);
    assert_eq!(pages(), build.commit);
    assert!(
        sql("SELECT count(*) FROM public.seaql_migrations")
            .unwrap()
            .parse::<usize>()
            .unwrap()
            > 50
    );
    for name in [
        "baylee-central.service",
        "baylee-app-web.service",
        "central-picture.socket",
    ] {
        call("systemctl", &["is-active", name]).unwrap();
        call("systemctl", &["is-enabled", name]).unwrap();
    }
    assert_eq!(dumps(), Vec::<String>::new());
}

fn staging(world: &World) {
    let first = release('1', 2);
    installed(world, &first);
    settings("DEPLOYMENT=staging");
    let before = dumps();
    sql("INSERT INTO central_identity.ranked_matches VALUES ('playing')").unwrap();
    let push = |build: &Release, contains: &[&Release]| {
        let path = world.publish(build, contains, None, TRUSTED);
        by_hand(&["install", "--from", path.to_str().unwrap()])
    };
    let second = quick('2', 2);
    done(push(&second, &[&first]));
    whole(&second);
    // The same commit can be a release and a quick build.
    let old = quick('1', 2);
    done(push(&old, &[]));
    whole(&old);
    let later = quick('3', 3);
    done(push(&later, &[&old]));
    whole(&later);
    refused(push(&old, &[]), "migration");
    whole(&later);
    assert_eq!(before, dumps());
}

fn live(world: &World) {
    let first = release('1', 2);
    installed(world, &first);
    let candidate = quick('2', 2);
    let path = world.publish(&candidate, &[&first], None, TRUSTED);
    let folder = path.to_str().unwrap();
    let pid = process();
    for verb in ["list", "install"] {
        refused(
            by_hand(&[verb, "--from", folder]),
            "live server refuses a quick build",
        );
    }
    assert_eq!(process(), pid);
    whole(&first);
}

fn by_itself(world: &World) {
    let (old, new) = (release('1', 1), release('2', 3));
    installed(world, &old);
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&old, &new]);
    done(update());
    whole(&new);
    assert_eq!(played(), 2);
    assert_eq!(world.told(), Vec::<String>::new());
    // One dump of this update, for root alone; nothing to do the next time.
    let kept = dumps();
    let last = kept.last().unwrap();
    assert!(last.contains(&old.commit), "{last}");
    let installer = std::fs::read("/opt/baylee-central/before/central-deploy").unwrap();
    assert!(installer == std::fs::read(&world.installer).unwrap());
    let mode = call("stat", &["-c", "%U %a", last]).unwrap();
    assert_eq!(mode, "root 600");
    // A week later nobody goes back to it.
    done(update());
    assert_eq!(dumps(), kept);
    for dump in &kept {
        aged(dump);
    }
    done(update());
    assert_eq!(dumps(), Vec::<String>::new());
    let was = process();
    done(update());
    assert_eq!(process(), was, "installed twice");
}

fn signatures(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    let still = |world: &World, case: &str| {
        whole(&old);
        assert_eq!(process(), was, "{case}: Central was stopped");
        assert!(
            !world
                .told()
                .iter()
                .any(|mail| mail.contains("not installed"))
        );
    };

    let names = Names::of(&new.tag).unwrap();
    // Without a signature it is no package, however new.
    let folder = world.publish(&new, &[&old], None, TRUSTED);
    std::fs::remove_file(folder.join(&names.signature)).unwrap();
    offer(&[&old, &new]);
    done(update());
    still(world, "none");
    let unsigned = folder.display().to_string();
    refused(
        by_hand(&["install", "--from", &unsigned]),
        "folder has not one file",
    );
    still(world, "none, by hand");

    // Somebody else's. A person is told the third time and not again.
    world.publish(&new, &[&old], None, STRANGER);
    offer(&[&old, &new]);
    for run in 1..=5 {
        refused(update(), "no trusted key signed");
        let mails = world.told();
        assert_eq!(mails.len(), usize::from(run == 3), "run {run}: {mails:?}");
    }
    still(world, "a stranger's");

    // A changed manifest, and a changed payload with the manifest as it was.
    let folder = world.publish(&new, &[&old], None, TRUSTED);
    let manifest = std::fs::read_to_string(folder.join(&names.manifest)).unwrap();
    std::fs::write(
        folder.join(&names.manifest),
        manifest.replace("2.31", "2.30"),
    )
    .unwrap();
    refused(update(), "no trusted key signed");
    still(world, "a changed manifest");
    let folder = world.publish(&new, &[&old], None, TRUSTED);
    let mut payload = std::fs::read(folder.join(&names.payload)).unwrap();
    let last = payload.len() - 1;
    payload[last] ^= 1;
    std::fs::write(folder.join(&names.payload), payload).unwrap();
    refused(update(), "the payload is not the one");
    still(world, "a changed payload");
    assert!(
        !std::path::Path::new("/opt/baylee-central/packages")
            .join(&new.commit)
            .exists()
    );

    // And as it should be.
    world.publish(&new, &[&old], None, TRUSTED);
    done(update());
    whole(&new);
}

fn older(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &new);
    let was = process();
    // Published later, a higher number, signed: and still older.
    let old = Release {
        tag: "v9.0.0".into(),
        ..old
    };
    let folder = world.publish(&old, &[], None, TRUSTED);
    offer(&[&new, &old]);
    done(update());
    let folder = folder.display().to_string();
    refused(
        by_hand(&["install", "--from", &folder]),
        "does not hold the installed",
    );
    refused(
        by_hand(&["install", &old.tag]),
        "does not hold the installed",
    );
    whole(&new);
    assert_eq!(process(), was);
}

fn elsewhere(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    let folder = world.publish(&new, &[&old], None, TRUSTED);
    let names = Names::of(&new.tag).unwrap();
    let manifest = std::fs::read_to_string(folder.join(&names.manifest)).unwrap();
    let newer = manifest.replace("\"glibc\": \"2.31\"", "\"glibc\": \"9.99\"");
    assert_ne!(manifest, newer);
    std::fs::write(folder.join(&names.manifest), newer).unwrap();
    sign(&folder, &names, TRUSTED);
    offer(&[&new]);
    refused(update(), "glibc");
    whole(&old);
    assert_eq!(process(), was);
}

fn configuration(world: &World) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::Configuration,
        ..release('2', 2)
    };
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    refused(update(), "does not take the configuration");
    whole(&old);
    assert_eq!(process(), was);
}

fn back(world: &World) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::Start,
        ..release('2', 3)
    };
    installed(world, &old);
    world.publish(&new, &[&old], Some(&old), TRUSTED);
    offer(&[&new]);
    refused(update(), "Central: connecting");
    // The database keeps the new tables; the old release runs on it with its
    // own rights alone, which it asks for itself.
    whole(&old);
    assert_eq!(
        sql("SELECT count(*) FROM public.seaql_migrations").unwrap(),
        "3"
    );
    // The rights were taken by the release that had given them.
    assert_eq!(
        sql("SELECT obj_description('central_identity'::regnamespace)").unwrap(),
        new.commit
    );
    assert_eq!(played(), 2);
    assert_eq!(world.told(), ["Central v0.0.2 was not installed"]);
    // Not again, until a person says so.
    let was = process();
    done(update());
    assert_eq!(process(), was);
    done(by_hand(&["retry"]));
    refused(update(), "Central: connecting");
    whole(&old);
    assert_eq!(world.told().len(), 1);
    // Or a newer one is there.
    let newest = release('3', 3);
    world.publish(&newest, &[&new, &old], None, TRUSTED);
    offer(&[&new, &newest]);
    done(update());
    whole(&newest);
    assert_eq!(played(), 2);
}

/// Makes a dump eight days old.
fn aged(dump: &str) {
    call("touch", &["-d", "8 days ago", dump]).unwrap();
}

/// Central stands still after a release without a way back.
fn down(world: &World) -> (Release, Release) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::Start,
        ..release('2', 3)
    };
    installed(world, &old);
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    refused(update(), "Central: connecting");
    assert_eq!(running(), "");
    let state = call("systemctl", &["is-active", "baylee-central"]).unwrap_err();
    assert!(
        state.contains("inactive") || state.contains("failed"),
        "{state}"
    );
    assert_eq!(deployed(), old.commit);
    assert_eq!(website(), old.commit);
    assert_eq!(world.told(), ["Central stands still"]);
    (old, new)
}

fn restore(world: &World) {
    let (old, _) = down(world);
    // However long nobody comes, this one stays.
    let dump = dumps().pop().unwrap();
    aged(&dump);
    done(update());
    refused(by_hand(&["restore", "/etc/passwd"]), "not a dump");
    done(by_hand(&["restore", &dump]));
    whole(&old);
    assert_eq!(
        sql("SELECT count(*) FROM public.seaql_migrations").unwrap(),
        "1"
    );
    // What the players had, and the step after a restore.
    assert_eq!(played(), 3);
    for gone in [
        "class('central_identity.kept_3",
        "namespace('central_more_3",
    ] {
        let gone = sql(&format!("SELECT to_reg{gone}') IS NULL"));
        assert_eq!(gone.unwrap(), "t");
    }
    // The release that failed is not tried again.
    let was = process();
    done(update());
    assert_eq!(process(), was);
}

fn corrected(world: &World) {
    let (old, new) = down(world);
    // Matches that were left over keep nobody waiting.
    sql("INSERT INTO central_identity.ranked_matches VALUES ('playing')").unwrap();
    let newest = release('3', 4);
    world.publish(&newest, &[&new, &old], None, TRUSTED);
    offer(&[&new, &newest]);
    done(update());
    whole(&newest);
    assert_eq!(played(), 2);
}

fn alerts(world: &World) {
    for (event, subject) in [
        ("test", "Central alert test"),
        ("backup", "Baylee backup failed"),
        ("mailer", "Baylee mailer failed"),
    ] {
        done(by_hand(&["alert", event]));
        assert_eq!(world.told(), [subject]);
    }
    let file = "/etc/baylee-central/telegram-channel";
    write(file, "wrong", 0o600);
    let result = by_hand(&["alert", "backup"]);
    std::fs::remove_file(file).unwrap();
    refused(result, "private Telegram configuration");
    assert_eq!(world.told(), ["Baylee backup failed"]);
}

fn migration(world: &World) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::LiveMigration,
        ..release('2', 3)
    };
    installed(world, &old);
    // No way back is needed: a migration goes in whole or not at all.
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    refused(update(), "the migration:");
    whole(&old);
    assert_eq!(
        sql("SELECT count(*) FROM public.seaql_migrations").unwrap(),
        "1"
    );
    assert_eq!(world.told(), ["Central v0.0.2 was not installed"]);
}

fn web_alone(world: &World) {
    let old = release('1', 1);
    let new = Release {
        fault: Fault::Website,
        ..release('2', 2)
    };
    installed(world, &old);
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    refused(update(), "website of v0.0.2");
    assert_eq!(running(), new.commit);
    assert_eq!(deployed(), new.commit);
    assert_eq!(website(), old.commit);
    assert_eq!(pages(), old.commit);
    assert_eq!(world.told(), ["Central v0.0.2 runs, its website does not"]);
}

fn others(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    let still = || {
        whole(&old);
        assert_eq!(process(), was);
    };
    let held = lock("/opt/baylee/state/lock");
    done(update());
    still();
    drop(held);
    // Between two runs of a deploy the lock is free and the gateway is not.
    for phase in ["prepared", "staged", "draining", "switching", "switched"] {
        write(
            "/opt/baylee/state/transaction",
            &format!("target=x\nphase={phase}\n"),
            0o644,
        );
        done(update());
        still();
    }
    let held = lock("/run/baylee-backup/run.lock");
    // At `prepare` nothing of the gateway has changed, and it may be waiting
    // for this very update; the backup is what is in the way now.
    write(
        "/opt/baylee/state/transaction",
        "target=x\nphase=prepare\n",
        0o644,
    );
    done(update());
    still();
    drop(held);
    done(update());
    whole(&new);
}

fn matches(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    let paused =
        || sql("SELECT count(*) FROM central_identity.ranked_pause WHERE paused_until > now()");
    for state in ["reserved", "playing"] {
        sql(&format!(
            "DELETE FROM central_identity.ranked_matches;
             INSERT INTO central_identity.ranked_matches VALUES ('{state}')"
        ))
        .unwrap();
        done(update());
        whole(&old);
    }
    assert_eq!(paused().unwrap(), "0");
    // Half an hour later nobody is paired any more; three hours later people
    // are again, and a person is told.
    for (minutes, pause, mails) in [(31, "1", 0), (181, "0", 1), (191, "0", 0)] {
        remembered(|state| {
            let since = state["waiting"]["since"].as_u64().unwrap();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            assert!(since <= now);
            state["waiting"]["since"] = (now - minutes * 60).into();
        });
        done(update());
        assert_eq!(paused().unwrap(), pause, "after {minutes} minutes");
        assert_eq!(world.told().len(), mails, "after {minutes} minutes");
    }
    assert_eq!(process(), was);
    sql("UPDATE central_identity.ranked_matches SET state = 'finished'").unwrap();
    done(update());
    whole(&new);
    assert_eq!(paused().unwrap(), "0");
}

fn switch(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let was = process();
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    for (said, fine) in [("off", true), ("Off", false), ("", false)] {
        settings(&format!("AUTO_UPDATE={said}"));
        assert_eq!(update().is_ok(), fine, "AUTO_UPDATE={said}");
        assert_eq!(process(), was, "AUTO_UPDATE={said}");
    }
    settings("AUTO_UPDATES=off");
    refused(update(), "is no setting");
    assert_eq!(process(), was);
    // By hand it goes on.
    settings("AUTO_UPDATE=off");
    done(by_hand(&["install", &new.tag]));
    whole(&new);
}

fn hook(world: &World) {
    let (old, new) = (release('1', 1), release('2', 2));
    installed(world, &old);
    let baylee = gateway_links(&old);
    assert_eq!(phase_of("prepare", &baylee), 0);
    // A gateway that links the new one waits, and the update is on its way.
    // The deploy that asks has its own lock while the hook runs.
    world.publish(&new, &[&old], None, TRUSTED);
    offer(&[&new]);
    let baylee = gateway_links(&new);
    // It says why nothing is on its way where nobody would hear of a failure.
    unheard("");
    let (answer, said) = hook_said("prepare", &baylee);
    assert_eq!(answer, 75);
    assert!(said.contains("MAIL_TO is not set"), "{said}");
    settings("");
    let held = lock("/opt/baylee/state/lock");
    assert_eq!(phase_of("prepare", &baylee), 75);
    assert_eq!(running(), old.commit);
    drop(held);
    for _ in 0..600 {
        if deployed() == new.commit && website() == new.commit {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    whole(&new);
    assert_eq!(phase_of("prepare", &baylee), 0);
    for phase in ["before-switch", "after-switch"] {
        assert_eq!(phase_of(phase, &baylee), 0);
    }
    // What an older release had is still in this one.
    let baylee = gateway_links(&old);
    assert_eq!(phase_of("prepare", &baylee), 0);
    assert_eq!(phase_of("prepare", &"f".repeat(40)), 1);
    // And where it cannot be told what the gateway links, that is no yes.
    let baylee = gateway("central_api = { path = \"../central\" }");
    assert_eq!(phase_of("prepare", &baylee), 1);
}

#[test]
fn the_servers_play_every_scene_once() {
    let parts = ["--a", "--b", "--c", "--d"];
    for (group, name, _) in SCENES {
        assert!(selected(group, name, ""));
        assert_eq!(
            parts
                .iter()
                .filter(|part| selected(group, name, part))
                .count(),
            1,
            "{name}"
        );
    }
    for part in parts {
        assert!(
            SCENES
                .iter()
                .any(|(group, name, _)| selected(group, name, part))
        );
    }
}
