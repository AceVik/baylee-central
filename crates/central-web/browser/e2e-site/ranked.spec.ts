import { readFileSync } from "node:fs";

import { expect, type Page, type Route, test } from "@playwright/test";

import { narrow, onlyDesktop, rings, schemes, targets } from "./check.ts";

// The leaderboards (crates/central-web/src/islands/ranked/, docs/website/pages.md
// §"The leaderboards") in a real browser, against a stand-in for Central's
// public ranked reads. Every row is synthetic, built from ranked.json, whose
// shapes the island's Rust tests read with central-api's own types.

const AVIF = readFileSync(new URL("./pictures/imageio.avif", import.meta.url));

interface Rank {
  league: string;
  division: number | null;
  champion_place: number | null;
}
interface Row {
  account: number[];
  name: string | null;
  tag: number | null;
  standing: { format: string; track: string; deck: number[] | null; elo: number; rank: Rank };
  ai?: { kind: string; label: string };
}
interface Season {
  id: number[];
  name: string;
  starts: number;
  ends: number | null;
}
interface Fixture {
  season: Season;
  older: Season;
  person: Row;
  ai: Row;
  deck: Row;
  placing: Row;
}
interface BoardAsk {
  season: number[] | null;
  format: string;
  track: string;
  league: string;
  division: number | null;
  after: { elo: number; account: number[]; deck: number[] | null } | null;
  players?: string;
}
interface Body {
  operation: string;
  request: { board?: BoardAsk; seasons?: { before: number[] | null }; board_pictures?: { accounts: number[][] } };
}

const FIXTURE: Fixture = JSON.parse(readFileSync(new URL("./ranked.json", import.meta.url), "utf8"));

/** The boards the stand-in holds: league → rows, best first. */
type Boards = Record<string, Row[]>;

/** `count` rows of the template `kind` in `league`, Elo falling. */
function rows(kind: "person" | "ai" | "deck", league: string, count: number, from = 0): Row[] {
  const template = FIXTURE[kind];
  return Array.from({ length: count }, (_, at) => {
    const n = from + at;
    const row = structuredClone(template);
    row.account = [...template.account.slice(0, 14), 0x10 + (n >> 8), n & 0xff];
    row.name = kind === "ai" ? `KI-Haus-${n}` : `Synth${n}`;
    row.tag = 0x0100 + n;
    // people and AI players interleave by Elo, as on a real board
    row.standing.elo = kind === "ai" ? 2597 - at * 14 : 2600 - at * 7;
    row.standing.rank = { league, division: null, champion_place: null };
    if (kind === "ai") row.ai = { kind: n % 3 === 0 ? "model" : "house", label: n % 3 === 0 ? "Sprachmodell" : "Haus-KI · Expert" };
    return row;
  });
}

/** People and AI players mixed, as Central lists them by Elo. */
function mixed(league: string, count: number): Row[] {
  const people = rows("person", league, count - Math.floor(count / 3));
  const ais = rows("ai", league, Math.floor(count / 3), 1000);
  return [...people, ...ais].sort((a, b) => b.standing.elo - a.standing.elo);
}

/** An account's picture: its key's last byte, and whether it moves. */
type Faces = Record<string, { key: number; moving: boolean }>;

interface Stand {
  /** Every board question, as `league[:division]`. */
  asked: string[];
  bodies: Body[];
  boards: Boards;
  /** The status the next answers get instead of a board, while it is set. */
  refuse?: number;
  /** Every question for pictures, by the accounts it named. */
  pictured: string[][];
  /** Who has a picture to show, by account; nobody else is in an answer. */
  faces: Faces;
  /** The answers for pictures wait for this, while it is set. */
  hold?: Promise<void>;
  /** No season runs: a board of the running season is refused. */
  seasonless?: boolean;
}

