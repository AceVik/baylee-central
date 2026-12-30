//! The devices that sign in to the account with a key of their own
//! (`docs/accounts/device-sign-in.md`), on the page of its sign-ins: which they are, when
//! each was added and last used, and the way to remove one or all. They are added from
//! the game client alone, so the section is there once there is one, and stays after the
//! last was removed here, to say so. A Central that knows none of this answers nothing,
//! and nobody sees it.
use super::{
    account::{Problem, problem_text},
    central::{Failure, call},
    chat::glyph,
};
use crate::words::{self, Lang};
use central_api::{
    device::{DeviceInfo, DevicePlatform},
    owner::{OwnerAnswer, OwnerRequest},
    wire::{Request, Response},
};
use leptos::prelude::*;

/// What a system is called: its own name, the same in every language.
fn system(lang: Lang, platform: DevicePlatform) -> &'static str {
    match platform {
        DevicePlatform::Android => "Android",
        DevicePlatform::Macos => "macOS",
        DevicePlatform::Windows => "Windows",
        DevicePlatform::Other => words::devices_other(lang),
    }
}

/// The account's devices, the newest first.
async fn read() -> Result<Vec<DeviceInfo>, Failure> {
    match call(&Request::Owner {
        request: OwnerRequest::Devices {},
    })
    .await
    {
        Ok(Response::Owner {
            answer: OwnerAnswer::Devices { devices },
        }) => Ok(devices),
        Ok(_) => Err(Failure::Malformed),
        Err(failure) => Err(failure),
    }
}

/// The export's file with the devices under `sign_in_devices`: Central's own answer
/// leaves them out for the released clients that decode it strictly. A Central from before
/// the devices refuses the question and has none to name; any other failure leaves no file,
/// so that none is saved that lacks them unsaid.
pub async fn exported(file: String) -> Option<String> {
    match read().await {
        Ok(devices) => merged(&file, &devices),
        Err(Failure::Rejected) => Some(file),
        Err(_) => None,
    }
}

fn merged(file: &str, devices: &[DeviceInfo]) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(file).ok()?;
    value.as_object_mut()?.insert(
        "sign_in_devices".into(),
        serde_json::to_value(devices).ok()?,
    );
    serde_json::to_string_pretty(&value).ok()
}

/// One device, with the way to remove it.
fn row(lang: Lang, info: &DeviceInfo, remove: Callback<Option<[u8; 16]>>) -> impl IntoView + use<> {
    let id = info.id;
    let used = info.last_used_at.map_or_else(
        || words::devices_never(lang).into_any(),
        |seconds| super::time::format_datetime_local(lang, seconds).into_any(),
    );
    view! {
        <li class="card">
            <h3><bdi translate="no">{info.label.clone()}</bdi></h3>
            <dl class="facts">
                <dt>{words::devices_system(lang)}</dt>
                <dd>{system(lang, info.platform)}</dd>
                <dt>{words::devices_added(lang)}</dt>
                <dd>{super::time::format_datetime_local(lang, info.added_at)}</dd>
                <dt>{words::devices_used(lang)}</dt>
                <dd>{used}</dd>
            </dl>
            <p class="actions">
                <button type="button" class="button danger" aria-label=format!("{} ({})", words::devices_remove(lang), info.label) on:click=move |_| remove.run(Some(id))>
                    {glyph::glyph(glyph::TRASH_2)}
                    <span>{words::devices_remove(lang)}</span>
                </button>
            </p>
        </li>
    }
}

/// The section.
pub fn section(lang: Lang) -> AnyView {
    let found = RwSignal::new(None::<Vec<DeviceInfo>>);
    let notice = RwSignal::new(None::<&'static str>);
    let load = move || {
        leptos::task::spawn_local(async move {
            if let Ok(devices) = read().await {
                found.set(Some(devices));
            }
        });
    };
    Effect::new(move |_| load());
    let remove = Callback::new(move |device: Option<[u8; 16]>| {
        leptos::task::spawn_local(async move {
            let (request, said) = match device {
                Some(device) => (
                    OwnerRequest::RemoveDevice { device },
                    words::devices_removed(lang),
                ),
                None => (
                    OwnerRequest::RemoveDevices {},
                    words::devices_removed_all(lang),
                ),
            };
            let removed = call(&Request::Owner { request }).await;
            notice.set(Some(match removed {
                Ok(_) => said,
                Err(failure) => problem_text(lang, Problem::outside_sign_in(failure)),
            }));
            // The row that held the focus goes with the list.
            super::focus::after_render("#devices-title");
            load();
        });
    });
    (move || {
        found.with(|found| {
            let said = notice.with(Option::is_some);
            found
                .as_ref()
                .filter(|list| said || !list.is_empty())
                .map(|list| {
                    let rows = if list.is_empty() {
                        view! { <p class="meta">{words::devices_none(lang)}</p> }.into_any()
                    } else {
                        let rows = list
                            .iter()
                            .map(|info| row(lang, info, remove))
                            .collect_view();
                        view! { <ul class="sessions">{rows}</ul> }.into_any()
                    };
                    let all = (list.len() > 1).then(|| {
                        view! {
                            <p class="actions">
                                <button type="button" class="button danger" id="devices-remove-all" on:click=move |_| remove.run(None)>
                                    {glyph::glyph(glyph::TRASH_2)}
                                    <span>{words::devices_remove_all(lang)}</span>
                                </button>
                            </p>
                        }
                    });
                    view! {
                        <section class="card" aria-labelledby="devices-title">
                            <h2 id="devices-title" tabindex="-1">{words::devices_title(lang)}</h2>
                            <p>{words::devices_lead(lang)}</p>
                            {rows}
                            {all}
                            <p class="meta" role="status">{move || notice.get()}</p>
                        </section>
                    }
                })
        })
    })
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_export_s_file_names_the_devices_and_keeps_the_rest() {
        let device = DeviceInfo {
            id: [1; 16],
            label: "A \"phone\"".into(),
            platform: DevicePlatform::Android,
            added_at: 5,
            last_used_at: None,
        };
        let file = merged(r#"{"username":"person"}"#, &[device]).unwrap();
        let value: serde_json::Value = serde_json::from_str(&file).unwrap();
        assert_eq!(value["username"], "person");
        assert_eq!(value["sign_in_devices"][0]["label"], "A \"phone\"");
        assert_eq!(value["sign_in_devices"][0]["platform"], "android");
        assert!(value["sign_in_devices"][0]["last_used_at"].is_null());
        let none = merged("{}", &[]).unwrap();
        assert!(none.contains("\"sign_in_devices\": []"));
        assert!(merged("[]", &[]).is_none(), "no file of ours");
    }

    #[test]
    fn a_system_has_its_own_name_and_the_rest_a_word() {
        for lang in Lang::ALL {
            assert_eq!(system(lang, DevicePlatform::Macos), "macOS");
            assert_ne!(system(lang, DevicePlatform::Other), "");
        }
    }
}
