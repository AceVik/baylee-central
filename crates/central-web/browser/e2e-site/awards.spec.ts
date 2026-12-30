import { expect, type Locator, type Page, test } from "@playwright/test";

import { AWARDS } from "./awards.ts";
import { narrow, onlyDesktop, rings, schemes, targets, watch } from "./check.ts";

// What a player has earned: one view with one order on the account's
// overview and on the public player page, and what an award counts under a
// pointer, the keyboard's focus and a finger (`islands/ui/awards.rs`).

const OWN = "/en/account";
const PUBLIC = "/en/player/Erika-1a2b";

/** Central, for a signed-in Erika whose public page everybody can open. */
async function open(page: Page, path: string): Promise<void> {
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}");
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    switch (body.operation) {
      case "account_summary":
        return json({
          result: "account_summary", identity: { account: Array(16).fill(3), epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
          source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
        });
      case "picture":
        return json({ result: "my_picture", picture: null, notice: null, block: null });
      case "own_awards":
        return json({ result: "own_awards", awards: AWARDS });
      case "player_awards":
        expect(body.handle).toBe("Erika#1a2b");
        return json({ result: "player_awards", player: { display_name: "Erika", tag: 0x1a2b, picture: null, ai: null, awards: AWARDS } });
      case "player_seasons":
      case "player_decks": {
        const [display_name, tag] = body.handle.split("#");
        const data = body.operation === "player_decks" ? { covers: [] } : { seasons: [] };
        return json({ result: body.operation, player: { display_name, tag: Number.parseInt(tag, 16), ...data } });
      }
      case "player_games":
        return json({ result: "player_games", player: { display_name: "Erika", tag: 0x1a2b, page: { games: [], next: null } } });
      default:
        return route.fulfill({ status: 401, body: "rejected\n" });
    }
  });
  await page.goto(path);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(page.locator(".awards .award").first()).toBeVisible();
}

const group = (page: Page, slug: string) => page.locator(`.award-group[data-group="${slug}"]`);
const names = (of: Locator) => of.locator(".award-face .award-name").allTextContents();

for (const path of [OWN, PUBLIC]) {
  test(`${path} shows every award in one order`, async ({ page, baseURL }) => {
    const problems = watch(page, baseURL ?? "");
    await open(page, path);
    // the highest rank ever, a past peak included; the ring is this season's
    await expect(page.locator(".overview-stats dd").first()).toHaveText("Platinum IV");
    await expect(page.locator(".rank-avatar canvas[data-rank-kind='frame']")).toBeVisible();
    expect(await rings(page)).toEqual([]);
    // the tag stands beside the name, not against it
    const name = await page.locator("main .handle-with-copy bdi").first().boundingBox();
    const tag = await page.locator("main .handle-with-copy .handle-tag").first().boundingBox();
    expect((tag?.x ?? 0) - (name?.x ?? 0) - (name?.width ?? 0)).toBeGreaterThanOrEqual(4);
    await expect(page.locator(".award-season .award-note")).toHaveText("Winter 2026");
    expect(await names(page.locator(".award-season"))).toEqual(["Gold II", "Silver I", "Unranked"]);
    await expect(page.locator(".awards .award-head h3")).toHaveText(["Ranked", "Challenges", "Tower", "Advent", "Community"]);
    await expect(page.locator(".awards .award-note")).toHaveText(["3", "4 of 5", "4 of 6", "1 of 1", "1 of 2"]);
    expect(await names(group(page, "ranked"))).toEqual(["Platinum IV", "Gold I", "Silver III"]);
    expect(await names(group(page, "challenges"))).toEqual(["Weekly", "Daily", "Tactician", "Regular", "First try"]);
    expect(await names(group(page, "tower"))).toEqual([
      "Pathfinder", "Echo victories", "Echo ascents", "Summit", "Flawless echoes", "Unbroken",
    ]);
    expect(await names(group(page, "community"))).toEqual(["Bug Hunter", "Recruiter"]);
    // what is still ahead stands last in its section, and quietly
    await expect(group(page, "tower").locator(".is-ahead")).toHaveCount(2);
    await expect(group(page, "tower").locator(".award").last()).toHaveClass(/is-ahead/);
    // after the last step there is nothing to reach any more
    await expect(group(page, "tower").locator(".award").first().locator(".award-figure")).toHaveText("264");
    const advent = group(page, "advent").locator(".award");
    await expect(advent.locator(".award-line")).toHaveText("Silver");
    await expect(advent.locator(".award-figure")).toHaveText("2 / 3");
    await expect(advent.locator("canvas[data-rank-motif='advent']")).toBeVisible();
    expect(await targets(page)).toEqual([]);
    expect(await schemes(page)).toEqual([]);
    expect(problems).toEqual([]);
  });
}

