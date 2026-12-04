import { expect, test, type Locator, type Page } from "@playwright/test";

import { schemes, targets } from "./check.ts";

// The site's calendar (crates/central-web/src/islands/ui/datepicker.rs) in a
// real browser, as the profile's birth date opens it: a head that holds its
// buttons and nothing else, one size whatever it shows (a month is six
// weeks, and the months' and the years' grids take the days' room), a birth
// date chosen year first, the keyboard, and a date typed. The stand-in
// Central answers what the profile's page reads; all of it is synthetic.

test.use({ serviceWorkers: "block" });

const ACCOUNT = Array.from({ length: 16 }, (_, i) => ({ 6: 0x70, 8: 0x80 })[i] ?? 0x10 + i);

async function open(page: Page, path = "/en/account/profile") {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as { operation?: string; request?: { action?: string } };
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    switch (body.operation) {
      case "account_summary":
        return json({
          result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
          source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
        });
      case "email":
        return json({ result: "email", state: { mail: true, address: null, confirmed_at: null, pending: null, pending_until: null } });
      case "picture":
        return json({ result: "my_picture", picture: null, notice: null, block: null });
      case "profile_details":
        return json({ result: "profile_details", details: { first_name: null, last_name: null, birth_date: null, public_profile: false } });
      case "own_badges":
        return json({
          result: "own_badges",
          badges: {
            ranked_season: null, ranked_standings: [], ranked_awards: [], best_rank: null, challenge_badges: [], tower_badges: [], echoes_badges: [],
            social_badges: [],
          },
        });
      default:
        return route.fulfill({ status: 401, body: "rejected\n" });
    }
  });
  await page.goto(path);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(page.locator("#profile-birth-date")).toBeVisible();
  return problems;
}

const field = (page: Page) => page.locator("#profile-birth-date");
const trigger = (page: Page) => page.locator("#profile-birth-date-trigger");
const calendar = (page: Page) => page.locator("#profile-birth-date-pop");
/** The calendar's box, in whole pixels, where it rests: it comes in with a small movement. */
const size = async (pop: Locator) => {
  await pop.evaluate((node) => Promise.all(node.getAnimations({ subtree: true }).map((animation) => animation.finished.catch(() => undefined))));
  const box = await pop.boundingBox();
  return { width: Math.round(box?.width ?? 0), height: Math.round(box?.height ?? 0) };
};
/** The head holds its two buttons to page with and its title, and no stray words. */
async function head(pop: Locator, title: RegExp) {
  await expect(pop.locator(".dp-head .dp-nav")).toHaveCount(2);
  await expect(pop.locator(".dp-head")).toHaveText(title);
}

