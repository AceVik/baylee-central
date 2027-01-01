//! Only the installed verifier runs, except on an empty machine. There the
//! operator's computer first checks the signature and the installer's hash.
use super::{
    Builder, Steps,
    remote::{Host, pipe},
};
use crate::fail::{Fail, OrFail, Result, after_cleanup};
use central_package::manifest::{INSTALLER, MOST_MANIFEST, MOST_SIGNATURE};
use central_package::{Keys, Names, Signed};

const DEPLOY: &str = "/opt/baylee-central/bin/central-deploy";
const SETTINGS: &str = "/etc/baylee-central/deploy-hook.env";
const PINS: &str = "/etc/baylee-central/release-keys";

fn installed(host: &Host) -> Result<bool> {
    if host.ask(&["test", "-e", DEPLOY])?.is_none() {
        return Ok(false);
    }
    for path in [
        "/opt",
        "/opt/baylee-central",
        "/opt/baylee-central/bin",
        DEPLOY,
    ] {
        if !owned(host, path, path != DEPLOY, false)? {
            return Err(Fail::new(
                "the installed central-deploy and its folders must be root's alone",
            ));
        }
    }
    Ok(true)
}

pub(super) fn status(host: &Host) -> Result<()> {
    if installed(host)? {
        host.run(&[DEPLOY, "status"], "central-deploy status failed")?;
    } else {
        println!("installed: nothing");
    }
    // The gateway documents distinct answers for no keys and refusal.
    // An empty body has no signature or session and can change nothing.
    let code = host.ask(&[
        "curl",
        "-q",
        "--noproxy",
        "*",
        "--max-time",
        "5",
        "-s",
        "-o",
        "/dev/null",
        "-w",
        "%{http_code}",
        "-H",
        "Content-Type: application/jwt",
        "--data",
        "",
        "http://127.0.0.1:28766/auth/central/invalidate",
    ])?;
    println!("gateway holds Central's keys: {}", gateway(code.as_deref()));
    Ok(())
}

fn gateway(code: Option<&str>) -> &'static str {
    match code {
        Some("401") => "yes",
        Some("503") => "no (not linked or no keys yet)",
        Some("429") => "unknown (gateway busy)",
        _ => "unknown (no conclusive answer)",
    }
}

/// GNU stat without dereferencing links. Check the directory chain before
/// reading the machine's public pins or starting the bootstrap installer.
fn owned(host: &Host, path: &str, directory: bool, private: bool) -> Result<bool> {
    let stat = host.ask(&["stat", "-c", "%u %f %s", "--", path])?;
    Ok(stat.is_some_and(|s| {
        let mut fields = s.split_whitespace();
        let root = fields.next() == Some("0");
        let mode = fields
            .next()
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .unwrap_or_default();
        let size = fields
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or_default();
        let kind = if directory { 0o040_000 } else { 0o100_000 };
        let mask = if private { 0o077 } else { 0o022 };
        root && mode & 0o170_000 == kind && mode & mask == 0 && (directory || size > 0)
    }))
}

pub(super) fn first(host: &Host) -> Result<bool> {
    if installed(host)? {
        return Ok(false);
    }
    let mut missing = Vec::new();
    if host.ask(&["id", "-u"])?.as_deref() != Some("0") {
        missing.push("root on the staging machine");
    }
    for dir in ["/etc", "/etc/baylee-central", "/etc/baylee-app", "/opt"] {
        if !owned(host, dir, true, false)? {
            missing.push(dir);
        }
    }
    for (file, private) in [
        (PINS, false),
        (SETTINGS, false),
        ("/etc/baylee-central/central.json", true),
        ("/etc/baylee-central/migrate.json", true),
        ("/etc/baylee-app/web.json", true),
    ] {
        if !owned(host, file, false, private)? {
            missing.push(file);
        }
    }
    if host
        .ask(&["grep", "-Eq", "^[[:space:]]*RELEASE_KEYS=", SETTINGS])?
        .is_some()
        && host
            .ask(&["grep", "-Fxq", &format!("RELEASE_KEYS={PINS}"), SETTINGS])?
            .is_none()
    {
        missing.push("the standard RELEASE_KEYS path for the first push");
    }
    for (check, name) in [
        (
            &["grep", "-Fxq", "DEPLOYMENT=staging", SETTINGS][..],
            "DEPLOYMENT=staging in the installer settings",
        ),
        (&["curl", "-q", "--version"], "curl"),
        (&["id", "-u", "central"], "the central user"),
        (&["getent", "group", "central"], "the central group"),
        (&["test", "-x", "/usr/bin/ffmpeg"], "/usr/bin/ffmpeg"),
        (&["systemctl", "show", "--property=Version"], "systemd"),
        (
            &["docker", "info", "--format", "{{.ServerVersion}}"],
            "Docker with PostgreSQL 18",
        ),
    ] {
        if host.ask(check)?.is_none() {
            missing.push(name);
        }
    }
    if host
        .ask(&["test", "-e", "/opt/baylee-central/bin/central-service"])?
        .is_some()
    {
        missing.push("the installed central-deploy for the existing Central");
    }
    prerequisites(&missing)?;
    Ok(true)
}

