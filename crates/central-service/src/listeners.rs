//! The account listener and, when configured, the browser listener and the
//! page's, run together: one signal stops all, and one stopping stops the
//! others.
use std::future::Future;
use tokio::sync::watch;

/// The bound listeners of one service.
pub(super) struct Listeners {
    /// The installed client's and the gateways'.
    pub(super) account: central_http::DevelopmentServer,
    /// The website's, at its origin.
    pub(super) browser: Option<(central_http::DevelopmentServer, central_http::BrowserOrigin)>,
    /// Baylee's own page's (`docs/accounts/page-sign-in.md`).
    pub(super) page: Option<central_http::DevelopmentServer>,
}

/// Build the application surfaces from one registration and one authority.
/// Boxing each network future bounds the supervisor's stack on all platforms.
pub(super) async fn accounts(
    listeners: Listeners,
    mut mcp: central_http::McpConfig,
    identity: std::sync::Arc<central_identity::IdentityService>,
    endpoint: &central_api::Endpoint,
    stop: &watch::Sender<bool>,
    signal: impl Future<Output = ()>,
) -> std::io::Result<()> {
    let Listeners {
        account,
        browser,
        page,
    } = listeners;
    let consent = mcp.bind_consent(browser.as_ref().map(|(_, site)| site))?;
    let native = Box::pin(account.with_mcp(mcp).run_with_identity(
        endpoint,
        identity.clone(),
        stopped(stop),
    ));
    let browser = browser.map(|(browser, site)| {
        Box::pin(
            browser
                .with_mcp(consent)
                .run_browser(identity.clone(), site, stopped(stop)),
        )
    });
    let page = page.map(|page| Box::pin(page.run_page(endpoint, identity, stopped(stop))));
    together(stop, native, browser, page, signal).await
}

/// Resolves once `stop` says so.
pub(super) fn stopped(stop: &watch::Sender<bool>) -> impl Future<Output = ()> + use<> {
    let mut stopping = stop.subscribe();
    async move {
        let _ = stopping.wait_for(|stopped| *stopped).await;
    }
}

/// Run the account listener and, when configured, the browser listener and the
/// page's until `signal` resolves or one of them stops; then stop the others
/// too. All are built to stop on [`stopped`] of the same `stop`.
pub(super) async fn together(
    stop: &watch::Sender<bool>,
    native: impl Future<Output = std::io::Result<()>>,
    browser: Option<impl Future<Output = std::io::Result<()>>>,
    page: Option<impl Future<Output = std::io::Result<()>>>,
    signal: impl Future<Output = ()>,
) -> std::io::Result<()> {
    let either = stopped(stop);
    let signal = async {
        tokio::select! {
            () = signal => {}
            () = either => {}
        }
        stop.send_replace(true);
    };
    let ((), native, browser, page) = tokio::join!(
        signal,
        ending_all(stop, Some(native)),
        ending_all(stop, browser),
        ending_all(stop, page)
    );
    native.and(browser).and(page)
}

/// `listener`, whose end stops the others; without one, nothing.
async fn ending_all(
    stop: &watch::Sender<bool>,
    listener: Option<impl Future<Output = std::io::Result<()>>>,
) -> std::io::Result<()> {
    let Some(listener) = listener else {
        return Ok(());
    };
    let result = listener.await;
    stop.send_replace(true);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };
    use tokio::time::timeout;

    fn listener(
        stop: &watch::Sender<bool>,
        done: &AtomicBool,
    ) -> impl Future<Output = std::io::Result<()>> {
        let stopping = stopped(stop);
        async move {
            stopping.await;
            done.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_signal_stops_every_listener() {
        let (stop, _) = watch::channel(false);
        let (native, browser) = (AtomicBool::new(false), AtomicBool::new(false));
        let page = AtomicBool::new(false);
        let signalled = AtomicBool::new(false);
        let signal = async {
            tokio::task::yield_now().await;
            signalled.store(true, Ordering::SeqCst);
        };
        let result = timeout(
            Duration::from_secs(5),
            together(
                &stop,
                listener(&stop, &native),
                Some(listener(&stop, &browser)),
                Some(listener(&stop, &page)),
                signal,
            ),
        )
        .await
        .unwrap();
        assert!(result.is_ok());
        assert!(signalled.load(Ordering::SeqCst));
        assert!(
            [native, browser, page]
                .iter()
                .all(|done| done.load(Ordering::SeqCst))
        );
    }

    #[tokio::test]
    async fn a_listener_that_fails_stops_the_others() {
        for fails in 0..3 {
            let (stop, _) = watch::channel(false);
            let others: [_; 3] = std::array::from_fn(|_| AtomicBool::new(false));
            let one = |which: usize| {
                let running = listener(&stop, &others[which]);
                async move {
                    if which == fails {
                        return Err(std::io::Error::other("synthetic listener failure"));
                    }
                    running.await
                }
            };
            let result = timeout(
                Duration::from_secs(5),
                together(
                    &stop,
                    one(0),
                    Some(one(1)),
                    Some(one(2)),
                    std::future::pending(),
                ),
            )
            .await;
            assert!(result.unwrap().is_err(), "{fails}");
            for (which, other) in others.iter().enumerate() {
                assert_eq!(other.load(Ordering::SeqCst), which != fails, "{fails}");
            }
        }
    }

    #[tokio::test]
    async fn without_a_browser_listener_the_account_listener_waits_for_the_signal() {
        let (stop, _) = watch::channel(false);
        let native = AtomicBool::new(false);
        let (send, receive) = tokio::sync::oneshot::channel::<()>();
        let signal = async {
            let _ = receive.await;
        };
        let running = together(
            &stop,
            listener(&stop, &native),
            None::<std::future::Ready<std::io::Result<()>>>,
            None::<std::future::Ready<std::io::Result<()>>>,
            signal,
        );
        tokio::pin!(running);
        assert!(
            timeout(Duration::from_millis(50), &mut running)
                .await
                .is_err()
        );
        assert!(
            !native.load(Ordering::SeqCst),
            "no browser listener is no stop"
        );
        send.send(()).unwrap();
        timeout(Duration::from_secs(5), running)
            .await
            .unwrap()
            .unwrap();
        assert!(native.load(Ordering::SeqCst));
    }
}
