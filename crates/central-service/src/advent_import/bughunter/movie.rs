//! Narrow offline envelope for trusted artwork. The isolated worker decodes
//! the complete still. This reader checks the container and sequence headers
//! without linking an image or video decoder into the privileged process.

mod hevc;

const FRAMES: u32 = 240;

pub(super) struct Artwork<'a> {
    pub(super) still: Vec<u8>,
    pub(super) avif: &'a [u8],
    pub(super) hevc: Option<&'a [u8]>,
}

impl Artwork<'_> {
    pub(super) fn valid(&self, dimensions: [u32; 2]) -> bool {
        sequence(self.avif, dimensions, FRAMES).is_some()
            && self
                .hevc
                .is_none_or(|file| hevc::check(file, dimensions).is_some())
    }

    // The operator may carry both movies. Only single-movie files reach
    // storage. Rewriting the RIFF size preserves the legacy AVIF digest.
    pub(super) fn carriers(self) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let hevc = match self.hevc {
            Some(movie) => Some(carrier(self.still.clone(), *b"BHVC", movie)?),
            None => None,
        };
        Some((carrier(self.still, *b"BAV1", self.avif)?, hevc))
    }
}

fn carrier(mut still: Vec<u8>, code: [u8; 4], movie: &[u8]) -> Option<Vec<u8>> {
    let size = u32::try_from(movie.len()).ok()?;
    still.extend_from_slice(&code);
    still.extend_from_slice(&size.to_le_bytes());
    still.extend_from_slice(movie);
    if size % 2 == 1 {
        still.push(0);
    }
    let length = u32::try_from(still.len().checked_sub(8)?).ok()?;
    still.get_mut(4..8)?.copy_from_slice(&length.to_le_bytes());
    Some(still)
}

fn le_size(bytes: &[u8]) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?)).ok()
}

fn chunk(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let length = le_size(bytes.get(4..)?)?;
    let end = 8_usize.checked_add(length)?;
    let data = bytes.get(8..end)?;
    if data.is_empty() || (length % 2 == 1 && *bytes.get(end)? != 0) {
        return None;
    }
    Some((data, bytes.get(end + length % 2..)?))
}

/// Exactly one ordinary still, BAV1 and optionally BHVC. Reconstruct the
/// original RIFF length only in the copy sent to the isolated still worker.
pub(super) fn split(bytes: &[u8]) -> Option<Artwork<'_>> {
    if bytes.len() > super::MAX_ART_BYTES as usize
        || bytes.get(..4)? != b"RIFF"
        || le_size(bytes.get(4..)?)? != bytes.len() - 8
        || bytes.get(8..12)? != b"WEBP"
        || !matches!(bytes.get(12..16)?, b"VP8 " | b"VP8L")
    {
        return None;
    }
    let (_, movies) = chunk(bytes.get(12..)?)?;
    if movies.get(..4)? != b"BAV1" {
        return None;
    }
    let (avif, rest) = chunk(movies)?;
    let hevc = if rest.is_empty() {
        None
    } else {
        let (alternate, end) = chunk(rest)?;
        if rest.get(..4)? != b"BHVC" || !end.is_empty() {
            return None;
        }
        Some(alternate)
    };
    let mut still = bytes[..bytes.len() - movies.len()].to_vec();
    let size = u32::try_from(still.len() - 8).ok()?;
    still[4..8].copy_from_slice(&size.to_le_bytes());
    Some(Artwork { still, avif, hevc })
}

