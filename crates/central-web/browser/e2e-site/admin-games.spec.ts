import { expect, type Page, test } from "@playwright/test";

import { AI, ID, NOW, WHO, asked, button, changes, gameOf, hex, id, open, sound, world } from "./admin-central.ts";

// Ranked games in the administration (crates/central-web/src/islands/admin/games.rs)
// in a real browser against a stand-in Central (admin-central.ts): every
// finished game of a period and one account's on its page, read one request
// after another, the filter checked before anything is sent, a short page
// that goes on by itself, and every way a read can fail. Central's own
// rules for these reads are tested on PostgreSQL (central-postgres's
// admin_games.rs); here the stand-in answers pages of three.

test.use({ serviceWorkers: "block" });

const DAY = 86_400;
const rows = (page: Page) => page.locator(".admin-table tbody tr");
/** The last 30 days in UTC, today among them, as the page asks for them first. */
const today = Math.floor(NOW / DAY);
const LAST_30 = { format: null, seats: "everyone", from: (today - 29) * DAY, until: (today + 1) * DAY };
const day = (days: number) => new Date(days * DAY * 1000).toISOString().slice(0, 10);
const games = (seen: Parameters<typeof asked>[0], from = 0) =>
  asked(seen, from).filter((r) => r?.action === "games" || r?.action === "account_games");

test("every game of the last 30 days, newest first, with its players, results and how it was made", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/games");
  await expect(rows(page)).toHaveCount(7);
  // pages of three, asked one after another until the list ends
  expect(games(seen)).toEqual([
    { action: "games", filter: LAST_30, before: null },
    { action: "games", filter: LAST_30, before: id(0xa3) },
    { action: "games", filter: LAST_30, before: id(0xa6) },
  ]);
  expect(w.gamesMost).toBe(1);
  await expect(page.locator(".admin-lead")).toContainText("Every finished ranked game in Baylee Central's record, newest first.");
  await expect(page.getByText("Casual games never reach Baylee Central: each gateway's own administration shows them.")).toBeVisible();
  await expect(page.locator(".admin-table thead th")).toHaveText(["Ended", "Format", "First seat", "Second seat", "Duration", "Host", "Made by"]);
  const first = rows(page).first().locator("td");
  await expect(first.nth(0)).toHaveText("Standard");
  await expect(first.nth(1).locator("a")).toHaveText("Erika#1a2b");
  await expect(first.nth(1)).toContainText("Won +12");
  await expect(first.nth(1).locator("a")).toHaveAttribute("href", `/en/account/admin/users/${hex(ID.erika)}`);
  await expect(first.nth(2).locator("a")).toHaveText("Moritz#2b3c");
  await expect(first.nth(2)).toContainText("Lost −12");
  await expect(first.nth(3)).toHaveText("about 14 min");
  await expect(first.nth(4)).toHaveText("https://sun-court.example");
  await expect(first.nth(5)).toHaveText("Queue");
  // an AI player by its badge, and a game an AI filled in
  const filled = rows(page).nth(1).locator("td");
  await expect(filled.nth(1).locator(".ai-badge")).toContainText("Haus-KI · Expert");
  await expect(filled.nth(1)).toContainText("Haus#0aa1");
  await expect(filled.nth(1)).toContainText("Draw 0");
  await expect(filled.nth(3)).toHaveText("about 21 min");
  await expect(filled.nth(5)).toHaveText("AI fill-in");
  await expect(rows(page).nth(2).locator("td").nth(5)).toHaveText("Carousel");
  // an account without a display name: the end of its id, still a link
  const nameless = rows(page).nth(3).locator("td").nth(2);
  await expect(nameless).toContainText(`…${hex(id(77)).slice(24)}`);
  await expect(nameless.locator("a")).toHaveAttribute("href", `/en/account/admin/users/${hex(id(77))}`);
  await expect(button(page, "Show more")).toHaveCount(0);
  await sound(page);
  expect(changes(seen)).toEqual([]);
  expect(problems).toEqual([]);
});

