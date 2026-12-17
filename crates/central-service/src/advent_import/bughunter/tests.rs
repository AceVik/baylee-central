use super::{MAX_SETTINGS, documents, movie};
use serde_json::json;

const ID: &str = "0192d0c5-7b50-7a1f-8c2d-3e4f5a6b7c01";
const SETTINGS: &str = r#"{"database":{"loopback_fixture":{"port":5432,
    "name":"central","user":"synthetic","password":"fixture"}}}"#;

#[test]
#[ignore = "requires a private approved pack and the separately built picture worker"]
fn operator_approved_catalog() {
    let root = std::env::var_os("BAYLEE_E2E_COSMETICS")
        .map(std::path::PathBuf::from)
        .filter(|root| root.is_absolute())
        .expect("BAYLEE_E2E_COSMETICS must be an absolute private pack directory");
    let (sleeve, playmat) = super::catalog(&root).expect("catalog or worker validation failed");
    assert_eq!(sleeve.avif.dimensions, [750, 1050]);
    assert_eq!(playmat.avif.dimensions, [1800, 720]);
    assert!(sleeve.avif.mat_framing.is_none());
    assert!(sleeve.avif.bytes != playmat.avif.bytes);
    if let Some(baseline) = std::env::var_os("BAYLEE_E2E_COSMETICS_BASELINE") {
        let (old_sleeve, old_mat) = super::catalog(std::path::Path::new(&baseline)).unwrap();
        for (old, dual) in [(&old_sleeve, &sleeve), (&old_mat, &playmat)] {
            assert!(old.hevc.is_none() && dual.hevc.is_some());
            assert!(old.avif.bytes == dual.avif.bytes);
        }
    }
    for item in [sleeve, playmat] {
        let art = movie::split(&item.avif.bytes).unwrap();
        assert!(art.hevc.is_none());
        if let Some(webp) = item.hevc {
            let chunk = &webp[art.still.len()..];
            let len = usize::try_from(u32::from_le_bytes(chunk[4..8].try_into().unwrap())).unwrap();
            let alternate = &chunk[8..8 + len];
            assert!(webp == wrap(&art.still, *b"BHVC", alternate));
            reject_bad_alternates(alternate, art.avif, item.avif.dimensions);
        }
    }
}

// Keep both private files out of the source tree. Try a damaged alternate
// alongside a known valid AVIF, without ever printing the bytes.
fn reject_bad_alternates(file: &[u8], avif: &[u8], size: [u32; 2]) {
    let mut broken = file.to_vec();
    for (name, field) in [
        (b"vide", 0),
        (b"hvc1", 28),
        (b"hvcC", 21),
        (b"nclx", 10),
        (b"url ", 7),
        (b"ctts", 4),
        (b"elst", 8),
        (b"stss", 15),
        (b"stco", 15),
        (b"stsz", 15),
        (b"mdat", 8),
    ] {
        let start = file.windows(4).position(|code| code == name).unwrap();
        broken[start + field] ^= 0x40;
        let item = movie::Artwork {
            still: Vec::new(),
            avif,
            hevc: Some(&broken),
        };
        assert!(!item.valid(size), "unexpected acceptance at {start}");
        broken[start + field] ^= 0x40;
    }
}

#[test]
fn operator_can_send_reviewed_totals_or_only_the_private_pack() {
    let rows = json!({"year": 2026, "totals": [{"account_id": ID, "count": 10}]});
    let input = format!("{SETTINGS}\n{rows}");
    let (operator, rows) = documents(input.as_bytes()).unwrap();
    assert!(operator.pack_root.is_none());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].count, 10);
    assert_eq!(&rows[0].account_id[..4], &[0x01, 0x92, 0xd0, 0xc5]);
    let mut operator = serde_json::from_str::<serde_json::Value>(SETTINGS).unwrap();
    operator["pack_root"] = json!("/operator-pack");
    let input = format!("{operator}\n{}", json!({"year":2026, "totals":[]}));
    let (operator, rows) = documents(input.as_bytes()).unwrap();
    assert!(operator.pack_root.is_some());
    assert!(rows.is_empty());
}

