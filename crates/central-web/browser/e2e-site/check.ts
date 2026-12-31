// The checks every page of the site passes, shared by the suites.
import { createHash } from "node:crypto";

import { AxeBuilder } from "@axe-core/playwright";
import { test, type Page, type TestInfo } from "@playwright/test";

/** Registration and reset mail compare Date.now with the time the
 * form appeared. Advance that clock, leaving timers and the worker alone. */
export async function afterReading(page: Page): Promise<void> {
  const now = await page.evaluate(() => Date.now());
  await page.clock.setSystemTime(new Date(now + 3_000));
}

// axe.run clears its results after each call. Reuse just the library
// in the same document, never a result or a child frame's script.
const installed = new WeakSet<Page>();

/** What is still coming into place (a list that opens, a warning that
 * fades in) is measured where it comes to rest, in its own font. */
async function settled(page: Page): Promise<void> {
  await page.evaluate(async () => {
    await document.fonts.ready;
    const settling = document
      .getAnimations()
      .filter((animation) => animation.playState === "running")
      .filter((animation) => Number.isFinite(Number(animation.effect?.getComputedTiming().endTime ?? Infinity)));
    await Promise.all(settling.map((animation) => animation.finished.catch(() => undefined)));
  });
}

/**
 * axe-core with every WCAG 2.2 A/AA rule and its best practices. Its
 * `target-size` rule is replaced by `targets` below: axe counts a target as
 * too small while the phone's sticky bottom bar covers it, which only lasts
 * until the page scrolls (focus is never hidden: `scroll-padding`); the
 * owner's rule, 44 × 44 px for every control, is stricter than WCAG's 24 px
 * and is measured without that overlap.
 */
export async function axe(page: Page): Promise<string[]> {
  await settled(page);
  // On a single document axe.run checks the same rules without opening
  // a fresh tab for finishRun (which also takes focus from the form).
  // Keep the frame-aware path for any page with a child browsing context.
  const single = page.frames().length === 1;
  const reuse = single && installed.has(page);
  if (single && !reuse) page.once("framenavigated", () => installed.delete(page));
  const result = await new AxeBuilder({ page, axeSource: reuse ? "void 0;" : undefined })
    .setLegacyMode(single)
    .options({ resultTypes: ["violations"] })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"])
    .disableRules(["target-size"])
    .analyze();
  if (single && page.frames().length !== 1) throw new Error("A frame appeared during the accessibility check");
  if (single) installed.add(page);
  return result.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
}

/**
 * `axe` in the dark and in the light scheme, for a page in a state no
 * address leads to (a form an answer changed, a message that came back):
 * the scheme is switched under the page as it stands. Playwright's own
 * scheme is light, so a check that sets none never sees the dark one. The
 * colours cross-fade when the scheme changes, so they are measured with
 * motion reduced, where nothing fades (`base.css`); the page is left light
 * and moving, as a test found it.
 */
export async function schemes(page: Page): Promise<string[]> {
  const found: string[] = [];
  const inks: string[] = [];
  // Chromium keeps cancelled scroll-driven reveals in getAnimations()
  // until the next rendering update. Check that motion stops immediately
  // and let the browser discard those idle entries before changing colour.
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.evaluate(async () => {
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) throw new Error("Motion preference did not change");
    if (document.getAnimations().some((a) => a.playState !== "idle")) throw new Error("Motion did not stop");
    await new Promise<void>((done) => requestAnimationFrame(() => done()));
  });
  for (const scheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme: scheme, reducedMotion: "reduce" });
    const { ink, fading } = await page.evaluate((name) => {
      if (!matchMedia(`(prefers-color-scheme: ${name})`).matches) throw new Error("Colour preference did not change");
      return { ink: getComputedStyle(document.body).color, fading: document.getAnimations().length };
    }, scheme);
    if (fading > 0) found.push(`${scheme}: ${fading} animations run with reduced motion asked for`);
    inks.push(ink);
    found.push(...(await axe(page)).map((violation) => `${scheme}: ${violation}`));
  }
  await page.emulateMedia({ colorScheme: "light", reducedMotion: null });
  if (inks[0] === inks[1]) found.push(`the page's ink is ${inks[0]} in both schemes: it did not follow them`);
  return found;
}

