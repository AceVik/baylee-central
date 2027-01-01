//! One short transaction on each side of the network call. A lease belongs
//! to one batch and cannot complete work leased again after a restart.
use super::{
    AccountStore, ConnectionTrait, Error, TransactionTrait, Uuid, remove, statement, unavailable,
};
use sea_orm::QueryResult;

/// Most lines of one message, and most events told in them.
const LINES: usize = 8;
const EVENTS: i64 = 200;

/// A single plain text message. Events that read the same share a line.
pub struct Batch {
    target: Uuid,
    lease: Uuid,
    events: usize,
    /// Signed Telegram chat id.
    pub chat: i64,
    /// No report text, message body or login.
    pub text: String,
}

/// Acknowledgement from the provider.
pub enum Outcome {
    /// Accepted.
    Sent,
    /// Chat is gone or no longer private.
    Blocked,
    /// Temporary failure, optionally with a minimum retry delay.
    Retry(Option<u32>),
}

impl AccountStore {
    /// Lease one ready batch for ninety seconds. No database connection
    /// stays open during the provider request.
    /// # Errors
    /// Database failure.
    pub async fn claim_telegram(&self) -> Result<Option<Batch>, Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let Some(row)=tx.query_one_raw(statement(
            "SELECT t.id,t.chat,t.german,e.mask,pg_catalog.uuidv7() AS lease
            FROM central_identity.telegram_targets t
            JOIN central_identity.telegram_enabled e ON e.id=t.id
            JOIN central_identity.accounts a ON a.id=t.account_id AND a.credential IS NOT NULL
            JOIN central_identity.telegram_state s ON s.pause_until<=clock_timestamp()
            JOIN LATERAL (SELECT j.due FROM central_identity.telegram_jobs j
                WHERE j.target=t.id AND j.due<=statement_timestamp() AND j.event & e.mask<>0 ORDER BY j.due LIMIT 1) q ON true
            WHERE t.next_send<=clock_timestamp() ORDER BY q.due,t.id LIMIT 1 FOR NO KEY UPDATE OF t SKIP LOCKED",vec![]
        )).await.map_err(unavailable)? else {return Ok(None)};
        let target: Uuid = row.try_get("", "id").map_err(unavailable)?;
        let lease: Uuid = row.try_get("", "lease").map_err(unavailable)?;
        let german: bool = row.try_get("", "german").map_err(unavailable)?;
        let mask: i32 = row.try_get("", "mask").map_err(unavailable)?;
        let items=tx.query_all_raw(statement("SELECT j.id,j.event,j.peer,j.label,j.version,j.signature,j.amount,a.display_name,g.name
            FROM central_identity.telegram_jobs j LEFT JOIN central_identity.accounts a ON a.id=j.peer
            LEFT JOIN central_identity.gateways g ON g.id=j.gateway
            WHERE j.target=$1 AND j.due<=statement_timestamp() AND j.event & $2<>0
            ORDER BY j.due,j.id LIMIT $3 FOR UPDATE OF j SKIP LOCKED",
            vec![target.into(),mask.into(),EVENTS.into()])).await.map_err(unavailable)?;
        let mut lines = Vec::new();
        let mut taken = Vec::new();
        for item in &items {
            if fold(
                &mut lines,
                Line::read(item, german, self.deployment.site())?,
            ) {
                taken.push(item.try_get::<Uuid>("", "id").map_err(unavailable)?);
            }
        }
        if taken.is_empty() {
            return Ok(None);
        }
        let events = taken.len();
        tx.execute_raw(statement("UPDATE central_identity.telegram_jobs SET lease=$2,due=clock_timestamp()+interval '90 seconds' WHERE id=ANY($1)",
            vec![taken.into(),lease.into()])).await.map_err(unavailable)?;
        let text = lines
            .iter()
            .map(Line::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        tx.execute_raw(statement("UPDATE central_identity.telegram_targets SET next_send=clock_timestamp()+interval '4 seconds' WHERE id=$1",vec![target.into()])).await.map_err(unavailable)?;
        tx.commit().await.map_err(unavailable)?;
        Ok(Some(Batch {
            target,
            lease,
            events,
            chat: row.try_get("", "chat").map_err(unavailable)?,
            text,
        }))
    }

