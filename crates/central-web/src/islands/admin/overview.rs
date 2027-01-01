//! `/{lang}/account/admin/overview`: the administration's first view.
//! Figures with the counts Central reads in one statement
//! (`AdminRequest::Overview`), each leading to the page where the work is;
//! the ones that ask for attention (gateways awaiting approval, new
//! crashes, an assistant that is on and not offered) say so in words and in
//! the state's colour. The open reports (`AdminRequest::ReportFacets`), the
//! AI players (`AdminRequest::AiPlayers`), the assistant
//! (`AdminRequest::AssistantSettings`) and what is left of the legacy store
//! (`AdminRequest::LegacyAccounts`) come from their own reads, asked one
//! after the other once the counts are there: Central answers an address
//! four requests at a time and refuses a fifth as busy (`IN_FLIGHT`,
//! central-http's `browser.rs`). Every figure has its place from the start,
//! so nothing moves when an answer comes: until then a stand-in keeps the
//! value's place and the figure says that it is read, and a figure whose
//! read gives nothing says so. Everything is read again on request (the
//! button's glyph turns while it is), and what stands stays until the new
//! answer is there.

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

/// What a figure waits for: asked and not answered yet, read, or not to
/// be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fact<T> {
    /// Asked; no answer yet.
    Wait,
    /// Read.
    Known(T),
    /// Central gave nothing.
    Missing,
}

/// What a figure shows after a read: what was found; where nothing was
/// found, what stood; and where nothing stood, that nothing is to be had.
fn after<T>(stood: Fact<T>, found: Option<T>) -> Fact<T> {
    match (found, stood) {
        (Some(value), _) | (None, Fact::Known(value)) => Fact::Known(value),
        (None, Fact::Wait | Fact::Missing) => Fact::Missing,
    }
}

/// Puts what a read found in its figure's place ([`after`]).
fn settle<T: Send + Sync + 'static>(fact: RwSignal<Fact<T>>, found: Option<T>) {
    let _ = fact.try_update(|fact| *fact = after(std::mem::replace(fact, Fact::Wait), found));
}

/// What the figures read apart from the counts.
#[derive(Clone, Copy)]
struct Reads {
    media: RwSignal<Option<central_api::chat_media::Totals>>,
    /// The open reports and the new crashes.
    reports: RwSignal<Fact<(u64, u64)>>,
    ai: RwSignal<Fact<Ai>>,
    assistant: RwSignal<Fact<Glance>>,
    /// The accounts left in the legacy store, and its deadline.
    legacy: RwSignal<Fact<(usize, Option<i64>)>>,
}

impl Reads {
    fn new() -> Self {
        Self {
            media: RwSignal::new(None),
            reports: RwSignal::new(Fact::Wait),
            ai: RwSignal::new(Fact::Wait),
            assistant: RwSignal::new(Fact::Wait),
            legacy: RwSignal::new(Fact::Wait),
        }
    }

