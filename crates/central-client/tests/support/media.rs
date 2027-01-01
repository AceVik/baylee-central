//! Sealed file round trip over the real native listener and restricted store.
use super::{
    Http,
    password::{self, OLD},
};
use central_api::{
    PROTOCOL_HEADER, PROTOCOL_VERSION, SignedToken, Token,
    chat_media::{self as api, Answer, Download, Kind, Stored, Upload},
    wire::{Request, Response},
};
use central_client::Transport;
use sea_orm::{ConnectionTrait, DatabaseConnection};
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::PathBuf,
    time::Duration,
};
use tokio::runtime::Runtime;

pub(crate) struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let root = std::env::temp_dir().join(format!("central-chat-files-{}", std::process::id()));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&root).unwrap();
        Self(root)
    }
    fn files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut dirs = vec![self.0.clone()];
        while let Some(dir) = dirs.pop() {
            for file in fs::read_dir(dir).unwrap() {
                let file = file.unwrap();
                if file.file_type().unwrap().is_dir() {
                    dirs.push(file.path());
                } else {
                    found.push(file.path());
                }
            }
        }
        found
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn account(http: &Http, bridge: &Token, name: &str, tag: u32) -> SignedToken {
    let (identity, _) = password::moved(http, bridge, name);
    http.exchange(
        &Request::LegacyProfile {
            legacy_id: name.into(),
            display_name: Some(name.into()),
            tag,
        },
        Some(bridge.into()),
    )
    .unwrap();
    password::close(http, bridge, name, identity);
    password::sign_in(http, identity, OLD).0
}

fn raw(http: &Http, token: &SignedToken, verb: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let (status, _, data) = http.raw(
        verb,
        &[
            (PROTOCOL_HEADER, PROTOCOL_VERSION),
            ("Authorization", token.bearer().as_str()),
            ("Content-Type", api::BINARY),
        ],
        body,
    );
    (status, data)
}

pub(super) fn disabled(http: &Http) {
    assert!(!http.identity.media_enabled());
    let mut previous = None;
    for verb in ["PUT /v1/chat-media/upload", "POST /v1/chat-media/download"] {
        let (code, _, body) = http.raw(
            verb,
            &[
                (PROTOCOL_HEADER, PROTOCOL_VERSION),
                ("Content-Type", api::BINARY),
            ],
            &[],
        );
        assert_eq!(code, 401);
        assert_eq!(previous.get_or_insert_with(|| body.clone()), &body);
    }
}

fn held(http: &Http, token: &SignedToken, prefix: &[u8]) -> TcpStream {
    let mut socket = TcpStream::connect_timeout(&http.address, Duration::from_secs(3)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    write!(socket,"PUT {} HTTP/1.1\r\nHost: {}\r\n{PROTOCOL_HEADER}: {PROTOCOL_VERSION}\r\nAuthorization: {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\r\n",
        api::UPLOAD,http.address,token.bearer().as_str(),api::BINARY,prefix.len()+3).unwrap();
    socket.write_all(prefix).unwrap();
    socket
}

fn interrupted(
    http: &Http,
    token: &SignedToken,
    folder: &Folder,
    runtime: &Runtime,
    header: &Upload,
) {
    let mut socket = held(http, token, &header.prefix());
    for _ in 0..100 {
        if !folder.files().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let pending = folder.files();
    assert_eq!(pending.len(), 1);
    runtime.block_on(http.identity.sweep_media()).unwrap();
    assert_eq!(folder.files(), pending);
    let mut response = String::new();
    socket.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 408"));
    drop(held(http, token, &header.prefix()));
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(10));
        if folder.files().is_empty() {
            break;
        }
    }
    assert_eq!(folder.files().len(), 0);
}

