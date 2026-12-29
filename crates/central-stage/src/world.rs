//! The server as it stands before a scene, and what can be seen of it after.

use crate::release::{Release, sql};
use crate::site::{MAILER, Mails, RELEASES, TOKEN};
use central_package::pack::{About, pack};
use central_package::{Names, keys};
use std::fs;
use std::os::unix::fs::{PermissionsExt as _, chown};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ENV: &str = "/etc/baylee-central/deploy-hook.env";
const KEYS: &str = "/etc/baylee-central/release-keys";
const CENTRAL: &str = "/opt/baylee-central";
const STATE: &str = "/var/lib/baylee-central-deploy";
const BAYLEE: &str = "/opt/baylee";
const SITE: &str = "/stage/github";
/// Two keys made up for the play: the server trusts the first.
pub const TRUSTED: &str = "AQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQE=";
pub const STRANGER: &str = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI=";

pub struct World {
    /// The shipped installer, and the repository's `ops/`.
    pub installer: PathBuf,
    pub ops: PathBuf,
    pub mails: Mails,
    program: Vec<u8>,
}

/// Runs a program to its end; its output, or both outputs when it fails.
pub fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let said = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_owned();
    if said.status.success() {
        return Ok(text(&said.stdout));
    }
    Err(format!(
        "{program} {args:?} ended with {}: {} {}",
        said.status,
        text(&said.stdout),
        text(&said.stderr)
    ))
}

fn must(program: &str, args: &[&str]) -> String {
    run(program, args).unwrap_or_else(|why| panic!("{why}"))
}