test("the ring of a rank stays around the picture when the window changes", async ({ page }, info) => {
  onlyDesktop(info, "it sets its own window sizes");
  for (const path of [OWN, PUBLIC]) {
    await page.setViewportSize({ width: 1440, height: 900 });
    await open(page, path);
    const ring = page.locator(".rank-avatar canvas[data-rank-kind='frame']");
    const width = () => ring.evaluate((one) => one.getBoundingClientRect().width);
    const wide = await width();
    // out of sight nothing is drawn, so the ring only learns the two sizes
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
    await expect(ring).not.toBeInViewport();
    await page.waitForTimeout(300);
    for (const size of [400, 1440]) {
      await page.setViewportSize({ width: size, height: 900 });
      await page.waitForTimeout(300);
      expect(await rings(page), `${path} at ${size}`).toEqual([]);
    }
    await page.evaluate(() => window.scrollTo(0, 0));
    await expect(ring).toBeInViewport();
    await page.waitForTimeout(300);
    expect(await rings(page), `${path} in sight again`).toEqual([]);
    expect(await width()).toBeCloseTo(wide, 0);
  }
});

test("a pointer, the keyboard and a finger all open what an award counts", async ({ page, hasTouch }) => {
  await open(page, PUBLIC);
  const tile = group(page, "advent").locator(".award");
  const face = tile.locator(".award-face");
  const words = tile.locator(".award-about");
  await expect(words).toBeHidden();
  await expect(face).toHaveAccessibleDescription("All 24 doors of an Advent calendar opened by 6 January.");
  if (hasTouch) {
    await face.tap();
  } else {
    await face.hover();
  }
  await expect(words).toBeVisible();
  await expect(words).toContainText("Advent · Silver");
  await expect(words.locator(".award-next")).toHaveText("Gold at 3.");
  // the words stand at their tile and inside the window
  const at = await face.boundingBox();
  const box = await words.boundingBox();
  const width = page.viewportSize()?.width ?? 0;
  if (!at || !box) throw new Error("no box");
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  const gap = box.y >= at.y + at.height ? box.y - at.y - at.height : at.y - box.y - box.height;
  expect(Math.abs(gap)).toBeLessThanOrEqual(12);
  await page.keyboard.press("Escape");
  await expect(words).toBeHidden();
  if (hasTouch) return;
  await page.mouse.move(0, 0);
  // the keyboard: from the tile before it
  await group(page, "tower").locator(".award-face").last().focus();
  await page.keyboard.press("Tab");
  await expect(face).toBeFocused();
  await expect(words).toBeVisible();
  // one hint at a time
  await page.keyboard.press("Tab");
  await expect(words).toBeHidden();
  const beetle = group(page, "community").locator(".award").first();
  await expect(beetle.locator(".award-about")).toBeVisible();
  await expect(beetle.locator(".award-how")).toHaveText("12 bug reports submitted");
});

test("no award is cut in any language or width", async ({ page }, info) => {
  onlyDesktop(info, "it sets its own window sizes");
  test.setTimeout(120_000);
  for (const lang of ["en", "de", "ru", "fr", "pt-br", "ja"]) {
    await open(page, `/${lang}/player/Erika-1a2b`);
    for (const width of [320, 412, 768, 1024, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await narrow(page), `${lang} at ${width}`).toBe(0);
      const cut = await page.locator(".award-words, .award-face .award-name, .award-head").evaluateAll((all) =>
        all.filter((one) => one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== "inline").map((one) => one.textContent),
      );
      expect(cut, `${lang} at ${width}`).toEqual([]);
      // a symbol is round and stands over its name, never on it
      const off = await page.locator(".award-face").evaluateAll((all) =>
        all.filter((one) => {
          const drawn = one.querySelector(".award-art > *")?.getBoundingClientRect();
          const art = one.querySelector(".award-art")?.getBoundingClientRect();
          const words = one.querySelector(".award-words")?.getBoundingClientRect();
          return !drawn || !art || !words || Math.abs(drawn.width - drawn.height) > 1
            || drawn.height > art.height * 1.2 || drawn.bottom > words.top + 1;
        }).map((one) => one.textContent),
      );
      expect(off, `${lang} at ${width}`).toEqual([]);
    }
  }
});

