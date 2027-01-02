//! Keep finite event codes only. No raw log message, address, name or input is accepted.
use super::{Error, IdentityService};
use central_api::admin::client::Status;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|t| i64::try_from(t.as_secs()).ok())
        .unwrap_or_default()
}

fn day() -> String {
    let (year, month, date) = central_api::profile::utc_date_from_unix_secs(now());
    format!("{year:04}-{month:02}-{date:02}")
}

type MailCounts = Arc<Mutex<BTreeMap<(String, &'static str), (u64, u64)>>>;
struct CountingMailer {
    mailer: Arc<dyn central_mail::Mailer>,
    counts: MailCounts,
}

impl central_mail::Mailer for CountingMailer {
    fn send(&self, mail: &central_mail::Mail) -> central_mail::Outcome {
        use central_mail::{Outcome, What};
        let kind = match mail.what() {
            What::Confirm => "confirm",
            What::Reset => "reset",
            What::Replaced => "replaced",
            What::Removed => "removed",
            What::ResetDone { .. } => "reset_done",
            What::PasswordChanged => "password_changed",
            What::ResetIssued => "reset_issued",
            What::RecoveryBackup { .. } => "recovery_backup",
            What::FriendInvite => "friend_invite",
            What::DeviceAdded => "device_added",
        };
        let outcome = self.mailer.send(mail);
        if let Ok(mut counts) = self.counts.lock() {
            let (sent, refused) = counts.entry((day(), kind)).or_default();
            if outcome == Outcome::Sent {
                *sent = sent.saturating_add(1);
            } else {
                *refused = refused.saturating_add(1);
            }
            while counts.len() > 310 {
                counts.pop_first();
            }
        }
        outcome
    }
}

/// Operational warnings carried to the administration. No event accepts free text.
#[derive(Clone, Copy)]
pub enum ServiceEvent {
    /// A gateway did not acknowledge a revocation.
    RevocationDelivery,
    /// The revocation sweep did not complete.
    RevocationSweep,
    /// Settings could not be refreshed.
    AssistantReload,
    /// Failed to hand mail over.
    MailFailed,
    /// Reset mail budget exhausted.
    MailHeld,
    /// The Telegram bot is unavailable.
    TelegramUnavailable,
    /// Delivery could not be recorded.
    TelegramReceipt,
    /// Push delivery could not be recorded.
    PushReceipt,
}

pub(super) struct Diagnostics {
    mail: MailCounts,
    assistant: Mutex<BTreeMap<String, (u32, u32)>>,
    since: i64,
    settings: BTreeMap<String, String>,
    version: String,
    recent: Mutex<VecDeque<String>>,
}
impl Diagnostics {
    pub(super) fn new() -> Self {
        Self {
            since: now(),
            mail: Arc::default(),
            assistant: Mutex::default(),
            settings: BTreeMap::new(),
            version: env!("CARGO_PKG_VERSION").into(),
            recent: Mutex::default(),
        }
    }
    pub(super) fn mailer(
        &self,
        mailer: Arc<dyn central_mail::Mailer>,
    ) -> Arc<dyn central_mail::Mailer> {
        Arc::new(CountingMailer {
            mailer,
            counts: self.mail.clone(),
        })
    }
    pub(super) fn assistant(&self, usage: Option<central_api::assistant::settings::Usage>) {
        if let Some(usage) = usage
            && let Ok(mut days) = self.assistant.lock()
        {
            let counts = days.entry(day()).or_default();
            counts.0 = counts.0.max(usage.today);
            counts.1 = counts.1.max(usage.accounts);
            while days.len() > 31 {
                days.pop_first();
            }
        }
    }
    pub(super) fn record<T>(&self, result: &Result<T, Error>) {
        let code = match result {
            Err(Error::Unavailable) => "error unavailable",
            Err(Error::Busy) => "warning busy",
            _ => return,
        };
        self.append(code);
    }
    fn append(&self, code: &'static str) {
        if let Ok(mut events) = self.recent.lock() {
            if events.len() >= 64 {
                events.pop_front();
            }
            events.push_back(format!("{} {code}", now()));
        }
    }
    pub(super) fn fill(&self, status: &mut Status) -> Result<(), Error> {
        status.mail = self
            .mail
            .lock()
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(|((date, kind), (sent, refused))| {
                (date.clone(), (*kind).to_owned(), *sent, *refused)
            })
            .collect();
        status.assistant = self
            .assistant
            .lock()
            .map_err(|_| Error::Unavailable)?
            .iter()
            .map(|(date, (asks, accounts))| (date.clone(), *asks, *accounts))
            .collect();
        status.started_at = self.since;
        status.version.clone_from(&self.version);
        status.settings.clone_from(&self.settings);
        status.events = self
            .recent
            .lock()
            .map_err(|_| Error::Unavailable)?
            .iter()
            .cloned()
            .collect();
        Ok(())
    }
}

impl IdentityService {
    /// Add a warning from a background worker without storing any of its input.
    pub fn warning(&self, event: ServiceEvent) {
        self.diagnostics.append(match event {
            ServiceEvent::RevocationDelivery => "warning revocation delivery",
            ServiceEvent::RevocationSweep => "warning revocation sweep",
            ServiceEvent::AssistantReload => "warning assistant reload",
            ServiceEvent::MailFailed => "warning mail delivery",
            ServiceEvent::MailHeld => "warning mail limit",
            ServiceEvent::TelegramUnavailable => "warning telegram unavailable",
            ServiceEvent::TelegramReceipt => "warning telegram receipt",
            ServiceEvent::PushReceipt => "warning push receipt",
        });
    }

    /// Accept only on/off switches and the presence of configured sections.
    #[must_use]
    pub fn with_service_info(
        mut self,
        version: &'static str,
        deployment: Option<central_api::Deployment>,
        flags: &[(&'static str, bool)],
        sections: &[(&'static str, bool)],
    ) -> Self {
        version.clone_into(&mut self.diagnostics.version);
        self.diagnostics.settings.insert(
            "deployment".into(),
            deployment
                .map_or("development", central_api::Deployment::name)
                .into(),
        );
        self.diagnostics.configure(flags, sections);
        self
    }
}

impl Diagnostics {
    fn configure(&mut self, flags: &[(&str, bool)], sections: &[(&str, bool)]) {
        for &(name, value) in flags {
            if matches!(
                name,
                "about_you"
                    | "admin_ranked_players"
                    | "ranked_table_decks"
                    | "web_play"
                    | "web_play_referrer"
            ) {
                self.settings.insert(name.into(), value.to_string());
            }
        }
        for &(name, set) in sections {
            if set
                && matches!(
                    name,
                    "database"
                        | "mcp"
                        | "listen"
                        | "bridge"
                        | "opaque_setup"
                        | "token_keys"
                        | "official_address"
                        | "call_relay"
                        | "browser"
                        | "page"
                        | "countries"
                        | "tower_origin"
                        | "legacy"
                        | "mail"
                        | "funding"
                        | "pictures"
                        | "telegram"
                        | "push"
                )
            {
                self.settings.insert(name.into(), "set".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_switches_and_fixed_diagnostics_are_visible() {
        let mut d = Diagnostics::new();
        d.configure(
            &[("accidental", true), ("web_play", false)],
            &[("mail", true), ("unknown", true), ("push", false)],
        );
        for _ in 0..65 {
            d.record::<()>(&Err(Error::Busy));
        }
        d.record::<()>(&Err(Error::Unavailable));
        d.record::<()>(&Err(Error::Rejected));
        let mut shown = Status::default();
        d.fill(&mut shown).unwrap();
        assert_eq!(shown.settings.len(), 2);
        assert_eq!(shown.settings["web_play"], "false");
        assert_eq!(shown.settings["mail"], "set");
        assert_eq!(shown.events.len(), 64);
        assert!(
            shown
                .events
                .iter()
                .all(|e| e.ends_with("warning busy") || e.ends_with("error unavailable"))
        );
        assert!(
            shown
                .events
                .iter()
                .any(|e| e.ends_with("error unavailable"))
        );
    }
}
