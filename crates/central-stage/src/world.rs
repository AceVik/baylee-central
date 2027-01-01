//! The server as it stands before a scene, and what can be seen of it after.

use crate::release::{Fault, REAL, Release, sql};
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

/// The database's TLS, and the password of its logins, made up for the play.
const TLS: &str = "/etc/postgresql/stage-tls";
const PASSWORD: &str = "play-password-play-password-play-password";
/// `central_bughunter_importer` is one a server need not have.
const ROLES: [&str; 5] = [
    "central_migrator",
    "central_runtime",
    "central_inherited",
    "central_legacy",
    "central_advent_importer",
];

pub struct World {
    /// The shipped installer, and the repository's `ops/`.
    pub installer: PathBuf,
    pub ops: PathBuf,
    pub mails: Mails,
    program: Vec<u8>,
}

/// The database's server answers over TLS, as Central's own does and the real
/// service demands. The installer comes in over the socket.
fn postgres() {
    fs::create_dir_all(TLS).unwrap();
    let at = |name: &str| format!("{TLS}/{name}");
    let extensions = "subjectAltName=IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\n\
                      keyUsage=critical,digitalSignature\nextendedKeyUsage=serverAuth\n";
    write(&at("server.ext"), extensions, 0o644);
    let (key, csr, crt) = (at("server.key"), at("server.csr"), at("server.crt"));
    let (ca_key, ca, ext) = (at("ca.key"), at("ca.pem"), at("server.ext"));
    let ec = [
        "-newkey",
        "ec",
        "-pkeyopt",
        "ec_paramgen_curve:P-256",
        "-nodes",
    ];
    let authority = [
        "-days", "2", "-subj", "/CN=play", "-keyout", &ca_key, "-out", &ca,
    ];
    let request = ["-subj", "/CN=127.0.0.1", "-keyout", &key, "-out", &csr];
    must(
        "openssl",
        &[&["req", "-x509"][..], &ec, &authority].concat(),
    );
    must("openssl", &[&["req"][..], &ec, &request].concat());
    let sign = ["x509", "-req", "-in", &csr, "-CA", &ca, "-CAkey", &ca_key];
    let into = [
        "-CAcreateserial",
        "-days",
        "2",
        "-extfile",
        &ext,
        "-out",
        &crt,
    ];
    must("openssl", &[&sign[..], &into].concat());
    must("chown", &["-R", "postgres", TLS]);
    let more = format!(
        "ssl = on\nssl_cert_file = '{crt}'\nssl_key_file = '{key}'\n\
         log_disconnections = on\nlog_line_prefix = '%a: '\n"
    );
    write("/etc/postgresql/18/main/conf.d/stage.conf", &more, 0o644);
    let hba = "local all all trust\nhostssl all all 127.0.0.1/32 scram-sha-256\n";
    fs::write("/etc/postgresql/18/main/pg_hba.conf", hba).unwrap();
    must("pg_ctlcluster", &["18", "main", "start"]);
    for role in ROLES {
        let make = format!("CREATE ROLE {role} LOGIN PASSWORD '{PASSWORD}'");
        must("runuser", &["-u", "postgres", "--", "psql", "-qc", &make]);
    }
}

