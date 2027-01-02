//! Central's own terms of use, compiled in from `legal/` (`docs/accounts/terms.md`),
//! and the operations on terms.
use super::{Error, IdentityService, Request, Response, Session, Surface, Token};
use central_api::{email::EmailRequest, owner::OwnerRequest};
use central_api::{
    gateway::validate_origin,
    terms::{self, DRAFT, TermsDocument, TermsSubject, TermsText, TermsVersion},
};

/// The binding German text and its English translation, in tag order.
const SOURCES: [(&str, &str); 2] = [
    ("de", include_str!("../../../legal/terms.de.md")),
    ("en", include_str!("../../../legal/terms.en.md")),
];

/// A text's leading `<!-- key: value -->` lines, then its Markdown.
fn split(source: &str) -> (Option<&str>, Option<&str>, &str) {
    let (mut version, mut updated) = (None, None);
    let mut rest = source;
    while let Some(line) = rest.lines().next() {
        let Some(comment) = line
            .trim()
            .strip_prefix("<!--")
            .and_then(|l| l.strip_suffix("-->"))
        else {
            break;
        };
        match comment.trim().split_once(':') {
            Some(("version", value)) => version = Some(value.trim()),
            Some(("updated", value)) => updated = Some(value.trim()),
            _ => {}
        }
        rest = rest[line.len()..].strip_prefix('\n').unwrap_or("");
    }
    (version, updated, rest.trim_start_matches('\n'))
}

/// Central's terms in force: none while the texts are drafts.
///
/// # Errors
/// Rejects texts without a version, with versions that differ between the
/// languages, or outside the bounds every document keeps; the service then
/// does not start.
pub(super) fn central() -> Result<Option<TermsDocument>, Error> {
    let mut version = None;
    let mut texts = Vec::with_capacity(SOURCES.len());
    for (lang, source) in SOURCES {
        let (named, updated, markdown) = split(source);
        let named = named.ok_or(Error::Rejected)?;
        if version.is_some_and(|v| v != named) {
            return Err(Error::Rejected);
        }
        version = Some(named);
        texts.push(TermsText {
            lang: lang.into(),
            updated: updated.map(Into::into),
            markdown: markdown.into(),
        });
    }
    let version = version.ok_or(Error::Rejected)?;
    if version == DRAFT {
        return Ok(None);
    }
    if !terms::valid_version(version) {
        return Err(Error::Rejected);
    }
    terms::validate(&texts)?;
    Ok(Some(TermsDocument {
        version: TermsVersion {
            version: version.into(),
            digest: terms::digest(&texts),
        },
        texts,
    }))
}

