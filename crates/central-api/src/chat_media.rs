//! Sealed chat files. See docs/accounts/chat-media.md for the two binary frames.
use crate::Token;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Native PUT, one announcement followed by exactly the announced bytes.
pub const UPLOAD: &str = "/v1/chat-media/upload";
/// Native POST, file ID followed by the raw access secret.
pub const DOWNLOAD: &str = "/v1/chat-media/download";
/// Media type of sealed files and download requests.
pub const BINARY: &str = "application/octet-stream";
/// What is kept of a report's picture, or of the sheet of pictures that
/// stands for a video: a PNG of at most this many bytes.
pub const MAX_SHOWN: u32 = 2 << 20;
/// Its longest side in pixels.
pub const SHOWN_SIDE: u32 = 2_048;
/// Media type of a voluntary evidence upload, prefixed with its report ID.
pub const EVIDENCE: &str = "application/vnd.baylee.report-evidence";
/// Largest owner page.
pub const PAGE: usize = 100;
/// Smallest sealed file, including padding.
pub const MIN_FILE: u32 = 1024;
/// Live files and outstanding uploads per owner.
pub const ACCOUNT_FILES: u64 = 4096;
/// Hard bound for the binary reader.
pub const MAX_FILE: u32 = 64 * 1024 * 1024;
/// The longest any body may take. A reservation lives a minute longer.
pub const MAX_SECONDS: u32 = 240;
/// Bytes before the ciphertext.
pub const PREFIX: usize = 69;

/// The only media kinds. The byte is part of the binary contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Kind {
    /// Still picture.
    Picture = 1,
    /// Voice recording.
    Voice = 2,
    /// Video clip.
    Video = 3,
}

impl Kind {
    /// Read a binary kind.
    #[must_use]
    pub const fn read(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Picture),
            2 => Some(Self::Voice),
            3 => Some(Self::Video),
            _ => None,
        }
    }

    /// The fixed byte on disk and on the wire.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Picture => 1,
            Self::Voice => 2,
            Self::Video => 3,
        }
    }
}

/// Service bounds. Changing them does not change an existing file's expiry.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    /// Largest sealed picture.
    pub picture_bytes: u32,
    /// Largest sealed voice recording.
    pub voice_bytes: u32,
    /// Largest sealed video.
    pub video_bytes: u32,
    /// Starts per rolling hour per account.
    pub hourly: u32,
    /// Bytes held by one account.
    pub account_bytes: u64,
    /// Bytes held by everyone.
    pub store_bytes: u64,
    /// Simultaneous uploads by one account.
    pub account_uploads: u32,
    /// Simultaneous uploads by everyone.
    pub uploads: u32,
    /// Body deadline of a small file. [`Limits::patience`] adds to it by size.
    pub seconds: u32,
    /// Lifetime in periods of 24 hours.
    pub days: u32,
    /// Disk space to leave free.
    pub floor_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        const MIB: u32 = 1 << 20;
        Self {
            // A picture of 4096 pixels a side, or a minute of a moving one.
            picture_bytes: 8 * MIB,
            voice_bytes: 2 * MIB,
            // A minute at 4K, as the client codes it.
            video_bytes: 64 * MIB,
            hourly: 60,
            account_bytes: 512 << 20,
            store_bytes: 20 << 30,
            account_uploads: 2,
            uploads: 16,
            seconds: 60,
            days: 30,
            floor_bytes: 1 << 30,
        }
    }
}

impl Limits {
    /// Size in bytes for one kind.
    #[must_use]
    pub const fn maximum(self, kind: Kind) -> u32 {
        match kind {
            Kind::Picture => self.picture_bytes,
            Kind::Voice => self.voice_bytes,
            Kind::Video => self.video_bytes,
        }
    }

    /// How long a body of this size may take in all: a second more for every
    /// 128 KiB, so a line of one megabit a second still gets a picture through.
    #[must_use]
    pub fn patience(self, bytes: u32) -> Duration {
        let seconds = self.seconds.saturating_add(bytes / (128 << 10));
        Duration::from_secs(u64::from(seconds.min(MAX_SECONDS)))
    }

    /// Check the sealed length before asking the store for a reservation.
    #[must_use]
    pub fn allows(self, file: &Upload) -> bool {
        (MIN_FILE..=self.maximum(file.kind)).contains(&file.bytes)
    }

