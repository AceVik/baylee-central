//! A signed-in client's own account page (`docs/accounts/browser.md` §"From the
//! game client", 22.12.2026): what the account is called, its sessions and
//! its public page. Its picture is `pictures.rs`'s. A recovery code, the
//! private details, the download and the account's gateways stay on the
//! website. A Central from before answers all of it `Rejected`; the client
//! then opens the website's page.
use super::{Error, Session, Transport};
use central_api::owner::{OwnerAnswer, OwnerRequest, PageSessionInfo, PlaySession, SessionInfo};
use central_api::wire::{Request, Response};

/// What a client's account page shows of the account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountSummary {
    /// The name it signs in with.
    pub username: String,
    /// Its display name, if it chose one.
    pub display_name: Option<String>,
    /// Its tag, if it has one.
    pub tag: Option<u32>,
    /// Whether it has a recovery code.
    pub recovery: bool,
    /// The password sign-in of this session, in Unix seconds.
    pub signed_in_at: i64,
}

impl Session {
    /// What this account is called, and whether it has a recovery code.
    ///
    /// # Errors
    /// `Rejected` without a session, for another account's answer and for an
    /// unexpected one.
    pub fn account_summary(&self, transport: &impl Transport) -> Result<AccountSummary, Error> {
        self.same_endpoint(transport)?;
        match transport.exchange(&Request::AccountSummary, Some((&self.token).into()))? {
            Response::AccountSummary {
                identity,
                username,
                display_name,
                tag,
                recovery,
                signed_in_at,
                ..
            } if identity.account == self.identity.account
                && identity.epoch == self.identity.epoch =>
            {
                Ok(AccountSummary {
                    username,
                    display_name,
                    tag,
                    recovery,
                    signed_in_at,
                })
            }
            _ => Err(Error::Rejected),
        }
    }

    /// Choose the display name of an account that has none. The same name
    /// again is no error; a name is not changed later.
    ///
    /// # Errors
    /// `Rejected` for a name a person may not choose; `Conflict` for another
    /// name while one is set.
    pub fn set_display_name(&self, transport: &impl Transport, name: &str) -> Result<(), Error> {
        self.same_endpoint(transport)?;
        let request = Request::SetDisplayName {
            display_name: name.into(),
        };
        match transport.exchange(&request, Some((&self.token).into()))? {
            Response::Done => Ok(()),
            _ => Err(Error::Rejected),
        }
    }

    /// The account's sessions, this one first: its game client's and its
    /// website's, at most one of each.
    ///
    /// # Errors
    /// `Rejected` without a session and for an unexpected answer.
    pub fn sessions(&self, transport: &impl Transport) -> Result<Vec<SessionInfo>, Error> {
        match self.owner(transport, OwnerRequest::Sessions)? {
            Response::Owner {
                answer: OwnerAnswer::Sessions { sessions },
            } => Ok(sessions),
            _ => Err(Error::Rejected),
        }
    }

