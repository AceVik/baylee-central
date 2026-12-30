//! "Ask the assistant" on the pages of the AI players (`docs/website/assistant.md`
//! §"Drafts for AI players"): an administrator says what they want, the
//! assistant answers in words and with drafts, and each draft stands here as
//! a card that says all of what it would change. Nothing happens until its
//! button is pressed; it then goes the way of every change of these pages
//! (`act`), with the password where Central wants it.
//!
//! What the assistant writes is text to show: no link, no markup, and never
//! a change of its own.

use central_api::admin::ai::draft::{Draft, MAX_WORDS_CHARS, Reply, Request, valid_words};
use central_api::admin::ai::{DeckSource, NewAi, NewDeck};
use central_api::admin::{AdminAnswer, AdminRequest, AiPlayerSettings};
use central_api::assistant::{Cause, Declined};
use central_api::ranked::ai::setup::DeckChanges;
use leptos::prelude::*;

use super::act::{Act, Acts, Place, Step};
use super::{Known, count, decks, elo_text, format_name, name_of, rules, standing};
use crate::islands::admin::common::{self, Cx, Unread};
use crate::islands::admin::parts;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::focus;
use crate::islands::pow::wait;
use crate::words::{self, Lang};

/// How often the page asks how a job stands.
const EVERY: u32 = 1_000;
/// Reads of a job that may fail one after another before it is given up.
const LOST: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    /// Asked, with the job once it has one and the seconds it takes so far.
    Asking {
        job: Option<[u8; 16]>,
        secs: u16,
    },
}

/// The card's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
pub(super) struct Drafting {
    cx: Cx,
    /// The AI whose page this is.
    about: Option<[u8; 16]>,
    acts: Acts,
    known: Signal<Known>,
    words: RwSignal<String>,
    /// The provider and the requests left today; none while nothing is
    /// offered, and then the card does not stand here.
    offer: RwSignal<Option<(String, u16)>>,
    stage: RwSignal<Stage>,
    said: RwSignal<Option<String>>,
    /// The drafts not yet confirmed or thrown away, each with its number;
    /// those of the next question join them.
    drafts: RwSignal<Vec<(u32, Draft)>>,
    /// The number of the next draft.
    number: StoredValue<u32>,
    wrong: RwSignal<Option<&'static str>>,
    /// The newest question: an older one's answer is not drawn.
    run: StoredValue<u32>,
}

/// Asks Central one step of the assistant's.
async fn step(request: Request) -> Result<Reply, Unread> {
    match common::read(AdminRequest::AiDrafts { request }).await? {
        AdminAnswer::AiDrafts { reply } => Ok(reply),
        _ => Err(Unread::Other(Problem::Failed)),
    }
}

/// Why nothing was drafted.
fn declined(lang: Lang, reason: Declined) -> &'static str {
    match reason {
        Declined::Exhausted => words::ai_drafts_spent(lang),
        Declined::Running | Declined::Busy => words::ai_drafts_busy(lang),
        // Too large is only ever said of a player's ask about a zone.
        Declined::NotOffered | Declined::TooLarge | Declined::Other => words::ai_drafts_away(lang),
    }
}

fn failed(lang: Lang, cause: Cause) -> &'static str {
    match cause {
        Cause::Timeout => words::ai_drafts_late(lang),
        Cause::Unavailable => words::ai_drafts_away(lang),
        _ => words::ai_drafts_failed(lang),
    }
}

impl Drafting {
    pub(super) fn new(cx: Cx, about: Option<[u8; 16]>, acts: Acts, known: Signal<Known>) -> Self {
        Drafting {
            cx,
            about,
            acts,
            known,
            words: RwSignal::new(String::new()),
            offer: RwSignal::new(None),
            stage: RwSignal::new(Stage::Idle),
            said: RwSignal::new(None),
            drafts: RwSignal::new(Vec::new()),
            number: StoredValue::new(0),
            wrong: RwSignal::new(None),
            run: StoredValue::new(0),
        }
    }

