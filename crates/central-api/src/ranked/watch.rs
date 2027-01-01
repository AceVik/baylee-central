//! A single host can confirm an offer or one named visit without learning
//! either seat's account from Central.
use super::{Id, SeatProof};
use serde::{Deserialize, Serialize};

/// Fields of [`crate::wire::Request::RankedWatch`]. Both proofs name home
/// sessions presented to this gateway.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchRequest {
    /// Central's assignment.
    pub match_id: Id,
    /// The engine game this host started for the assignment.
    pub game: Id,
    /// The player offering a visit.
    pub player: SeatProof,
    /// The friend asking to watch. Only an explicit null asks about an offer.
    #[serde(deserialize_with = "Option::deserialize")]
    pub viewer: Option<SeatProof>,
}

/// Fields of [`crate::wire::Response::RankedWatch`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WatchResponse {
    /// Whether this offer or visit is allowed now.
    pub allowed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode, wire};

    const OFFER: &[u8] = br#"{"operation":"ranked_watch","match_id":[0,0,0,0,0,0,112,0,128,0,0,0,0,0,0,1],"game":[0,0,0,0,0,0,112,0,128,0,0,0,0,0,0,2],"player":[3,3,3,3,3,3,3,3,3,3,3,3,3,3,3,3],"viewer":null}"#;

    #[test]
    fn a_visit_and_an_offer_have_their_own_flat_wire_operation() {
        let wire::Request::RankedWatch(mut ask) = decode(OFFER).unwrap() else {
            panic!("expected a ranked visit");
        };
        assert!(ask.viewer.is_none());
        assert_eq!(
            encode(&wire::Request::RankedWatch(ask.clone())).unwrap(),
            OFFER
        );
        ask.viewer = Some(SeatProof::from_bytes([4; 16]));
        let bytes = encode(&wire::Request::RankedWatch(ask)).unwrap();
        let wire::Request::RankedWatch(visit) = decode(&bytes).unwrap() else {
            panic!("expected a ranked visit");
        };
        assert_eq!(visit.player, SeatProof::from_bytes([3; 16]));
        assert_eq!(visit.viewer, Some(SeatProof::from_bytes([4; 16])));
        for allowed in [true, false] {
            let answer = WatchResponse { allowed };
            let bytes = encode(&wire::Response::RankedWatch(answer)).unwrap();
            assert_eq!(
                bytes,
                format!(r#"{{"result":"ranked_watch","allowed":{allowed}}}"#).as_bytes()
            );
            assert!(
                matches!(decode(&bytes), Ok(wire::Response::RankedWatch(got)) if got == answer)
            );
        }
    }

    #[test]
    fn a_missing_or_malformed_viewer_never_becomes_an_offer() {
        let offer: serde_json::Value = decode(OFFER).unwrap();
        for key in ["match_id", "game", "player", "viewer"] {
            let mut request = offer.clone();
            request.as_object_mut().unwrap().remove(key);
            assert!(serde_json::from_value::<wire::Request>(request.clone()).is_err());
            request[key] = serde_json::json!([1]);
            assert!(serde_json::from_value::<wire::Request>(request).is_err());
        }
        let mut extra = offer;
        extra["account"] = serde_json::json!(1);
        assert!(serde_json::from_value::<wire::Request>(extra).is_err());
        for invalid in [
            r#"{"result":"ranked_watch"}"#,
            r#"{"result":"ranked_watch","allowed":1}"#,
            r#"{"result":"ranked_watch","allowed":true,"account":1}"#,
            r#"{"result":"ranked_watch","allowed":false,"reason":null}"#,
        ] {
            assert!(decode::<wire::Response>(invalid.as_bytes()).is_err());
        }
    }
}