/** Every visible control smaller than 44 × 44 CSS px, except links inside running text. */
export async function targets(page: Page): Promise<string[]> {
  await settled(page);
  return page.evaluate(() => {
    const small: string[] = [];
    for (const element of document.querySelectorAll<HTMLElement>("a[href], button, input, textarea, select, summary")) {
      const rect = element.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0 || getComputedStyle(element).visibility === "hidden") continue;
      // Content of a closed <details> keeps a layout size but is never drawn or reached.
      if (!element.checkVisibility({ contentVisibilityAuto: true, visibilityProperty: true })) continue;
      // WCAG 2.5.8's inline exception: a link in a sentence.
      const sentence = "p, li, dd, td, figcaption, blockquote, label";
      if (element.matches("a") && element.closest(sentence) && !element.matches(".button, .tool")) {
        const block = element.closest(sentence);
        if (block && block.textContent && block.textContent.trim() !== element.textContent?.trim()) continue;
      }
      // A checkbox's target is the box and its label together.
      if (element.matches("input[type=checkbox], input[type=radio]") && element.id) {
        const label = document.querySelector<HTMLElement>(`label[for="${element.id}"]`);
        const area = label?.getBoundingClientRect();
        if (area && area.height >= 44 - 0.5) continue;
      }
      if (element.closest(".trap")) continue;
      if (rect.width < 44 - 0.5 || rect.height < 44 - 0.5) {
        small.push(
          `${element.tagName.toLowerCase()} "${(element.textContent ?? "").trim().slice(0, 30)}" ${Math.round(rect.width)}×${Math.round(rect.height)}`,
        );
      }
    }
    return small;
  });
}

/**
 * How far the page as it stands reaches past a window 320 px wide, the
 * narrowest WCAG 1.4.10 asks for; nothing, where no sideways scrolling is
 * needed. For a page in a state no address leads to. The window is put
 * back as it was.
 */
export async function narrow(page: Page): Promise<number> {
  const before = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 812 });
  const wide = await page.evaluate(async () => {
    await document.fonts.ready;
    return document.documentElement.scrollWidth - document.documentElement.clientWidth;
  });
  if (before) await page.setViewportSize(before);
  return Math.max(0, wide);
}

/** Fails the test on any console error, uncaught error or request to another origin. */
export function watch(page: Page, origin: string, expected404 = false): string[] {
  const problems: string[] = [];
  page.on("console", (message) => {
    // The 404 page's own status is the one error a browser reports there.
    if (expected404 && message.text().includes("status of 404")) return;
    if (message.type() === "error") problems.push(`console: ${message.text()}`);
  });
  page.on("pageerror", (error) => problems.push(`error: ${error.message}`));
  page.on("request", (request) => {
    if (!request.url().startsWith(origin) && !request.url().startsWith("data:")) problems.push(`elsewhere: ${request.url()}`);
  });
  return problems;
}

/**
 * Skips the test in every project but the desktop one, for a test that sets
 * its own window sizes (usually in a loop): the project's size is irrelevant
 * to it, so running it once is enough. `phoneToo` keeps the phone project
 * for the cases that name it. The one permitted use of `test.skip`.
 */
export function onlyDesktop(info: TestInfo, reason: string, phoneToo = false): void {
  test.skip(info.project.name !== "desktop" && !phoneToo, reason);
}

/** The rank rings in the window that do not sit around their picture: a ring is
 *  as large as the box of its picture and has the same centre, and the picture
 *  lies inside it. */
export function rings(page: Page): Promise<string[]> {
  return page.locator("canvas[data-rank-kind='frame']").evaluateAll((all) =>
    all.flatMap((ring) => {
      const host = ring.parentElement;
      const face = host?.querySelector(":scope > .rank-avatar-plate, :scope > picture");
      const [drawn, around, pictured] = [ring, host, face].map((of) => {
        const at = of?.getBoundingClientRect();
        return at && at.width > 0 ? { x: at.x + at.width / 2, y: at.y + at.height / 2, w: at.width } : undefined;
      });
      if (!drawn || !around) return [];
      const [off, offFace] = [around, pictured ?? drawn].map((to) => Math.max(Math.abs(drawn.x - to.x), Math.abs(drawn.y - to.y)));
      const sits = off <= 1 && Math.abs(drawn.w - around.w) <= 1 && offFace <= 1 && (!pictured || pictured.w < drawn.w);
      return sits ? [] : [`${host?.className}: ring ${JSON.stringify(drawn)}, box ${JSON.stringify(around)}, picture ${JSON.stringify(pictured)}`];
    }),
  );
}

/** A terms document's digest, as `central_api::terms::digest` takes it. */
export function termsDigest(texts: { lang: string; updated: string; markdown: string }[]): number[] {
  const hash = createHash("sha256").update("baylee-terms-v1\0");
  for (const text of texts) {
    for (const part of [text.lang, text.updated, text.markdown]) {
      const bytes = Buffer.from(part);
      const length = Buffer.alloc(8);
      length.writeBigUInt64BE(BigInt(bytes.length));
      hash.update(length).update(bytes);
    }
  }
  return [...hash.digest()];
}
