//! Merge the separately paginated records of play (Daily and Weekly tasks,
//! the Tower's runs, the Echoes receipts, ranked play) into the account's
//! downloadable file. No page of the site shows them, the game client does; the download
//! carries what Central keeps of them. So it does the account's chosen
//! status (`docs/website/push-socket.md` §"Status"), which Central's export leaves
//! out for the released clients that decode it strictly.
use super::{
    central::{Failure, call},
    session,
};
use central_api::{challenges as api, wire};
mod echoes;
mod ranked;
mod tower;

async fn about(file: &mut serde_json::Value) -> Result<(), Failure> {
    if super::about::offered().await {
        let wire::Response::DownloadAbout { details } =
            call(&wire::Request::DownloadAbout {}).await?
        else {
            return Err(Failure::Malformed);
        };
        file.as_object_mut().ok_or(Failure::Malformed)?.insert(
            "about_you".into(),
            serde_json::to_value(details).map_err(|_| Failure::Malformed)?,
        );
    }
    Ok(())
}

async fn request(request: api::Request) -> Result<api::Response, Failure> {
    match call(&wire::Request::Challenges { request }).await? {
        wire::Response::Challenges { response } => Ok(response),
        _ => Err(Failure::Malformed),
    }
}

/// The browser bounds the download to 7680 rows per dataset. The file explicitly marks
/// an incomplete dataset, matching the account export's existing bounded-list convention.
pub(crate) async fn merged(file: &str) -> Result<String, Failure> {
    let stamp = session::login_stamp().ok_or(Failure::Rejected)?;
    let mut file: serde_json::Value = serde_json::from_str(file).map_err(|_| Failure::Malformed)?;
    if file.get("admin").and_then(serde_json::Value::as_bool) == Some(true) {
        use central_api::admin::{AdminAnswer, AdminRequest, telegram::Settings};
        let wire::Response::Admin {
            answer: AdminAnswer::Telegram { state },
        } = call(&wire::Request::Admin {
            request: AdminRequest::Telegram {
                settings: Settings::Read,
            },
        })
        .await?
        else {
            return Err(Failure::Malformed);
        };
        if let Some(state) = state {
            file.as_object_mut().ok_or(Failure::Malformed)?.insert(
                "telegram".into(),
                serde_json::to_value(state.targets).map_err(|_| Failure::Malformed)?,
            );
        }
    }
    let mut datasets = serde_json::Map::new();
    for (table, name) in [
        (api::ExportTable::Participation, "participation"),
        (api::ExportTable::Attempts, "attempts"),
    ] {
        let mut after = None;
        let mut all = Vec::new();
        for _ in 0..256 {
            let api::Response::Export {
                entries,
                after: next,
            } = request(api::Request::Export { table, after }).await?
            else {
                return Err(Failure::Malformed);
            };
            api::validate_export_page(table, after, &entries, next)
                .map_err(|_| Failure::Malformed)?;
            all.extend(entries);
            after = next;
            if after.is_none() {
                break;
            }
        }
        datasets.insert(
            name.into(),
            serde_json::json!({ "entries": all, "complete": after.is_none(), "after": after }),
        );
    }
    file.as_object_mut()
        .ok_or(Failure::Malformed)?
        .insert("challenges".into(), datasets.into());
    file.as_object_mut()
        .ok_or(Failure::Malformed)?
        .insert("tower".into(), tower::runs().await?);
    file.as_object_mut()
        .ok_or(Failure::Malformed)?
        .insert("tower_echoes".into(), echoes::receipts().await?);
    file.as_object_mut()
        .ok_or(Failure::Malformed)?
        .insert("ranked".into(), ranked::datasets().await?);
    let wire::Response::Presence { choice } = call(&wire::Request::Presence).await? else {
        return Err(Failure::Malformed);
    };
    file.as_object_mut()
        .ok_or(Failure::Malformed)?
        .insert("presence".into(), choice.name().into());
    about(&mut file).await?;
    match call(&wire::Request::OwnDeckCovers {}).await {
        Ok(wire::Response::OwnDeckCovers { decks }) if decks.valid() => {
            file.as_object_mut().ok_or(Failure::Malformed)?.insert(
                "deck_covers".into(),
                serde_json::to_value(decks).map_err(|_| Failure::Malformed)?,
            );
        }
        // An older Central has no such dataset.
        Err(Failure::Rejected) => {}
        Ok(_) => return Err(Failure::Malformed),
        Err(err) => return Err(err),
    }
    match super::central::export_profile_details().await {
        Ok(details) => {
            let details = serde_json::to_value(details).map_err(|_| Failure::Malformed)?;
            file.as_object_mut()
                .ok_or(Failure::Malformed)?
                .insert("profile_details".into(), details);
        }
        Err(Failure::Rejected) => {}
        Err(err) => return Err(err),
    }
    if session::login_stamp().as_ref() != Some(&stamp) {
        return Err(Failure::Rejected);
    }
    serde_json::to_string_pretty(&file).map_err(|_| Failure::Malformed)
}