/// Operations a session whose account has not accepted the terms in force
/// may still use: read its status, its summary and the terms, accept, read
/// and export its own data, confirm a restore, withdraw notification consent, sign out.
pub(super) fn needs_acceptance(request: &Request) -> bool {
    matches!(
        request,
        Request::Notifications {
            request: central_api::notifications::NotificationRequest::Subscribe { .. }
                | central_api::notifications::NotificationRequest::Set { enabled: true, .. }
        }
        | Request::ChatMedia { .. }
        | Request::Call { .. }
        | Request::Social { .. }
            | Request::Advent { .. }
            | Request::Assistant { .. }
            | Request::Ranked { request: central_api::ranked::Request::Ai {
                request: central_api::ranked::ai::Request::Offer { .. }
                    | central_api::ranked::ai::Request::OfferDecks { .. }
                    | central_api::ranked::ai::Request::Carousel { .. }
            } | central_api::ranked::Request::Join { .. } | central_api::ranked::Request::Replicate {
                request: central_api::ranked::replica::SeatRequest::Join { .. }
                    | central_api::ranked::replica::SeatRequest::ApproveHosts { .. }
                    | central_api::ranked::replica::SeatRequest::Submit { .. }
                    // shows the opponent something; only reading stays open
                    | central_api::ranked::replica::SeatRequest::TableDecks { title: Some(_), .. }
            } }
            | Request::SetPresence { .. }
            | Request::Challenges {
                request: central_api::challenges::Request::Begin { .. }
                    | central_api::challenges::Request::Hint { .. }
                    | central_api::challenges::Request::Visibility { listed: true, .. }
                    | central_api::challenges::Request::Tower {
                        request: central_api::tower::Request::Begin { .. }
                            | central_api::tower::Request::Start { .. }
                            | central_api::tower::Request::Choose { .. }
                            | central_api::tower::Request::Visibility { listed: true, .. }
                    }
            }
            | Request::CreateObject
            | Request::WriteObject { .. }
            | Request::DeleteObject { .. }
            | Request::WriteDocument { .. }
            | Request::RegisterGateway { .. }
            | Request::SetGatewayAdmins { .. }
            | Request::GatewayToken { .. }
            | Request::GatewayActToken { .. }
            | Request::GatewayOrderToken { .. }
            | Request::RankedToken { .. }
            | Request::TowerToken {}
            | Request::SetRecovery { .. }
            | Request::SetDisplayName { .. }
            | Request::PutDeckCovers { .. }
            | Request::SetProfileDetails { .. }
            | Request::ChangePasswordStart { .. }
            | Request::WebPlayApprove { .. }
            // A device gets everything the account has, and so does the page: the
            // terms come first.
            | Request::DeviceEnroll { .. }
            | Request::PageStart { .. }
            | Request::Admin { .. }
            | Request::AdminClient { .. }
            // A move's export and close wait for the terms, as gateway tokens (`docs/accounts/native-login.md` §"Legacy login").
            | Request::LegacyExport
            | Request::LegacySourcePage { .. }
            | Request::LegacyFinishArchive { .. }
            | Request::LegacyLink { .. }
    ) || matches!(
        // An account's own area: making something needs the terms; reading
        // its sessions and gateways, ending a session, deleting a gateway and
        // revoking a token stay open to a person who will not accept new ones.
        request,
        Request::Owner {
            request: OwnerRequest::AddGateway { .. }
                | OwnerRequest::UpdateGateway { .. }
                | OwnerRequest::CreateToken { .. }
        }
    ) || matches!(
        // An account's address (`docs/accounts/email.md`): naming and confirming one
        // needs the terms; reading it, withdrawing one that waits and
        // removing it stay open, as deleting the account does.
        request,
        Request::Email {
            request: EmailRequest::Set { .. }
                | EmailRequest::Resend { .. }
                | EmailRequest::Confirm { .. }
        }
    )
}

impl IdentityService {
    pub(super) fn current(&self) -> Option<&TermsVersion> {
        self.terms.as_ref().map(|document| &document.version)
    }

    /// Refuse a session operation while Central's terms in force are not
    /// accepted by the session's account, and, with `refuse_ai`, one that an
    /// AI player's session may not make (`ai_gate.rs`), in the same
    /// statement. The AI is refused first, and also while no terms are in
    /// force. The token is a session of the listener's kind: on the browser
    /// listener the cookie's.
    pub(super) async fn require_terms(
        &self,
        bearer: Option<&Token>,
        surface: Surface,
        refuse_ai: bool,
    ) -> Result<(), Error> {
        if self.current().is_none() && !refuse_ai {
            return Ok(());
        }
        self.require_terms_of(surface.session(bearer)?, refuse_ai)
            .await
            .map(drop)
    }

    /// [`Self::require_terms`] for a session at hand.
    pub(super) async fn require_terms_of(
        &self,
        session: Session<'_>,
        refuse_ai: bool,
    ) -> Result<central_postgres::SessionGate, Error> {
        let gate = self.store.session_gate(session, self.current()).await?;
        if refuse_ai && gate.ai {
            Err(Error::Rejected)
        } else if gate.accepted {
            Ok(gate)
        } else {
            Err(Error::TermsRequired)
        }
    }

    fn origin(&self, origin: &str) -> Result<(), Error> {
        validate_origin(origin, self.development)
    }

    /// Where a gateway's terms are kept: the official gateway publishes under
    /// its canonical origin, and a client that knows it by an alias reads and
    /// accepts those.
    fn terms_origin<'a>(&'a self, origin: &'a str) -> &'a str {
        if self.is_official(origin) {
            self.canonical()
        } else {
            origin
        }
    }

