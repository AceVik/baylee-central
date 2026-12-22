//! `/{lang}/account/admin/ai/<id in hex>`: one AI player with everything an
//! administrator sets of it (`docs/ai-players.md` §1, §11, §12): whether it is
//! on, its mind, which stays, and the copy that takes everything else into a
//! new AI; its ratings, its decks, for a language model the prompt and what it
//! may change itself; and its label, limits and name. Everything is read
//! together and again after each change; what is typed stays typed until
//! Central took it.

use central_api::admin::ai::{
    AiAdmin, AiAdminAnswer, AiSetup, GuidanceVersion, RatingChange, TemplateLine,
};
use central_api::admin::{AdminAiPlayer, AdminAnswer, AdminRequest};
use central_api::ranked::Format;
use central_api::ranked::ai::{AiBadge, AiKind, MAX_GAMES};
use leptos::prelude::*;

use super::act::{Act, Acts, Place, Question, Step};
use super::create::{self, Copied, Create, Draft};
use super::drafts::{self, Drafting, Known};
use super::fields::Fields;
use super::rating::ByHand;
use super::rules::Rules;
use super::{DAILY_MOST, ask, decks, name_of, rating, roster, rules};
use crate::data::id_hex;
use crate::islands::account::when;
use crate::islands::admin::Listing;
use crate::islands::admin::common::{self, Came, Cx, Note, Unread};
use crate::islands::admin::parts;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::field::{self, Labelled};
use crate::islands::focus;
use crate::islands::number::{self, Number};
use crate::islands::ui::ai_badge::ai_badge;
use crate::words;

/// Another AI's deck, which this one can take a copy of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Other {
    pub(super) deck: [u8; 16],
    pub(super) format: Format,
    pub(super) ai: String,
    pub(super) name: String,
}

/// What the page shows, read together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Held {
    pub(super) player: AdminAiPlayer,
    pub(super) setup: AiSetup,
    /// Newest first; the first is in force.
    pub(super) guidance: Vec<GuidanceVersion>,
    /// The ratings set by hand, newest first.
    pub(super) changes: Vec<RatingChange>,
    pub(super) minds: Vec<String>,
    pub(super) templates: Vec<TemplateLine>,
    pub(super) others: Vec<Other>,
    /// Every AI player, to name what a draft is about.
    known: Known,
}

/// The page's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct One {
    pub(super) cx: Cx,
    pub(super) id: [u8; 16],
    pub(super) held: RwSignal<Option<Held>>,
    pub(super) acts: Acts,
    pub(super) by_hand: ByHand,
    pub(super) add: decks::Add,
    pub(super) edit: decks::Edit,
    pub(super) prompt: RwSignal<String>,
    pub(super) rules: RwSignal<Rules>,
    listing: RwSignal<Listing>,
    generation: StoredValue<u32>,
    limits: RwSignal<Fields>,
    /// "Copy as new AI" stands open.
    copying: RwSignal<bool>,
    draft: RwSignal<Draft>,
    /// The AI the last copy made.
    made: RwSignal<Option<[u8; 16]>>,
    drafting: Drafting,
}

/// Which forms are filled from what was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refill {
    All,
    /// The form of the change that was made.
    Of(Place),
    None,
}

impl Refill {
    fn covers(self, place: Place) -> bool {
        self == Refill::All || self == Refill::Of(place)
    }
}

/// Reads everything about the AI `id`.
async fn read_all(id: [u8; 16]) -> Result<Held, Unread> {
    let unexpected = Unread::Other(Problem::Failed);
    let AdminAnswer::AiPlayers { players } = common::read(AdminRequest::AiPlayers).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Setups { setups } = ask(AiAdmin::Setups).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::Choices { minds, templates } = ask(AiAdmin::Choices).await? else {
        return Err(unexpected);
    };
    let AiAdminAnswer::History { guidance, ratings } =
        ask(AiAdmin::History { account: id }).await?
    else {
        return Err(unexpected);
    };
    let others = setups
        .iter()
        .filter(|setup| setup.account != id)
        .filter_map(|setup| {
            let ai = players
                .iter()
                .find(|player| player.account == setup.account)?;
            Some((name_of(ai), &setup.decks))
        })
        .flat_map(|(ai, decks)| {
            decks.iter().map(move |deck| Other {
                deck: deck.id,
                format: deck.format,
                ai: ai.clone(),
                name: deck.name.clone(),
            })
        })
        .collect();
    let known = players
        .iter()
        .filter_map(|player| {
            let setup = setups
                .iter()
                .find(|setup| setup.account == player.account)?;
            Some((player.clone(), setup.clone()))
        })
        .collect();
    let gone = Unread::Missing;
    Ok(Held {
        player: players
            .into_iter()
            .find(|player| player.account == id)
            .ok_or(gone)?,
        setup: setups
            .into_iter()
            .find(|setup| setup.account == id)
            .ok_or(gone)?,
        guidance,
        changes: ratings,
        minds: minds.into_iter().map(|mind| mind.profile).collect(),
        templates,
        others,
        known,
    })
}