    /// Whether the assistant can be asked: a read that fails leaves the card
    /// away, since everything it does can be done without it.
    pub(super) fn look(self) {
        leptos::task::spawn_local(async move {
            if let Ok(Reply::Offer { provider, left }) = step(Request::Offer).await {
                let _ = self
                    .offer
                    .try_set((!provider.is_empty()).then_some((provider, left)));
            }
        });
    }

    /// Whether `run` is still the question asked last on a page that stands.
    fn newest(self, run: u32) -> bool {
        self.run.try_get_value() == Some(run)
    }

    fn next(self) -> u32 {
        let run = self.run.get_value().wrapping_add(1);
        self.run.set_value(run);
        run
    }

    fn submit(self) {
        if self.stage.get_untracked() != Stage::Idle {
            return;
        }
        let lang = self.cx.lang;
        let typed = self.words.get_untracked().trim().to_owned();
        if !valid_words(&typed) {
            self.wrong.set(Some(words::ai_drafts_empty(lang)));
            focus::after_render("#ai-drafts-words");
            return;
        }
        self.wrong.set(None);
        self.said.set(None);
        self.stage.set(Stage::Asking { job: None, secs: 0 });
        focus::after_render("#ai-drafts-working");
        let run = self.next();
        leptos::task::spawn_local(async move {
            let request = Request::Ask {
                about: self.about,
                words: typed,
            };
            let ended = match step(request).await {
                Ok(Reply::Asked { job, within_secs }) => {
                    if !self.newest(run) {
                        // stopped before the job had its handle
                        let _ = step(Request::Cancel { job }).await;
                        return;
                    }
                    self.stage.set(Stage::Asking {
                        job: Some(job),
                        secs: 0,
                    });
                    self.follow(run, job, within_secs).await
                }
                Ok(Reply::Declined { reason }) => Err(declined(lang, reason)),
                Ok(_) => Err(words::ai_drafts_failed(lang)),
                Err(unread) => match self.cx.unread_text(unread, words::ai_drafts_away(lang)) {
                    Some(text) => Err(text),
                    None => return,
                },
            };
            if self.newest(run) {
                self.ended(ended);
            }
        });
    }

    /// Asks for the job until it ended: its answer, or why there is none.
    async fn follow(
        self,
        run: u32,
        job: [u8; 16],
        within_secs: u16,
    ) -> Result<(Option<String>, Vec<Draft>, u16), &'static str> {
        let lang = self.cx.lang;
        let mut lost = 0;
        // past its own time the job is over at Central too
        for _ in 0..u32::from(within_secs) + 30 {
            wait(EVERY).await;
            if !self.newest(run) {
                return Err("");
            }
            match step(Request::Poll { job }).await {
                Ok(Reply::Pending { secs }) => {
                    lost = 0;
                    let _ = self.stage.try_set(Stage::Asking {
                        job: Some(job),
                        secs,
                    });
                }
                Ok(Reply::Done { drafts, left }) => return Ok((drafts.said, drafts.drafts, left)),
                Ok(Reply::Failed { cause }) => return Err(failed(lang, cause)),
                Ok(_) => return Err(words::ai_drafts_failed(lang)),
                Err(Unread::SignedOut) => {
                    self.cx.leave();
                    return Err("");
                }
                Err(_) if lost + 1 < LOST => lost += 1,
                Err(_) => return Err(problem_text(lang, Problem::Network)),
            }
        }
        Err(words::ai_drafts_late(lang))
    }

    fn ended(self, ended: Result<(Option<String>, Vec<Draft>, u16), &'static str>) {
        self.stage.set(Stage::Idle);
        match ended {
            Ok((said, drafts, left)) => {
                self.offer.update(|offer| {
                    if let Some((_, held)) = offer {
                        *held = left;
                    }
                });
                self.said.set(said);
                join(self.drafts, self.number, drafts);
                focus::after_render("#ai-drafts-answer");
            }
            Err(text) => {
                self.wrong.set((!text.is_empty()).then_some(text));
                focus::after_render("#ai-drafts-words");
            }
        }
    }

    /// Stops waiting; the job is dropped at Central too.
    fn stop(self) {
        let Stage::Asking { job, .. } = self.stage.get_untracked() else {
            return;
        };
        self.next();
        self.stage.set(Stage::Idle);
        focus::after_render("#ai-drafts-words");
        if let Some(job) = job {
            leptos::task::spawn_local(async move {
                let _ = step(Request::Cancel { job }).await;
            });
        }
    }

    /// The draft's own button: the change it stands for, as every change of
    /// these pages.
    fn confirm(self, number: u32, draft: Draft) {
        let lang = self.cx.lang;
        self.acts.start(Act {
            at: Place::Draft(number),
            requests: vec![Step::Drafted(Box::new(draft))],
            question: None,
            action: words::ai_draft_confirm(lang),
            done: words::ai_draft_done(lang),
            conflict: words::ai_draft_conflict(lang),
            from: format!("#ai-draft-{number}"),
        });
    }

    fn drop_draft(self, number: u32) {
        if self.acts.busy() {
            return;
        }
        self.drafts
            .update(|drafts| drafts.retain(|(held, _)| *held != number));
        focus::after_render("#ai-drafts-answer");
    }

    /// The draft `number` was made: it leaves the list.
    pub(super) fn made(self, number: u32) {
        self.drafts
            .update(|drafts| drafts.retain(|(held, _)| *held != number));
    }
}

