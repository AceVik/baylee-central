//! The mails Central sends and the client that hands them to the mailer
//! (`docs/accounts/email.md`): a code that confirms an address, a reset code, a
//! notice to an address that was replaced or removed, and the notices to
//! the account's confirmed address that a reset was finished, that the
//! password was changed, an administrator made a reset code or a device was added.
//! Central speaks no
//! SMTP. A separate service on the same host, `baylee-mailer`, takes one
//! mail a request on loopback and delivers it; this crate reaches nothing
//! but that address.
//!
//! A mail holds an address and often a code, so nothing here prints one:
//! [`Mail`], [`Token`] and [`Client`] redact their Debug output, and
//! [`Outcome`] says what became of a mail without anything of it.
#![forbid(unsafe_code)]

mod client;
mod locale;
mod render;

pub use client::{Client, Token};
pub use locale::Lang;

use central_api::{email::MailCode, reset_code::ResetCode};
use zeroize::Zeroizing;

/// The longest sign-in name a mail names: the protocol's own bound.
const NAME_CHARS: usize = 24;

/// What became of a mail handed to the mailer. Nothing of the mail or of
/// the mailer's answer is in it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// The mailer took it and will deliver it; it is not delivered yet.
    Sent,
    /// A limit or a full queue refused it. Nothing was sent; later may work.
    Busy,
    /// The mailer refuses the address itself. Nothing was sent.
    Rejected,
    /// No answer, or one that says Central or the mailer is set up wrongly.
    /// Nothing is known to be sent.
    Unavailable,
}

/// Which of the mails a [`Mail`] is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum What {
    /// The code that confirms an address.
    Confirm,
    /// A reset code.
    Reset,
    /// The notice to an address another one replaced.
    Replaced,
    /// The notice to an address that was removed.
    Removed,
    /// The notice to the account's address that a reset code set a new
    /// password; `new_vault` when a new vault began with it.
    ResetDone {
        /// The data from before cannot be opened any more.
        new_vault: bool,
    },
    /// The notice to the account's address that its password was changed.
    PasswordChanged,
    /// The notice to the account's address that an administrator made a
    /// reset code for it. It carries no code.
    ResetIssued,
    /// The recovery code backup sent as a ZIP archive attachment.
    RecoveryBackup {
        /// Whether the archive was encrypted with a user password.
        encrypted: bool,
    },
    /// A single-use friend invitation link mailed to an optional recipient address.
    FriendInvite,
    /// A device can now sign in without the password.
    DeviceAdded,
}

/// What a mail carries besides its words.
enum Kind {
    Confirm {
        code: Zeroizing<String>,
        minutes: u32,
    },
    Reset {
        code: Zeroizing<String>,
        name: String,
        minutes: u32,
    },
    Replaced,
    Removed,
    ResetDone {
        new_vault: bool,
    },
    PasswordChanged,
    ResetIssued {
        hours: u32,
    },
    RecoveryBackup {
        handle: String,
        encrypted: bool,
        zip_base64: Zeroizing<String>,
    },
    FriendInvite {
        inviter: String,
        invite_code: Zeroizing<String>,
        note: Option<String>,
        days: u8,
    },
    DeviceAdded {
        label: String,
        when: String,
    },
}

/// One mail to one address. Names, device labels and greetings are untrusted
/// text. Debug says which mail it is and nothing more.
pub struct Mail {
    to: String,
    account: [u8; 16],
    lang: Lang,
    kind: Kind,
}

impl std::fmt::Debug for Mail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mail({:?}, [REDACTED])", self.what())
    }
}

impl Mail {
    /// The mail that carries `code` to `to`, an address that waits to be
    /// confirmed for `account`. `lang` is the tag the request asked in;
    /// `minutes` is how long the code lasts, which the mail says and after
    /// which the mailer no longer sends it.
    #[must_use]
    pub fn confirm(to: &str, account: [u8; 16], lang: &str, code: &MailCode, minutes: u32) -> Self {
        Self::new(
            to,
            account,
            lang,
            Kind::Confirm {
                code: code.display(),
                minutes,
            },
        )
    }

