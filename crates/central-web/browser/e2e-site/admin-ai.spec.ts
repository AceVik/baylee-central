import { expect, test, type Page } from "@playwright/test";

import { ID, THEN, changesAi, open, operations, sound, world } from "./admin-central.ts";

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
  await expect(page.locator(".admin-head")).toHaveText([
    "The AI players", "AIs of the upper leagues", "Language models", "Providers", "New AI player", "Every AI", "Runner tokens",
  ]);
  await expect(page.locator(".admin-head .icon")).toHaveCount(7);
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
  // its range stands at the end of its label's line; what it counts is behind the question mark, and describes the field with the range
  await expect(page.locator("#ai-global-seats-range")).toHaveText("0 – 32");
  await expect(page.locator("#ai-global-seats-range")).toBeVisible();
  await expect(page.locator("#ai-global-seats-hint")).toHaveText("A match between two AIs takes two; 0 stops every AI.");
  await expect(page.locator("#ai-global-seats-hint")).toBeHidden();
  await expect(seats).toHaveAttribute("aria-describedby", "ai-global-seats-range ai-global-seats-hint");
  // opened to choose from: the range's ends and the powers of two between them, the standing one marked
  await seats.click();
  await expect(offered(page, "AI seats at once").locator(".ac-item-label")).toHaveText(["0", "1", "2", "4", "8", "16", "32"]);
  // every power of two between the ends names its exponent, 1 and 2 too
  await expect(offered(page, "AI seats at once").locator("small")).toHaveText(["minimum", "2⁰", "2¹", "2²", "2³", "2⁴", "maximum"]);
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
  await expect(page.locator("#ai-new-games-range")).toHaveText("1 – 16");
  await expect(games).toHaveAttribute("aria-describedby", "ai-new-games-range");
  const daily = page.getByRole("combobox", { name: "Games a day" });
  await expect(page.locator("#ai-new-daily-range")).toHaveText("0 – 10,000");
  await expect(page.locator("#ai-new-daily-hint")).toHaveText("Empty for no limit. A language model needs one.");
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

test("what a field is for is behind its question mark, and a row of fields is filled to its end", async ({ page }) => {
  const { problems } = await open(page, world(), PAGE);
  // no line of small print stands under a field of the forms
  await expect(page.locator(".rt-making .field > .hint, .ai-numbers .hint")).toHaveCount(0);
  // the question mark opens the words under it; Escape closes them, and the focus is the button's again
  const help = page.getByRole("button", { name: "What this means – AI seats at once" });
  const words = page.locator("#ai-global-seats-hint");
  await help.click();
  await expect(words).toBeVisible();
  await expect(words).toHaveText("A match between two AIs takes two; 0 stops every AI.");
  await page.keyboard.press("Escape");
  await expect(words).toBeHidden();
  await expect(help).toBeFocused();
  // the keyboard opens it too, and what Escape closed stays closed while the focus stays
  await help.press("Enter");
  await expect(words).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(words).toBeHidden();
  await page.waitForTimeout(1500);
  await expect(words).toBeHidden();
  await help.press("Enter");
  await expect(words).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(words).toBeHidden();
  // the browser's interest may arrive in the very task the words close in, before
  // their `toggle` is told: it is declined then too, not only once the close is told
  await help.press("Enter");
  await expect(words).toBeVisible();
  const declined = await words.evaluate((tip: HTMLElement) => {
    tip.hidePopover();
    const interest = new Event("interest", { cancelable: true });
    tip.dispatchEvent(interest);
    return interest.defaultPrevented;
  });
  expect(declined).toBe(true);
  await expect(words).toBeHidden();
  // the fields of a row are as wide as each other, stand on one line and fill the row
  for (const row of await page.locator(".ai-numbers, .admin-pair").all()) {
    const boxes = await row.locator(":scope > .field, :scope > :not(.field) > .field").evaluateAll((fields) =>
      fields.flatMap((field) => {
        const input = field.querySelector("input, .choice-button")?.getBoundingClientRect();
        return input ? [{ left: Math.round(input.left), right: Math.round(input.right), top: Math.round(input.top), width: Math.round(input.width) }] : [];
      }),
    );
    const own = await row.evaluate((node) => {
      const box = node.getBoundingClientRect();
      return { left: Math.round(box.left), right: Math.round(box.right) };
    });
    const tops = [...new Set(boxes.map((box) => box.top))];
    for (const top of tops) {
      const line = boxes.filter((box) => box.top === top);
      expect(line[0].left).toBe(own.left);
      expect(line[line.length - 1].right).toBe(own.right);
      expect(Math.max(...line.map((box) => box.width)) - Math.min(...line.map((box) => box.width))).toBeLessThanOrEqual(1);
    }
  }
  await sound(page);
  expect(problems).toEqual([]);
});

