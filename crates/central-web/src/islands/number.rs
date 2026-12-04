//! A number's field that offers the values worth choosing: the number is
//! typed freely, and a list under the field offers the powers of two in its
//! range and the range's ends, as an autocomplete does. Opened to choose
//! from (a click, the button at the field's end, an arrow key) the list
//! shows every value; typing narrows it to the values that begin as typed.
//! The arrow keys walk it and Enter takes the one marked; a click takes one
//! at once. Nothing is chosen for the person: what stands in the field is
//! what is saved, and a number out of the range is marked where it stands
//! (the form that holds the field refuses it by its own check). The range
//! stands at the end of the label's line, and what the number counts is
//! behind the question mark in the field (`field::help`).
//!
//! The list is the site's autocomplete (`.ac-wrap`, `.ac-popover`,
//! `.ac-item` in `app.css`), a combobox by ARIA's pattern: the field keeps
//! the focus and names the marked option (`aria-activedescendant`).

use std::borrow::Cow;

use leptos::prelude::*;

use super::chat::glyph::{self, Shape};
use super::{field, focus};
use crate::words::{self, Lang};

/// What a number's field is, apart from what it holds.
#[derive(Clone)]
pub struct Number {
    /// The input's id; its range's is `<id>-range`, its hint's `<id>-hint`,
    /// its list's `<id>-list`. A page with one form for each of its rows
    /// makes it from the row's id.
    pub id: Cow<'static, str>,
    /// The label's words.
    pub label: &'static str,
    /// What the number counts, behind the question mark at the field's end.
    pub hint: Option<&'static str>,
    /// The glyph inside the field's start.
    pub mark: &'static [Shape],
    /// The smallest number it takes.
    pub min: u64,
    /// The largest number it takes.
    pub max: u64,
}

/// The most digits a field takes: a number of any range here has fewer.
const DIGITS: usize = 10;

/// The values the list offers for `min..=max`, smallest first: the range's
/// ends and every power of two between them.
#[must_use]
pub fn choices(min: u64, max: u64) -> Vec<u64> {
    let mut all = vec![min];
    let mut power = 1_u64;
    while power < max {
        if power > min {
            all.push(power);
        }
        let Some(next) = power.checked_mul(2) else {
            break;
        };
        power = next;
    }
    if max > min {
        all.push(max);
    }
    all
}

/// Which of `all` the list shows for what is `typed`: every value while
/// nothing is typed or one of them stands there whole (so the list can be
/// walked from it), else the values whose digits begin as typed.
#[must_use]
pub fn offered(all: &[u64], typed: &str) -> Vec<u64> {
    let typed = typed.trim();
    if typed.is_empty() || typed.parse().is_ok_and(|n: u64| all.contains(&n)) {
        return all.to_vec();
    }
    all.iter()
        .copied()
        .filter(|value| value.to_string().starts_with(typed))
        .collect()
}

/// Whether `typed` is a number within `min..=max`.
#[must_use]
pub fn within(typed: &str, min: u64, max: u64) -> bool {
    typed
        .trim()
        .parse()
        .is_ok_and(|n: u64| (min..=max).contains(&n))
}

/// What is typed as the field keeps it: its digits, at most [`DIGITS`].
#[must_use]
pub fn digits(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_digit)
        .take(DIGITS)
        .collect()
}

/// The exponent of `n` where it is a power of two, written as `2¹²`: every
/// row between a list's ends then says one, `1` and `2` as well (`2⁰`,
/// `2¹`), so no row stands empty beside its neighbours.
#[must_use]
pub fn power(n: u64) -> Option<String> {
    const SUPER: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    if !n.is_power_of_two() {
        return None;
    }
    let exponent = n.trailing_zeros().to_string();
    let raised: String = exponent
        .bytes()
        .map(|digit| SUPER[usize::from(digit - b'0')])
        .collect();
    Some(format!("2{raised}"))
}

