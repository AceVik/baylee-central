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

    /// Whether what stands before the website `host` at `site` hands on a browser's word of
    /// where a visit came from, and the website's answer to it: `/authorize` rests on
    /// both (`docs/accounts/pairing.md`).
    ///
    /// # Errors
    /// When the page answers without that word or with another; when it does not
    /// answer, a [`Fail::passing`].
    pub fn hands_on(&self, site: &str, host: &str) -> Result<()> {
        const SOON: Duration = Duration::from_secs(10);
        let page = format!("{site}/en/authorize");
        for word in ["same-site", "none"] {
            let asked = self.0.get(&page).config();
            let asked = asked.timeout_global(Some(SOON)).build();
            let asked = asked.header("Host", host).header("Sec-Fetch-Site", word);
            let answer = asked.call();
            let answer = answer.map_err(|why| Fail::passing(format!("{page}: {why}")))?;
            let said = answer.headers().get_all("server-timing").iter();
            let said = said.filter_map(|line| line.to_str().ok());
            let came: Vec<&str> = said
                .flat_map(|line| line.split(','))
                .map(str::trim)
                .filter(|entry| entry.split(';').next() == Some("came"))
                .collect();
            let wanted = format!("came;desc=\"{word}\"");
            if came != [wanted.as_str()] {
                return Err(Fail::new(format!(
                    "{page} was asked with Sec-Fetch-Site: {word} and answers with {came:?} \
                     in Server-Timing: what stands before the website must pass both on"
                )));
            }
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A website of this test's own that says `answer` to what it was asked with.
    fn site(answer: fn(Option<&str>) -> String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut asked = Vec::new();
                let mut byte = [0];
                while !asked.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() == 1 {
                    asked.push(byte[0]);
                }
                let asked = String::from_utf8(asked).unwrap().to_lowercase();
                assert!(asked.starts_with("get /en/authorize http/1.1\r\n"));
                let word = asked
                    .lines()
                    .find_map(|line| line.strip_prefix("sec-fetch-site: "));
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n{}\r\n",
                    answer(word)
                );
                stream.write_all(head.as_bytes()).unwrap();
            }
        });
        format!("http://{address}")
    }

    fn asked(answer: fn(Option<&str>) -> String) -> Result<()> {
        let site = site(answer);
        Web::new(&site).hands_on(&site, "baylee.app")
    }

    #[test]
    fn the_browser_s_word_goes_through_the_front_and_back() {
        asked(|word| format!("Server-Timing: came;desc=\"{}\"\r\n", word.unwrap())).unwrap();
        // beside an entry of the front's own
        asked(|word| {
            format!(
                "Server-Timing: front;dur=1, came;desc=\"{}\"\r\n",
                word.unwrap()
            )
        })
        .unwrap();
    }

    #[test]
    fn a_front_that_keeps_a_word_back_is_named() {
        // the answer's header does not get through; one answer is given to all; a second
        // entry of the same name stands beside it
        for answer in [
            (|_| String::new()) as fn(Option<&str>) -> String,
            |_| "Server-Timing: came;desc=\"same-site\"\r\n".into(),
            |word| {
                let word = word.unwrap();
                format!("Server-Timing: came;desc=\"cross-site\", came;desc=\"{word}\"\r\n")
            },
        ] {
            let why = asked(answer).unwrap_err().to_string();
            assert!(why.contains("Server-Timing"), "{why}");
        }
    }
}