/// How many of the migrator's sessions had this name and have ended.
pub fn sessions(name: &str) -> usize {
    let log = fs::read_to_string("/var/log/postgresql/postgresql-18-main.log").unwrap();
    let name = format!("{name}: ");
    log.lines()
        .filter(|line| line.starts_with(&name))
        .filter(|line| line.contains("disconnection: ") && line.contains("user=central_migrator"))
        .count()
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
        for user in ["central", "deploy", "central-rehearsal"] {
            must("useradd", &["--system", "--create-home", user]);
        }
        let own = std::env::current_exe().unwrap();
        fs::copy(&own, "/usr/local/bin/docker").unwrap();
        fs::copy("/stage/bin/central-service", REAL).unwrap();
        fs::set_permissions(REAL, fs::Permissions::from_mode(0o755)).unwrap();
        postgres();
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
            "[Service]\nUser=central\nReadWritePaths=/opt/baylee-central/state/chat-media\nStandardInput=file:/etc/baylee-central/central.json\n\
             ExecStart=/opt/baylee-central/bin/central-service --accounts-stdin\n\
             Restart=on-failure\nRestartSec=1s\n",
            0o644,
        );
        let web = fs::read_to_string(world.ops.join("baylee-app-web.service")).unwrap();
        write("/etc/systemd/system/baylee-app-web.service", &web, 0o644);
        write("/etc/baylee-app/web.json", "{}", 0o600);
        write("/etc/baylee-central/deploy-mailer.token", TOKEN, 0o600);
        let hook = "/etc/baylee/deploy-hooks.d/10-central";
        fs::create_dir_all("/etc/baylee/deploy-hooks.d").unwrap();
        fs::copy(world.ops.join("10-central"), hook).unwrap();
        must("systemctl", &["daemon-reload"]);
        world
    }

    /// An empty server with an empty database and no release.
    pub fn clear(&self) {
        for unit in [
            "baylee-central-update",
            "baylee-central-step",
            "baylee-central",
            "baylee-app-web",
        ] {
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
            "REVOKE CREATE, TEMP ON DATABASE baylee_central FROM PUBLIC",
        ] {
            must("runuser", &["-u", "postgres", "--", "psql", "-qc", change]);
        }
        for folder in ["/opt/baylee-central/bin", "/opt/baylee-app/bin", SITE] {
            fs::create_dir_all(folder).unwrap();
        }
        must(
            "install",
            &[
                "-d",
                "-m",
                "0700",
                "-o",
                "central",
                "-g",
                "central",
                "/opt/baylee-central/state/chat-media",
            ],
        );
        // As the runbook puts it there: root's, and nobody else may write it.
        let installer = "/opt/baylee-central/bin/central-deploy";
        fs::copy(&self.installer, installer).unwrap();
        fs::set_permissions(installer, fs::Permissions::from_mode(0o755)).unwrap();
        write("/etc/baylee-central/central.json", "{}", 0o600);
        write("/etc/baylee-central/migrate.json", "{}", 0o600);
        trust(TRUSTED);
        settings("");
        self.mails.lock().unwrap().clear();
        offer(&[]);
    }

    /// The configurations the real service takes, with secrets it makes itself.
    pub fn configure(staging: bool) {
        let login = |user: &str| {
            serde_json::json!({
                "host": "127.0.0.1",
                "port": 5432,
                "name": "baylee_central",
                "user": user,
                "password": PASSWORD,
                "ca_certificate": fs::read_to_string(format!("{TLS}/ca.pem")).unwrap(),
            })
        };
        let secrets: serde_json::Value =
            serde_json::from_str(&must(REAL, &["--generate-secrets"])).unwrap();
        let mut config = serde_json::json!({
            "listen": "127.0.0.1:28790",
            "browser": { "listen": "127.0.0.1:28791" },
            "database": login("central_runtime"),
            // Nothing listens there, and nothing outside is asked.
            "official_address": "127.0.0.1:28799",
            "funding": { "liberapay": false },
            "web_play": true,
        });
        for key in ["opaque_setup", "bridge", "token_keys", "push"] {
            config[key] = secrets[key].clone();
        }
        let mut migrate = serde_json::json!({ "database": login("central_migrator") });
        if staging {
            config["deployment"] = "staging".into();
            migrate["deployment"] = "staging".into();
        }
        write(
            "/etc/baylee-central/central.json",
            &config.to_string(),
            0o600,
        );
        write(
            "/etc/baylee-central/migrate.json",
            &migrate.to_string(),
            0o600,
        );
    }

    /// `release`'s service. The real one names the commit it was built as,
    /// which is as long as any other.
    fn service(&self, release: &Release) -> Vec<u8> {
        if !release.real || release.fault != Fault::None {
            return release.stamp(&self.program);
        }
        let mut program = fs::read(REAL).unwrap();
        let built = [b'1'; 40];
        let mut found = 0;
        let mut at = 0;
        while at + built.len() <= program.len() {
            if program[at..at + built.len()] == built {
                program[at..at + built.len()].copy_from_slice(release.commit.as_bytes());
                found += 1;
                at += built.len();
            } else {
                at += 1;
            }
        }
        assert!(found > 0, "the real service was not built as 111…");
        program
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
        fs::write(files.join("central-service"), self.service(release)).unwrap();
        for program in ["central-web", "central-picture-worker"] {
            fs::write(files.join(program), release.stamp(&self.program)).unwrap();
        }
        if release.fault == Fault::Installer {
            fs::write(files.join("central-deploy"), &self.program).unwrap();
        } else {
            fs::copy(&self.installer, files.join("central-deploy")).unwrap();
        }
        fs::write(files.join("grants.sql"), release.grants(&self.ops)).unwrap();
        // It leaves its name in the database, so that it shows whose was used.
        let revokes = fs::read_to_string(self.ops.join("no-rights.sql")).unwrap();
        let signed = format!(
            "{revokes}\nCOMMENT ON SCHEMA central_identity IS '{}';\n",
            release.commit
        );
        fs::write(files.join("no-rights.sql"), signed).unwrap();
        fs::write(files.join("site/manifest.json"), "{}").unwrap();
        fs::write(files.join("site/commit.txt"), &release.commit).unwrap();
        let about = About {
            tag: release.tag.clone(),
            run: "a play".into(),
            rustc: "a play".into(),
            glibc: "2.31".into(),
            migrations: if release.real && release.fault == Fault::None {
                let mut info: serde_json::Value =
                    serde_json::from_str(&must(REAL, &["--migrations"])).unwrap();
                serde_json::from_value(info["migrations"].take()).unwrap()
            } else {
                (1..=release.migrations)
                    .map(|at| format!("m{at:06}"))
                    .collect()
            },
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
            &release.grants(&self.ops),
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
        sql(&release.grants(&self.ops)).unwrap();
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
    answers(28790, "central.baylee.app", "/health/release")
}

/// The website's.
pub fn website() -> String {
    answers(28794, "baylee.app", "/robots.txt")
}

fn answers(port: u16, host: &str, path: &str) -> String {
    use std::io::{Read as _, Write as _};
    let ask = || -> std::io::Result<String> {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))?;
        let head = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        stream.write_all(head.as_bytes())?;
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
    unheard(&format!(
        "MAIL_TO=operator@example.invalid\nMAILER=127.0.0.1:{MAILER}\n{more}"
    ));
}