/// New drafts stand under the ones that wait, each with a number no other had
/// on this page.
fn join(held: RwSignal<Vec<(u32, Draft)>>, next: StoredValue<u32>, drafts: Vec<Draft>) {
    let first = next.get_value();
    let numbers = (first..).zip(drafts);
    held.update(|held| held.extend(numbers));
    let last = held.with_untracked(|held| held.last().map(|(number, _)| *number));
    next.set_value(last.map_or(first, |last| first.max(last + 1)));
}

/// What the AI with `account` is called.
fn called(known: &Known, account: &[u8; 16]) -> String {
    known
        .iter()
        .find(|(player, _)| player.account == *account)
        .map_or_else(|| common::id_end(account), |(player, _)| name_of(player))
}

/// What a draft would do, in one line.
fn title(lang: Lang, known: &Known, draft: &Draft) -> String {
    let name = draft
        .account()
        .map_or_default(|account| called(known, &account));
    match draft {
        Draft::Create { plan } => words::ai_draft_new(lang, &plan.settings.display_name),
        Draft::Settings { .. } => words::ai_draft_settings(lang, &name),
        Draft::Switch { enabled: true, .. } => words::ai_draft_on(lang, &name),
        Draft::Switch { enabled: false, .. } => words::ai_draft_off(lang, &name),
        Draft::Rating { format, elo, .. } => {
            words::ai_draft_rating(lang, &name, format_name(*format), &elo_text(lang, *elo))
        }
        Draft::AddDeck { deck, .. } => {
            words::ai_draft_deck(lang, deck.name.as_deref().unwrap_or_default(), &name)
        }
        Draft::InDraw { deck, in_draw, .. } => {
            let deck = known
                .iter()
                .flat_map(|(_, setup)| &setup.decks)
                .find(|line| line.id == *deck)
                .map_or_else(String::new, |line| line.name.clone());
            if *in_draw {
                words::ai_draft_deck_in(lang, &deck, &name)
            } else {
                words::ai_draft_deck_out(lang, &deck, &name)
            }
        }
        Draft::Guidance { text: Some(_), .. } => words::ai_draft_prompt(lang, &name),
        Draft::Guidance { text: None, .. } => words::ai_draft_prompt_off(lang, &name),
        Draft::Changes { rules: Some(_), .. } => words::ai_draft_rules(lang, &name),
        Draft::Changes { rules: None, .. } => words::ai_draft_rules_off(lang, &name),
    }
}

/// One fact of a draft.
pub(super) fn fact(label: &'static str, value: String) -> AnyView {
    view! { <dt>{label}</dt><dd dir="auto">{value}</dd> }.into_any()
}

