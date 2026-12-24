//! Documents the server writes itself: `robots.txt`, `sitemap.xml`, the web
//! app manifests and the TDM declaration.

use std::fmt::Write as _;

use central_web::data::{Funding, GIVING, Section};
use central_web::site::{Assets, Page, Snapshot, x_default};
use central_web::words::{self, Lang};

/// `robots.txt`. Every crawler, the ones that gather training data for
/// language models included (`LICENSE.md` § 4, owner 04.12.2026), may read
/// every public page. All are kept off the account area in every language
/// (one pattern, RFC 9309's `*`), off `/site/` (the Impressum's bait for
/// robots that ignore this file) and off `/api/`. The Impressum is not
/// refused: it answers `noindex`, and a crawler sees that only on a page it
/// may fetch.
#[must_use]
pub fn robots(origin: &str) -> String {
    let mut out =
        String::from("User-agent: *\nDisallow: /*/account\nDisallow: /site/\nDisallow: /api/\n\n");
    let _ = writeln!(out, "Sitemap: {origin}/sitemap.xml");
    out
}

/// The day the start page's own words last changed (its title, heading
/// and the news of the newest releases).
const HOME_WORDS: &str = "2026-12-25";

/// The date a page's content last changed, `YYYY-MM-DD`, where known.
fn changed(page: Page, data: &Snapshot) -> Option<String> {
    match page {
        Page::Download => data.release.as_ref().map(|release| release.date.clone()),
        Page::Home => {
            let release = data.release.as_ref().map(|release| release.date.clone());
            let cards = data.cards.as_ref().map(|cards| cards.date.clone());
            // the day its own words last changed, below whatever the
            // release and the card numbers say
            release
                .into_iter()
                .chain(cards)
                .chain(Some(HOME_WORDS.to_owned()))
                .filter(|date| date.len() == 10)
                .max()
        }
        Page::Privacy => Some("2026-11-10".to_owned()),
        // the day a guide's words last changed
        // the cards' counts are the newest release's, and so is the changelog
        Page::Cards => data.cards.as_ref().map(|cards| cards.date.clone()),
        Page::Changelog => data
            .notes
            .as_ref()
            .and_then(|notes| notes.first())
            .map(|note| note.date.clone()),
        Page::Features
        | Page::Faq
        | Page::Technology
        | Page::Rules
        | Page::Formats
        | Page::Linux => Some("2026-12-25".to_owned()),
        Page::Commander => Some("2026-12-20".to_owned()),
        Page::Standard => Some("2026-12-18".to_owned()),
        Page::PlayVsAi | Page::DeckBuilder | Page::Highlander | Page::Minigames => {
            Some("2026-12-09".to_owned())
        }
        _ => None,
    }
    .filter(|date| date.len() == 10)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `sitemap.xml`: every indexed page in every language, each naming its
/// translations, with the date its content last changed where known.
#[must_use]
pub fn sitemap(origin: &str, data: &Snapshot) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n",
    );
    for page in Page::LISTED.into_iter().filter(|page| page.indexed()) {
        for lang in Lang::ALL {
            let _ = writeln!(
                out,
                "  <url>\n    <loc>{}</loc>",
                escape(&format!("{origin}{}", page.path(lang)))
            );
            for other in Lang::ALL {
                let href = escape(&format!("{origin}{}", page.path(other)));
                let _ = writeln!(
                    out,
                    "    <xhtml:link rel=\"alternate\" hreflang=\"{}\" href=\"{href}\"/>",
                    other.tag()
                );
            }
            let href = escape(&x_default(page, origin));
            let _ = writeln!(
                out,
                "    <xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"{href}\"/>"
            );
            if let Some(date) = changed(page, data) {
                let _ = writeln!(out, "    <lastmod>{}</lastmod>", escape(&date));
            }
            out.push_str("  </url>\n");
        }
    }
    // a page in one language: its own address, no translations
    let page = Page::Changelog;
    if let Some(lang) = page.only() {
        let _ = writeln!(
            out,
            "  <url>\n    <loc>{}</loc>",
            escape(&format!("{origin}{}", page.path(lang)))
        );
        if let Some(date) = changed(page, data) {
            let _ = writeln!(out, "    <lastmod>{}</lastmod>", escape(&date));
        }
        out.push_str("  </url>\n");
    }
    out.push_str("</urlset>\n");
    out
}

/// The web app manifest in `lang`: the same `id` as before, so an
/// installed app stays the same app; it opens the messenger in its language
/// (owner, 02.12.2026), which asks a signed-out reader to sign in first.
#[must_use]
pub fn manifest(lang: Lang, assets: &Assets) -> String {
    serde_json::json!({
        "id": "/",
        "name": "Baylee Central",
        "short_name": "Baylee",
        "description": words::desc_home(lang),
        "lang": lang.tag(),
        "dir": "ltr",
        "start_url": Page::Account(Section::Chat).path(lang),
        "scope": "/",
        "display": "standalone",
        "background_color": "#0f1b2d",
        "theme_color": "#0f1b2d",
        "icons": [
            {"src": assets.url("img/icon-192.webp"), "sizes": "192x192", "type": "image/webp", "purpose": "any"},
            {"src": assets.url("img/icon-512.webp"), "sizes": "512x512", "type": "image/webp", "purpose": "any"},
            {"src": assets.url("img/icon-maskable-512.webp"), "sizes": "512x512", "type": "image/webp", "purpose": "maskable"}
        ]
    })
    .to_string()
}