    /// Check consent and inbox fetches again after a channel check.
    /// # Errors
    /// Database failure.
    pub async fn telegram_current(&self, batch: &Batch) -> Result<bool, Error> {
        let rows=self.db.query_all_raw(statement("SELECT j.id FROM central_identity.telegram_jobs j JOIN central_identity.telegram_enabled e ON e.id=j.target
            WHERE j.target=$1 AND j.lease=$2 AND j.due>clock_timestamp() AND j.event & e.mask<>0",
            vec![batch.target.into(),batch.lease.into()])).await.map_err(unavailable)?;
        Ok(rows.len() == batch.events)
    }

    /// Complete only this batch. A sent message marker remains until a
    /// recipient device fetches the conversation's latest delivery, that of
    /// a contact request for a day.
    /// # Errors
    /// Database failure. The lease then expires.
    pub async fn finish_telegram(&self, batch: &Batch, outcome: Outcome) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let keys = || vec![batch.target.into(), batch.lease.into()];
        match outcome {
            Outcome::Blocked => remove(&tx, batch.chat, Some(batch.target)).await?,
            Outcome::Sent => {
                tx.execute_raw(statement("DELETE FROM central_identity.telegram_jobs WHERE target=$1 AND lease=$2 AND event NOT IN (1,2)",keys())).await.map_err(unavailable)?;
                tx.execute_raw(statement("UPDATE central_identity.telegram_jobs SET due='infinity',lease=NULL WHERE target=$1 AND lease=$2",keys())).await.map_err(unavailable)?;
            }
            Outcome::Retry(delay) => {
                if let Some(seconds) = delay {
                    tx.execute_raw(statement("UPDATE central_identity.telegram_state SET pause_until=greatest(pause_until,clock_timestamp()+make_interval(secs=>$1))",
                        vec![f64::from(seconds).into()])).await.map_err(unavailable)?;
                }
                tx.execute_raw(statement("UPDATE central_identity.telegram_jobs SET lease=NULL,attempts=least(attempts+1,10),
                    due=clock_timestamp()+make_interval(secs=>least(900,5*(1<<attempts))) WHERE target=$1 AND lease=$2",keys())).await.map_err(unavailable)?;
            }
        }
        tx.commit().await.map_err(unavailable)
    }

    /// Bounded expiry of abandoned codes and queued metadata.
    /// # Errors
    /// Database failure.
    pub async fn telegram_sweep(&self) -> Result<(), Error> {
        self.db
            .execute_raw(statement(
                "DELETE FROM central_identity.telegram_codes WHERE expires<=clock_timestamp()",
                vec![],
            ))
            .await
            .map_err(unavailable)?;
        self.db.execute_raw(statement("DELETE FROM central_identity.telegram_jobs WHERE id IN (SELECT id FROM central_identity.telegram_jobs
            WHERE created<clock_timestamp()-interval '7 days' AND due<>'infinity'
                OR event=2 AND created<clock_timestamp()-interval '1 day' AND due='infinity' ORDER BY created LIMIT 500)",vec![])).await.map_err(unavailable)?;
        Ok(())
    }
}

// Plain text still auto-links. Do not copy punctuation usable for URLs,
// mentions or markup, direction controls, separators or a second line.
fn plain(value: Option<&str>) -> String {
    value
        .unwrap_or("–")
        .chars()
        .take(64)
        .map(|c| match c {
            '.' => '·',
            ' ' | '-' | '_' | '+' | '–' => c,
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect()
}

// Keep the decimal points of release numbers but never form a domain
// from a version supplied by a reporter or gateway.
fn release(value: Option<&str>) -> String {
    let clean = plain(value);
    let mut chars = clean.chars().peekable();
    let mut output = String::new();
    let mut digit = false;
    while let Some(c) = chars.next() {
        if c == '·' && digit && chars.peek().is_some_and(char::is_ascii_digit) {
            output.push('.');
        } else {
            output.push(c);
        }
        digit = c.is_ascii_digit();
    }
    output
}

/// What one event says, and whose or which it is: two people of one name and
/// two different crashes never share a line.
#[derive(PartialEq)]
struct Said {
    text: String,
    peer: Option<Uuid>,
    signature: Option<String>,
}

struct Line {
    said: Said,
    amount: i64,
}

/// Add an event to its line, or a line for it. False once the message is full.
fn fold(lines: &mut Vec<Line>, new: Line) -> bool {
    if let Some(line) = lines.iter_mut().find(|line| line.said == new.said) {
        line.amount = line.amount.saturating_add(new.amount);
    } else if lines.len() < LINES {
        lines.push(new);
    } else {
        return false;
    }
    true
}

impl std::fmt::Display for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.amount > 1 {
            write!(f, "{} × ", self.amount)?;
        }
        f.write_str(&self.said.text)
    }
}

impl Line {
    fn read(row: &QueryResult, german: bool, site: &str) -> Result<Self, Error> {
        Ok(Self {
            said: Said {
                text: words(row, german, site)?,
                peer: row.try_get("", "peer").map_err(unavailable)?,
                signature: row.try_get("", "signature").map_err(unavailable)?,
            },
            amount: row.try_get("", "amount").map_err(unavailable)?,
        })
    }
}

/// One event in words; `site` is the website the deployment links to.
fn words(row: &QueryResult, de: bool, site: &str) -> Result<String, Error> {
    let event: i32 = row.try_get("", "event").map_err(unavailable)?;
    let value = |key: &str| row.try_get::<Option<String>>("", key).map_err(unavailable);
    let version = release(value("version")?.as_deref());
    let name = plain(value("display_name")?.as_deref());
    let word = |german: &'static str, english: &'static str| if de { german } else { english };
    let text = match event {
        1 => format!("{} {name}", word("Nachricht von", "Message from")),
        2 => format!(
            "{} {name}",
            word("Kontaktanfrage von", "Contact request from")
        ),
        4 | 8 => {
            let label = value("label")?;
            let kind = match label.as_deref() {
                Some("bug") => word("Fehler", "Bug"),
                Some("improvement") => word("Vorschlag", "Suggestion"),
                Some("crash") => word("Absturz", "Crash"),
                Some("other") => word("Sonstiges", "Other"),
                _ => "Feedback",
            };
            format!(
                "{kind} · {version} {site}/{}/account/admin/feedback",
                word("de", "en")
            )
        }
        16 | 32 | 64 => {
            let product = match event {
                16 => "Central",
                32 => "Gateway",
                _ => "Client",
            };
            format!("{product} {version} {}", word("ist live", "is live"))
        }
        128 => word("Neue Registrierung", "New registration").to_owned(),
        256 => format!(
            "{} {}",
            word("Erstes Spiel auf", "First play on"),
            plain(value("name")?.as_deref())
        ),
        _ => return Err(Error::Unavailable),
    };
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{Line, Said, fold, plain};
    #[test]
    fn names_stay_one_plain_line() {
        assert_eq!(super::release(Some("v0.6.1-beta.3")), "v0.6.1-beta·3");
        assert_eq!(super::release(Some("a.example")), "a·example");
        assert_eq!(
            plain(Some("A\n@b<>&https://x.de\u{202e}")),
            "A  b   https   x·de "
        );
        assert_eq!(plain(Some(&"x".repeat(90))).len(), 64);
    }

    #[test]
    fn what_reads_the_same_shares_a_line_and_a_message_stays_short() {
        let line = |text: &str, signature: Option<&str>| Line {
            said: Said {
                text: text.into(),
                peer: None,
                signature: signature.map(Into::into),
            },
            amount: 1,
        };
        let mut lines = Vec::new();
        for _ in 0..100 {
            assert!(fold(&mut lines, line("New registration", None)));
        }
        for signature in 0..7 {
            let signature = signature.to_string();
            assert!(fold(&mut lines, line("Crash", Some(&signature))));
        }
        assert!(!fold(&mut lines, line("Crash", Some("another"))));
        assert!(fold(&mut lines, line("Crash", Some("6"))));
        let text: Vec<_> = lines.iter().map(Line::to_string).collect();
        assert_eq!(text[0], "100 × New registration");
        assert_eq!((text[1].as_str(), text[7].as_str()), ("Crash", "2 × Crash"));
        assert_eq!(text.len(), 8);
    }
}
