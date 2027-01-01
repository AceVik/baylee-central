//! `/{lang}/account/admin/users`: the accounts, newest first, 50 a page, or
//! those whose name holds a search's words, or the one with a `#tag`
//! (`AdminRequest::Accounts`, `AccountQuery`). As the old build's page did,
//! the list follows the field once typing pauses (the newest answer
//! winning), Escape empties the field, and Ctrl+K or ⌘K reaches it from
//! anywhere on the page. Unlike it, the search stays out of the address
//! (decided for the reset code's page, `docs/assurance/README.md`). A
//! search Central would refuse is said and never sent.

use std::time::Duration;

use central_api::{
    about::{Filter, SOURCES, Sort},
    admin::{AdminAnswer, AdminRequest},
};
use leptos::prelude::*;

use super::common::{self, Cx};
use super::{Listing, Row, parts, query};
use crate::islands::account::when;
use crate::islands::auth::{Problem, problem_text};
use crate::islands::chat::glyph;
use crate::islands::field;
use crate::islands::focus;
use crate::words;

/// How long typing pauses before the list follows the field.
const PAUSE: Duration = Duration::from_millis(300);

/// The page's signals. All of it is `Copy`.
#[derive(Clone, Copy)]
struct Users {
    cx: Cx,
    filter: RwSignal<Option<Filter>>,
    rows: RwSignal<Vec<Row>>,
    more: RwSignal<bool>,
    listing: RwSignal<Listing>,
    adding: RwSignal<bool>,
    /// The search the list shows.
    asked: StoredValue<Option<String>>,
    /// The newest list request: an older one's answer is not drawn.
    generation: StoredValue<u32>,
    typed: RwSignal<String>,
    search_error: RwSignal<Option<&'static str>>,
    /// The pause after typing, until the list follows.
    pause: StoredValue<Option<TimeoutHandle>>,
    /// The AI players, read with the first list, so that every AI account
    /// in it is marked.
    roster: StoredValue<Option<common::Roster>>,
}

impl Users {
    fn filter_by(self, change: impl FnOnce(&mut Filter)) {
        self.filter.update_untracked(|f| {
            if let Some(f) = f {
                change(f);
            }
        });
        if let Ok(q) = self.checked() {
            self.ask(q);
        }
    }

    /// Reads a page of accounts: the first of the search `asked`, or the
    /// one after `before`.
    fn read(self, before: Option<[u8; 16]>) {
        let Some(generation) = self.generation.try_get_value() else {
            return;
        };
        let generation = if before.is_none() {
            generation.wrapping_add(1)
        } else {
            generation
        };
        self.generation.set_value(generation);
        let query = self.asked.get_value();
        let lang = self.cx.lang;
        leptos::task::spawn_local(async move {
            let answer = if let Some(mut f) = self.filter.try_get_untracked().flatten() {
                f.query = query;
                f.offset = if before.is_none() {
                    0
                } else {
                    self.rows
                        .with_untracked(|r| u32::try_from(r.len()).unwrap_or_default())
                };
                common::read(AdminRequest::People {
                    filter: Box::new(f),
                })
                .await
                .map(|response| match response {
                    AdminAnswer::People { people, more } => AdminAnswer::Accounts {
                        accounts: people.into_iter().map(|p| p.account).collect(),
                        more,
                    },
                    other => other,
                })
            } else {
                common::read(AdminRequest::Accounts { query, before }).await
            };
            // a newer search, or a page that is gone, draws its own
            if self.generation.try_get_value() != Some(generation) {
                return;
            }
            match answer {
                Ok(AdminAnswer::Accounts { accounts, more }) => {
                    // an AI player is never listed without its badge
                    let roster = match common::roster_kept(self.roster).await {
                        Ok(roster) => roster,
                        Err(unread) => {
                            let missing = problem_text(lang, Problem::Failed);
                            if let Some(text) = self.cx.unread_text(unread, missing) {
                                let _ = self.listing.try_set(Listing::Failed(text));
                            }
                            let _ = self.adding.try_set(false);
                            return;
                        }
                    };
                    if self.generation.try_get_value() != Some(generation) {
                        return;
                    }
                    let found: Vec<Row> = accounts
                        .into_iter()
                        .map(|account| Row::from(account).marked(&roster))
                        .collect();
                    let next = found.first().map(Row::key);
                    if before.is_some() {
                        self.rows.update(|rows| rows.extend(found));
                    } else {
                        self.rows.set(found);
                    }
                    self.more.set(more);
                    self.listing.set(Listing::Ready);
                    // after "Show more" the keyboard goes on at the first new account
                    if before.is_some()
                        && let Some(key) = next
                    {
                        focus::after_render(format!("#admin-user-{key}"));
                    }
                }
                Ok(_) => self
                    .listing
                    .set(Listing::Failed(problem_text(lang, Problem::Failed))),
                Err(unread) => {
                    // the search was checked: a refusal is the role or the session
                    let missing = problem_text(lang, Problem::Failed);
                    if let Some(text) = self.cx.unread_text(unread, missing) {
                        self.listing.set(Listing::Failed(text));
                    }
                }
            }
            self.adding.set(false);
        });
    }

