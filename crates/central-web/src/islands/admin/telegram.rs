//! One administrator's optional settings, on the administration overview.
use super::common::Cx;
use crate::islands::{
    account::reauth,
    central::{Failure, call},
};
use crate::words::{self, Lang};
use central_api::{
    admin::{
        AdminAnswer, AdminRequest,
        telegram::{EVENTS, Settings, State, Target},
    },
    wire::{Request, Response},
};
use leptos::prelude::*;

#[derive(Clone, Copy)]
struct Panel {
    lang: Lang,
    state: RwSignal<Option<State>>,
    busy: RwSignal<bool>,
    failed: RwSignal<bool>,
    again: RwSignal<Option<Settings>>,
}

impl Panel {
    fn request(self, settings: Settings) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.failed.set(false);
        self.again.set(None);
        leptos::task::spawn_local(async move {
            let request = Request::Admin {
                request: AdminRequest::Telegram { settings },
            };
            match call(&request).await {
                Ok(Response::Admin {
                    answer: AdminAnswer::Telegram { state },
                }) => {
                    let _ = self.state.try_set(state);
                }
                Err(Failure::Rejected) if !matches!(settings, Settings::Read) => {
                    let _ = self.again.try_set(Some(settings));
                }
                _ => {
                    let _ = self.failed.try_set(true);
                }
            }
            let _ = self.busy.try_set(false);
        });
    }

    fn slot(self, channel: bool, target: Option<&Target>) -> AnyView {
        let lang = self.lang;
        let german = lang.code() == "de";
        let title = if channel {
            words::tg_channel(lang)
        } else {
            words::tg_private(lang)
        };
        let Some(target) = target else {
            return view!{
                <fieldset disabled=move || self.busy.get()>
                    <legend>{title}</legend>
                    <button class="button button-ghost" type="button" on:click=move |_| self.request(Settings::Issue{channel,german})>{words::tg_link(lang)}</button>
                </fieldset>
            }.into_any();
        };
        let mask = RwSignal::new(target.switches);
        let chat = target.chat.clone();
        let labels = [
            words::tg_messages(lang),
            words::tg_contacts(lang),
            words::tg_feedback(lang),
            words::tg_crashes(lang),
            words::tg_central(lang),
            words::tg_gateway(lang),
            words::tg_client(lang),
            words::tg_registration(lang),
            words::tg_play(lang),
        ];
        let choices=EVENTS.into_iter().zip(labels).map(|(bit,label)|view!{
            <p><label><input type="checkbox" prop:checked=move || mask.get() & bit!=0
                on:change=move |ev|mask.update(|m|if event_target_checked(&ev){*m |= bit;}else{*m &= !bit;})/>" "{label}</label></p>
        }).collect_view();
        view!{
            <fieldset disabled=move || self.busy.get()>
                <legend>{title}" · "{chat}</legend>
                {choices}
                <p class="actions">
                    <button class="button" type="button" on:click=move |_|self.request(Settings::Save{channel,switches:mask.get_untracked(),german})>{words::tg_save(lang)}</button>
                    <button class="button button-ghost" type="button" on:click=move |_|self.request(Settings::Unlink{channel})>{words::tg_remove(lang)}</button>
                </p>
            </fieldset>
        }.into_any()
    }

    fn show(self, state: State) -> AnyView {
        let lang = self.lang;
        let direct = self.slot(false, state.targets.iter().find(|t| !t.channel));
        let channel = self.slot(true, state.targets.iter().find(|t| t.channel));
        let code=state.issued.map(|(code,post)|{
            let start=(!post).then(||view!{
                <a class="button" href=format!("https://t.me/{}?start={code}",state.bot) rel="noreferrer noopener" target="_blank">{words::tg_open(lang)}</a>
            });
            view!{
                <div role="status">
                    <p>{if post{words::tg_post(lang)}else{words::tg_start(lang)}}</p>
                    <p><code style="overflow-wrap:anywhere">{code}</code></p>
                    {start}
                </div>
            }
        });
        view! {
            <p>{words::tg_lead(lang)}</p>
            {code}
            {direct}
            {channel}
            <button type="button" class="button quiet" disabled=move || self.busy.get()
                on:click=move |_|self.request(Settings::Read)>{words::fb_refresh(lang)}</button>
        }
        .into_any()
    }
}

pub(super) fn panel(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let panel = Panel {
        lang,
        state: RwSignal::new(None),
        busy: RwSignal::new(false),
        failed: RwSignal::new(false),
        again: RwSignal::new(None),
    };
    Effect::new(move |_| panel.request(Settings::Read));
    view! {
        {move ||panel.state.get().map(|state|{
            let content=if let Some(action)=panel.again.get(){
                reauth(lang,cx.worker.get_value(),Callback::new(move |()|panel.request(action))).into_any()
            }else{panel.show(state)};
            view!{
                <section class="card admin-part" aria-labelledby="tg-title">
                    <h2 id="tg-title">{words::tg_title(lang)}</h2>
                    {move ||panel.failed.get().then(||view!{<p class="error" role="alert">{words::error_failed(lang)}</p>})}
                    {content}
                </section>
            }
        })}
    }
}