test("a birth date is chosen year first, and the calendar keeps its size whatever it shows", async ({ page }) => {
  const problems = await open(page);
  // what may be typed is behind the question mark, and described to a reader with the field
  await expect(field(page)).toHaveAttribute("aria-describedby", "profile-birth-date-hint");
  await expect(page.locator("#profile-birth-date-hint")).toBeHidden();
  await expect(page.locator(".datepicker-field .hint")).toHaveCount(0);
  await trigger(page).click();
  const pop = calendar(page);
  await expect(pop).toBeVisible();
  await expect(trigger(page)).toHaveAttribute("aria-expanded", "true");
  // nothing chosen yet: the years, around the year most are near
  await expect(pop.locator(".dp-years .dp-cell")).toHaveCount(12);
  await head(pop, /^\d{4} – \d{4}$/);
  await expect(pop.locator(".dp-years .dp-cell", { hasText: "2000" })).toBeFocused();
  // nobody is born today: the foot offers only to clear
  await expect(pop.locator(".dp-foot button")).toHaveText(["Clear"]);
  const years = await size(pop);
  expect(await targets(page)).toEqual([]);
  await pop.locator(".dp-years .dp-cell", { hasText: "2000" }).click();
  // the months of that year, in the same room
  await expect(pop.locator(".dp-months .dp-cell")).toHaveCount(12);
  await head(pop, /^2000$/);
  expect(await size(pop)).toEqual(years);
  await pop.locator(".dp-months .dp-cell").nth(1).click();
  // February 2000: six weeks from a Monday, the neighbours' days stepped back
  const days = pop.locator(".dp-grid .dp-day");
  await expect(days).toHaveCount(42);
  await head(pop, /^February\s*2000$/);
  expect(await size(pop)).toEqual(years);
  await expect(days.first()).toHaveText("31");
  await expect(days.first()).toHaveClass(/is-outside/);
  await expect(pop.locator(".dp-grid .dp-day:not(.is-outside)")).toHaveCount(29);
  await expect(days.last()).toHaveText("12");
  expect(await schemes(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  // from month to month nothing moves: a month of four weeks and one of six are as large
  for (const [typed, month, own] of [["2021-02-10", /^February\s*2021$/, 28], ["2026-08-15", /^August\s*2026$/, 31]] as const) {
    await field(page).fill(typed);
    await head(pop, month);
    await expect(days).toHaveCount(42);
    await expect(pop.locator(".dp-grid .dp-day:not(.is-outside)")).toHaveCount(own);
    expect(await size(pop)).toEqual(years);
  }
  await field(page).fill("2000-02-10");
  await head(pop, /^February\s*2000$/);
  const before = await pop.boundingBox();
  await pop.getByRole("button", { name: "Next month" }).click();
  await head(pop, /^March\s*2000$/);
  expect(await pop.boundingBox()).toEqual(before);
  await pop.getByRole("button", { name: "Previous month" }).click();
  // a day is taken with a click: the field holds it as the language writes it, and the age is said
  await pop.locator(".dp-grid .dp-day:not(.is-outside)", { hasText: /^29$/ }).click();
  await expect(pop).toBeHidden();
  await expect(field(page)).toHaveValue("02/29/2000");
  await expect(page.locator(".dp-label-row")).toContainText(/\d+ years/);
  // opened again it shows the day's month, the day marked
  await trigger(page).click();
  await head(pop, /^February\s*2000$/);
  await expect(pop.locator(".dp-day.is-selected")).toHaveText("29");
  await expect(pop.locator(".dp-day.is-selected")).toHaveAttribute("aria-pressed", "true");
  // a day is named by its date written out, which holds the number it shows
  await expect(pop.locator(".dp-day.is-selected")).toHaveAccessibleName("February 29, 2000");
  // a neighbour's day is a click away too
  await pop.locator(".dp-grid .dp-day.is-outside").last().click();
  await expect(field(page)).toHaveValue("03/12/2000");
  expect(problems).toEqual([]);
});

test("the keyboard walks the calendar, Escape closes it, and what is typed is read as a date", async ({ page }) => {
  const problems = await open(page);
  await field(page).fill("05/24/1998");
  await trigger(page).click();
  const pop = calendar(page);
  await head(pop, /^May\s*1998$/);
  const marked = pop.locator(".dp-day[data-dp-focus]");
  await expect(marked).toHaveText("24");
  await marked.focus();
  await page.keyboard.press("ArrowRight");
  await expect(marked).toHaveText("25");
  await expect(marked).toBeFocused();
  await page.keyboard.press("ArrowDown");
  // a week on is the next month's first days
  await head(pop, /^June\s*1998$/);
  await expect(marked).toHaveText("1");
  await page.keyboard.press("PageUp");
  await head(pop, /^May\s*1998$/);
  // Enter takes the day the keys moved to, even pressed before the focus has followed
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await expect(field(page)).toHaveValue("05/31/1998");
  await expect(pop).toBeHidden();
  // the year's and the month's views are a button away, and lead back to the days
  await trigger(page).click();
  // the head's buttons are named by what they show, and say what they do
  await expect(pop.getByTitle("Choose month")).toHaveAccessibleName("May");
  await expect(pop.getByTitle("Choose year")).toHaveAccessibleDescription("Choose year");
  await pop.getByTitle("Choose year").click();
  await head(pop, /^\d{4} – \d{4}$/);
  await pop.getByRole("button", { name: "Previous decade" }).click();
  await expect(pop.locator(".dp-years .dp-cell")).toHaveCount(12);
  await pop.getByRole("button", { name: "Next decade" }).click();
  await pop.locator(".dp-years .dp-cell", { hasText: "1999" }).click();
  await head(pop, /^1999$/);
  await pop.getByRole("button", { name: "Next year" }).click();
  await head(pop, /^2000$/);
  await pop.getByRole("button", { name: "Previous year" }).click();
  await pop.locator(".dp-months .dp-cell").nth(11).click();
  await head(pop, /^December\s*1999$/);
  // in the years and the months too, Enter takes what the keys moved to, even pressed at once
  await pop.getByTitle("Choose year").click();
  await pop.locator(".dp-years [data-dp-focus]").focus();
  await page.keyboard.press("End");
  await page.keyboard.press("Enter");
  await head(pop, /^2007$/);
  await page.keyboard.press("Home");
  await page.keyboard.press("Enter");
  await head(pop, /^January\s*2007$/);
  // Escape closes it, takes nothing, and the focus is the button's again
  await page.keyboard.press("Escape");
  await expect(pop).toBeHidden();
  await expect(trigger(page)).toBeFocused();
  await expect(field(page)).toHaveValue("05/31/1998");
  // Clear empties the field
  await trigger(page).click();
  await pop.getByRole("button", { name: "Clear" }).click();
  await expect(field(page)).toHaveValue("");
  // a date that is none is said where it stands
  await field(page).fill("31/31/1998");
  await field(page).blur();
  await expect(page.locator(".dp-error")).toHaveText("Invalid date. Use DD.MM.YYYY, MM/DD/YYYY, or YYYY-MM-DD.");
  expect(problems).toEqual([]);
});

test("the calendar holds at 320 px, in German", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 760 });
  await open(page, "/de/account/profile");
  await trigger(page).click();
  const pop = calendar(page);
  await pop.locator(".dp-years .dp-cell", { hasText: "2000" }).click();
  await pop.locator(".dp-months .dp-cell").nth(2).click();
  await expect(pop.locator(".dp-grid .dp-day")).toHaveCount(42);
  // all of it is inside the window, and the page has not grown sideways
  const box = await pop.boundingBox();
  expect(box?.x ?? -1).toBeGreaterThanOrEqual(0);
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(320);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(320);
  await pop.locator(".dp-grid .dp-day:not(.is-outside)", { hasText: /^17$/ }).click();
  await expect(field(page)).toHaveValue("17.03.2000");
});
