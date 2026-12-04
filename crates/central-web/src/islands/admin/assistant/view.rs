//! The assistant's page as it is drawn: the figures of what stands now
//! (the state, the provider, the key, the day's requests), the form's cards
//! (the switch, the provider with its key, the tiers side by side, the
//! limits) and the bar that saves, discards or fills in the defaults.
//!
//! The figures say what is saved and what the running service counts; the
//! form says what is typed. Nothing typed changes a figure before it is
//! saved.

use central_api::assistant::settings::{
    ApiKind, Effort, KeyState, MAX_DAILY_ALL, MAX_DAILY_PER_ACCOUNT, MAX_RUNNING, MAX_TIER_SECS,
    MAX_TOKENS, MIN_TOKENS, MIN_WITHIN_SECS,
};
use leptos::prelude::*;

use super::fields::{Fields, TIER_IDS, TierIds};
use super::{KEY_MAX, MODEL_MAX, Page, Stage, Stored, URL_MAX};
use crate::islands::account::when;
use crate::islands::admin::parts::{self, Figure, Tone};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::islands::number::{self, Number};
use crate::words::{self, Lang};

/// How the assistant stands, from what is saved and what the desk counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    /// Switched off.
    Off,
    /// On, and offered where the desk says so.
    On,
    /// On, and the provider rests after it refused or failed.
    Paused,
    /// On, and the day's requests are spent for everyone.
    Spent,
    /// On, and nothing is offered for another reason (no usable key, no
    /// request allowed to a player).
    Idle,
}

/// How the assistant stands. A service without a desk counts nothing, so
/// the switch alone says it.
pub(super) fn standing(stored: &Stored) -> Standing {
    match (stored.enabled, stored.usage) {
        (false, _) => Standing::Off,
        (true, None) => Standing::On,
        (true, Some(usage)) if usage.offered => Standing::On,
        (true, Some(usage)) if usage.resting => Standing::Paused,
        (true, Some(usage)) if usage.today >= stored.daily_all => Standing::Spent,
        (true, Some(_)) => Standing::Idle,
    }
}

/// How the assistant stands, in a word.
pub(super) fn standing_word(lang: Lang, standing: Standing) -> &'static str {
    match standing {
        Standing::Off => words::assistant_admin_state_off(lang),
        Standing::On => words::assistant_admin_state_on(lang),
        Standing::Paused => words::assistant_admin_state_paused(lang),
        Standing::Spent => words::assistant_admin_state_spent(lang),
        Standing::Idle => words::assistant_admin_state_idle(lang),
    }
}

/// The state's figure: on or off, and why nothing is offered where it is on.
fn state_figure(lang: Lang, stored: &Stored) -> Figure {
    let standing = standing(stored);
    let (sub, tone) = match standing {
        Standing::Off => (words::assistant_admin_sub_off(lang), Tone::Calm),
        // whether it is offered is the desk's to say
        Standing::On if stored.usage.is_none() => ("", Tone::Good),
        Standing::On => (words::assistant_admin_sub_on(lang), Tone::Good),
        Standing::Paused => (words::assistant_admin_sub_paused(lang), Tone::Warn),
        Standing::Spent => (words::assistant_admin_sub_spent(lang), Tone::Warn),
        Standing::Idle => (words::assistant_admin_sub_idle(lang), Tone::Warn),
    };
    Figure {
        mark: glyph::POWER,
        label: words::assistant_admin_state(lang),
        value: standing_word(lang, standing).to_owned(),
        sub: sub.to_owned(),
        tone,
        share: None,
        go: None,
    }
}

/// The key's figure: whether one is stored, for which host and since when.
fn key_figure(lang: Lang, key: &KeyState) -> Figure {
    let (value, sub, tone) = match key {
        KeyState {
            host: Some(host),
            unreadable: true,
            ..
        } => (
            words::assistant_admin_key_broken(lang),
            host.clone(),
            Tone::Warn,
        ),
        KeyState {
            host: Some(host),
            set_at,
            ..
        } => (
            words::assistant_admin_key_stored(lang),
            set_at.map_or_else(
                || host.clone(),
                |at| words::assistant_admin_key_since(lang, host, &when(lang, at)),
            ),
            Tone::Good,
        ),
        KeyState { host: None, .. } => (
            words::assistant_admin_key_absent(lang),
            words::assistant_admin_key_sealed(lang).to_owned(),
            Tone::Calm,
        ),
    };
    Figure {
        mark: glyph::KEY,
        label: words::assistant_admin_key_name(lang),
        value: value.to_owned(),
        sub,
        tone,
        share: None,
        go: None,
    }
}

