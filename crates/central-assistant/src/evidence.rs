//! Exact printing resolution and the image policy never come from the model.
use central_api::assistant::{Answer, Ask, ExplanationAsk, LogCard};
use serde_json::json;
use std::collections::BTreeSet;

/// A verified English Scryfall entry for one exact printing and finish.
pub struct Printing<'a> {
    /// English card name.
    pub name: &'a str,
    /// English rules, including all faces.
    pub oracle_text: &'a str,
    /// False for restricted and missing images.
    pub image: bool,
}

/// Fixed operator-owned snapshot. No lookups over the network.
pub trait Catalog: Send + Sync {
    /// False until a complete local snapshot has been validated.
    fn ready(&self) -> bool {
        true
    }
    /// Match oracle id, printing id and finish together.
    fn resolve(&self, card: &LogCard) -> Option<Printing<'_>>;
}

pub(crate) fn evidence(ask: &ExplanationAsk, catalog: &dyn Catalog) -> Option<String> {
    let links: Vec<_> = ask
        .references()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut cards = Vec::new();
    for (index, link) in links.iter().enumerate() {
        let card = catalog.resolve(link)?;
        cards.push(
            json!({"index":index+1,"ref":link,"name":card.name,"oracle_text":card.oracle_text}),
        );
    }
    let indices = |refs: &[LogCard]| {
        refs.iter()
            .filter_map(|c| links.binary_search(&c).ok().map(|n| n + 1))
            .collect::<Vec<_>>()
    };
    let events = ask
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            json!({
                "number":i+1,"turn":l.turn,"phase":l.phase,"text":l.text,"cards":indices(&l.cards)
            })
        })
        .collect::<Vec<_>>();
    let evidence = json!({
        "question": ask.prompt,
        "user_cards": indices(&ask.cards),
        "lines": events,
        "catalog": cards
    })
    .to_string();
    (evidence.len() <= 128 * 1024).then_some(evidence)
}

pub(crate) fn authorize(
    mut answer: Answer,
    ask: &Ask,
    catalog: Option<&dyn Catalog>,
) -> Option<Answer> {
    if let Answer::LogExplanation(plan) = &mut answer {
        let Ask::LogExplanation(input) = ask else {
            return None;
        };
        if !plan.art.is_empty() {
            return None;
        }
        let catalog = catalog?;
        for link in input.references().collect::<BTreeSet<_>>() {
            if catalog.resolve(link)?.image {
                plan.art.push(link.clone());
            }
        }
        answer.check(ask).ok()?;
    }
    Some(answer)
}