    /// Lists what `asked` finds, from its first page.
    fn ask(self, asked: Option<String>) {
        self.asked.set_value(asked);
        self.rows.set(Vec::new());
        self.more.set(false);
        self.listing.set(Listing::Loading);
        self.read(None);
    }

    /// The field as typed now, as Central would read it: a search it would
    /// refuse is said, and not sent.
    fn checked(self) -> Result<Option<String>, ()> {
        let checked = query(&self.typed.get_untracked());
        self.search_error.set(
            checked
                .is_err()
                .then(|| words::admin_search_error(self.cx.lang)),
        );
        checked
    }

    /// Typing paused: the list follows the field, unless it shows that
    /// search already.
    fn follow(self) {
        let _ = self.pause.try_set_value(None);
        if let Ok(asked) = self.checked()
            && (asked != self.asked.get_value()
                || matches!(self.listing.get_untracked(), Listing::Failed(_)))
        {
            self.ask(asked);
        }
    }

    /// A key typed into the field: the pause starts again.
    fn typed(self, value: String) {
        self.typed.set(value);
        if let Some(Some(pause)) = self.pause.try_get_value() {
            pause.clear();
        }
        let handle = set_timeout(move || self.follow(), PAUSE).ok();
        self.pause.set_value(handle);
    }

    /// Escape in the field empties it, and the list shows every account.
    fn escape(self, event: &leptos::ev::KeyboardEvent) {
        if event.key() != "Escape" || self.typed.get_untracked().is_empty() {
            return;
        }
        event.prevent_default();
        if let Some(Some(pause)) = self.pause.try_get_value() {
            pause.clear();
        }
        self.typed.set(String::new());
        self.follow();
    }

    /// The search's submit: at once, whatever the pause.
    fn search(self, event: &leptos::ev::SubmitEvent) {
        event.prevent_default();
        if let Some(Some(pause)) = self.pause.try_get_value() {
            pause.clear();
        }
        let _ = self.pause.try_set_value(None);
        match self.checked() {
            Ok(asked) => self.ask(asked),
            Err(()) => focus::after_render("#admin-users-search"),
        }
    }

    /// "Show more": the page after the last account shown.
    fn more(self) {
        if self.adding.get_untracked() {
            return;
        }
        let Some(last) = self
            .rows
            .with_untracked(|rows| rows.last().map(|row| row.id))
        else {
            return;
        };
        self.adding.set(true);
        self.read(Some(last));
    }
}

fn row_view(cx: Cx, row: &Row) -> impl IntoView + use<> {
    let lang = cx.lang;
    let pill = row
        .admin
        .then(|| view! { " " <span class="pill info">{words::admin_pill(lang)}</span> });
    let ai = row
        .ai
        .as_ref()
        .map(|badge| view! { " " {crate::islands::ui::ai_badge::ai_badge(lang, badge)} });
    let source = if row.moved {
        words::profile_source_moved(lang)
    } else {
        words::profile_source_registered(lang)
    };
    let last = row
        .last_sign_in_at
        .map_or_else(|| "–".to_owned(), |at| when(lang, at));
    view! {
        <tr>
            <th scope="row">
                <a id=format!("admin-user-{}", row.key()) href=common::user_path(lang, &row.id)><bdi translate="no">{row.name()}</bdi></a>
                {pill}
                {ai}
            </th>
            <td><code translate="no">{row.username.clone()}</code></td>
            <td>{source}</td>
            <td class="num">{when(lang, row.created_at)}</td>
            <td class="num">{last}</td>
        </tr>
    }
}