impl One {
    /// Reads the page (again); after a change it says what a lost answer
    /// came to.
    fn read(self, refill: Refill, ended: Option<Came>) {
        let Some(generation) = self.generation.try_get_value() else {
            return;
        };
        let generation = generation.wrapping_add(1);
        self.generation.set_value(generation);
        let lang = self.cx.lang;
        leptos::task::spawn_local(async move {
            let read = read_all(self.id).await;
            if self.generation.try_get_value() != Some(generation) {
                return;
            }
            let ok = match read {
                Ok(held) => {
                    self.fill(refill, &held);
                    self.edit.follow(&held.setup.decks);
                    self.held.set(Some(held));
                    self.listing.set(Listing::Ready);
                    true
                }
                Err(unread) => {
                    match self.cx.unread_text(unread, words::ai_gone(lang)) {
                        Some(text) => self.listing.set(Listing::Failed(text)),
                        None => return,
                    }
                    false
                }
            };
            if let Some(came) = ended {
                if came == Came::Lost {
                    self.acts.note.set(Some(common::lost(lang, ok)));
                }
                common::focus_note(self.acts.note);
            }
        });
    }

    /// Puts what was read into the forms that ask for it.
    fn fill(self, refill: Refill, held: &Held) {
        if refill.covers(Place::Limits) {
            self.limits.set(Fields::of(&held.player));
        }
        if refill.covers(Place::Prompt) {
            let text = held.guidance.first().and_then(|newest| newest.text.clone());
            self.prompt.set(text.unwrap_or_default());
        }
        if refill.covers(Place::Changes) {
            self.rules.set(Rules::of(held.setup.changes.as_ref()));
        }
    }

    /// A change ended: made, its form is emptied or closed; and the page is
    /// read again in any case.
    fn ended(self, at: Place, came: Came, answer: Option<&AdminAnswer>) {
        let mut form = at;
        if came == Came::Done {
            match at {
                // the form that shows the same is filled again, so that an
                // older text in it is not saved over the draft's
                Place::Draft(number) => form = self.drafting.made(number).unwrap_or(at),
                Place::Rating => self.by_hand.done(),
                Place::AddDeck => self.add.done(),
                Place::Deck(_) => self.read_deck(),
                Place::Create => {
                    self.copying.set(false);
                    if let Some(AdminAnswer::Ai {
                        reply: AiAdminAnswer::Created { account, .. },
                    }) = answer
                    {
                        self.made.set(Some(*account));
                    }
                }
                Place::Head | Place::Limits | Place::Prompt | Place::Changes => {}
            }
        }
        let refill = if came == Came::Done {
            Refill::Of(form)
        } else {
            // of several decks some may be there: the list shows which
            if at == Place::AddDeck {
                self.add.unpick();
            }
            Refill::None
        };
        self.read(refill, Some(came));
    }

    /// "Switch on" or "Switch off": its question.
    fn switch(self, player: &AdminAiPlayer) {
        let lang = self.cx.lang;
        let enabled = !player.enabled;
        let name = name_of(player);
        let (title, text, action, done) = if enabled {
            (
                words::ai_on_title(lang, &name),
                words::ai_on_text(lang),
                words::ai_switch_on(lang),
                words::ai_on_done(lang),
            )
        } else {
            (
                words::ai_off_title(lang, &name),
                words::ai_off_text(lang),
                words::ai_switch_off(lang),
                words::ai_off_done(lang),
            )
        };
        self.acts.start(Act {
            at: Place::Head,
            requests: vec![Step::Switch {
                account: self.id,
                enabled,
            }],
            question: Some(Question {
                title,
                text: text.to_owned(),
                danger: !enabled,
            }),
            action,
            done,
            conflict: words::ai_decks_none_passed(lang),
            from: "#ai-switch".to_owned(),
        });
    }