/// The option after (`down`) or before the marked one in a list of `len`,
/// around its ends; from none marked, the one that stands in the field
/// (`current`), else the first or the last.
#[must_use]
pub fn walk(
    marked: Option<usize>,
    current: Option<usize>,
    len: usize,
    down: bool,
) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (marked, current) {
        (Some(at), _) if down => (at + 1) % len,
        (Some(at), _) => (at + len - 1) % len,
        (None, Some(at)) => at.min(len - 1),
        (None, None) if down => 0,
        (None, None) => len - 1,
    })
}

/// Where the arrow keys start in `shown` for the number that stands in the
/// field: at that number where the list has it, else at its neighbour in the
/// key's direction (the next larger going down, the next smaller going up).
#[must_use]
pub fn near(shown: &[u64], standing: Option<u64>, down: bool) -> Option<usize> {
    let standing = standing?;
    if let Some(at) = shown.iter().position(|value| *value == standing) {
        return Some(at);
    }
    if down {
        shown.iter().position(|value| *value > standing)
    } else {
        shown.iter().rposition(|value| *value < standing)
    }
}

/// What an option says beside its number: that it is the range's end, or
/// which power of two it is.
fn note(lang: Lang, value: u64, min: u64, max: u64) -> Option<String> {
    if value == min {
        Some(words::number_min(lang).to_owned())
    } else if value == max {
        Some(words::number_max(lang).to_owned())
    } else {
        power(value)
    }
}

/// Brings the option `id` into its list's view, without moving the page.
#[cfg(target_arch = "wasm32")]
pub fn reveal(list: String, option: String) {
    use leptos::wasm_bindgen::JsCast;
    use leptos::wasm_bindgen::closure::Closure;
    use leptos::web_sys::HtmlElement;
    let callback = Closure::once_into_js(move || {
        let found = |id: &str| {
            document()
                .get_element_by_id(id)
                .and_then(|element| element.dyn_into::<HtmlElement>().ok())
        };
        let (Some(list), Some(option)) = (found(&list), found(&option)) else {
            return;
        };
        let top = option.offset_top();
        let bottom = top + option.offset_height();
        if top < list.scroll_top() {
            list.set_scroll_top(top);
        } else if bottom > list.scroll_top() + list.client_height() {
            list.set_scroll_top(bottom - list.client_height());
        }
    });
    let _ = window().request_animation_frame(callback.unchecked_ref());
}

/// Brings the option `id` into its list's view; the server draws no list.
#[cfg(not(target_arch = "wasm32"))]
pub fn reveal(_list: String, _option: String) {}

/// One field as it runs: what it is, what it holds, and its list. All of
/// it is `Copy`.
#[derive(Clone, Copy)]
struct Combo {
    lang: Lang,
    /// The input's id.
    id: StoredValue<String>,
    label: &'static str,
    hint: Option<&'static str>,
    mark: &'static [Shape],
    min: u64,
    max: u64,
    value: Signal<String>,
    set: Callback<String>,
    /// Every value the list can offer.
    all: StoredValue<Vec<u64>>,
    open: RwSignal<bool>,
    /// The option the arrow keys marked, by its place in what is shown.
    marked: RwSignal<Option<usize>>,
    /// Whether the list is narrowed to what was typed: while typing, not
    /// when it was opened to choose from.
    narrow: RwSignal<bool>,
}

impl Combo {
    fn id(self) -> String {
        self.id.get_value()
    }

    fn list_id(self) -> String {
        self.id.with_value(|id| format!("{id}-list"))
    }

    fn option_id(self, at: usize) -> String {
        self.id.with_value(|id| format!("{id}-option-{at}"))
    }

    /// What the list shows: every value, or while typing those that begin
    /// as typed.
    fn shown(self) -> Vec<u64> {
        let typed = self.value.get();
        let narrow = self.narrow.get();
        self.all.with_value(|all| {
            if narrow {
                offered(all, &typed)
            } else {
                all.clone()
            }
        })
    }

    /// As [`Combo::shown`], for a handler: nothing is drawn from it.
    fn shown_now(self) -> Vec<u64> {
        let typed = self.value.get_untracked();
        let narrow = self.narrow.get_untracked();
        self.all.with_value(|all| {
            if narrow {
                offered(all, &typed)
            } else {
                all.clone()
            }
        })
    }

    /// The number that stands in the field, where it is one.
    fn standing(self) -> Option<u64> {
        self.value.get_untracked().trim().parse().ok()
    }

