//! Profile pictures on the site (`docs/accounts/profile-pictures.md`): the card on
//! the profile page, a picture in its circle, and the report form.
//!
//! The page opens the chosen file in the browser (`createImageBitmap` with
//! the file's own orientation, or an `<img>` from a `blob:` address for SVG
//! and whatever else the first way refuses), lets the person place a
//! square, and uploads a lossless square PNG of it: the photo's details
//! (place, camera, time) never leave the device. Where this browser will not
//! let the page read its own canvas (a hardened browser), or cannot open the
//! file, the file itself goes to Central, whose worker decodes it and keeps
//! its centred square; the page says so first.
//!
//! The picture is shown everywhere by its random key, as AVIF with a PNG
//! fallback that the browser chooses between.

use central_api::picture::{
    FiledReport, MAX_REPORT_NOTE, Picture, PictureKey, PictureNotice, PictureReason,
    PictureRequest, UploadBlock, key_hex, valid_note,
};
use central_api::social::{SocialRequest, SocialResponse};
use central_api::wire::{Request, Response};
use leptos::prelude::*;

use super::account::when;
use super::central::{Failure, call};
use super::chat::glyph;
use crate::words::{self, Lang};

/// The largest file the page opens. Only the person's own device is at
/// stake: what is sent is the square.
const MAX_FILE: f64 = 25.0 * 1024.0 * 1024.0;
/// The longest side the page lets the browser decode, read from the file's
/// own header first where the page can.
const MAX_SIDE: u32 = 16_384;
/// The preview's side in canvas pixels.
const PREVIEW: u32 = 256;

/// A picture's address on this site.
#[must_use]
pub fn url(key: &PictureKey, avif: bool) -> String {
    format!(
        "/api/v1/pictures/{}.{}",
        key_hex(key),
        if avif { "avif" } else { "png" }
    )
}

/// The address of a moving picture's AVIF image sequence on this site.
#[must_use]
pub fn sequence_url(key: &PictureKey) -> String {
    format!("/api/v1/pictures/{}.sequence.avif", key_hex(key))
}

/// The picture of `key`, which the browser takes as AVIF or else as PNG.
/// One that `moving` plays its sequence, unless the person asked their
/// system for less motion: then its still, the first frame, stands.
pub fn face(key: &PictureKey, moving: bool, alt: String) -> impl IntoView + use<> {
    let sequence = moving.then(|| {
        view! { <source type="image/avif" media="(prefers-reduced-motion: no-preference)" srcset=sequence_url(key) /> }
    });
    view! {
        <picture class="face">
            {sequence}
            <source type="image/avif" srcset=url(key, true) />
            <img src=url(key, false) alt=alt loading="lazy" decoding="async" width="256" height="256" />
        </picture>
    }
}

/// The picture keys of the tags a page shows, by tag, and whether each
/// moves: given by the messenger, read by every avatar inside it.
#[derive(Clone, Copy)]
pub struct Keys(RwSignal<std::collections::BTreeMap<u32, (PictureKey, bool)>>);

impl Keys {
    /// Empty keys for the island's own avatars.
    pub fn provide() -> Keys {
        let keys = Keys(RwSignal::new(std::collections::BTreeMap::new()));
        provide_context(keys);
        keys
    }

    /// Reads the keys of `tags` (at most 300) from Central; keeps the old
    /// ones where the answer does not come.
    pub fn read(self, mut tags: Vec<u32>) {
        tags.sort_unstable();
        tags.dedup();
        tags.truncate(central_api::picture::MAX_PICTURE_TAGS);
        leptos::task::spawn_local(async move {
            let asked = Request::Social {
                request: SocialRequest::Pictures { tags },
            };
            if let Ok(Response::Social {
                response: SocialResponse::Pictures { pictures },
            }) = call(&asked).await
            {
                let found = pictures
                    .into_iter()
                    .map(|p| (p.tag, (p.key, p.moving)))
                    .collect();
                if self.0.with_untracked(|held| *held != found) {
                    self.0.set(found);
                }
            }
        });
    }
}

/// The picture key of `tag` in the page's keys, read reactively.
#[must_use]
pub fn key_of(tag: u32) -> Option<PictureKey> {
    face_of(tag).map(|(key, _)| key)
}

/// The picture key of `tag` and whether it moves, read reactively.
#[must_use]
pub fn face_of(tag: u32) -> Option<(PictureKey, bool)> {
    use_context::<Keys>().and_then(|keys| keys.0.with(|held| held.get(&tag).copied()))
}

/// Where the square is: its left and top edge in the rotated preview's
/// pixels, how far it is zoomed in (1 is the largest square the picture
/// holds), and clockwise quarter-turn rotation (`0..=3`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    width: f64,
    height: f64,
    x: f64,
    y: f64,
    zoom: f64,
    rotation_quads: u8,
}

/// How far the page lets the person zoom in.
const MAX_ZOOM: f64 = 8.0;

impl Crop {
    /// The largest centred square of a `width` × `height` picture.
    #[must_use]
    pub fn new(width: f64, height: f64) -> Self {
        let width = width.max(1.0);
        let height = height.max(1.0);
        let side = width.min(height);
        Crop {
            width,
            height,
            x: (width - side) / 2.0,
            y: (height - side) / 2.0,
            zoom: 1.0,
            rotation_quads: 0,
        }
    }

    /// Dimensions `(width, height)` after applying the current quarter-turn
    /// rotation.
    #[must_use]
    pub fn effective_size(&self) -> (f64, f64) {
        if self.rotation_quads.is_multiple_of(2) {
            (self.width, self.height)
        } else {
            (self.height, self.width)
        }
    }

    /// Clockwise quarter-turns (`0..=3`).
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn rotation_quads(&self) -> u8 {
        self.rotation_quads % 4
    }

    /// The square's side in the picture's pixels.
    #[must_use]
    pub fn side(&self) -> f64 {
        let (eff_w, eff_h) = self.effective_size();
        eff_w.min(eff_h) / self.zoom
    }

    fn clamped(mut self) -> Self {
        self.rotation_quads %= 4;
        self.zoom = self.zoom.clamp(1.0, MAX_ZOOM);
        let (eff_w, eff_h) = self.effective_size();
        let side = self.side();
        self.x = self.x.clamp(0.0, (eff_w - side).max(0.0));
        self.y = self.y.clamp(0.0, (eff_h - side).max(0.0));
        self
    }

    fn rotated(mut self, step_cw: u8) -> Self {
        let (old_w, old_h) = self.effective_size();
        let side = self.side();
        let cx = self.x + side / 2.0;
        let cy = self.y + side / 2.0;
        let step = step_cw % 4;
        let (rx, ry) = match step {
            1 => (old_h - cy, cx),
            2 => (old_w - cx, old_h - cy),
            3 => (cy, old_w - cx),
            _ => (cx, cy),
        };
        self.rotation_quads = (self.rotation_quads + step) % 4;
        self.x = rx - side / 2.0;
        self.y = ry - side / 2.0;
        self.clamped()
    }

    /// Rotated 90° counter-clockwise, keeping the crop centred on the same detail.
    #[must_use]
    pub fn rotated_left(self) -> Self {
        self.rotated(3)
    }

    /// Rotated 90° clockwise, keeping the crop centred on the same detail.
    #[must_use]
    pub fn rotated_right(self) -> Self {
        self.rotated(1)
    }

    /// Moved by a share of its own side (the arrow keys: 5 %, with Shift 25 %).
    #[must_use]
    pub fn moved(mut self, right: f64, down: f64) -> Self {
        let side = self.side();
        self.x += right * side;
        self.y += down * side;
        self.clamped()
    }

    /// Dragged by a pointer: the picture follows it, so the square moves
    /// the other way, `dx` and `dy` in display pixels of a preview `shown`
    /// pixels wide.
    #[must_use]
    pub fn dragged(self, from: Crop, dx: f64, dy: f64, shown: f64) -> Self {
        let scale = from.side() / shown.max(1.0);
        Crop {
            x: from.x - dx * scale,
            y: from.y - dy * scale,
            ..self
        }
        .clamped()
    }

    /// Zoomed to `zoom` around its own centre.
    #[must_use]
    pub fn zoomed(mut self, zoom: f64) -> Self {
        let centre = (self.x + self.side() / 2.0, self.y + self.side() / 2.0);
        self.zoom = zoom.clamp(1.0, MAX_ZOOM);
        let side = self.side();
        self.x = centre.0 - side / 2.0;
        self.y = centre.1 - side / 2.0;
        self.clamped()
    }

    /// Zoomed relative to the current zoom (`delta` added and clamped).
    #[must_use]
    pub fn zoomed_by(self, delta: f64) -> Self {
        self.zoomed(self.zoom + delta)
    }

    /// Resets position, zoom and rotation to the initial centred square.
    #[must_use]
    pub fn reset(self) -> Self {
        Self::new(self.width, self.height)
    }

    /// Source square `(sx, sy, side)` in the original unrotated image pixels.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn source_rect(&self) -> (f64, f64, f64) {
        let side = self.side();
        let (sx, sy) = match self.rotation_quads % 4 {
            1 => (self.y, self.height - self.x - side),
            2 => (self.width - self.x - side, self.height - self.y - side),
            3 => (self.width - self.y - side, self.x),
            _ => (self.x, self.y),
        };
        (
            sx.clamp(0.0, (self.width - side).max(0.0)),
            sy.clamp(0.0, (self.height - side).max(0.0)),
            side,
        )
    }

    /// The side of the PNG the page sends: the square's own, from 256 to
    /// 512 pixels.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn out(&self) -> u32 {
        // the bound keeps the cast exact
        let side = self.side().round().clamp(256.0, 512.0);
        if side >= 512.0 {
            512
        } else if side <= 256.0 {
            256
        } else {
            (256..=512).find(|n| f64::from(*n) >= side).unwrap_or(512)
        }
    }

    /// Where the square is, for the live region: its centre in per cent of
    /// the rotated picture, and the zoom in per cent.
    #[must_use]
    pub fn spoken(&self) -> (u32, u32, u32) {
        let percent = |part: f64, whole: f64| {
            let value = (part / whole * 100.0).round().clamp(0.0, 100.0);
            (0..=100).find(|n| f64::from(*n) >= value).unwrap_or(100)
        };
        let (eff_w, eff_h) = self.effective_size();
        let side = self.side();
        (
            percent(self.x + side / 2.0, eff_w),
            percent(self.y + side / 2.0, eff_h),
            (100..=800)
                .find(|n| f64::from(*n) >= (self.zoom * 100.0).round())
                .unwrap_or(800),
        )
    }
}