    /// "Remove": its question.
    fn remove(self, player: &AdminAiPlayer) {
        let lang = self.cx.lang;
        self.acts.start(Act {
            at: Place::Head,
            requests: vec![Step::Remove { account: self.id }],
            question: Some(Question {
                title: words::ai_remove_title(lang, &name_of(player)),
                text: words::ai_remove_text(lang).to_owned(),
                danger: true,
            }),
            action: words::ai_remove(lang),
            done: words::ai_removed(lang),
            conflict: words::ai_played(lang),
            from: "#ai-remove".to_owned(),
        });
    }

    /// The limits' submit.
    fn save_limits(self) {
        let lang = self.cx.lang;
        match self.limits.get_untracked().settings(lang) {
            Ok(settings) => self.acts.start(Act {
                at: Place::Limits,
                requests: vec![Step::Settings {
                    account: self.id,
                    settings,
                }],
                question: None,
                action: words::ai_save(lang),
                done: words::ai_saved(lang),
                conflict: problem_text(lang, Problem::Failed),
                from: "#ai-submit-edit".to_owned(),
            }),
            Err((text, at)) => self
                .acts
                .refuse(Place::Limits, text, format!("#ai-edit-{at}")),
        }
    }

    /// "Copy as new AI": the new AI's form, filled with this one's mind,
    /// label and limits.
    fn copy(self) {
        if self.acts.busy() {
            return;
        }
        self.made.set(None);
        self.held.with_untracked(|held| {
            if let Some(held) = held {
                self.draft.set(Draft::copy_of(Fields::of(&held.player)));
            }
        });
        self.copying.set(true);
        focus::after_render("#ai-copy-title");
    }
}

/// The page's head: who it is, how it stands and its switch.
fn head_view(one: &One, held: &Held) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let player = &held.player;
    let badge = AiBadge {
        kind: player.settings.kind,
        label: player.settings.label.clone(),
    };
    let state = roster::state(lang, player, &held.setup);
    let (switch_class, switch_label) = if player.enabled {
        ("button danger", words::ai_switch_off(lang))
    } else {
        ("button", words::ai_switch_on(lang))
    };
    // it has nothing to play: it stays off, and the line above says why
    let stays_off = !player.enabled && roster::nothing_to_play(&held.setup);
    let (switched, removed) = (player.clone(), player.clone());
    let account = one.id;
    view! {
        <div class="admin-gw-head">
            <div class="admin-gw-who">
                <h2 class="admin-gw-name" id="ai-one-title" tabindex="-1"><bdi translate="no">{name_of(player)}</bdi></h2>
                <p class="pills">{ai_badge(lang, &badge)}</p>
            </div>
            <p class="pills"><span class=format!("pill {}", state.tone)>{state.word}</span></p>
        </div>
        {state.why.map(|text| view! { <p class="notice">{text}</p> })}
        {roster::facts(lang, player, &held.setup)}
        <p class="actions" hidden=move || !one.acts.idle(Place::Head)>
            <button type="button" class=switch_class id="ai-switch" disabled=stays_off
                on:click=move |_| one.switch(&switched)>{glyph::glyph(glyph::POWER)}<span>{switch_label}</span></button>
            <a class="button quiet" href=common::user_path(lang, &account)>{glyph::glyph(glyph::USER)}<span>{words::ai_account(lang)}</span></a>
            <button type="button" class="button danger" id="ai-remove"
                on:click=move |_| one.remove(&removed)>{glyph::glyph(glyph::TRASH_2)}<span>{words::ai_remove(lang)}</span></button>
        </p>
    }
    .into_any()
}

