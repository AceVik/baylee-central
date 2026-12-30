import { expect, type Page, test } from "@playwright/test";

import { NO_AWARDS } from "./awards.ts";
import { narrow, onlyDesktop, schemes, targets, watch } from "./check.ts";
import { games, GAMES_PAGE, page as cut } from "./games.ts";

// A player's ranked games on their public page (`islands/ui/games.rs`):
// what a row says, whom it names, the pages below each other, and what
// stands there without a game or without an answer.

type Answer = "games" | "none" | "refused";

/** Erika's public page, where Central has `count` games of theirs. */
async function open(page: Page, path: string, count: number): Promise<{ asked: unknown[]; answer: (next: Answer) => void }> {
  const all = games(count);
  const asked: unknown[] = [];
  let answer: Answer = "games";
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}");
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    if (body.operation === "player_awards") {
      return json({ result: "player_awards", player: { display_name: "Erika", tag: 0x1a2b, picture: null, ai: null, awards: NO_AWARDS } });
    }
    if (body.operation === "player_seasons" || body.operation === "player_decks") {
      const [display_name, tag] = body.handle.split("#");
      const data = body.operation === "player_decks" ? { covers: [] } : { seasons: [] };
      return json({ result: body.operation, player: { display_name, tag: Number.parseInt(tag, 16), ...data } });
    }
    if (body.operation !== "player_games" || answer === "refused") return route.fulfill({ status: 503, body: "unavailable\n" });
    expect(Object.keys(body).sort()).toEqual(["after", "handle", "operation"]);
    expect(body.handle).toBe("Erika#1a2b");
    asked.push(body.after);
    return json({ result: "player_games", player: { display_name: "Erika", tag: 0x1a2b, page: cut(answer === "none" ? [] : all, body.after) } });
  });
  await page.goto(path);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(page.locator(".games h2")).toBeVisible();
  return { asked, answer: (next) => (answer = next) };
}

const rows = (page: Page) => page.locator(".game-row");

