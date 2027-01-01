//! The assistant's drafts for AI players (`docs/website/assistant.md` §"Drafts for
//! AI players"): an administrator's words go to the desk together with what
//! Central holds of the AI players, and closed drafts come back. Nothing
//! here changes anything; a draft's change is the administrator's own later
//! request, with its own checks.
use super::{Error, IdentityService, Response};
use central_api::admin::AdminAiPlayer;
use central_api::admin::AdminAnswer;
use central_api::admin::ai::draft::{Reply, Request};
use central_api::admin::ai::{AiAdmin, AiAdminAnswer, AiSetup, Mind, TemplateLine};
use central_api::assistant as api;
use central_api::ranked::Rank;
use central_postgres::AccountStore;

/// What an administrator asks and what Central holds of the AI players:
/// their settings and decks, never a person's data and never a key. No
/// `Debug`, since it holds what was typed.
pub struct DraftAsk {
    /// The words, in the bounds of [`Request::valid`].
    pub words: String,
    /// The AI whose page they come from, by its place in `players`.
    pub about: Option<usize>,
    /// Every AI player with its setup.
    pub players: Vec<(AdminAiPlayer, AiSetup)>,
    /// The prompt in force of the AI it is about.
    pub guidance: Option<String>,
    /// The minds a new AI can be given.
    pub minds: Vec<Mind>,
    /// The ready-made decks.
    pub templates: Vec<TemplateLine>,
    /// The ranks below Master with the lowest rating that holds each.
    pub ladder: Vec<(Rank, i32)>,
}

impl IdentityService {
    /// The administrator's requests to the assistant: every step asks the
    /// store for the administrator again, and a job answers only the
    /// account that started it.
    pub(super) async fn ai_drafts(
        &self,
        request: Request,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
    ) -> Result<Response, Error> {
        let reply = self.drafts_for(request, cookie).await?;
        Ok(Response::Admin {
            answer: AdminAnswer::AiDrafts { reply },
        })
    }

    pub(super) async fn drafts_for(
        &self,
        request: Request,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
    ) -> Result<Reply, Error> {
        if !request.valid() {
            return Err(Error::Rejected);
        }
        let account = self.store.administrator_account(cookie).await?;
        let desk = &self.assistant;
        let reply = match request {
            Request::Offer => {
                let offer = desk.offer(account);
                Reply::Offer {
                    provider: offer.provider,
                    left: offer.left,
                }
            }
            Request::Ask { about, words } => {
                let ask = self.draft_ask(cookie, about, words).await?;
                let reply = desk.draft(account, ask);
                self.diagnostics.assistant(desk.usage());
                reply
            }
            Request::Poll { job } => desk.poll_drafts(account, job),
            Request::Cancel { job } => match desk.cancel(account, job) {
                api::Response::Cancelled => Reply::Cancelled,
                _ => Reply::Gone,
            },
        };
        Ok(reply)
    }

    /// What Central holds of the AI players, read as the administrator's
    /// pages read it.
    async fn draft_ask(
        &self,
        cookie: impl Into<central_postgres::AdminSession<'_>> + Copy,
        about: Option<[u8; 16]>,
        words: String,
    ) -> Result<DraftAsk, Error> {
        let Some(AiAdminAnswer::Setups { mut setups }) =
            self.store.ai_setup_admin(cookie, &AiAdmin::Setups).await?
        else {
            return Err(Error::Unavailable);
        };
        // an AI created or removed between the two reads is left out
        let players: Vec<_> = self
            .store
            .admin_ai_players(cookie)
            .await?
            .into_iter()
            .filter_map(|player| {
                let at = setups.iter().position(|s| s.account == player.account)?;
                Some((player, setups.swap_remove(at)))
            })
            .collect();
        let about = about.and_then(|id| players.iter().position(|(p, _)| p.account == id));
        let guidance = match about {
            None => None,
            Some(at) => {
                let account = players[at].0.account;
                match self
                    .store
                    .ai_setup_admin(cookie, &AiAdmin::History { account })
                    .await?
                {
                    Some(AiAdminAnswer::History { guidance, .. }) => {
                        guidance.into_iter().next().and_then(|version| version.text)
                    }
                    _ => return Err(Error::Unavailable),
                }
            }
        };
        let Some(AiAdminAnswer::Choices { minds, templates }) =
            self.store.ai_setup_admin(cookie, &AiAdmin::Choices).await?
        else {
            return Err(Error::Unavailable);
        };
        Ok(DraftAsk {
            words,
            about,
            players,
            guidance,
            minds,
            templates,
            ladder: AccountStore::hand_ladder()?,
        })
    }
}
