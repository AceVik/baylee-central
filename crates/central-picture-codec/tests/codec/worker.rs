//! The worker binary behind the service's own client (`central_picture::
//! Worker`): a fresh process per picture, the same refusals as the codec,
//! the digest computed by the client, and a broken request refused.
use crate::formats::samples;
use crate::support::{decode_png, gif_of, quadrant, timed, webp_of};
use central_picture::{Format, MAX_WHOLE, Purpose, Refusal, WHOLE_SIDE, Worker};
use std::io::Write;
use std::process::{Command, Stdio};

fn worker() -> Worker {
    crate::support::worker_without_ffmpeg()
}

#[test]
fn the_worker_converts_every_format_as_the_codec_does() {
    for (format, bytes) in samples() {
        let converted = worker()
            .convert(format, &bytes)
            .unwrap_or_else(|r| panic!("{format:?}: {r}"));
        let direct = timed(format, &bytes).unwrap();
        assert_eq!(
            (converted.avif.clone(), converted.png.clone()),
            (direct.avif, direct.png)
        );
        assert_eq!(
            converted.sha256,
            central_picture::digest(&converted.png, converted.sequence())
        );
    }
}

#[test]
fn the_worker_refuses_what_the_codec_refuses() {
    let mut huge = gif_of(64, 64, 1);
    huge[6..10].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
    assert_eq!(
        worker().convert(Format::Gif, &huge),
        Err(Refusal::TooManyPixels)
    );
    let cut = gif_of(64, 64, 1);
    assert!(
        worker()
            .convert(Format::Gif, &cut[..cut.len() / 2])
            .is_err()
    );
}

/// The binary itself, with a raw request: what it answers and how it exits.
fn raw(request: &[u8]) -> (Vec<u8>, bool) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_central-picture-worker"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let request = request.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&request);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    // it writes nothing but its answer: no message of a decoder or a panic
    assert!(
        output.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    (output.stdout, output.status.success())
}

#[test]
fn a_broken_request_is_answered_with_a_refusal_and_nothing_else() {
    let good = central_picture::request(Purpose::Profile, Format::Gif, &gif_of(32, 32, 1)).unwrap();
    let (answer, ok) = raw(&good);
    assert!(ok);
    assert!(matches!(central_picture::read_answer(&answer), Some(Ok(_))));
    let cases: [(&[u8], Refusal); 4] = [
        (b"", Refusal::Malformed),
        (&good[..good.len() - 1], Refusal::Malformed),
        (&[good.as_slice(), b"more"].concat(), Refusal::Malformed),
        (b"BCPQ\x02\x06\xff\xff\xff\xff", Refusal::TooLarge),
    ];
    for (request, refusal) in cases {
        let (answer, ok) = raw(request);
        assert!(ok);
        assert_eq!(central_picture::read_answer(&answer), Some(Err(refusal)));
    }
    // a body of another format than declared is refused by the worker too
    let declared_png =
        central_picture::request(Purpose::Profile, Format::Png, &gif_of(32, 32, 1)).unwrap();
    assert_eq!(
        central_picture::read_answer(&raw(&declared_png).0),
        Some(Err(Refusal::WrongType))
    );
}

#[test]
fn a_reported_picture_keeps_its_edges_and_its_shape() {
    // Only the first column and the last line are not blue.
    let edged = |x: u32, y: u32| match (x, y) {
        (0, _) => [255, 0, 0, 255],
        (_, 89) => [0, 255, 0, 255],
        _ => [0, 0, 255, 255],
    };
    let png = worker()
        .whole(Format::Webp, &webp_of(320, 90, edged))
        .unwrap();
    let (wide, high, rgba) = decode_png(&png);
    assert_eq!((wide, high), (320, 90));
    for (at, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let at = u32::try_from(at).unwrap();
        assert_eq!(*pixel, edged(at % 320, at / 320), "{at}");
    }
    // A longer one becomes as long as it may be, in the same shape.
    let long = webp_of(4_096, 1_024, quadrant(4_096, 1_024));
    let (wide, high, rgba) = decode_png(&worker().whole(Format::Webp, &long).unwrap());
    assert_eq!((wide, high), (WHOLE_SIDE, 512));
    assert_eq!(rgba[..4], [255, 0, 0, 255]);
    assert_eq!(rgba[rgba.len() - 4..], [0, 0, 255, 255]);
    // Noise does not fit at that size: smaller, and still all of it.
    let noise = webp_of(2_048, 1_024, |x, y| {
        let n = x
            .wrapping_mul(0x9e37_79b1)
            .wrapping_add(y.wrapping_mul(0x85eb_ca77));
        let n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
        let [r, g, b, _] = (n ^ (n >> 12)).to_le_bytes();
        [r, g, b, 255]
    });
    let png = worker().whole(Format::Webp, &noise).unwrap();
    let (wide, high, _) = decode_png(&png);
    assert!(png.len() <= MAX_WHOLE && wide < 2_048 && wide == high * 2);
}