/// The same with nobody who would get a mail.
pub fn unheard(more: &str) {
    let text = format!(
        "RELEASES=http://127.0.0.1:{RELEASES}/releases\n\
         DOWNLOADS=http://127.0.0.1:{RELEASES}/download\n{more}\n"
    );
    write(ENV, &text, 0o644);
}

/// Signs the manifest in `folder`, whatever it says by now.
pub fn sign(folder: &Path, names: &Names, secret: &str) {
    let manifest = fs::read(folder.join(&names.manifest)).unwrap();
    let signature = keys::sign_fixture(
        match secret {
            TRUSTED => 1,
            STRANGER => 2,
            _ => panic!("unknown test key"),
        },
        &manifest,
    );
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
    gateway(&format!(
        "central-api = {{ git = \"https://example.invalid/c\", rev = \"{}\" }}",
        release.commit
    ))
}

/// The same with this line among its dependencies.
pub fn gateway(line: &str) -> String {
    let source = format!("{BAYLEE}/src");
    let _ = fs::remove_dir_all(&source);
    fs::create_dir_all(&source).unwrap();
    fs::write(
        format!("{source}/Cargo.toml"),
        format!("[workspace.dependencies]\n{line}\n"),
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
    hook_said(phase, commit).0
}

/// The same with what the hook said.
pub fn hook_said(phase: &str, commit: &str) -> (i32, String) {
    let done = Command::new("/etc/baylee/deploy-hooks.d/10-central")
        .args([phase, commit])
        .stderr(Stdio::inherit())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    (done.status.code().unwrap_or(-1), said)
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
    // On a busy machine the journal is behind the unit that ended.
    must("journalctl", &["--sync"]);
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
    let errors = String::from_utf8_lossy(&said.stderr);
    let output = String::from_utf8_lossy(&said.stdout);
    Err(last_word(&format!("{output}\n{errors}")))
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

/// Gives a file or folder to a user of this server.
pub fn give(path: &str, user: &str) {
    let user = must("id", &["-u", user]).parse().unwrap();
    chown(path, Some(user), None).unwrap();
}
