//! Match the container dimensions against the coded sequence, including
//! right and bottom padding. Only the leading SPS fields needed to bound
//! this x265 profile are consumed. This does not decode or verify pixels.

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let b = self.bytes.get(self.at / 8)?;
        let value = (b >> (7 - self.at % 8)) & 1;
        self.at += 1;
        Some(u32::from(value))
    }

    /// The largest allowed field is a picture dimension.
    fn unsigned(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.bit()? == 0 {
            zeros += 1;
            if zeros > 12 {
                return None;
            }
        }
        let mut n = 1;
        for _ in 0..zeros {
            n = n * 2 + self.bit()?;
        }
        Some(n - 1)
    }
}

fn sequence(raw: &[u8], size: [u32; 2], profile: &[u8]) -> Option<()> {
    let mut unescaped = Vec::with_capacity(raw.len());
    let mut zeros = 0;
    for &byte in raw {
        if zeros == 2 && byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 { zeros + 1 } else { 0 };
        unescaped.push(byte);
    }
    // VPS 0, one temporal layer, profile_tier_level agrees with hvcC.
    if unescaped.first()? != &1 || unescaped.get(1..13)? != profile {
        return None;
    }
    let mut bits = Bits {
        bytes: unescaped.get(13..)?,
        at: 0,
    };
    if bits.unsigned()? != 0 || bits.unsigned()? != 1 {
        return None;
    }
    let coded = [bits.unsigned()?, bits.unsigned()?];
    let mut crop = [0; 2];
    if bits.bit()? != 0 {
        for edge in &mut crop {
            if bits.unsigned()? != 0 {
                return None;
            }
            *edge = 2 * bits.unsigned()?;
        }
    }
    for i in 0..2 {
        if crop[i] > 15 || coded[i].checked_sub(crop[i])? != size[i] {
            return None;
        }
    }
    (bits.unsigned()? == 0 && bits.unsigned()? == 0).then_some(())
}

/// `HEVCDecoderConfigurationRecord` with 4-byte sample lengths, Main profile,
/// 4:2:0 and 8 bits per component. Exactly one complete VPS, SPS and PPS.
pub(super) fn check(config: &[u8], size: [u32; 2]) -> Option<()> {
    if config.get(..2)? != [1, 1]
        || config.get(16..19)? != [0xfd, 0xf8, 0xf8]
        || config.get(21..23)? != [0x0f, 3]
    {
        return None;
    }
    let mut arrays = config.get(23..)?;
    for kind in [32, 33, 34] {
        let length = usize::from(u16::from_be_bytes(arrays.get(3..5)?.try_into().ok()?));
        if !(3..=1024).contains(&length) || arrays.get(..3)? != [kind | 0x80, 0, 1] {
            return None;
        }
        let (nal, tail) = arrays.get(5..)?.split_at_checked(length)?;
        if nal.get(..2)? != [kind * 2, 1] {
            return None;
        }
        if kind == 33 {
            sequence(nal.get(2..)?, size, config.get(1..13)?)?;
        }
        arrays = tail;
    }
    arrays.is_empty().then_some(())
}