#[test]
fn what_moves_or_is_drawn_is_no_picture_of_a_report() {
    for (format, bytes) in [
        (Format::Gif, gif_of(32, 32, 3)),
        (
            Format::Svg,
            b"<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'/>".to_vec(),
        ),
    ] {
        assert_eq!(
            worker().whole(format, &bytes),
            Err(Refusal::Unsupported),
            "{format:?}"
        );
    }
    // Neither answer passes for the other.
    let gif = gif_of(32, 32, 1);
    let asked = |purpose| raw(&central_picture::request(purpose, Format::Gif, &gif).unwrap()).0;
    let (square, whole) = (asked(Purpose::Profile), asked(Purpose::Whole));
    assert!(matches!(central_picture::read_answer(&square), Some(Ok(_))));
    assert!(matches!(central_picture::read_whole(&whole), Some(Ok(_))));
    assert_eq!(central_picture::read_answer(&whole), None);
    assert_eq!(central_picture::read_whole(&square), None);
}

#[test]
fn heavy_svgs_end_within_the_worker_s_time_and_the_next_picture_converts() {
    // Filters and patterns that cost a renderer minutes, a self-referring
    // use and mask: the worker answers or is ended at its deadline, and
    // either way the next conversion works.
    let bodies = [
        "<filter id='f' x='-1000000%' y='-1000000%' width='2000000%' height='2000000%'>\
         <feGaussianBlur stdDeviation='1000000'/></filter><rect width='100' height='100' filter='url(#f)'/>",
        "<filter id='f'><feMorphology radius='100000'/><feTurbulence baseFrequency='0.9' numOctaves='100000'/></filter>\
         <rect width='100' height='100' filter='url(#f)'/>",
        "<g id='a'><use href='#a'/></g>",
        "<pattern id='p' width='0.0001' height='0.0001' patternUnits='userSpaceOnUse'><rect width='1' height='1'/></pattern>\
         <rect width='100' height='100' fill='url(#p)'/>",
        "<mask id='m'><rect width='100' height='100' fill='white' mask='url(#m)'/></mask><rect width='9' height='9' mask='url(#m)'/>",
    ];
    let runs: Vec<_> = bodies
        .iter()
        .map(|body| {
            let file = format!(
                "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'>{body}</svg>"
            );
            std::thread::spawn(move || {
                let started = std::time::Instant::now();
                let result = worker().convert(Format::Svg, file.as_bytes());
                (result.map(|_| ()), started.elapsed())
            })
        })
        .collect();
    for (run, body) in runs.into_iter().zip(bodies) {
        let (result, took) = run.join().unwrap();
        assert!(
            took < central_picture::TIME + std::time::Duration::from_secs(3),
            "{body}: {took:?}"
        );
        assert!(
            matches!(result, Ok(()) | Err(Refusal::Failed | Refusal::Malformed)),
            "{body}: {result:?}"
        );
    }
    assert!(worker().convert(Format::Gif, &gif_of(32, 32, 1)).is_ok());
}

/// A stand-in worker that answers `answer` to anything.
#[cfg(unix)]
fn answering(name: &str, answer: &[u8]) -> Worker {
    let path = std::env::temp_dir().join(format!(
        "central-picture-answer-{}-{name}",
        std::process::id()
    ));
    std::fs::write(&path, answer).unwrap();
    let script = format!("cat > /dev/null; cat '{}'", path.display());
    Worker::program_with("/bin/sh", vec!["-c".into(), script.into()])
}

#[cfg(unix)]
#[test]
fn a_worker_s_answer_with_other_sizes_profiles_or_items_is_refused() {
    let gif = gif_of(64, 64, 1);
    let real = worker().convert(Format::Gif, &gif).unwrap();
    let frame = |avif: Vec<u8>| {
        central_picture::answer(&Ok(central_picture::Output {
            avif,
            png: real.png.clone(),
            motion: central_picture::Motion::Still,
        }))
    };
    // the real answer passes through a stand-in as it is
    assert!(
        answering("real", &frame(real.avif.clone()))
            .convert(Format::Gif, &gif)
            .is_ok()
    );
    let at = |kind: &[u8]| real.avif.windows(4).position(|w| w == kind).unwrap() + 4;
    let mut wide = real.avif.clone();
    let ispe = at(b"ispe");
    wide[ispe + 4..ispe + 8].copy_from_slice(&512_u32.to_be_bytes());
    // a colour that is not nclx, as an ICC profile's would be: the
    // still's pixi box renamed, its body no nclx
    let mut icc = real.avif.clone();
    let pixi = at(b"pixi");
    icc[pixi - 4..pixi].copy_from_slice(b"colr");
    let mut exif = real.avif.clone();
    let infe = at(b"av01");
    exif[infe - 4..infe].copy_from_slice(b"Exif");
    for (name, avif) in [("wide", wide), ("icc", icc), ("exif", exif)] {
        assert_eq!(
            answering(name, &frame(avif)).convert(Format::Gif, &gif),
            Err(Refusal::Failed),
            "{name}"
        );
    }
}