pub(crate) fn run(
    http: &Http,
    bridge: &Token,
    folder: &Folder,
    runtime: &Runtime,
    operator: &DatabaseConnection,
) {
    let a = account(http, bridge, "mediaone", 0xe91a);
    let b = account(http, bridge, "mediatwo", 0xe91b);
    let secret = Token::generate().unwrap();
    let mut head = Upload {
        kind: Kind::Video,
        bytes: 3,
        sha256: central_api::legacy::source_digest(b"abc"),
        access: secret.digest(),
    };
    let put = |file: &Upload, body: &[u8]| {
        raw(
            http,
            &a,
            "PUT /v1/chat-media/upload",
            &[file.prefix().as_slice(), body].concat(),
        )
    };
    assert_eq!(put(&head, b"abc").0, 401);
    runtime
        .block_on(operator.execute_unprepared(
            "INSERT INTO central_identity.social_contacts(low,high,requested_by,accepted)
        SELECT least(a.id,b.id),greatest(a.id,b.id),a.id,true FROM central_identity.accounts a,
        central_identity.accounts b WHERE a.legacy_id='mediaone' AND b.legacy_id='mediatwo'",
        ))
        .unwrap();
    interrupted(http, &a, folder, runtime, &head);
    for bad in [b"ab".as_slice(), b"abcd", b"abd"] {
        assert_ne!(put(&head, bad).0, 200);
    }
    let bytes = vec![37; 200_000];
    head.bytes = 200_000;
    head.sha256 = central_api::legacy::source_digest(&bytes);
    let (status, body) = put(&head, &bytes);
    assert_eq!(status, 200);
    let Stored { id, .. } = central_api::decode(&body).unwrap();
    let get = |id, key: &Token| {
        raw(
            http,
            &b,
            "POST /v1/chat-media/download",
            Download {
                id,
                secret: Token::from_secret_bytes(key.to_secret_bytes()),
            }
            .body()
            .as_slice(),
        )
    };
    let refused = get([0; 16], &secret);
    assert_eq!(refused.0, 404);
    assert_eq!(get(id, &Token::generate().unwrap()), refused);
    assert_eq!(get(id, &secret), (200, bytes));
    let seq = runtime.block_on(delivery(operator));
    evidence(http, [&a, &b], seq, id, &secret);
    let list = || {
        http.exchange(
            &Request::ChatMedia {
                request: api::Request::List { after: None },
            },
            Some((&a).into()),
        )
        .unwrap()
    };
    assert!(matches!(list(),Response::ChatMedia{answer:Answer::List{files,..}} if files.len()==1));
    let delete = Request::ChatMedia {
        request: api::Request::Delete { id },
    };
    assert!(http.exchange(&delete, Some((&b).into())).is_err());
    http.exchange(&delete, Some((&a).into())).unwrap();
    assert_eq!(get(id, &secret), refused);
    assert_eq!(folder.files().len(), 0);
    orphans(http, folder, runtime, id);
    let short = Upload {
        kind: Kind::Voice,
        bytes: 3,
        sha256: central_api::legacy::source_digest(b"abc"),
        access: secret.digest(),
    };
    assert_eq!(put(&short, b"abc").0, 200);
    fs::remove_file(&folder.files()[0]).unwrap();
    for _ in 0..2 {
        runtime.block_on(http.identity.sweep_media()).unwrap();
    }
    assert!(
        matches!(list(),Response::ChatMedia{answer:Answer::List{files,..}} if files.is_empty())
    );
    assert_eq!(put(&short, b"abc").0, 200);
    runtime
        .block_on(
            operator.execute_unprepared(
                "DELETE FROM central_identity.accounts WHERE legacy_id='mediaone'",
            ),
        )
        .unwrap();
    runtime.block_on(http.identity.sweep_media()).unwrap();
    assert_eq!(folder.files().len(), 0);
}

fn orphans(http: &Http, folder: &Folder, runtime: &Runtime, id: [u8; 16]) {
    // A crash before publication can leave either name behind.
    let old = central_api::picture::hex(&id);
    let path = folder.0.join(&old[29..30]).join(&old[30..]).join(old);
    fs::write(&path, b"orphan").unwrap();
    fs::write(path.with_extension("part"), b"orphan").unwrap();
    for _ in 0..3 {
        runtime.block_on(http.identity.sweep_media()).unwrap();
    }
    assert_eq!(folder.files().len(), 0);
}

// A synthetic delivery for the permission check. The sealed contents play
// no part in the decision, and the delivery has no reference to a file.
async fn delivery(operator: &DatabaseConnection) -> u64 {
    let row = operator.query_one_raw(sea_orm::Statement::from_string(
        sea_orm::DbBackend::Postgres,
        "WITH devices AS (
            INSERT INTO central_identity.chat_devices(fingerprint,account_id,vault_epoch,ik,dk,dsig,label)
            SELECT lpad(to_hex(tag),16,'0'),id,1,decode(repeat('00',32),'hex'),
              decode(repeat('00',32),'hex'),decode(repeat('00',64),'hex'),'Test'
            FROM central_identity.accounts WHERE legacy_id IN ('mediaone','mediatwo')
            RETURNING account_id,fingerprint
         ), sent AS (
            INSERT INTO central_identity.chat_messages(sender,correlation,device,conversation,envelope)
            SELECT account_id,uuidv7(),fingerprint,'dm:e91a:e91b',decode('01','hex')
              FROM devices WHERE fingerprint='000000000000e91a' RETURNING id
         )
         INSERT INTO central_identity.chat_deliveries(message_id,device,key_wrap)
           SELECT sent.id,fingerprint,decode(repeat('00',48),'hex') FROM sent,devices
             WHERE fingerprint='000000000000e91b' RETURNING seq"
    )).await.unwrap().unwrap();
    u64::try_from(row.try_get::<i64>("", "seq").unwrap()).unwrap()
}

fn evidence(
    http: &Http,
    [sender, reader]: [&SignedToken; 2],
    seq: u64,
    id: [u8; 16],
    secret: &Token,
) {
    let file = |evidence| {
        let request = Request::ChatMedia {
            request: api::Request::Report {
                seq,
                id,
                secret: Token::from_secret_bytes(secret.to_secret_bytes()),
                note: "Please review".into(),
                evidence,
            },
        };
        let Response::ChatMedia {
            answer: Answer::Reported { report },
        } = http.exchange(&request, Some(reader.into())).unwrap()
        else {
            panic!()
        };
        report
    };
    let send = |token: &SignedToken, report: [u8; 16], bytes: &[u8]| {
        http.raw(
            "PUT /v1/chat-media/upload",
            &[
                (PROTOCOL_HEADER, PROTOCOL_VERSION),
                ("Authorization", token.bearer().as_str()),
                ("Content-Type", api::EVIDENCE),
            ],
            &[report.as_slice(), bytes].concat(),
        )
        .0
    };
    assert_eq!(send(reader, file(None), b"abc"), 401);
    let report = file(Some(api::Evidence {
        bytes: 3,
        sha256: central_api::legacy::source_digest(b"abc"),
    }));
    assert_eq!(send(sender, report, b"abc"), 401);
    assert_eq!(send(reader, report, b"ab"), 401);
    assert_eq!(send(reader, report, b"abd"), 401);
    assert_eq!(send(reader, report, b"abc"), 204);
    assert_eq!(send(reader, report, b"abc"), 401);
}