/// The sides a file's header claims, where the page can read them: PNG,
/// GIF, JPEG, WebP and BMP. `None` for others and for a header it cannot
/// read; the browser's own limits apply to those.
#[must_use]
pub fn claimed(head: &[u8]) -> Option<(u32, u32)> {
    let be32 = |at: usize| Some(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?));
    let le16 = |at: usize| {
        Some(u32::from(u16::from_le_bytes(
            head.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    let be16 = |at: usize| {
        Some(u32::from(u16::from_be_bytes(
            head.get(at..at + 2)?.try_into().ok()?,
        )))
    };
    if head.starts_with(b"\x89PNG\r\n\x1a\n") && head.get(12..16) == Some(b"IHDR") {
        return Some((be32(16)?, be32(20)?));
    }
    if head.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if head.starts_with(b"BM") {
        let width = i32::from_le_bytes(head.get(18..22)?.try_into().ok()?);
        let height = i32::from_le_bytes(head.get(22..26)?.try_into().ok()?);
        return Some((width.unsigned_abs(), height.unsigned_abs()));
    }
    if head.len() >= 30 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return match &head[12..16] {
            b"VP8X" => {
                let three =
                    |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], 0]) + 1;
                Some((three(24), three(27)))
            }
            b"VP8L" => {
                let bits = u32::from_le_bytes(head.get(21..25)?.try_into().ok()?);
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le16(26)? & 0x3fff, le16(28)? & 0x3fff)),
            _ => None,
        };
    }
    if head.starts_with(&[0xff, 0xd8]) {
        let mut at = 2;
        while at + 9 < head.len() {
            if head[at] != 0xff {
                return None;
            }
            let marker = head[at + 1];
            if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
                return Some((be16(at + 7)?, be16(at + 5)?));
            }
            at += 2 + usize::try_from(be16(at + 2)?).ok()?;
        }
    }
    None
}

/// Whether a file's first bytes show an animation: an APNG's `acTL`
/// before its image data, a WebP's animation flag, or a second image in a
/// GIF. An animation goes to Central as it is (proposal §0.4): a canvas
/// holds one frame.
#[must_use]
pub fn moving(head: &[u8]) -> bool {
    let be32 = |at: usize| -> Option<usize> {
        usize::try_from(u32::from_be_bytes(head.get(at..at + 4)?.try_into().ok()?)).ok()
    };
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut at = 8;
        while let (Some(length), Some(kind)) = (be32(at), head.get(at + 4..at + 8)) {
            match kind {
                b"acTL" => return true,
                b"IDAT" => return false,
                _ => match at.checked_add(12).and_then(|a| a.checked_add(length)) {
                    Some(next) => at = next,
                    None => return false,
                },
            }
        }
        return false;
    }
    if head.len() > 20
        && &head[..4] == b"RIFF"
        && &head[8..12] == b"WEBP"
        && &head[12..16] == b"VP8X"
    {
        return head[20] & 0x02 != 0;
    }
    if head.starts_with(b"GIF8") {
        return gif_images(head) >= 2;
    }
    false
}

/// How many images a GIF's first bytes hold, up to two.
fn gif_images(head: &[u8]) -> usize {
    let mut at = 13;
    if head.get(10).is_some_and(|flags| flags & 0x80 != 0) {
        at += 3 << ((head[10] & 7) + 1);
    }
    let mut images = 0;
    // sub-blocks: a length byte, that many bytes, until a zero length
    let skip_blocks = |mut at: usize| -> Option<usize> {
        loop {
            let length = usize::from(*head.get(at)?);
            at += 1 + length;
            if length == 0 {
                return Some(at);
            }
        }
    };
    while images < 2 {
        match head.get(at) {
            Some(0x21) => match skip_blocks(at + 2) {
                Some(next) => at = next,
                None => break,
            },
            Some(0x2c) => {
                images += 1;
                let Some(&flags) = head.get(at + 9) else {
                    break;
                };
                let mut next = at + 10;
                if flags & 0x80 != 0 {
                    next += 3 << ((flags & 7) + 1);
                }
                match skip_blocks(next + 1) {
                    Some(after) => at = after,
                    None => break,
                }
            }
            _ => break,
        }
    }
    images
}

/// Why a picture was not taken, as the page says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The browser could not open the file as a picture.
    Open,
    /// Larger than [`MAX_FILE`].
    Large,
    /// A side longer than [`MAX_SIDE`].
    Huge,
    /// Central refused the picture, with its reason's name.
    Refused(&'static str),
    /// An administrator's block.
    Blocked,
    /// The account's budget is spent.
    Busy,
    /// The session ended.
    SignedOut,
    /// Central is unavailable for this upload.
    Unavailable,
    /// Anything else.
    Failed,
}

/// What the page checks of a file before the browser decodes it: its
/// size, and the sides its header claims where the page can read them.
fn checked(size: f64, head: &[u8]) -> Result<(), Trouble> {
    if size > MAX_FILE {
        return Err(Trouble::Large);
    }
    match claimed(head) {
        Some((width, height)) if width > MAX_SIDE || height > MAX_SIDE => Err(Trouble::Huge),
        _ => Ok(()),
    }
}

fn trouble_text(lang: Lang, trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Open => words::picture_error_open(lang),
        Trouble::Large => words::picture_error_large(lang),
        Trouble::Huge | Trouble::Refused("too_many_pixels") => words::picture_error_huge(lang),
        Trouble::Refused("unsupported") => words::picture_error_unsupported(lang),
        Trouble::Refused("wrong_type") => words::picture_error_wrong_type(lang),
        Trouble::Refused("too_large") => words::picture_error_too_large(lang),
        Trouble::Refused("too_small") => words::picture_error_too_small(lang),
        Trouble::Refused("malformed") => words::picture_error_malformed(lang),
        Trouble::Blocked => words::picture_error_blocked(lang),
        Trouble::Busy => words::picture_error_busy(lang),
        Trouble::SignedOut => words::account_signed_out(lang),
        Trouble::Unavailable => words::error_unavailable(lang),
        Trouble::Refused(_) | Trouble::Failed => words::picture_error_failed(lang),
    }
}

/// The name Central gives a refusal, from its 422 or 403 answer.
fn refusal(text: &str) -> Option<&'static str> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = value.get("refusal")?.as_str()?;
    [
        "unsupported",
        "wrong_type",
        "too_large",
        "too_many_pixels",
        "too_small",
        "malformed",
        "failed",
        "blocked",
    ]
    .into_iter()
    .find(|known| *known == name)
}

/// Central's answer to a group picture upload (`PUT /api/v1/groups/{group}/picture`).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupPictureAnswer {
    key: String,
    moving: bool,
}

fn answered_group(status: u16, text: &str) -> Result<(PictureKey, bool), Trouble> {
    match status {
        200 => {
            let answer: GroupPictureAnswer =
                serde_json::from_str(text).map_err(|_| Trouble::Failed)?;
            let key = crate::data::id_from_hex(&answer.key).ok_or(Trouble::Failed)?;
            Ok((key, answer.moving))
        }
        403 if refusal(text) == Some("blocked") => Err(Trouble::Blocked),
        413 => Err(Trouble::Refused("too_large")),
        415 => Err(Trouble::Refused("unsupported")),
        422 => Err(refusal(text).map_or(Trouble::Failed, Trouble::Refused)),
        401 => Err(Trouble::SignedOut),
        429 => Err(Trouble::Busy),
        500..=599 => Err(Trouble::Unavailable),
        _ => Err(Trouble::Failed),
    }
}

/// Central's answer to an upload.
fn answered(status: u16, text: &str) -> Result<Own, Trouble> {
    match status {
        200 => match serde_json::from_str(text) {
            Ok(Response::MyPicture {
                picture,
                notice,
                block,
            }) => Ok(Own {
                picture,
                notice,
                block,
            }),
            _ => Err(Trouble::Failed),
        },
        403 if refusal(text) == Some("blocked") => Err(Trouble::Blocked),
        413 => Err(Trouble::Refused("too_large")),
        415 => Err(Trouble::Refused("unsupported")),
        422 => Err(refusal(text).map_or(Trouble::Failed, Trouble::Refused)),
        401 => Err(Trouble::SignedOut),
        429 => Err(Trouble::Busy),
        500..=599 => Err(Trouble::Unavailable),
        _ => Err(Trouble::Failed),
    }
}

/// The account's own picture, notice and block.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Own {
    picture: Option<Picture>,
    notice: Option<PictureNotice>,
    block: Option<UploadBlock>,
}

async fn mine() -> Result<Own, Trouble> {
    match call(&Request::Picture {
        request: PictureRequest::Mine,
    })
    .await
    {
        Ok(Response::MyPicture {
            picture,
            notice,
            block,
        }) => Ok(Own {
            picture,
            notice,
            block,
        }),
        Err(Failure::Rejected) => Err(Trouble::SignedOut),
        Err(Failure::Busy) => Err(Trouble::Busy),
        Ok(_) | Err(_) => Err(Trouble::Failed),
    }
}

