//! Keep the fields shared with the website explicit. Adding a field to a
//! shared record requires a decision here before it can reach a native reply.
use central_api::{
    about::{Answers, ClientInfo, Details, Group, Person, Visit},
    admin::{AdminAccount, telegram::State},
    ai_runner::{AiRunnerAccount, AiRunnerTokenInfo},
    legacy::LegacyAccount,
    owner::TokenInfo,
    report_tokens::ReportTokenInfo,
    reports::{
        CrashGroup, DayCount, Neighbours, ReportAdmin, ReportDetail, ReportFacets, ReportSummary,
        SavedView,
    },
};

macro_rules! fields {
    ($name:ident, $ty:ident, $($field:ident),+ $(,)?) => {
        pub(super) fn $name(row: $ty) -> $ty {
            $ty { $($field: row.$field),+ }
        }
    };
}

fields!(
    gateway_token,
    TokenInfo,
    id,
    name,
    scopes,
    created_at,
    expires_at,
    revoked_at,
    last_used_at
);
fields!(
    report_token,
    ReportTokenInfo,
    id,
    name,
    scopes,
    created_by,
    created_by_name,
    created_by_tag,
    suspended,
    created_at,
    expires_at,
    revoked_at,
    revoked_by,
    revoked_by_name,
    revoked_by_tag,
    last_used_at
);
fields!(runner_account, AiRunnerAccount, id, display_name, tag);
fields!(
    runner,
    AiRunnerTokenInfo,
    id,
    name,
    accounts,
    created_by,
    created_by_name,
    created_by_tag,
    created_at,
    expires_at,
    revoked_at,
    revoked_by,
    revoked_by_name,
    revoked_by_tag,
    last_used_at
);
fields!(
    transfer,
    LegacyAccount,
    legacy_id,
    username,
    display_name,
    tag,
    progress,
    imported_at,
    failures,
    locked_until,
    must_change_password,
    banned,
    snapshot_bytes
);
fields!(group, Group, dimension, value, count);
fields!(
    account,
    AdminAccount,
    id,
    username,
    display_name,
    tag,
    source,
    state,
    created_at,
    last_sign_in_at,
    admin,
    reset_until
);
fields!(
    listed,
    Person,
    account,
    country,
    language,
    source,
    registered_by,
    last_active,
    barred
);
fields!(
    about,
    Details,
    visit,
    registered_by,
    country,
    browser_language,
    last_country,
    signed_in_by,
    first_sign_in,
    client,
    days
);
fields!(answers, Answers, source, words, birth);
fields!(platform, ClientInfo, language, system, machine, version);
fields!(
    visit,
    Visit,
    page_language,
    referring_host,
    campaign,
    answers
);
fields!(
    summary,
    ReportSummary,
    id,
    created_at,
    updated_at,
    gateway,
    token,
    gateway_says,
    gateway_version,
    channel,
    reporter,
    kind,
    status,
    excerpt,
    build,
    crash,
    has_record,
    record_complete,
    record_origin,
    record_bytes,
    issue,
    assignee,
    priority,
    labels,
    duplicate_of,
    signature,
    revision,
    done_at,
    deleted_at,
    seen,
    notes,
    times
);
fields!(
    detail,
    ReportDetail,
    summary,
    text,
    game_id,
    gateway_url,
    commit,
    crash_location,
    client,
    record,
    notes,
    audit,
    older,
    sightings
);
fields!(
    facets,
    ReportFacets,
    statuses,
    kinds,
    priorities,
    assignees,
    labels,
    gateways,
    tokens,
    channels,
    reporters,
    total
);
fields!(neighbours, Neighbours, previous, next, position, total);
fields!(
    crash, CrashGroup, signature, count, open, first, last, latest, message, location
);
fields!(day, DayCount, day, kind, count);
fields!(assignee, ReportAdmin, id, display_name, tag);
fields!(view, SavedView, id, name, query);

pub(super) fn telegram(row: State) -> State {
    State {
        bot: row.bot,
        targets: row.targets,
        issued: None,
    }
}

pub(super) fn runner_token(row: AiRunnerTokenInfo) -> AiRunnerTokenInfo {
    let mut result = runner(row);
    result.accounts = result.accounts.into_iter().map(runner_account).collect();
    result
}

pub(super) fn person(row: Person) -> Person {
    let mut result = listed(row);
    result.account = account(result.account);
    result
}

pub(super) fn details(row: Details) -> Details {
    let mut result = about(row);
    result.visit = visit(result.visit);
    result.visit.answers = answers(result.visit.answers);
    result.client = result.client.map(platform);
    result
}

pub(super) fn report(row: ReportDetail) -> ReportDetail {
    let mut result = detail(row);
    result.summary = summary(result.summary);
    result
}