/// The mind, why it stays, and beside it the way to another one.
fn mind_section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let mind = move || {
        one.held.with(|held| {
            let settings = &held.as_ref()?.player.settings;
            let kind = crate::islands::ui::ai_badge::kind_text(lang, settings.kind);
            Some(view! {
                <p class="ai-mind"><strong>{kind}</strong>" · "<code translate="no">{settings.profile.clone()}</code></p>
            })
        })
    };
    let copied = Signal::derive(move || {
        one.held.with(|held| {
            held.as_ref().map(|held| Copied {
                name: name_of(&held.player),
                decks: held.setup.decks.clone(),
                guidance: held.guidance.first().and_then(|newest| newest.text.clone()),
                changes: held.setup.changes.clone(),
            })
        })
    });
    let form = Create {
        lang,
        acts: one.acts,
        draft: one.draft,
        minds: Signal::derive(move || {
            one.held.with(|held| {
                held.as_ref()
                    .map_or_else(Vec::new, |held| held.minds.clone())
            })
        }),
        copied,
    };
    let made = move || {
        one.made.get().map(|account| {
            view! {
                <p class="actions"><a class="button" id="ai-made" href=super::one_path(lang, &account)>
                    {glyph::glyph(glyph::BOT)}<span>{words::ai_open_new(lang)}</span></a></p>
            }
        })
    };
    let copying = move || {
        one.copying.get().then(|| {
            view! {
                <div class="ai-edit">
                    <h3 id="ai-copy-title" tabindex="-1">{words::ai_copy(lang)}</h3>
                    {create::form(form)}
                    <p class="actions" hidden=move || !one.acts.idle(Place::Create)>
                        <button type="button" class="button quiet" on:click=move |_| {
                            one.copying.set(false);
                            focus::after_render("#ai-copy");
                        }>{words::admin_back(lang)}</button>
                    </p>
                </div>
            }
        })
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-mind-title">
            {parts::head(glyph::CPU, "ai-mind-title", words::ai_mind(lang))}
            <div class="ai-mind-row">
                <div>
                    {mind}
                    <p class="meta">{words::ai_mind_fixed(lang)}</p>
                </div>
                <button type="button" class="button" id="ai-copy" hidden=move || one.copying.get()
                    on:click=move |_| one.copy()>{glyph::glyph(glyph::COPY)}<span>{words::ai_copy(lang)}</span></button>
            </div>
            {copying}
            {made}
        </section>
    }
    .into_any()
}

/// Label, limits and name.
fn limits_section(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    let limits = one.limits;
    let name = Labelled {
        id: "ai-edit-name",
        label: words::ai_name(lang),
        hint: Some(words::ai_name_hint(lang)),
        mark: glyph::ID_CARD,
        auto: "off",
        max: "16",
    };
    let label = Labelled {
        id: "ai-edit-label",
        label: words::ai_label(lang),
        hint: Some(words::ai_label_hint(lang)),
        mark: glyph::PENCIL,
        auto: "off",
        max: "80",
    };
    let games = Number {
        id: "ai-edit-games".into(),
        label: words::ai_max_games(lang),
        hint: None,
        mark: glyph::LAYERS,
        min: 1,
        max: u64::from(MAX_GAMES),
    };
    let daily = Number {
        id: "ai-edit-daily".into(),
        label: words::ai_daily_games(lang),
        hint: Some(words::ai_daily_games_hint(lang)),
        mark: glyph::CALENDAR,
        min: 0,
        max: DAILY_MOST,
    };
    view! {
        <section class="card ai-part" aria-labelledby="ai-edit-title">
            {parts::head(glyph::SLIDERS, "ai-edit-title", words::ai_edit_title(lang))}
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                one.save_limits();
            }>
                <div class="admin-pair">
                    {field::labelled(lang, name, move || limits.with(|f| f.name.clone()), move |value| limits.update(|f| f.name = value))}
                    {field::labelled(lang, label, move || limits.with(|f| f.label.clone()), move |value| limits.update(|f| f.label = value))}
                    {number::field(lang, games, move || limits.with(|f| f.max_games.clone()), move |value| limits.update(|f| f.max_games = value))}
                    {number::field(lang, daily, move || limits.with(|f| f.daily.clone()), move |value| limits.update(|f| f.daily = value))}
                </div>
                {one.acts.wrong(Place::Limits)}
                <p class="actions" hidden=move || !one.acts.idle(Place::Limits)>
                    <button type="submit" class="button" id="ai-submit-edit">{glyph::glyph(glyph::SAVE)}<span>{words::ai_save(lang)}</span></button>
                </p>
            </form>
            {one.acts.panel(Place::Limits)}
        </section>
    }
    .into_any()
}