/// What the export adds of pictures: the picture's facts and the reports
/// this account filed, each `None` where it could not be read.
pub async fn for_export() -> (Option<Picture>, Option<Vec<FiledReport>>) {
    let picture = mine().await.ok().and_then(|own| own.picture);
    let reports = match call(&Request::Picture {
        request: PictureRequest::Reports,
    })
    .await
    {
        Ok(Response::MyPictureReports { reports }) => Some(reports),
        _ => None,
    };
    (picture, reports)
}

/// The export's file with the picture's facts under `profile_picture` and
/// the reports filed under `picture_reports`.
#[must_use]
pub fn merged(
    file: &str,
    picture: Option<&Picture>,
    reports: Option<&[FiledReport]>,
) -> Option<String> {
    let mut value: serde_json::Value = serde_json::from_str(file).ok()?;
    let object = value.as_object_mut()?;
    if let Some(picture) = picture {
        object.insert(
            "profile_picture".into(),
            serde_json::to_value(picture).ok()?,
        );
    }
    if let Some(reports) = reports {
        object.insert(
            "picture_reports".into(),
            serde_json::to_value(reports).ok()?,
        );
    }
    serde_json::to_string_pretty(&value).ok()
}

/// A reason's words.
#[must_use]
pub fn reason_text(lang: Lang, reason: PictureReason) -> &'static str {
    match reason {
        PictureReason::Sexual => words::picture_reason_sexual(lang),
        PictureReason::Violence => words::picture_reason_violence(lang),
        PictureReason::Hate => words::picture_reason_hate(lang),
        PictureReason::Harassment => words::picture_reason_harassment(lang),
        PictureReason::Impersonation => words::picture_reason_impersonation(lang),
        PictureReason::Private => words::picture_reason_private(lang),
        PictureReason::Other => words::picture_reason_other(lang),
    }
}

fn notice_view(lang: Lang, own: &Own) -> Option<impl IntoView + use<>> {
    if own.notice.is_none() && own.block.is_none() {
        return None;
    }
    let notice = own.notice.clone().map(|notice| {
        let note = notice.note.clone().map(|note| view! { <p translate="no">{note}</p> });
        let contact = format!("/{}/contact", lang.code());
        view! {
            <p>{words::picture_notice(lang, &when(lang, notice.at), reason_text(lang, notice.reason))}</p>
            {note}
            <p>{crate::rich::rich(words::picture_notice_object(lang), move |tag| (tag == "contact").then(|| contact.clone()))}</p>
        }
    });
    let block = own.block.map(|block| match block {
        UploadBlock::Until { until } => {
            view! { <p id="picture-block">{words::picture_blocked_until(lang, &when(lang, until))}</p> }.into_any()
        }
        UploadBlock::UntilLifted => {
            view! { <p id="picture-block">{words::picture_blocked_lifted(lang)}</p> }.into_any()
        }
    });
    Some(view! { <div class="picture-notice" role="note">{notice}{block}</div> })
}

/// What the card shows below the current picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Idle,
    Opening,
    Editing,
    Saving,
    Removing,
}

/// How the chosen file goes to Central.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sending {
    /// The square the person placed, as a PNG.
    Square,
    /// The file itself, which this browser cannot open or read back.
    Original,
    /// The file itself, since it moves.
    Moving,
}

/// The card's signals. All of it is `Copy`, so every handler takes the whole.
#[derive(Clone, Copy)]
struct Card {
    lang: Lang,
    own: RwSignal<Option<Result<Own, Trouble>>>,
    step: RwSignal<Step>,
    busy: RwSignal<bool>,
    crop: RwSignal<Crop>,
    trouble: RwSignal<Option<Trouble>>,
    said: RwSignal<Option<&'static str>>,
    sending: RwSignal<Sending>,
    /// The last saved animation was kept as its still.
    kept_still: RwSignal<bool>,
    drag_over: RwSignal<bool>,
    dragging: StoredValue<Option<(f64, f64, Crop)>>,
    remembered: StoredValue<Option<(PictureKey, bool)>>,
    generation: RwSignal<u64>,
}

impl Card {
    fn reload(self) {
        self.generation
            .update(|value| *value = value.wrapping_add(1));
        let started = self.generation.get_untracked();
        let Some(stamp) = super::session::login_stamp() else {
            browser::remember(None);
            self.remembered.set_value(None);
            self.own.set(Some(Err(Trouble::SignedOut)));
            return;
        };
        leptos::task::spawn_local(async move {
            let own = mine().await;
            if self.generation.get_untracked() != started {
                return;
            }
            if super::session::login_stamp().as_deref() != Some(stamp.as_str()) {
                return;
            }
            match &own {
                Ok(own) => {
                    browser::remember(own.picture.as_ref());
                    self.remembered.set_value(
                        own.picture
                            .as_ref()
                            .map(|p| (p.key, p.sequence_bytes.is_some())),
                    );
                }
                Err(Trouble::SignedOut) => {
                    super::session::forget();
                    browser::remember(None);
                    self.remembered.set_value(None);
                }
                Err(_) => {}
            }
            self.own.set(Some(own));
        });
    }

    fn begin_open(
        self,
        task: impl std::future::Future<Output = Result<Option<OpenedPicture>, Trouble>> + 'static,
    ) {
        let prior = self.step.get_untracked();
        self.trouble.set(None);
        self.said.set(None);
        self.step.set(Step::Opening);
        leptos::task::spawn_local(async move {
            match task.await {
                Ok(Some((width, height, sending))) => {
                    self.crop.set(Crop::new(width, height));
                    self.sending.set(sending);
                    self.step.set(Step::Editing);
                    super::focus::after_render("#picture-preview");
                }
                Ok(None) => {
                    self.step.set(prior);
                }
                Err(problem) => {
                    self.trouble.set(Some(problem));
                    self.step.set(Step::Idle);
                }
            }
        });
    }

    fn choose(self) {
        self.begin_open(browser::open());
    }

    fn drop_file(self, event: &leptos::ev::DragEvent) {
        let blocked = self
            .own
            .with_untracked(|o| matches!(o, Some(Ok(own)) if own.block.is_some()));
        if blocked {
            return;
        }
        let dropped = browser::dropped(event);
        self.begin_open(browser::open_dropped(dropped));
    }

    fn save(self) {
        if self.step.get_untracked() == Step::Saving || self.busy.get_untracked() {
            return;
        }
        self.step.set(Step::Saving);
        self.busy.set(true);
        self.trouble.set(None);
        self.kept_still.set(false);
        let moving = self.sending.get_untracked() == Sending::Moving;
        leptos::task::spawn_local(async move {
            match browser::upload(self.crop.get_untracked()).await {
                Ok(stored) => {
                    browser::close();
                    let sequence = stored
                        .picture
                        .as_ref()
                        .and_then(|picture| picture.sequence_bytes);
                    self.kept_still.set(moving && sequence.is_none());
                    browser::remember(stored.picture.as_ref());
                    self.remembered.set_value(
                        stored
                            .picture
                            .as_ref()
                            .map(|p| (p.key, p.sequence_bytes.is_some())),
                    );
                    self.own.set(Some(Ok(stored)));
                    self.said.set(Some(words::picture_saved(self.lang)));
                    self.step.set(Step::Idle);
                }
                Err(problem) => {
                    if problem == Trouble::SignedOut {
                        super::session::forget();
                        browser::remember(None);
                    }
                    self.trouble.set(Some(problem));
                    self.step.set(Step::Editing);
                }
            }
            self.busy.set(false);
        });
    }

    fn remove(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        leptos::task::spawn_local(async move {
            let done = call(&Request::Picture {
                request: PictureRequest::Remove,
            })
            .await;
            self.busy.set(false);
            self.step.set(Step::Idle);
            match done {
                Ok(_) => {
                    self.said.set(Some(words::picture_removed(self.lang)));
                    self.reload();
                }
                Err(Failure::Rejected) => {
                    super::session::forget();
                    browser::remember(None);
                    self.trouble.set(Some(Trouble::SignedOut));
                }
                Err(_) => self.trouble.set(Some(Trouble::Failed)),
            }
        });
    }

    fn key(self, event: &leptos::ev::KeyboardEvent) {
        if self.sending.get_untracked() != Sending::Square {
            return;
        }
        let far = if event.shift_key() { 0.25 } else { 0.05 };
        let moved = match event.key().as_str() {
            "ArrowLeft" => Some((-far, 0.0)),
            "ArrowRight" => Some((far, 0.0)),
            "ArrowUp" => Some((0.0, -far)),
            "ArrowDown" => Some((0.0, far)),
            _ => None,
        };
        if let Some((right, down)) = moved {
            event.prevent_default();
            self.crop.update(|c| *c = c.moved(right, down));
        }
    }

    fn press(self, event: &leptos::ev::PointerEvent) {
        if self.sending.get_untracked() != Sending::Square {
            return;
        }
        let at = (f64::from(event.client_x()), f64::from(event.client_y()));
        self.dragging
            .set_value(Some((at.0, at.1, self.crop.get_untracked())));
        browser::capture(event.pointer_id());
    }

    fn drag(self, event: &leptos::ev::PointerEvent) {
        if let Some((x0, y0, from)) = self.dragging.get_value() {
            let dx = f64::from(event.client_x()) - x0;
            let dy = f64::from(event.client_y()) - y0;
            self.crop
                .update(|c| *c = c.dragged(from, dx, dy, browser::shown()));
        }
    }