    /// End the account's session on the website. Also without one.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn end_browser_session(&self, transport: &impl Transport) -> Result<(), Error> {
        self.done(transport, OwnerRequest::EndBrowserSession)
    }

    /// The account's session in Baylee's own page, if there is one. A Central
    /// without that page answers this `Rejected`.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn page_session(
        &self,
        transport: &impl Transport,
    ) -> Result<Option<PageSessionInfo>, Error> {
        match self.owner(transport, OwnerRequest::PageSession)? {
            Response::Owner {
                answer: OwnerAnswer::PageSession { session },
            } => Ok(session),
            _ => Err(Error::Rejected),
        }
    }

    /// End the account's session in Baylee's own page. Also without one.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn end_page_session(&self, transport: &impl Transport) -> Result<(), Error> {
        self.done(transport, OwnerRequest::EndPageSession)
    }

    /// The browsers signed in at gateways for this account, newest first.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn play_sessions(&self, transport: &impl Transport) -> Result<Vec<PlaySession>, Error> {
        match self.owner(transport, OwnerRequest::PlaySessions)? {
            Response::Owner {
                answer: OwnerAnswer::PlaySessions { sessions },
            } => Ok(sessions),
            _ => Err(Error::Rejected),
        }
    }

    /// End the play session `id`. Also when it had ended.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn end_play_session(&self, transport: &impl Transport, id: [u8; 16]) -> Result<(), Error> {
        self.done(transport, OwnerRequest::EndPlaySession { session: id })
    }

    /// Whether the account's public page is shown.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn public_page(&self, transport: &impl Transport) -> Result<bool, Error> {
        match self.owner(transport, OwnerRequest::PublicPage)? {
            Response::Owner {
                answer: OwnerAnswer::PublicPage { shown },
            } => Ok(shown),
            _ => Err(Error::Rejected),
        }
    }

    /// Show the account's public page, or not.
    ///
    /// # Errors
    /// As [`Self::sessions`].
    pub fn show_public_page(&self, transport: &impl Transport, shown: bool) -> Result<(), Error> {
        self.done(transport, OwnerRequest::ShowPublicPage { shown })
    }

    pub(crate) fn done(
        &self,
        transport: &impl Transport,
        request: OwnerRequest,
    ) -> Result<(), Error> {
        match self.owner(transport, request)? {
            Response::Done => Ok(()),
            _ => Err(Error::Rejected),
        }
    }

    pub(crate) fn owner(
        &self,
        transport: &impl Transport,
        request: OwnerRequest,
    ) -> Result<Response, Error> {
        self.same_endpoint(transport)?;
        transport.exchange(&Request::Owner { request }, Some((&self.token).into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::wire::AccountSource;
    use central_api::wire::Identity;
    use central_api::{Bearer, Endpoint, SignedToken};
    use central_crypto::vault::MasterKey;
    use std::cell::RefCell;

    struct Answering {
        endpoint: Endpoint,
        answer: Vec<u8>,
        asked: RefCell<Vec<String>>,
    }

    impl Transport for Answering {
        fn endpoint(&self) -> &Endpoint {
            &self.endpoint
        }
        fn exchange(
            &self,
            request: &Request,
            bearer: Option<Bearer<'_>>,
        ) -> Result<Response, Error> {
            assert!(bearer.is_some());
            self.asked
                .borrow_mut()
                .push(String::from_utf8(central_api::encode(request)?).unwrap());
            central_api::decode(&self.answer)
        }
    }

    fn central(answer: &Response) -> Answering {
        Answering {
            endpoint: Endpoint::live(),
            answer: central_api::encode(answer).unwrap(),
            asked: RefCell::default(),
        }
    }

    const ME: Identity = Identity {
        account: [7; 16],
        epoch: 1,
    };

    fn session() -> Session {
        Session::new(
            Endpoint::live(),
            ME,
            SignedToken::new(zeroize::Zeroizing::new("synthetic.signed.token".into())).unwrap(),
            MasterKey::generate().unwrap(),
        )
    }

    fn summary(identity: Identity) -> Answering {
        central(&Response::AccountSummary {
            identity,
            username: "synthetic".into(),
            display_name: None,
            tag: Some(0x1234),
            source: AccountSource::Registered,
            recovery: true,
            admin: false,
            signed_in_at: 1,
            expires_at: 2,
        })
    }

    #[test]
    fn the_account_page_s_requests_are_the_website_s() {
        let own = session().account_summary(&summary(ME)).unwrap();
        assert_eq!((own.tag, own.recovery), (Some(0x1234), true));
        let other = Identity {
            account: [8; 16],
            epoch: 1,
        };
        assert_eq!(
            session().account_summary(&summary(other)),
            Err(Error::Rejected),
            "another account's answer"
        );
        let done = central(&Response::Done);
        session().set_display_name(&done, "Later_Name").unwrap();
        session().end_browser_session(&done).unwrap();
        session().end_play_session(&done, [1; 16]).unwrap();
        session().show_public_page(&done, true).unwrap();
        let asked = done.asked.borrow();
        assert_eq!(
            asked[0],
            r#"{"operation":"set_display_name","display_name":"Later_Name"}"#
        );
        assert_eq!(
            asked[1],
            r#"{"operation":"owner","request":{"action":"end_browser_session"}}"#
        );
        assert_eq!(
            asked[3],
            r#"{"operation":"owner","request":{"action":"show_public_page","shown":true}}"#
        );
        let shown = central(&Response::Owner {
            answer: OwnerAnswer::PublicPage { shown: true },
        });
        assert_eq!(session().public_page(&shown), Ok(true));
        // An answer to another question is none to this.
        assert_eq!(session().sessions(&shown).err(), Some(Error::Rejected));
        assert_eq!(session().play_sessions(&shown).err(), Some(Error::Rejected));
        assert_eq!(
            session().end_browser_session(&shown).err(),
            Some(Error::Rejected)
        );
    }
}
