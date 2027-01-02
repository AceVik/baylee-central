//! What two contacts' programs tell each other to begin, join and end a
//! call. Central hands the sealed signals on and keeps them for seconds, in
//! memory alone (`docs/accounts/calls.md`).
use crate::{
    chat::{DeviceKey, Sealed},
    social::Person,
};
use serde::{Deserialize, Serialize};

pub mod relay;

/// The header's kind of a signal, as `text` is a message's.
pub const KIND: &str = "call";
/// How long a signal waits for the device it is for.
pub const KEPT_SECONDS: u64 = 45;
/// The most signals that wait for one device; the oldest gives way.
pub const WAITING: usize = 32;
/// The most signals an account sends in a minute. A call takes about ten.
pub const PER_MINUTE: u32 = 120;

/// One request of the game client.
#[derive(Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum CallRequest {
    /// Hand a signal to a friend's devices.
    Send {
        /// Their conversation, as in the signed header.
        conv: String,
        /// One key for each device that is to hear it. Unlike a message it
        /// may name only some of them, and none of the sender's own.
        sealed: Sealed,
    },
    /// Read what waits for this device.
    Take {
        /// A current device of the account.
        device: String,
        /// The number of the last signal it has; those up to it are dropped.
        after: u64,
    },
    /// Ask for this side's place at the relay, for a call whose two ends do
    /// not reach each other. A later request for the same call gives a new
    /// place and ends the earlier one's.
    Relay {
        /// Their conversation, as in the signed header.
        conv: String,
        /// The call's `UUIDv7`, the same for both sides; see [`call_id`].
        call: String,
    },
}

/// The bytes of a call's `UUIDv7`; none for any but its one usual spelling,
/// so that both sides name the same call.
#[must_use]
pub fn call_id(text: &str) -> Option<[u8; 16]> {
    let dash = |at: usize| matches!(at, 8 | 13 | 18 | 23);
    let spelt = text.len() == 36
        && text.bytes().enumerate().all(|(at, byte)| match byte {
            b'-' => dash(at),
            b'0'..=b'9' | b'a'..=b'f' => !dash(at),
            _ => false,
        });
    if !spelt {
        return None;
    }
    let id = u128::from_str_radix(&text.replace('-', ""), 16).ok()?;
    let id = id.to_be_bytes();
    (id[6] >> 4 == 7 && id[8] >> 6 == 2).then_some(id)
}

/// What Central answers.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CallResponse {
    /// Taken. Whether anybody hears it only they say themselves.
    Sent {},
    /// What waited, in the order it came.
    Signals {
        /// At most [`WAITING`].
        signals: Vec<Signal>,
    },
    /// Answers [`CallRequest::Relay`].
    Relay {
        /// None if this Central has no relay.
        place: Option<relay::Place>,
    },
}

/// One signal for one device.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    /// Grows with every signal, also over a restart of Central.
    pub seq: u64,
    /// Who sent it.
    pub sender: Person,
    /// From which device; its keys open and prove it.
    pub device: DeviceKey,
    /// As it was signed, with only this device's key.
    pub sealed: Sealed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_requests_read_as_they_are_written() {
        let text = br#"{"operation":"take","device":"0123456789abcdef","after":7}"#;
        let read: CallRequest = crate::decode(text).unwrap();
        assert_eq!(crate::encode(&read).unwrap(), text);
        let more = br#"{"operation":"take","device":"0123456789abcdef","after":7,"x":1}"#;
        assert!(crate::decode::<CallRequest>(more).is_err());
        let sent = crate::encode(&CallResponse::Sent {}).unwrap();
        assert_eq!(sent, br#"{"kind":"sent"}"#);
        let text = br#"{"operation":"relay","conv":"dm:0001:0002","call":"x"}"#;
        let read: CallRequest = crate::decode(text).unwrap();
        assert_eq!(crate::encode(&read).unwrap(), text);
        let none = crate::encode(&CallResponse::Relay { place: None }).unwrap();
        assert_eq!(none, br#"{"kind":"relay","place":null}"#);
    }

    #[test]
    fn a_call_has_one_spelling() {
        let id = call_id("019a3d70-0000-7000-8000-00000000ca11").unwrap();
        assert_eq!(id[..4], [0x01, 0x9a, 0x3d, 0x70]);
        assert_eq!(id[14..], [0xca, 0x11]);
        for wrong in [
            "",
            "019a3d70-0000-7000-8000-00000000ca1",
            "019a3d70-0000-7000-8000-00000000CA11",
            "019a3d70-0000-4000-8000-00000000ca11",
            "019a3d70-0000-7000-c000-00000000ca11",
            "019a3d7000000-7000-8000-00000000ca11",
            "019a3d70-0000-7000-8000-0000000-ca11",
            "+19a3d70-0000-7000-8000-00000000ca11",
            "{19a3d70-0000-7000-8000-00000000ca1}",
            "019a3d70-0000-7000-8000-0000000\u{e9}a11",
        ] {
            assert_eq!(call_id(wrong), None, "{wrong}");
        }
    }
}