    fn dropzone_view(
        self,
        display_name: String,
        handle: String,
        rank: Signal<Option<central_api::ranked::Rank>>,
    ) -> impl IntoView {
        let (lang, step) = (self.lang, self.step);
        let loaded = move || self.own.with(|o| matches!(o, Some(Ok(_))));
        let blocked = move || {
            self.own
                .with(|o| matches!(o, Some(Ok(own)) if own.block.is_some()))
        };
        let current_pic = move || {
            self.own.with(|o| match o {
                None | Some(Err(_)) => self.remembered.get_value(),
                Some(Ok(own)) => own
                    .picture
                    .as_ref()
                    .map(|p| (p.key, p.sequence_bytes.is_some())),
            })
        };
        let has_picture = move || current_pic().is_some();
        let file_input = NodeRef::<leptos::html::Input>::new();
        view! {
            <div
                class="picture-dropzone"
                class:is-dragover=move || self.drag_over.get()
                on:dragenter=move |ev| {
                    ev.prevent_default();
                    self.drag_over.set(true);
                }
                on:dragover=move |ev| {
                    ev.prevent_default();
                    self.drag_over.set(true);
                }
                on:dragleave=move |_| self.drag_over.set(false)
                on:drop=move |ev| {
                    ev.prevent_default();
                    self.drag_over.set(false);
                    self.drop_file(&ev);
                }
            >
                <div
                    class="picture-avatar-slot"
                    role="img"
                    aria-label=move || if has_picture() { words::picture_current(lang) } else { words::picture_none(lang) }
                >
                    {move || super::ui::rank_avatar::rank_avatar(
                        display_name.clone(),
                        &handle,
                        current_pic(),
                        rank.get(),
                        super::ui::rank_avatar::AvatarSize::Large,
                    )}
                </div>
                <div class="actions" hidden=move || step.get() != Step::Idle>
                    <button
                        type="button"
                        class="button"
                        hidden=blocked
                        disabled=move || !loaded()
                        title=words::picture_choose(lang)
                        aria-label=words::picture_choose(lang)
                        on:click=move |_| {
                            if let Some(el) = file_input.get_untracked() {
                                el.click();
                            }
                        }
                    >
                        {glyph::glyph(glyph::UPLOAD)}
                        <span>{words::picture_choose(lang)}</span>
                    </button>
                    <button
                        type="button"
                        class="button button-ghost"
                        hidden=move || !has_picture()
                        disabled=move || !loaded()
                        title=words::picture_remove(lang)
                        aria-label=words::picture_remove(lang)
                        on:click=move |_| step.set(Step::Removing)
                    >
                        {glyph::glyph(glyph::TRASH_2)}
                        <span>{words::picture_remove(lang)}</span>
                    </button>
                </div>
                <p class="meta">{words::picture_drop_hint(lang)}</p>
                <input
                    id="picture-file"
                    node_ref=file_input
                    type="file"
                    hidden=true
                    accept="image/*"
                    disabled=move || !loaded() || blocked()
                    aria-label=words::picture_choose(lang)
                    on:change=move |_| self.choose()
                />
                <p class="hint">{words::picture_choose_hint(lang)}</p>
            </div>
        }
    }

    fn side_view(
        self,
        display_name: String,
        handle: String,
        rank: Signal<Option<central_api::ranked::Rank>>,
    ) -> AnyView {
        let (lang, step) = (self.lang, self.step);
        let error_text = move || {
            self.trouble.get().or_else(|| {
                self.own.with(|o| match o {
                    Some(Err(problem)) => Some(*problem),
                    _ => None,
                })
            })
        };
        view! {
            <div class="picture-block picture-side" aria-labelledby="picture-title">
                <h3 id="picture-title">{words::picture_title(lang)}</h3>
                <p class="meta">{words::picture_who_sees(lang)}</p>
                {self.dropzone_view(display_name, handle, rank)}
                <Show when=move || self.kept_still.get()>
                    <p class="meta" id="picture-kept-still" role="status">{words::picture_kept_still(lang)}</p>
                </Show>
                {move || self.own.with(|o| match o {
                    Some(Ok(own)) => notice_view(lang, own),
                    _ => None,
                })}
                <Show when=move || step.get() == Step::Opening>
                    <p class="meta" role="status">{words::picture_opening(lang)}</p>
                </Show>
                <p class="error" role="alert">{move || error_text().map(|t| trouble_text(lang, t))}</p>
                <p class="meta" role="status">{move || self.said.get()}</p>
            </div>
        }
        .into_any()
    }

    fn editor_wrap(self) -> AnyView {
        let (lang, step) = (self.lang, self.step);
        view! {
            <Show when=move || matches!(step.get(), Step::Editing | Step::Saving | Step::Removing)>
                <div class="picture-editor-wrap">
                    <Show when=move || step.get() == Step::Removing>
                        <div class="confirm" role="group" aria-labelledby="picture-remove-ask">
                            <p id="picture-remove-ask">{words::picture_remove_confirm(lang)}</p>
                            <div class="actions">
                                <button type="button" class="button danger"
                                    title=words::picture_remove_yes(lang)
                                    aria-disabled=move || self.busy.get().then_some("true")
                                    on:click=move |_| self.remove()>
                                    {glyph::glyph(glyph::TRASH_2)}
                                    <span>{words::picture_remove_yes(lang)}</span>
                                </button>
                                <button type="button" class="button button-ghost"
                                    title=words::picture_cancel(lang)
                                    on:click=move |_| step.set(Step::Idle)>
                                    <span>{words::picture_cancel(lang)}</span>
                                </button>
                            </div>
                        </div>
                    </Show>
                    <Show when=move || matches!(step.get(), Step::Editing | Step::Saving)>
                        {self.editor()}
                    </Show>
                </div>
            </Show>
        }
        .into_any()
    }

    fn editor(self) -> impl IntoView {
        let (lang, crop, step) = (self.lang, self.crop, self.step);
        let preview = NodeRef::<leptos::html::Canvas>::new();
        Effect::new(move |_| {
            let at = crop.get();
            if preview.get().is_some() {
                browser::draw(at);
            }
        });
        let zoom = move |event: leptos::ev::Event| {
            if let Ok(percent) = event_target_value(&event).parse::<f64>() {
                crop.update(|c| *c = c.zoomed(percent / 100.0));
            }
        };
        let position = move || {
            let (x, y, zoom) = crop.get().spoken();
            words::picture_position(lang, &x.to_string(), &y.to_string(), &zoom.to_string())
        };
        view! {
            <div class="picture-editor">
                <p>{words::picture_editor_lead(lang)}</p>
                <canvas id="picture-preview" class="picture-preview" width=PREVIEW height=PREVIEW tabindex="0"
                    node_ref=preview
                    role="img" aria-label=words::picture_preview(lang) aria-describedby="picture-position"
                    on:keydown=move |e| self.key(&e) on:pointerdown=move |e| self.press(&e)
                    on:pointermove=move |e| self.drag(&e)
                    on:pointerup=move |_| self.dragging.set_value(None)
                    on:pointercancel=move |_| self.dragging.set_value(None)></canvas>
                <p id="picture-position" class="meta" aria-live="polite">{position}</p>
                <div class="picture-toolbar" hidden=move || self.sending.get() != Sending::Square>
                    <button type="button" class="button button-ghost"
                        title=words::picture_zoom_out(lang) aria-label=words::picture_zoom_out(lang)
                        on:click=move |_| crop.update(|c| *c = c.zoomed_by(-0.25))>
                        {glyph::glyph(glyph::ZOOM_OUT)}
                    </button>
                    <label class="visually-hidden" for="picture-zoom">{words::picture_zoom(lang)}</label>
                    <input id="picture-zoom" type="range" min="100" max="800" step="10"
                        prop:value=move || crop.get().spoken().2.to_string() on:input=zoom />
                    <button type="button" class="button button-ghost"
                        title=words::picture_zoom_in(lang) aria-label=words::picture_zoom_in(lang)
                        on:click=move |_| crop.update(|c| *c = c.zoomed_by(0.25))>
                        {glyph::glyph(glyph::ZOOM_IN)}
                    </button>
                    <button type="button" class="button button-ghost"
                        title=words::picture_rotate_left(lang) aria-label=words::picture_rotate_left(lang)
                        on:click=move |_| crop.update(|c| *c = c.rotated_left())>
                        {glyph::glyph(glyph::ROTATE_CCW)}
                    </button>
                    <button type="button" class="button button-ghost"
                        title=words::picture_rotate_right(lang) aria-label=words::picture_rotate_right(lang)
                        on:click=move |_| crop.update(|c| *c = c.rotated_right())>
                        {glyph::glyph(glyph::ROTATE_CW)}
                    </button>
                    <button type="button" class="button button-ghost"
                        title=words::picture_reset_crop(lang) aria-label=words::picture_reset_crop(lang)
                        on:click=move |_| crop.update(|c| *c = c.reset())>
                        {glyph::glyph(glyph::REFRESH_CW)}
                    </button>
                </div>
                <Show when=move || self.sending.get() == Sending::Original>
                    <p class="meta" id="picture-original">{words::picture_original(lang)}</p>
                </Show>
                <Show when=move || self.sending.get() == Sending::Moving>
                    <p class="meta" id="picture-moving">{words::picture_moving(lang)}</p>
                </Show>
                <div class="actions">
                    <button type="button" class="button"
                        title=words::picture_save(lang)
                        aria-disabled=move || (step.get() == Step::Saving).then_some("true")
                        on:click=move |_| self.save()>
                        {glyph::glyph(glyph::CIRCLE_CHECK)}
                        <span>{move || if step.get() == Step::Saving { words::picture_saving(lang) } else { words::picture_save(lang) }}</span>
                    </button>
                    <button type="button" class="button button-ghost"
                        title=words::picture_cancel(lang)
                        on:click=move |_| { browser::close(); step.set(Step::Idle); }>
                        <span>{words::picture_cancel(lang)}</span>
                    </button>
                </div>
            </div>
        }
    }
}

/// Reads the cached `(key, is_animated)` picture tuple from the browser's
/// local session note so overview and profile avatars render immediately
/// without flashing initials while `mine()` is in flight.
#[must_use]
pub(super) fn remembered_tuple() -> Option<(PictureKey, bool)> {
    browser::remembered_picture()
}