    /// The mail that carries the reset `code` for the account with the
    /// sign-in name `name` to its confirmed address `to`. Of `name` only
    /// the characters a sign-in name is made of are kept.
    #[must_use]
    pub fn reset(
        to: &str,
        account: [u8; 16],
        lang: &str,
        name: &str,
        code: &ResetCode,
        minutes: u32,
    ) -> Self {
        let name = name
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || "_.-".contains(*c))
            .take(NAME_CHARS)
            .collect();
        Self::new(
            to,
            account,
            lang,
            Kind::Reset {
                code: code.display(),
                name,
                minutes,
            },
        )
    }

    /// The notice to `to`, which was the address of `account` until
    /// another address was confirmed in its place.
    #[must_use]
    pub fn replaced(to: &str, account: [u8; 16], lang: &str) -> Self {
        Self::new(to, account, lang, Kind::Replaced)
    }

    /// The notice to `to`, which was the address of `account` until it was
    /// removed.
    #[must_use]
    pub fn removed(to: &str, account: [u8; 16], lang: &str) -> Self {
        Self::new(to, account, lang, Kind::Removed)
    }

    /// The notice to `to`, the confirmed address of `account`, that a
    /// reset code set a new password for it; `new_vault` when a new vault
    /// began and the data from before cannot be opened any more. It names
    /// no account.
    #[must_use]
    pub fn reset_done(to: &str, account: [u8; 16], lang: &str, new_vault: bool) -> Self {
        Self::new(to, account, lang, Kind::ResetDone { new_vault })
    }

    /// The notice to `to`, the confirmed address of `account`, that the
    /// account's password was changed. It names no account.
    #[must_use]
    pub fn password_changed(to: &str, account: [u8; 16], lang: &str) -> Self {
        Self::new(to, account, lang, Kind::PasswordChanged)
    }

    /// A notice to the account's confirmed address, with the device's
    /// bounded label and the store's UTC time. Neither goes in the subject.
    #[must_use]
    pub fn device_added(
        to: &str,
        account: [u8; 16],
        lang: &str,
        label: &str,
        when: String,
    ) -> Self {
        let label = central_api::device::label_from(label).unwrap_or_default();
        Self::new(to, account, lang, Kind::DeviceAdded { label, when })
    }

    /// The notice to `to`, the confirmed address of `account`, that an
    /// administrator made a reset code for it, which lasts `hours`. It
    /// carries no code and names no account.
    #[must_use]
    pub fn reset_issued(to: &str, account: [u8; 16], lang: &str, hours: u32) -> Self {
        Self::new(to, account, lang, Kind::ResetIssued { hours })
    }

    /// The mail carrying a ZIP backup (`zip_base64`, standard base64 of
    /// `baylee-recovery-code.zip`) of the recovery code for `account`,
    /// addressed to `to`. `handle` is cleaned for control characters and
    /// bounded before display; `encrypted` tells the recipient whether a
    /// user password protects the ZIP archive.
    #[must_use]
    pub fn recovery_backup(
        to: &str,
        account: [u8; 16],
        lang: &str,
        handle: &str,
        encrypted: bool,
        zip_base64: Zeroizing<String>,
    ) -> Self {
        let handle = handle
            .chars()
            .filter(|c| !c.is_control() && !"<>&\"'".contains(*c))
            .take(40)
            .collect();
        Self::new(
            to,
            account,
            lang,
            Kind::RecoveryBackup {
                handle,
                encrypted,
                zip_base64,
            },
        )
    }

    /// A single-use friend invitation mail from `inviter` containing
    /// `invite_code` (redacted in `Debug`), valid for `days` (`1..=14`) with
    /// optional greeting `note`.
    #[must_use]
    pub fn friend_invite(
        to: &str,
        account: [u8; 16],
        lang: &str,
        inviter: &str,
        invite_code: &str,
        note: Option<&str>,
        days: u8,
    ) -> Self {
        let inviter = inviter
            .chars()
            .filter(|c| !c.is_control() && !"<>&\"'".contains(*c))
            .take(40)
            .collect();
        let note = note
            .map(|text| {
                text.trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(central_api::social::MAX_INVITE_NOTE)
                    .collect::<String>()
            })
            .filter(|text| !text.is_empty());
        Self::new(
            to,
            account,
            lang,
            Kind::FriendInvite {
                inviter,
                invite_code: Zeroizing::new(invite_code.to_owned()),
                note,
                days: days.clamp(1, central_api::social::MAX_FRIEND_INVITE_DAYS),
            },
        )
    }

    /// The invite link code if this is a [`What::FriendInvite`] mail.
    #[cfg(test)]
    pub(crate) fn invite_code(&self) -> Option<&str> {
        match &self.kind {
            Kind::FriendInvite { invite_code, .. } => Some(invite_code.as_str()),
            Kind::Confirm { .. }
            | Kind::Reset { .. }
            | Kind::Replaced
            | Kind::Removed
            | Kind::ResetDone { .. }
            | Kind::PasswordChanged
            | Kind::DeviceAdded { .. }
            | Kind::ResetIssued { .. }
            | Kind::RecoveryBackup { .. } => None,
        }
    }

    fn new(to: &str, account: [u8; 16], lang: &str, kind: Kind) -> Self {
        Self {
            to: to.to_owned(),
            account,
            lang: Lang::from_tag(lang),
            kind,
        }
    }

    /// The address the mail goes to.
    #[must_use]
    pub fn to(&self) -> &str {
        &self.to
    }

    /// The account the mail is about, which the mailer's limit is counted
    /// for; no mail names it.
    #[must_use]
    pub const fn account(&self) -> [u8; 16] {
        self.account
    }

    /// The language it is written in.
    #[must_use]
    pub const fn lang(&self) -> Lang {
        self.lang
    }

    /// Which mail it is.
    #[must_use]
    pub const fn what(&self) -> What {
        match &self.kind {
            Kind::Confirm { .. } => What::Confirm,
            Kind::Reset { .. } => What::Reset,
            Kind::Replaced => What::Replaced,
            Kind::Removed => What::Removed,
            Kind::ResetDone { new_vault } => What::ResetDone {
                new_vault: *new_vault,
            },
            Kind::PasswordChanged => What::PasswordChanged,
            Kind::ResetIssued { .. } => What::ResetIssued,
            Kind::RecoveryBackup { encrypted, .. } => What::RecoveryBackup {
                encrypted: *encrypted,
            },
            Kind::FriendInvite { .. } => What::FriendInvite,
            Kind::DeviceAdded { .. } => What::DeviceAdded,
        }
    }

    /// The base64-encoded ZIP attachment, if this is a recovery-backup mail.
    pub(crate) fn attachment(&self) -> Option<&str> {
        match &self.kind {
            Kind::RecoveryBackup { zip_base64, .. } => Some(zip_base64.as_str()),
            Kind::Confirm { .. }
            | Kind::Reset { .. }
            | Kind::Replaced
            | Kind::Removed
            | Kind::ResetDone { .. }
            | Kind::PasswordChanged
            | Kind::DeviceAdded { .. }
            | Kind::ResetIssued { .. }
            | Kind::FriendInvite { .. } => None,
        }
    }

    /// The code it carries, as printed; a notice carries none.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        match &self.kind {
            Kind::Confirm { code, .. } | Kind::Reset { code, .. } => Some(code.as_str()),
            Kind::Replaced
            | Kind::Removed
            | Kind::ResetDone { .. }
            | Kind::PasswordChanged
            | Kind::DeviceAdded { .. }
            | Kind::ResetIssued { .. }
            | Kind::RecoveryBackup { .. }
            | Kind::FriendInvite { .. } => None,
        }
    }

    /// The seconds after which the mailer no longer sends the mail: the
    /// life of its code. A notice has none and waits its turn, the one of
    /// an administrator's code too: it tells of the code and carries none.
    #[must_use]
    pub const fn ttl_secs(&self) -> Option<u32> {
        match &self.kind {
            Kind::Confirm { minutes, .. } | Kind::Reset { minutes, .. } => {
                Some(minutes.saturating_mul(60))
            }
            Kind::Replaced
            | Kind::Removed
            | Kind::ResetDone { .. }
            | Kind::PasswordChanged
            | Kind::DeviceAdded { .. }
            | Kind::ResetIssued { .. }
            | Kind::RecoveryBackup { .. }
            | Kind::FriendInvite { .. } => None,
        }
    }
}

