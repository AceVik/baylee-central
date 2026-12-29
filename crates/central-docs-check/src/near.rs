//! The nearest thing that exists, for the message about one that does not.

/// How alike two names are, from 0 to 1: the share of letter pairs they have
/// in common, whatever the case. A slip of the pen, a missing half and words
/// in another order all stay close.
pub(crate) fn alike(one: &str, two: &str) -> f64 {
    let (mut one, mut two) = (pairs(one), pairs(two));
    if one.is_empty() || two.is_empty() {
        return 0.0;
    }
    one.sort_unstable();
    two.sort_unstable();
    let (mut a, mut b, mut shared) = (0, 0, 0_u32);
    while a < one.len() && b < two.len() {
        match one[a].cmp(&two[b]) {
            std::cmp::Ordering::Less => a += 1,
            std::cmp::Ordering::Greater => b += 1,
            std::cmp::Ordering::Equal => {
                shared += 1;
                a += 1;
                b += 1;
            }
        }
    }
    let all = u32::try_from(one.len() + two.len()).unwrap_or(u32::MAX);
    f64::from(2 * shared) / f64::from(all)
}

fn pairs(text: &str) -> Vec<(char, char)> {
    let letters: Vec<char> = text
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .flat_map(char::to_lowercase)
        .collect();
    letters
        .windows(2)
        .filter(|pair| *pair != [' ', ' '])
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

/// The most alike of `names`, where it reaches `least`; of equals the first.
pub(crate) fn nearest<'a, T>(
    wanted: &str,
    names: impl IntoIterator<Item = (&'a str, T)>,
    least: f64,
) -> Option<(&'a str, T)> {
    let mut best: Option<(f64, &str, T)> = None;
    for (name, with) in names {
        let score = alike(wanted, name);
        if score >= least && best.as_ref().is_none_or(|(most, _, _)| score > *most) {
            best = Some((score, name, with));
        }
    }
    best.map(|(_, name, with)| (name, with))
}

// docs-check: examples from here on
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slip_and_a_missing_half_stay_close() {
        let titles = [
            "Replays",
            "The lobby",
            "Signing in from the website",
            "Rooms",
        ];
        let near = |wanted: &str| {
            nearest(wanted, titles.map(|title| (title, ())), 0.45).map(|(title, ())| title)
        };
        assert_eq!(near("Repalys"), Some("Replays"));
        assert_eq!(
            near("Sign in from the website"),
            Some("Signing in from the website")
        );
        assert_eq!(near("lobby"), Some("The lobby"));
        assert_eq!(near("Damage"), None);
        assert_eq!(near(""), None);
    }
}