const id = (n: number) => [1, 0, 0, 0, 0, 0, 112, 0, 128, 0, 0, 0, 0, 0, 0, n];

test("the book separates the current season, shows records and treats deck names as text", async ({ page }) => {
  const who = { display_name: "Synthetic", tag: 7 };
  const season = { name: "Current", starts: 3, ends: null, id: id(3) };
  const player = AWARDS.standings[0];
  if (!player) throw new Error("Missing fixture standing");
  const cover = {
    name: "<img src=x>" + "x".repeat(115), format: player.format, colours: 17,
    commanders: [], printing: "00000000-0000-4000-8000-000000000001", last_played: 20810,
  };
  const deck = Array(32).fill(5) as number[];
  const formats = [{
    player, best: player.rank, place: null, players: null,
    decks: [{ standing: { ...player, track: "deck", deck }, cover }],
  }];
  const seasons = [
    { season, formats },
    { season: { name: "Later", starts: 2, ends: 3, id: id(2) }, formats },
    { season: { name: "Earlier", starts: 1, ends: 2, id: id(1) }, formats },
  ];
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}");
    const result = body.operation;
    const send = (data: object) => route.fulfill({ json: { result, player: { ...who, ...data } } });
    if (result === "player_awards") return send({ awards: { ...AWARDS, season }, ai: null, picture: null });
    if (result === "player_games") return send({ page: { games: [], next: null } });
    if (result === "player_decks" || result === "player_seasons") {
      expect(body).toEqual({ operation: result, handle: "Synthetic#0007" });
      return send(result === "player_decks" ? { covers: [
        { cover, deck },
        { cover: { ...cover, name: "Second copy", last_played: null }, deck },
        { cover: { ...cover, name: "Unrated", format: "future-2", last_played: null }, deck: null },
      ] } : { seasons });
    }
    return route.fulfill({ status: 401 });
  });
  await page.goto("/en/player/Synthetic-0007");
  await expect(page.locator(".award-season")).toContainText("Current");
  await expect(page.locator(".book-season summary")).toHaveText(["Later", "Earlier"]);
  await page.locator(".book-season summary").first().click();
  await expect(page.locator(".book-formats").first()).toContainText("Gold II");
  await expect(page.locator(".book-records bdi").first()).toHaveText(cover.name);
  const list = page.locator(".book-covers");
  await expect(list).toContainText("WG");
  await expect(list).toContainText("1,712");
  await expect(list.locator("li")).toHaveCount(3);
  await expect(list.locator("li").nth(1)).toContainText("1,712");
  await expect(list.locator("li").last().locator("div")).toHaveText("WG");
  await expect(list.locator("time")).toHaveAttribute("datetime", "2026-12-23");
  await expect(list.locator("img, a")).toHaveCount(0);
  expect(await narrow(page)).toBe(0);
});

test("an older Central can refuse the book without hiding the profile", async ({ page }) => {
  const who = { display_name: "Synthetic", tag: 7 };
  const asked: string[] = [];
  await page.route("**/api/v1", (route) => {
    const { operation } = route.request().postDataJSON() as { operation: string };
    if (operation === "player_awards") {
      return route.fulfill({ json: { result: operation, player: { ...who, awards: AWARDS, ai: null, picture: null } } });
    }
    if (operation === "player_games") {
      return route.fulfill({ json: { result: operation, player: { ...who, page: { games: [], next: null } } } });
    }
    if (operation === "player_seasons" || operation === "player_decks") asked.push(operation);
    return route.fulfill({ status: 401, body: "rejected\n" });
  });
  await page.goto("/en/player/Synthetic-0007");
  await expect.poll(() => asked.toSorted()).toEqual(["player_decks", "player_seasons"]);
  await expect(page.locator(".award-season")).toContainText("Winter 2026");
  await expect(page.locator(".book-history, .book-covers")).toHaveCount(0);
});