async function central(page: Page, boards: Boards, faces: Faces = {}): Promise<Stand> {
  const stand: Stand = { asked: [], bodies: [], boards, pictured: [], faces };
  await page.route("**/api/v1/pictures/*", (route: Route) => route.fulfill({ status: 200, contentType: "image/avif", body: AVIF }));
  await page.route("**/api/v1", async (route: Route) => {
    const request = route.request();
    expect(request.headers()["x-baylee-central"]).toBe("1");
    const body: Body = JSON.parse(request.postData() ?? "{}");
    stand.bodies.push(body);
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    if (body.operation !== "ranked") return route.fulfill({ status: 401, body: "account request rejected\n" });
    if (body.request.seasons) {
      return json({ result: "ranked", response: { seasons: { items: [FIXTURE.season, FIXTURE.older], next: null } } });
    }
    if (body.request.board_pictures) {
      const { accounts } = body.request.board_pictures;
      stand.pictured.push(accounts.map((account) => account.join()));
      await stand.hold;
      if (stand.refuse) return route.fulfill({ status: stand.refuse, body: "busy\n" });
      const pictures = accounts.flatMap((account) => {
        const face = stand.faces[account.join()];
        return face ? [{ account, key: [...Array(15).fill(0), face.key], moving: face.moving }] : [];
      });
      return json({ result: "ranked", response: { board_pictures: { pictures } } });
    }
    const board = body.request.board;
    if (!board) return route.fulfill({ status: 401, body: "account request rejected\n" });
    stand.asked.push(board.division ? `${board.league}:${board.division}` : board.league);
    if (stand.refuse) return route.fulfill({ status: stand.refuse, body: "busy\n" });
    if (stand.seasonless && board.season === null) return route.fulfill({ status: 401, body: "account request rejected\n" });
    const wanted = (row: Row) =>
      row.standing.format === board.format &&
      row.standing.track === board.track &&
      (board.players === undefined || (board.players === "ai") === Boolean(row.ai));
    const all = (stand.boards[board.league] ?? []).filter(wanted);
    // the keyset cursor: everything after the row the cursor names
    const cursor = board.after;
    const start = cursor ? all.findIndex((row) => row.account.join() === cursor.account.join()) + 1 : 0;
    const entries = all.slice(start, start + 40);
    const last = entries.at(-1);
    const next = last && start + 40 < all.length ? { elo: last.standing.elo, account: last.account, deck: last.standing.deck } : null;
    const season = board.season === null ? FIXTURE.season : FIXTURE.older;
    return json({ result: "ranked", response: { board: { season, entries, next } } });
  });
  return stand;
}

/** Console errors, except the stand-in's refusals, which are answers the page reads. */
function errors(page: Page): string[] {
  const found: string[] = [];
  page.on("console", (message) => {
    if (message.type() === "error" && !/status of (401|429)/.test(message.text())) found.push(message.text());
  });
  page.on("pageerror", (error) => found.push(error.message));
  return found;
}

const board = (page: Page) => page.locator("section.ladder");
const title = (page: Page) => page.locator("#ladder-title");
const listed = (page: Page) => page.locator("ol.ladder-rows > li.ladder-row:not(.is-skeleton, .is-free)");

/** On a phone the choices are folded behind one button; elsewhere they are there. */
async function unfold(page: Page): Promise<void> {
  await expect(board(page)).toHaveAttribute("aria-busy", "false");
  const fold = page.locator(".ladder-fold");
  if (!(await fold.isVisible()) || (await fold.getAttribute("aria-expanded")) === "true") return;
  await fold.click();
  await expect(page.locator(".ladder-tools")).toBeVisible();
}

/** The league's button in the bar, by its name. */
const league = (page: Page, name: string) => page.locator(".ladder-strip").getByRole("button", { name, exact: true });
const pressed = (page: Page, group: string) => page.locator(`${group} button[aria-pressed="true"]`);

/** Where every row and its picture stand, to see that nothing moved. */
const places = (page: Page) =>
  listed(page).evaluateAll((all) =>
    all.map((row) =>
      [row, row.querySelector(".rank-avatar")].map((of) => {
        const { x, y, width, height } = of?.getBoundingClientRect() ?? new DOMRect();
        return [x, y + window.scrollY, width, height].map(Math.round).join();
      }),
    ),
  );

/** Where the bar stands on the page (not in the window, which may have scrolled). */
const barPlace = (page: Page) =>
  page.locator(".ladder-tools").evaluate((bar) => {
    const box = bar.getBoundingClientRect();
    return { top: box.top + window.scrollY, left: box.left, width: box.width, height: box.height };
  });