pub fn write(path: &str, text: &str, mode: u32) {
    let path = Path::new(path);
    fs::create_dir_all(path.parent().expect("a file has a folder")).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

impl World {
    /// What stays the same for every scene: users, units, the database's server.
    pub fn build(installer: &str, ops: &str, mails: Mails) -> Self {
        for user in ["central", "deploy"] {
            must("useradd", &["--system", "--create-home", user]);
        }
        let own = std::env::current_exe().unwrap();
        fs::copy(&own, "/usr/local/bin/docker").unwrap();
        let hba = "/etc/postgresql/18/main/pg_hba.conf";
        fs::write(hba, "local all all trust\n").unwrap();
        must("pg_ctlcluster", &["18", "main", "start"]);
        for role in ["central_migrator LOGIN", "central_runtime LOGIN"] {
            let make = format!("CREATE ROLE {role}");
            must("runuser", &["-u", "postgres", "--", "psql", "-qc", &make]);
        }
        let world = Self {
            installer: installer.into(),
            ops: ops.into(),
            mails,
            program: fs::read(own).unwrap(),
        };
        for unit in [
            "baylee-central-update.service",
            "baylee-central-update.timer",
        ] {
            let to = format!("/etc/systemd/system/{unit}");
            fs::copy(world.ops.join(unit), to).unwrap();
        }
        // The service's own unit is the server's, not this repository's.
        write(
            "/etc/systemd/system/baylee-central.service",
            "[Service]\nUser=central\nStandardInput=file:/etc/baylee-central/central.json\n\
             ExecStart=/opt/baylee-central/bin/central-service --accounts-stdin\n\
             Restart=on-failure\nRestartSec=1s\n",
            0o644,
        );
        let web = fs::read_to_string(world.ops.join("baylee-app-web.service")).unwrap();
        write("/etc/systemd/system/baylee-app-web.service", &web, 0o644);
        write("/etc/baylee-app/web.json", "{}", 0o600);
        write("/etc/baylee-central/central.json", "{}", 0o600);
        write("/etc/baylee-central/migrate.json", "{}", 0o600);
        write("/etc/baylee-central/deploy-mailer.token", TOKEN, 0o600);
        let hook = "/etc/baylee/deploy-hooks.d/10-central";
        fs::create_dir_all("/etc/baylee/deploy-hooks.d").unwrap();
        fs::copy(world.ops.join("10-central"), hook).unwrap();
        must("systemctl", &["daemon-reload"]);
        world
    }

    /// An empty server with an empty database and no release.
    pub fn clear(&self) {
        for unit in ["baylee-central-update", "baylee-central", "baylee-app-web"] {
            let _ = run("systemctl", &["stop", unit]);
            let _ = run("systemctl", &["reset-failed", unit]);
        }
        for folder in [
            CENTRAL,
            "/opt/baylee-app",
            STATE,
            SITE,
            BAYLEE,
            "/run/baylee-backup",
        ] {
            let _ = fs::remove_dir_all(folder);
        }
        for change in [
            "DROP DATABASE IF EXISTS baylee_central WITH (FORCE)",
            "CREATE DATABASE baylee_central OWNER central_migrator",
        ] {
            must("runuser", &["-u", "postgres", "--", "psql", "-qc", change]);
        }
        for folder in ["/opt/baylee-central/bin", "/opt/baylee-app/bin", SITE] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::copy(&self.installer, "/opt/baylee-central/bin/central-deploy").unwrap();
        trust(TRUSTED);
        settings("");
        self.mails.lock().unwrap().clear();
        offer(&[]);
    }

    /// Packs and signs a release into the folder GitHub serves its files from,
    /// and says where. `contains` are the commits it holds before its own.
    pub fn publish(
        &self,
        release: &Release,
        contains: &[&Release],
        back_to: Option<&Release>,
        secret: &str,
    ) -> PathBuf {
        let folder = Path::new(SITE).join("download").join(&release.tag);
        let files = Path::new(SITE).join("files");
        let _ = fs::remove_dir_all(&files);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(files.join("site")).unwrap();
        fs::create_dir_all(&folder).unwrap();
        for program in ["central-service", "central-web", "central-picture-worker"] {
            fs::write(files.join(program), release.stamp(&self.program)).unwrap();
        }
        fs::copy(&self.installer, files.join("central-deploy")).unwrap();
        fs::write(files.join("grants.sql"), release.grants()).unwrap();
        fs::write(files.join("site/manifest.json"), "{}").unwrap();
        fs::write(files.join("site/commit.txt"), &release.commit).unwrap();
        let about = About {
            tag: release.tag.clone(),
            run: "a play".into(),
            rustc: "a play".into(),
            glibc: "2.31".into(),
            migrations: (1..=release.migrations)
                .map(|at| format!("m{at:06}"))
                .collect(),
            back_to: back_to.map(|release| release.commit.clone()),
            pictures: None,
            contains: std::iter::once(release)
                .chain(contains.iter().copied())
                .map(|release| release.commit.clone())
                .collect(),
        };
        let (names, _) = pack(&files, about, &folder).unwrap();
        sign(&folder, &names, secret);
        folder
    }

    /// The server as the shell hook left it: `release` compiled here, without a
    /// package, running.
    pub fn compiled(&self, release: &Release) {
        let bin = Path::new(CENTRAL).join("bin");
        for (folder, program) in [
            (bin.as_path(), "central-service"),
            (bin.as_path(), "central-picture-worker"),
            (Path::new("/opt/baylee-app/bin"), "central-web"),
        ] {
            let path = folder.join(program);
            fs::write(&path, release.stamp(&self.program)).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        write("/opt/baylee-app/site/commit.txt", &release.commit, 0o644);
        write(
            "/opt/baylee-central/staged/grants.sql",
            &release.grants(),
            0o644,
        );
        let commit = format!("{}\n", release.commit);
        write("/opt/baylee-central/state/deployed", &commit, 0o644);
        let migrate = [
            "--wait",
            "--collect",
            "--quiet",
            "-p",
            "User=central",
            "-p",
            "StandardInput=file:/etc/baylee-central/migrate.json",
            "/opt/baylee-central/bin/central-service",
            "--migrate-stdin",
        ];
        must("systemd-run", &migrate);
        sql(&release.grants()).unwrap();
        sql("INSERT INTO central_identity.played VALUES ('before')").unwrap();
        must("systemctl", &["start", "baylee-central", "baylee-app-web"]);
        serves(release);
    }

    /// The mails since the last look.
    pub fn told(&self) -> Vec<String> {
        std::mem::take(&mut self.mails.lock().unwrap())
    }
}

/// The commit of the service that answers, or nothing.
pub fn running() -> String {
    answers(28790, "/health/release")
}

/// The website's.
pub fn website() -> String {
    answers(28794, "/robots.txt")
}

fn answers(port: u16, path: &str) -> String {
    use std::io::{Read as _, Write as _};
    let ask = || -> std::io::Result<String> {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))?;
        stream.write_all(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes())?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    };
    let answer = ask().unwrap_or_default();
    let body = answer.split_once("\r\n\r\n").map_or("", |(_, body)| body);
    body.trim().to_owned()
}

/// The site's files are this release's.
pub fn site() -> String {
    fs::read_to_string("/opt/baylee-app/site/commit.txt").unwrap_or_default()
}

/// The commit the server records.
pub fn deployed() -> String {
    let said = fs::read_to_string("/opt/baylee-central/state/deployed").unwrap_or_default();
    said.trim().to_owned()
}

/// The service's process: another one means it was stopped.
pub fn process() -> String {
    must("systemctl", &["show", "-P", "MainPID", "baylee-central"])
}

/// The dumps there are, the newest last.
pub fn dumps() -> Vec<String> {
    let mut found: Vec<_> = fs::read_dir(format!("{STATE}/dumps"))
        .into_iter()
        .flatten()
        .map(|file| file.unwrap().path().display().to_string())
        .collect();
    found.sort_by_key(|path| fs::metadata(path).unwrap().modified().unwrap());
    found
}

/// The key the server trusts.
pub fn trust(secret: &str) {
    let key = keys::signing_key(secret).unwrap();
    write(KEYS, &format!("{}\n", keys::public_text(&key)), 0o644);
}

