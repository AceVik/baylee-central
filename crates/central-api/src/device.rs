//! Signing in with a device's own key
//! (`docs/accounts/device-sign-in.md`): what an account's holder sees of
//! the devices it is turned on for.
//!
//! A device keeps a secret that only its system's check of a finger or a face
//! releases. Central knows the public half of the key made from it, a label and
//! the platform. No request carries the secret, and none says anything of the
//! finger or the face.
use crate::Error;
use serde::{Deserialize, Serialize};

/// The longest label of a device, in bytes.
pub const MAX_LABEL: usize = 64;
/// Devices one account may have at once.
pub const PER_ACCOUNT: usize = 5;
/// Days a device may go unused before Central removes it.
pub const UNUSED_DAYS: u16 = 90;
/// Minutes the password proof of a session may be old when it adds a device.
pub const PROOF_MINUTES: u8 = 10;
/// Seconds a challenge may be answered in.
pub const CHALLENGE_SECONDS: u8 = 60;

/// What kind of system a device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevicePlatform {
    /// Android.
    Android,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
    /// Any other, and one this build does not know: a list a later Central
    /// answers stays readable.
    #[serde(other)]
    Other,
}

impl DevicePlatform {
    /// Stable database representation.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Android => "android",
            Self::Macos => "macos",
            Self::Windows => "windows",
            Self::Other => "other",
        }
    }

    /// The platform of a database value.
    #[must_use]
    pub fn read(text: &str) -> Self {
        match text {
            "android" => Self::Android,
            "macos" => Self::Macos,
            "windows" => Self::Windows,
            _ => Self::Other,
        }
    }
}

/// One device that may sign in to the account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceInfo {
    /// What [`crate::owner::OwnerRequest::RemoveDevice`] names it by.
    pub id: [u8; 16],
    /// What its holder calls it: untrusted text, shown to nobody else.
    pub label: String,
    /// Its system.
    pub platform: DevicePlatform,
    /// When it was added, in Unix seconds.
    pub added_at: i64,
    /// When it last signed in, in Unix seconds, if it did.
    pub last_used_at: Option<i64>,
}

/// Check a device's label: 1 to [`MAX_LABEL`] bytes of
/// [`crate::gateway::shown_char`]s without surrounding space.
///
/// # Errors
/// `Rejected` for any other.
pub fn label(text: &str) -> Result<&str, Error> {
    if text.is_empty()
        || text.len() > MAX_LABEL
        || text.trim() != text
        || !text.chars().all(crate::gateway::shown_char)
    {
        return Err(Error::Rejected);
    }
    Ok(text)
}