#[test]
fn no_partial_duplicate_ambiguous_or_unreviewed_inputs() {
    let row = json!({"account_id": ID, "count": 1});
    for rows in [
        json!([]),
        json!([row, row]),
        json!([row, {"account_id": ID, "count": 2}]),
        json!([{"account_id": ID, "count": 0}]),
        json!([{"account_id": ID, "count": -1}]),
        json!([{"account_id": ID, "count": 4_294_967_296_u64}]),
        json!([{"account_id": ID, "count": 1, "reporter": "untrusted"}]),
        json!([{"account_id": ID.to_uppercase(), "count": 1}]),
        json!([{"account_id": ID.replace('-', ""), "count": 1}]),
        json!([{"account_id": ID.replace("-7a1f", "-4a1f"), "count": 1}]),
        json!([{"account_id": ID.replace("-8c2d", "-fc2d"), "count": 1}]),
        json!([[ID, 1]]),
    ] {
        let input = format!("{SETTINGS}{}", json!({"year":2026, "totals":rows}));
        assert!(documents(input.as_bytes()).is_err());
    }
    let batch = json!({"year": 2026, "totals": [row]}).to_string();
    for bad in [
        format!("{batch}{batch}"),
        batch.replace("2026", "2027"),
        batch.replace("2026", "2026,\"apply\":true"),
        batch.replace("2026", "2026,\"year\":2026"),
        batch[..batch.len() - 1].to_owned(),
    ] {
        assert!(documents(format!("{SETTINGS}{bad}").as_bytes()).is_err());
    }
    assert!(
        documents(format!("{}{SETTINGS}{batch}", " ".repeat(MAX_SETTINGS)).as_bytes()).is_err()
    );
}

fn wrap(still: &[u8], code: [u8; 4], movie: &[u8]) -> Vec<u8> {
    let mut bytes = still.to_vec();
    bytes.extend_from_slice(&code);
    bytes.extend_from_slice(&u32::try_from(movie.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(movie);
    if movie.len() % 2 == 1 {
        bytes.push(0);
    }
    let len = u32::try_from(bytes.len() - 8).unwrap();
    bytes[4..8].copy_from_slice(&len.to_le_bytes());
    bytes
}

#[test]
fn only_the_ordered_motion_chunks_can_follow_the_worker_input() {
    let still = include_bytes!("../../../../central-picture-codec/tests/fixtures/lossy.webp");
    for film in [b"odd".as_slice(), b"even"] {
        let bytes = wrap(still, *b"BAV1", film);
        let original = movie::split(&bytes).unwrap();
        assert_eq!(original.still, still.as_slice());
        assert_eq!(original.avif, film);
        assert_eq!(original.hevc, None);
        assert!(!original.valid([750, 1050]));
        assert_eq!(original.carriers(), Some((bytes.clone(), None)));
        assert!(movie::split(&wrap(&bytes, *b"BAV1", film)).is_none());
        assert!(movie::split(&wrap(&bytes, *b"EXIF", film)).is_none());
        assert!(movie::split(&wrap(still, *b"BHVC", film)).is_none());
        assert!(movie::split(&wrap(&bytes, *b"BHVC", b"")).is_none());
        let both = wrap(&bytes, *b"BHVC", film);
        let art = movie::split(&both).unwrap();
        assert_eq!(art.still, still.as_slice());
        assert_eq!(art.avif, film);
        assert_eq!(art.hevc, Some(film));
        assert_eq!(
            art.carriers(),
            Some((bytes.clone(), Some(wrap(still, *b"BHVC", film))))
        );
        assert!(movie::split(&wrap(&both, *b"BHVC", film)).is_none());
        assert!(movie::split(&wrap(&both, *b"BAV1", film)).is_none());
        for end in 0..both.len() {
            assert!(movie::split(&both[..end]).is_none());
        }
    }
    let mut bad = wrap(still, *b"BAV1", b"odd");
    *bad.last_mut().unwrap() = 1;
    assert!(movie::split(&bad).is_none());
    let mut bad = wrap(&wrap(still, *b"BAV1", b"odd"), *b"BHVC", b"odd");
    *bad.last_mut().unwrap() = 1;
    assert!(movie::split(&bad).is_none());
    assert!(movie::split(&wrap(still, *b"XMP ", b"data")).is_none());
    assert!(movie::split(&wrap(still, *b"BAV1", b"")).is_none());
    assert!(movie::split(still).is_none());
}
