import { expect, test, type Page } from "@playwright/test";

import { ID, THEN, open, operations, sound, world } from "./admin-central.ts";

// The AI players' page (crates/central-web/src/islands/admin/ai/,
// docs/ai-players.md §5) in a real browser against a stand-in Central
// (admin-central.ts): what it counts as figures, and its limits as the
// administration's number fields, typed or chosen from the powers of two.
// All of it is synthetic: the players are none of Central's.

test.use({ serviceWorkers: "block" });

const PAGE = "/en/account/admin/ai";

/** An AI player as Central lists it. */
const player = (account: number[], name: string, more: Record<string, unknown> = {}) => ({
  account,
  display_name: name,
  tag: 0x1a2b,
  settings: { kind: "house", profile: "house:expert", label: "Haus-KI · Expert", max_games: 2, daily_games: null, display_name: name },
  enabled: true,
  live_matches: 0,
  games_today: 0,
  offers: ["standard"],
  last_sign_in: THEN,
  set_at: THEN,
  ...more,
});

const figures = (page: Page) => page.getByRole("list", { name: "AI players" }).getByRole("listitem");
/** The list a number's field offers. */
const offered = (page: Page, label: string) => page.getByRole("listbox", { name: label }).getByRole("option");

test("the page counts its players, their matches and the seats", async ({ page }) => {
  const w = world({
    aiPlayers: [
      player(ID.ada, "KI-Haus-Expert", { live_matches: 2, games_today: 31 }),
      player(ID.neu, "KI-Haus-Easy", { live_matches: 1, games_today: 9 }),
      player(ID.jonas, "KI-Haus-Off", { enabled: false }),
    ],
  });
  const { problems } = await open(page, w, PAGE);
  await expect(page.locator("h1")).toHaveText("AI players");
  await expect(figures(page).locator(".admin-figure-label")).toHaveText(["AI players", "Live matches", "Games today (UTC)", "AI seats at once"]);
  await expect(figures(page).locator(".admin-figure-value")).toHaveText(["3", "3", "40", "8"]);
  await expect(figures(page).nth(0).locator(".admin-figure-sub")).toHaveText("2 switched on.");
  // nothing asks for a look while there are seats
  await expect(page.locator(".admin-figure-warn")).toHaveCount(0);
  // every part of the page has its heading, each with its glyph
  await expect(page.locator(".admin-head")).toHaveText(["The AI players", "New AI player", "Every AI", "Runner tokens"]);
  await expect(page.locator(".admin-head .icon")).toHaveCount(4);
  // read again on request: what Central counts now, with nothing emptied meanwhile
  (w.aiPlayers[0] as { live_matches: number }).live_matches = 5;
  await page.getByRole("button", { name: "Refresh" }).click();
  await expect(figures(page).locator(".admin-figure-value")).toHaveText(["3", "6", "40", "8"]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("a limit is typed or chosen from the powers of two, and one out of its range is marked and not sent", async ({ page }) => {
  const { seen, problems } = await open(page, world(), PAGE);
  const seats = page.getByRole("combobox", { name: "AI seats at once" });
  await expect(seats).toHaveValue("8");
  await expect(page.locator("#ai-global-seats-hint")).toHaveText("0 – 32 · A match between two AIs takes two; 0 stops every AI.");
  // opened to choose from: the range's ends and the powers of two between them, the standing one marked
  await seats.click();
  await expect(offered(page, "AI seats at once")).toHaveText([/^0/, /^1$/, /^2$/, /^4/, /^8/, /^16/, /^32/]);
  await expect(offered(page, "AI seats at once").nth(4).locator(".icon")).toHaveCount(1);
  await offered(page, "AI seats at once").nth(5).click();
  await expect(seats).toHaveValue("16");
  await expect(seats).toBeFocused();
  // the keyboard walks the list from where the number stands
  const wait = page.getByRole("combobox", { name: "Wait before an AI fills in (seconds)" });
  await expect(wait).toHaveValue("60");
  await wait.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(wait).toHaveValue("64");
  // a new player's limits are the same fields
  const games = page.getByRole("combobox", { name: "Matches at once" });
  await expect(games).toHaveValue("1");
  await expect(page.locator("#ai-new-games-hint")).toHaveText("1 – 16");
  const daily = page.getByRole("combobox", { name: "Games a day" });
  await expect(page.locator("#ai-new-daily-hint")).toHaveText("0 – 10,000 · Empty for no limit. A language model needs one.");
  await expect(daily).toHaveValue("");
  await expect(daily).not.toHaveAttribute("aria-invalid", "true");
  // out of its range: marked where it stands, and the form sends nothing
  await seats.fill("33");
  await expect(seats).toHaveAttribute("aria-invalid", "true");
  const from = seen.length;
  await page.locator("#ai-submit-settings").click();
  await expect(seats).toBeFocused();
  expect(operations(seen, from)).toEqual([]);
  await sound(page);
  expect(problems).toEqual([]);
});