fn results(u: Users) -> impl IntoView {
    let lang = u.cx.lang;
    move || {
        let rows = u.rows.get();
        match u.listing.get() {
            Listing::Loading => {
                view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }
                    .into_any()
            }
            Listing::Failed(text) => view! {
                <p class="error" role="alert">{text}</p>
                <p class="actions">
                    <button type="button" class="button" on:click=move |_| {
                        u.listing.set(Listing::Loading);
                        u.read(None);
                    }>{words::error_again(lang)}</button>
                </p>
            }
            .into_any(),
            Listing::Ready if rows.is_empty() => {
                parts::empty(glyph::SEARCH, words::admin_none(lang))
            }
            Listing::Ready => {
                let count = rows.len().to_string();
                let body = rows.iter().map(|row| row_view(u.cx, row)).collect_view();
                let more = u.more.get().then(|| {
                    view! {
                        <p class="actions">
                            <button type="button" class="button"
                                aria-disabled=move || u.adding.get().then_some("true")
                                on:click=move |_| u.more()>{words::admin_more(lang)}</button>
                        </p>
                    }
                });
                view! {
                    <p role="status" class="meta">{words::admin_count(lang, &count)}</p>
                    <div class="admin-table" role="region" aria-label=words::admin_accounts(lang) tabindex="0">
                        <table>
                            <thead>
                                <tr>
                                    <th scope="col">{words::profile_handle(lang)}</th>
                                    <th scope="col">{words::profile_signin_name(lang)}</th>
                                    <th scope="col">{words::profile_source(lang)}</th>
                                    <th scope="col">{words::admin_created(lang)}</th>
                                    <th scope="col">{words::admin_last_sign_in(lang)}</th>
                                </tr>
                            </thead>
                            <tbody>{body}</tbody>
                        </table>
                    </div>
                    {more}
                }
                .into_any()
            }
        }
    }
}

/// The page: the search and the accounts it found.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let u = Users {
        cx,
        filter: RwSignal::new(None),
        rows: RwSignal::new(Vec::new()),
        more: RwSignal::new(false),
        listing: RwSignal::new(Listing::Loading),
        adding: RwSignal::new(false),
        asked: StoredValue::new(None),
        generation: StoredValue::new(0),
        typed: RwSignal::new(String::new()),
        search_error: RwSignal::new(None),
        pause: StoredValue::new(None),
        roster: StoredValue::new(None),
    };
    // Effects run in the browser only: the newest accounts first.
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            if crate::islands::about::offered().await {
                let _ = u.filter.try_set(Some(Filter::default()));
            }
            u.read(None);
        });
    });
    // Ctrl+K or ⌘K from anywhere on the page reaches the search
    #[cfg(target_arch = "wasm32")]
    {
        let keys = window_event_listener(leptos::ev::keydown, move |event| {
            if (event.ctrl_key() || event.meta_key()) && event.key().eq_ignore_ascii_case("k") {
                event.prevent_default();
                focus::after_render("#admin-users-search");
            }
        });
        on_cleanup(move || keys.remove());
    }
    on_cleanup(move || {
        if let Some(Some(pause)) = u.pause.try_get_value() {
            pause.clear();
        }
    });
    view! {
        <div class="card">
            <form class="form admin-search" role="search" method="post" novalidate=true on:submit=move |event| u.search(&event)>
                <div class="field">
                    <label for="admin-users-search">{words::admin_search(lang)}</label>
                    <div class="inset">
                        {field::mark(glyph::SEARCH)}
                        <input id="admin-users-search" type="search" autocomplete="off" autocapitalize="none" spellcheck="false" maxlength="64"
                            aria-describedby="admin-users-search-hint" aria-keyshortcuts="Control+K Meta+K"
                            on:input=move |ev| u.typed(event_target_value(&ev)) on:keydown=move |ev| u.escape(&ev)
                            prop:value=move || u.typed.get() />
                        {field::help(lang, "admin-users-search-hint".to_owned(), words::admin_search(lang), words::admin_search_hint(lang))}
                        <button
                            type="submit"
                            class="inset-end"
                            title=words::admin_search_submit(lang)
                            aria-label=words::admin_search_submit(lang)
                        >
                            {glyph::glyph(glyph::SEARCH)}
                        </button>
                    </div>
                </div>
                {move || u.filter.with(Option::is_some).then(||filters(u))}
                <p class="error" role="alert">{move || u.search_error.get()}</p>
            </form>
        </div>
        <div class="admin-results" aria-busy=move || (u.listing.get() == Listing::Loading || u.adding.get()).then_some("true")>
            {results(u)}
        </div>
    }
}

