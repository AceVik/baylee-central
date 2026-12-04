//! `/{lang}/account/admin/overview`: the administration's first view.
//! Figures with the counts Central reads in one statement
//! (`AdminRequest::Overview`), each leading to the page where the work is;
//! the ones that ask for attention (gateways awaiting approval, new
//! crashes, an assistant that is on and not offered) say so in words and in
//! the state's colour. The open reports (`AdminRequest::ReportFacets`), the
//! AI players (`AdminRequest::AiPlayers`), the assistant
//! (`AdminRequest::AssistantSettings`) and what is left of the legacy store
//! (`AdminRequest::LegacyAccounts`) come from their own reads, and a figure
//! whose read gives nothing is left out. Everything is read again on
//! request, and what stands stays until the new answer is there.

use central_api::admin::{AdminAnswer, AdminOverview, AdminRequest};
use central_api::reports::{ReportFacets, ReportFilter, ReportKind, ReportStatus};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::assistant::{self, Glance};
use super::common::{self, Cx};
use super::parts::{self, Figure, Tone};
use crate::data::Section;
use crate::islands::account::{day, reauth};
use crate::islands::auth::{Problem, problem_text};
use crate::islands::central::{Failure, call};
use crate::islands::chat::glyph;
use crate::islands::focus;
use crate::words::{self, Lang};