fn prerequisites(missing: &[&str]) -> Result<()> {
    if missing.is_empty() {
        return Ok(());
    }
    Err(Fail::new(format!(
        "before the first push, provide or correct each of these:\n{}",
        missing.join("\n")
    )))
}

pub(super) fn send(
    builder: &Builder<'_>,
    head: &str,
    first: bool,
    steps: &mut Steps,
) -> Result<()> {
    let machine = &builder.hosts.machine;
    let incoming = format!("/opt/central-staging-{}", crate::random::hex(12)?);
    machine.run(
        &["mkdir", "-m", "700", "--", &incoming],
        "cannot make a private package folder",
    )?;
    let result = steps
        .run("sending the package", || {
            transfer(builder, head, first.then_some(PINS), &incoming)
        })
        .and_then(|deployer| {
            steps.run("deploying", || {
                machine.run(
                    &[&deployer, "install", "--from", &incoming],
                    "central-deploy install failed",
                )
            })
        })
        .and_then(|()| {
            steps.run("the new version's answer", || {
                let state = machine.need(
                    &[DEPLOY, "status"],
                    "the installed central-deploy did not answer",
                )?;
                if !state
                    .lines()
                    .any(|s| s.strip_prefix("running: ") == Some(head))
                {
                    return Err(Fail::new("Central is not answering with the pushed commit"));
                }
                Ok(())
            })
        });
    after_cleanup(
        result,
        machine.run(
            &["rm", "-rf", "--", &incoming],
            "cannot clear the package folder",
        ),
    )
}

fn transfer(
    builder: &Builder<'_>,
    head: &str,
    pins: Option<&str>,
    incoming: &str,
) -> Result<String> {
    let (from, to) = (&builder.hosts.builder, &builder.hosts.machine);
    let out = format!("{}/target/staging/out", builder.src);
    let files = from.need(&["ls", "-1", "--", &out], "cannot find the staging package")?;
    let name = files
        .lines()
        .find(|line| line.ends_with(".manifest.json"))
        .filter(|s| !s.contains('/') && s.starts_with("baylee-central-"))
        .or_fail("the package has no manifest")?;
    let tag = name
        .strip_prefix("baylee-central-")
        .and_then(|s| {
            s.strip_suffix(&format!(
                "-{}.manifest.json",
                central_package::manifest::TARGET
            ))
        })
        .or_fail("wrong package name")?;
    let names = Names::package(&format!("v{tag}")).map_err(|why| Fail::new(why.to_string()))?;
    if !tag.ends_with(&format!("+quick.{head}")) {
        return Err(Fail::new("the package is not a quick build of HEAD"));
    }
    let copy = |path: &str, name: &str| {
        pipe(
            from.command(&["cat", "--", path]),
            to.command(&[
                "dd",
                &format!("of={incoming}/{name}"),
                "conv=excl",
                "status=none",
                "bs=256K",
            ]),
            "the package did not arrive",
        )
    };
    for file in [&names.manifest, &names.signature, &names.payload] {
        copy(&format!("{out}/{file}"), file)?;
    }
    let Some(pins) = pins else {
        return Ok(DEPLOY.into());
    };
    let installer = format!("{incoming}/{INSTALLER}");
    copy(
        &format!("{}/target/staging/files/{INSTALLER}", builder.src),
        INSTALLER,
    )?;
    verify_installer(to, incoming, &names, &installer, head, pins)?;
    to.run(
        &["chmod", "700", &installer],
        "cannot prepare the first installer",
    )?;
    Ok(installer)
}

