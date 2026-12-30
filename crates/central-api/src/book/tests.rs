use super::*;
use crate::{decode, encode, wire::Request};

fn example(n: u8) -> DeckCover {
    DeckCover {
        id: format!("018d0100-0000-7000-8000-0000000000{n:02x}"),
        fingerprint: Some(format!("{n:064x}")),
        cover: Cover {
            name: "\"".repeat(128),
            format: "commander".into(),
            colours: 31,
            commanders: vec![
                "00000000-0000-4000-8000-000000000001".into(),
                "00000000-0000-4000-8000-000000000002".into(),
            ],
            printing: Some("00000000-0000-4000-8000-000000000003".into()),
            last_played: Some(2_932_896),
        },
    }
}

#[test]
fn the_largest_list_fits_the_browser_and_has_no_extension_fields() {
    let mut covers: Vec<_> = (1..=100).map(example).collect();
    assert!(valid_covers(&covers));
    let bytes = encode(&Request::PutDeckCovers {
        revision: u64::MAX,
        covers: covers.clone(),
    })
    .unwrap();
    assert!(bytes.len() <= 65536);
    assert!(decode::<Request>(&bytes).is_ok());
    covers.push(example(101));
    assert!(!valid_covers(&covers));
    let mut extra = serde_json::to_value(example(1)).unwrap();
    extra["cover"]["cards"] = serde_json::json!([]);
    assert!(serde_json::from_value::<DeckCover>(extra).is_err());
    assert!(decode::<Request>(br#"{"operation":"own_deck_covers","account":[]}"#).is_err());
}

#[test]
fn only_identified_unique_covers_with_a_table_title_and_bounded_prints() {
    let changes: [fn(&mut DeckCover); 13] = [
        |c| c.id.replace_range(14..15, "4"),
        |c| c.fingerprint = Some(String::new()),
        |c| c.fingerprint = Some("A".repeat(64)),
        |c| c.cover.name.push('x'),
        |c| c.cover.name = " x".into(),
        |c| c.cover.name = "a\u{202e}b".into(),
        |c| c.cover.name = "x\ny".into(),
        |c| c.cover.colours = 32,
        |c| c.fingerprint = Some("0".repeat(64)),
        |c| c.cover.commanders.push(c.cover.printing.clone().unwrap()),
        |c| c.cover.commanders[0] = c.cover.commanders[1].clone(),
        |c| c.cover.printing = Some("http://invalid".into()),
        |c| c.cover.last_played = Some(u32::MAX),
    ];
    for change in changes {
        let mut c = example(1);
        change(&mut c);
        assert!(!valid_covers(&[c]));
    }
    let mut other = example(2);
    other.id = example(1).id;
    assert!(!valid_covers(&[example(1), other]));
    let mut other = example(2);
    other.fingerprint = example(1).fingerprint;
    assert!(valid_covers(&[example(1), other]));
}

#[test]
fn any_format_can_have_commanders_but_only_ranked_formats_have_versions() {
    let mut entry = example(1);
    for key in [
        "standard",
        "commander",
        "highlander",
        "pioneer",
        "modern",
        "legacy",
        "pauper",
        "none",
        "x",
        "0123456789-abcdefghijklm",
    ] {
        entry.cover.format = key.into();
        entry.fingerprint = None;
        assert!(valid_covers(std::slice::from_ref(&entry)));
        entry.fingerprint = example(1).fingerprint;
        let ranked = key.parse::<Format>().is_ok();
        assert_eq!(valid_covers(std::slice::from_ref(&entry)), ranked);
        let published = PublishedCover {
            deck: Some([1; 32]),
            cover: entry.cover.clone(),
        };
        let player = PlayerDecks {
            display_name: "Synthetic".into(),
            tag: 7,
            covers: vec![published; 2],
        };
        assert_eq!(player.valid_for("Synthetic#0007"), ranked);
    }
    entry.fingerprint = None;
    for key in [
        "",
        "Standard",
        "foo_bar",
        "x\n",
        "á",
        "0123456789-abcdefghijklmn",
    ] {
        entry.cover.format = key.into();
        assert!(!valid_covers(std::slice::from_ref(&entry)));
    }
}

#[test]
fn a_table_and_nothing_more() {
    let mut ids = Vec::new();
    assert!(!valid_accounts(&ids));
    for n in 1..=8 {
        let mut id = [n; 16];
        id[6] = 0x70;
        id[8] = 0x80;
        ids.push(id);
        assert!(valid_accounts(&ids));
    }
    let mut ninth = ids[0];
    ninth[0] = 9;
    ids.push(ninth);
    assert!(!valid_accounts(&ids));
    ids.pop();
    ids[1] = ids[0];
    assert!(!valid_accounts(&ids));
}

#[test]
fn released_requests_round_trip_byte_for_byte() {
    for bytes in [
        r#"{"operation":"public_profile","handle":"Synthetic#0007"}"#,
        r#"{"operation":"player_awards","handle":"Synthetic#0007"}"#,
        r#"{"operation":"player_games","handle":"Synthetic#0007","after":null}"#,
        r#"{"operation":"gateway_revocations","after":3}"#,
        r#"{"operation":"account_export"}"#,
    ] {
        assert_eq!(
            encode(&decode::<Request>(bytes.as_bytes()).unwrap()).unwrap(),
            bytes.as_bytes()
        );
    }
}

fn format_record(format: Format) -> SeasonFormat {
    let player = Standing {
        format,
        track: Track::Player,
        deck: None,
        elo: 1800,
        placement_games: 10,
        rank: Rank {
            league: League::Gold,
            division: Some(1),
            champion_place: None,
        },
        games: 1000,
        wins: 700,
        losses: 200,
        draws: 100,
        career: crate::ranked::Record {
            games: 1000,
            wins: 700,
            losses: 200,
            draws: 100,
        },
    };
    let decks = (1..=10)
        .map(|n| {
            let mut cover = example(n).cover;
            cover.format = format.as_str().into();
            SeasonDeck {
                standing: Standing {
                    track: Track::Deck,
                    deck: Some([255 - n; 32]),
                    ..player.clone()
                },
                cover: Some(cover),
            }
        })
        .collect();
    SeasonFormat {
        place: Some(1),
        players: Some(10),
        best: Some(player.rank),
        player,
        decks,
    }
}

#[test]
fn full_season_history_is_bounded_and_wrong_records_are_rejected() {
    let handle = "Synthetic#0007";
    let mut history = PlayerSeasons {
        display_name: "Synthetic".into(),
        tag: 7,
        seasons: (1..=12_u8)
            .rev()
            .map(|n| {
                let mut id = [n; 16];
                id[6] = 0x70;
                id[8] = 0x80;
                PlayedSeason {
                    season: Season {
                        id,
                        name: "x".repeat(96),
                        starts: i64::from(n),
                        ends: None,
                    },
                    formats: Format::ALL.map(format_record).into(),
                }
            })
            .collect(),
    };
    assert!(history.valid_for(handle));
    assert!(!history.valid_for("Synthetic#0008"));
    history.seasons.push(history.seasons[11].clone());
    assert!(!history.valid_for(handle));
    history.seasons.pop();
    history.seasons.swap(0, 1);
    assert!(!history.valid_for(handle));
    history.seasons.swap(0, 1);
    let mut row = history.seasons.remove(0).formats.remove(0);
    row.decks.push(row.decks[0].clone());
    assert!(!row.valid());
    row.decks.pop();
    row.place = Some(11);
    assert!(!row.valid());
    row.place = Some(1);
    row.decks[0].standing.wins = u32::MAX;
    assert!(!row.valid());
}
