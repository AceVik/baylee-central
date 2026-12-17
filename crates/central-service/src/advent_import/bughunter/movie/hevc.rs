//! Offline alternative to the mandatory AVIF. Accept only the packer's
//! progressive 8-bit Main track. The service never opens a codec or follows
//! a media reference. Trusted operators check actual pixels before staging.

use super::{FRAMES, be, boxes, child, samples, samples_table};

mod config;

#[cfg(test)]
mod tests;

fn dimensions(body: &[u8], at: usize) -> Option<[u32; 2]> {
    let packed = be(body, at)?;
    Some([packed >> 16, packed & 0xffff])
}

fn properties(stbl: &[u8], size: [u32; 2]) -> Option<()> {
    let stsd = child(stbl, *b"stsd")?;
    let entries = boxes(stsd.get(8..)?)?;
    let [(b"hvc1", entry)] = entries.as_slice() else {
        return None;
    };
    if be(stsd, 0)? != 0
        || be(stsd, 4)? != 1
        || entry.get(6..8)? != [0, 1]
        || dimensions(entry, 24)? != size
    {
        return None;
    }
    let properties = entry.get(78..)?;
    if child(properties, *b"colr")? != b"nclx\0\x01\0\x01\0\x01\0"
        || child(properties, *b"fiel")? != [1, 0]
    {
        return None;
    }
    config::check(child(properties, *b"hvcC")?, size)
}

/// The packer shifts composition times forward for B frames. Remove the
/// single edit's offset. Every 30 Hz display index must occur exactly once,
/// starting at zero, without needing a reorder queue above 16 pictures.
fn presentation(ctts: &[u8], step: u32, shift: u32) -> Option<()> {
    let runs = be(ctts, 4)?;
    if be(ctts, 0)? != 0
        || runs > FRAMES
        || ctts.len() != 8 + 8 * usize::try_from(runs).ok()?
        || step == 0
        || !shift.is_multiple_of(step)
        || shift / step > 15
    {
        return None;
    }
    let mut seen = [false; FRAMES as usize];
    let mut index = 0_u32;
    for run in ctts.get(8..)?.as_chunks::<8>().0 {
        let count = be(run, 0)?;
        let offset = be(run, 4)?;
        if count == 0 || count > FRAMES - index || !offset.is_multiple_of(step) {
            return None;
        }
        for _ in 0..count {
            let display = index
                .checked_add(offset / step)?
                .checked_sub(shift / step)?;
            if display.abs_diff(index) > 15
                || (index == 0 && display != 0)
                || std::mem::replace(seen.get_mut(usize::try_from(display).ok()?)?, true)
            {
                return None;
            }
            index += 1;
        }
    }
    (index == FRAMES).then_some(())
}

/// Require one 4-byte-length-prefixed slice per sample, beginning with
/// one IDR. No in-band parameter replacement, other layers or trailing NALs.
fn pictures(bytes: &[u8], mut starts: Vec<usize>) -> Option<()> {
    starts.push(bytes.len());
    for (i, pair) in starts.windows(2).enumerate() {
        let sample = bytes.get(pair[0]..pair[1])?;
        let nal = sample.get(4..)?;
        if usize::try_from(be(sample, 0)?).ok()? != nal.len()
            || nal.len() < 3
            || nal[1] != 1
            || nal[2] & 0x80 == 0
            || !matches!((i == 0, nal[0]), (true, 38 | 40) | (false, 0 | 2))
        {
            return None;
        }
    }
    Some(())
}

fn edit(moov: &[u8], trak: &[u8], size: [u32; 2]) -> Option<u32> {
    let movie = child(moov, *b"mvhd")?;
    let header = child(trak, *b"tkhd")?;
    let list = child(child(trak, *b"edts")?, *b"elst")?;
    let duration = be(movie, 16)?;
    if be(movie, 0)? != 0
        || duration == 0
        || duration != be(movie, 12)?.checked_mul(8)?
        || header.first()? != &0
        || be(header, 20)? != duration
        || be(header, 76)? != size[0].checked_mul(65536)?
        || be(header, 80)? != size[1].checked_mul(65536)?
        || list.len() != 20
        || be(list, 0)? != 0
        || be(list, 4)? != 1
        || be(list, 8)? != duration
        || be(list, 16)? != 65536
    {
        return None;
    }
    be(list, 12)
}

pub(super) fn check(bytes: &[u8], size: [u32; 2]) -> Option<()> {
    let top = boxes(bytes)?;
    let [
        (b"ftyp", ftyp),
        (b"moov", moov),
        (b"free", []),
        (b"mdat", data),
    ] = top.as_slice()
    else {
        return None;
    };
    let trak = child(moov, *b"trak")?;
    let mdia = child(trak, *b"mdia")?;
    let stbl = samples_table(mdia, FRAMES)?;
    let mdhd = child(mdia, *b"mdhd")?;
    if ftyp.get(..4)? != b"isom"
        || child(mdia, *b"hdlr")?.get(8..12)? != b"vide"
        || be(mdhd, 0)? != 0
        || child(stbl, *b"stss")? != [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1]
    {
        return None;
    }
    properties(stbl, size)?;
    let shift = edit(moov, trak, size)?;
    presentation(child(stbl, *b"ctts")?, be(mdhd, 12)? / 30, shift)?;
    let starts = samples(stbl, bytes.len() - data.len(), data.len(), FRAMES)?;
    pictures(bytes, starts)
}