fn filters(u: Users) -> impl IntoView {
    let lang = u.cx.lang;
    let saving = RwSignal::new(false);
    let save = move |_| {
        let Some(mut f) = u.filter.get_untracked() else {
            return;
        };
        let Ok(query) = u.checked() else { return };
        f.query = query;
        saving.set(true);
        leptos::task::spawn_local(async move {
            if !super::people::download(f).await {
                let _ = u.search_error.try_set(Some(words::error_again(lang)));
            }
            let _ = saving.try_set(false);
        });
    };
    let sources = SOURCES
        .into_iter()
        .map(|s| view! {<option value=s>{crate::islands::about::label(lang,s)}</option>})
        .collect_view();
    view! {
        <div class="about-filters">
            <label>{words::admin_stats_country(lang)}
                <input type="text" maxlength="2" placeholder="DE" on:change=move |e|{let v=event_target_value(&e).trim().to_ascii_uppercase();u.filter_by(|f|f.country=(!v.is_empty()).then_some(v));}/>
            </label>
            <label>{words::about_language(lang)}
                <input type="text" maxlength="16" placeholder="de" on:change=move |e|{let v=event_target_value(&e).trim().to_owned();u.filter_by(|f|f.language=(!v.is_empty()).then_some(v));}/>
            </label>
            <label>{words::about_ask(lang)}
                <select on:change=move |e|{let v=event_target_value(&e);u.filter_by(|f|f.source=(!v.is_empty()).then_some(v));}>
                    <option value="">{words::fb_any(lang)}</option>{sources}
                </select>
            </label>
            <label>{words::about_registered(lang)}
                <select on:change=move |e|{let v=event_target_value(&e);u.filter_by(|f|f.registered_by=(!v.is_empty()).then_some(v));}>
                    <option value="">{words::fb_any(lang)}</option>
                    <option value="website">{words::security_kind_browser(lang)}</option>
                    <option value="unknown">{words::admin_stats_unknown(lang)}</option>
                </select>
            </label>
            <label>{words::about_active(lang)}
                <input type="number" min="1" max="400" on:change=move |e|u.filter_by(|f|f.active=event_target_value(&e).parse().ok())/>
            </label>
            <label>{words::fb_sort(lang)}
                <select on:change=move |e|u.filter_by(|f|f.sort=match event_target_value(&e).as_str(){
                    "old"=>Sort::Oldest,"name"=>Sort::Name,"recent"=>Sort::Recent,_=>Sort::Newest,
                })>
                    <option value="new">{words::about_newest(lang)}</option>
                    <option value="old">{words::about_oldest(lang)}</option>
                    <option value="name">{words::register_display(lang)}</option>
                    <option value="recent">{words::admin_last_sign_in(lang)}</option>
                </select>
            </label>
            <label><input type="checkbox" on:change=move |e|u.filter_by(|f|f.never_returned=event_target_checked(&e)) />{words::about_never(lang)}</label>
            <label><input type="checkbox" on:change=move |e|u.filter_by(|f|f.admin=event_target_checked(&e)) />{words::about_admin(lang)}</label>
            <label><input type="checkbox" on:change=move |e|u.filter_by(|f|f.barred=event_target_checked(&e)) />{words::about_barred(lang)}</label>
            <button type="button" class="button" disabled=move || saving.get() on:click=save>{glyph::glyph(glyph::DOWNLOAD)}{words::about_csv(lang)}</button>
        </div>
    }
}
