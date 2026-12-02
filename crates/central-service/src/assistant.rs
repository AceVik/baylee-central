//! The assistant's desk in the service (`docs/assistant.md` §8,
//! "Reloading"): built at the start, given the stored settings then and
//! every five minutes after, and after every save by the administration
//! itself.

use central_assistant::{Desk, Fake, Outbound};
use central_identity::{AssistantDesk, IdentityService};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// How often the desk reads the settings again: a save already hands them
/// over, so this only catches one made by another process or by hand.
const RELOAD: Duration = Duration::from_secs(300);

/// The desk: one that calls the provider over HTTPS, or, where the
/// development launcher asked for it, one that answers without a network.
pub(super) fn desk(fake: bool) -> Arc<dyn AssistantDesk> {
    if fake {
        Arc::new(Desk::new(Fake))
    } else {
        Arc::new(Desk::new(Outbound))
    }
}

/// Hands the stored settings to the desk now and every [`RELOAD`] until
/// `stop` says so. A read that fails keeps what the desk holds and says so
/// in the log, with nothing of the settings in it.
pub(super) async fn run(identity: Arc<IdentityService>, mut stop: watch::Receiver<bool>) {
    while !*stop.borrow() {
        if identity.reload_assistant().await.is_err() {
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