fn daily(lang: Lang, daily: Option<u32>) -> String {
    daily.map_or_else(
        || words::ai_daily_none(lang).to_owned(),
        |games| words::number(lang, u64::from(games)),
    )
}

/// The rules for a model's own changes, as facts.
pub(super) fn rules_facts(lang: Lang, rules: &DeckChanges) -> Vec<AnyView> {
    let cards = |cards: u8| words::number(lang, u64::from(cards));
    let mut facts = vec![
        fact(words::ai_changes_loss(lang), cards(rules.after_loss)),
        fact(words::ai_changes_drop(lang), cards(rules.after_drop)),
    ];
    if let Some(colours) = &rules.colours {
        let names: Vec<_> = colours
            .chars()
            .map(|colour| rules::colour_text(lang, colour))
            .collect();
        facts.push(fact(words::ai_changes_colours(lang), names.join(", ")));
    }
    if !rules.sets.is_empty() {
        let sets = rules.sets.join(", ").to_uppercase();
        facts.push(fact(words::ai_changes_sets(lang), sets));
    }
    if !rules.forbidden.is_empty() {
        let cards = rules.forbidden.join(", ");
        facts.push(fact(words::ai_changes_forbidden(lang), cards));
    }
    facts
}

/// The settings a draft changes, each as it is and as it would be.
fn changed(lang: Lang, held: &AiPlayerSettings, drafted: &AiPlayerSettings) -> Vec<AnyView> {
    let pairs = [
        (
            words::ai_name(lang),
            held.display_name.clone(),
            drafted.display_name.clone(),
        ),
        (
            words::ai_label(lang),
            held.label.clone(),
            drafted.label.clone(),
        ),
        (
            words::ai_max_games(lang),
            held.max_games.to_string(),
            drafted.max_games.to_string(),
        ),
        (
            words::ai_daily_games(lang),
            daily(lang, held.daily_games),
            daily(lang, drafted.daily_games),
        ),
    ];
    pairs
        .into_iter()
        .filter(|(_, held, drafted)| held != drafted)
        .map(|(label, held, drafted)| fact(label, format!("{held} → {drafted}")))
        .collect()
}

/// A deck in a new AI's draft: its format and its name.
fn deck_line(deck: &NewDeck) -> String {
    let name = deck.name.as_deref().unwrap_or_default();
    format!("{}: {name}", format_name(deck.format))
}

fn quote(text: &str) -> AnyView {
    view! { <blockquote class="ai-note" dir="auto">{text.to_owned()}</blockquote> }.into_any()
}

fn facts_view(facts: Vec<AnyView>) -> Option<AnyView> {
    (!facts.is_empty()).then(|| view! { <dl class="facts">{facts}</dl> }.into_any())
}

/// What a change comes to, as the page's own question or form says it.
fn effect(text: &'static str) -> AnyView {
    view! { <p class="meta">{text}</p> }.into_any()
}

/// A new AI's deck: its name, and opened its cards.
fn deck_view(lang: Lang, deck: &NewDeck) -> AnyView {
    let open = RwSignal::new(false);
    let (format, source) = (deck.format, deck.source.clone());
    let cards = move || {
        open.get()
            .then(|| decks::source_view(lang, format, source.clone()))
    };
    view! {
        <details class="fb-more" on:toggle=move |_| open.set(true)>
            <summary>{deck_line(deck)}</summary>
            {cards}
        </details>
    }
    .into_any()
}

