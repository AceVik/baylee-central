//! Registration and account forms share the same voluntary answers.
use super::{central::call, chat::glyph};
use crate::words::{self, Lang};
use central_api::{
    about::{Answers, SOURCES, Visit},
    wire::{Request, Response},
};
use leptos::prelude::*;

pub(super) async fn offered() -> bool {
    attribute("data-about").is_some()
        && matches!(
            call(&Request::AboutOffered {}).await,
            Ok(Response::AboutOffered { enabled: true })
        )
}

#[derive(Clone, Copy)]
pub(super) struct Fields {
    source: RwSignal<Option<String>>,
    words: RwSignal<String>,
    birth: RwSignal<Option<String>>,
}

impl Fields {
    pub(super) fn new() -> Self {
        Self {
            source: RwSignal::new(None),
            words: RwSignal::new(String::new()),
            birth: RwSignal::new(None),
        }
    }

    fn fill(self, a: Answers) {
        let _ = self.source.try_set(a.source);
        let _ = self.words.try_set(a.words.unwrap_or_default());
        let _ = self.birth.try_set(a.birth);
    }

    fn answers(self) -> Answers {
        Answers {
            source: self.source.get_untracked(),
            words: Some(self.words.get_untracked()),
            birth: self.birth.get_untracked(),
        }
    }

    pub(super) fn visit(self, lang: Lang) -> Visit {
        Visit {
            page_language: Some(lang.code().to_owned()),
            referring_host: attribute("data-via"),
            campaign: attribute("data-from"),
            answers: self.answers(),
        }
    }

    pub(super) fn draw(self, lang: Lang, id: &'static str) -> impl IntoView {
        let chips=SOURCES.into_iter().zip(ICONS).map(move |(source,icon)|{
            let choose=move |_| self.source.update(|s|*s=(s.as_deref()!=Some(source)).then(||source.to_owned()));
            view!{
                <button class="about-chip" type="button" aria-pressed=move || if self.source.get().as_deref()==Some(source) {"true"} else {"false"} on:click=choose>
                    {glyph::glyph(icon)}{label(lang,source)}
                </button>
            }
        }).collect_view();
        view! {
            <fieldset class="about-answers">
                <legend>{words::about_ask(lang)}</legend>
                <div class="about-chips">{chips}</div>
                <label>{words::about_words(lang)}
                    <input type="text" autocomplete="off" maxlength="120" prop:value=move || self.words.get() on:input=move |e|self.words.set(event_target_value(&e))/>
                </label>
                <label for=id>{words::profile_birth_date(lang)}</label>
                <input id=id type="date" min="1900-01-01" autocomplete="off" prop:value=move || self.birth.get().unwrap_or_default()
                    on:input=move |e|{let v=event_target_value(&e);self.birth.set((!v.is_empty()).then_some(v));}/>
                <p class="hint">{words::about_why(lang)}</p>
            </fieldset>
        }
    }
}

/// Hydrated sign-in links are rebuilt in the browser after the server renders them.
pub(super) fn registration_link(mut link: String) -> String {
    for (name, value) in [
        (
            "from",
            attribute("data-from").filter(|s| central_api::about::campaign(s)),
        ),
        (
            "via",
            attribute("data-via").filter(|s| central_api::about::host(s)),
        ),
    ] {
        if let Some(value) = value {
            link.push(if link.contains('?') { '&' } else { '?' });
            link.push_str(name);
            link.push('=');
            link.push_str(&value);
        }
    }
    link
}

fn attribute(key: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()?
            .document()?
            .document_element()?
            .get_attribute(key)
            .filter(|s| !s.is_empty())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = key;
        None
    }
}

pub(super) fn label(lang: Lang, key: &str) -> &'static str {
    match key {
        "youtube" => words::about_youtube(lang),
        "twitch" => words::about_twitch(lang),
        "reddit" => words::about_reddit(lang),
        "search" => words::about_search(lang),
        "discord" => words::about_discord(lang),
        "tiktok" => words::about_tiktok(lang),
        "instagram" => words::about_instagram(lang),
        "x" => words::about_x(lang),
        "friend" => words::about_friend(lang),
        "forum" => words::about_forum(lang),
        "news" => words::about_news(lang),
        "github" => words::about_github(lang),
        "event" => words::about_event(lang),
        _ => words::about_other(lang),
    }
}