test("the page shows the highest league anybody stands in, AI players marked", async ({ page, baseURL }) => {
  const problems = errors(page);
  page.on("request", (request) => {
    if (!request.url().startsWith(baseURL ?? "")) problems.push(`elsewhere: ${request.url()}`);
  });
  const master = mixed("master", 45);
  const stand = await central(page, { master, gold: rows("person", "gold", 3) });
  await page.goto("/en/ranked");
  await expect(title(page)).toHaveText("Master");
  await expect(listed(page)).toHaveCount(40);
  // asked from the top down, and no further than the first league with anybody
  expect(stand.asked).toEqual(["champion", "grandmaster", "master"]);
  await expect(board(page)).toHaveAttribute("aria-busy", "false");
  const ai = listed(page).filter({ has: page.locator(".ai-badge") });
  await expect(ai).toHaveCount(master.slice(0, 40).filter((row) => row.ai).length);
  await expect(ai.first().locator(".ai-badge")).toContainText(/Haus-KI · Expert|Sprachmodell/);
  // a person's row carries no AI badge, and every name leads to its profile
  const person = listed(page).filter({ hasNot: page.locator(".ai-badge") }).first();
  await expect(person.locator("a.handle-link")).toHaveAttribute("href", /^\/en\/player\/Synth\d+-0[0-9a-f]{3}$/);
  await expect(page.locator(".ladder-place.is-podium")).toHaveCount(3);
  await expect(page.locator(".ladder-count")).toHaveText("Page 1 · 40 places");
  // the bar shows the league the page found, which has no divisions
  await expect(pressed(page, ".ladder-strip")).toHaveText("Master");
  await expect(page.locator(".ladder-strip button")).toHaveCount(12);
  await expect(page.locator(".ladder-divisions button")).toHaveCount(0);
  await expect(page.locator("#ladder-season option")).toHaveCount(3);
  // the page has its own name over the board's, and says what it shows
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Leaderboards");
  await expect(page.locator(".ranked-head p")).toContainText("season by season");
  expect(problems).toEqual([]);
});

test("the pages turn without moving the bar, and the title takes the focus", async ({ page }) => {
  await central(page, { master: mixed("master", 45) });
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(40);
  const before = page.getByRole("button", { name: "Previous page" });
  const after = page.getByRole("button", { name: "Next page" });
  await expect(before).toHaveAttribute("aria-disabled", "true");
  await unfold(page);
  const bar = await barPlace(page);
  await after.click();
  await expect(listed(page)).toHaveCount(5);
  await expect(page.locator(".ladder-count")).toHaveText("Page 2 · 5 places");
  await expect(listed(page).first().locator(".ladder-place")).toHaveAttribute("data-place", "41");
  await expect(title(page)).toBeFocused();
  await expect(after).toHaveAttribute("aria-disabled", "true");
  await expect(before).toHaveAttribute("aria-disabled", "false");
  expect(await barPlace(page)).toEqual(bar);
  await before.click();
  await expect(listed(page)).toHaveCount(40);
  await expect(page.locator(".ladder-count")).toHaveText("Page 1 · 40 places");
});