/// The day's figure: the requests started today of those allowed, how many
/// players asked, and how many calls are out now.
fn today_figure(lang: Lang, stored: &Stored) -> Figure {
    let label = words::assistant_admin_today(lang);
    let Some(usage) = stored.usage else {
        return Figure {
            mark: glyph::ACTIVITY,
            label,
            value: "–".to_owned(),
            sub: words::assistant_admin_today_none(lang).to_owned(),
            tone: Tone::Calm,
            share: None,
            go: None,
        };
    };
    let spent = stored.daily_all > 0 && usage.today >= stored.daily_all;
    Figure {
        mark: glyph::ACTIVITY,
        label,
        value: words::assistant_admin_today_of(
            lang,
            &words::number(lang, u64::from(usage.today)),
            &words::number(lang, u64::from(stored.daily_all)),
        ),
        sub: words::assistant_admin_today_sub(
            lang,
            &words::number(lang, u64::from(usage.accounts)),
            &words::number(lang, u64::from(usage.running)),
        ),
        tone: if spent { Tone::Warn } else { Tone::Calm },
        share: Some((u64::from(usage.today), u64::from(stored.daily_all))),
        go: None,
    }
}

/// What stands now: the figures, when it was last saved, and the way to
/// read the counts again (the form keeps what is typed).
pub(super) fn figures_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let strip = move || {
        p.stored.get().map(|stored| {
            let provider = Figure {
                mark: glyph::BOT,
                label: words::assistant_admin_provider(lang),
                value: stored.provider.clone(),
                sub: stored.model.clone(),
                tone: Tone::Calm,
                share: None,
                go: None,
            };
            parts::figures(
                words::assistant_admin_figures(lang),
                (
                    parts::figure(state_figure(lang, &stored)),
                    parts::figure(provider),
                    parts::figure(key_figure(lang, &stored.key)),
                    parts::figure(today_figure(lang, &stored)),
                ),
            )
        })
    };
    let changed = move || {
        p.stored.with(|stored| {
            stored.as_ref().map(|stored| {
                stored.changed_at.map_or_else(
                    || words::assistant_admin_never(lang).to_owned(),
                    |at| words::assistant_admin_changed(lang, &when(lang, at)),
                )
            })
        })
    };
    view! {
        {strip}
        <p class="admin-figures-foot">
            <span class="meta" id="assistant-changed">{changed}</span>
            <button type="button" class="button quiet button-sm" id="assistant-refresh" on:click=move |_| p.read(false, None)>
                {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
            </button>
        </p>
    }
    .into_any()
}

/// A text field of the form, bound to one of the fields.
fn text_field(
    p: &Page,
    what: Labelled,
    get: fn(&Fields) -> String,
    put: fn(&mut Fields, String),
) -> AnyView {
    let p = *p;
    field::labelled(
        p.cx.lang,
        what,
        move || p.fields.with(get),
        move |value| p.fields.update(|f| put(f, value)),
    )
    .into_any()
}

/// A number's field of the form: typed freely, or chosen from the powers
/// of two in its range.
fn number_field<G, P>(p: &Page, what: Number, get: G, put: P) -> AnyView
where
    G: Fn(&Fields) -> String + Send + Sync + 'static,
    P: Fn(&mut Fields, String) + Send + Sync + 'static,
{
    let p = *p;
    number::field(
        p.cx.lang,
        what,
        move || p.fields.with(&get),
        move |value| p.fields.update(|f| put(f, value)),
    )
}

/// The switch: whether the game offers the assistant at all.
fn switch_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    view! {
        <section class="card admin-switch">
            <div class="check">
                <input id="assistant-enabled" type="checkbox" aria-describedby="assistant-enabled-hint"
                    prop:checked=move || p.fields.with(|f| f.enabled)
                    on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.enabled = on); } />
                <label for="assistant-enabled">{words::assistant_admin_enabled(lang)}</label>
            </div>
            <p class="hint" id="assistant-enabled-hint">{words::assistant_admin_enabled_hint(lang)}</p>
        </section>
    }
    .into_any()
}