/// The server's settings: this container's addresses and `more`.
pub fn settings(more: &str) {
    let text = format!(
        "RELEASES=http://127.0.0.1:{RELEASES}/releases\n\
         DOWNLOADS=http://127.0.0.1:{RELEASES}/download\n\
         MAIL_TO=operator@example.invalid\nMAILER=127.0.0.1:{MAILER}\n{more}\n"
    );
    write(ENV, &text, 0o644);
}

/// Signs the manifest in `folder`, whatever it says by now.
pub fn sign(folder: &Path, names: &Names, secret: &str) {
    let manifest = fs::read(folder.join(&names.manifest)).unwrap();
    let signature = keys::sign(&keys::signing_key(secret).unwrap(), &manifest);
    fs::write(folder.join(&names.signature), signature).unwrap();
}

/// GitHub's list: these releases, the first published first, each with the
/// files that are in its folder.
pub fn offer(releases: &[&Release]) {
    let list: Vec<_> = releases
        .iter()
        .enumerate()
        .map(|(at, release)| {
            let folder = Path::new(SITE).join("download").join(&release.tag);
            let assets: Vec<_> = fs::read_dir(folder)
                .into_iter()
                .flatten()
                .map(|file| {
                    let name = file.unwrap().file_name();
                    serde_json::json!({ "name": name.to_string_lossy() })
                })
                .collect();
            serde_json::json!({
                "tag_name": release.tag,
                "draft": false,
                "published_at": format!("2027-01-{:02}T00:00:00Z", at + 1),
                "assets": assets,
            })
        })
        .rev()
        .collect();
    fs::write(
        Path::new(SITE).join("releases.json"),
        serde_json::to_vec(&list).unwrap(),
    )
    .unwrap();
}

/// Waits until this release's service answers.
pub fn serves(release: &Release) {
    for _ in 0..100 {
        if running() == release.commit {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("{} does not run, {} does", release.tag, running());
}

/// The gateway's sources with one commit that links `release`; that commit.
pub fn gateway_links(release: &Release) -> String {
    let source = format!("{BAYLEE}/src");
    let _ = fs::remove_dir_all(&source);
    fs::create_dir_all(&source).unwrap();
    fs::write(
        format!("{source}/Cargo.toml"),
        format!(
            "[workspace.dependencies]\ncentral-api = {{ git = \"https://example.invalid/c\", rev = \"{}\" }}\n",
            release.commit
        ),
    )
    .unwrap();
    must("chown", &["-R", "deploy", BAYLEE]);
    let git = |args: &[&str]| {
        let all = [&["-u", "deploy", "--", "git", "-C", &source][..], args].concat();
        must("runuser", &all)
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=play",
        "-c",
        "user.email=play@example.invalid",
        "commit",
        "-qm",
        "play",
    ]);
    git(&["rev-parse", "HEAD"])
}

/// One phase of the gateway's deploy, as its dispatcher calls the hook.
pub fn hook(phase: &str, commit: &str) -> i32 {
    Command::new("/etc/baylee/deploy-hooks.d/10-central")
        .args([phase, commit])
        .stdout(Stdio::null())
        .status()
        .unwrap()
        .code()
        .unwrap_or(-1)
}

/// The timer's run, to its end; if it failed, what it said last.
pub fn update() -> Result<(), String> {
    const UNIT: &str = "baylee-central-update.service";
    // The scenes start it more often than systemd lets a unit fail.
    let _ = run("systemctl", &["reset-failed", UNIT]);
    if run("systemctl", &["start", UNIT]).is_ok() {
        return Ok(());
    }
    let this = must("systemctl", &["show", "-P", "InvocationID", UNIT]);
    let this = format!("_SYSTEMD_INVOCATION_ID={this}");
    let said = must("journalctl", &["-o", "cat", "--no-pager", &this]);
    Err(last_word(&said))
}

/// The program's last line in `said`.
fn last_word(said: &str) -> String {
    let own = said
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("central-deploy: "));
    own.unwrap_or("nothing").to_owned()
}

/// `central-deploy` by hand; if it failed, what it said last.
pub fn by_hand(args: &[&str]) -> Result<(), String> {
    let said = Command::new("/opt/baylee-central/bin/central-deploy")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    if said.status.success() {
        return Ok(());
    }
    Err(last_word(&String::from_utf8_lossy(&said.stderr)))
}

/// Another program's lock and record.
pub fn lock(path: &str) -> fs::File {
    write(path, "", 0o644);
    let file = fs::File::open(path).unwrap();
    file.lock().unwrap();
    file
}

/// What the installer remembers, changed.
pub fn remembered(change: impl FnOnce(&mut serde_json::Value)) {
    let path = format!("{STATE}/state.json");
    let mut state = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    change(&mut state);
    write(&path, &state.to_string(), 0o600);
}

/// Gives a folder to the gateway's deploy user, as it was before.
pub fn give_away(path: &str) {
    let user = must("id", &["-u", "deploy"]).parse().unwrap();
    chown(path, Some(user), None).unwrap();
}