// One neutral outline for each choice, in SOURCES order.
use glyph::Shape::{self, Circle, Path};
const ICONS: [&[Shape]; 14] = [
    &[Path("M3 5h18v13H3z M9 9l5 3-5 3z M8 21h8")],
    &[
        Circle("12", "12", "2"),
        Path("M7 7q-5 5 0 10 M17 7q5 5 0 10 M4 4q-8 8 0 16 M20 4q8 8 0 16"),
    ],
    &[Circle("10", "10", "6"), Path("m15 15 6 6 M8 10h4")],
    &[Path("M3 5h18v12H9l-5 4v-4H3z M7 9h10 M7 13h6")],
    &[Path(
        "M3 14v-3a9 9 0 0 1 18 0v5h-4v-6h4 M3 10h4v6H3z M19 16q0 5-7 5",
    )],
    &[Path("M6 3h12v18H6z M10 8l5 3-5 3z M11 18h2")],
    &[Path("M3 7h5l2-3h4l2 3h5v13H3z"), Circle("12", "13", "4")],
    &[Path("M3 9h6l11-5v15L9 14H3z M6 14l2 6h3l-2-6")],
    &[
        Circle("9", "8", "3"),
        Circle("17", "9", "2"),
        Path("M3 20v-1a6 6 0 0 1 12 0v1 M16 14q5 0 5 6"),
    ],
    &[
        Circle("12", "12", "9"),
        Path("M3 12h18 M12 3q9 9 0 18 M12 3q-9 9 0 18"),
    ],
    &[Path(
        "M4 3h14v16q0 2 2 2H6q-2 0-2-2z M18 9h3v10q0 2-1 2 M7 7h8 M7 11h3v5H7z M13 11h2 M13 15h2",
    )],
    &[Path("m7 7-5 5 5 5 M17 7l5 5-5 5 M14 4l-4 16")],
    &[Path("M3 6h18v15H3z M3 10h18 M8 3v5 M16 3v5 M8 15l3 3 5-5")],
    &[
        Circle("12", "12", "9"),
        Path("M7 12h.1 M12 12h.1 M17 12h.1"),
    ],
];

pub(super) fn section(lang: Lang, enabled: RwSignal<bool>) -> impl IntoView {
    let fields = Fields::new();
    let ready = RwSignal::new(false);
    let status = RwSignal::new(None::<&'static str>);
    let busy = RwSignal::new(false);
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            if offered().await {
                let _ = enabled.try_set(true);
                if let Ok(Response::AboutYou { answers }) = call(&Request::AboutYou {}).await {
                    fields.fill(answers);
                    let _ = ready.try_set(true);
                } else {
                    let _ = status.try_set(Some(words::error_again(lang)));
                }
            }
        });
    });
    let save = move |clear: bool| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        status.set(None);
        let answers = if clear {
            Answers::default()
        } else {
            fields.answers()
        };
        leptos::task::spawn_local(async move {
            let note = match call(&Request::SaveAbout {
                answers: answers.clone(),
            })
            .await
            {
                Ok(Response::Done) => {
                    fields.fill(answers);
                    words::profile_personal_saved(lang)
                }
                Ok(Response::TooYoung {}) => words::register_error_age(lang),
                _ => words::error_again(lang),
            };
            let _ = status.try_set(Some(note));
            let _ = busy.try_set(false);
        });
    };
    move || {
        enabled.get().then(||view!{
        <section class="card">
            <h2>{words::about_you_title(lang)}</h2>
            {move || ready.get().then(||view!{
                <form class="form" method="post" on:submit=move |e|{e.prevent_default();save(false);}>
                    <fieldset disabled=move || busy.get() class="about-answers">
                        {fields.draw(lang,"about-birth")}
                        <div class="actions">
                            <button type="submit" class="button primary">{words::profile_personal_save(lang)}</button>
                            <button type="button" class="button quiet" on:click=move |_|save(true)>{words::about_remove(lang)}</button>
                        </div>
                    </fieldset>
                </form>
            })}
            <p role="status">{move || status.get()}</p>
        </section>
    })
    }
}