/// Whatever sends Central's mail. The identity service knows only this; the
/// deployed one is [`Client`], and tests put their own in its place.
pub trait Mailer: Send + Sync {
    /// Hand `mail` over, once, and say what became of it. This blocks for
    /// as long as the mailer takes to answer, a few seconds at most, so it
    /// is called off the asynchronous threads.
    fn send(&self, mail: &Mail) -> Outcome;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mails(code: &MailCode, reset: &ResetCode, account: [u8; 16]) -> [Mail; 11] {
        [
            Mail::confirm("player@example.org", account, "de", code, 15),
            Mail::reset("player@example.org", account, "fr", "player.one", reset, 60),
            Mail::replaced("player@example.org", account, "pt-br"),
            Mail::removed("player@example.org", account, "klingon"),
            Mail::reset_done("player@example.org", account, "ja", false),
            Mail::reset_done("player@example.org", account, "de", true),
            Mail::password_changed("player@example.org", account, "ko"),
            Mail::reset_issued("player@example.org", account, "zh-hant", 24),
            Mail::recovery_backup(
                "player@example.org",
                account,
                "es",
                "player#1234",
                true,
                Zeroizing::new("UEsDBA==".to_owned()),
            ),
            Mail::recovery_backup(
                "player@example.org",
                account,
                "it",
                "player#1234",
                false,
                Zeroizing::new("UEsDBAo=".to_owned()),
            ),
            Mail::friend_invite(
                "player@example.org",
                account,
                "ru",
                "Alice#1a2b",
                "AAAAAAAAAAAAAAAAAAAAAA",
                Some("Join us tonight!"),
                7,
            ),
        ]
    }

