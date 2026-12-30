//! The assistant (`docs/website/assistant.md`) as a client calls it: what is
//! offered, a job started, polled and dropped. Every answer is checked here
//! as Central checked it, against the ask it answers, before a caller sees
//! it; one out of bounds is [`Error::Rejected`], never shown.
use crate::{Error, Request, Response, Session, Transport};
use central_api::assistant::{
    self as api, Answer, Ask, Cause, Declined, Language, MAX_PROVIDER_CHARS, MAX_WITHIN_SECS,
    Offer, Tier,
};

/// What [`Session::assistant_ask`] got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Started {
    /// A job runs; poll it, at most once a second.
    Job {
        /// Its handle.
        job: [u8; 16],
        /// The longest it takes before it fails.
        within_secs: u16,
    },
    /// None started.
    Declined(Declined),
    /// None started and nothing counted: Central's catalogue does not have the
    /// cards at these places of a zone's ask. The same ask without them may.
    Unlisted(Vec<u8>),
}

/// What [`Session::assistant_poll`] got.
pub enum Polled {
    /// The job runs.
    Pending {
        /// Seconds since it started.
        secs: u16,
    },
    /// Its answer, checked against the ask.
    Done {
        /// It.
        answer: Answer,
        /// Requests the account has left today.
        left: u16,
    },
    /// It failed.
    Failed(Cause),
    /// No such job of this account any more.
    Gone,
}

/// Whether `offer` is one Central could have made: a provider's name on one
/// line where something is offered, tiers within their time, no more left
/// than a day has.
fn plausible(offer: &Offer) -> bool {
    let named = if offer.tasks.is_empty() {
        offer.provider.is_empty()
    } else {
        api::one_line(&offer.provider, MAX_PROVIDER_CHARS)
    };
    named
        && offer
            .tiers
            .iter()
            .all(|t| (1..=MAX_WITHIN_SECS).contains(&t.within_secs))
        && offer.left <= offer.daily
}

impl Session {
    fn assistant(
        &self,
        transport: &impl Transport,
        request: api::Request,
    ) -> Result<api::Response, Error> {
        self.same_endpoint(transport)?;
        let Response::Assistant { response } =
            transport.exchange(&Request::Assistant { request }, Some((&self.token).into()))?
        else {
            return Err(Error::Rejected);
        };
        Ok(response)
    }

    /// What the assistant offers this account now. A Central that has no
    /// assistant yet answers [`Error::Rejected`]: ask once per session and
    /// read that as nothing offered, never as the session's end.
    ///
    /// # Errors
    /// Wrong endpoint, expired session, an implausible offer or transport failure.
    pub fn assistant_offer(&self, transport: &impl Transport) -> Result<Offer, Error> {
        let api::Response::Offer { offer } = self.assistant(transport, api::Request::Offer {})?
        else {
            return Err(Error::Rejected);
        };
        if !plausible(&offer) {
            return Err(Error::Rejected);
        }
        Ok(offer)
    }

    /// Start a job for `ask` at `tier`, its notes in `language`.
    ///
    /// # Errors
    /// An ask out of its bounds (never sent), wrong endpoint, expired session
    /// or transport failure.
    pub fn assistant_ask(
        &self,
        transport: &impl Transport,
        tier: Tier,
        language: Language,
        ask: Ask,
    ) -> Result<Started, Error> {
        ask.check().map_err(|_| Error::Rejected)?;
        let zone = match &ask {
            Ask::ZoneHelp(zone) => Some(zone.clone()),
            _ => None,
        };
        match self.assistant(
            transport,
            api::Request::Ask {
                tier,
                language,
                ask,
            },
        )? {
            api::Response::Asked { job, within_secs }
                if (1..=MAX_WITHIN_SECS).contains(&within_secs) =>
            {
                Ok(Started::Job { job, within_secs })
            }
            api::Response::Declined { reason } => Ok(Started::Declined(reason)),
            api::Response::Unlisted { cards } if zone.is_some_and(|ask| ask.may_lack(&cards)) => {
                Ok(Started::Unlisted(cards))
            }
            _ => Err(Error::Rejected),
        }
    }

    /// How `job`, started for `ask`, stands. A done job's answer is held to
    /// `ask` before it is returned.
    ///
    /// # Errors
    /// An answer out of its bounds or of another kind, wrong endpoint,
    /// expired session or transport failure.
    pub fn assistant_poll(
        &self,
        transport: &impl Transport,
        job: [u8; 16],
        ask: &Ask,
    ) -> Result<Polled, Error> {
        match self.assistant(transport, api::Request::Poll { job })? {
            api::Response::Pending { secs } => Ok(Polled::Pending { secs }),
            api::Response::Done { answer, left } => {
                answer.check(ask).map_err(|_| Error::Rejected)?;
                Ok(Polled::Done { answer, left })
            }
            api::Response::Failed { cause } => Ok(Polled::Failed(cause)),
            api::Response::Gone => Ok(Polled::Gone),
            _ => Err(Error::Rejected),
        }
    }