/// Fetches the signed-in account's own picture `(key, is_animated)` tuple
/// for the overview's ranked avatar and caches the key for the header bar.
pub(super) async fn own_tuple() -> Option<(PictureKey, bool)> {
    let Ok(own) = mine().await else {
        return None;
    };
    browser::remember(own.picture.as_ref());
    own.picture.map(|p| (p.key, p.sequence_bytes.is_some()))
}

/// The profile page's picture pieces: the compact side column (ranked avatar,
/// dropzone, choose/remove controls) and the full-width editor/confirm drawer
/// placed below the identity grid so opening the cropper never shifts columns.
pub struct CardParts {
    /// Left-column ranked avatar, dropzone, and file controls.
    pub side: AnyView,
    /// Full-width crop/rotate editor and removal confirmation below the grid.
    pub editor: AnyView,
}

/// The profile page's picture block inside the unified identity section:
/// current ranked avatar, drag-and-drop / file picker, crop/rotate editor,
/// save, and remove.
#[must_use]
pub fn card(
    lang: Lang,
    display_name: String,
    handle: String,
    rank: Signal<Option<central_api::ranked::Rank>>,
) -> CardParts {
    let card = Card {
        lang,
        own: RwSignal::new(None),
        step: RwSignal::new(Step::Idle),
        busy: RwSignal::new(false),
        crop: RwSignal::new(Crop::new(1.0, 1.0)),
        trouble: RwSignal::new(None),
        said: RwSignal::new(None),
        sending: RwSignal::new(Sending::Square),
        kept_still: RwSignal::new(false),
        drag_over: RwSignal::new(false),
        dragging: StoredValue::new(None),
        remembered: StoredValue::new(browser::remembered_picture()),
        generation: RwSignal::new(0),
    };
    Effect::new(move |_| {
        card.reload();
        #[cfg(target_arch = "wasm32")]
        super::session::on_change(move || {
            browser::close();
            card.step.set(Step::Idle);
            card.busy.set(false);
            card.trouble.set(None);
            card.said.set(None);
            card.own.set(None);
            card.remembered.set_value(browser::remembered_picture());
            card.reload();
        });
    });
    on_cleanup(browser::close);
    CardParts {
        side: card.side_view(display_name, handle, rank),
        editor: card.editor_wrap(),
    }
}

const GROUP_FILE_ID: &str = "group-picture-file";
const GROUP_PREVIEW_ID: &str = "group-picture-preview";

#[derive(Clone, Copy)]
struct GroupCrop {
    lang: Lang,
    group_id: StoredValue<String>,
    step: RwSignal<Step>,
    crop: RwSignal<Crop>,
    sending: RwSignal<Sending>,
    trouble: RwSignal<Option<Trouble>>,
    said: RwSignal<Option<&'static str>>,
    dragging: StoredValue<Option<(f64, f64, Crop)>>,
    on_saved: Callback<()>,
    on_remove: Callback<()>,
}

impl GroupCrop {
    fn choose(self) {
        let prior = self.step.get_untracked();
        self.trouble.set(None);
        self.said.set(None);
        self.step.set(Step::Opening);
        leptos::task::spawn_local(async move {
            match browser::open_from(GROUP_FILE_ID).await {
                Ok(Some((width, height, sending))) => {
                    self.crop.set(Crop::new(width, height));
                    self.sending.set(sending);
                    self.step.set(Step::Editing);
                    super::focus::after_render("#group-picture-preview");
                }
                Ok(None) => self.step.set(prior),
                Err(problem) => {
                    self.trouble.set(Some(problem));
                    self.step.set(Step::Idle);
                }
            }
        });
    }

    fn save(self) {
        if self.step.get_untracked() == Step::Saving {
            return;
        }
        self.step.set(Step::Saving);
        self.trouble.set(None);
        self.said.set(None);
        let id = self.group_id.get_value();
        let crop = self.crop.get_untracked();
        leptos::task::spawn_local(async move {
            match browser::upload_group(&id, crop).await {
                Ok(_) => {
                    browser::close();
                    self.said
                        .set(Some(words::chat_group_picture_saved(self.lang)));
                    self.step.set(Step::Idle);
                    self.on_saved.run(());
                }
                Err(problem) => {
                    if problem == Trouble::SignedOut {
                        super::session::forget();
                    }
                    self.trouble.set(Some(problem));
                    self.step.set(Step::Editing);
                }
            }
        });
    }

    fn key(self, event: &leptos::ev::KeyboardEvent) {
        if self.sending.get_untracked() != Sending::Square {
            return;
        }
        let far = if event.shift_key() { 0.25 } else { 0.05 };
        let moved = match event.key().as_str() {
            "ArrowLeft" => Some((-far, 0.0)),
            "ArrowRight" => Some((far, 0.0)),
            "ArrowUp" => Some((0.0, -far)),
            "ArrowDown" => Some((0.0, far)),
            _ => None,
        };
        if let Some((right, down)) = moved {
            event.prevent_default();
            self.crop.update(|c| *c = c.moved(right, down));
        }
    }

    fn press(self, event: &leptos::ev::PointerEvent) {
        if self.sending.get_untracked() != Sending::Square {
            return;
        }
        let at = (f64::from(event.client_x()), f64::from(event.client_y()));
        self.dragging
            .set_value(Some((at.0, at.1, self.crop.get_untracked())));
        browser::capture_at(GROUP_PREVIEW_ID, event.pointer_id());
    }

    fn drag(self, event: &leptos::ev::PointerEvent) {
        if let Some((x0, y0, from)) = self.dragging.get_value() {
            let dx = f64::from(event.client_x()) - x0;
            let dy = f64::from(event.client_y()) - y0;
            self.crop.update(|c| {
                *c = c.dragged(from, dx, dy, browser::shown_at(GROUP_PREVIEW_ID));
            });
        }
    }

    fn editor_view(self) -> impl IntoView {
        let (lang, crop, step) = (self.lang, self.crop, self.step);
        let preview = NodeRef::<leptos::html::Canvas>::new();
        Effect::new(move |_| {
            let at = crop.get();
            if preview.get().is_some() {
                browser::draw_into(GROUP_PREVIEW_ID, at);
            }
        });
        let zoom = move |event: leptos::ev::Event| {
            if let Ok(percent) = event_target_value(&event).parse::<f64>() {
                crop.update(|c| *c = c.zoomed(percent / 100.0));
            }
        };
        let position = move || {
            let (x, y, zoom) = crop.get().spoken();
            words::picture_position(lang, &x.to_string(), &y.to_string(), &zoom.to_string())
        };
        view! {
            <div class="group-crop-box">
                <canvas
                    id=GROUP_PREVIEW_ID
                    class="picture-preview"
                    width=PREVIEW
                    height=PREVIEW
                    tabindex="0"
                    node_ref=preview
                    role="img"
                    aria-label=words::chat_group_picture_preview(lang)
                    aria-describedby="group-picture-position"
                    on:keydown=move |e| self.key(&e)
                    on:pointerdown=move |e| self.press(&e)
                    on:pointermove=move |e| self.drag(&e)
                    on:pointerup=move |_| self.dragging.set_value(None)
                    on:pointercancel=move |_| self.dragging.set_value(None)
                ></canvas>
                <p
                    id="group-picture-position"
                    class="meta"
                    aria-live="polite"
                    hidden=move || self.sending.get() != Sending::Square
                >
                    {position}
                </p>
                <div class="picture-toolbar" hidden=move || self.sending.get() != Sending::Square>
                    <button type="button" class="button small quiet"
                        title=words::picture_zoom_out(lang) aria-label=words::picture_zoom_out(lang)
                        on:click=move |_| crop.update(|c| *c = c.zoomed_by(-0.25))>
                        {glyph::glyph(glyph::ZOOM_OUT)}
                    </button>
                    <label class="visually-hidden" for="group-picture-zoom">{words::picture_zoom(lang)}</label>
                    <input id="group-picture-zoom" type="range" min="100" max="800" step="10"
                        prop:value=move || crop.get().spoken().2.to_string() on:input=zoom />
                    <button type="button" class="button small quiet"
                        title=words::picture_zoom_in(lang) aria-label=words::picture_zoom_in(lang)
                        on:click=move |_| crop.update(|c| *c = c.zoomed_by(0.25))>
                        {glyph::glyph(glyph::ZOOM_IN)}
                    </button>
                    <button type="button" class="button small quiet"
                        title=words::picture_rotate_left(lang) aria-label=words::picture_rotate_left(lang)
                        on:click=move |_| crop.update(|c| *c = c.rotated_left())>
                        {glyph::glyph(glyph::ROTATE_CCW)}
                    </button>
                    <button type="button" class="button small quiet"
                        title=words::picture_rotate_right(lang) aria-label=words::picture_rotate_right(lang)
                        on:click=move |_| crop.update(|c| *c = c.rotated_right())>
                        {glyph::glyph(glyph::ROTATE_CW)}
                    </button>
                    <button type="button" class="button small quiet"
                        title=words::picture_reset_crop(lang) aria-label=words::picture_reset_crop(lang)
                        on:click=move |_| crop.update(|c| *c = c.reset())>
                        {glyph::glyph(glyph::REFRESH_CW)}
                    </button>
                </div>
                <Show when=move || self.sending.get() == Sending::Original>
                    <p class="meta">{words::picture_original(lang)}</p>
                </Show>
                <Show when=move || self.sending.get() == Sending::Moving>
                    <p class="meta">{words::picture_moving(lang)}</p>
                </Show>
                <div class="actions">
                    <button type="button" class="button small primary"
                        title=words::picture_save(lang)
                        aria-disabled=move || (step.get() == Step::Saving).then_some("true")
                        on:click=move |_| self.save()>
                        {glyph::glyph(glyph::CIRCLE_CHECK)}
                        <span>{move || if step.get() == Step::Saving { words::picture_saving(lang) } else { words::picture_save(lang) }}</span>
                    </button>
                    <button type="button" class="button small quiet"
                        title=words::picture_cancel(lang)
                        on:click=move |_| { browser::close(); step.set(Step::Idle); }>
                        <span>{words::picture_cancel(lang)}</span>
                    </button>
                </div>
            </div>
        }
    }
    fn remove_confirm(self) -> impl IntoView {
        let (lang, step) = (self.lang, self.step);
        view! {
            <Show when=move || step.get() == Step::Removing>
                <div class="ask" role="group" aria-label=words::chat_group_picture_remove(lang)>
                    <p>{words::chat_group_picture_remove_ask(lang)}</p>
                    <button
                        type="button"
                        class="button small danger"
                        on:click=move |_| {
                            step.set(Step::Idle);
                            self.on_remove.run(());
                        }
                    >
                        {words::chat_group_picture_remove(lang)}
                    </button>
                    <button
                        type="button"
                        class="button small quiet"
                        on:click=move |_| step.set(Step::Idle)
                    >
                        {words::picture_cancel(lang)}
                    </button>
                </div>
            </Show>
        }
    }
}

