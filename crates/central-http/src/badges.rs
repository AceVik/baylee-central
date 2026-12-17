//! A cached client must still be able to decode profiles with new awards.
use axum::http::HeaderMap;
use central_api::{
    profile::{BADGES_HEADER, BADGES_VERSION},
    social::SocialBadgeKind,
    wire::Response,
};

/// Presentation negotiation only, after normal account and visibility checks.
pub(super) fn compatible(headers: &HeaderMap, reply: &mut Response) {
    let badges = match reply {
        Response::OwnBadges { badges } => &mut badges.social_badges,
        Response::PublicProfile { profile } => &mut profile.badges.social_badges,
        _ => return,
    };
    let mut versions = headers.get_all(BADGES_HEADER).iter();
    if !matches!((versions.next(), versions.next()), (Some(v), None) if v == BADGES_VERSION) {
        badges.retain(|b| b.kind == SocialBadgeKind::Recruiter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use central_api::profile::{PublicBadges, PublicProfile};

    #[test]
    fn only_a_single_supported_version_adds_the_counter_to_either_profile() {
        let recruiter = SocialBadgeKind::Recruiter.progress(3);
        let hunter = SocialBadgeKind::BugHunter.progress(12);
        let badges = PublicBadges {
            social_badges: vec![recruiter.clone(), hunter.clone()],
            ..PublicBadges::default()
        };
        for (values, supported) in [
            (&[][..], false),
            (&["1"][..], false),
            (&["2", "2"][..], false),
            (&["2"][..], true),
        ] {
            let mut headers = HeaderMap::new();
            for value in values {
                headers.append(BADGES_HEADER, value.parse().unwrap());
            }
            let mut own = Response::OwnBadges {
                badges: Box::new(badges.clone()),
            };
            let mut public = Response::PublicProfile {
                profile: Box::new(PublicProfile {
                    display_name: "Synthetic".into(),
                    tag: 4096,
                    picture: None,
                    badges: badges.clone(),
                    ai: None,
                }),
            };
            compatible(&headers, &mut own);
            compatible(&headers, &mut public);
            let (Response::OwnBadges { badges: own }, Response::PublicProfile { profile }) =
                (own, public)
            else {
                unreachable!()
            };
            assert_eq!(profile.badges, *own);
            assert!(own.social_badges.contains(&recruiter));
            assert_eq!(own.social_badges.contains(&hunter), supported);
        }
    }
}
