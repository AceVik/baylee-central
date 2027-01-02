//! The centred square, averaged exactly to 256 × 256 and turned upright;
//! and the whole picture for a report, no longer than it may be.
//!
//! Each output pixel is the average of the source area it covers, weighted
//! by the share of each source pixel inside it and by its alpha, in integer
//! arithmetic, so the result is the same on every machine. A fully
//! transparent pixel's colour becomes 0: nothing hides under transparency.
use super::{Raster, Refusal};

/// The stored side.
pub(crate) const SIDE: u32 = central_picture::SIDE;
const OUT: usize = SIDE as usize;

/// 256 × 256 RGBA, upright.
pub(crate) struct Square(pub(crate) Vec<u8>);

/// The centred square of `raster`, averaged to [`SIDE`] and turned upright.
///
/// The centred square of the stored picture is the centred square of the
/// upright one (turning about the centre moves no centre), so the
/// orientation is applied to the small result alone.
pub(crate) fn square(raster: &Raster) -> Result<Square, Refusal> {
    square_of(
        raster.width,
        raster.height,
        &raster.rgba,
        raster.orientation,
    )
}

/// [`square`] of `rgba`, `width` × `height`, turned upright from
/// `orientation`: one frame of an animation (orientation 1).
pub(crate) fn square_of(
    width: u32,
    height: u32,
    rgba: &[u8],
    orientation: u8,
) -> Result<Square, Refusal> {
    let width = usize::try_from(width).map_err(|_| Refusal::Failed)?;
    let height = usize::try_from(height).map_err(|_| Refusal::Failed)?;
    if rgba.len() != width * height * 4 || width == 0 || height == 0 {
        return Err(Refusal::Failed);
    }
    let side = width.min(height);
    let (x0, y0) = ((width - side) / 2, (height - side) / 2);
    let spans = spans(side, OUT);
    let out = averaged(&rgba[(y0 * width + x0) * 4..], width, [&spans, &spans]);
    Ok(Square(orient(&out, [OUT; 2], orientation)))
}

/// All of `raster`, upright, averaged to sides of at most `most`; one that
/// fits keeps its size. Its width and height, and its pixels.
pub(crate) fn whole(raster: &Raster, most: usize) -> Result<([usize; 2], Vec<u8>), Refusal> {
    let width = usize::try_from(raster.width).map_err(|_| Refusal::Failed)?;
    let height = usize::try_from(raster.height).map_err(|_| Refusal::Failed)?;
    if raster.rgba.len() != width * height * 4 || width == 0 || height == 0 || most == 0 {
        return Err(Refusal::Failed);
    }
    let long = width.max(height);
    let fitted = |side: usize| {
        if long <= most {
            side
        } else {
            ((side * most + long / 2) / long).max(1)
        }
    };
    let shape = [fitted(width), fitted(height)];
    let covered = [spans(width, shape[0]), spans(height, shape[1])];
    let out = averaged(&raster.rgba, width, [&covered[0], &covered[1]]);
    let upright = match raster.orientation {
        5..=8 => [shape[1], shape[0]],
        _ => shape,
    };
    Ok((upright, orient(&out, shape, raster.orientation)))
}

/// What the positions of `across` and `down` cover of `rgba`, whose lines
/// are `width` samples apart.
fn averaged(rgba: &[u8], width: usize, [across, down]: [&[Span]; 2]) -> Vec<u8> {
    let wide = across.len();
    let reach = across
        .last()
        .and_then(|span| span.last())
        .map_or(0, |&(x, _)| x + 1);
    let mut out = vec![0_u8; wide * down.len() * 4];
    // Per output row: Σ w·a·r, Σ w·a·g, Σ w·a·b, Σ w·a and Σ w per column.
    let mut sums = vec![[0_u64; 5]; wide];
    for (oy, rows) in down.iter().enumerate() {
        sums.fill([0; 5]);
        for &(sy, wy) in rows {
            let row = &rgba[sy * width * 4..][..reach * 4];
            for (ox, columns) in across.iter().enumerate() {
                let sum = &mut sums[ox];
                for &(sx, wx) in columns {
                    let p = &row[sx * 4..sx * 4 + 4];
                    let w = wx * wy;
                    let wa = w * u64::from(p[3]);
                    sum[0] += wa * u64::from(p[0]);
                    sum[1] += wa * u64::from(p[1]);
                    sum[2] += wa * u64::from(p[2]);
                    sum[3] += wa;
                    sum[4] += w;
                }
            }
        }
        for (ox, sum) in sums.iter().enumerate() {
            let pixel = &mut out[(oy * wide + ox) * 4..][..4];
            let alpha = rounded(sum[3], sum[4]);
            if alpha == 0 || sum[3] == 0 {
                pixel.copy_from_slice(&[0, 0, 0, 0]);
            } else {
                pixel[0] = rounded(sum[0], sum[3]);
                pixel[1] = rounded(sum[1], sum[3]);
                pixel[2] = rounded(sum[2], sum[3]);
                pixel[3] = alpha;
            }
        }
    }
    out
}

