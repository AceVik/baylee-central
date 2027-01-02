//! Sealed file round trip over the real native listener and restricted store.
use super::{
    Http,
    password::{self, OLD},
};
use central_api::{
    Error, PROTOCOL_HEADER, PROTOCOL_VERSION, SignedToken, Token,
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

fn held(http: &Http, token: &SignedToken, ty: &str, prefix: &[u8], length: usize) -> TcpStream {
    let mut socket = TcpStream::connect_timeout(&http.address, Duration::from_secs(3)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    write!(socket,"PUT {} HTTP/1.1\r\nHost: {}\r\n{PROTOCOL_HEADER}: {PROTOCOL_VERSION}\r\nAuthorization: {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n\r\n",
        api::UPLOAD,http.address,token.bearer().as_str(),ty,length).unwrap();
    socket.write_all(prefix).unwrap();
    socket
}

/// Waits until the folder holds `files`.
fn settled(folder: &Folder, files: usize) {
    for _ in 0..500 {
        if folder.files().len() == files {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(folder.files().len(), files);
}

fn interrupted(
    http: &Http,
    token: &SignedToken,
    folder: &Folder,
    runtime: &Runtime,
    header: &Upload,
) {
    let size = api::PREFIX + usize::try_from(header.bytes).unwrap();
    let mut socket = held(http, token, api::BINARY, &header.prefix(), size);
    let mut prefix = held(http, token, api::BINARY, &header.prefix()[..3], size);
    settled(folder, 1);
    let pending = folder.files();
    assert!(http.identity.media_worker().is_none());
    runtime.block_on(async {
        let (one, two) = tokio::join!(http.identity.sweep_media(), http.identity.sweep_media());
        one.unwrap();
        two.unwrap();
    });
    assert_eq!(folder.files(), pending);
    let mut response = String::new();
    socket.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 408"));
    response.clear();
    prefix.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 408"));
    // Hung up only once its file stands: before that there is nothing to see go.
    let socket = held(http, token, api::BINARY, &header.prefix(), size);
    settled(folder, 1);
    drop(socket);
    settled(folder, 0);
}

fn publication(
    http: &Http,
    runtime: &Runtime,
    folder: &Folder,
    a: &SignedToken,
    b: &SignedToken,
    file: Upload,
) {
    let owner = http.identity.present(a.bearer().as_str(), None).unwrap();
    let other = http.identity.present(b.bearer().as_str(), None).unwrap();
    runtime.block_on(async {
        // The upload that was hung up gives its place back after its file.
        let mut started = Err(Error::Busy);
        for _ in 0..500 {
            started = http
                .identity
                .start_media(&owner, file, api::PREFIX + 1024)
                .await;
            if !matches!(started, Err(Error::Busy)) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let (writing, mut writer) = started.unwrap();
        writer.write_all(&[0; 1024]).unwrap();
        drop(writer);
        assert!(writing.publish(&other).await.is_err());
    });
    assert_eq!(folder.files().len(), 0);
}

fn reading(
    http: &Http,
    token: &SignedToken,
    id: [u8; 16],
    key: &Token,
    address: &str,
) -> TcpStream {
    let mut socket = TcpStream::connect_timeout(&http.address, Duration::from_secs(3)).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let body = Download {
        id,
        secret: Token::from_secret_bytes(key.to_secret_bytes()),
    }
    .body();
    write!(socket,"POST {} HTTP/1.1\r\nHost: {}\r\n{PROTOCOL_HEADER}: {PROTOCOL_VERSION}\r\nAuthorization: {}\r\nContent-Type: {}\r\nX-Forwarded-For: {address}\r\nContent-Length: 48\r\n\r\n",
        api::DOWNLOAD,http.address,token.bearer().as_str(),api::BINARY).unwrap();
    socket.write_all(body.as_slice()).unwrap();
    let mut head = [0; 12];
    socket.read_exact(&mut head).unwrap();
    assert_eq!(&head, b"HTTP/1.1 200");
    socket
}

fn downloads(http: &Http, reader: &SignedToken, id: [u8; 16], secret: &Token, bytes: &[u8]) {
    let get = |id, key: &Token| {
        raw(
            http,
            reader,
            "POST /v1/chat-media/download",
            Download {
                id,
                secret: Token::from_secret_bytes(key.to_secret_bytes()),
            }
            .body()
            .as_slice(),
        )
    };
    assert_eq!(
        raw(http, reader, "POST /v1/chat-media/download", &[0; 47]).0,
        403
    );
    let refused = get([0; 16], secret);
    assert_eq!(refused.0, 404);
    assert_eq!(get(id, &Token::generate().unwrap()), refused);
    let first = reading(http, reader, id, secret, "2001:db8:1::1");
    let second = reading(http, reader, id, secret, "2001:db8:2::1");
    assert_eq!(get([0; 16], secret).0, 429);
    drop((first, second));
    for _ in 0..50 {
        if get([0; 16], secret) == refused {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let (status, answer) = get(id, secret);
    assert_eq!(status, 200);
    assert!(answer == bytes);
}

/// A lookup that could not be made says nothing about the file, and a file
/// that is gone is like every other one.
fn lookups(
    http: &Http,
    reader: &SignedToken,
    (runtime, operator): (&Runtime, &DatabaseConnection),
    (id, secret): ([u8; 16], &Token),
) {
    let get = || {
        raw(
            http,
            reader,
            "POST /v1/chat-media/download",
            Download {
                id,
                secret: Token::from_secret_bytes(secret.to_secret_bytes()),
            }
            .body()
            .as_slice(),
        )
        .0
    };
    let rename = |from: &str, to: &str| {
        let sql = format!("ALTER TABLE central_identity.{from} RENAME TO {to}");
        runtime.block_on(operator.execute_unprepared(&sql)).unwrap();
    };
    rename("chat_media", "chat_media_away");
    let away = get();
    rename("chat_media_away", "chat_media");
    assert_eq!(away, 503);
}

/// Only a recording's copy is kept as it comes.
fn recording(http: &Http, [sender, reader]: [&SignedToken; 2], seq: u64) {
    let secret = Token::generate().unwrap();
    let file = Upload {
        kind: Kind::Voice,
        bytes: 1024,
        sha256: central_api::legacy::source_digest(&[0; 1024]),
        access: secret.digest(),
    };
    let body = [file.prefix().as_slice(), &[0; 1024]].concat();
    let (status, body) = raw(http, sender, "PUT /v1/chat-media/upload", &body);
    assert_eq!(status, 200);
    let Stored { id, .. } = central_api::decode(&body).unwrap();
    evidence(http, [sender, reader], seq, id, &secret);
    let delete = Request::ChatMedia {
        request: api::Request::Delete { id },
    };
    http.exchange(&delete, Some(sender.into())).unwrap();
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
        bytes: 1024,
        sha256: central_api::legacy::source_digest(&[0; 1024]),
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
    assert_eq!(put(&head, &[0; 1024]).0, 401);
    runtime
        .block_on(operator.execute_unprepared(
            "INSERT INTO central_identity.social_contacts(low,high,requested_by,accepted)
        SELECT least(a.id,b.id),greatest(a.id,b.id),a.id,true FROM central_identity.accounts a,
        central_identity.accounts b WHERE a.legacy_id='mediaone' AND b.legacy_id='mediatwo'",
        ))
        .unwrap();
    interrupted(http, &a, folder, runtime, &head);
    publication(http, runtime, folder, &a, &b, head);
    for bad in [&[0; 1023][..], &[0; 1025], &[1; 1024]] {
        assert_ne!(put(&head, bad).0, 200);
    }
    let short = Upload {
        kind: Kind::Voice,
        ..head
    };
    let bytes = vec![37; 16 << 20];
    head.bytes = 16 << 20;
    head.sha256 = central_api::legacy::source_digest(&bytes);
    let (status, body) = put(&head, &bytes);
    assert_eq!(status, 200);
    let Stored { id, .. } = central_api::decode(&body).unwrap();
    downloads(http, &b, id, &secret, &bytes);
    let seq = runtime.block_on(delivery(operator));
    recording(http, [&a, &b], seq);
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
    let request = Download {
        id,
        secret: Token::from_secret_bytes(secret.to_secret_bytes()),
    };
    assert_eq!(
        raw(
            http,
            &b,
            "POST /v1/chat-media/download",
            request.body().as_slice()
        )
        .0,
        404
    );
    assert_eq!(folder.files().len(), 0);
    orphans(http, folder, runtime, id);
    let (status, body) = put(&short, &[0; 1024]);
    assert_eq!(status, 200);
    let Stored { id, .. } = central_api::decode(&body).unwrap();
    without_copy(http, &b, seq, id, &secret);
    lookups(http, &b, (runtime, operator), (id, &secret));
    fs::remove_file(&folder.files()[0]).unwrap();
    for _ in 0..2 {
        runtime.block_on(http.identity.sweep_media()).unwrap();
    }
    assert!(
        matches!(list(),Response::ChatMedia{answer:Answer::List{files,..}} if files.is_empty())
    );
    assert_eq!(put(&short, &[0; 1024]).0, 200);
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

fn without_copy(http: &Http, reader: &SignedToken, seq: u64, id: [u8; 16], secret: &Token) {
    let request = Request::ChatMedia {
        request: api::Request::Report {
            seq,
            id,
            secret: Token::from_secret_bytes(secret.to_secret_bytes()),
            note: "Please review".into(),
            evidence: None,
        },
    };
    let Response::ChatMedia {
        answer: Answer::Reported { report },
    } = http.exchange(&request, Some(reader.into())).unwrap()
    else {
        panic!()
    };
    assert_eq!(send(http, reader, report, b"abc"), 401);
}

fn send(http: &Http, token: &SignedToken, report: [u8; 16], bytes: &[u8]) -> u16 {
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
    let send = |token, report, bytes: &[u8]| send(http, token, report, bytes);
    let report = file(Some(api::Evidence {
        bytes: 3,
        sha256: central_api::legacy::source_digest(b"abc"),
    }));
    assert_eq!(send(sender, report, b"abc"), 401);
    assert_eq!(send(reader, report, b"ab"), 401);
    assert_eq!(send(reader, report, b"abd"), 401);
    let mut pending = held(http, reader, api::EVIDENCE, &report, 19);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(send(reader, report, b"abc"), 429);
    let mut answer = String::new();
    pending.read_to_string(&mut answer).unwrap();
    assert!(answer.starts_with("HTTP/1.1 408"));
    assert_eq!(send(reader, report, b"abc"), 204);
    assert_eq!(send(reader, report, b"abc"), 401);
}