/// `/funding.json`: the monthly goal and how much of it the donation
/// platforms say is covered, for a program that shows it (the game client)
/// without asking the platforms itself. Amounts are euro cents a month;
/// `covered` is absent while no platform said anything, and `counted`
/// names the platforms the figure adds up. Nothing here names a donor.
#[must_use]
pub fn funding(origin: &str, data: &Snapshot) -> String {
    let funding = data.funding.clone().unwrap_or_default();
    let platforms: Vec<_> = funding
        .platforms()
        .into_iter()
        .filter_map(|(key, _, monthly)| monthly.map(|monthly| (key, monthly)))
        .collect();
    let mut out = serde_json::json!({
        "version": 1,
        "currency": "EUR",
        "goal": Funding::GOAL,
        "counted": platforms.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
        "platforms": platforms
            .iter()
            .map(|(key, monthly)| serde_json::json!({
                "name": key,
                "month": monthly.month,
                "supporters": monthly.supporters,
            }))
            .collect::<Vec<_>>(),
        "page": format!("{origin}/{}", Page::Donate.slug()),
        "ways": GIVING
            .iter()
            .map(|(name, address)| serde_json::json!({ "name": name, "address": address }))
            .collect::<Vec<_>>(),
    });
    if let Some(map) = out.as_object_mut() {
        if let Some((month, supporters)) = funding.covered() {
            map.insert("covered".to_owned(), month.into());
            map.insert("percent".to_owned(), Funding::percent(month).into());
            map.insert("supporters".to_owned(), supporters.into());
        }
        if let Some(once) = funding.once {
            // the date is said only where it is one (`Once::day`): a
            // program reads this document, and gets no other text from it
            let mut given = serde_json::json!({ "total": once.total, "count": once.count });
            if let (Some(day), Some(given)) = (once.day(), given.as_object_mut()) {
                given.insert("since".to_owned(), day.into());
            }
            map.insert("once".to_owned(), given);
        }
    }
    let mut text = out.to_string();
    text.push('\n');
    text
}

/// `/.well-known/tdmrep.json` (W3C TDMRep): no mining right is reserved,
/// site-wide (`LICENSE.md` § 4).
pub const TDMREP: &str = "[{\"location\":\"/\",\"tdm-reservation\":0}]\n";

#[cfg(test)]
mod tests {
    use super::*;

    /// The one-time sum's date reaches the document only as a date.
    #[test]
    fn the_funding_document_says_a_date_or_none() {
        let with = |since: &str| {
            let data = Snapshot {
                funding: Some(Funding {
                    once: Some(central_web::data::Once {
                        total: 500,
                        count: 1,
                        since: since.to_owned(),
                    }),
                    ..Funding::default()
                }),
                ..Snapshot::default()
            };
            let json: serde_json::Value =
                serde_json::from_str(&funding("https://baylee.app", &data)).expect("JSON");
            json["once"].clone()
        };
        assert_eq!(
            with("2026-11-18"),
            serde_json::json!({ "total": 500, "count": 1, "since": "2026-11-18" })
        );
        for other in ["", "soon", "<script>", "2026-13-40", "2026-11-18T00:00:00Z"] {
            assert_eq!(
                with(other),
                serde_json::json!({ "total": 500, "count": 1 }),
                "{other:?}"
            );
        }
    }

    #[test]
    fn robots_and_sitemap() {
        let robots = robots("https://baylee.app");
        // one group for every crawler, language models' included
        assert!(robots.starts_with("User-agent: *\nDisallow: /*/account\n"));
        assert_eq!(robots.matches("User-agent:").count(), 1, "{robots}");
        // the Impressum's `noindex` is seen only where it may be fetched
        assert!(!robots.contains("impressum"), "{robots}");
        assert!(robots.ends_with("Sitemap: https://baylee.app/sitemap.xml\n"));
        let sitemap = sitemap("https://baylee.app", &Snapshot::default());
        assert!(sitemap.contains("<loc>https://baylee.app/de/download</loc>"));
        assert!(sitemap.contains("hreflang=\"x-default\" href=\"https://baylee.app/en/faq\""));
        // the start page's is the root that chooses the reader's language
        assert!(sitemap.contains("hreflang=\"x-default\" href=\"https://baylee.app/\""));
        assert!(!sitemap.contains("hreflang=\"x-default\" href=\"https://baylee.app/en/\""));
        assert!(
            !sitemap.contains("impressum"),
            "the Impressum is not indexed"
        );
        assert!(sitemap.contains("<lastmod>2026-11-10</lastmod>"));
    }
}