test("the filter: a format, who sat at the table and the days; a period Central would refuse is said and never sent", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/games");
  await expect(rows(page)).toHaveCount(7);
  await page.locator("#admin-games-format").selectOption("commander");
  await page.locator("#admin-games-seats").selectOption("mixed");
  let from = seen.length;
  await button(page, "Show games").click();
  await expect(rows(page)).toHaveCount(1);
  expect(games(seen, from)).toEqual([{ action: "games", filter: { ...LAST_30, format: "commander", seats: "mixed" }, before: null }]);
  await expect(rows(page).first().locator("td").nth(1)).toContainText("Modell#0aa2");
  // two people only
  await page.locator("#admin-games-format").selectOption("");
  await page.locator("#admin-games-seats").selectOption("people");
  await button(page, "Show games").click();
  await expect(rows(page)).toHaveCount(3);
  // two AI players: the carousel
  await page.locator("#admin-games-seats").selectOption("ai");
  await button(page, "Show games").click();
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).locator("td:nth-child(7)")).toHaveText(["Carousel", "Carousel"]);
  // days in UTC, both included: a single day of nothing
  await page.locator("#admin-games-seats").selectOption("everyone");
  await page.locator("#admin-games-from").fill(day(today - 40));
  await page.locator("#admin-games-until").fill(day(today - 40));
  from = seen.length;
  await button(page, "Show games").click();
  await expect(page.getByText("No finished ranked game matches.")).toBeVisible();
  expect(games(seen, from)).toEqual([{ action: "games", filter: { ...LAST_30, from: (today - 40) * DAY, until: (today - 39) * DAY }, before: null }]);
  // the first day after the last, 367 days, and a day that is no day: said, never sent
  const bad = "Choose a period of 1 to 366 days whose first day is not after its last.";
  for (const [first, last] of [[day(today), day(today - 1)], [day(today - 366), day(today)], ["2026-02-30", day(today)]]) {
    await page.locator("#admin-games-from").fill(first);
    await page.locator("#admin-games-until").fill(last);
    from = seen.length;
    await button(page, "Show games").click();
    await expect(page.getByRole("alert").filter({ hasText: bad })).toBeVisible();
    await expect(page.locator("#admin-games-from")).toBeFocused();
    expect(games(seen, from)).toEqual([]);
  }
  // 366 days are taken
  await page.locator("#admin-games-from").fill(day(today - 365));
  await page.locator("#admin-games-until").fill(day(today));
  await button(page, "Show games").click();
  await expect(page.getByRole("alert").filter({ hasText: bad })).toHaveCount(0);
  await expect(rows(page)).toHaveCount(7);
  await sound(page);
  expect(problems).toEqual([]);
});

test("short pages go on by themselves, one request at a time, and ten in a row offer more", async ({ page }) => {
  // 32 games: ten requests of three are 30, then more is offered
  const many = Array.from({ length: 32 }, (_, n) => gameOf(n + 1, WHO.erika, WHO.moritz, "standard", 1, 5));
  const w = world({ games: many, gamesShort: 2 });
  const { seen, problems } = await open(page, w, "/en/account/admin/games");
  // two short pages (nothing among what Central read), then eight of three
  await expect(rows(page)).toHaveCount(24);
  expect(games(seen)).toHaveLength(10);
  expect(games(seen).slice(0, 3).map((r) => r?.before ?? null)).toEqual([null, id(0xee), id(0xee)]);
  await expect(button(page, "Show more")).toBeVisible();
  let from = seen.length;
  await button(page, "Show more").click();
  await expect(rows(page)).toHaveCount(32);
  // the keyboard goes on at the first new game
  await expect(rows(page).nth(24).locator("th")).toBeFocused();
  expect(games(seen, from)).toHaveLength(3);
  expect(games(seen, from)[0]?.before).toEqual(many[23]?.id);
  await expect(button(page, "Show more")).toHaveCount(0);
  expect(w.gamesMost).toBe(1);

  // ten short pages in a row: nothing found yet, and the search goes on on request
  w.gamesShort = 10;
  from = seen.length;
  await button(page, "Show games").click();
  await expect(page.getByText("No game found yet among those read so far. Older ones may still match.")).toBeVisible();
  expect(games(seen, from)).toHaveLength(10);
  await button(page, "Search further").click();
  await expect(rows(page)).toHaveCount(30);
  expect(w.gamesMost).toBe(1);
  expect(problems).toEqual([]);
});