/// Compact inline group-picture uploader & square cropper for group admins
/// inside `.group-hero`.
#[must_use]
pub fn group_cropper(
    lang: Lang,
    group_id: String,
    has_picture: bool,
    on_saved: Callback<()>,
    on_remove: Callback<()>,
) -> AnyView {
    let ctl = GroupCrop {
        lang,
        group_id: StoredValue::new(group_id),
        step: RwSignal::new(Step::Idle),
        crop: RwSignal::new(Crop::new(1.0, 1.0)),
        sending: RwSignal::new(Sending::Square),
        trouble: RwSignal::new(None),
        said: RwSignal::new(None),
        dragging: StoredValue::new(None),
        on_saved,
        on_remove,
    };
    on_cleanup(browser::close);
    let step = ctl.step;
    let remove_btn = has_picture.then(|| {
        view! {
            <button
                type="button"
                class="button small danger"
                title=words::chat_group_picture_remove(lang)
                aria-label=words::chat_group_picture_remove(lang)
                on:click=move |_| step.set(Step::Removing)
            >
                {glyph::glyph(glyph::TRASH_2)}
                <span>{words::chat_group_picture_remove(lang)}</span>
            </button>
        }
    });
    let group_file_input = NodeRef::<leptos::html::Input>::new();
    view! {
        <div class="group-avatar-tools" hidden=move || step.get() != Step::Idle>
            <button
                type="button"
                class="button small quiet"
                title=words::chat_group_picture_change(lang)
                aria-label=words::chat_group_picture_change(lang)
                on:click=move |_| {
                    if let Some(el) = group_file_input.get_untracked() {
                        el.click();
                    }
                }
            >
                {glyph::glyph(glyph::CAMERA)}
                <span>{words::chat_group_picture_change(lang)}</span>
            </button>
            <input
                id=GROUP_FILE_ID
                node_ref=group_file_input
                type="file"
                hidden=true
                accept="image/*"
                aria-label=words::chat_group_picture(lang)
                on:change=move |_| ctl.choose()
            />
            {remove_btn}
        </div>
        <Show when=move || step.get() == Step::Opening>
            <p class="meta" role="status">{words::picture_opening(lang)}</p>
        </Show>
        {ctl.remove_confirm()}
        <Show when=move || matches!(step.get(), Step::Editing | Step::Saving)>
            {ctl.editor_view()}
        </Show>
        <p class="error" role="alert">
            {move || ctl.trouble.get().map(|t| {
                if t == Trouble::Failed {
                    words::chat_group_picture_failed(lang)
                } else {
                    trouble_text(lang, t)
                }
            })}
        </p>
        <p class="meta" role="status">{move || ctl.said.get()}</p>
    }
    .into_any()
}