/// A label [`label`] takes, made from the name a system gives a device: what may
/// not be shown is left out and the rest is cut to its length. `None` when
/// nothing is left.
#[must_use]
pub fn label_from(name: &str) -> Option<String> {
    let mut text = String::new();
    for c in name
        .trim()
        .chars()
        .filter(|c| crate::gateway::shown_char(*c))
    {
        if text.len() + c.len_utf8() > MAX_LABEL {
            break;
        }
        text.push(c);
    }
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        SignedToken,
        owner::{OwnerAnswer, OwnerRequest},
        wire::{Identity, Request, Response},
    };
    use zeroize::Zeroizing;

    fn ones(count: usize, value: u8) -> String {
        format!("[{}]", vec![value.to_string(); count].join(","))
    }

    /// The exact JSON both repositories build against.
    #[test]
    fn the_requests_have_the_agreed_shapes() {
        for (request, expected) in [
            (
                Request::DeviceEnroll {
                    public_key: vec![1; 32],
                    label: "A phone".into(),
                    platform: DevicePlatform::Android,
                },
                format!(
                    r#"{{"operation":"device_enroll","public_key":{},"label":"A phone","platform":"android"}}"#,
                    ones(32, 1)
                ),
            ),
            (
                Request::DeviceChallenge { device: [2; 16] },
                format!(
                    r#"{{"operation":"device_challenge","device":{}}}"#,
                    ones(16, 2)
                ),
            ),
            (
                Request::DeviceLogin {
                    device: [2; 16],
                    nonce: vec![3; 32],
                    signature: vec![4; 64],
                },
                format!(
                    r#"{{"operation":"device_login","device":{},"nonce":{},"signature":{}}}"#,
                    ones(16, 2),
                    ones(32, 3),
                    ones(64, 4)
                ),
            ),
            (
                Request::Owner {
                    request: OwnerRequest::Devices {},
                },
                r#"{"operation":"owner","request":{"action":"devices"}}"#.to_owned(),
            ),
            (
                Request::Owner {
                    request: OwnerRequest::RemoveDevice { device: [2; 16] },
                },
                format!(
                    r#"{{"operation":"owner","request":{{"action":"remove_device","device":{}}}}}"#,
                    ones(16, 2)
                ),
            ),
            (
                Request::Owner {
                    request: OwnerRequest::RemoveDevices {},
                },
                r#"{"operation":"owner","request":{"action":"remove_devices"}}"#.to_owned(),
            ),
        ] {
            let text = String::from_utf8(crate::encode(&request).unwrap()).unwrap();
            assert_eq!(text, expected);
            let again: Request = crate::decode(expected.as_bytes()).unwrap();
            assert_eq!(crate::encode(&again).unwrap(), expected.as_bytes());
            let more = expected.replacen('{', r#"{"another":1,"#, 1);
            assert!(crate::decode::<Request>(more.as_bytes()).is_err(), "{more}");
        }
    }

    #[test]
    fn the_answers_have_the_agreed_shapes() {
        let identity = Identity {
            account: [3; 16],
            epoch: 1,
        };
        let who = format!(r#""identity":{{"account":{},"epoch":1}}"#, ones(16, 3));
        for (answer, expected) in [
            (
                Response::DeviceEnrolled {
                    device: [2; 16],
                    identity,
                    half: vec![5; 32],
                },
                format!(
                    r#"{{"result":"device_enrolled","device":{},{who},"half":{}}}"#,
                    ones(16, 2),
                    ones(32, 5)
                ),
            ),
            (
                Response::DeviceChallenge { nonce: vec![6; 32] },
                format!(r#"{{"result":"device_challenge","nonce":{}}}"#, ones(32, 6)),
            ),
            (
                Response::DeviceSession {
                    token: SignedToken::new(Zeroizing::new("a.b.c".to_owned())).unwrap(),
                    identity,
                    username: "person".into(),
                    display_name: None,
                    tag: Some(7),
                    half: vec![5; 32],
                    expires_at: 9,
                },
                format!(
                    r#"{{"result":"device_session","token":"a.b.c",{who},"username":"person","display_name":null,"tag":7,"half":{},"expires_at":9}}"#,
                    ones(32, 5)
                ),
            ),
            (
                Response::Owner {
                    answer: OwnerAnswer::Devices {
                        devices: vec![DeviceInfo {
                            id: [2; 16],
                            label: "A phone".into(),
                            platform: DevicePlatform::Android,
                            added_at: 8,
                            last_used_at: None,
                        }],
                    },
                },
                format!(
                    r#"{{"result":"owner","answer":{{"answer":"devices","devices":[{{"id":{},"label":"A phone","platform":"android","added_at":8,"last_used_at":null}}]}}}}"#,
                    ones(16, 2)
                ),
            ),
        ] {
            assert_eq!(
                String::from_utf8(crate::encode(&answer).unwrap()).unwrap(),
                expected
            );
            assert!(crate::decode::<Response>(expected.as_bytes()).is_ok());
        }
    }

    /// The answers a client from before devices reads of a session one made, as such
    /// a client was built: frozen, and refusing any field it does not know.
    #[derive(Deserialize)]
    #[serde(tag = "result", rename_all = "snake_case", deny_unknown_fields)]
    #[allow(dead_code)] // only decoded, never read
    enum Earlier {
        SessionStatus {
            identity: Identity,
            expires_at: i64,
            migration_closed: bool,
        },
        AccountSummary {
            identity: Identity,
            username: String,
            display_name: Option<String>,
            tag: Option<u32>,
            source: crate::wire::AccountSource,
            recovery: bool,
            admin: bool,
            signed_in_at: i64,
            expires_at: i64,
        },
        Owner {
            answer: EarlierOwner,
        },
        ProveAgain {},
    }

    #[derive(Deserialize)]
    #[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
    #[allow(dead_code)] // only decoded, never read
    enum EarlierOwner {
        Sessions { sessions: Vec<EarlierSession> },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[allow(dead_code)] // only decoded, never read
    struct EarlierSession {
        kind: crate::owner::SessionKind,
        current: bool,
        signed_in_at: i64,
        expires_at: i64,
        gateways: Vec<String>,
    }

    #[test]
    fn an_earlier_client_reads_every_answer_it_asks_for() {
        let identity = Identity {
            account: [3; 16],
            epoch: 1,
        };
        for answer in [
            Response::SessionStatus {
                identity,
                expires_at: 9,
                migration_closed: true,
            },
            Response::AccountSummary {
                identity,
                username: "person".into(),
                display_name: None,
                tag: None,
                source: crate::wire::AccountSource::Registered,
                recovery: true,
                admin: false,
                signed_in_at: 0,
                expires_at: 9,
            },
            Response::Owner {
                answer: OwnerAnswer::Sessions {
                    sessions: vec![crate::owner::SessionInfo {
                        kind: crate::owner::SessionKind::Native,
                        current: true,
                        signed_in_at: 8,
                        expires_at: 9,
                        gateways: vec!["https://gateway.example".into()],
                    }],
                },
            },
            Response::ProveAgain {},
        ] {
            let bytes = crate::encode(&answer).unwrap();
            assert!(
                crate::decode::<Earlier>(&bytes).is_ok(),
                "{}",
                String::from_utf8_lossy(&bytes)
            );
        }
    }

    #[test]
    fn a_label_is_short_and_shows_what_it_says() {
        for good in ["Pixel", "Käthes Mac", "x", &"a".repeat(64)] {
            assert_eq!(label(good), Ok(good));
            assert_eq!(label_from(good).as_deref(), Some(good));
        }
        for bad in [
            "",
            " ",
            " Pixel",
            "Pixel ",
            "a\u{0}b",
            "a\nb",
            "a\u{202E}b",
            &"a".repeat(65),
        ] {
            assert_eq!(label(bad), Err(Error::Rejected), "{bad:?}");
            if let Some(made) = label_from(bad) {
                assert_eq!(label(&made), Ok(made.as_str()), "{bad:?}");
            }
        }
        assert_eq!(label_from(" \u{202E}\n "), None);
        // cut between characters, never within one, and no space left at the end
        let made = label_from(&format!("{} {}", "ä".repeat(31), "ß".repeat(9))).unwrap();
        assert_eq!(made, "ä".repeat(31));
    }

    #[test]
    fn a_platform_this_build_does_not_know_is_another_one() {
        for (text, platform) in [
            ("android", DevicePlatform::Android),
            ("macos", DevicePlatform::Macos),
            ("windows", DevicePlatform::Windows),
            ("other", DevicePlatform::Other),
        ] {
            assert_eq!(platform.as_str(), text);
            assert_eq!(DevicePlatform::read(text), platform);
            let wire = format!("\"{text}\"");
            assert_eq!(serde_json::to_string(&platform).unwrap(), wire);
            assert_eq!(
                serde_json::from_str::<DevicePlatform>(&wire).unwrap(),
                platform
            );
        }
        assert_eq!(
            serde_json::from_str::<DevicePlatform>("\"a_later_one\"").unwrap(),
            DevicePlatform::Other
        );
        assert!(serde_json::from_str::<DevicePlatform>("3").is_err());
    }
}