    pub(super) async fn terms_request(
        &self,
        request: Request,
        bearer: Option<&Token>,
        surface: Surface,
    ) -> Result<Response, Error> {
        match request {
            Request::Terms => Ok(Response::Terms {
                terms: self.terms.clone(),
            }),
            Request::GatewayTerms { origin } => {
                self.origin(&origin)?;
                Ok(Response::Terms {
                    terms: self.store.gateway_terms(self.terms_origin(&origin)).await?,
                })
            }
            Request::TermsStatus => Ok(Response::TermsStatus {
                accepted: self
                    .store
                    .terms_status(surface.session(bearer)?, self.current())
                    .await?,
                current: self.current().cloned(),
            }),
            Request::AcceptTerms {
                subject,
                version,
                digest,
            } => {
                let session = surface.session(bearer)?;
                let accepted = TermsVersion { version, digest };
                match subject {
                    TermsSubject::Central => {
                        if self.current() != Some(&accepted) {
                            return Err(Error::Conflict);
                        }
                        self.store.accept_central_terms(session, &accepted).await?;
                    }
                    TermsSubject::Gateway { origin } => {
                        self.origin(&origin)?;
                        // On the website only those of a gateway it may send this
                        // browser to, where they are shown (`web_play.rs`).
                        if let Session::Browser(cookie) = session {
                            self.plays_at(cookie, &origin).await?;
                        }
                        if !terms::valid_version(&accepted.version) {
                            return Err(Error::Rejected);
                        }
                        self.store
                            .accept_gateway_terms(session, self.terms_origin(&origin), &accepted)
                            .await?;
                    }
                }
                Ok(Response::Done)
            }
            Request::PublishGatewayTerms { version, texts } => {
                let (_, origins) = self.gateway_authority(bearer).await?;
                let origin = &origins[0];
                if !terms::valid_version(&version) {
                    return Err(Error::Rejected);
                }
                terms::validate(&texts)?;
                let published = TermsVersion {
                    version,
                    digest: terms::digest(&texts),
                };
                self.store
                    .publish_gateway_terms(origin, &published, &texts)
                    .await?;
                Ok(Response::TermsPublished {
                    digest: published.digest,
                })
            }
            _ => Err(Error::Rejected),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_texts_parse_and_agree_on_one_version() {
        // Drafts are not in force; anything else must be a valid document.
        let parsed = central();
        assert!(parsed.is_ok(), "legal/terms.*.md must parse");
        for (_, source) in SOURCES {
            let (version, updated, markdown) = split(source);
            assert!(version.is_some(), "a version line");
            assert!(updated.is_some(), "an updated line");
            assert!(markdown.starts_with('#'), "the text begins with its title");
            assert!(!markdown.contains("<!--"), "no comment reaches the text");
        }
    }

    #[test]
    fn leading_comments_are_read_and_removed() {
        let (version, updated, markdown) =
            split("<!-- version: 2026-11-1 -->\n<!-- updated: 2026-11-02 -->\n\n# Title\n\nBody\n");
        assert_eq!(version, Some("2026-11-1"));
        assert_eq!(updated, Some("2026-11-02"));
        assert_eq!(markdown, "# Title\n\nBody\n");
        let (version, _, markdown) = split("# Title\n<!-- version: late -->\n");
        assert_eq!(version, None, "only leading lines name the version");
        assert_eq!(markdown, "# Title\n<!-- version: late -->\n");
    }

    #[test]
    fn a_draft_is_never_in_force() {
        let (version, _, _) = split(SOURCES[0].1);
        if version == Some(DRAFT) {
            assert!(central().unwrap().is_none());
        } else {
            let document = central().unwrap().expect("a published version is in force");
            assert_ne!(document.version.version, DRAFT);
            assert_eq!(document.texts.len(), SOURCES.len());
        }
    }

    #[test]
    fn only_using_operations_need_acceptance() {
        assert!(needs_acceptance(&Request::CreateObject));
        assert!(needs_acceptance(&Request::GatewayToken {
            gateway: "https://gateway.invalid".into(),
            purpose: central_api::wire::GatewayPurpose::Admit,
        }));
        assert!(needs_acceptance(&Request::GatewayActToken {
            gateway: "https://gateway.invalid".into(),
            act: central_api::wire::GatewayAct::Watch,
            game: [0; 16],
        }));
        assert!(needs_acceptance(&Request::GatewayOrderToken {
            gateway: "https://gateway.invalid".into(),
            order: central_api::wire::GatewayOrder::Announce {},
        }));
        assert!(needs_acceptance(&Request::AdminClient {
            request: central_api::admin::client::Ask::Overview {},
        }));
        assert!(needs_acceptance(&Request::SetRecovery {
            recovery: vec![1; 73]
        }));
        assert!(needs_acceptance(&Request::WebPlayApprove {
            gateway: "https://gateway.invalid".into(),
            challenge: vec![]
        }));
        assert!(!needs_acceptance(&Request::WebPlayTarget {
            gateway: "https://gateway.invalid".into(),
        }));
        for free in free_while_pending_terms() {
            assert!(!needs_acceptance(&free));
        }
        for named in [
            br#"{"action":"set","address":"player@example.org","lang":"en"}"#.as_slice(),
            br#"{"action":"resend","lang":"en"}"#,
            br#"{"action":"confirm","code":"000g-40r4"}"#,
        ] {
            let request = central_api::decode::<EmailRequest>(named).unwrap();
            assert!(needs_acceptance(&Request::Email { request }));
        }
        assert!(needs_acceptance(&Request::Notifications {
            request: central_api::notifications::NotificationRequest::Set {
                category: central_api::notifications::Category::Chat,
                enabled: true
            }
        }));
        assert!(needs_acceptance(&Request::Owner {
            request: OwnerRequest::AddGateway {
                origin: "https://gateway.invalid".into(),
                name: "Synthetic".into(),
            },
        }));
        assert!(needs_acceptance(&Request::Owner {
            request: OwnerRequest::CreateToken {
                gateway: [0; 16],
                name: "Main".into(),
                scopes: central_api::owner::GatewayScopes {
                    sso: true,
                    listing: true,
                    ranked: false,
                },
                days: 30,
            },
        }));
    }

    fn free_while_pending_terms() -> Vec<Request> {
        vec![
            Request::SessionStatus,
            Request::AccountSummary,
            Request::RenewSession,
            Request::Logout,
            Request::Terms,
            Request::Notifications {
                request: central_api::notifications::NotificationRequest::Read { endpoint: None },
            },
            Request::Notifications {
                request: central_api::notifications::NotificationRequest::Unsubscribe {
                    endpoint: "https://fcm.googleapis.com/test".into(),
                },
            },
            Request::Notifications {
                request: central_api::notifications::NotificationRequest::Set {
                    category: central_api::notifications::Category::Chat,
                    enabled: false,
                },
            },
            Request::TermsStatus,
            Request::ReadDocument,
            Request::ConfirmRestore { revision: 1 },
            Request::ListObjects { after: None },
            // A person who will not accept new terms may still see their data and leave.
            Request::AccountExport,
            Request::ExportProfileDetails,
            Request::RefreshSession,
            Request::ProfileDetails,
            Request::OwnBadges,
            Request::OwnAwards {},
            Request::OwnGames { after: None },
            Request::PublicProfile {
                handle: "Synthetic-0001".into(),
            },
            Request::PlayerAwards {
                handle: "Synthetic-0001".into(),
            },
            Request::PlayerGames {
                handle: "Synthetic-0001".into(),
                after: None,
            },
            Request::SendRecoveryBackupMail {
                email: "player@example.org".into(),
                attachment_base64: String::new(),
                encrypted: false,
                lang: "en".into(),
            },
            Request::DeleteAccountStart { login: vec![] },
            Request::DeleteAccountFinish {
                attempt: Token::generate().unwrap(),
                proof: vec![],
            },
            Request::Owner {
                request: OwnerRequest::Sessions,
            },
            Request::Owner {
                request: OwnerRequest::EndClientSession,
            },
            Request::Owner {
                request: OwnerRequest::Gateways,
            },
            Request::Owner {
                request: OwnerRequest::RevokeToken { token: [0; 16] },
            },
            // An address can be read and taken away without them.
            Request::Email {
                request: EmailRequest::Status,
            },
            Request::Email {
                request: EmailRequest::Withdraw,
            },
            Request::Email {
                request: EmailRequest::Remove,
            },
        ]
    }
}