    /// The option that stands in the field, where `shown` has it.
    fn current(self, shown: &[u64]) -> Option<usize> {
        self.standing()
            .and_then(|n| shown.iter().position(|value| *value == n))
    }

    fn close(self) {
        self.open.set(false);
        self.marked.set(None);
    }

    /// Takes `picked` into the field and closes the list.
    fn take(self, picked: u64) {
        self.set.run(picked.to_string());
        self.close();
    }

    /// Opens the whole list to choose from, at the value that stands in the
    /// field or the one after it.
    fn unfold(self) {
        self.narrow.set(false);
        self.marked.set(None);
        self.open.set(true);
        let shown = self.shown_now();
        if let Some(at) = near(&shown, self.standing(), true) {
            reveal(self.list_id(), self.option_id(at));
        }
    }

    /// The arrow keys walk the list, Enter takes the option they marked
    /// (and only then keeps the form from being sent), Escape closes it.
    fn keydown(self, event: &leptos::ev::KeyboardEvent) {
        let key = event.key();
        let open = self.open.get_untracked();
        match key.as_str() {
            "ArrowDown" | "ArrowUp" => {
                let down = key == "ArrowDown";
                if !open {
                    // opened to choose from: the whole list
                    self.narrow.set(false);
                }
                let shown = self.shown_now();
                if shown.is_empty() {
                    return;
                }
                event.prevent_default();
                let from = self.marked.get_untracked().filter(|_| open);
                let start = near(&shown, self.standing(), down);
                let next = walk(from, start, shown.len(), down);
                self.open.set(true);
                self.marked.set(next);
                if let Some(at) = next {
                    reveal(self.list_id(), self.option_id(at));
                }
            }
            "Enter" if open => {
                let picked = self
                    .marked
                    .get_untracked()
                    .and_then(|at| self.shown_now().get(at).copied());
                if let Some(picked) = picked {
                    event.prevent_default();
                    self.take(picked);
                }
            }
            "Escape" if open => {
                event.prevent_default();
                event.stop_propagation();
                self.close();
            }
            _ => {}
        }
    }

    /// What was typed: its digits stay, and the list narrows to them.
    fn typed(self, event: &leptos::ev::Event) {
        self.set.run(digits(&event_target_value(event)));
        self.marked.set(None);
        self.narrow.set(true);
        self.open.set(!self.shown_now().is_empty());
    }

    /// The list under the field, while it is open and has something to offer.
    fn popover(self) -> impl IntoView {
        let Combo {
            label, min, max, ..
        } = self;
        move || {
            if !self.open.get() {
                return None;
            }
            let shown = self.shown();
            if shown.is_empty() {
                return None;
            }
            let standing = self.current(&shown);
            let marked = self.marked.get();
            let options = shown
                .into_iter()
                .enumerate()
                .map(|(at, offered)| {
                    let note = note(self.lang, offered, min, max).map(|note| view! { <small>{note}</small> });
                    let here = (standing == Some(at)).then(|| glyph::glyph(glyph::CHECK));
                    view! {
                        <li role="presentation">
                            <button type="button" class="ac-item num-option" role="option" tabindex="-1" id=self.option_id(at)
                                aria-selected=(marked == Some(at)).to_string()
                                on:mousedown=|event: leptos::ev::MouseEvent| event.prevent_default()
                                on:click=move |_| self.take(offered)>
                                <span class="ac-item-label">{words::number(self.lang, offered)}</span>
                                {note}
                                {here}
                            </button>
                        </li>
                    }
                })
                .collect_view();
            Some(view! {
                <div id=self.list_id() class="ac-popover num-popover" role="listbox" aria-label=label>
                    <ul class="ac-list" role="presentation">{options}</ul>
                </div>
            })
        }
    }
}