/// While the page is read, or where it could not be: the words and the way
/// to try again. The rest stands drawn once, hidden until it is read.
fn state_view(one: &One) -> AnyView {
    let one = *one;
    let lang = one.cx.lang;
    match one.listing.get() {
        Listing::Loading => {
            view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }.into_any()
        }
        Listing::Failed(text) => view! {
            <p class="error" role="alert">{text}</p>
            <p class="actions">
                <button type="button" class="button" on:click=move |_| {
                    one.listing.set(Listing::Loading);
                    one.read(Refill::All, None);
                }>{words::error_again(lang)}</button>
            </p>
        }
        .into_any(),
        Listing::Ready => ().into_any(),
    }
}

/// The page for the AI player `id`.
pub fn page(cx: Cx, id: [u8; 16]) -> impl IntoView {
    let lang = cx.lang;
    let note = RwSignal::new(None::<Note>);
    let back = StoredValue::new(None::<One>);
    let finished = Callback::new(
        move |(at, came, answer): (Place, Came, Option<AdminAnswer>)| {
            if let Some(Some(one)) = back.try_get_value() {
                one.ended(at, came, answer.as_ref());
            }
        },
    );
    let held = RwSignal::new(None::<Held>);
    let acts = Acts::new(cx, note, finished);
    let known = Signal::derive(move || {
        held.with(|held| held.as_ref().map(|held| held.known.clone()))
            .unwrap_or_default()
    });
    let one = One {
        cx,
        id,
        held,
        acts,
        by_hand: ByHand::new(),
        add: decks::Add::new(),
        edit: decks::Edit::new(),
        prompt: RwSignal::new(String::new()),
        rules: RwSignal::new(Rules::of(None)),
        listing: RwSignal::new(Listing::Loading),
        generation: StoredValue::new(0),
        limits: RwSignal::new(Fields::fresh()),
        copying: RwSignal::new(false),
        draft: RwSignal::new(Draft::fresh()),
        made: RwSignal::new(None),
        drafting: Drafting::new(cx, Some(id), acts, known),
    };
    back.set_value(Some(one));
    // Effects run in the browser only.
    Effect::new(move |_| {
        one.read(Refill::All, None);
        one.drafting.look();
    });
    #[cfg(target_arch = "wasm32")]
    {
        let away = window_event_listener_untyped("pagehide", move |_| one.acts.forget());
        on_cleanup(move || away.remove());
    }
    let model = Memo::new(move |_| {
        one.held.with(|held| {
            held.as_ref()
                .is_some_and(|held| held.player.settings.kind == AiKind::Model)
        })
    });
    let list = format!("/{}/{}", lang.code(), crate::data::Section::AdminAi.slug());
    view! {
        <div class="admin-top">
            <a class="button quiet button-sm" href=list>{glyph::glyph(glyph::BACK)}<span>{words::ai_all(lang)}</span></a>
            <button type="button" class="button quiet button-sm" id="ai-refresh" on:click=move |_| one.read(Refill::None, None)>
                {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
            </button>
        </div>
        {common::notes(note)}
        <div class="admin-results ai-stack" data-ai=id_hex(&id) aria-busy=move || (one.listing.get() == Listing::Loading).then_some("true")>
            {move || state_view(&one)}
            <div class="ai-stack" hidden=move || one.listing.get() != Listing::Ready>
                <section class="card admin-gw" aria-labelledby="ai-one-title">
                    {move || one.held.with(|held| held.as_ref().map(|held| head_view(&one, held)))}
                    {one.acts.wrong(Place::Head)}
                    {one.acts.panel(Place::Head)}
                </section>
                {drafts::section(&one.drafting)}
                {mind_section(&one)}
                {rating::section(&one)}
                {decks::section(&one)}
                {move || model.get().then(|| view! { {rules::prompt_section(&one)}{rules::changes_section(&one)} })}
                {limits_section(&one)}
            </div>
        </div>
    }
}

/// What the page says when it was last read, for the roster's cards too.
pub(super) fn read_at(lang: crate::words::Lang, setup: &AiSetup) -> String {
    setup
        .read_at
        .map_or_else(|| words::ai_never(lang).to_owned(), |at| when(lang, at))
}
