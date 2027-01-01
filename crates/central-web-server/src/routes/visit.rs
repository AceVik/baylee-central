//! Carry a first visit in same-site links only. Never copy a raw URL or a query.
use super::{HeaderMap, Lang, Page, Uri, header_text};
use central_api::about::{campaign, host};

pub(super) struct First {
    from: Option<String>,
    via: Option<String>,
}

pub(super) fn first(uri: &Uri, headers: &HeaderMap, origin: &str) -> Option<First> {
    let field = |key| uri.query()?.split('&').find_map(|s| s.strip_prefix(key));
    let from = field("from=").filter(|s| campaign(s)).map(str::to_owned);
    let own = origin.parse::<Uri>().ok()?;
    let via = field("via=")
        .filter(|s| host(s))
        .map(str::to_owned)
        .or_else(|| {
            let referring = header_text(headers, "referer")?.parse::<Uri>().ok()?;
            if !matches!(referring.scheme_str(), Some("https" | "http")) {
                return None;
            }
            let name = referring.host()?.to_ascii_lowercase();
            (host(&name) && own.host() != Some(&name)).then_some(name)
        });
    (via.is_some() || from.is_some()).then_some(First { from, via })
}

impl First {
    pub(super) fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(from) = &self.from {
            parts.push(format!("from={from}"));
        }
        if let Some(via) = &self.via {
            parts.push(format!("via={via}"));
        }
        parts.join("&")
    }

    pub(super) fn links(&self, source: &str) -> String {
        let query = self.query().replace('&', "&amp;");
        let mut anchors = source.split("<a ");
        let mut out = anchors.next().unwrap_or_default().replacen(
            "<html ",
            &format!(
                "<html data-from=\"{}\" data-via=\"{}\" ",
                self.from.as_deref().unwrap_or_default(),
                self.via.as_deref().unwrap_or_default()
            ),
            1,
        );
        for anchor in anchors {
            out.push_str("<a ");
            let Some((tag, _)) = anchor.split_once('>') else {
                out.push_str(anchor);
                continue;
            };
            if let Some((before, rest)) = tag.split_once("href=\"/")
                && let Some((path, _)) = rest.split_once('"')
                && let Some((lang, slug)) = path.split_once('/')
                && Lang::from_code(lang).is_some()
                && let Some(page) = Page::from_slug(slug)
                && (page.indexed() || matches!(page, Page::SignIn | Page::Register))
            {
                let end = before.len() + "href=\"/".len() + path.len();
                out.push_str(&anchor[..end]);
                out.push('?');
                out.push_str(&query);
                out.push_str(&anchor[end..]);
            } else {
                out.push_str(anchor);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_host_and_campaign_follow_public_links() {
        let mut h = HeaderMap::new();
        h.insert(
            "referer",
            "https://example.test/hidden?name=private".parse().unwrap(),
        );
        let v = first(
            &"/en/?from=card-1&hidden=two".parse().unwrap(),
            &h,
            "https://site.test",
        )
        .unwrap();
        assert_eq!(v.query(), "from=card-1&via=example.test");
        let body=v.links(r#"<html lang="en"><a href="/en/register">go</a><a href="/en/authorize">a</a><a href="//other.test">b</a>"#);
        assert!(body.contains("/en/register?from=card-1&amp;via=example.test"));
        assert!(
            !body.contains("hidden")
                && !body.contains("private")
                && !body.contains("authorize?")
                && !body.contains("other.test?")
        );
        h.insert("referer", "https://127.0.0.1/x".parse().unwrap());
        assert!(
            first(
                &"/?from=ABC&via=invalid".parse().unwrap(),
                &h,
                "https://site.test"
            )
            .is_none()
        );
    }
}
