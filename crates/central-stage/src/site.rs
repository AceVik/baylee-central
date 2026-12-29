//! What is outside the server: GitHub's releases and the mailer, both on
//! loopback in this container.

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Where the installer finds them.
pub const RELEASES: u16 = 18080;
pub const MAILER: u16 = 18081;
/// The token the mailer wants.
pub const TOKEN: &str = "play-token-play-token-play-token-play";

/// The subjects of the mails so far.
pub type Mails = Arc<Mutex<Vec<String>>>;

/// Serves the files below `folder`: `/releases` is its `releases.json`.
pub fn releases(folder: PathBuf) {
    let listener = TcpListener::bind(("127.0.0.1", RELEASES)).expect("the releases' port is free");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let _ = file(stream, &folder);
        }
    });
}

fn asked(stream: &TcpStream) -> std::io::Result<(String, Vec<String>, BufReader<TcpStream>)> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut read = BufReader::new(stream.try_clone()?);
    let mut lines = vec![];
    loop {
        let mut line = String::new();
        if read.read_line(&mut line)? == 0 || line == "\r\n" {
            break;
        }
        lines.push(line.trim_end().to_owned());
    }
    let first = lines.first().cloned().unwrap_or_default();
    Ok((first, lines, read))
}

fn file(mut stream: TcpStream, folder: &Path) -> std::io::Result<()> {
    let (first, _, _) = asked(&stream)?;
    let path = first.split(' ').nth(1).unwrap_or_default();
    let path = match path {
        "/releases" => folder.join("releases.json"),
        other => folder.join(other.trim_start_matches('/')),
    };
    match fs::read(path) {
        Ok(body) => {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes())?;
            stream.write_all(&body)
        }
        Err(_) => stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    }
}

/// Takes mails as the mailer does and keeps their subjects.
pub fn mailer() -> Mails {
    let mails = Mails::default();
    let keeps = Arc::clone(&mails);
    let listener = TcpListener::bind(("127.0.0.1", MAILER)).expect("the mailer's port is free");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            if let Ok(subject) = mail(stream) {
                keeps.lock().expect("nobody panics here").push(subject);
            }
        }
    });
    mails
}

fn mail(mut stream: TcpStream) -> std::io::Result<String> {
    let (first, head, mut read) = asked(&stream)?;
    let has = |line: &str| head.iter().any(|said| said == line);
    let length = head
        .iter()
        .find_map(|line| line.strip_prefix("Content-Length: ")?.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    read.read_exact(&mut body)?;
    let body: serde_json::Value = serde_json::from_slice(&body)?;
    let fits = first == "POST /v1/send HTTP/1.1"
        && has(&format!("Authorization: Bearer {TOKEN}"))
        && has("Content-Type: application/json")
        && body["to"] == "operator@example.invalid"
        && body["text"].as_str().is_some_and(|text| !text.is_empty());
    let status = if fits {
        "202 Accepted"
    } else {
        "400 Bad Request"
    };
    stream.write_all(
        format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes(),
    )?;
    let subject = body["subject"].as_str().unwrap_or_default().to_owned();
    if fits {
        Ok(subject)
    } else {
        Err(std::io::Error::other("no mail"))
    }
}
