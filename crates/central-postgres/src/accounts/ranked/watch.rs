//! A visit needs one snapshot. Unlike a host command that changes the match,
//! the read takes no lock on a seat, a session or the settlement.
use super::{AccountStore, Error, RankedHostCredential, api, column, host, statement, unavailable};
use crate::accounts::{proof::PLAY_END, sessions::PLAYS, tokens::LIVE_TOKEN};
use sea_orm::ConnectionTrait;

impl AccountStore {
    /// Ask as the ranked host about a player's offer or a friend's visit.
    /// A verified host always gets the same single bit, even for an unknown
    /// match or a proof that names no session here.
    ///
    /// # Errors
    /// Rejects malformed IDs, unverified credentials and storage failures.
    pub async fn ranked_watch(
        &self,
        credential: RankedHostCredential<'_>,
        request: &api::WatchRequest,
    ) -> Result<api::WatchResponse, Error> {
        let (origin, digest) = match credential {
            RankedHostCredential::Official(origin) => (Some(origin), None),
            RankedHostCredential::Registered(token) => (None, Some(token.digest().to_vec())),
        };
        let viewer = request
            .viewer
            .as_ref()
            .map(|proof| proof.as_bytes().to_vec());
        let row = self
            .db
            .query_one_raw(statement(
                &format!(
                    include_str!("watch.sql"),
                    live_token = LIVE_TOKEN,
                    plays = PLAYS,
                    play_end = PLAY_END,
                ),
                vec![
                    origin.into(),
                    digest.into(),
                    host::valid(request.match_id)?.into(),
                    host::valid(request.game)?.into(),
                    request.player.as_bytes().to_vec().into(),
                    viewer.into(),
                ],
            ))
            .await
            .map_err(unavailable)?
            .ok_or(Error::Rejected)?;
        Ok(api::WatchResponse {
            allowed: column(&row, "allowed")?,
        })
    }
}