/// The kind of API: choosing one fills in its address and name.
fn kind_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let kinds = ApiKind::ALL
        .into_iter()
        .map(|kind| {
            let name = kind
                .preset_name()
                .unwrap_or_else(|| words::assistant_admin_api_compatible(lang));
            view! {
                <option value=kind.word() prop:selected=move || p.fields.with(|f| f.api == kind)>{name}</option>
            }
        })
        .collect_view();
    let choose = move |ev: leptos::ev::Event| {
        if let Some(kind) = ApiKind::from_word(&event_target_value(&ev)) {
            p.fields.update(|f| f.choose(kind));
        }
    };
    view! {
        <div class="field">
            <label for="assistant-api">{words::assistant_admin_api(lang)}</label>
            <div class="inset">
                {field::mark(glyph::PLUG)}
                <select id="assistant-api" aria-describedby="assistant-api-hint" on:change=choose>{kinds}</select>
            </div>
            <p class="hint" id="assistant-api-hint">{words::assistant_admin_api_hint(lang)}</p>
        </div>
    }
    .into_any()
}

/// The provider: the kind of API, its address, the model, the name players
/// see, and the key.
fn provider_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let url = Labelled {
        id: "assistant-base-url",
        label: words::assistant_admin_base_url(lang),
        hint: Some(words::assistant_admin_base_url_hint(lang)),
        mark: glyph::GLOBE,
        auto: "off",
        max: URL_MAX,
    };
    let model = Labelled {
        id: "assistant-model",
        label: words::assistant_admin_model(lang),
        hint: Some(words::assistant_admin_model_hint(lang)),
        mark: glyph::CPU,
        auto: "off",
        max: MODEL_MAX,
    };
    let name = Labelled {
        id: "assistant-name",
        label: words::assistant_admin_name(lang),
        hint: Some(words::assistant_admin_name_hint(lang)),
        mark: glyph::BOT,
        auto: "off",
        max: "40",
    };
    view! {
        <section class="card admin-part" aria-labelledby="assistant-provider-title">
            {parts::head(glyph::PLUG, "assistant-provider-title", words::assistant_admin_provider(lang))}
            <div class="admin-pair">
                {kind_view(&p)}
                {text_field(&p, name, |f| f.provider.clone(), |f, v| f.provider = v)}
                {text_field(&p, url, |f| f.base_url.clone(), |f, v| f.base_url = v)}
                {text_field(&p, model, |f| f.model.clone(), |f, v| f.model = v)}
            </div>
            {key_view(&p)}
        </section>
    }
    .into_any()
}

/// The key: write-only, with what is known of the stored one, and the way
/// to remove it.
fn key_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let shown = RwSignal::new(false);
    let said = move || {
        let key = p
            .stored
            .with(|stored| stored.as_ref().map(|s| s.key.clone()));
        match key {
            Some(KeyState {
                host: Some(host),
                set_at,
                unreadable,
            }) => {
                if unreadable {
                    words::assistant_admin_key_unreadable(lang, &host)
                } else {
                    let at = set_at.map_or_default(|at| when(lang, at));
                    words::assistant_admin_key_set(lang, &host, &at)
                }
            }
            _ => words::assistant_admin_key_none(lang).to_owned(),
        }
    };
    let held = move || {
        p.stored
            .with(|s| s.as_ref().is_some_and(|s| s.key.host.is_some()))
    };
    view! {
        <div class="field">
            <label for="assistant-key">{words::assistant_admin_key(lang)}</label>
            <div class="inset">
                {field::mark(glyph::KEY)}
                // a password manager has nothing to fill in or keep here
                <input id="assistant-key" autocomplete="off" autocapitalize="none" spellcheck="false"
                    maxlength=KEY_MAX aria-describedby="assistant-key-hint" data-1p-ignore="true" data-lpignore="true"
                    type=move || if shown.get() { "text" } else { "password" }
                    on:input=move |ev| { let value = event_target_value(&ev); p.fields.update(|f| f.key = value); }
                    prop:value=move || p.fields.with(|f| f.key.clone()) />
                {field::eye(lang, shown, "assistant-key")}
            </div>
            <p class="hint" id="assistant-key-hint" aria-live="polite">{said}</p>
        </div>
        <div class="check" hidden=move || !held()>
            <input id="assistant-key-remove" type="checkbox"
                prop:checked=move || p.fields.with(|f| f.remove_key)
                on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.remove_key = on); } />
            <label for="assistant-key-remove">{words::assistant_admin_key_remove(lang)}</label>
        </div>
    }
    .into_any()
}