/// Everything a new AI would be.
fn new_view(lang: Lang, plan: &NewAi) -> AnyView {
    let settings = &plan.settings;
    let mut facts = vec![
        fact(words::ai_mind(lang), settings.profile.clone()),
        fact(words::ai_label(lang), settings.label.clone()),
        fact(words::ai_max_games(lang), settings.max_games.to_string()),
        fact(
            words::ai_daily_games(lang),
            daily(lang, settings.daily_games),
        ),
    ];
    if !plan.ratings.is_empty() {
        let ratings: Vec<_> = plan
            .ratings
            .iter()
            .map(|start| {
                format!(
                    "{}: {}",
                    format_name(start.format),
                    elo_text(lang, start.elo)
                )
            })
            .collect();
        facts.push(fact(words::ai_rating_at_start(lang), ratings.join(", ")));
    }
    let rules = plan.changes.as_ref().map(|rules| {
        view! {
            <p class="field-label">{words::ai_changes(lang)}</p>
            {facts_view(rules_facts(lang, rules))}
        }
    });
    let prompt = plan.guidance.as_deref().map(|text| {
        view! { <p class="field-label">{words::ai_prompt(lang)}</p>{quote(text)} }
    });
    let decks = (!plan.decks.is_empty()).then(|| {
        let decks: Vec<_> = plan
            .decks
            .iter()
            .map(|deck| deck_view(lang, deck))
            .collect();
        view! { <p class="field-label">{words::ai_decks(lang)}</p>{decks} }
    });
    view! { {facts_view(facts)}{prompt}{rules}{decks} }.into_any()
}

/// Where a drafted deck comes from: a ready-made one, a list, or another
/// AI's, with that deck's own name.
fn origin(lang: Lang, known: &Known, source: &DeckSource) -> String {
    match source {
        DeckSource::Template { .. } => words::ai_from_ready(lang).to_owned(),
        DeckSource::List { .. } => words::ai_from_list(lang).to_owned(),
        DeckSource::Copy { deck } => known
            .iter()
            .find_map(|(player, setup)| {
                let held = setup.decks.iter().find(|held| held.id == *deck)?;
                Some(format!("{} · {}", name_of(player), held.name))
            })
            .unwrap_or_else(|| words::ai_from_other(lang).to_owned()),
    }
}

/// All of what a draft would change, and what follows from it: as much as the
/// page says where the same is done by hand.
fn details(lang: Lang, known: &Known, number: u32, draft: &Draft) -> Option<AnyView> {
    let held = |account: &[u8; 16]| {
        known
            .iter()
            .find(|(player, _)| player.account == *account)
            .cloned()
    };
    match draft {
        Draft::Create { plan } => Some(new_view(lang, plan)),
        Draft::Settings { account, settings } => {
            let (player, _) = held(account)?;
            facts_view(changed(lang, &player.settings, settings))
        }
        Draft::Rating {
            account,
            format,
            elo,
        } => {
            let before = held(account).and_then(|(_, setup)| {
                let rating = setup.ratings.iter().find(|r| r.format == *format)?;
                Some(elo_text(lang, rating.elo))
            });
            let before = before.unwrap_or_else(|| words::ai_rating_none(lang).to_owned());
            let facts = facts_view(vec![fact(
                words::ai_rating(lang),
                format!("{before} → {}", elo_text(lang, *elo)),
            )]);
            let (format, elo) = (*format, elo.to_string());
            let place = standing::line(lang, format!("ai-draft-place-{number}"), move || {
                (format, elo.clone())
            });
            Some(view! { {facts}{place}{effect(words::ai_rating_text(lang))} }.into_any())
        }
        Draft::AddDeck { deck, .. } => {
            let facts = facts_view(vec![
                fact(words::ai_format(lang), format_name(deck.format).to_owned()),
                fact(words::ai_from(lang), origin(lang, known, &deck.source)),
            ]);
            let cards = decks::source_view(lang, deck.format, deck.source.clone());
            Some(view! { {facts}{cards}{effect(words::ai_add_effect(lang))} }.into_any())
        }
        Draft::Guidance { text, .. } => {
            let text = text.as_deref().map(quote);
            Some(view! { {text}{effect(words::ai_prompt_effect(lang))} }.into_any())
        }
        Draft::Changes {
            rules: Some(rules), ..
        } => facts_view(rules_facts(lang, rules)),
        Draft::Switch { enabled, .. } => Some(effect(if *enabled {
            words::ai_on_text(lang)
        } else {
            words::ai_off_text(lang)
        })),
        Draft::InDraw { .. } => Some(effect(words::ai_draw_effect(lang))),
        Draft::Changes { rules: None, .. } => None,
    }
}

