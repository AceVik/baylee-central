//! The pictures of the players on the page of a board: one question for all
//! its rows, asked once the rows stand (docs/gateways/ranked.md §"Pictures on the
//! boards"). It needs no session, as the board does not, and says nothing of
//! an account without a picture to show, whatever the reason; its row keeps
//! the initials. AI players have their mark and are not asked for, and
//! neither are the rows of the deck ladder.

use std::collections::HashMap;

use central_api::picture::PictureKey;
use central_api::ranked::{self as api, BoardPicture, Id, Row, Track};
use central_api::wire;
use leptos::prelude::*;

use super::super::central::call;
use super::super::ui::rank_avatar::Face;
use super::Shown;

/// The pictures of the page on screen, by the row's account; `None` while
/// they are asked for.
#[derive(Clone, Copy)]
pub(super) struct Faces(RwSignal<Option<HashMap<Id, (PictureKey, bool)>>>);

impl Faces {
    pub(super) fn new() -> Self {
        Self(RwSignal::new(None))
    }

    /// What is known of `account`'s picture, read reactively.
    pub(super) fn of(self, account: &Id) -> Face {
        self.0.with(|held| match held {
            None => Face::Asked,
            Some(held) => held
                .get(account)
                .map_or(Face::Absent, |(key, moving)| Face::Shown(*key, *moving)),
        })
    }

    /// Forgets the page before, as `shown` takes its place, and returns the
    /// accounts to ask for; none to ask for is an answer already.
    pub(super) fn turn(self, shown: &Shown) -> Vec<Id> {
        let accounts = match shown {
            Shown::Page { entries, .. } => accounts(entries),
            _ => Vec::new(),
        };
        self.0.set(accounts.is_empty().then(HashMap::new));
        accounts
    }

    /// Shows the answer to `asked`; no answer leaves every row its initials.
    pub(super) fn answer(self, asked: &[Id], pictures: Vec<BoardPicture>) {
        self.0.set(Some(
            pictures
                .into_iter()
                .filter(|picture| asked.contains(&picture.account))
                .map(|picture| (picture.account, (picture.key, picture.moving)))
                .collect(),
        ));
    }
}

/// The people of a page of the players' ladder.
pub(super) fn accounts(entries: &[Row]) -> Vec<Id> {
    entries
        .iter()
        .filter(|row| row.standing.track == Track::Player && row.ai.is_none() && row.name.is_some())
        .map(|row| row.account)
        .collect()
}

pub(super) fn request(accounts: Vec<Id>) -> wire::Request {
    wire::Request::Ranked {
        request: api::Request::BoardPictures { accounts },
    }
}

/// Central's answer for `accounts`; a failure is no picture for anybody.
pub(super) async fn ask(accounts: Vec<Id>) -> Vec<BoardPicture> {
    match call(&request(accounts)).await {
        Ok(wire::Response::Ranked {
            response: api::Response::BoardPictures { pictures },
        }) => pictures,
        _ => Vec::new(),
    }
}
