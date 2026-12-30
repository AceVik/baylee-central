//! A new version is announced once: when it is newer than every one seen since
//! the bot was set up. A restart, a way back, two gateways on two versions and
//! the website's older fallback copy therefore say nothing.
use super::{AccountStore, ConnectionTrait, Error, TransactionTrait, statement, unavailable};
use sea_orm::DatabaseTransaction;

/// Whose version it is.
#[derive(Clone, Copy)]
pub(super) enum Product {
    Central,
    Gateway,
    Client,
}

impl AccountStore {
    /// Compare what the official gateway said in its last heartbeats.
    /// # Errors
    /// Database failure.
    pub async fn telegram_gateway_release(&self) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        let rows = tx
            .query_all_raw(statement(
                "SELECT version FROM central_identity.gateways WHERE official AND deleted_at IS NULL
                 AND last_seen>clock_timestamp()-interval '5 minutes'",
                vec![],
            ))
            .await
            .map_err(unavailable)?;
        for row in rows {
            let version: String = row.try_get("", "version").map_err(unavailable)?;
            seen(&tx, &version, Product::Gateway).await?;
        }
        tx.commit().await.map_err(unavailable)
    }

    /// Compare the client tag that the website actually offers.
    /// # Errors
    /// Database failure.
    pub async fn telegram_client_release(&self, version: &str) -> Result<(), Error> {
        let tx = self.db.begin().await.map_err(unavailable)?;
        seen(&tx, version, Product::Client).await?;
        tx.commit().await.map_err(unavailable)
    }
}

/// The first version seen is where the comparison begins and announces nothing.
pub(super) async fn seen(
    tx: &DatabaseTransaction,
    version: &str,
    product: Product,
) -> Result<(), Error> {
    let (column, event) = match product {
        Product::Central => ("central_version", 16),
        Product::Gateway => ("gateway_version", 32),
        Product::Client => ("client_version", 64),
    };
    let Some(row) = tx
        .query_one_raw(statement(
            &format!("SELECT {column} AS newest FROM central_identity.telegram_state WHERE bot IS NOT NULL FOR UPDATE"),
            vec![],
        ))
        .await
        .map_err(unavailable)?
    else {
        return Ok(());
    };
    let newest: Option<String> = row.try_get("", "newest").map_err(unavailable)?;
    if newest.as_deref().is_some_and(|old| !newer(version, old)) {
        return Ok(());
    }
    tx.execute_raw(statement(
        &format!("UPDATE central_identity.telegram_state SET {column}=$1"),
        vec![version.into()],
    ))
    .await
    .map_err(unavailable)?;
    if newest.is_some() {
        tx.execute_raw(statement(
            "INSERT INTO central_identity.telegram_jobs(target,event,version)
             SELECT id,$2,left($1,128) FROM central_identity.telegram_enabled WHERE mask & $2<>0",
            vec![version.into(), event.into()],
        ))
        .await
        .map_err(unavailable)?;
    }
    Ok(())
}

/// Numbers sort before words, as in Semantic Versioning.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part<'a> {
    Number(u64),
    Text(&'a str),
}

fn parts(text: &str) -> Vec<Part<'_>> {
    text.as_bytes()
        .chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit())
        .scan(0, |at, run| {
            let from = *at;
            *at += run.len();
            text.get(from..*at)
        })
        .map(|run| run.parse().map_or(Part::Text(run), Part::Number))
        .collect()
}

/// Whether `new` comes after `old`: Semantic Versioning, except that a number
/// inside a word counts as one, because Central's own are `beta.o9`, `beta.o10`.
fn newer(new: &str, old: &str) -> bool {
    let key = |version: &str| {
        let version = version.split('+').next().unwrap_or_default();
        let version = version.strip_prefix('v').unwrap_or(version);
        let (core, pre) = version
            .split_once('-')
            .map_or((version, None), |(core, pre)| (core, Some(pre)));
        (
            core.to_owned(),
            pre.is_none(),
            pre.unwrap_or_default().to_owned(),
        )
    };
    let (new, old) = (key(new), key(old));
    (parts(&new.0), new.1, parts(&new.2)) > (parts(&old.0), old.1, parts(&old.2))
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn only_a_later_version_is_newer() {
        let order = [
            "0.2.2-beta",
            "0.2.2-beta.1",
            "0.2.2-beta.2",
            "0.2.2-beta.o9",
            "0.2.2-beta.o10",
            "0.2.2",
            "v0.2.10",
            "v0.10.0-beta.1",
            "0.10.0",
        ];
        for (at, one) in order.iter().enumerate() {
            for (other, two) in order.iter().enumerate() {
                assert_eq!(newer(one, two), at > other, "{one} {two}");
            }
        }
        for same in ["v0.10.0", "0.10.0+build.7"] {
            assert!(!newer(same, "0.10.0") && !newer("0.10.0", same));
        }
        // Not a version at all, or not even whole letters around a number.
        for odd in ["", "é1é", "99999999999999999999999"] {
            assert!(!newer(odd, odd));
        }
    }
}
