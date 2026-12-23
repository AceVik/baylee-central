//! A rating typed by hand, and beside it where it would stand: its rank and
//! its place among the placed players of the format
//! (`AiAdmin::Standing`), asked for once the typing rests.

use std::time::Duration;

use central_api::admin::ai::league::MAX_LEAGUE_ELO;
use central_api::admin::ai::{AiAdmin, AiAdminAnswer, MAX_HAND_ELO, MIN_HAND_ELO, valid_hand_elo};
use central_api::ranked::Format;
use leptos::prelude::*;

use crate::islands::ui::badges::rank_title;
use crate::words::{self, Lang};

/// The range a number's field takes for a rating set by hand.
pub(super) const ELO: (u64, u64) = (
    MIN_HAND_ELO.unsigned_abs() as u64,
    MAX_HAND_ELO.unsigned_abs() as u64,
);

/// The same for an AI with a place in an upper league.
pub(super) const LEAGUE_ELO: (u64, u64) = (
    MIN_HAND_ELO.unsigned_abs() as u64,
    MAX_LEAGUE_ELO.unsigned_abs() as u64,
);

/// How long the typing rests before Central is asked.
const REST: Duration = Duration::from_millis(400);

/// The rating typed: `Ok(None)` for an empty field, `Err` for one outside
/// the bounds.
pub(super) fn typed(text: &str) -> Result<Option<i32>, ()> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<i32>() {
        Ok(elo) if valid_hand_elo(elo) => Ok(Some(elo)),
        _ => Err(()),
    }
}

/// The line under a rating's field: "Gold II, place 12 of 84". Empty while
/// nothing readable is typed; it keeps its room, so nothing moves.
pub(super) fn line(
    lang: Lang,
    id: String,
    of: impl Fn() -> (Format, String) + Send + Sync + 'static,
) -> impl IntoView {
    let said = RwSignal::new(None::<String>);
    let asked = StoredValue::new(0_u32);
    let wanted = Memo::new(move |_| {
        let (format, text) = of();
        typed(&text).ok().flatten().map(|elo| (format, elo))
    });
    // Effects run in the browser only.
    Effect::new(move |_| {
        let turn = asked.get_value().wrapping_add(1);
        asked.set_value(turn);
        let Some((format, elo)) = wanted.get() else {
            said.set(None);
            return;
        };
        // a hint alone: without a clock it just stays away
        let _ = set_timeout(
            move || {
                if asked.try_get_value() != Some(turn) {
                    return;
                }
                leptos::task::spawn_local(async move {
                    let answer = super::ask(AiAdmin::Standing { format, elo }).await;
                    if asked.try_get_value() != Some(turn) {
                        return;
                    }
                    said.set(match answer {
                        Ok(AiAdminAnswer::Standing {
                            rank,
                            place,
                            players,
                        }) => Some(words::ai_place(
                            lang,
                            &rank_title(lang, rank),
                            &words::number(lang, u64::from(place)),
                            &words::number(lang, u64::from(players.max(place))),
                        )),
                        // a hint alone: the form says what Central refuses
                        _ => None,
                    });
                });
            },
            REST,
        );
    });
    view! { <p class="hint ai-place" id=id aria-live="polite">{move || said.get()}</p> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rating_is_empty_or_within_the_bounds() {
        assert_eq!(typed(" "), Ok(None));
        assert_eq!(typed(" 1800 "), Ok(Some(1_800)));
        assert_eq!(typed("500"), Ok(Some(500)));
        for bad in ["499", "2701", "-1", "x", "1800.5", "99999999999"] {
            assert_eq!(typed(bad), Err(()), "{bad}");
        }
    }
}
