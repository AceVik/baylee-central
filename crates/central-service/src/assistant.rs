//! The assistant's desk in the service (`docs/website/assistant-settings.md` §8,
//! "Reloading"): built at the start, given the stored settings then and
//! every five minutes after, and after every save by the administration
//! itself.

use central_api::admin::ai::draft::Reply;
use central_api::assistant::{
    self as api, Ask, Language, Offer, Tier,
    settings::{ProviderKey, Settings},
};
use central_assistant::{Desk, Fake, Outbound};
use central_identity::{AssistantConfiguration, AssistantDesk, AssistantDraftAsk, IdentityService};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// How often the desk reads the settings again: a save already hands them
/// over, so this only catches one made by another process or by hand.
const RELOAD: Duration = Duration::from_secs(300);

/// The desk: one that calls the provider over HTTPS, or, where the
/// development launcher asked for it, one that answers without a network.
pub(super) fn desk(fake: bool) -> Arc<dyn AssistantDesk> {
    let catalog = super::cards_ingest::oracle::configured();
    if fake {
        Arc::new(Development(catalog.map_or_else(
            || Desk::new(Fake),
            |c| Desk::with_catalog(Fake, c),
        )))
    } else {
        Arc::new(catalog.map_or_else(|| Desk::new(Outbound), |c| Desk::with_catalog(Outbound, c)))
    }
}

/// The development model, switched on with the default settings until an
/// administrator saves any (revision 0 is a row nobody saved), so a fresh
/// local stack offers the assistant at once. A saved row, switched off
/// included, is taken as it is. The key is a placeholder: the development
/// model sends nothing anywhere.
struct Development(Desk<Fake>);

/// The placeholder, within a key's bounds and nobody's key.
const PLACEHOLDER: &str = "development-model-sends-nothing";

impl AssistantDesk for Development {
    fn offer(&self, account: [u8; 16]) -> Offer {
        self.0.offer(account)
    }

    fn ask(&self, account: [u8; 16], tier: Tier, language: Language, ask: Ask) -> api::Response {
        self.0.ask(account, tier, language, ask)
    }

    fn poll(&self, account: [u8; 16], job: [u8; 16]) -> api::Response {
        self.0.poll(account, job)
    }

    fn cancel(&self, account: [u8; 16], job: [u8; 16]) -> api::Response {
        self.0.cancel(account, job)
    }

    fn draft(&self, account: [u8; 16], ask: AssistantDraftAsk) -> Reply {
        self.0.draft(account, ask)
    }

    fn poll_drafts(&self, account: [u8; 16], job: [u8; 16]) -> Reply {
        self.0.poll_drafts(account, job)
    }

    fn revision(&self) -> Option<i64> {
        self.0.revision()
    }

    fn configure(&self, configuration: AssistantConfiguration) {
        if configuration.revision != 0 {
            return self.0.configure(configuration);
        }
        self.0.configure(AssistantConfiguration {
            revision: 0,
            settings: Settings {
                enabled: true,
                ..Settings::default()
            },
            key: ProviderKey::new(PLACEHOLDER.to_owned()).ok(),
        });
    }
}

/// Hands the stored settings to the desk now and every [`RELOAD`] until
/// `stop` says so. A read that fails keeps what the desk holds and says so
/// in the log, with nothing of the settings in it.
pub(super) async fn run(identity: Arc<IdentityService>, mut stop: watch::Receiver<bool>) {
    while !*stop.borrow() {
        if identity.reload_assistant().await.is_err() {
            identity.warning(central_identity::ServiceEvent::AssistantReload);
            eprintln!(
                "central: the assistant's settings could not be read; the desk keeps what it holds"
            );
        }
        tokio::select! {
            _ = stop.wait_for(|value| *value) => break,
            () = tokio::time::sleep(RELOAD) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::assistant::Task;

    fn configuration(revision: i64, enabled: bool) -> AssistantConfiguration {
        AssistantConfiguration {
            revision,
            settings: Settings {
                enabled,
                ..Settings::default()
            },
            key: ProviderKey::new(PLACEHOLDER.to_owned()).ok(),
        }
    }

    #[test]
    fn the_development_model_is_on_until_settings_are_saved() {
        assert!(ProviderKey::new(PLACEHOLDER.to_owned()).is_ok());
        let desk = desk(true);
        assert_eq!(desk.offer([1; 16]), Offer::none());
        // nothing saved: on, with the defaults
        desk.configure(AssistantConfiguration {
            key: None,
            ..configuration(0, false)
        });
        let offer = desk.offer([1; 16]);
        assert_eq!(
            offer.tasks,
            [
                Task::Search,
                Task::Table,
                Task::Deck,
                Task::Room,
                Task::TableLoops,
                Task::GameLog,
                Task::BugReview,
                Task::RoomSteps,
            ]
        );
        assert_eq!(desk.revision(), Some(0));
        // saved, and switched off: off
        desk.configure(configuration(1, false));
        assert_eq!(desk.offer([1; 16]), Offer::none());
    }

    #[test]
    fn the_provider_s_desk_takes_nothing_it_was_not_given() {
        let desk = desk(false);
        desk.configure(AssistantConfiguration {
            key: None,
            ..configuration(0, false)
        });
        assert_eq!(desk.offer([1; 16]), Offer::none());
    }
}