/// `numerator / denominator`, rounded half up, as a sample.
fn rounded(numerator: u64, denominator: u64) -> u8 {
    if denominator == 0 {
        return 0;
    }
    u8::try_from((numerator + denominator / 2) / denominator).unwrap_or(u8::MAX)
}

/// The source positions an output position covers, and the share of each.
type Span = Vec<(usize, u64)>;

/// For each of `to` output positions, the source positions it covers within
/// `side` and the share of each, in units of 1/`to` of a source pixel; the
/// shares of one output position add up to `side`.
fn spans(side: usize, to: usize) -> Vec<Span> {
    (0..to)
        .map(|o| {
            // The output position covers [o·side, (o+1)·side) in units of
            // 1/to source pixels.
            let (start, end) = (o * side, (o + 1) * side);
            let first = start / to;
            let last = (end - 1) / to;
            (first..=last)
                .map(|s| {
                    let from = start.max(s * to);
                    let to = end.min((s + 1) * to);
                    (s, u64::try_from(to - from).unwrap_or(0))
                })
                .filter(|&(_, w)| w > 0)
                .collect()
        })
        .collect()
}

/// `pixels` (`wide` by `high`) turned upright from EXIF orientation `o`.
fn orient(pixels: &[u8], [wide, high]: [usize; 2], o: u8) -> Vec<u8> {
    if !(2..=8).contains(&o) {
        return pixels.to_vec();
    }
    let (right, low) = (wide - 1, high - 1);
    // From the fifth on the sides change places.
    let (columns, lines) = if o >= 5 { (high, wide) } else { (wide, high) };
    let mut out = vec![0; pixels.len()];
    for y in 0..lines {
        for x in 0..columns {
            // Where the upright pixel (x, y) is in the stored picture.
            let (sx, sy) = match o {
                2 => (right - x, y),
                3 => (right - x, low - y),
                4 => (x, low - y),
                5 => (y, x),
                6 => (y, low - x),
                7 => (right - y, low - x),
                _ => (right - y, x),
            };
            let from = (sy * wide + sx) * 4;
            out[(y * columns + x) * 4..][..4].copy_from_slice(&pixels[from..from + 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raster(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Raster {
        let mut rgba = Vec::new();
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&pixel(x, y));
            }
        }
        Raster {
            width,
            height,
            rgba,
            orientation: 1,
        }
    }

    fn at(square: &Square, x: usize, y: usize) -> [u8; 4] {
        square.0[(y * OUT + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn shares_add_up_for_every_size() {
        for side in [16, 100, 255, 256, 257, 511, 512, 1000, 4096] {
            for span in spans(side, OUT) {
                assert_eq!(
                    span.iter().map(|&(_, w)| w).sum::<u64>(),
                    side as u64,
                    "{side}"
                );
            }
        }
    }

    #[test]
    fn a_checkerboard_becomes_even_grey_and_halves_stay_halves() {
        let board = raster(512, 512, |x, y| {
            if (x + y) % 2 == 0 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let grey = square(&board).unwrap();
        assert!(grey.0.chunks(4).all(|p| p == [128, 128, 128, 255]));
        let halves = raster(512, 512, |x, _| {
            if x < 256 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let out = square(&halves).unwrap();
        assert_eq!(at(&out, 0, 0), [255, 0, 0, 255]);
        assert_eq!(at(&out, 127, 200), [255, 0, 0, 255]);
        assert_eq!(at(&out, 128, 200), [0, 0, 255, 255]);
    }

    #[test]
    fn the_centred_square_is_taken_and_a_small_one_is_enlarged() {
        // A wide picture: only the middle square is kept.
        let wide = raster(300, 100, |x, _| {
            if (100..200).contains(&x) {
                [0, 255, 0, 255]
            } else {
                [255, 0, 0, 255]
            }
        });
        assert!(
            square(&wide)
                .unwrap()
                .0
                .chunks(4)
                .all(|p| p == [0, 255, 0, 255])
        );
        let tall = raster(16, 48, |_, y| {
            if (16..32).contains(&y) {
                [9, 9, 9, 255]
            } else {
                [200, 0, 0, 255]
            }
        });
        assert!(
            square(&tall)
                .unwrap()
                .0
                .chunks(4)
                .all(|p| p == [9, 9, 9, 255])
        );
    }

    #[test]
    fn nothing_hides_under_transparency() {
        let hidden = raster(256, 256, |_, _| [12, 34, 56, 0]);
        assert!(square(&hidden).unwrap().0.iter().all(|&b| b == 0));
        // a transparent pixel's colour does not tint its opaque neighbour
        let mixed = raster(512, 512, |x, _| {
            if x % 2 == 0 {
                [255, 0, 0, 0]
            } else {
                [0, 0, 255, 255]
            }
        });
        assert_eq!(at(&square(&mixed).unwrap(), 10, 10), [0, 0, 255, 128]);
    }

    #[test]
    fn every_orientation_turns_the_corner_where_it_belongs() {
        // A stored picture whose top-left quarter is red.
        let marked = |orientation| {
            let mut r = raster(256, 256, |x, y| {
                if x < 128 && y < 128 {
                    [255, 0, 0, 255]
                } else {
                    [0, 0, 0, 255]
                }
            });
            r.orientation = orientation;
            square(&r).unwrap()
        };
        let red = [255, 0, 0, 255];
        // where the red quarter ends up, upright
        let corners = [
            (1, (0, 0)),
            (2, (255, 0)),
            (3, (255, 255)),
            (4, (0, 255)),
            (5, (0, 0)),
            (6, (255, 0)),
            (7, (255, 255)),
            (8, (0, 255)),
        ];
        for (orientation, (x, y)) in corners {
            assert_eq!(
                at(&marked(orientation), x, y),
                red,
                "orientation {orientation}"
            );
        }
        // 6 turns clockwise: the stored top row becomes the right column
        let mut top = raster(256, 256, |_, y| {
            if y == 0 {
                [0, 255, 0, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        top.orientation = 6;
        let turned = square(&top).unwrap();
        assert!((0..OUT).all(|y| at(&turned, OUT - 1, y) == [0, 255, 0, 255]));
    }

    #[test]
    fn a_whole_picture_keeps_its_edges_its_shape_and_its_way_up() {
        // Each corner has its own colour.
        let corners = |orientation| {
            let mut r = raster(300, 100, |x, y| match (x < 150, y < 50) {
                (true, true) => [200, 0, 0, 255],
                (false, true) => [0, 200, 0, 255],
                (true, false) => [0, 0, 200, 255],
                (false, false) => [200, 200, 0, 255],
            });
            r.orientation = orientation;
            r
        };
        let seen = |[wide, high]: [usize; 2], rgba: &[u8]| {
            [(0, 0), (wide - 1, 0), (0, high - 1), (wide - 1, high - 1)]
                .map(|(x, y)| <[u8; 3]>::try_from(&rgba[(y * wide + x) * 4..][..3]).unwrap())
        };
        let (red, green, blue, yellow) = ([200, 0, 0], [0, 200, 0], [0, 0, 200], [200, 200, 0]);
        // One that fits stays as it is, sample by sample.
        let unchanged = whole(&corners(1), 300).unwrap();
        assert_eq!(unchanged, ([300, 100], corners(1).rgba));
        let expected = [
            (1, [60, 20], [red, green, blue, yellow]),
            (2, [60, 20], [green, red, yellow, blue]),
            (3, [60, 20], [yellow, blue, green, red]),
            (4, [60, 20], [blue, yellow, red, green]),
            (5, [20, 60], [red, blue, green, yellow]),
            (6, [20, 60], [blue, red, yellow, green]),
            (7, [20, 60], [yellow, green, blue, red]),
            (8, [20, 60], [green, yellow, red, blue]),
        ];
        for (orientation, size, colours) in expected {
            let (got, rgba) = whole(&corners(orientation), 60).unwrap();
            assert_eq!(got, size, "{orientation}");
            assert_eq!(rgba.len(), size[0] * size[1] * 4);
            assert_eq!(seen(got, &rgba), colours, "{orientation}");
        }
        // A line stays one.
        let line = raster(4_000, 16, |_, _| [9, 9, 9, 255]);
        assert_eq!(whole(&line, 100).unwrap().0, [100, 1]);
    }

    #[test]
    fn a_broken_raster_is_refused() {
        let mut broken = raster(16, 16, |_, _| [0, 0, 0, 255]);
        broken.rgba.pop();
        assert!(square(&broken).is_err());
        assert!(whole(&broken, 100).is_err());
    }
}