/// A number's field of a form: its label with the range, its glyph, its
/// input bound both ways, the hint behind its question mark and the list of
/// values to choose from.
pub fn field(
    lang: Lang,
    what: Number,
    value: impl Fn() -> String + Send + Sync + 'static,
    set: impl Fn(String) + Send + Sync + 'static,
) -> AnyView {
    // one field's code for every field: what differs between two of them
    // is held, not typed
    let Number {
        id,
        label,
        hint,
        mark,
        min,
        max,
    } = what;
    draw(Combo {
        lang,
        id: StoredValue::new(id.into_owned()),
        label,
        hint,
        mark,
        min,
        max,
        value: Signal::derive(value),
        set: Callback::new(set),
        all: StoredValue::new(choices(min, max)),
        open: RwSignal::new(false),
        marked: RwSignal::new(None),
        narrow: RwSignal::new(false),
    })
}

/// The field of [`field`], drawn.
fn draw(c: Combo) -> AnyView {
    let Combo {
        lang,
        label,
        hint,
        mark,
        min,
        max,
        ..
    } = c;
    let id = c.id();
    let range_id = format!("{id}-range");
    let hint_id = format!("{id}-hint");
    // the field is described by its range and, where it has one, its hint
    let described = if hint.is_some() {
        format!("{range_id} {hint_id}")
    } else {
        range_id.clone()
    };
    let expanded = move || (c.open.get() && !c.shown().is_empty()).to_string();
    let wrong = move || {
        let typed = c.value.get();
        (!typed.trim().is_empty() && !within(&typed, min, max)).then_some("true")
    };
    let marked = move || {
        c.marked
            .get()
            .filter(|_| c.open.get())
            .map(|at| c.option_id(at))
    };
    let range = format!(
        "{} – {}",
        words::number(lang, min),
        words::number(lang, max)
    );
    let hint = hint.map(|hint| field::help(lang, hint_id, label, hint));
    view! {
        <div class="field num-field">
            <div class="field-label">
                <label for=id.clone()>{label}</label>
                <span class="num-range" id=range_id>{range}</span>
            </div>
            <div class="ac-wrap">
                <div class="inset">
                    {field::mark(mark)}
                    <input id=id type="text" inputmode="numeric" role="combobox" autocomplete="off" spellcheck="false"
                        maxlength=DIGITS.to_string() aria-autocomplete="list" aria-controls=c.list_id()
                        aria-expanded=expanded aria-describedby=described aria-invalid=wrong
                        aria-activedescendant=marked
                        prop:value=move || c.value.get()
                        on:input=move |event| c.typed(&event)
                        on:keydown=move |event| c.keydown(&event)
                        on:click=move |_| if !c.open.get_untracked() { c.unfold(); }
                        on:blur=move |_| c.close() />
                    <button type="button" class="inset-end num-toggle" tabindex="-1"
                        title=words::number_choose(lang) aria-label=words::number_choose(lang)
                        on:mousedown=|event: leptos::ev::MouseEvent| event.prevent_default()
                        on:click=move |_| {
                            // the field takes the focus: the keys walk the list, and leaving it closes it
                            focus::after_render(format!("#{}", c.id()));
                            if c.open.get_untracked() { c.close(); } else { c.unfold(); }
                        }>
                        {glyph::glyph(glyph::CHEVRON_DOWN)}
                    </button>
                    {hint}
                </div>
                {c.popover()}
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list offers the range's ends and the powers of two between them.
    #[test]
    fn the_choices_are_the_ends_and_the_powers_of_two_between() {
        assert_eq!(choices(5, 120), [5, 8, 16, 32, 64, 120]);
        assert_eq!(choices(256, 4096), [256, 512, 1024, 2048, 4096]);
        assert_eq!(choices(0, 8), [0, 1, 2, 4, 8]);
        assert_eq!(choices(1, 1), [1]);
        assert_eq!(choices(3, 3), [3]);
        assert_eq!(choices(30, 600), [30, 32, 64, 128, 256, 512, 600]);
        // the widest range ends, and no power is offered twice
        let wide = choices(0, u64::MAX);
        assert_eq!(wide.len(), 66);
        assert!(wide.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// Typing narrows the list to what begins as typed; a value of the list
    /// standing whole, or nothing, shows all of it.
    #[test]
    fn typing_narrows_the_list_as_an_autocomplete_does() {
        let all = choices(256, 131_072);
        assert_eq!(offered(&all, ""), all);
        assert_eq!(offered(&all, " 2048 "), all);
        assert_eq!(offered(&all, "1"), [1024, 16_384, 131_072]);
        assert_eq!(offered(&all, "81"), [8192]);
        assert_eq!(offered(&all, "300"), [] as [u64; 0]);
        assert_eq!(offered(&all, "x"), [] as [u64; 0]);
        // a number of the range that is not offered narrows as any text does
        assert_eq!(offered(&all, "20"), [2048]);
    }

    #[test]
    fn a_number_is_held_to_its_range_and_to_digits() {
        assert!(within("256", 256, 131_072));
        assert!(within(" 131072 ", 256, 131_072));
        for bad in [
            "",
            "255",
            "131073",
            "-1",
            "1e3",
            "12a",
            "99999999999999999999999",
        ] {
            assert!(!within(bad, 256, 131_072), "{bad}");
        }
        assert_eq!(digits("1.024 s"), "1024");
        assert_eq!(digits("-5"), "5");
        assert_eq!(digits("123456789012345"), "1234567890");
    }

    #[test]
    fn a_power_of_two_says_its_exponent() {
        assert_eq!(power(1).as_deref(), Some("2⁰"));
        assert_eq!(power(2).as_deref(), Some("2¹"));
        assert_eq!(power(4).as_deref(), Some("2²"));
        assert_eq!(power(1024).as_deref(), Some("2¹⁰"));
        assert_eq!(power(1_048_576).as_deref(), Some("2²⁰"));
        for plain in [0, 3, 600, 1000] {
            assert_eq!(power(plain), None, "{plain}");
        }
    }

    /// The arrow keys walk the list around its ends, starting at the value
    /// that stands in the field.
    #[test]
    fn the_arrows_walk_the_list_from_what_stands_in_the_field() {
        assert_eq!(walk(None, None, 0, true), None);
        assert_eq!(walk(None, Some(3), 5, true), Some(3));
        assert_eq!(walk(None, Some(3), 5, false), Some(3));
        assert_eq!(walk(None, None, 5, true), Some(0));
        assert_eq!(walk(None, None, 5, false), Some(4));
        assert_eq!(walk(Some(3), Some(3), 5, true), Some(4));
        assert_eq!(walk(Some(4), None, 5, true), Some(0));
        assert_eq!(walk(Some(0), None, 5, false), Some(4));
        assert_eq!(walk(Some(2), None, 5, false), Some(1));
    }

    /// The arrows start at the number in the field, or beside it where the
    /// list does not have it.
    #[test]
    fn the_arrows_start_beside_a_number_the_list_does_not_have() {
        let all = choices(0, 1_048_576);
        assert_eq!(near(&all, None, true), None);
        assert_eq!(
            near(&all, Some(2048), true),
            all.iter().position(|v| *v == 2048)
        );
        assert_eq!(
            near(&all, Some(2048), false),
            all.iter().position(|v| *v == 2048)
        );
        // 2000 stands between 1024 and 2048
        assert_eq!(
            near(&all, Some(2000), true),
            all.iter().position(|v| *v == 2048)
        );
        assert_eq!(
            near(&all, Some(2000), false),
            all.iter().position(|v| *v == 1024)
        );
        // past the ends there is no neighbour that way: the walk starts at an end
        assert_eq!(near(&all, Some(9_999_999), true), None);
        assert_eq!(near(&[5, 8, 16], Some(3), false), None);
        assert_eq!(near(&[5, 8, 16], Some(3), true), Some(0));
    }

    /// The ends say what they are in every language; between them a power
    /// of two says its exponent, any other number nothing.
    #[test]
    fn an_option_says_what_it_is() {
        for lang in Lang::ALL {
            assert_eq!(
                note(lang, 256, 256, 4096).as_deref(),
                Some(words::number_min(lang))
            );
            assert_eq!(
                note(lang, 4096, 256, 4096).as_deref(),
                Some(words::number_max(lang))
            );
            assert_ne!(words::number_min(lang), words::number_max(lang));
            assert_eq!(note(lang, 1024, 256, 4096).as_deref(), Some("2¹⁰"));
        }
        assert_eq!(note(Lang::En, 32, 30, 600).as_deref(), Some("2⁵"));
    }
}
