use super::{config, pictures, presentation};

#[test]
fn reordered_frames_cover_the_timeline_once() {
    // Decode order 0, 2, 1, 3..239. A one-frame edit removes the preroll.
    let mut table = Vec::new();
    for n in [0_u32, 4, 1, 1000, 1, 2000, 1, 0, 237, 1000] {
        table.extend_from_slice(&n.to_be_bytes());
    }
    assert!(presentation(&table, 1000, 1000).is_some());
    for end in 0..table.len() {
        assert!(presentation(&table[..end], 1000, 1000).is_none());
    }
    // Duplicate time, unaligned time, reorder overflow and integer overflow.
    for offset in [1000_u32, 2001, 17000, u32::MAX] {
        table[20..24].copy_from_slice(&offset.to_be_bytes());
        assert!(presentation(&table, 1000, 1000).is_none());
    }
    table[20..24].copy_from_slice(&2000_u32.to_be_bytes());
    for shift in [0, 1, 2000, 16000] {
        assert!(presentation(&table, 1000, shift).is_none());
    }
}

#[test]
fn samples_are_complete_single_slices_without_parameter_changes() {
    let mut data = [0, 0, 0, 3, 40, 1, 128, 0, 0, 0, 3, 2, 1, 128];
    let check = |bytes| pictures(bytes, vec![0, 7]).is_some();
    assert!(check(&data));
    for end in 0..data.len() {
        assert!(!check(&data[..end]));
    }
    assert!(pictures(&data, vec![0]).is_none());
    for (index, replacement) in [(3, 5), (4, 2), (5, 0), (6, 0), (11, 40), (11, 66), (12, 9)] {
        let saved = std::mem::replace(&mut data[index], replacement);
        assert!(pictures(&data, vec![0, 7]).is_none());
        data[index] = saved;
    }
}

fn configuration() -> Vec<u8> {
    let mut cfg = vec![1, 1];
    cfg.resize(16, 0);
    cfg.extend_from_slice(&[0xfd, 0xf8, 0xf8, 0, 0, 0x0f, 3]);
    // Synthetic headers only. Single-layer SPS with Main profile.
    cfg.extend_from_slice(&[0xa0, 0, 1, 0, 3, 64, 1, 1]);
    let mut sps = vec![66, 1, 1, 1];
    sps.resize(15, 0);
    // Exp-Golomb prefix: id 0, chroma 1, 8 × 8, crop two pixels at the
    // right edge, 8-bit luma and chroma. No coded picture is needed.
    sps.extend_from_slice(&[0xa1, 0x22, 0x75, 0xe0]);
    cfg.extend_from_slice(&[0xa1, 0, 1, 0, u8::try_from(sps.len()).unwrap()]);
    cfg.extend_from_slice(&sps);
    cfg.extend_from_slice(&[0xa2, 0, 1, 0, 3, 68, 1, 1]);
    cfg
}

#[test]
fn require_matching_geometry_without_trusting_the_container() {
    let mut cfg = configuration();
    assert!(config::check(&cfg, [6, 8]).is_some());
    assert!(config::check(&cfg, [8, 8]).is_none());
    for end in 0..cfg.len() {
        assert!(config::check(&cfg[..end], [6, 8]).is_none());
    }
    for i in [
        0, 1, 16, 17, 18, 21, 22, 23, 25, 27, 28, 31, 35, 36, 38, 39, 51, 52, 53, 54, 55,
    ] {
        cfg[i] ^= 0x80;
        assert!(config::check(&cfg, [6, 8]).is_none(), "field {i}");
        cfg[i] ^= 0x80;
    }
    cfg.push(0);
    assert!(config::check(&cfg, [6, 8]).is_none());
}
