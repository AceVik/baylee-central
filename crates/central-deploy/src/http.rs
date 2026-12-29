//! Requests to this machine and to GitHub.
//!
//! On this machine: one plain HTTP/1.1 request over loopback for the health
//! checks and the mailer. To GitHub: HTTPS only, redirects included, with a
//! bound on every answer. Nothing GitHub says is trusted for more than where
//! to look next: what is installed is decided by the signature.

use crate::fail::{During as _, Fail, Result};
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;

/// One request over loopback; the answer's status and body (at most 64 KiB).
///
/// # Errors
/// When nothing answers in time, or not HTTP.
pub fn loopback(address: SocketAddr, head: &str, body: &str) -> Result<(u16, String)> {
    const WAIT: Duration = Duration::from_secs(5);
    let mut stream = TcpStream::connect_timeout(&address, WAIT).during("connecting")?;
    stream.set_read_timeout(Some(WAIT)).during("connecting")?;
    stream.set_write_timeout(Some(WAIT)).during("connecting")?;
    stream
        .write_all(format!("{head}Connection: close\r\n\r\n{body}").as_bytes())
        .during("asking")?;
    let mut answer = Vec::new();
    stream
        .take(64 << 10)
        .read_to_end(&mut answer)
        .during("reading the answer")?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").during("no HTTP answer")?;
    let status = head
        .strip_prefix("HTTP/1.1 ")
        .and_then(|rest| rest.get(..3)?.parse().ok())
        .during("no HTTP answer")?;
    Ok((status, body.to_owned()))
}

/// `GET path` for `host` over loopback; the body of a 200.
///
/// # Errors
/// When nothing answers in time, or not with 200.
pub fn get(address: SocketAddr, host: &str, path: &str) -> Result<String> {
    let head = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n");
    match loopback(address, &head, "")? {
        (200, body) => Ok(body),
        (status, _) => Err(Fail::new(format!("{path} answers {status}"))),
    }
}

/// Fetches from the release's site.
pub struct Web(ureq::Agent);

impl Web {
    /// HTTPS only, unless `base` is a loopback address: a test's own server.
    #[must_use]
    pub fn new(base: &str) -> Self {
        let here = base.starts_with("http://127.0.0.1:");
        let config = ureq::Agent::config_builder()
            .https_only(!here)
            .max_redirects(if here { 0 } else { 5 })
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_mins(1)))
            .timeout_global(Some(Duration::from_mins(30)))
            .user_agent("baylee-central-deploy")
            .proxy(None)
            .build();
        Self(config.into())
    }

    /// The body at `url`, at most `most` bytes.
    ///
    /// # Errors
    /// When it is not there, larger, or the site does not answer.
    pub fn fetch(&self, url: &str, most: u64) -> Result<Vec<u8>> {
        self.0
            .get(url)
            .call()
            .during(url)?
            .into_body()
            .into_with_config()
            .limit(most)
            .read_to_vec()
            .during(url)
    }

    /// Writes the body at `url`, `size` bytes, to a new file at `path`.
    ///
    /// # Errors
    /// When it is not there or not that large, or the disk is full.
    pub fn store(&self, url: &str, size: u64, path: &Path) -> Result<()> {
        let answer = self.0.get(url).call().during(url)?;
        let mut body = answer.into_body().into_reader().take(size + 1);
        let mut file = std::fs::File::create_new(path).during("storing the download")?;
        let read = std::io::copy(&mut body, &mut file).during(url)?;
        if read != size {
            return Err(Fail::new(format!("{url} is not {size} bytes")));
        }
        file.sync_all().during("storing the download")
    }
}