test("a read that fails is said and tried again where it stopped; a lost role is said as such", async ({ page }) => {
  const w = world({ failing: { games: 0 } });
  const { seen, problems } = await open(page, w, "/en/account/admin/games");
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  w.failing = {};
  await button(page, "Try again").click();
  await expect(rows(page)).toHaveCount(7);
  expect(games(seen).at(-3)).toEqual({ action: "games", filter: LAST_30, before: null });

  // refused by Central for an administrator: said, and tried again
  w.failing = { games: 401 };
  let from = seen.length;
  await button(page, "Show games").click();
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(rows(page)).toHaveCount(0);
  w.failing = {};
  await button(page, "Try again").click();
  await expect(rows(page)).toHaveCount(7);
  expect(games(seen, from)[0]).toEqual({ action: "games", filter: LAST_30, before: null });

  // the role gone meanwhile: Central refuses, and the page says why
  w.admin = false;
  from = seen.length;
  await button(page, "Show games").click();
  await expect(page.getByRole("alert")).toHaveText("Your account no longer holds the administrator role.");
  expect(changes(seen, from)).toEqual([]);
  expect(problems).toEqual([]);
});

test("one account's games on its page, its side of each, read after the account", async ({ page }) => {
  const w = world({ aiPlayers: [] });
  const { seen, problems } = await open(page, w, `/en/account/admin/users/${hex(ID.erika)}`);
  const section = page.locator("section").filter({ has: page.locator("#admin-user-games") });
  await expect(section.locator(".admin-table tbody tr")).toHaveCount(3);
  // the account first, its games after it, one request at a time
  const reads = asked(seen).map((r) => r?.action);
  expect(reads.indexOf("account")).toBeLessThan(reads.indexOf("account_games"));
  expect(games(seen)).toEqual([{ action: "account_games", account: ID.erika, before: null }]);
  await expect(section.locator("thead th")).toHaveText(["Ended", "Format", "Opponent", "Result", "Elo", "Duration", "Host"]);
  const cells = section.locator("tbody tr").first().locator("td");
  await expect(cells.nth(1)).toHaveText("Moritz#2b3c");
  await expect(cells.nth(1).locator("a")).toHaveAttribute("href", `/en/account/admin/users/${hex(ID.moritz)}`);
  await expect(cells.nth(2)).toHaveText("Won");
  await expect(cells.nth(3)).toHaveText("+12");
  // Erika in the second seat: her side, against an AI by its badge
  const second = section.locator("tbody tr").nth(1).locator("td");
  await expect(second.nth(0)).toHaveText("Highlander");
  await expect(second.nth(1)).toContainText("Haus#0aa1");
  await expect(second.nth(1)).toContainText("Haus-KI · Expert");
  await expect(second.nth(2)).toHaveText("Draw");
  await expect(second.nth(3)).toHaveText("0");
  await expect(section.locator("tbody tr").nth(2).locator("td").nth(2)).toHaveText("Lost");
  await expect(section.locator("tbody tr").nth(2).locator("td").nth(3)).toHaveText("−11");
  await expect(section).toContainText("This account's finished ranked games, newest first.");
  await sound(page);

  // an AI player's page lists its games too
  w.accounts.push({
    row: { id: AI.house, username: "haus", display_name: "Haus", tag: 0x0aa1, source: "registered", state: "restored", created_at: NOW, last_sign_in_at: null, admin: false, reset_until: null },
    recovery: false, chat: false,
  });
  const again = await open(page, w, `/en/account/admin/users/${hex(AI.house)}`);
  await expect(section.locator(".admin-table tbody tr")).toHaveCount(3);
  expect(games(again.seen)).toEqual([{ action: "account_games", account: AI.house, before: null }]);
  expect(changes(seen)).toEqual([]);
  expect(problems).toEqual([]);
});
