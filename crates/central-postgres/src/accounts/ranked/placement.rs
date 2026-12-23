//! A deck's placement progress as every query reads it.

/// The progress of the row `rating` of `ranked_deck_ratings`: its games without
/// those that counted nothing, and what its placement family passed on. Not
/// capped; the badge trigger of migration 000079 reads the same.
pub(super) fn progress(rating: &str) -> String {
    format!(
        "(LEAST(10,{rating}.games-COALESCE((SELECT u.games FROM central_identity.ranked_deck_uncounted u
             WHERE (u.season_id,u.format,u.account_id,u.version)
                 =({rating}.season_id,{rating}.format,{rating}.account_id,{rating}.version)),0))
             +{rating}.placement_credit)"
    )
}