fn be(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Bound the box count at each fixed level before traversal. The packer
/// emits only 32-bit box lengths and no open-ended or external media.
fn boxes(mut bytes: &[u8]) -> Option<Vec<(&[u8; 4], &[u8])>> {
    let mut result = Vec::new();
    while !bytes.is_empty() {
        let length = usize::try_from(be(bytes, 0)?).ok()?;
        if result.len() >= 32 || length < 8 || length > bytes.len() {
            return None;
        }
        result.push((bytes.get(4..8)?.try_into().ok()?, &bytes[8..length]));
        bytes = &bytes[length..];
    }
    Some(result)
}

fn child(bytes: &[u8], name: [u8; 4]) -> Option<&[u8]> {
    let mut matching = boxes(bytes)?.into_iter().filter(|(kind, _)| **kind == name);
    let (_, value) = matching.next()?;
    matching.next().is_none().then_some(value)
}

// The encoder may leave primaries and transfer unspecified. The matrix
// must still be BT.709. Some muxers omit the redundant sample entry colour.
fn colour_matches(ipco: &[u8], properties: &[u8]) -> Option<()> {
    let colour = child(ipco, *b"colr")?;
    if !matches!(
        colour,
        [b'n', b'c', b'l', b'x', 0, 1 | 2, 0, 1 | 2, 0, 1, 0 | 128]
    ) {
        return None;
    }
    let mut entries = boxes(properties)?
        .into_iter()
        .filter(|(kind, _)| *kind == b"colr");
    if let Some((_, entry)) = entries.next()
        && entry != colour
    {
        return None;
    }
    entries.next().is_none().then_some(())
}

/// Restrict the AV1 configuration to 8-bit, non-monochrome, 4:2:0.
fn properties(meta: &[u8], stbl: &[u8], size: [u32; 2]) -> Option<()> {
    let ipco = child(child(meta.get(4..)?, *b"iprp")?, *b"ipco")?;
    let ispe = child(ipco, *b"ispe")?;
    let stsd = child(stbl, *b"stsd")?;
    let entry = child(stsd.get(8..)?, *b"av01")?;
    let width = u16::from_be_bytes(entry.get(24..26)?.try_into().ok()?);
    let height = u16::from_be_bytes(entry.get(26..28)?.try_into().ok()?);
    if be(stsd, 4)? != 1
        || entry.get(6..8)? != [0, 1]
        || [be(ispe, 4)?, be(ispe, 8)?] != size
        || [u32::from(width), u32::from(height)] != size
    {
        return None;
    }
    let properties = entry.get(78..)?;
    let av1 = child(properties, *b"av1C")?;
    colour_matches(ipco, properties)?;
    (av1.first()? == &0x81
        && av1.get(1)? >> 5 == 0
        && av1.get(2)? & 0x7c == 0x0c
        && child(ipco, *b"av1C")? == av1)
        .then_some(())
}

/// Sample-to-chunk runs are one-based. Every chunk must start at the
/// next sample boundary in mdat, with no gaps, duplicates or overlap.
fn chunks(stbl: &[u8], starts: &[usize], frames: u32) -> Option<()> {
    let stco = child(stbl, *b"stco")?;
    let stsc = child(stbl, *b"stsc")?;
    let count = be(stco, 4)?;
    let runs = be(stsc, 4)?;
    if count > frames
        || runs == 0
        || runs > count
        || be(stsc, 8)? != 1
        || stco.len() != 8 + 4 * usize::try_from(count).ok()?
        || stsc.len() != 8 + 12 * usize::try_from(runs).ok()?
    {
        return None;
    }
    let mut sample = 0_usize;
    let mut start = 1;
    for (i, run) in stsc.get(8..)?.as_chunks::<12>().0.iter().enumerate() {
        let next = if i + 1 == usize::try_from(runs).ok()? {
            count + 1
        } else {
            be(stsc, 20 + i * 12)?
        };
        let per_chunk = be(run, 4)?;
        if next <= start
            || next > count + 1
            || per_chunk == 0
            || per_chunk > frames
            || be(run, 8)? != 1
        {
            return None;
        }
        for index in start..next {
            let offset = be(stco, 4 + 4 * usize::try_from(index).ok()?)?;
            if usize::try_from(offset).ok()? != *starts.get(sample)? {
                return None;
            }
            sample = sample.checked_add(usize::try_from(per_chunk).ok()?)?;
        }
        start = next;
    }
    (sample == starts.len()).then_some(())
}

fn samples(stbl: &[u8], offset: usize, length: usize, frames: u32) -> Option<Vec<usize>> {
    let stsz = child(stbl, *b"stsz")?;
    if be(stsz, 8)? != frames {
        return None;
    }
    let common = be(stsz, 4)?;
    let count = usize::try_from(frames).ok()?;
    if stsz.len() != 12 + if common == 0 { count * 4 } else { 0 } {
        return None;
    }
    let mut total = 0_usize;
    let mut starts = Vec::with_capacity(count);
    for i in 0..count {
        starts.push(offset.checked_add(total)?);
        let size = if common == 0 {
            be(stsz, 12 + i * 4)?
        } else {
            common
        };
        if size == 0 {
            return None;
        }
        total = total.checked_add(usize::try_from(size).ok()?)?;
    }
    chunks(stbl, &starts, frames)?;
    (total == length).then_some(starts)
}

fn timing(mdhd: &[u8], stts: &[u8], frames: u32) -> Option<()> {
    let (rate, duration) = match mdhd.first()? {
        0 => (be(mdhd, 12)?, u64::from(be(mdhd, 16)?)),
        1 => (
            be(mdhd, 20)?,
            u64::from_be_bytes(mdhd.get(24..32)?.try_into().ok()?),
        ),
        _ => return None,
    };
    let entries = be(stts, 4)?;
    if rate == 0
        || duration.checked_mul(30)? != u64::from(rate) * u64::from(frames)
        || entries > frames
        || stts.len() != 8 + 8 * usize::try_from(entries).ok()?
    {
        return None;
    }
    let mut remaining = frames;
    for pair in stts.get(8..)?.as_chunks::<8>().0 {
        let run = be(pair, 0)?;
        if run == 0 || be(pair, 4)?.checked_mul(30)? != rate {
            return None;
        }
        remaining = remaining.checked_sub(run)?;
    }
    (remaining == 0).then_some(())
}

fn samples_table(mdia: &[u8], frames: u32) -> Option<&[u8]> {
    let minf = child(mdia, *b"minf")?;
    let references = child(child(minf, *b"dinf")?, *b"dref")?;
    if be(references, 0)? != 0
        || be(references, 4)? != 1
        || !matches!(
            boxes(references.get(8..)?)?.as_slice(),
            [(b"url ", [0, 0, 0, 1])]
        )
    {
        return None;
    }
    let stbl = child(minf, *b"stbl")?;
    timing(child(mdia, *b"mdhd")?, child(stbl, *b"stts")?, frames)?;
    Some(stbl)
}

fn sequence(bytes: &[u8], size: [u32; 2], frames: u32) -> Option<()> {
    let top = boxes(bytes)?;
    let [
        (b"ftyp", ftyp),
        (b"meta", meta),
        (b"moov", moov),
        (b"mdat", data),
    ] = top.as_slice()
    else {
        return None;
    };
    if ftyp.get(..4)? != b"avis" || central_picture::av1::largest(data)? != (size[0], size[1]) {
        return None;
    }
    let mdia = child(child(moov, *b"trak")?, *b"mdia")?;
    let stbl = samples_table(mdia, frames)?;
    properties(meta, stbl, size)?;
    samples(stbl, bytes.len() - data.len(), data.len(), frames)?;
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{FRAMES, chunks, sequence};

    fn at(bytes: &[u8], name: &[u8]) -> usize {
        bytes
            .windows(name.len())
            .position(|code| code == name)
            .unwrap()
    }

    #[test]
    fn validates_track_timing_colour_dimensions_and_media_coverage() {
        // Adapt the existing three-frame codec fixture's container fields
        // in memory. Keep the bitstream and offsets intact.
        let mut bytes =
            include_bytes!("../../../../central-picture-codec/tests/fixtures/opaque-sequence.avif")
                .to_vec();
        let check = |file: &[u8]| sequence(file, [256; 2], 3).is_some();
        assert!(!check(&bytes));
        let rate = at(&bytes, b"mdhd") + 16;
        bytes[rate..rate + 4].copy_from_slice(&30_u32.to_be_bytes());
        bytes[rate + 4..rate + 8].copy_from_slice(&3_u32.to_be_bytes());
        let times = at(&bytes, b"stts") + 16;
        for i in [times, times + 8, times + 16] {
            bytes[i..i + 4].copy_from_slice(&1_u32.to_be_bytes());
        }
        let meta = at(&bytes, b"nclx");
        let track = at(&bytes, b"stsd");
        let colour = track + at(&bytes[track..], b"nclx");
        for i in [meta, colour] {
            bytes[i + 4..i + 10].copy_from_slice(&[0, 1, 0, 1, 0, 1]);
        }
        assert!(check(&bytes));
        assert!(sequence(&bytes, [256; 2], FRAMES).is_none());
        assert!(sequence(&bytes, [255, 256], 3).is_none());
        for end in 0..bytes.len() {
            assert!(!check(&bytes[..end]));
        }
        for i in [
            0,
            8,
            rate + 3,
            rate + 7,
            times + 3,
            meta + 9,
            colour + 9,
            at(&bytes, b"av1C") + 6,
            at(&bytes, b"stco") + 15,
            at(&bytes, b"stsz") + 19,
            at(&bytes, b"ispe") + 11,
            at(&bytes, b"url ") + 7,
        ] {
            bytes[i] ^= 0x40;
            assert!(!check(&bytes), "changed field at {i}");
            bytes[i] ^= 0x40;
        }
        bytes[colour - 4..colour].copy_from_slice(b"free");
        bytes[meta + 4..meta + 10].copy_from_slice(&[0, 2, 0, 2, 0, 1]);
        assert!(check(&bytes));
    }

    #[test]
    fn multiple_chunks_follow_sample_boundaries_and_use_the_only_description() {
        let mut table = Vec::new();
        table.extend_from_slice(&28_u32.to_be_bytes());
        table.extend_from_slice(b"stco");
        for value in [0_u32, 3, 10, 30, 50] {
            table.extend_from_slice(&value.to_be_bytes());
        }
        table.extend_from_slice(&40_u32.to_be_bytes());
        table.extend_from_slice(b"stsc");
        for value in [0_u32, 2, 1, 2, 1, 3, 1, 1] {
            table.extend_from_slice(&value.to_be_bytes());
        }
        let starts = [10, 20, 30, 40, 50];
        assert!(chunks(&table, &starts, 5).is_some());
        for i in [19, 23, 27, 47, 51, 55, 59, 63, 67] {
            table[i] += 1;
            assert!(chunks(&table, &starts, 5).is_none());
            table[i] -= 1;
        }
    }
}