test("a row says the result, the opponent, the day and the Elo", async ({ page, baseURL }) => {
  const problems = watch(page, baseURL ?? "");
  await open(page, "/en/player/Erika-1a2b", 4);
  await expect(page.locator(".games h2")).toHaveText("Ranked games");
  await expect(rows(page)).toHaveCount(4);
  await expect(page.locator(".game-result")).toHaveText(["Won", "Lost", "Won", "Draw"]);
  await expect(page.locator(".game-sub")).toHaveText([
    "Commander · Winter 2026", "Standard · Winter 2026", "Highlander · Winter 2026", "Commander · Winter 2026",
  ]);
  await expect(page.locator(".game-change")).toHaveText(["+12", "−9", "+12", "0"]);
  await expect(page.locator(".game-after strong")).toHaveText(["1,712", "1,700", "1,709", "1,697"]);
  await expect(rows(page).first().locator(".game-elo .visually-hidden")).toHaveText("Elo change +12, Elo after it 1,712");
  await expect(page.locator(".game-day").first()).toHaveAttribute("datetime", "2026-12-23");
  await expect(page.locator(".game-day").last()).toHaveAttribute("datetime", "2026-12-22");
  // a person with their tag, somebody unnamed without a link, an AI with its label
  const mara = rows(page).nth(0).locator("a");
  await expect(mara).toHaveText(/^Mara\s*#0c4d$/);
  await expect(mara).toHaveAttribute("href", "/en/player/Mara-0c4d");
  await expect(rows(page).nth(1).locator(".game-name")).toHaveText("A player");
  await expect(rows(page).nth(1).locator("a")).toHaveCount(0);
  await expect(page.locator(".games > .meta")).toHaveText("An opponent is named only if their own profile is public.");
  await expect(rows(page).nth(2).locator(".ai-badge")).toContainText("House AI · Expert");
  await expect(rows(page).nth(2).locator("a")).toHaveText("Quarzwächterin");
  await expect(page.locator(".games").getByRole("button")).toHaveCount(0);
  expect(await targets(page)).toEqual([]);
  expect(await schemes(page)).toEqual([]);
  expect(problems).toEqual([]);
});

test("the day is Central's day in every time zone", async ({ browser }) => {
  for (const timezoneId of ["Pacific/Kiritimati", "Pacific/Pago_Pago"]) {
    const context = await browser.newContext({ timezoneId });
    const page = await context.newPage();
    await open(page, "/en/player/Erika-1a2b", 1);
    await expect(page.locator(".game-day")).toHaveText(/\b23\b/);
    await context.close();
  }
});

test("older games come below, each once, and reading goes on there", async ({ page }) => {
  const { asked } = await open(page, "/en/player/Erika-1a2b", 60);
  const more = page.locator(".games").getByRole("button", { name: "Show more" });
  await expect(rows(page)).toHaveCount(GAMES_PAGE);
  await more.focus();
  await page.keyboard.press("Enter");
  await expect(rows(page)).toHaveCount(2 * GAMES_PAGE);
  await expect(rows(page).nth(GAMES_PAGE)).toBeFocused();
  await more.click();
  await expect(rows(page)).toHaveCount(60);
  await expect(rows(page).nth(2 * GAMES_PAGE)).toBeFocused();
  await expect(more).toHaveCount(0);
  // the pages were asked for by the places Central gave, and nothing was asked twice
  expect(asked).toEqual([null, { day: 20_802, left: 2 }, { day: 20_794, left: 1 }]);
  const all = games(60).map((game) => game.elo.toLocaleString("en-US"));
  await expect(page.locator(".game-after strong")).toHaveText(all);
});

test("a page that failed says so, keeps the games and can be asked again", async ({ page }) => {
  const { answer } = await open(page, "/en/player/Erika-1a2b", 30);
  const list = page.locator(".games");
  await expect(rows(page)).toHaveCount(GAMES_PAGE);
  answer("refused");
  await list.getByRole("button", { name: "Show more" }).click();
  await expect(list.getByRole("status")).toHaveText("Central could not load these games.");
  await expect(rows(page)).toHaveCount(GAMES_PAGE);
  answer("games");
  await list.getByRole("button", { name: "Try again" }).click();
  await expect(rows(page)).toHaveCount(30);
  await expect(list.getByRole("status")).toHaveText("");
  await expect(list.getByRole("button")).toHaveCount(0);
});

test("a player without a finished game has an empty list that says so", async ({ page }) => {
  await open(page, "/en/player/Erika-1a2b", 0);
  await expect(page.locator(".games").getByRole("status")).toHaveText("No finished ranked games yet.");
  await expect(rows(page)).toHaveCount(0);
  await expect(page.locator(".games > .meta")).toHaveCount(0);
});

test("no row is cut or overlaps in any language or width", async ({ page }, info) => {
  onlyDesktop(info, "it sets its own window sizes");
  test.setTimeout(180_000);
  for (const lang of ["en", "de", "fr", "it", "es", "pt-br", "ru", "ja", "ko", "zh-hans", "zh-hant"]) {
    await open(page, `/${lang}/player/Erika-1a2b`, 4);
    await expect(rows(page)).toHaveCount(4);
    for (const width of [320, 412, 768, 1024, 1440]) {
      await page.setViewportSize({ width, height: 900 });
      expect(await narrow(page), `${lang} at ${width}`).toBe(0);
      const wrong = await rows(page).evaluateAll((all) =>
        all.flatMap((row) => {
          const frame = row.getBoundingClientRect();
          // the words themselves: a link's own box is a finger's size and reaches over its line
          const parts = [...row.querySelectorAll(".game-result, .handle-link > *, .game-unnamed, .ai-badge, .ai-badge > bdi, .game-sub, .game-day, .game-elo")];
          const boxes = parts.filter((one) => !one.matches(".ai-badge > bdi")).map((one) => one.getBoundingClientRect());
          const outside = boxes.some((box) => box.width < 1 || box.left < frame.left - 1 || box.right > frame.right + 1);
          // a name alone may be cut: it stands whole on the page it leads to
          const clipped = parts.some((one) => !one.matches(".handle-link > bdi") && one.scrollWidth > one.clientWidth + 1 && getComputedStyle(one).display !== "inline");
          const over = boxes.some((one, i) =>
            boxes.some((two, j) => j > i && one.left < two.right - 1 && two.left < one.right - 1 && one.top < two.bottom - 1 && two.top < one.bottom - 1),
          );
          return outside || clipped || over ? [`${row.textContent}: ${JSON.stringify({ outside, clipped, over })}`] : [];
        }),
      );
      expect(wrong, `${lang} at ${width}`).toEqual([]);
    }
  }
});