/// The report form for the picture `key` of the account `tag`, opened by
/// its button. The person reported is never told who reported.
pub fn report(lang: Lang, tag: u32, key: PictureKey) -> impl IntoView {
    let open = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let reason = RwSignal::new(PictureReason::Other);
    let note = RwSignal::new(String::new());
    let said = RwSignal::new(None::<&'static str>);
    let failed = RwSignal::new(None::<&'static str>);
    let send = move |event: leptos::ev::SubmitEvent| {
        event.prevent_default();
        if busy.get_untracked() {
            return;
        }
        let typed = note.get_untracked();
        let note = (!typed.trim().is_empty()).then_some(typed);
        if note
            .as_deref()
            .is_some_and(|n| !valid_note(n, MAX_REPORT_NOTE))
        {
            failed.set(Some(words::picture_report_note_hint(lang)));
            return;
        }
        let request = Request::Social {
            request: SocialRequest::ReportPicture {
                tag,
                key,
                reason: reason.get_untracked(),
                note,
            },
        };
        busy.set(true);
        leptos::task::spawn_local(async move {
            match call(&request).await {
                Ok(Response::Social {
                    response: SocialResponse::Done,
                }) => {
                    open.set(false);
                    failed.set(None);
                    said.set(Some(words::picture_report_sent(lang)));
                }
                Err(Failure::Conflict) => failed.set(Some(words::picture_report_twice(lang))),
                Err(Failure::Busy) => failed.set(Some(words::picture_report_busy(lang))),
                Err(Failure::Rejected) => failed.set(Some(words::picture_report_gone(lang))),
                _ => failed.set(Some(words::picture_error_failed(lang))),
            }
            busy.set(false);
        });
    };
    let reasons = PictureReason::ALL
        .into_iter()
        .map(|r| view! { <option value=r.as_str()>{reason_text(lang, r)}</option> })
        .collect_view();
    let id = format!("picture-report-{tag}");
    let note_id = format!("{id}-note");
    let reason_id = format!("{id}-reason");
    view! {
        <div class="picture-report">
            <button type="button" class="button button-ghost" aria-expanded=move || open.get().to_string()
                on:click=move |_| { open.update(|o| *o = !*o); said.set(None); }>{words::picture_report(lang)}</button>
            <Show when=move || open.get()>
                <form class="form card" novalidate=true on:submit=send aria-label=words::picture_report_title(lang)>
                    <p>{words::picture_report_lead(lang)}</p>
                    <div class="field">
                        <label for=reason_id.clone()>{words::picture_report_reason(lang)}</label>
                        <select id=reason_id.clone() on:change=move |ev| {
                            if let Some(r) = PictureReason::parse(&event_target_value(&ev)) { reason.set(r) }
                        }>
                            {reasons.clone()}
                        </select>
                    </div>
                    <div class="field">
                        <label for=note_id.clone()>{words::picture_report_note(lang)}</label>
                        <textarea id=note_id.clone() maxlength="1000" rows="3"
                            on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                        <p class="hint">{words::picture_report_note_hint(lang)}</p>
                    </div>
                    <p class="error" role="alert">{move || failed.get()}</p>
                    <button type="submit" class="button" aria-disabled=move || busy.get().then_some("true")>{words::picture_report_send(lang)}</button>
                </form>
            </Show>
            <p class="meta" role="status">{move || said.get()}</p>
        </div>
    }
}

/// Dimensions and delivery mode of an opened picture file.
type OpenedPicture = (f64, f64, Sending);

/// The browser's half: opening the file, drawing the square, sending it.
#[cfg(target_arch = "wasm32")]
mod browser {
    use super::{
        Crop, MAX_SIDE, OpenedPicture, Own, PREVIEW, Sending, Trouble, answered, answered_group,
        checked, moving,
    };
    use leptos::prelude::*;
    use wasm_bindgen::{JsCast, JsValue, closure::Closure};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        Blob, CanvasRenderingContext2d, File, FileList, HtmlCanvasElement, HtmlImageElement,
        HtmlInputElement, ImageBitmap, ImageBitmapOptions, ImageOrientation, Url,
    };

    /// What the browser opened.
    enum Source {
        /// `createImageBitmap`, the file's orientation applied.
        Bitmap(ImageBitmap),
        /// An `<img>` of a `blob:` address, revoked once it is closed.
        Image(HtmlImageElement, String),
        /// Nothing this browser could open; the file goes to Central as it is.
        Unopened,
    }

    struct Opened {
        source: Source,
        file: File,
        readable: bool,
    }

    thread_local! {
        static OPENED: std::cell::RefCell<Option<Opened>> = const { std::cell::RefCell::new(None) };
    }

    fn element<T: JsCast>(id: &str) -> Option<T> {
        document().get_element_by_id(id)?.dyn_into().ok()
    }

    /// The media types Central takes as they are, for a file the page
    /// sends itself.
    fn accepted(kind: &str) -> Option<&'static str> {
        [
            "image/png",
            "image/jpeg",
            "image/gif",
            "image/webp",
            "image/avif",
            "image/svg+xml",
            "image/bmp",
            "image/x-icon",
            "image/vnd.microsoft.icon",
        ]
        .into_iter()
        .find(|known| *known == kind)
    }

    async fn head(file: &File) -> Vec<u8> {
        let Ok(part) = file.slice_with_i32_and_i32(0, 1_048_576) else {
            return Vec::new();
        };
        match JsFuture::from(part.array_buffer()).await {
            Ok(buffer) => js_sys::Uint8Array::new(&buffer).to_vec(),
            Err(_) => Vec::new(),
        }
    }

    async fn image(file: &File) -> Option<(HtmlImageElement, String)> {
        let address = Url::create_object_url_with_blob(file).ok()?;
        let image = HtmlImageElement::new().ok()?;
        let loaded = js_sys::Promise::new(&mut |resolve, reject| {
            image.set_onload(Some(&resolve));
            image.set_onerror(Some(&reject));
        });
        image.set_src(&address);
        if JsFuture::from(loaded).await.is_err() {
            let _ = Url::revoke_object_url(&address);
            return None;
        }
        Some((image, address))
    }

    /// Whether this browser lets the page read its own canvas: a drawn
    /// pattern must not read back as an empty canvas does (hardened
    /// browsers give a blank picture).
    fn readable() -> bool {
        let canvas = |paint: bool| -> Option<String> {
            let canvas: HtmlCanvasElement =
                document().create_element("canvas").ok()?.dyn_into().ok()?;
            canvas.set_width(4);
            canvas.set_height(4);
            let context: CanvasRenderingContext2d =
                canvas.get_context("2d").ok()??.dyn_into().ok()?;
            if paint {
                context.set_fill_style_str("#ff0000");
                context.fill_rect(0.0, 0.0, 2.0, 4.0);
                context.set_fill_style_str("#0000ff");
                context.fill_rect(2.0, 0.0, 2.0, 4.0);
            }
            canvas.to_data_url().ok()
        };
        matches!((canvas(true), canvas(false)), (Some(a), Some(b)) if a != b)
    }

    /// A dropped file extracted synchronously inside a drag-and-drop handler.
    pub struct Dropped(Option<File>);

    /// Extracts the first dropped file from `event` before leaving the event tick.
    pub fn dropped(event: &leptos::ev::DragEvent) -> Dropped {
        let file = js_sys::Reflect::get(event.as_ref(), &JsValue::from_str("dataTransfer"))
            .ok()
            .and_then(|dt| js_sys::Reflect::get(&dt, &JsValue::from_str("files")).ok())
            .and_then(|files| files.dyn_into::<FileList>().ok())
            .and_then(|list| list.get(0));
        Dropped(file)
    }

    /// Opens the chosen file from `input_id`: its sides, and how it will be sent.
    /// `Ok(None)` when the person closed the file dialog without a file.
    pub async fn open_from(input_id: &str) -> Result<Option<OpenedPicture>, Trouble> {
        let input: HtmlInputElement = element(input_id).ok_or(Trouble::Failed)?;
        let Some(file) = input.files().and_then(|files| files.get(0)) else {
            return Ok(None);
        };
        close();
        input.set_value("");
        open_file(file).await
    }

    /// Opens the chosen file: its sides, and how it will be sent.
    /// `Ok(None)` when the person closed the file dialog without a file.
    pub async fn open() -> Result<Option<OpenedPicture>, Trouble> {
        open_from("picture-file").await
    }

    /// Opens a file dropped onto the picture dropzone.
    pub async fn open_dropped(dropped: Dropped) -> Result<Option<OpenedPicture>, Trouble> {
        let Some(file) = dropped.0 else {
            return Ok(None);
        };
        close();
        open_file(file).await
    }

    async fn open_file(file: File) -> Result<Option<OpenedPicture>, Trouble> {
        let file_head = head(&file).await;
        checked(file.size(), &file_head)?;
        let moves = moving(&file_head);
        let options = ImageBitmapOptions::new();
        options.set_image_orientation(ImageOrientation::FromImage);
        let bitmap = match window()
            .create_image_bitmap_with_blob_and_image_bitmap_options(&file, &options)
        {
            Ok(promise) => JsFuture::from(promise)
                .await
                .ok()
                .and_then(|b| b.dyn_into::<ImageBitmap>().ok()),
            Err(_) => None,
        };
        let readable = readable() && !moves;
        let sending = match (moves, readable) {
            (true, _) => Sending::Moving,
            (false, true) => Sending::Square,
            (false, false) => Sending::Original,
        };
        let (source, width, height) = if let Some(bitmap) = bitmap {
            let (w, h) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
            (Source::Bitmap(bitmap), w, h)
        } else if let Some((image, address)) = image(&file).await {
            // An SVG without its own size is drawn at 512.
            let w = if image.natural_width() > 0 {
                f64::from(image.natural_width())
            } else {
                512.0
            };
            let h = if image.natural_height() > 0 {
                f64::from(image.natural_height())
            } else {
                512.0
            };
            (Source::Image(image, address), w, h)
        } else if accepted(&file.type_()).is_some() {
            // Central may still read what this browser cannot.
            OPENED.with(|o| {
                *o.borrow_mut() = Some(Opened {
                    source: Source::Unopened,
                    file,
                    readable: false,
                });
            });
            return Ok(Some((1.0, 1.0, Sending::Original)));
        } else {
            return Err(Trouble::Open);
        };
        if width > f64::from(MAX_SIDE) || height > f64::from(MAX_SIDE) {
            close_source(source);
            return Err(Trouble::Huge);
        }
        OPENED.with(|o| {
            *o.borrow_mut() = Some(Opened {
                source,
                file,
                readable,
            });
        });
        Ok(Some((width, height, sending)))
    }

    fn close_source(source: Source) {
        match source {
            Source::Bitmap(bitmap) => bitmap.close(),
            Source::Image(_, address) => {
                let _ = Url::revoke_object_url(&address);
            }
            Source::Unopened => {}
        }
    }

    /// Lets go of the opened file.
    pub fn close() {
        if let Some(opened) = OPENED.with(|o| o.borrow_mut().take()) {
            close_source(opened.source);
        }
    }

    /// Reads the account's remembered picture key and moving flag from the
    /// header's local note (`session::OWN`), so the profile and overview
    /// avatars keep their image immediately while `mine()` is in flight.
    pub fn remembered_picture() -> Option<(central_api::picture::PictureKey, bool)> {
        if !super::super::session::noted_picture() {
            return None;
        }
        let of = super::super::session::marker()?;
        let text = super::super::session::read(super::super::session::OWN)?;
        let held: serde_json::Value = serde_json::from_str(&text).ok()?;
        if held.get("of").and_then(serde_json::Value::as_str) != Some(of.as_str()) {
            return None;
        }
        let hex = held.get("key")?.as_str()?;
        let key = crate::data::id_from_hex(hex)?;
        let moving = held
            .get("moving")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        Some((key, moving))
    }

    /// Notes the account's own picture for the header: its key and whether
    /// it moves, or that there is none. `boot.js` draws the account link
    /// from the note, on this page at once.
    pub fn remember(picture: Option<&central_api::picture::Picture>) {
        let key = picture.map(|p| central_api::picture::key_hex(&p.key));
        super::super::session::note_picture(
            key.as_deref(),
            picture.is_some_and(|p| p.sequence_bytes.is_some()),
        );
    }

    fn paint(canvas: &HtmlCanvasElement, crop: Crop, side: f64) -> Option<()> {
        let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
        context.clear_rect(0.0, 0.0, side, side);
        let (sx, sy, square) = crop.source_rect();
        let quads = crop.rotation_quads();
        context.save();
        if quads != 0 {
            let half = side / 2.0;
            let _ = context.translate(half, half);
            let _ = context.rotate(f64::from(quads) * std::f64::consts::FRAC_PI_2);
            let _ = context.translate(-half, -half);
        }
        let drawn = OPENED.with(|o| {
            let opened = o.borrow();
            let opened = opened.as_ref()?;
            match &opened.source {
                Source::Bitmap(bitmap) => context
                    .draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                        bitmap, sx, sy, square, square, 0.0, 0.0, side, side,
                    )
                    .ok(),
                Source::Image(image, _) => context
                    .draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                        image, sx, sy, square, square, 0.0, 0.0, side, side,
                    )
                    .ok(),
                Source::Unopened => None,
            }
        });
        context.restore();
        drawn
    }

    /// Draws the square into canvas `canvas_id`. If `<Show>` has not mounted
    /// the canvas yet, schedules a `requestAnimationFrame` redraw.
    pub fn draw_into(canvas_id: &str, crop: Crop) {
        if let Some(canvas) = element::<HtmlCanvasElement>(canvas_id) {
            let _ = paint(&canvas, crop, f64::from(PREVIEW));
            return;
        }
        let id = canvas_id.to_owned();
        let later = Closure::once_into_js(move || {
            if let Some(canvas) = element::<HtmlCanvasElement>(&id) {
                let _ = paint(&canvas, crop, f64::from(PREVIEW));
            }
        });
        let _ = window().request_animation_frame(later.unchecked_ref());
    }

    /// Draws the square into the profile picture preview.
    pub fn draw(crop: Crop) {
        draw_into("picture-preview", crop);
    }

    /// The preview's width on screen, for dragging.
    pub fn shown_at(canvas_id: &str) -> f64 {
        element::<HtmlCanvasElement>(canvas_id)
            .map_or(f64::from(PREVIEW), |c| f64::from(c.client_width()))
    }

    /// The profile preview's width on screen, for dragging.
    pub fn shown() -> f64 {
        shown_at("picture-preview")
    }

    /// Keeps the pointer's moves on `canvas_id` while pressed.
    pub fn capture_at(canvas_id: &str, pointer: i32) {
        if let Some(canvas) = element::<HtmlCanvasElement>(canvas_id) {
            let _ = canvas.set_pointer_capture(pointer);
        }
    }

    /// Keeps the pointer's moves on the profile preview while pressed.
    pub fn capture(pointer: i32) {
        capture_at("picture-preview", pointer);
    }

    async fn png(crop: Crop) -> Option<Blob> {
        let canvas: HtmlCanvasElement =
            document().create_element("canvas").ok()?.dyn_into().ok()?;
        let side = crop.out();
        canvas.set_width(side);
        canvas.set_height(side);
        paint(&canvas, crop, f64::from(side))?;
        let made = js_sys::Promise::new(&mut |resolve, _| {
            let done = Closure::once_into_js(move |blob: JsValue| {
                let _ = resolve.call1(&JsValue::NULL, &blob);
            });
            let _ = canvas.to_blob_with_type(done.unchecked_ref(), "image/png");
        });
        JsFuture::from(made).await.ok()?.dyn_into().ok()
    }

    async fn prepared_blob(crop: Crop) -> Result<(Blob, String), Trouble> {
        let (readable, file) = OPENED
            .with(|o| {
                o.borrow()
                    .as_ref()
                    .map(|opened| (opened.readable, opened.file.clone()))
            })
            .ok_or(Trouble::Failed)?;
        if readable {
            Ok((
                png(crop).await.ok_or(Trouble::Failed)?,
                "image/png".to_owned(),
            ))
        } else {
            let kind = accepted(&file.type_()).ok_or(Trouble::Refused("unsupported"))?;
            Ok((file.into(), kind.to_owned()))
        }
    }

    /// Sends the square as a PNG, or, where the page cannot read its
    /// canvas or open the file, the file itself.
    pub async fn upload(crop: Crop) -> Result<Own, Trouble> {
        let (blob, kind) = prepared_blob(crop).await?;
        let (status, text) = super::super::net::put_blob("/api/v1/picture", &blob, &kind)
            .await
            .map_err(|_| Trouble::Failed)?;
        answered(status, &text)
    }

    /// Sends the cropped group picture to `PUT /api/v1/groups/{group_id}/picture`.
    pub async fn upload_group(
        group_id: &str,
        crop: Crop,
    ) -> Result<(central_api::picture::PictureKey, bool), Trouble> {
        let (blob, kind) = prepared_blob(crop).await?;
        let url = format!("/api/v1/groups/{group_id}/picture");
        let (status, text) = super::super::net::put_blob(&url, &blob, &kind)
            .await
            .map_err(|_| Trouble::Failed)?;
        answered_group(status, &text)
    }
}

