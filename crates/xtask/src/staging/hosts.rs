//! The same two machines and key as Baylee. Only the checkout is Central's.
use super::remote::Host;
use crate::fail::{Fail, OrFail, Result};

/// Central's folder in Baylee's, which puts nothing of its own under this name.
const CENTRAL: &str = "central";
const BAYLEE: &str = "/var/lib/baylee-staging/build";

#[derive(Debug)]
pub(super) struct Hosts {
    pub builder: Host,
    pub machine: Host,
    pub dir: String,
    pub key: String,
}

impl Hosts {
    pub fn read() -> Result<Self> {
        let home = std::env::home_dir().or_fail("no home directory")?;
        let text = std::fs::read_to_string(home.join(".config/baylee/staging.toml"))
            .or_fail("name builder and machine in ~/.config/baylee/staging.toml (docs/operations/staging.md)")?;
        Self::parse(&text)
    }

    fn parse(text: &str) -> Result<Self> {
        let (mut builder, mut machine, mut baylee, mut central) = (None, None, None, None);
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || {
                Fail::new(format!(
                    "staging.toml line {} needs name = \"value\"",
                    index + 1
                ))
            };
            let (key, rest) = line.split_once('=').ok_or_else(bad)?;
            let (value, after) = rest
                .trim()
                .strip_prefix('"')
                .and_then(|s| s.split_once('"'))
                .ok_or_else(bad)?;
            if !after.trim().is_empty() && !after.trim().starts_with('#') {
                return Err(bad());
            }
            let field = match key.trim() {
                "builder" => &mut builder,
                "machine" => &mut machine,
                "build_dir" => &mut baylee,
                "central_build_dir" => &mut central,
                // Baylee's own tool reads these from the same file.
                "client_key" | "client_target" => continue,
                _ => {
                    return Err(Fail::new(format!(
                        "unknown staging.toml setting on line {}",
                        index + 1
                    )));
                }
            };
            if field.replace(value).is_some() {
                return Err(Fail::new(format!("{} is named twice", key.trim())));
            }
        }
        let other = baylee.unwrap_or(BAYLEE);
        let within = format!("{other}/{CENTRAL}");
        let dir = central.unwrap_or(&within);
        let folder = |s: &str| {
            s.strip_prefix('/')
                .is_some_and(|s| s.contains('/') && central_package::manifest::plain_path(s))
        };
        if !folder(dir)
            || !folder(other)
            || nested(other, dir)
            || (nested(dir, other) && dir != within)
        {
            return Err(Fail::new(
                "central_build_dir and build_dir must be separate absolute folders",
            ));
        }
        Ok(Self {
            builder: Host::new("builder", builder.or_fail("builder is missing")?)?,
            machine: Host::new("machine", machine.or_fail("machine is missing")?)?.rooted(),
            dir: dir.into(),
            key: format!("{other}/keys/staging.key"),
        })
    }
}

fn nested(a: &str, b: &str) -> bool {
    std::path::Path::new(a).starts_with(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BOTH: &str = "builder=\"user@builder\" # builds\nmachine = \"user@machine\"\n";

    #[test]
    fn one_key_and_separate_folders() {
        let hosts = Hosts::parse(BOTH).unwrap();
        assert_eq!(hosts.dir, format!("{BAYLEE}/central"));
        assert_eq!(hosts.key, format!("{BAYLEE}/keys/staging.key"));
        let hosts = Hosts::parse(&format!("{BOTH}build_dir=\"/srv/baylee\"")).unwrap();
        assert_eq!(hosts.dir, "/srv/baylee/central");
        let custom = format!("{BOTH}build_dir=\"/srv/baylee\"\ncentral_build_dir=\"/srv/central\"");
        let hosts = Hosts::parse(&custom).unwrap();
        assert_eq!(hosts.dir, "/srv/central");
        assert_eq!(hosts.key, "/srv/baylee/keys/staging.key");
        let shared = format!("{BOTH}client_key=\"AZVh\"\nclient_target=\"client-target\"");
        assert!(Hosts::parse(&shared).is_ok());
        for bad in [
            "central_build_dir=\"/srv/..\"",
            "machine=\"a@b\"",
            "other=\"x\"",
            "builder=x",
            "central_build_dir=\"/srv\"",
            "central_build_dir=\"/var/lib/baylee-staging/build/src\"",
        ] {
            assert!(Hosts::parse(&format!("{BOTH}{bad}")).is_err());
        }
    }
}