/// A tier's effort: what is sent as the provider's reasoning effort, or
/// nothing.
fn effort_view(p: &Page, at: usize, id: &'static str) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let names = [
        words::assistant_admin_tier_low(lang),
        words::assistant_admin_tier_medium(lang),
        words::assistant_admin_tier_high(lang),
    ];
    let efforts = std::iter::once((None, words::assistant_admin_effort_none(lang)))
        .chain(
            Effort::ALL
                .into_iter()
                .zip(names)
                .map(|(effort, name)| (Some(effort), name)),
        )
        .map(|(value, name)| {
            view! {
                <option value=value.map_or("", Effort::word)
                    prop:selected=move || p.fields.with(|f| f.tiers[at].effort == value)>{name}</option>
            }
        })
        .collect_view();
    view! {
        <div class="field">
            <label for=id>{words::assistant_admin_effort(lang)}</label>
            <div class="inset">
                {field::mark(glyph::SPARKLES)}
                <select id=id on:change=move |ev| {
                    let value = event_target_value(&ev);
                    p.fields.update(|f| f.tiers[at].effort = Effort::from_word(&value));
                }>{efforts}</select>
            </div>
        </div>
    }
    .into_any()
}

/// One tier: whether it is offered, its effort, tokens and seconds.
fn tier_view(p: &Page, at: usize, name: &'static str, ids: &'static TierIds) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let title = format!("{}-title", ids.offered);
    let labelled = title.clone();
    let tokens = Number {
        id: ids.tokens.into(),
        label: words::assistant_admin_tokens(lang),
        hint: Some(words::assistant_admin_tokens_hint(lang)),
        mark: glyph::COINS,
        min: u64::from(MIN_TOKENS),
        max: u64::from(MAX_TOKENS),
    };
    let secs = Number {
        id: ids.secs.into(),
        label: words::assistant_admin_secs(lang),
        hint: Some(words::assistant_admin_secs_hint(lang)),
        mark: glyph::TIMER,
        min: u64::from(MIN_WITHIN_SECS),
        max: u64::from(MAX_TIER_SECS),
    };
    let offered = ids.offered;
    view! {
        <div class="assistant-tier" role="group" aria-labelledby=labelled
            class:assistant-tier-off=move || !p.fields.with(|f| f.tiers[at].offered)>
            <div class="assistant-tier-head">
                <h3 id=title>{name}</h3>
                <div class="check">
                    <input id=offered type="checkbox"
                        prop:checked=move || p.fields.with(|f| f.tiers[at].offered)
                        on:change=move |ev| { let on = event_target_checked(&ev); p.fields.update(|f| f.tiers[at].offered = on); } />
                    <label for=offered>{words::assistant_admin_offered(lang)}</label>
                </div>
            </div>
            {effort_view(&p, at, ids.effort)}
            {number_field(&p, tokens, move |f| f.tiers[at].tokens.clone(), move |f, v| f.tiers[at].tokens = v)}
            {number_field(&p, secs, move |f| f.tiers[at].secs.clone(), move |f, v| f.tiers[at].secs = v)}
        </div>
    }
    .into_any()
}

/// The tiers a player chooses from, side by side.
fn tiers_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let names = [
        words::assistant_admin_tier_low(lang),
        words::assistant_admin_tier_medium(lang),
        words::assistant_admin_tier_high(lang),
    ];
    let tiers = names
        .into_iter()
        .zip(&TIER_IDS)
        .enumerate()
        .map(|(at, (name, ids))| tier_view(&p, at, name, ids))
        .collect_view();
    view! {
        <section class="card admin-part" aria-labelledby="assistant-tiers-title">
            {parts::head(glyph::SLIDERS, "assistant-tiers-title", words::assistant_admin_tiers(lang))}
            <p class="hint">{words::assistant_admin_tiers_hint(lang)}</p>
            <div class="assistant-tiers">{tiers}</div>
        </section>
    }
    .into_any()
}

/// The limits for one player and for everyone, and what they come to.
fn limits_view(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let account = Number {
        id: "assistant-daily-account".into(),
        label: words::assistant_admin_daily_account(lang),
        hint: Some(words::assistant_admin_daily_account_hint(lang)),
        mark: glyph::USER,
        min: 0,
        max: u64::from(MAX_DAILY_PER_ACCOUNT),
    };
    let running = Number {
        id: "assistant-running".into(),
        label: words::assistant_admin_running(lang),
        hint: Some(words::assistant_admin_running_hint(lang)),
        mark: glyph::LAYERS,
        min: 1,
        max: u64::from(MAX_RUNNING),
    };
    let all = Number {
        id: "assistant-daily-all".into(),
        label: words::assistant_admin_daily_all(lang),
        hint: Some(words::assistant_admin_daily_all_hint(lang)),
        mark: glyph::USERS,
        min: 0,
        max: u64::from(MAX_DAILY_ALL),
    };
    let ceiling = move || {
        p.fields
            .with(Fields::ceiling)
            .map(|tokens| words::assistant_admin_ceiling(lang, &words::number(lang, tokens)))
    };
    view! {
        <section class="card admin-part" aria-labelledby="assistant-limits-title">
            {parts::head(glyph::GAUGE, "assistant-limits-title", words::assistant_admin_limits(lang))}
            <div class="admin-trio">
                {number_field(&p, account, |f| f.daily_per_account.clone(), |f, v| f.daily_per_account = v)}
                {number_field(&p, running, |f| f.running.clone(), |f, v| f.running = v)}
                {number_field(&p, all, |f| f.daily_all.clone(), |f, v| f.daily_all = v)}
            </div>
            <p class="meta admin-sum" id="assistant-ceiling">{glyph::glyph(glyph::CHART)}<span>{ceiling}</span></p>
        </section>
    }
    .into_any()
}