    /// Drop `job`. `true` when it was dropped, `false` when it was gone
    /// already.
    ///
    /// # Errors
    /// Wrong endpoint, expired session or transport failure.
    pub fn assistant_cancel(
        &self,
        transport: &impl Transport,
        job: [u8; 16],
    ) -> Result<bool, Error> {
        match self.assistant(transport, api::Request::Cancel { job })? {
            api::Response::Cancelled => Ok(true),
            api::Response::Gone => Ok(false),
            _ => Err(Error::Rejected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use api::zone::{Question, Want, ZoneAsk};
    use api::{LogCard, LogFinish, TierOffer};
    use central_api::wire::Identity;
    use central_api::{Bearer, Endpoint, SignedToken};
    use central_crypto::vault::MasterKey;

    /// A Central that has one answer to everything.
    struct Says(Endpoint, Vec<u8>);

    impl Transport for Says {
        fn endpoint(&self) -> &Endpoint {
            &self.0
        }

        fn exchange(&self, _: &Request, _: Option<Bearer<'_>>) -> Result<Response, Error> {
            central_api::decode(&self.1)
        }
    }

    /// What the SDK makes of `response` to `ask`.
    fn told(ask: Ask, response: api::Response) -> Result<Started, Error> {
        let session = Session::new(
            Endpoint::live(),
            Identity {
                account: [7; 16],
                epoch: 1,
            },
            SignedToken::new(zeroize::Zeroizing::new("synthetic.signed.token".into())).unwrap(),
            MasterKey::generate().unwrap(),
        );
        let says = central_api::encode(&Response::Assistant { response }).unwrap();
        session.assistant_ask(&Says(Endpoint::live(), says), Tier::Low, Language::En, ask)
    }

    #[test]
    fn cards_the_catalogue_lacks_are_places_of_a_zones_ask_or_no_answer() {
        let card = |last: u8| LogCard {
            oracle_id: format!("00000000-0000-4000-8000-00000000000{last}"),
            printing_id: format!("00000000-0000-4000-9000-00000000000{last}"),
            finish: LogFinish::Nonfoil,
        };
        let zone = Ask::ZoneHelp(ZoneAsk {
            want: Want::Explain,
            prompt: "What does this do?".into(),
            question: Question::Look,
            min: 0,
            max: 0,
            sum: None,
            cards: vec![card(1), card(2)],
            source: Some(0),
            focus: vec![1],
            unlisted: 0,
        });
        let lacks = |cards: &[u8]| api::Response::Unlisted {
            cards: cards.to_vec(),
        };
        for right in [&[0][..], &[1], &[0, 1]] {
            assert_eq!(
                told(zone.clone(), lacks(right)).unwrap(),
                Started::Unlisted(right.to_vec())
            );
        }
        // none, one that is not there, twice the same, and out of order
        for wrong in [&[][..], &[2], &[0, 2], &[1, 1], &[1, 0]] {
            assert!(
                matches!(told(zone.clone(), lacks(wrong)), Err(Error::Rejected)),
                "{wrong:?}"
            );
        }
        // and no other task has cards to lack
        let search = Ask::Search(api::SearchAsk {
            prompt: "red goblins".into(),
            surface: api::Surface::Pool,
            current: String::new(),
        });
        assert!(matches!(told(search, lacks(&[0])), Err(Error::Rejected)));
        // too much text is a word of its own
        let reason = Declined::TooLarge;
        assert_eq!(
            told(zone, api::Response::Declined { reason }).unwrap(),
            Started::Declined(reason)
        );
    }

    fn offer() -> Offer {
        Offer {
            tasks: vec![api::Task::Search],
            tiers: vec![TierOffer {
                tier: Tier::Low,
                within_secs: 30,
            }],
            provider: "DeepSeek".into(),
            left: 3,
            daily: 30,
        }
    }

    #[test]
    fn an_offer_names_its_provider_on_one_line_and_never_more_left_than_a_day_has() {
        assert!(plausible(&offer()));
        assert!(plausible(&Offer::none()));
        let mut unnamed = offer();
        unnamed.provider = String::new();
        assert!(!plausible(&unnamed));
        let mut two_lines = offer();
        two_lines.provider = "DeepSeek\nclick here".into();
        assert!(!plausible(&two_lines));
        let mut nothing_but_named = Offer::none();
        nothing_but_named.provider = "DeepSeek".into();
        assert!(!plausible(&nothing_but_named));
        let mut slow = offer();
        slow.tiers[0].within_secs = MAX_WITHIN_SECS + 1;
        assert!(!plausible(&slow));
        let mut more = offer();
        more.left = 31;
        assert!(!plausible(&more));
    }
}
