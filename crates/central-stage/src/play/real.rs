//! The real service, its real tables, the shipped rights and the shipped
//! installer together. The website is the stand-in here as well.

use super::{done, refused, release, whole};
use crate::release::{Fault, Release, sql};
use crate::world::{TRUSTED, World, by_hand, dumps, offer, running, sessions, update};
use std::process::Command;

/// The real service as another release, or what comes after it and does not
/// start.
fn service(digit: char, fault: Fault) -> Release {
    Release {
        real: true,
        fault,
        ..release(digit, 0)
    }
}

fn one(question: &str) -> String {
    sql(&format!("SELECT {question}")).unwrap()
}

pub fn real(world: &World) {
    World::configure(false);
    let first = service('1', Fault::None);
    let folder = world.publish(&first, &[], None, TRUSTED);
    let folder = folder.display().to_string();
    let before = sessions("central-deploy");
    done(by_hand(&["install", "--from", &folder]));
    whole(&first);
    // One is what comes after its migrations, the others are the service's own:
    // the installer can find them.
    assert!(sessions("central-deploy") > before + 1);
    // Browsers sign in at gateways here. The website of this play has no word to
    // pass on, so that nobody outside is asked for it.
    let check = Command::new("/opt/baylee-central/bin/central-deploy")
        .arg("check")
        .output()
        .unwrap();
    let told = String::from_utf8(check.stderr).unwrap();
    let here = "the front is not asked: http://127.0.0.1:28794/en/authorize";
    assert!(check.status.success() && told.contains(here), "{told}");
    sql("INSERT INTO central_identity.country_counts VALUES ('2027-01-01', 'ZZ', 'sign_in', 7)")
        .unwrap();
    let players = || one("sum(count) FROM central_identity.country_counts");
    let history = || one("count(*) FROM public.seaql_migrations");
    let schema = |digit: char| {
        one(&format!(
            "to_regnamespace('central_more_{digit}') IS NOT NULL"
        ))
    };
    let had: u32 = history().parse().unwrap();
    assert!(had > 50, "only {had} migrations: not the real ones");

    // It fails after its migration, and there is no way back.
    let second = service('2', Fault::Start);
    world.publish(&second, &[&first], None, TRUSTED);
    offer(&[&first, &second]);
    refused(update(), "Central: connecting");
    assert_eq!(running(), "");
    assert_eq!(world.told(), ["Central stands still"]);
    assert_eq!(
        (history(), schema('2')),
        ((had + 1).to_string(), "t".into())
    );
    let dump = dumps().pop().unwrap();
    assert!(dump.contains(&first.commit), "{dump}");
    done(by_hand(&["restore", &dump]));
    whole(&first);
    // What the dump had, and nothing of the release that failed.
    assert_eq!((history(), schema('2')), (had.to_string(), "f".into()));
    assert_eq!(players(), "7");

    // The corrected one goes in by itself on what was restored.
    let third = service('3', Fault::None);
    world.publish(&third, &[&second, &first], None, TRUSTED);
    offer(&[&second, &third]);
    done(update());
    whole(&third);
    assert_eq!(world.told(), Vec::<String>::new());

    // This time there is a way back. The release before starts on the newer
    // tables, and only if it holds its own rights again and no other.
    let fourth = service('4', Fault::Start);
    world.publish(&fourth, &[&third, &second, &first], Some(&third), TRUSTED);
    offer(&[&third, &fourth]);
    refused(update(), "Central: connecting");
    whole(&third);
    assert_eq!(
        (history(), schema('4')),
        ((had + 1).to_string(), "t".into())
    );
    assert_eq!(players(), "7");
    assert_eq!(world.told(), ["Central v0.0.4 was not installed"]);

    // The database has its migration now, and the real service migrates none
    // that has one it does not know: what follows has to bring it along.
    let fifth = service('5', Fault::None);
    world.publish(&fifth, &[&fourth, &third, &second, &first], None, TRUSTED);
    offer(&[&fourth, &fifth]);
    refused(update(), "failed its rehearsal");
    whole(&third);
    assert_eq!(players(), "7");
}