test("a new AI player's kind is chosen from a list that shows each kind's mark, and its name needs no prefix", async ({ page }) => {
  const { seen, problems } = await open(page, world(), PAGE);
  const kind = page.getByRole("combobox", { name: "Kind" });
  const kinds = page.getByRole("listbox", { name: "Kind" }).getByRole("option");
  // the house AI stands, with its mark at the field's start
  await expect(kind).toHaveAttribute("data-value", "house");
  await expect(kind).toHaveText("House AI");
  await expect(page.locator(".choice-field").filter({ has: kind }).locator(".inset-mark .icon")).toHaveCount(1);
  // opened: every kind with its mark, the standing one ticked
  await kind.click();
  await expect(kinds).toHaveText(["House AI", "Language model", "Trained AI"]);
  await expect(kinds.locator(".choice-mark .icon")).toHaveCount(3);
  await expect(kinds.nth(0).locator(":scope > .icon")).toHaveCount(1);
  await kinds.nth(1).click();
  await expect(kind).toHaveAttribute("data-value", "model");
  await expect(kind).toHaveText("Language model");
  await expect(kind).toBeFocused();
  await expect(kind).toHaveAttribute("aria-expanded", "false");
  // no runner named a language model yet: its profile is typed, and the family follows the kind
  const mind = page.getByRole("combobox", { name: "Mind" });
  await expect(mind).toHaveText("Another one, typed");
  await expect(page.locator("#ai-new-profile")).toHaveValue("model:");
  // the keyboard: the arrows walk the list, Enter takes, Escape leaves what stood; a letter chooses
  await page.keyboard.press("ArrowDown");
  await expect(kind).toHaveAttribute("aria-expanded", "true");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(kind).toHaveAttribute("data-value", "net");
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("Escape");
  await expect(kind).toHaveAttribute("aria-expanded", "false");
  await expect(kind).toHaveAttribute("data-value", "net");
  await page.keyboard.press("h");
  await expect(kind).toHaveAttribute("data-value", "house");
  // the name's field starts empty: no prefix is written for the administrator
  const name = page.locator("#ai-new-name");
  await expect(name).toHaveValue("");
  // a reserved name is refused where it stands, and nothing is sent
  await name.fill("Sys-tem");
  let from = seen.length;
  await page.locator("#ai-submit-new").click();
  await expect(page.getByRole("alert").filter({ hasText: "may not be a reserved name" })).toBeVisible();
  await expect(name).toBeFocused();
  expect(operations(seen, from)).toEqual([]);
  await sound(page);
  // a name without "KI-" passes the form's own check: the form asks Central
  await name.fill("Haus-Expert");
  // the house's levels are chosen, not typed
  await expect(page.locator("#ai-new-profile")).toHaveCount(0);
  await mind.click();
  await page.getByRole("listbox", { name: "Mind" }).getByRole("option", { name: "expert" }).click();
  await page.locator("#ai-new-label").fill("Haus-KI · Expert");
  // a starting Elo says where it stands on the ladder; out of its bounds nothing is sent
  const elo = page.getByRole("combobox", { name: "Highlander" });
  await elo.fill("2300");
  from = seen.length;
  await page.locator("#ai-submit-new").click();
  await expect(page.getByRole("alert").filter({ hasText: "from 500 to 2,239" })).toBeVisible();
  await expect(elo).toBeFocused();
  expect(changesAi(seen, from)).toEqual([]);
  await elo.fill("1650");
  await expect(page.locator("#ai-new-elo-highlander-place")).toHaveText("Gold II, place 12 of 84");
  await page.locator("#ai-submit-new").click();
  await expect(page.locator("#admin-done")).toHaveText(/created and switched off/);
  expect(changesAi(seen, from)).toEqual([
    {
      action: "create",
      plan: {
        settings: { kind: "house", profile: "house:expert", label: "Haus-KI · Expert", max_games: 1, daily_games: null, display_name: "Haus-Expert" },
        tag: null, ratings: [{ format: "highlander", elo: 1650 }], decks: [], guidance: null, changes: null,
      },
    },
  ]);
  // it stands in the list, with its way to its own page
  await expect(page.locator("#ai-players > li")).toHaveCount(1);
  await expect(page.locator("#ai-players").getByRole("link", { name: "Set up" })).toHaveAttribute("href", /^\/en\/account\/admin\/ai\/[0-9a-f]{32}$/);
  expect(problems).toEqual([]);
});
