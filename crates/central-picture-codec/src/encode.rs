//! The two stored pictures, made from the square's pixels alone: a PNG
//! master (IHDR, IDAT and IEND; RGB when opaque, RGBA otherwise; the same
//! bytes for the same pixels) and an AVIF (`ravif` with `rav1e`, one
//! thread, no metadata).
use super::scale::{SIDE, Square};
use super::{Motion, Output, Raster, Refusal, scale};
use central_picture::{MAX_AVIF, MAX_PNG, MAX_WHOLE, WHOLE_SIDE};

/// AVIF quality: 80 keeps a face's detail at 256 px in 6–16 KB for photos
/// (`docs/decisions/picture-formats.md` §4.2). A picture that
/// still exceeds [`MAX_AVIF`] is encoded again at the lower ones.
const QUALITIES: [f32; 3] = [80.0, 60.0, 40.0];
/// AVIF speed: 8 costs about a quarter second of CPU and gives files
/// 10–24 % smaller than 10 (§4.2).
const SPEED: u8 = 8;

/// Both pictures of `square`, a still.
///
/// # Errors
/// `Failed` when an encoder fails or no quality fits the AVIF's bound.
pub(crate) fn both(square: &Square) -> Result<Output, Refusal> {
    let png = png(&square.0, [SIDE; 2])?;
    if png.len() > MAX_PNG {
        return Err(Refusal::Failed);
    }
    let avif = avif(&square.0)?;
    Ok(Output {
        avif,
        png,
        motion: Motion::Still,
    })
}

/// All of `raster` as a PNG of the same kind, smaller until it is within
/// [`MAX_WHOLE`].
///
/// # Errors
/// `Failed` when it cannot be written within the bound.
pub(crate) fn whole(raster: &Raster) -> Result<Vec<u8>, Refusal> {
    for most in [WHOLE_SIDE, 1_448, 1_182, 1_024, 724] {
        let most = usize::try_from(most).map_err(|_| Refusal::Failed)?;
        let (shape, rgba) = scale::whole(raster, most)?;
        let [wide, high] = shape.map(|n| u32::try_from(n).unwrap_or(u32::MAX));
        let png = png(&rgba, [wide, high])?;
        if png.len() <= MAX_WHOLE {
            return Ok(png);
        }
    }
    Err(Refusal::Failed)
}

fn png(rgba: &[u8], [wide, high]: [u32; 2]) -> Result<Vec<u8>, Refusal> {
    let (pixels4, _) = rgba.as_chunks::<4>();
    let opaque = pixels4.iter().all(|p| p[3] == 255);
    let (colour, pixels): (png::ColorType, Vec<u8>) = if opaque {
        (
            png::ColorType::Rgb,
            pixels4.iter().flat_map(|p| [p[0], p[1], p[2]]).collect(),
        )
    } else {
        (png::ColorType::Rgba, rgba.to_vec())
    };
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, wide, high);
        encoder.set_color(colour);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header().map_err(|_| Refusal::Failed)?;
        writer
            .write_image_data(&pixels)
            .map_err(|_| Refusal::Failed)?;
        writer.finish().map_err(|_| Refusal::Failed)?;
    }
    Ok(out)
}

fn avif(rgba: &[u8]) -> Result<Vec<u8>, Refusal> {
    let pixels: Vec<ravif::RGBA8> = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| ravif::RGBA8::new(p[0], p[1], p[2], p[3]))
        .collect();
    let side = usize::try_from(SIDE).map_err(|_| Refusal::Failed)?;
    for quality in QUALITIES {
        let encoded = ravif::Encoder::new()
            .with_quality(quality)
            .with_alpha_quality(quality)
            .with_speed(SPEED)
            // 8 bits, so a client meets one depth in stills and sequences
            // (proposal §0.8); ravif would choose 10.
            .with_bit_depth(ravif::BitDepth::Eight)
            .with_num_threads(Some(1))
            .encode_rgba(ravif::Img::new(&pixels[..], side, side))
            .map_err(|_| Refusal::Failed)?;
        if encoded.avif_file.len() <= MAX_AVIF {
            return Ok(encoded.avif_file);
        }
    }
    Err(Refusal::Failed)
}