fn verify_installer(
    host: &Host,
    dir: &str,
    names: &Names,
    installer: &str,
    head: &str,
    pins: &str,
) -> Result<()> {
    let read = |path: &str, limit: u64| {
        let failure = "cannot read the signed manifest or public pins";
        let output = host
            .command(&["head", "-c", &(limit + 1).to_string(), path])
            .output()
            .or_fail(failure)?;
        if !output.status.success()
            || u64::try_from(output.stdout.len()).unwrap_or(u64::MAX) > limit
        {
            return Err(Fail::new(failure));
        }
        Ok(output.stdout)
    };
    let text = String::from_utf8(read(pins, 4096)?).or_fail("invalid public pins")?;
    let keys = Keys::parse(&text).map_err(|why| Fail::new(why.to_string()))?;
    let signed = Signed::open(
        read(&format!("{dir}/{}", names.manifest), MOST_MANIFEST)?,
        read(&format!("{dir}/{}", names.signature), MOST_SIGNATURE)?,
        &keys,
    )
    .map_err(|why| Fail::new(why.to_string()))?;
    let manifest = signed.manifest;
    let file = manifest.file(INSTALLER).or_fail("no installer")?;
    let hash = host.need(
        &["sha256sum", "--", installer],
        "cannot check the installer",
    )?;
    if !manifest.quick()
        || manifest.commit != head
        || manifest.payload.name != names.payload
        || !file.run
        || hash.split_whitespace().next() != Some(&file.sha256)
    {
        return Err(Fail::new(
            "the bootstrap installer is not the signed one for this push",
        ));
    }
    Ok(())
}

#[test]
fn the_operator_gets_every_missing_item_and_no_guess_about_keys() {
    assert!(prerequisites(&[]).is_ok());
    let missing = prerequisites(&["settings", "pins", "database"]).unwrap_err();
    assert!(missing.message().ends_with("\nsettings\npins\ndatabase"));
    assert_eq!(gateway(Some("401")), "yes");
    assert!(gateway(Some("503")).starts_with("no "));
    for code in [None, Some("204"), Some("400"), Some("429"), Some("500")] {
        assert!(gateway(code).starts_with("unknown"));
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn only_the_signed_installer_gets_to_run_on_an_empty_machine() {
    use super::Hosts;
    use central_package::keys;
    use central_package::manifest::{GRANTS, NO_RIGHTS, PROGRAMS};
    use std::fs;
    use std::io::Write as _;
    use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
    let temp = crate::owned::OwnedDir::new("central-send-").unwrap();
    let dir = temp.path();
    let hosts = Hosts {
        builder: Host::here(),
        machine: Host::here(),
        dir: dir.to_str().unwrap().into(),
        key: String::new(),
    };
    let builder = Builder::new(&hosts).unwrap();
    let files = dir.join("src/target/staging/files");
    let out = dir.join("src/target/staging/out");
    let incoming = dir.join("incoming");
    let pins = dir.join("pins");
    let head = "c".repeat(40);
    for folder in [&out, &incoming, &files.join("site")] {
        fs::create_dir_all(folder).unwrap();
    }
    for file in PROGRAMS
        .into_iter()
        .chain([GRANTS, NO_RIGHTS, "site/manifest.json"])
    {
        fs::write(files.join(file), file).unwrap();
    }
    let seed = dir.join("fixture");
    fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&seed)
        .unwrap()
        .write_all(keys::new_secret().unwrap().as_bytes())
        .unwrap();
    let key = keys::Staging::read(&seed).unwrap();
    let names =
        crate::package::quick::sign_package(&files, &out, &key, &head, vec![], vec![head.clone()])
            .unwrap();
    let manifest = fs::read(out.join(&names.manifest)).unwrap();
    let public = key.public();
    fs::write(&pins, &public).unwrap();
    let destination = incoming.to_str().unwrap();
    let pins = pins.to_str().unwrap();
    let path = transfer(&builder, &head, Some(pins), destination).unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::read(incoming.join(&names.payload)).unwrap(),
        fs::read(out.join(&names.payload)).unwrap()
    );
    let check =
        |commit: &str| verify_installer(&hosts.machine, destination, &names, &path, commit, pins);
    assert!(check(&"d".repeat(40)).is_err());
    fs::write(pins, keys::RECORDED).unwrap();
    assert!(check(&head).is_err());
    fs::write(pins, format!("{public}\n#{}", "x".repeat(4096))).unwrap();
    assert!(check(&head).is_err());
    fs::write(pins, public).unwrap();
    fs::write(&path, "other installer").unwrap();
    assert!(check(&head).is_err());
    fs::write(&path, INSTALLER).unwrap();
    fs::write(
        incoming.join(&names.signature),
        keys::sign_fixture(2, &manifest),
    )
    .unwrap();
    assert!(check(&head).is_err());
}