test("a choice stands in the address and the bar keeps its size for every choice", async ({ page }) => {
  const stand = await central(page, { master: mixed("master", 12), gold: [...rows("person", "gold", 2), ...rows("ai", "gold", 2, 50)] });
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  await page.route("**/assets/islands.*.wasm", async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/en/ranked");
  await expect(page.locator(".ladder-fold")).toBeDisabled();
  await expect(page.locator("#ladder-season")).toBeDisabled();
  release();
  await expect(page.locator(".ladder-fold")).toBeEnabled();
  await expect(page.locator("#ladder-season")).toBeEnabled();
  await expect(listed(page)).toHaveCount(12);
  await unfold(page);
  const size = await barPlace(page);
  await page.getByRole("button", { name: "Highlander" }).click();
  await expect(page).toHaveURL(/\/en\/ranked\?format=highlander$/);
  await page.getByRole("button", { name: "AI players" }).click();
  await league(page, "Gold").click();
  await expect(page).toHaveURL(/\?format=highlander&who=ai&league=gold$/);
  // the keyboard stays where it pressed, and the divisions are the league's own
  await expect(league(page, "Gold")).toBeFocused();
  const divisions = page.locator(".ladder-divisions");
  await expect(pressed(page, ".ladder-divisions")).toContainText("Gold · all divisions");
  await divisions.getByRole("button", { name: "Gold II", exact: true }).click();
  await expect(page).toHaveURL(/\?format=highlander&who=ai&league=gold-2$/);
  await expect(divisions.getByRole("button", { name: "Gold II", exact: true })).toBeFocused();
  expect(await barPlace(page)).toEqual(size);
  await expect(board(page)).toHaveAttribute("aria-busy", "false");
  const last = stand.bodies.at(-1)?.request.board;
  expect(last).toMatchObject({ format: "highlander", track: "player", league: "gold", division: 2, players: "ai" });
  // the address brings the same board back
  stand.asked.length = 0;
  await page.reload();
  // The skeleton also has no rows. Wait for the answer for this division.
  await expect(page.locator(".ladder-quiet")).toBeVisible();
  await expect(listed(page)).toHaveCount(0);
  await unfold(page);
  await expect(page.getByRole("button", { name: "Highlander", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("button", { name: "AI players", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(pressed(page, ".ladder-strip")).toHaveText("Gold");
  await expect(pressed(page, ".ladder-divisions")).toContainText("Gold II");
  expect(stand.asked).toEqual(["gold:2"]);
});

test("an empty group says so and leads to the highest league with standings", async ({ page }) => {
  await central(page, { master: mixed("master", 6) });
  await page.goto("/en/ranked?league=diamond-4");
  const quiet = page.locator(".ladder-quiet");
  await expect(quiet).toContainText("No standings in this group yet.");
  const height = (await page.locator(".ladder-body").boundingBox())?.height ?? 0;
  await quiet.getByRole("button", { name: "Show the highest league with standings" }).click();
  await expect(title(page)).toHaveText("Master");
  await expect(page).toHaveURL(/\/en\/ranked$/);
  // the rows take the place the empty board kept
  expect((await page.locator(".ladder-body").boundingBox())?.height).toBe(height);
  expect(await schemes(page)).toEqual([]);
});

test("nobody anywhere, no season, too many requests and a failure each say their own words", async ({ page }) => {
  const stand = await central(page, {});
  await page.goto("/en/ranked");
  await expect(page.locator(".ladder-quiet")).toContainText("Nobody has a standing in Standard this season yet.");
  await expect(page.locator(".ladder-quiet a[href='/en/download']")).toBeVisible();
  expect(stand.asked).toHaveLength(12);
  stand.seasonless = true;
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.locator(".ladder-quiet")).toContainText("No season is running right now.");
  await expect(page.locator(".ladder-quiet")).toContainText("Earlier seasons keep their leaderboards");
  stand.seasonless = false;
  stand.refuse = 429;
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(page.locator(".ladder-quiet[data-state='busy']")).toContainText("Too many requests just now.");
  stand.refuse = 503;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.locator(".ladder-quiet[data-state='failed']")).toContainText("Central could not load this leaderboard.");
  stand.refuse = undefined;
  stand.boards.master = mixed("master", 3);
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(listed(page)).toHaveCount(3);
});

test("an earlier season and the deck ladder read as Central lists them", async ({ page }) => {
  const problems = errors(page);
  const stand = await central(page, { gold: rows("deck", "gold", 4) });
  await page.goto("/en/ranked?track=deck");
  await expect(title(page)).toHaveText("Gold");
  await expect(listed(page).first()).toContainText("Deck AB12CD34");
  const older = FIXTURE.older.id.map((b: number) => b.toString(16).padStart(2, "0")).join("");
  await unfold(page);
  await page.locator("#ladder-season").selectOption(older);
  await expect(page).toHaveURL(new RegExp(`track=deck&season=${older}$`));
  expect(stand.bodies.at(-1)?.request.board?.season).toEqual(FIXTURE.older.id);
  await expect(page.locator(".ladder-meta")).toContainText("Prolog");
  // a deck has its mark: nobody's picture is asked for
  await expect(page.locator(".ladder-deck")).toHaveCount(4);
  expect(stand.pictured).toEqual([]);
  expect(problems).toEqual([]);
});

test("a page of players asks once for its pictures and nothing moves when they come", async ({ page }) => {
  const problems = errors(page);
  const master = mixed("master", 45);
  const people = master.slice(0, 40).filter((row) => !row.ai);
  const [still, moving, none] = people.map((row) => row.account.join());
  const stand = await central(page, { master }, { [still ?? ""]: { key: 0x51, moving: false }, [moving ?? ""]: { key: 0x52, moving: true } });
  const held = Promise.withResolvers<void>();
  stand.hold = held.promise;
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(40);
  await expect.poll(() => stand.pictured.length).toBe(1);
  // one question for the page: the people on it, never an AI player
  expect(stand.pictured).toEqual([people.map((row) => row.account.join())]);
  // no initials that a picture would replace
  await expect(page.locator(".rank-avatar-initials")).toHaveCount(0);
  const before = await places(page);
  held.resolve();
  const of = (account: string | undefined) => {
    const row = people.find((one) => one.account.join() === account);
    return listed(page).filter({ hasText: `${row?.name}#` }).locator(".rank-avatar");
  };
  await expect(of(still).locator("picture source")).toHaveAttribute("srcset", /\/api\/v1\/pictures\/0{30}51\.avif$/);
  await expect(of(still).locator("img")).toHaveAttribute("loading", "lazy");
  await expect(of(moving).locator("picture source").first()).toHaveAttribute("srcset", /0{30}52\.sequence\.avif$/);
  await expect(of(moving).locator("picture source").first()).toHaveAttribute("media", "(prefers-reduced-motion: no-preference)");
  // everybody else has initials, whatever the reason; an AI its mark
  await expect(of(none).locator(".rank-avatar-initials")).toHaveText("S");
  await expect(page.locator(".rank-avatar-initials")).toHaveCount(people.length - 2);
  await expect(page.locator(".rank-avatar .ai-disc")).toHaveCount(40 - people.length);
  expect(await places(page)).toEqual(before);
  await expect.poll(() => rings(page)).toEqual([]);
  // the next page is one more question, for its own people
  await page.getByRole("button", { name: "Next page" }).click();
  await expect(listed(page)).toHaveCount(5);
  await expect.poll(() => stand.pictured.length).toBe(2);
  expect(stand.pictured[1]).toEqual(master.slice(40).filter((row) => !row.ai).map((row) => row.account.join()));
  expect(problems).toEqual([]);
});

test("without an answer for the pictures the initials stand", async ({ page }, info) => {
  onlyDesktop(info, "the same script on both");
  const stand = await central(page, { master: rows("person", "master", 4) });
  const held = Promise.withResolvers<void>();
  stand.hold = held.promise;
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(4);
  stand.refuse = 429;
  held.resolve();
  await expect(page.locator(".rank-avatar-initials")).toHaveCount(4);
  await expect(page.locator(".ladder-quiet")).toHaveCount(0);
});

test("the reader's own row is marked from this browser's note, and nobody is asked", async ({ page }) => {
  // the header's note of this sign-in (islands/session.rs), with no session behind it
  await page.addInitScript(() => {
    const session = JSON.stringify({ expiresAt: Math.floor(Date.now() / 1000) + 600, change: [1, 2, 3] });
    localStorage.setItem("baylee-central-session", session);
    localStorage.setItem("baylee-central-own", JSON.stringify({ of: session, name: "Synth3", tag: "0103", key: null, moving: false }));
  });
  const stand = await central(page, { master: mixed("master", 12) });
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(12);
  const own = page.locator(".ladder-row.is-own");
  await expect(own).toHaveCount(1);
  await expect(own.locator("a.handle-link")).toHaveAttribute("href", "/en/player/Synth3-0103");
  await expect(own.locator(".ladder-you")).toHaveText("You");
  // the board's questions are the ranked ones and name nobody
  expect(JSON.stringify(stand.bodies.filter((body) => body.operation === "ranked"))).not.toContain("Synth3");
  expect(await schemes(page)).toEqual([]);
});

test("on a phone the choices fold behind one button and the first three are on the first screen", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await central(page, { gold: mixed("gold", 9) });
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(9);
  const third = await listed(page).nth(2).boundingBox();
  expect((third?.y ?? 9999) + (third?.height ?? 0)).toBeLessThanOrEqual(844);
  const fold = page.getByRole("button", { name: "Choose a leaderboard" });
  await expect(fold.locator(".ladder-fold-now")).toHaveText("Standard · Players");
  await expect(fold).toHaveAttribute("aria-expanded", "false");
  await expect(page.locator(".ladder-tools")).toBeHidden();
  await fold.click();
  await page.getByRole("button", { name: "People", exact: true }).click();
  await expect(fold).toContainText("Standard · Players · People");
  await expect(fold).toHaveAttribute("aria-expanded", "true");
  expect(await schemes(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  await fold.click();
  await expect(page.locator(".ladder-tools")).toBeHidden();
});

test("a league of two keeps the board's shape, and a long model name is whole on a wide screen", async ({ page }, info) => {
  const [one, two] = rows("ai", "gold", 2);
  if (!one || !two) throw new Error("two rows");
  // the longest label an AI player can have (docs/play/ai-players.md §2)
  one.name = "KI-Beispiel-Meister";
  one.ai = { kind: "model", label: "Beispielmodell 5.5 Extra High · Denkend!" };
  expect(one.ai.label).toHaveLength(40);
  const stand = await central(page, {});
  await page.goto("/en/ranked?league=gold");
  await expect(page.locator(".ladder-quiet")).toBeVisible();
  const height = (await page.locator(".ladder-body").boundingBox())?.height ?? 0;
  stand.boards.gold = [one, two];
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(listed(page)).toHaveCount(2);
  await expect(page.locator(".ladder-row.is-free")).toHaveCount(6);
  await expect(page.locator(".ladder-count")).toHaveText("Page 1 · 2 places");
  if (info.project.name === "desktop") {
    expect((await page.locator(".ladder-body").boundingBox())?.height).toBe(height);
    const badge = listed(page).first().locator(".ai-badge");
    expect(await badge.locator("bdi").evaluate((label) => label.scrollWidth - label.clientWidth)).toBe(0);
    // beside the name, not under it
    const name = await listed(page).first().locator("a.handle-link").boundingBox();
    const at = await badge.boundingBox();
    expect(at?.x ?? 0).toBeGreaterThan((name?.x ?? 0) + (name?.width ?? 0));
  }
  expect(await schemes(page)).toEqual([]);
  expect(await narrow(page)).toBe(0);
});

test("the first three stand higher where there is room, and the season's games are told in words too", async ({ page }, info) => {
  await central(page, { champion: rows("person", "champion", 6) });
  await page.goto("/en/ranked");
  await expect(listed(page)).toHaveCount(6);
  const heights = await listed(page).evaluateAll((all) => all.map((row) => Math.round(row.getBoundingClientRect().height)));
  const [first, second, third, ...rest] = heights;
  expect([second, third]).toEqual([first, first]);
  expect(new Set(rest).size).toBe(1);
  if (info.project.name === "desktop") expect(first).toBeGreaterThan(rest[0] ?? 0);
  else expect(first).toBe(rest[0]);
  const record = listed(page).first().locator(".ladder-record");
  await expect(record.locator(".ladder-rate")).toHaveText("66%");
  await expect(record.locator(".visually-hidden")).toHaveText("Wins: 27, losses: 13, draws: 1, 41 games this season, Win rate: 66%");
});

for (const [whose, address, count] of [["a league's", "/en/ranked", 14], ["a division's", "/en/ranked?league=gold-2", 8]] as const) {
  test(`${whose} board passes WCAG 2.2 AA in both schemes, with 44 px targets and no sideways scroll`, async ({ page }) => {
    const gold = rows("person", "gold", 8).map((row, at) => ({ ...row, standing: { ...row.standing, rank: { league: "gold", division: 2, champion_place: null }, elo: 1700 - at } }));
    await central(page, { master: mixed("master", 14), gold }, { [gold[1]?.account.join() ?? ""]: { key: 0x51, moving: false } });
    await page.goto(address);
    await expect(listed(page)).toHaveCount(count);
    expect(await schemes(page)).toEqual([]);
    expect(await targets(page)).toEqual([]);
    expect(await narrow(page)).toBe(0);
  });
}
