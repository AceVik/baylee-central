//! Signing out on the website (`docs/accounts/web-accounts.md`, "Flows"). The access cookie is gone
//! after fifteen minutes, the refresh cookie lasts days: a page that slept, or whose
//! renewal failed, signs out with the second alone. Either names the website session, and
//! its end takes the play sessions started from it along, each a revocation at its gateway.
use super::{BrowserReply, Error, IdentityService, Place, Request, Response, Token, limits};
use central_postgres::Session;
use std::time::Instant;

impl IdentityService {
    /// End the website session of a browser from `place`, named by its access cookie, by its
    /// refresh cookie, or by both: whatever either still names ends. One that had ended is
    /// answered alike.
    ///
    /// # Errors
    /// `Rejected` with neither cookie, so there is nothing to end; `Busy` past a budget and
    /// storage failure, after which the session may still stand: the cookies are then kept,
    /// so that the person can try again.
    pub async fn sign_out_browser(
        &self,
        access: Option<&Token>,
        refresh: Option<&Token>,
        place: Option<Place>,
    ) -> Result<BrowserReply, Error> {
        if access.is_none() && refresh.is_none() {
            return Err(Error::Rejected);
        }
        let told = limits::told(&Request::Logout, access);
        // Counted by its session, or as a request without one: a refresh token is not a
        // session's bearer and vouches for nobody.
        self.limits
            .lock()
            .map_err(|_| Error::Unavailable)?
            .request(&Request::Logout, access, place, Instant::now())?;
        let reply = self.end_website_session(access, refresh).await;
        self.answered(told.as_ref(), access, &reply).await;
        reply
    }

    async fn end_website_session(
        &self,
        access: Option<&Token>,
        refresh: Option<&Token>,
    ) -> Result<BrowserReply, Error> {
        if let Some(access) = access {
            let session = Session::Browser(access);
            self.store.logout(session).await?;
            self.live.ended(&session.digest());
        }
        // Asked also after the access cookie ended its session: one that another tab renewed
        // meanwhile goes by another name by now.
        if let Some(refresh) = refresh
            && let Some(ended) = self.store.logout_refresh(refresh).await?
        {
            self.live.ended(&ended);
        }
        Ok(BrowserReply {
            response: Response::Done,
            session: None,
            refresh: None,
            clear_cookies: true,
        })
    }
}