/// The bar that saves: what a save refused, the save, the ways back to
/// what is stored and to the defaults, and whether anything is unsaved.
fn save_bar(p: &Page) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let dirty = move || p.dirty();
    view! {
        <div class="card admin-savebar" hidden=move || p.stage.get() != Stage::Idle>
            <p class="error" role="alert" id="assistant-wrong" tabindex="-1">{move || p.wrong.get()}</p>
            <div class="admin-savebar-row">
                <button type="submit" class="button primary" id="assistant-save">
                    {glyph::glyph(glyph::SAVE)}<span>{words::assistant_admin_save(lang)}</span>
                </button>
                <p class="admin-unsaved" role="status" id="assistant-unsaved">
                    {move || dirty().then(|| view! {
                        <span class="pill warn">{glyph::glyph(glyph::PENCIL)}<span>{words::assistant_admin_unsaved(lang)}</span></span>
                    })}
                </p>
                <button type="button" class="button quiet" id="assistant-discard"
                    aria-disabled=move || (!dirty()).then_some("true")
                    on:click=move |_| if p.dirty() { p.discard(); }>
                    {glyph::glyph(glyph::UNDO)}<span>{words::assistant_admin_discard(lang)}</span>
                </button>
                <button type="button" class="button quiet" id="assistant-defaults"
                    on:click=move |_| { p.wrong.set(None); p.fields.update(Fields::defaults); }>
                    {glyph::glyph(glyph::ROTATE_CCW)}<span>{words::assistant_admin_defaults(lang)}</span>
                </button>
            </div>
        </div>
    }
    .into_any()
}

/// The password once more, and the work.
fn password_step(p: &Page) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    move || {
        match p.stage.get() {
        Stage::Password => {
            let spec = Labelled {
                id: "admin-password",
                label: words::privacy_delete_password(lang),
                hint: Some(words::admin_change_password(lang)),
                mark: glyph::LOCK,
                auto: "current-password",
                max: "1024",
            };
            let submit = move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                let password = p.password.get_untracked();
                if password.is_empty() {
                    p.wrong.set(Some(words::admin_password_missing(lang)));
                    focus::after_render("#admin-password");
                    return;
                }
                p.password.set(String::new());
                p.submit(Some(password));
            };
            view! {
                <form class="form admin-confirm" method="post" novalidate=true on:submit=submit>
                    // for a password manager: whose password this is
                    <input type="text" autocomplete="username" readonly=true hidden=true value=p.cx.username.get_value() />
                    {field::labelled(lang, spec, move || p.password.get(), move |value| p.password.set(value))}
                    <p class="error" role="alert">{move || p.wrong.get()}</p>
                    <p class="actions">
                        <button type="submit" class="button primary">{words::assistant_admin_save(lang)}</button>
                        <button type="button" class="button quiet" on:click=move |_| p.back()>{words::admin_back(lang)}</button>
                    </p>
                </form>
            }
            .into_any()
        }
        Stage::Working => view! {
            <p class="working" role="status" tabindex="-1" id="assistant-working">{words::admin_working(lang)}</p>
        }
        .into_any(),
        Stage::Idle => ().into_any(),
    }
    }
}

/// The page once read: what stands now, the form, and the save's steps.
pub(super) fn form_view(p: &Page) -> AnyView {
    let p = *p;
    view! {
        {figures_view(&p)}
        <form class="form admin-form" method="post" novalidate=true aria-labelledby="assistant-provider-title"
            on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                p.submit(None);
            }>
            {switch_view(&p)}
            {provider_view(&p)}
            {tiers_view(&p)}
            {limits_view(&p)}
            {save_bar(&p)}
        </form>
        {password_step(&p)}
    }
    .into_any()
}