/// On the server nothing is opened, drawn or sent.
#[cfg(not(target_arch = "wasm32"))]
mod browser {
    use super::{Crop, OpenedPicture, Own, Trouble};

    pub struct Dropped;

    pub fn dropped(_: &leptos::ev::DragEvent) -> Dropped {
        Dropped
    }

    pub fn open_dropped(_: Dropped) -> std::future::Ready<Result<Option<OpenedPicture>, Trouble>> {
        std::future::ready(Ok(None))
    }

    pub fn open_from(_: &str) -> std::future::Ready<Result<Option<OpenedPicture>, Trouble>> {
        std::future::ready(Ok(None))
    }

    /// The checks run as in the browser, on nothing; nothing is opened.
    pub fn open() -> std::future::Ready<Result<Option<OpenedPicture>, Trouble>> {
        let _ = super::moving(&[]);
        std::future::ready(super::checked(0.0, &[]).and(Err(Trouble::Open)))
    }
    pub fn close() {}
    pub fn remembered_picture() -> Option<(central_api::picture::PictureKey, bool)> {
        None
    }
    pub fn remember(_: Option<&central_api::picture::Picture>) {}
    pub fn draw_into(_: &str, _: Crop) {}
    pub fn draw(_: Crop) {}
    pub fn shown_at(_: &str) -> f64 {
        f64::from(super::PREVIEW)
    }
    pub fn shown() -> f64 {
        f64::from(super::PREVIEW)
    }
    pub fn capture_at(_: &str, _: i32) {}
    pub fn capture(_: i32) {}
    /// Nothing is sent; there is no answer to read.
    pub fn upload(_: Crop) -> std::future::Ready<Result<Own, Trouble>> {
        std::future::ready(super::answered(0, ""))
    }
    pub fn upload_group(
        _: &str,
        _: Crop,
    ) -> std::future::Ready<Result<(central_api::picture::PictureKey, bool), Trouble>> {
        std::future::ready(super::answered_group(0, ""))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_square_starts_centred_and_stays_inside() {
        let crop = Crop::new(400.0, 200.0);
        assert_eq!((crop.x, crop.y, crop.side()), (100.0, 0.0, 200.0));
        let far = crop.moved(10.0, 10.0);
        assert_eq!((far.x, far.y), (200.0, 0.0));
        let back = far.moved(-10.0, 0.0);
        assert_eq!(back.x, 0.0);
        let zoomed = Crop::new(400.0, 400.0).zoomed(2.0);
        assert_eq!((zoomed.x, zoomed.y, zoomed.side()), (100.0, 100.0, 200.0));
        assert_eq!(Crop::new(400.0, 400.0).zoomed(100.0).zoom, MAX_ZOOM);
        assert_eq!(Crop::new(400.0, 400.0).zoomed(0.1).zoom, 1.0);
        // dragging right moves the picture right: the square left
        let start = Crop::new(800.0, 400.0);
        let dragged = start.dragged(start, 50.0, 0.0, 200.0);
        assert_eq!(dragged.x, 200.0 - 100.0);
        assert_eq!(start.spoken(), (50, 50, 100));
    }

    #[test]
    fn rotation_and_source_rect_stay_in_bounds() {
        let start = Crop::new(800.0, 400.0).zoomed(2.0).moved(0.5, 0.25);
        assert_eq!(start.rotation_quads(), 0);
        let cw = start.rotated_right();
        assert_eq!(cw.rotation_quads(), 1);
        assert_eq!(cw.effective_size(), (400.0, 800.0));
        let full = cw.rotated_right().rotated_right().rotated_right();
        assert_eq!(full.rotation_quads(), 0);
        assert!((full.x - start.x).abs() < 1e-9);
        assert!((full.y - start.y).abs() < 1e-9);

        let ccw = start.rotated_left();
        assert_eq!(ccw.rotation_quads(), 3);
        assert_eq!(ccw.rotated_right().rotation_quads(), 0);

        for rotated in [start, cw, cw.rotated_right(), ccw] {
            let (sx, sy, side) = rotated.source_rect();
            assert!(sx >= 0.0 && sy >= 0.0);
            assert!(sx + side <= 800.0 + 1e-9);
            assert!(sy + side <= 400.0 + 1e-9);
            let (x_pct, y_pct, zoom_pct) = rotated.spoken();
            assert!(x_pct <= 100 && y_pct <= 100 && zoom_pct == 200);
        }

        let reset = cw.zoomed_by(0.5).reset();
        assert_eq!(reset, Crop::new(800.0, 400.0));
    }

    #[test]
    fn the_sent_side_is_the_square_s_own_within_bounds() {
        assert_eq!(Crop::new(100.0, 100.0).out(), 256);
        assert_eq!(Crop::new(300.0, 300.0).out(), 300);
        assert_eq!(Crop::new(4000.0, 3000.0).out(), 512);
    }

    #[test]
    fn headers_name_their_sides() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&30_000_u32.to_be_bytes());
        png.extend_from_slice(&20_u32.to_be_bytes());
        assert_eq!(claimed(&png), Some((30_000, 20)));
        assert_eq!(claimed(b"GIF89a\x10\x00\x20\x00"), Some((16, 32)));
        let jpeg = [
            0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8, 0x75, 0x30, 0x00, 0x20, 3, 0,
            0,
        ];
        assert_eq!(claimed(&jpeg), Some((32, 30_000)));
        let mut bmp = b"BM".to_vec();
        bmp.extend_from_slice(&[0; 16]);
        bmp.extend_from_slice(&20_000_i32.to_le_bytes());
        bmp.extend_from_slice(&(-10_i32).to_le_bytes());
        assert_eq!(claimed(&bmp), Some((20_000, 10)));
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
        webp.extend_from_slice(&[0xff, 0xff, 0x00, 0x0f, 0x00, 0x00]);
        webp.extend_from_slice(&[0; 4]);
        assert_eq!(claimed(&webp), Some((65_536, 16)));
        assert_eq!(claimed(b"<svg/>"), None);
        assert_eq!(claimed(b"\x89PNG"), None);
    }

    #[test]
    fn animations_are_seen_in_their_first_bytes() {
        let chunk = |kind: &[u8]| [&[0, 0, 0, 0][..], kind, &[0, 0, 0, 0]].concat();
        let png = |chunks: &[&[u8]]| {
            let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
            for kind in chunks {
                out.extend_from_slice(&chunk(kind));
            }
            out
        };
        assert!(moving(&png(&[b"IHDR", b"acTL", b"IDAT"])));
        assert!(!moving(&png(&[b"IHDR", b"IDAT", b"acTL"])));
        assert!(!moving(&png(&[b"IHDR"])));
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0".to_vec();
        assert!(moving(&webp));
        webp[20] = 0x10;
        assert!(!moving(&webp));
        // a GIF without a colour table: an extension, then images
        let image = [0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 1, 0, 0];
        let one = [
            &b"GIF89a\x01\0\x01\0\0\0\0"[..],
            &[0x21, 0xf9, 1, 0, 0],
            &image,
            &[0x3b],
        ]
        .concat();
        assert!(!moving(&one));
        let two = [&b"GIF89a\x01\0\x01\0\0\0\0"[..], &image, &image, &[0x3b]].concat();
        assert!(moving(&two));
        assert!(!moving(b"GIF89a"));
        assert!(!moving(b"\xff\xd8\xff"));
    }

    #[test]
    fn central_s_answers_become_the_page_s_words() {
        assert_eq!(
            answered(422, r#"{"refusal":"too_small"}"#),
            Err(Trouble::Refused("too_small"))
        );
        assert_eq!(
            answered(422, r#"{"refusal":"<script>"}"#),
            Err(Trouble::Failed)
        );
        assert_eq!(
            answered(403, r#"{"refusal":"blocked"}"#),
            Err(Trouble::Blocked)
        );
        assert_eq!(
            answered(403, "account request rejected\n"),
            Err(Trouble::Failed)
        );
        assert_eq!(answered(401, ""), Err(Trouble::SignedOut));
        assert_eq!(answered(429, ""), Err(Trouble::Busy));
        let stored = answered(
            200,
            r#"{"result":"my_picture","picture":null,"notice":null,"block":null}"#,
        );
        assert_eq!(
            stored,
            Ok(Own {
                picture: None,
                notice: None,
                block: None
            })
        );
        assert_eq!(answered(200, r#"{"result":"done"}"#), Err(Trouble::Failed));
    }

    #[test]
    fn addresses_name_the_key_and_encoding() {
        assert_eq!(
            url(&[0xab; 16], true),
            format!("/api/v1/pictures/{}.avif", "ab".repeat(16))
        );
        assert!(url(&[1; 16], false).ends_with("01.png"));
    }
}
