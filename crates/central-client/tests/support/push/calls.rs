//! A call's signal, over the real listener: the friend's socket says `call`,
//! the friend's device reads it, and nobody else learns of it.
use super::{
    Browser, ContactAction, Error, Heard, Http, Player, QUIET, Request, Response, SocialRequest,
    Token,
};
use central_api::{
    call::{CallRequest, CallResponse, KIND, Signal},
    chat::{ChatRequest, DeviceRegistration, Header, Sealed, Wrap},
    social::SocialResponse,
};
use central_crypto::chat::{DeviceSecrets, Entropy, Recipient, b64::url};
use std::{
    collections::BTreeSet,
    time::{SystemTime, UNIX_EPOCH},
};

const CALL: &str = r#"{"event":"call"}"#;

struct Draw(u8);

impl Entropy for Draw {
    fn fill(&mut self, out: &mut [u8]) {
        out.fill(self.0);
        self.0 = self.0.wrapping_add(1);
    }
}

fn register(http: &Http, player: &Player, device: &DeviceSecrets) {
    let public = device.public(&format!("{:04x}", player.tag)).unwrap();
    let request = ChatRequest::Register {
        device: DeviceRegistration {
            ik: url::encode(&public.ik),
            dk: url::encode(&public.dk),
            dsig: url::encode(&public.dsig),
            label: "Calls".into(),
        },
    };
    let request = Request::Social {
        request: SocialRequest::Chat { request },
    };
    assert!(matches!(
        player.ask(http, &request),
        Ok(Response::Social {
            response: SocialResponse::Chat { .. }
        })
    ));
}

fn signal(from: (&Player, &DeviceSecrets), to: &DeviceSecrets, conv: &str, words: &str) -> Sealed {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let hdr = central_api::encode(&Header {
        v: 1,
        id: "019a3d70-0000-7000-8000-00000000ca11".into(),
        conv: conv.into(),
        from: format!("{:04x}", from.0.tag),
        dev: from.1.device_id().into(),
        ts: u64::try_from(now.as_millis()).unwrap(),
        kind: KIND.into(),
    })
    .unwrap();
    let recipient = Recipient {
        device: to.device_id(),
        dk: to.dk(),
    };
    let sealed =
        central_crypto::chat::seal(from.1, &hdr, words.as_bytes(), &[recipient], &mut Draw(3))
            .unwrap();
    Sealed {
        hdr: url::encode(&hdr),
        n: url::encode(&sealed.n),
        ct: url::encode(&sealed.ct),
        epk: url::encode(&sealed.epk),
        sig: url::encode(&sealed.sig),
        wraps: vec![Wrap {
            device: sealed.wraps[0].device.clone(),
            k: url::encode(&sealed.wraps[0].k),
        }],
    }
}

fn take(http: &Http, player: &Player, device: &DeviceSecrets, after: u64) -> Vec<Signal> {
    let request = CallRequest::Take {
        device: device.device_id().into(),
        after,
    };
    match player.ask(http, &Request::Call { request }) {
        Ok(Response::Call {
            response: CallResponse::Signals { signals },
        }) => signals,
        Ok(_) => panic!("signals, perhaps none"),
        Err(error) => panic!("{error:?}"),
    }
}

pub(super) fn run(http: &Http, home: &Browser, cookie: &Token, [a, b, c]: [&mut Player; 3]) {
    let devices = [[0xa1; 96], [0xb1; 96]].map(|seed| DeviceSecrets::from_bytes(&seed));
    register(http, a, &devices[0]);
    register(http, b, &devices[1]);
    let (low, high) = (a.tag.min(b.tag), a.tag.max(b.tag));
    let conv = format!("dm:{low:04x}:{high:04x}");
    let send = |words: &str| Request::Call {
        request: CallRequest::Send {
            conv: conv.clone(),
            sealed: signal((a, &devices[0]), &devices[1], &conv, words),
        },
    };
    // no friends yet
    assert_eq!(a.ask(http, &send("ring")).err(), Some(Error::Rejected));
    a.contact(http, b, ContactAction::Request);
    b.contact(http, a, ContactAction::Accept);
    let mut alice = super::dial(http, &a.bearer()).unwrap().opened(&[]);
    let mut bob = super::dial(http, &b.bearer()).unwrap().opened(&[a.tag]);
    let mut other = super::dial(http, &c.bearer()).unwrap().opened(&[]);
    assert_eq!(alice.text(), super::presence(&[b.tag]));
    let taken = a.ask(http, &send("ring"));
    assert!(matches!(
        taken,
        Ok(Response::Call {
            response: CallResponse::Sent {}
        })
    ));
    assert_eq!(bob.text(), CALL);
    let got = take(http, b, &devices[1], 0);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].sender.tag, a.tag);
    // it waits until the device says that it has it
    assert_eq!(take(http, b, &devices[1], 0).len(), 1);
    assert!(take(http, b, &devices[1], got[0].seq).is_empty());
    // neither its own account nor anybody else's hears of it
    alice.quiet();
    other.quiet();
    bob.quiet();
    // nor can another account ask for the device, or a page for anything
    let request = CallRequest::Take {
        device: devices[1].device_id().into(),
        after: 0,
    };
    let request = Request::Call { request };
    assert_eq!(a.ask(http, &request).err(), Some(Error::Rejected));
    assert!(home.answer(&request, Some(cookie)).is_err());
    // who does not take them costs the others nothing, and is not told of
    for _ in 0..40 {
        assert!(a.ask(http, &send("ring")).is_ok());
    }
    assert_eq!(bob.text(), CALL);
    while let Heard::Text(text) = bob.hear(QUIET) {
        assert_eq!(text, CALL);
    }
    assert_eq!(take(http, b, &devices[1], 0).len(), 16);
    b.contact(http, a, ContactAction::Remove);
    assert_eq!(a.ask(http, &send("ring")).err(), Some(Error::Rejected));
    // and what still waited is gone with the friendship
    assert!(take(http, b, &devices[1], 0).is_empty());
    let ended = BTreeSet::from([super::SOCIAL.to_owned(), super::presence(&[])]);
    assert_eq!(alice.texts(2), ended);
    assert_eq!(bob.texts(2), ended);
    alice.close();
    bob.close();
    other.close();
}
