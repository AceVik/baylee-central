//! The profile pictures beside the names of a public board
//! (`docs/gateways/ranked.md` §"Pictures on the boards"). Everyone may see a
//! picture; what this answers is which key belongs to a player on a board.
use super::Id;
use crate::picture::PictureKey;
use serde::{Deserialize, Serialize};

/// Most accounts one [`super::Request::BoardPictures`] may ask for: a page
/// of a board.
pub const BOARD_PICTURES: usize = 40;

/// The current picture of a player on a board.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardPicture {
    /// The row's public account ID.
    pub account: Id,
    /// The picture's key.
    pub key: PictureKey,
    /// Whether it moves: then `{key}.sequence.avif` exists beside the
    /// still's `{key}.avif` and `{key}.png`.
    pub moving: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ranked::{Request, Response};

    /// The question is the page's accounts and nothing else, needs no
    /// session, and both it and its answer refuse a field they do not know.
    #[test]
    fn a_page_of_pictures_is_one_public_question() {
        let ask = Request::BoardPictures {
            accounts: vec![[7; 16]],
        };
        assert!(ask.is_public());
        let text = serde_json::to_string(&ask).unwrap();
        assert_eq!(
            text,
            format!(r#"{{"board_pictures":{{"accounts":[{:?}]}}}}"#, [7; 16]).replace(' ', "")
        );
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), ask);
        assert!(
            serde_json::from_str::<Request>(r#"{"board_pictures":{"accounts":[],"tags":[1]}}"#)
                .is_err()
        );
        let mut answer = Response::BoardPictures {
            pictures: vec![BoardPicture {
                account: [7; 16],
                key: [9; 16],
                moving: true,
            }],
        };
        let text = serde_json::to_string(&answer).unwrap();
        assert_eq!(serde_json::from_str::<Response>(&text).unwrap(), answer);
        let whole = answer.clone();
        answer.omit_ai();
        assert_eq!(answer, whole);
    }
}
