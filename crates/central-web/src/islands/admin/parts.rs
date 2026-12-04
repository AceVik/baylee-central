//! What the administration's pages are drawn from, apart from their forms:
//! a strip of figures (a glyph, what is counted, the value, a line under
//! it, and where one leads to work, the way there) and a card's heading
//! with its glyph. One look for every page, so that a figure reads the same
//! wherever it stands.

use leptos::prelude::*;

use crate::islands::chat::glyph::{self, Shape};

/// How a figure stands: calm, as it should be, or asking for attention.
/// The words say it too; the colour only repeats them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Nothing to say of it.
    Calm,
    /// As it should be.
    Good,
    /// It asks for a look.
    Warn,
}

impl Tone {
    /// The figure's class beside `admin-figure`.
    const fn class(self) -> &'static str {
        match self {
            Tone::Calm => "admin-figure",
            Tone::Good => "admin-figure admin-figure-good",
            Tone::Warn => "admin-figure admin-figure-warn",
        }
    }
}

/// One figure of a strip.
pub struct Figure {
    /// Its glyph.
    pub mark: &'static [Shape],
    /// What it counts or names.
    pub label: &'static str,
    /// The value: a number as the language writes it, or a word.
    pub value: String,
    /// The line under it; empty for none.
    pub sub: String,
    /// How it stands.
    pub tone: Tone,
    /// How much of a whole it is, as `(part, whole)`: drawn as a bar.
    pub share: Option<(u64, u64)>,
    /// Where the work behind it is: the link's words and its address.
    pub go: Option<(&'static str, String)>,
}

/// A figure as an item of [`figures`].
pub fn figure(figure: Figure) -> AnyView {
    let Figure {
        mark,
        label,
        value,
        sub,
        tone,
        share,
        go,
    } = figure;
    // the bar repeats the value, which the words above it say
    let bar = share.filter(|(_, whole)| *whole > 0).map(|(part, whole)| {
        view! {
            <progress class="admin-figure-bar" aria-hidden="true" max=whole.to_string() value=part.min(whole).to_string()></progress>
        }
    });
    let sub = (!sub.is_empty()).then(|| view! { <p class="admin-figure-sub">{sub}</p> });
    let go = go.map(|(words, href)| {
        view! {
            <a class="admin-figure-go" href=href><span>{words}</span>{glyph::glyph(glyph::FORWARD)}</a>
        }
    });
    view! {
        <li class=tone.class()>
            <span class="admin-figure-mark">{glyph::glyph(mark)}</span>
            <div class="admin-figure-text">
                <p class="admin-figure-label">{label}</p>
                <p class="admin-figure-value">{value}</p>
                {bar}
                {sub}
            </div>
            {go}
        </li>
    }
    .into_any()
}

/// A strip of figures, named `label` for assistive technology.
pub fn figures(label: &'static str, items: impl IntoView) -> AnyView {
    view! { <ul class="admin-figures" aria-label=label>{items}</ul> }.into_any()
}

/// Figures that lead to work, two abreast: each has room for its way there.
pub fn tiles(label: &'static str, items: impl IntoView) -> AnyView {
    view! { <ul class="admin-figures admin-tiles" aria-label=label>{items}</ul> }.into_any()
}

/// A card's heading: its glyph and its title, with the id the card is
/// labelled by. The focus can be put on it (after a form of its card was
/// sent), and the keyboard does not stop there.
pub fn head(mark: &'static [Shape], id: &'static str, title: &'static str) -> AnyView {
    view! {
        <h2 class="admin-head" id=id tabindex="-1">
            <span class="admin-head-mark">{glyph::glyph(mark)}</span>
            <span>{title}</span>
        </h2>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every tone has its own class, and all of them are a figure's.
    #[test]
    fn a_tone_is_a_figure_s_class() {
        let all = [Tone::Calm, Tone::Good, Tone::Warn].map(Tone::class);
        assert!(all.iter().all(|class| class.starts_with("admin-figure")));
        assert!(all[0] != all[1] && all[1] != all[2] && all[0] != all[2]);
    }
}