    /// Asks Central for each, one after the other and never at once: the
    /// page's counts and registration's switch are asked beside these, and
    /// Central refuses an address's fifth request in flight as busy.
    async fn ask(self, lang: Lang) {
        let filter = ReportFilter {
            statuses: vec![ReportStatus::New],
            ..ReportFilter::default()
        };
        let reports = match common::read(AdminRequest::ReportFacets { filter }).await {
            Ok(AdminAnswer::ReportFacets { facets }) => Some(glance(&facets)),
            _ => None,
        };
        settle(self.reports, reports);
        let ai = match common::read(AdminRequest::AiPlayers).await {
            Ok(AdminAnswer::AiPlayers { players }) => {
                let on = players.iter().filter(|player| player.enabled).count();
                let live: u64 = players
                    .iter()
                    .map(|player| u64::from(player.live_matches))
                    .sum();
                Some((players.len() as u64, on as u64, live))
            }
            _ => None,
        };
        settle(self.ai, ai);
        let legacy = match common::read(AdminRequest::LegacyAccounts).await {
            Ok(AdminAnswer::LegacyAccounts { store }) => {
                Some((store.accounts.len(), store.deadline))
            }
            _ => None,
        };
        settle(self.legacy, legacy);
        settle(self.assistant, assistant::glance(lang).await);
        let media = match call(&Request::Admin {
            request: AdminRequest::ChatMedia {},
        })
        .await
        {
            Ok(Response::Admin {
                answer: AdminAnswer::ChatMedia { totals },
            }) => Some(totals),
            _ => None,
        };
        let _ = self.media.try_set(media);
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
    toned(
        mark,
        label,
        value,
        if warn { Tone::Warn } else { Tone::Calm },
        sub,
        go,
    )
}

/// A figure of the overview in the tone `tone`.
fn toned(
    mark: &'static [glyph::Shape],
    label: &'static str,
    value: String,
    tone: Tone,
    sub: String,
    go: (&'static str, String),
) -> AnyView {
    parts::figure(Figure {
        mark,
        label,
        value,
        sub,
        tone,
        share: None,
        go: Some(go),
    })
}

/// A figure whose fact is not there: still read, or not to be had. Its
/// place, its name and its way to the work stand as they will.
fn unread(
    lang: Lang,
    missing: bool,
    mark: &'static [glyph::Shape],
    label: &'static str,
    go: (&'static str, String),
) -> AnyView {
    let (value, tone, sub) = if missing {
        ("–", Tone::Calm, words::admin_ov_failed(lang))
    } else {
        ("…", Tone::Wait, words::account_loading(lang))
    };
    toned(mark, label, value.to_owned(), tone, sub.to_owned(), go)
}

fn media_view(lang: Lang, totals: central_api::chat_media::Totals) -> impl IntoView + use<> {
    use central_api::chat_media::Kind;
    let rows = totals
        .days
        .into_iter()
        .map(|day| {
            let kind = match day.kind {
                Kind::Picture => words::media_picture(lang),
                Kind::Voice => words::media_voice(lang),
                Kind::Video => words::media_video(lang),
            };
            view! {
                <tr>
                    <th scope="row">{day.day}</th><td>{kind}</td>
                    <td>{day.uploads}</td><td>{day.refusals}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <section class="card">
            <h2 id="admin-media">{words::media_title(lang)}</h2>
            <dl class="facts">
                <dt>{words::media_files(lang)}</dt><dd>{totals.files}</dd>
                <dt>{words::media_bytes(lang)}</dt><dd>{totals.bytes}</dd>
                <dt>{words::media_room(lang)}</dt><dd>{totals.room}</dd>
            </dl>
            <div class="admin-table" role="region" aria-labelledby="admin-media" tabindex="0">
                <table>
                    <thead><tr><th>{words::fb_chart_day_head(lang)}" (UTC)"</th><th>{words::media_kind(lang)}</th>
                        <th>{words::media_uploads(lang)}</th><th>{words::media_refusals(lang)}</th>
                    </tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </section>
    }
}

/// The page: the figures, and registration's switch.
pub fn page(cx: Cx) -> impl IntoView {
    let lang = cx.lang;
    let counts = RwSignal::new(Counts::Loading);
    let reads = Reads::new();
    let again = RwSignal::new(0_u32);
    // while the page reads: the button says so, and a second press waits
    let reading = RwSignal::new(false);
    // the counts, and after them (`rest`) the figures' own reads in turn
    let count = move |rest: bool| {
        reading.set(true);
        leptos::task::spawn_local(async move {
            let found = match common::read(AdminRequest::Overview).await {
                Ok(AdminAnswer::Overview { overview }) => Counts::Ready(overview),
                Ok(_) => Counts::Failed(words::admin_ov_failed(lang)),
                Err(common::Unread::Other(_) | common::Unread::Missing) => {
                    Counts::Failed(words::admin_ov_failed(lang))
                }
                Err(unread) => {
                    let said = cx.unread_text(unread, problem_text(lang, Problem::Failed));
                    let Some(text) = said else {
                        let _ = reading.try_set(false);
                        return;
                    };
                    Counts::Failed(text)
                }
            };
            let _ = counts.try_set(found);
            if rest {
                reads.ask(lang).await;
            }
            let _ = reading.try_set(false);
        });
    };
    // Effects run in the browser only: the server renders "loading".
    Effect::new(move |_| count(true));
    let worker = cx.worker.get_value();
    view! {
        <div class="admin-page">
            <div class="admin-top">
                <p class="admin-lead">{words::admin_ov_lead(lang)}</p>
                // what stands stays until the new answer is there: nothing jumps
                <button type="button" class="button quiet button-sm admin-refresh" id="overview-refresh"
                    aria-busy=move || reading.get().then_some("true")
                    on:click=move |_| {
                        if reading.get_untracked() {
                            return;
                        }
                        count(true);
                        again.update(|n| *n = n.wrapping_add(1));
                    }>
                    {glyph::glyph(glyph::REFRESH_CW)}<span>{words::fb_refresh(lang)}</span>
                </button>
            </div>
            {move || match counts.get() {
                // every figure in its place from the start: nothing moves when the counts come
                Counts::Loading => tiles(lang, None, reads),
                Counts::Failed(text) => view! {
                    <p class="error" role="alert">{text}</p>
                    <p class="actions">
                        <button type="button" class="button" on:click=move |_| {
                            counts.set(Counts::Loading);
                            count(false);
                        }>{words::error_again(lang)}</button>
                    </p>
                }
                .into_any(),
                Counts::Ready(overview) => tiles(lang, Some(&overview), reads),
            }}
            {move || reads.media.get().map(|totals|media_view(lang,totals))}
            {registration_switch(lang, worker, again)}
            {super::telegram::panel(cx)}
        </div>
    }
}

/// Open registration's brake (`docs/accounts/registration-abuse.md`), for
/// administrators: closed during an attack, opened again by hand; a change
/// needs a sign-in under 30 minutes old, so a stale one signs in again here.
fn registration_switch(lang: Lang, worker: String, reread: RwSignal<u32>) -> AnyView {
    let open = RwSignal::new(None::<bool>);
    let busy = RwSignal::new(false);
    let again = RwSignal::new(false);
    let failed = RwSignal::new(false);
    // the state could not be read: said as that, not as a change that failed
    let unread = RwSignal::new(false);
    let read = move || {
        leptos::task::spawn_local(async move {
            let request = Request::Admin {
                request: AdminRequest::Registration,
            };
            match call(&request).await {
                Ok(Response::Admin {
                    answer: AdminAnswer::Registration { open: now, .. },
                }) => {
                    let _ = unread.try_set(false);
                    let _ = open.try_set(Some(now));
                }
                _ => {
                    let _ = unread.try_set(true);
                }
            }
        });
    };
    // when the page starts, and whenever the page is read again
    Effect::new(move |_| {
        reread.track();
        read();
    });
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
            {parts::head_with_help(lang, glyph::USER_PLUS, "registration-title", words::admin_registration(lang), words::admin_registration_invite_note(lang))}
            <p role="status">{move || match open.get() {
                Some(true) => words::admin_registration_open(lang),
                Some(false) => words::admin_registration_closed(lang),
                None if unread.get() => words::error_failed(lang),
                None => words::account_loading(lang),
            }}</p>
            <p class="meta">{words::admin_registration_lead(lang)}</p>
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

/// The figures for the counts `overview` (stand-ins while they are read),
/// with those of the reports, the AI players, the assistant and the legacy
/// store where they were read.
fn tiles(lang: Lang, overview: Option<&AdminOverview>, reads: Reads) -> AnyView {
    let code = lang.code();
    let path = move |section: Section| format!("/{code}/{}", section.slug());
    // a count's figure: what `said` makes of the counts, or its stand-in
    let counted = |mark: &'static [glyph::Shape],
                   label: &'static str,
                   go: (&'static str, String),
                   said: &dyn Fn(&AdminOverview) -> (String, bool, String)| {
        match overview {
            Some(overview) => {
                let (value, warn, sub) = said(overview);
                tile(mark, label, value, warn, sub, go)
            }
            None => unread(lang, false, mark, label, go),
        }
    };
    let accounts = counted(
        glyph::USERS,
        words::admin_accounts(lang),
        (words::admin_ov_accounts_go(lang), path(Section::AdminUsers)),
        &|overview| {
            (
                words::number(lang, overview.accounts),
                false,
                words::admin_ov_accounts(
                    lang,
                    &words::number(lang, overview.accounts_week),
                    &words::number(lang, overview.moved),
                ),
            )
        },
    );
    let pending = counted(
        glyph::HOURGLASS,
        words::gateways_pending(lang),
        (
            words::admin_ov_pending_go(lang),
            format!("{}#state=pending", path(Section::AdminGateways)),
        ),
        &|overview| {
            let waiting = overview.pending > 0;
            let sub = if waiting {
                words::admin_ov_pending(lang)
            } else {
                words::admin_ov_pending_none(lang)
            };
            (
                words::number(lang, overview.pending),
                waiting,
                sub.to_owned(),
            )
        },
    );
    let gateways = counted(
        glyph::SERVER,
        words::admin_ov_gateways(lang),
        (
            words::admin_ov_gateways_go(lang),
            format!("{}#state=approved", path(Section::AdminGateways)),
        ),
        &|overview| {
            (
                words::number(lang, overview.approved),
                false,
                words::admin_ov_gateways_sub(
                    lang,
                    &words::number(lang, overview.online),
                    &words::number(lang, overview.disabled),
                    &words::number(lang, overview.live_tokens),
                ),
            )
        },
    );
    let admins = counted(
        glyph::SHIELD_CHECK,
        words::admin_ov_admins(lang),
        (words::admin_audit(lang), path(Section::AdminAudit)),
        &|overview| {
            (
                words::number(lang, overview.admins),
                false,
                words::admin_ov_admins_sub(lang).to_owned(),
            )
        },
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

/// The open reports' figure; the feedback's page is another island's, and
/// its filters are its own.
fn reports_tile(lang: Lang, reports: RwSignal<Fact<(u64, u64)>>) -> impl IntoView + use<> {
    let code = lang.code();
    move || {
        let label = words::admin_ov_reports(lang);
        let go = (
            words::admin_ov_reports_go(lang),
            format!("/{code}/account/admin/feedback"),
        );
        match reports.get() {
            Fact::Known((open, crashes)) => tile(
                glyph::BUG,
                label,
                words::number(lang, open),
                crashes > 0,
                if crashes > 0 {
                    words::admin_ov_crashes(lang, &words::number(lang, crashes))
                } else {
                    words::admin_ov_calm(lang).to_owned()
                },
                go,
            ),
            fact => unread(lang, matches!(fact, Fact::Missing), glyph::BUG, label, go),
        }
    }
}

/// The AI players' figure.
fn ai_tile(lang: Lang, ai: RwSignal<Fact<Ai>>) -> impl IntoView + use<> {
    move || {
        let label = words::admin_ai_title(lang);
        let go = (
            words::admin_ov_ai_go(lang),
            format!("/{}/{}", lang.code(), Section::AdminAi.slug()),
        );
        match ai.get() {
            Fact::Known((players, on, live)) => tile(
                glyph::BOT,
                label,
                words::number(lang, players),
                false,
                words::admin_ov_ai_sub(lang, &words::number(lang, on), &words::number(lang, live)),
                go,
            ),
            fact => unread(lang, matches!(fact, Fact::Missing), glyph::BOT, label, go),
        }
    }
}

/// The assistant's figure: how it stands, and the day's requests where the
/// service counts them.
fn assistant_tile(lang: Lang, assistant: RwSignal<Fact<Glance>>) -> impl IntoView + use<> {
    move || {
        let label = words::admin_assistant_title(lang);
        let go = (
            words::admin_ov_assistant_go(lang),
            format!("/{}/{}", lang.code(), Section::AdminAssistant.slug()),
        );
        match assistant.get() {
            Fact::Known(glance) => {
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
                    label,
                    glance.state.to_owned(),
                    glance.warn,
                    sub,
                    go,
                )
            }
            fact => unread(
                lang,
                matches!(fact, Fact::Missing),
                glyph::SPARKLES,
                label,
                go,
            ),
        }
    }
}

/// What is left of the legacy store.
fn legacy_tile(lang: Lang, legacy: RwSignal<Fact<(usize, Option<i64>)>>) -> impl IntoView + use<> {
    move || {
        let label = words::admin_ov_legacy(lang);
        let go = (
            words::admin_legacy(lang),
            format!("/{}/{}", lang.code(), Section::AdminLegacy.slug()),
        );
        match legacy.get() {
            Fact::Known((left, deadline)) => tile(
                glyph::ARCHIVE,
                label,
                words::number(lang, left as u64),
                false,
                deadline.map_or_else(
                    || words::admin_legacy_no_deadline(lang).to_owned(),
                    |at| words::admin_ov_legacy_sub(lang, &day(lang, at)),
                ),
                go,
            ),
            fact => unread(
                lang,
                matches!(fact, Fact::Missing),
                glyph::ARCHIVE,
                label,
                go,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::reports::Count;

    #[test]
    fn chat_media_overview_seed() {
        let replies: Vec<AdminAnswer> =
            central_api::decode(include_bytes!("../../../browser/e2e-site/chat-media.json"))
                .unwrap();
        let Some(AdminAnswer::ChatMedia { totals }) = replies.into_iter().next() else {
            panic!()
        };
        let shown = Owner::new().with(|| media_view(Lang::En, totals).to_html());
        for text in [
            "7340032",
            "21467496448",
            "Picture",
            "Voice",
            "Video",
            "Refusals",
        ] {
            assert!(shown.contains(text));
        }
    }

    /// A read's answer takes the figure's place; a read that gives nothing
    /// leaves what stood, and says so only where nothing stood.
    #[test]
    fn what_a_figure_shows_after_a_read() {
        assert_eq!(after(Fact::Wait, Some(3)), Fact::Known(3));
        assert_eq!(after(Fact::Known(1), Some(3)), Fact::Known(3));
        assert_eq!(after(Fact::Missing, Some(3)), Fact::Known(3));
        assert_eq!(after(Fact::Known(1), None), Fact::Known(1));
        assert_eq!(after(Fact::<u8>::Wait, None), Fact::Missing);
        assert_eq!(after(Fact::<u8>::Missing, None), Fact::Missing);
    }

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