/// One draft's card.
fn draft_view(p: &Drafting, number: u32, draft: &Draft) -> AnyView {
    let p = *p;
    let lang = p.cx.lang;
    let at = Place::Draft(number);
    let (heading, body) = p.known.with(|known| {
        (
            title(lang, known, draft),
            details(lang, known, number, draft),
        )
    });
    let made = draft.clone();
    let id = format!("ai-draft-title-{number}");
    view! {
        <li class="ai-draft" aria-labelledby=id.clone()>
            <h4 id=id.clone()>{heading}</h4>
            {body}
            {p.acts.wrong(at)}
            <p class="actions" hidden=move || !p.acts.idle(at)>
                <button type="button" class="button primary button-sm" id=format!("ai-draft-{number}") aria-describedby=id.clone()
                    on:click=move |_| p.confirm(number, made.clone())>{glyph::glyph(glyph::CHECK)}<span>{words::ai_draft_confirm(lang)}</span></button>
                <button type="button" class="button quiet button-sm" aria-describedby=id.clone()
                    on:click=move |_| p.drop_draft(number)>{words::ai_draft_drop(lang)}</button>
            </p>
            {p.acts.panel(at)}
        </li>
    }
    .into_any()
}

/// What came of the last question.
fn answer_view(p: &Drafting) -> Option<AnyView> {
    let p = *p;
    let lang = p.cx.lang;
    let said = p.said.get();
    let drafts = p.drafts.get();
    if said.is_none() && drafts.is_empty() {
        return None;
    }
    let cards = (!drafts.is_empty()).then(|| {
        let cards = drafts
            .iter()
            .map(|(number, draft)| draft_view(&p, *number, draft))
            .collect_view();
        view! {
            <h3 class="ai-sub">{words::ai_drafts_title(lang)}</h3>
            <ol class="ai-drafts">{cards}</ol>
        }
    });
    Some(
        view! {
            <div id="ai-drafts-answer" tabindex="-1">
                {said.map(|said| view! { <p class="ai-said" dir="auto">{said}</p> })}
                {cards}
            </div>
        }
        .into_any(),
    )
}

