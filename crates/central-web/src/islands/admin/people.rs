//! Individual details and suppressed statistics. All visitor strings are text nodes.
use super::common;
use crate::islands::{
    about,
    account::when,
    feedback::{
        api::browser,
        csv::field,
        text::{hex, iso},
    },
};
use crate::words::{self, Lang};
use central_api::{
    about::{Details, Filter, Group, Person},
    admin::{AdminAnswer, AdminRequest},
};
use leptos::prelude::*;

pub(super) fn panel(lang: Lang, account: [u8; 16]) -> impl IntoView {
    let details = RwSignal::new(None);
    Effect::new(move |_| {
        leptos::task::spawn_local(async move {
            if about::offered().await
                && let Ok(AdminAnswer::About { details: data }) =
                    common::read(AdminRequest::About { account }).await
            {
                let _ = details.try_set(Some(*data));
            }
        });
    });
    move || details.get().map(|data| individual(lang, data))
}

fn surface(lang: Lang, key: Option<&str>) -> String {
    match key {
        Some("website") => words::security_kind_browser(lang),
        Some("play") => words::about_play(lang),
        Some("client") => words::security_kind_client(lang),
        _ => words::admin_stats_unknown(lang),
    }
    .to_owned()
}

fn device(lang: Lang, key: &str) -> String {
    match key {
        "desktop" => words::about_desktop(lang),
        "phone" => words::about_phone(lang),
        "tablet" => words::about_tablet(lang),
        "console" => words::about_console(lang),
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        "ios" => "iOS",
        "android" => "Android",
        _ => words::about_other(lang),
    }
    .to_owned()
}

fn individual(lang: Lang, d: Details) -> impl IntoView {
    let c = d.client;
    let v = d.visit;
    let fields=[
        (words::about_registered(lang),Some(surface(lang,d.registered_by.as_deref()))),
        (words::admin_stats_country(lang),d.country),
        (words::about_language(lang),v.page_language),
        (words::about_browser(lang),d.browser_language),
        (words::about_ask(lang),v.answers.source.map(|key|about::label(lang,&key).to_owned())),
        (words::about_words(lang),v.answers.words),
        (words::profile_birth_date(lang),v.answers.birth),
        (words::about_via(lang),v.referring_host),
        (words::about_campaign(lang),v.campaign),
        (words::about_first(lang),d.first_sign_in.map(|t|when(lang,t))),
        (words::admin_last_sign_in(lang),Some(surface(lang,d.signed_in_by.as_deref()))),
        (words::about_password_country(lang),d.last_country),
        (words::about_client(lang),c.as_ref().map(|i|i.language.clone())),
        (words::about_system(lang),c.as_ref().map(|i|device(lang,&i.system))),
        (words::about_machine(lang),c.as_ref().map(|i|device(lang,&i.machine))),
        (words::gws_version(lang),c.map(|i|i.version)),
        (words::about_days(lang),(!d.days.is_empty()).then(||d.days.join(", "))),
    ].into_iter().map(|(key,value)|view!{<dt>{key}</dt><dd dir="auto">{value.unwrap_or_else(||words::admin_stats_unknown(lang).to_owned())}</dd>}).collect_view();
    view! {<section class="card"><h2>{words::about_you_title(lang)}</h2><dl class="about-list">{fields}</dl></section>}
}

pub(super) fn groups(lang: Lang, groups: Vec<Group>) -> impl IntoView {
    let rows=groups.into_iter().map(|g|{
        let key=match g.dimension.as_str(){
            "country"=>words::admin_stats_country(lang),"language"=>words::about_language(lang),
            "source"=>words::about_ask(lang),"campaign"=>words::about_campaign(lang),
            "host"=>words::about_via(lang),"system"=>words::about_system(lang),
            "age"=>words::about_age(lang),"week"=>words::about_week(lang),
            "signed_in"=>words::about_first(lang),"fifth"=>words::about_fifth(lang),
            "played"=>words::about_played(lang),"registered"=>words::about_registered(lang),
            _=>words::admin_stats_retention(lang),
        };
        let suffix=match g.dimension.as_str(){"day1"=>" +1","day7"=>" +7","day30"=>" +30",_=>""};
        let value=match g.value {
            Some(v) if g.dimension=="source"=>about::label(lang,&v).to_owned(),
            Some(v) if g.dimension=="system"=>device(lang,&v),
            Some(v)=>v,
            None if matches!(g.dimension.as_str(),"signed_in"|"fifth"|"played"|"registered")=>String::new(),
            None=>words::admin_stats_unknown(lang).to_owned(),
        };
        let n=g.count.shown().map_or_else(||words::admin_stats_few(lang).to_owned(),|n|words::number(lang,u64::from(n)));
        view!{<tr><th scope="row">{key}{suffix}</th><td dir="auto">{value}</td><td>{n}</td></tr>}
    }).collect_view();
    view! {<section class="card"><h2>{words::admin_stats_registrations(lang)}</h2>
        <table class="about-list"><tbody>{rows}</tbody></table>
    </section>}
}

fn csv_row(p: Person) -> String {
    let a = p.account;
    [
        hex(&a.id),
        a.username,
        a.display_name.unwrap_or_default(),
        a.tag.map_or_default(central_api::profile::tag_text),
        iso(a.created_at),
        a.last_sign_in_at.map_or_default(iso),
        a.admin.to_string(),
        p.barred.to_string(),
        p.country.unwrap_or_default(),
        p.language.unwrap_or_default(),
        p.source.unwrap_or_default(),
        p.registered_by.unwrap_or_default(),
        p.last_active.unwrap_or_default(),
    ]
    .iter()
    .map(|s| field(s))
    .collect::<Vec<_>>()
    .join(",")
}

pub(super) async fn download(mut filter: Filter) -> bool {
    let Some(stamp) = crate::islands::session::login_stamp() else {
        return false;
    };
    let mut csv = String::from(
        "id,login,display_name,tag,created,last_sign_in,admin,barred,country,language,source,registered_by,last_active\r\n",
    );
    filter.offset = 0;
    loop {
        let Ok(AdminAnswer::People { people, more }) = common::read(AdminRequest::People {
            filter: Box::new(filter.clone()),
        })
        .await
        else {
            return false;
        };
        if crate::islands::session::login_stamp().as_ref() != Some(&stamp)
            || people.len() > 50
            || more && people.len() != 50
        {
            return false;
        }
        for person in people {
            csv.push_str(&csv_row(person));
            csv.push_str("\r\n");
        }
        if csv.len() > 32 * 1024 * 1024 {
            return false;
        }
        if !more {
            break;
        }
        filter.offset += 50;
    }
    browser::save("accounts.csv", csv.as_bytes(), "text/csv;charset=utf-8")
}
