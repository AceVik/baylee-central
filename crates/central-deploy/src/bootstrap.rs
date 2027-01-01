//! First push to an empty staging machine. Unit contents are part of the
//! verified installer. An installation supplies its own settings and pins.
use crate::command::{Input, run};
use crate::database::Database;
use crate::fail::{During as _, Fail, Result};
use crate::settings::{Settings, roots_alone};
use crate::update::Ended;
use central_package::manifest::{INSTALLER, SERVICE, WEB, WORKER};
use std::fs;
use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

const UNIT_DIR: &str = "/etc/systemd/system";
const UNITS: [(&str, &[u8]); 6] = [
    (
        "baylee-central.service",
        include_bytes!("../../../ops/baylee-central.service"),
    ),
    (
        "central-picture.socket",
        include_bytes!("../../../ops/central-picture.socket"),
    ),
    (
        "central-picture@.service",
        include_bytes!("../../../ops/central-picture@.service"),
    ),
    (
        "baylee-app-web.service",
        include_bytes!("../../../ops/baylee-app-web.service"),
    ),
    (
        "baylee-central-update.service",
        include_bytes!("../../../ops/baylee-central-update.service"),
    ),
    (
        "baylee-central-update.timer",
        include_bytes!("../../../ops/baylee-central-update.timer"),
    ),
];

fn systemctl(args: &[&str]) -> Result<()> {
    run("systemctl", args, Input::Nothing, Duration::from_mins(2)).map(|_| ())
}

/// Only absent files can be created or removed here.
fn absent(path: &Path) -> Result<bool> {
    roots_alone(path)?;
    Ok(!path.try_exists().during("the first installation")?)
}

/// Check the destination before the first migration writes the database's
/// deployment. Never include a document or a parser diagnostic in the log.
fn matches_database(file: &Path, settings: &Settings) -> bool {
    #[derive(serde::Deserialize)]
    struct Document {
        deployment: String,
        database: Destination,
    }
    #[derive(serde::Deserialize)]
    struct Destination {
        name: String,
    }
    fs::File::open(file)
        .ok()
        .and_then(|input| {
            serde_json::from_reader::<_, Document>(std::io::BufReader::new(input)).ok()
        })
        .is_some_and(|doc| doc.deployment == "staging" && doc.database.name == settings.database)
}

pub fn check(settings: &Settings) -> Result<Vec<PathBuf>> {
    let defaults = Settings::parse("")?;
    if settings.deployment != central_api::Deployment::Staging
        || settings.central != defaults.central
        || settings.config != defaults.config
        || settings.keys != defaults.keys
        || settings.migrate != defaults.migrate
        || settings.unit != defaults.unit
        || settings.web_unit != defaults.web_unit
        || settings.web_bin != defaults.web_bin
        || settings.site != defaults.site
    {
        return Err(Fail::new(
            "the first push needs staging and the standard paths and unit names",
        ));
    }
    let mut missing = Vec::new();
    for file in [
        &settings.config,
        &settings.migrate,
        Path::new("/etc/baylee-app/web.json"),
    ] {
        if absent(file)? || !file.is_file() {
            missing.push(file.display().to_string());
        } else if (file == settings.config || file == settings.migrate)
            && !matches_database(file, settings)
        {
            missing.push(format!(
                "staging and the installer's database in {}",
                file.display()
            ));
        }
    }
    let roles = Database(settings).roles()?;
    for role in ["central_migrator", "central_runtime", "central_legacy"] {
        if !roles.split(',').any(|name| name == role) {
            missing.push(format!("database role {role}"));
        }
    }
    if !missing.is_empty() {
        return Err(Fail::new(format!(
            "the first push still needs\n{}",
            missing.join("\n")
        )));
    }
    let files = vec![
        settings.bin().join(SERVICE),
        settings.bin().join(WORKER),
        settings.bin().join(INSTALLER),
        settings.web_bin.join(WEB),
        settings.grants(),
        settings.deployed(),
        settings.own.join("installed.json"),
        settings.site.clone(),
        settings.site.with_extension("new"),
        settings.site.with_extension("old"),
    ];
    for file in &files {
        if !absent(file)? {
            return Err(Fail::new(format!(
                "the first push found an existing {}",
                file.display()
            )));
        }
    }
    for (name, contents) in UNITS {
        let path = Path::new(UNIT_DIR).join(name);
        if !absent(&path)? && fs::read(&path).during(name)? != contents {
            return Err(Fail::new(format!("the first push would replace {name}")));
        }
    }
    Ok(files)
}

pub fn install(files: &[PathBuf], apply: impl FnOnce() -> Result<Ended>) -> Result<Ended> {
    let mut created = Vec::new();
    let result = (|| {
        for (name, contents) in UNITS {
            let path = Path::new(UNIT_DIR).join(name);
            if absent(&path)? {
                let mut file = fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .mode(0o644)
                    .open(&path)
                    .during(name)?;
                created.push(path);
                file.write_all(contents)
                    .and_then(|()| file.sync_all())
                    .during(name)?;
            }
        }
        systemctl(&["daemon-reload"])?;
        systemctl(&["start", "central-picture.socket"])?;
        let ended = apply()?;
        if ended == Ended::Installed {
            systemctl(&[
                "enable",
                "baylee-central.service",
                "baylee-app-web.service",
                "central-picture.socket",
            ])?;
        }
        Ok(ended)
    })();
    if !matches!(result, Ok(Ended::Installed)) {
        let _ = systemctl(&[
            "stop",
            "baylee-app-web.service",
            "baylee-central.service",
            "central-picture.socket",
        ]);
        for path in &created {
            if let Some(name) = path.file_name().and_then(|s| s.to_str())
                && matches!(
                    name,
                    "baylee-central.service" | "central-picture.socket" | "baylee-app-web.service"
                )
            {
                let _ = systemctl(&["disable", name]);
            }
        }
        for file in files.iter().chain(&created) {
            let removed = if file.is_dir() {
                fs::remove_dir_all(file)
            } else {
                fs::remove_file(file)
            };
            if let Err(why) = removed
                && why.kind() != std::io::ErrorKind::NotFound
            {
                eprintln!("central-deploy: cannot clear {}: {why}", file.display());
            }
        }
        systemctl(&["daemon-reload"])?;
    }
    result
}