    /// Reject ambiguous zero limits and values outside the service's bounds.
    #[must_use]
    pub fn valid(self) -> bool {
        [self.picture_bytes, self.voice_bytes, self.video_bytes]
            .into_iter()
            .all(|n| (MIN_FILE..=MAX_FILE).contains(&n))
            && (1..=3600).contains(&self.hourly)
            && (1..=365).contains(&self.days)
            && (1..=60).contains(&self.seconds)
            && (1..=128).contains(&self.uploads)
            && (1..=128).contains(&self.account_uploads)
            && [self.account_bytes, self.store_bytes]
                .into_iter()
                .all(|n| (u64::from(MIN_FILE)..=1 << 50).contains(&n))
    }
}

/// The fixed prefix of a sealed upload.
#[derive(Clone, Copy)]
pub struct Upload {
    /// Sender's declaration.
    pub kind: Kind,
    /// Exact ciphertext length.
    pub bytes: u32,
    /// SHA-256 of those bytes.
    pub sha256: [u8; 32],
    /// SHA-256 of the independent secret.
    pub access: [u8; 32],
}

impl Upload {
    /// Encode the announcement.
    #[must_use]
    pub fn prefix(&self) -> [u8; PREFIX] {
        let mut out = [0; PREFIX];
        out[0] = self.kind.byte();
        out[1..5].copy_from_slice(&self.bytes.to_be_bytes());
        out[5..37].copy_from_slice(&self.sha256);
        out[37..].copy_from_slice(&self.access);
        out
    }

    /// Decode exactly the fixed prefix.
    #[must_use]
    pub fn read(input: &[u8; PREFIX]) -> Option<Self> {
        Some(Self {
            kind: Kind::read(input[0])?,
            bytes: u32::from_be_bytes(input[1..5].try_into().ok()?),
            sha256: input[5..37].try_into().ok()?,
            access: input[37..].try_into().ok()?,
        })
    }
}

/// Download body. The secret never goes in the URL or headers.
pub struct Download {
    /// Server-issued ID.
    pub id: [u8; 16],
    /// Independent per-file capability.
    pub secret: Token,
}

impl Download {
    /// The exact 48 bytes of the POST.
    #[must_use]
    pub fn body(&self) -> zeroize::Zeroizing<[u8; 48]> {
        let mut out = zeroize::Zeroizing::new([0; 48]);
        out[..16].copy_from_slice(&self.id);
        out[16..].copy_from_slice(self.secret.to_secret_bytes().as_slice());
        out
    }
}

/// Answer to a successful sealed upload.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stored {
    /// Database `UUIDv7`.
    pub id: [u8; 16],
    /// Unix seconds, exclusive.
    pub expires: i64,
}

/// One entry in the owner's listing.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// ID and expiry.
    pub stored: Stored,
    /// Sealed length.
    pub bytes: u32,
    /// Declared kind.
    pub kind: Kind,
}

/// Voluntary evidence. This announcement authorizes one opened copy.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    /// Exact length of the opened copy.
    pub bytes: u32,
    /// Digest of the opened copy.
    pub sha256: [u8; 32],
}

/// Native operations beside the two binary routes.
#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// The caller's live files and remaining room.
    List {
        /// Exclusive ID cursor, ascending.
        after: Option<[u8; 16]>,
    },
    /// Withdraw one of the caller's files for everyone.
    Delete {
        /// File ID.
        id: [u8; 16],
    },
    /// Report a delivery. An opened file requires a separate affirmative choice.
    Report {
        /// Cursor from the reporter's inbox.
        seq: u64,
        /// File ID.
        id: [u8; 16],
        /// Proof of access.
        secret: Token,
        /// Reporter's account of the incident.
        note: String,
        /// Only present after consent to share the opened copy.
        evidence: Option<Evidence>,
    },
}

/// Native answers.
#[derive(Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
pub enum Answer {
    /// One page of the owner's inventory.
    List {
        /// Live metadata only.
        files: Vec<File>,
        /// Another page begins after the last ID.
        more: bool,
        /// Remaining account and store allowance, in bytes.
        room: u64,
    },
    /// Owner deletion completed.
    Deleted,
    /// The report was filed.
    Reported {
        /// Prefix for a consented evidence upload.
        report: [u8; 16],
    },
}