    #[test]
    fn a_mail_says_which_it_is_and_prints_nothing_else() {
        let code = MailCode::generate().unwrap();
        let reset = ResetCode::generate().unwrap();
        let account = [7; 16];
        let mails = sample_mails(&code, &reset, account);
        let what = [
            What::Confirm,
            What::Reset,
            What::Replaced,
            What::Removed,
            What::ResetDone { new_vault: false },
            What::ResetDone { new_vault: true },
            What::PasswordChanged,
            What::ResetIssued,
            What::RecoveryBackup { encrypted: true },
            What::RecoveryBackup { encrypted: false },
            What::FriendInvite,
        ];
        let ttl = [
            Some(900),
            Some(3600),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let lang = [
            Lang::De,
            Lang::Fr,
            Lang::PtBr,
            Lang::En,
            Lang::Ja,
            Lang::De,
            Lang::Ko,
            Lang::ZhHant,
            Lang::Es,
            Lang::It,
            Lang::Ru,
        ];
        for (index, mail) in mails.iter().enumerate() {
            assert_eq!(mail.what(), what[index]);
            assert_eq!(mail.ttl_secs(), ttl[index]);
            assert_eq!(mail.lang(), lang[index]);
            assert_eq!(mail.to(), "player@example.org");
            assert_eq!(mail.account(), account);
            let printed = format!("{mail:?}");
            for secret in [
                "player",
                "example",
                code.display().as_str(),
                reset.display().as_str(),
                "UEsDB",
                "AAAAAAAAAAAAAAAAAAAAAA",
                "Join us",
            ] {
                assert!(!printed.contains(secret), "{printed}");
            }
        }
        assert_eq!(mails[0].code(), Some(code.display().as_str()));
        assert_eq!(mails[1].code(), Some(reset.display().as_str()));
        assert_eq!(mails[10].invite_code(), Some("AAAAAAAAAAAAAAAAAAAAAA"));
        // A notice carries no code, the one of an administrator's code too.
        assert!(mails[2..].iter().all(|mail| mail.code().is_none()));
    }

    #[test]
    fn a_reset_mail_keeps_only_what_a_sign_in_name_is_made_of() {
        let reset = ResetCode::generate().unwrap();
        let mail = Mail::reset(
            "player@example.org",
            [7; 16],
            "en",
            "pla<b>yer\r\n one&\u{202e}x\u{e9}_.-0123456789abcdefghij",
            &reset,
            60,
        );
        let Kind::Reset { name, .. } = &mail.kind else {
            panic!("a reset mail");
        };
        assert_eq!(name, "plabyeronex_.-0123456789");
        assert_eq!(name.len(), NAME_CHARS);
    }
}