/// The reports at a glance, from the facets under "new": the statuses are
/// counted without that filter (so the open ones: new, triaged, in
/// progress), the kinds under it (so the new crashes).
fn glance(facets: &ReportFacets) -> (u64, u64) {
    let open = facets
        .statuses
        .iter()
        .filter(|count| !count.value.done())
        .map(|count| count.count)
        .sum();
    let crashes = facets
        .kinds
        .iter()
        .filter(|count| count.value == ReportKind::Crash)
        .map(|count| count.count)
        .sum();
    (open, crashes)
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Counts {
    Loading,
    Ready(AdminOverview),
    Failed(&'static str),
}

/// The AI players at a glance: how many there are, how many are switched
/// on, and the matches they hold now.
type Ai = (u64, u64, u64);

/// What the figures read apart from the counts. Each is `None` until read,
/// and where nothing can be read.
#[derive(Clone, Copy)]
struct Reads {
    /// The accounts left in the legacy store, and its deadline.
    legacy: RwSignal<Option<(usize, Option<i64>)>>,
    /// The open reports and the new crashes.
    reports: RwSignal<Option<(u64, u64)>>,
    ai: RwSignal<Option<Ai>>,
    assistant: RwSignal<Option<Glance>>,
}

impl Reads {
    fn new() -> Self {
        Self {
            legacy: RwSignal::new(None),
            reports: RwSignal::new(None),
            ai: RwSignal::new(None),
            assistant: RwSignal::new(None),
        }
    }

    /// Asks Central for each. An answer that does not come leaves its
    /// figure as it stands.
    fn ask(self, lang: Lang) {
        leptos::task::spawn_local(async move {
            if let Ok(AdminAnswer::LegacyAccounts { store }) =
                common::read(AdminRequest::LegacyAccounts).await
            {
                let _ = self
                    .legacy
                    .try_set(Some((store.accounts.len(), store.deadline)));
            }
        });
        leptos::task::spawn_local(async move {
            let filter = ReportFilter {
                statuses: vec![ReportStatus::New],
                ..ReportFilter::default()
            };
            if let Ok(AdminAnswer::ReportFacets { facets }) =
                common::read(AdminRequest::ReportFacets { filter }).await
            {
                let _ = self.reports.try_set(Some(glance(&facets)));
            }
        });
        leptos::task::spawn_local(async move {
            if let Ok(AdminAnswer::AiPlayers { players }) =
                common::read(AdminRequest::AiPlayers).await
            {
                let on = players.iter().filter(|player| player.enabled).count();
                let live: u64 = players
                    .iter()
                    .map(|player| u64::from(player.live_matches))
                    .sum();
                let _ = self
                    .ai
                    .try_set(Some((players.len() as u64, on as u64, live)));
            }
        });
        leptos::task::spawn_local(async move {
            if let Some(found) = assistant::glance(lang).await {
                let _ = self.assistant.try_set(Some(found));
            }
        });
    }
}

/// A figure of the overview: calm or asking for a look, with its way to
/// the work.
fn tile(
    mark: &'static [glyph::Shape],
    label: &'static str,
    value: String,
    warn: bool,
    sub: String,
    go: (&'static str, String),
) -> AnyView {
    parts::figure(Figure {
        mark,
        label,
        value,
        sub,
        tone: if warn { Tone::Warn } else { Tone::Calm },
        share: None,
        go: Some(go),
    })
}

/// The page: the figures, and registration's switch.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let counts = RwSignal::new(Counts::Loading);
    let reads = Reads::new();
    let count = move || {
        leptos::task::spawn_local(async move {
            let found = match common::read(AdminRequest::Overview).await {
                Ok(AdminAnswer::Overview { overview }) => Counts::Ready(overview),
                Ok(_) => Counts::Failed(words::admin_ov_failed(lang)),
                Err(common::Unread::Other(_) | common::Unread::Missing) => {
                    Counts::Failed(words::admin_ov_failed(lang))
                }
                Err(unread) => match cx.unread_text(unread, problem_text(lang, Problem::Failed)) {
                    Some(text) => Counts::Failed(text),
                    None => return,
                },
            };
            let _ = counts.try_set(found);
        });
    };
    // Effects run in the browser only: the server renders "loading".
    Effect::new(move |_| {
        count();
        reads.ask(lang);
    });
    let worker = cx.worker.get_value();
    view! {
        <div class="admin-page">
            <div class="admin-top">
                <p class="admin-lead">{words::admin_ov_lead(lang)}</p>
                // what stands stays until the new answer is there: nothing jumps
                <button type="button" class="button quiet button-sm" id="overview-refresh" on:click=move |_| {
                    count();
                    reads.ask(lang);
                }>
                    {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
                </button>
            </div>
            {move || match counts.get() {
                Counts::Loading => view! { <p role="status" class="meta">{words::account_loading(lang)}</p> }.into_any(),
                Counts::Failed(text) => view! {
                    <p class="error" role="alert">{text}</p>
                    <p class="actions">
                        <button type="button" class="button" on:click=move |_| {
                            counts.set(Counts::Loading);
                            count();
                        }>{words::error_again(lang)}</button>
                    </p>
                }
                .into_any(),
                Counts::Ready(overview) => tiles(lang, &overview, reads),
            }}
            {registration_switch(lang, worker)}
        </div>
    }
}

/// Open registration's brake (`docs/registration-abuse.md`), for
/// administrators: closed during an attack, opened again by hand; a change
/// needs a sign-in under 30 minutes old, so a stale one signs in again here.
fn registration_switch(lang: Lang, worker: String) -> AnyView {
    let open = RwSignal::new(None::<bool>);
    let busy = RwSignal::new(false);
    let again = RwSignal::new(false);
    let failed = RwSignal::new(false);
    let read = move || {
        leptos::task::spawn_local(async move {
            let request = Request::Admin {
                request: AdminRequest::Registration,
            };
            match call(&request).await {
                Ok(Response::Admin {
                    answer: AdminAnswer::Registration { open: now, .. },
                }) => open.set(Some(now)),
                _ => failed.set(true),
            }
        });
    };
    Effect::new(move |_| read());
    let change = move || {
        let Some(now) = open.get_untracked() else {
            return;
        };
        busy.set(true);
        failed.set(false);
        leptos::task::spawn_local(async move {
            let request = Request::Admin {
                request: AdminRequest::SetRegistration { open: !now },
            };
            match call(&request).await {
                Ok(Response::Done) => open.set(Some(!now)),
                Err(Failure::Rejected) => again.set(true),
                _ => failed.set(true),
            }
            busy.set(false);
        });
    };
    let signed_again = Callback::new(move |()| {
        again.set(false);
        focus::after_render("#registration-switch");
        change();
    });
    view! {
        <section class="card admin-part" aria-labelledby="registration-title">
            {parts::head(glyph::USER_PLUS, "registration-title", words::admin_registration(lang))}
            <p role="status">{move || match open.get() {
                Some(true) => words::admin_registration_open(lang),
                Some(false) => words::admin_registration_closed(lang),
                None => words::account_loading(lang),
            }}</p>
            <p class="meta">{words::admin_registration_lead(lang)}</p>
            <p class="hint">{words::admin_registration_invite_note(lang)}</p>
            {move || failed.get().then(|| view! { <p class="error" role="alert">{words::push_failed(lang)}</p> })}
            {move || {
                if again.get() {
                    reauth(lang, worker.clone(), signed_again).into_any()
                } else {
                    // the label follows the state; the button stays, and the focus on it
                    let label = move || if open.get() == Some(false) {
                        words::admin_registration_reopen(lang)
                    } else {
                        words::admin_registration_close(lang)
                    };
                    view! {
                        <p><button type="button" class="button button-ghost" id="registration-switch" aria-disabled=move || (busy.get() || open.get().is_none()).then_some("true")
                            on:click=move |_| if !busy.get_untracked() { change() }>{label}</button></p>
                    }
                    .into_any()
                }
            }}
        </section>
    }
    .into_any()
}

/// The figures for the counts `overview`, with those of the reports, the
/// AI players, the assistant and the legacy store where they were read.
fn tiles(lang: Lang, overview: &AdminOverview, reads: Reads) -> AnyView {
    let code = lang.code();
    let path = move |section: Section| format!("/{code}/{}", section.slug());
    let accounts = tile(
        glyph::USERS,
        words::admin_accounts(lang),
        words::number(lang, overview.accounts),
        false,
        words::admin_ov_accounts(
            lang,
            &words::number(lang, overview.accounts_week),
            &words::number(lang, overview.moved),
        ),
        (words::admin_ov_accounts_go(lang), path(Section::AdminUsers)),
    );
    let waiting = overview.pending > 0;
    let pending = tile(
        glyph::HOURGLASS,
        words::gateways_pending(lang),
        words::number(lang, overview.pending),
        waiting,
        if waiting {
            words::admin_ov_pending(lang)
        } else {
            words::admin_ov_pending_none(lang)
        }
        .to_owned(),
        (
            words::admin_ov_pending_go(lang),
            format!("{}#state=pending", path(Section::AdminGateways)),
        ),
    );
    let gateways = tile(
        glyph::SERVER,
        words::admin_ov_gateways(lang),
        words::number(lang, overview.approved),
        false,
        words::admin_ov_gateways_sub(
            lang,
            &words::number(lang, overview.online),
            &words::number(lang, overview.disabled),
            &words::number(lang, overview.live_tokens),
        ),
        (
            words::admin_ov_gateways_go(lang),
            format!("{}#state=approved", path(Section::AdminGateways)),
        ),
    );
    let admins = tile(
        glyph::SHIELD_CHECK,
        words::admin_ov_admins(lang),
        words::number(lang, overview.admins),
        false,
        words::admin_ov_admins_sub(lang).to_owned(),
        (words::admin_audit(lang), path(Section::AdminAudit)),
    );
    parts::tiles(
        words::account_admin(lang),
        (
            accounts,
            pending,
            reports_tile(lang, reads.reports),
            gateways,
            ai_tile(lang, reads.ai),
            assistant_tile(lang, reads.assistant),
            admins,
            legacy_tile(lang, reads.legacy),
        ),
    )
}

/// The open reports' figure, once read; the feedback's page is another
/// island's, and its filters are its own.
fn reports_tile(lang: Lang, reports: RwSignal<Option<(u64, u64)>>) -> impl IntoView + use<> {
    let code = lang.code();
    move || {
        reports.get().map(|(open, crashes)| {
            tile(
                glyph::BUG,
                words::admin_ov_reports(lang),
                words::number(lang, open),
                crashes > 0,
                if crashes > 0 {
                    words::admin_ov_crashes(lang, &words::number(lang, crashes))
                } else {
                    words::admin_ov_calm(lang).to_owned()
                },
                (
                    words::admin_ov_reports_go(lang),
                    format!("/{code}/account/admin/feedback"),
                ),
            )
        })
    }
}

/// The AI players' figure, once read.
fn ai_tile(lang: Lang, ai: RwSignal<Option<Ai>>) -> impl IntoView + use<> {
    move || {
        ai.get().map(|(players, on, live)| {
            tile(
                glyph::BOT,
                words::admin_ai_title(lang),
                words::number(lang, players),
                false,
                words::admin_ov_ai_sub(lang, &words::number(lang, on), &words::number(lang, live)),
                (
                    words::admin_ov_ai_go(lang),
                    format!("/{}/{}", lang.code(), Section::AdminAi.slug()),
                ),
            )
        })
    }
}

/// The assistant's figure, once read: how it stands, and the day's requests
/// where the service counts them.
fn assistant_tile(lang: Lang, assistant: RwSignal<Option<Glance>>) -> impl IntoView + use<> {
    move || {
        assistant.get().map(|glance| {
            let sub = glance.today.map_or_else(
                || words::assistant_admin_today_none(lang).to_owned(),
                |(today, max)| {
                    words::admin_ov_assistant_sub(
                        lang,
                        &words::number(lang, u64::from(today)),
                        &words::number(lang, u64::from(max)),
                    )
                },
            );
            tile(
                glyph::SPARKLES,
                words::admin_assistant_title(lang),
                glance.state.to_owned(),
                glance.warn,
                sub,
                (
                    words::admin_ov_assistant_go(lang),
                    format!("/{}/{}", lang.code(), Section::AdminAssistant.slug()),
                ),
            )
        })
    }
}

/// What is left of the legacy store, once read.
fn legacy_tile(
    lang: Lang,
    legacy: RwSignal<Option<(usize, Option<i64>)>>,
) -> impl IntoView + use<> {
    move || {
        legacy.get().map(|(left, deadline)| {
            tile(
                glyph::ARCHIVE,
                words::admin_ov_legacy(lang),
                words::number(lang, left as u64),
                false,
                deadline.map_or_else(
                    || words::admin_legacy_no_deadline(lang).to_owned(),
                    |at| words::admin_ov_legacy_sub(lang, &day(lang, at)),
                ),
                (
                    words::admin_legacy(lang),
                    format!("/{}/{}", lang.code(), Section::AdminLegacy.slug()),
                ),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::reports::Count;

    /// The open reports are the statuses not done; the new crashes are
    /// the crashes among the new.
    #[test]
    fn the_reports_at_a_glance() {
        let facets = ReportFacets {
            statuses: vec![
                Count {
                    value: ReportStatus::New,
                    count: 4,
                },
                Count {
                    value: ReportStatus::Triaged,
                    count: 2,
                },
                Count {
                    value: ReportStatus::InProgress,
                    count: 1,
                },
                Count {
                    value: ReportStatus::Resolved,
                    count: 9,
                },
                Count {
                    value: ReportStatus::WontFix,
                    count: 3,
                },
                Count {
                    value: ReportStatus::Duplicate,
                    count: 5,
                },
            ],
            kinds: vec![
                Count {
                    value: ReportKind::Bug,
                    count: 2,
                },
                Count {
                    value: ReportKind::Crash,
                    count: 2,
                },
            ],
            priorities: vec![],
            assignees: vec![],
            labels: vec![],
            gateways: vec![],
            tokens: Vec::new(),
            channels: vec![],
            reporters: vec![],
            total: 4,
        };
        assert_eq!(glance(&facets), (7, 2));
    }
}