/// One day's counts without identifiers.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// UTC calendar date.
    pub day: String,
    /// Declared kind.
    pub kind: Kind,
    /// Published files.
    pub uploads: u64,
    /// Declared uploads refused.
    pub refusals: u64,
}

/// Aggregate view for administrators.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    /// Number of live files.
    pub files: u64,
    /// Live bytes.
    pub bytes: u64,
    /// Room for new uploads.
    pub room: u64,
    /// Up to 30 UTC days.
    pub days: Vec<Day>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, decode, encode, wire};

    #[test]
    fn binary_frames_have_one_spelling_and_the_secret_never_prints() {
        let secret = Token::from_secret_bytes(zeroize::Zeroizing::new([42; 32]));
        let get = Download {
            id: [9; 16],
            secret,
        };
        assert_eq!(format!("{:?}", get.secret), "Token([REDACTED])");
        assert_eq!(&get.body()[..16], &[9; 16]);
        assert_eq!(&get.body()[16..], &[42; 32]);
        for kind in [Kind::Picture, Kind::Voice, Kind::Video] {
            let put = Upload {
                kind,
                bytes: 0x0102_0304,
                sha256: [5; 32],
                access: get.secret.digest(),
            };
            let mut prefix = put.prefix();
            assert_eq!(&prefix[1..5], &[1, 2, 3, 4]);
            assert_eq!(&prefix[5..37], &[5; 32]);
            assert_eq!(Upload::read(&prefix).unwrap().prefix(), prefix);
            for invalid in [0, 4, 255] {
                prefix[0] = invalid;
                assert!(Upload::read(&prefix).is_none());
            }
        }
    }

    #[test]
    fn settings_are_closed_and_positive() {
        let defaults: Limits = decode(b"{}").unwrap();
        assert!(defaults.valid());
        assert_eq!((defaults.days, defaults.seconds), (30, 60));
        for (field, maximum) in [
            ("days", 365),
            ("seconds", 60),
            ("hourly", 3600),
            ("uploads", 128),
            ("account_uploads", 128),
            ("picture_bytes", u64::from(MAX_FILE)),
            ("video_bytes", u64::from(MAX_FILE)),
            ("voice_bytes", u64::from(MAX_FILE)),
            ("account_bytes", 1 << 50),
            ("store_bytes", 1 << 50),
        ] {
            let minimum = if field.ends_with("_bytes") {
                u64::from(MIN_FILE)
            } else {
                1
            };
            for n in [0, minimum - 1, minimum, maximum, maximum + 1] {
                let limits: Limits = decode(format!(r#"{{"{field}":{n}}}"#).as_bytes()).unwrap();
                assert_eq!(limits.valid(), n == minimum || n == maximum);
            }
        }
        assert!(decode::<Limits>(br#"{"day":1}"#).is_err());
        for (bytes, seconds) in [
            (MIN_FILE, 60),
            (8 << 20, 124),
            (16 << 20, 188),
            (MAX_FILE, 240),
        ] {
            assert_eq!(defaults.patience(bytes).as_secs(), seconds);
        }
    }

    #[test]
    fn previous_readers_keep_the_same_requests() {
        // COMPAT(central-wire): only a new operation carries file metadata.
        #[derive(Deserialize)]
        #[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
        enum Previous {
            SessionStatus,
        }
        let old = encode(&wire::Request::SessionStatus).unwrap();
        assert!(matches!(
            decode::<Previous>(&old),
            Ok(Previous::SessionStatus)
        ));
        let request = wire::Request::ChatMedia {
            request: Request::List { after: None },
        };
        let new = encode(&request).unwrap();
        assert_eq!(decode::<Previous>(&new).err(), Some(Error::Rejected));
        assert!(matches!(
            decode::<wire::Request>(&new),
            Ok(wire::Request::ChatMedia { .. })
        ));
        assert!(
            decode::<wire::Request>(
                br#"{"operation":"chat_media","request":{"action":"list","after":null,"owner":1}}"#
            )
            .is_err()
        );
        assert!(decode::<Kind>(br#""animation""#).is_err());
    }
}