/// The card; nothing while the assistant is not offered.
pub(super) fn section(p: &Drafting) -> impl IntoView + use<> {
    let p = *p;
    let lang = p.cx.lang;
    let offered = Memo::new(move |_| p.offer.with(Option::is_some));
    let idle = move || p.stage.get() == Stage::Idle;
    let goes = move || {
        p.offer.with(|offer| {
            offer.as_ref().map(|(provider, left)| {
                words::ai_drafts_goes(lang, provider, &words::number(lang, u64::from(*left)))
            })
        })
    };
    let typed = move || {
        let typed = p.words.with(|words| words.chars().count());
        words::ai_prompt_length(lang, &count(lang, typed), &count(lang, MAX_WORDS_CHARS))
    };
    let form = move || {
        view! {
            <form class="form" method="post" novalidate=true on:submit=move |event: leptos::ev::SubmitEvent| {
                event.prevent_default();
                p.submit();
            }>
                <div class="field">
                    <label for="ai-drafts-words">{words::ai_drafts_field(lang)}</label>
                    <textarea id="ai-drafts-words" class="ai-text" rows="3" maxlength=MAX_WORDS_CHARS.to_string() dir="auto"
                        aria-describedby="ai-drafts-goes"
                        disabled=move || !idle()
                        on:input=move |event| p.words.set(event_target_value(&event)) prop:value=move || p.words.get()></textarea>
                    // a pasted list is long: how much fits is said once it matters
                    <p class="hint" hidden=move || p.words.with(|words| words.len() < MAX_WORDS_CHARS / 2)>{typed}</p>
                    <p class="hint" id="ai-drafts-goes">{goes}</p>
                </div>
                <p class="error" role="alert">{move || p.wrong.get()}</p>
                <p class="actions" hidden=move || !idle()>
                    <button type="submit" class="button" id="ai-drafts-ask">{glyph::glyph(glyph::SPARKLES)}<span>{words::ai_drafts_ask(lang)}</span></button>
                </p>
            </form>
            {move || match p.stage.get() {
                Stage::Idle => ().into_any(),
                Stage::Asking { secs, .. } => view! {
                    <p class="working" role="status" tabindex="-1" id="ai-drafts-working">{words::ai_drafts_working(lang)}
                        // counted for the eye alone, not read out every second
                        <span class="meta num" aria-hidden="true">" "{words::ai_drafts_secs(lang, &secs.to_string())}</span></p>
                    <p class="actions"><button type="button" class="button quiet" on:click=move |_| p.stop()>{words::ai_drafts_stop(lang)}</button></p>
                }
                .into_any(),
            }}
            {move || answer_view(&p)}
        }
    };
    move || {
        offered.get().then(|| {
            view! {
                <section class="card ai-part" aria-labelledby="ai-drafts-title">
                    {parts::head(glyph::SPARKLES, "ai-drafts-title", words::ai_drafts(lang))}
                    <p>{words::ai_drafts_lead(lang)}</p>
                    {form()}
                </section>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::ranked::Format;

    /// Every kind of draft has its own line, which names the AI, and a draft
    /// for an AI that is gone meanwhile still says which.
    #[test]
    fn every_draft_says_what_it_would_do() {
        let account = [7; 16];
        let rules = DeckChanges {
            after_loss: 1,
            after_drop: 3,
            colours: Some("UR".into()),
            sets: vec!["dmu".into()],
            forbidden: vec!["Sol Ring".into()],
        };
        let deck = NewDeck {
            format: Format::Standard,
            name: Some("Inseln".into()),
            source: DeckSource::Copy { deck: [8; 16] },
        };
        let all = [
            Draft::Switch {
                account,
                enabled: true,
            },
            Draft::Switch {
                account,
                enabled: false,
            },
            Draft::Rating {
                account,
                format: Format::Standard,
                elo: 1_700,
            },
            Draft::AddDeck {
                account,
                deck: deck.clone(),
            },
            Draft::InDraw {
                account,
                deck: [8; 16],
                in_draw: true,
            },
            Draft::InDraw {
                account,
                deck: [8; 16],
                in_draw: false,
            },
            Draft::Guidance {
                account,
                base: 1,
                text: Some("Play red.".into()),
            },
            Draft::Guidance {
                account,
                base: 1,
                text: None,
            },
            Draft::Changes {
                account,
                rules: Some(rules),
            },
            Draft::Changes {
                account,
                rules: None,
            },
        ];
        for lang in Lang::ALL {
            let mut lines = std::collections::BTreeSet::new();
            for draft in &all {
                let line = title(lang, &Vec::new(), draft);
                assert!(line.contains(&common::id_end(&account)), "{lang:?}: {line}");
                assert!(lines.insert(line), "{lang:?}");
            }
        }
        assert_eq!(deck_line(&deck), "Standard: Inseln");
    }

    /// Asked again, the drafts that wait stay, and no two have one number.
    #[test]
    fn drafts_that_wait_outlive_the_next_question() {
        let owner = Owner::new();
        owner.set();
        let drafts = RwSignal::new(Vec::new());
        let number = StoredValue::new(0);
        let off = Draft::Switch {
            account: [7; 16],
            enabled: false,
        };
        join(drafts, number, vec![off.clone(), off.clone()]);
        drafts.update(|held| held.retain(|(number, _)| *number != 1));
        join(drafts, number, vec![off]);
        let numbers =
            drafts.with_untracked(|held| held.iter().map(|(n, _)| *n).collect::<Vec<_>>());
        assert_eq!(numbers, [0, 2]);
    }

    /// The reasons a person can do something about have their own words.
    #[test]
    fn why_nothing_was_drafted_is_said() {
        for lang in Lang::ALL {
            let all = [
                declined(lang, Declined::Exhausted),
                declined(lang, Declined::Busy),
                declined(lang, Declined::NotOffered),
                failed(lang, Cause::Timeout),
                failed(lang, Cause::Unreadable),
            ];
            let set: std::collections::BTreeSet<_> = all.iter().collect();
            assert_eq!(set.len(), all.len(), "{lang:?}");
        }
    }
}
