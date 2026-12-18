import { expect, type Page, test } from "@playwright/test";

import { STATISTICS, TODAY, asked, button, changes, mondayOf, open, sound, world } from "./admin-central.ts";

// The administration's statistics (crates/central-web/src/islands/admin/stats.rs)
// in a real browser against a stand-in Central (admin-central.ts): one
// read for the chosen period, the figures and tables made of its counts,
// nothing but counts, and every way a read can fail. Central's own rules
// for the read are tested on PostgreSQL (central-postgres's admin_stats.rs).

test.use({ serviceWorkers: "block" });

const day = (days: number) => new Date(days * 86_400 * 1000).toISOString().slice(0, 10);
const reads = (seen: Parameters<typeof asked>[0], from = 0) => asked(seen, from).filter((r) => r?.action === "statistics");
const card = (page: Page, id: string) => page.locator("section.card").filter({ has: page.locator(`#${id}`) });
const cells = (page: Page, id: string, row: number) => card(page, id).locator("tbody tr").nth(row).locator("th, td");

test("the last 30 days: figures, games by format, leagues, hosts and retention, all counts", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/stats");
  await expect(page.locator("h1")).toHaveText("Statistics");
  const figures = page.getByRole("list", { name: "The period at a glance" }).locator("li");
  await expect(figures).toHaveCount(5);
  expect(reads(seen)).toEqual([{ action: "statistics", days: 30 }]);
  await expect(page.locator(".admin-lead")).toContainText("Nothing here names an account.");
  await expect(page.getByText(/Casual games never reach Baylee Central/)).toBeVisible();
  // under the island, the client's downloads as the server read them (tests/data/downloads.json), every release open
  const downloads = page.locator(".admin-downloads");
  await expect(downloads).toBeVisible();
  await expect(downloads).toContainText("downloads, not people");
  await expect(downloads.locator("details[open] tfoot th, details[open] tfoot td")).toHaveText(
    ["All releases", "4,034", "100", "4,134", "1,989", "51", "2,040", "875", "16", "891", "7,065"],
  );
  // the figures
  await expect(figures.nth(0)).toContainText("Accounts1,234People's accounts now; AI players beside them: 7");
  await expect(figures.nth(1)).toContainText("New accounts10");
  await expect(figures.nth(2)).toContainText("Ranked games55Finished in the period. Void: 5% · with an AI player: 20%");
  await expect(figures.nth(3)).toContainText("People against AI33%Won by the person 3 · lost 5 · drawn 1");
  await expect(figures.nth(4)).toContainText(
    `Active people17Signed in during the 24 hours before the sweep of ${day(TODAY)}; in the 7 days before it: 61`,
  );
  // by format, every format in its order, with what took how long
  await expect(card(page, "admin-stats-formats-title").locator("thead th")).toHaveText(
    ["Format", "Finished", "Void", "AI fill-in", "Carousel", "With an AI", "Median", "9 in 10 within"],
  );
  await expect(cells(page, "admin-stats-formats-title", 0)).toHaveText(["Standard", "40", "5%", "6", "4", "25%", "about 21 min", "about 40 min"]);
  await expect(cells(page, "admin-stats-formats-title", 1)).toHaveText(["Highlander", "5", "17%", "1", "0", "20%", "–", "–"]);
  await expect(cells(page, "admin-stats-formats-title", 2)).toHaveText(["Commander", "10", "0%", "0", "0", "0%", "–", "–"]);
  // by week, newest first, from the period's first week on
  const weeks = card(page, "admin-stats-weeks-title").locator("tbody tr");
  await expect(weeks.first().locator("th")).toHaveText(day(mondayOf(TODAY)));
  await expect(weeks.last().locator("th")).toHaveText(day(mondayOf(TODAY - 29)));
  // the season's leagues, a player still placing as unranked
  await expect(cells(page, "admin-stats-leagues-title", 0)).toHaveText(["Standard", "Unranked", "12", "0"]);
  await expect(cells(page, "admin-stats-leagues-title", 1)).toHaveText(["Standard", "Gold", "8", "2"]);
  await expect(cells(page, "admin-stats-leagues-title", 2)).toHaveText(["Commander", "Diamond", "1", "1"]);
  await expect(cells(page, "admin-stats-hosts-title", 0)).toHaveText(["https://play.baylee.app", "45", "82%"]);
  await expect(cells(page, "admin-stats-hosts-title", 1)).toHaveText(["https://garden.example", "10", "18%"]);
  // retention: this week's accounts, then last week's, and no week to come
  const retention = card(page, "admin-stats-retention-title");
  await expect(retention.locator("thead th")).toHaveCount(14);
  await expect(retention.locator("thead th").nth(2)).toHaveText("Week 0");
  const now = cells(page, "admin-stats-retention-title", 0);
  await expect(now.nth(0)).toHaveText(day(mondayOf(TODAY)));
  await expect(now.nth(1)).toHaveText("3");
  await expect(now.nth(2)).toHaveText("3100%");
  await expect(now.nth(3)).toHaveText("");
  const before = cells(page, "admin-stats-retention-title", 1);
  await expect(before.nth(2)).toHaveText("480%");
  await expect(before.nth(3)).toHaveText("240%");
  await expect(before.nth(4)).toHaveText("");
  // counts only: no account is linked or named
  await expect(page.locator(".admin-page a[href*='/admin/users/']")).toHaveCount(0);
  expect(changes(seen)).toEqual([]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("another period is one more read for it; reading again asks for the same period", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/stats");
  const figures = page.getByRole("list", { name: "The period at a glance" }).locator("li");
  await expect(figures).toHaveCount(5);
  await page.getByLabel("Period", { exact: true }).selectOption({ label: "Last 7 days" });
  await expect(figures.nth(1)).toContainText("New accounts5");
  await expect(figures.nth(2)).toContainText("Ranked games50");
  await expect(card(page, "admin-stats-weeks-title").locator("tbody tr").last().locator("th")).toHaveText(day(mondayOf(TODAY - 6)));
  await page.getByLabel("Period", { exact: true }).selectOption({ label: "Last 365 days" });
  await expect(card(page, "admin-stats-weeks-title").locator("tbody tr").last().locator("th")).toHaveText(day(mondayOf(TODAY - 364)));
  await button(page, "Refresh").click();
  await expect.poll(() => w.statsAsked).toEqual([30, 7, 365, 365]);
  expect(reads(seen).map((r) => r?.days)).toEqual([30, 7, 365, 365]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("a period with nothing in it says so in each place", async ({ page }) => {
  const w = world({
    statistics: (days: number) => ({
      ...STATISTICS(days), new_accounts: [], games: [], people_against_ai: { wins: 0, losses: 0, draws: 0 },
      leagues: [], hosts: [], durations: [], activity: [], retention: [], cohorts: [],
    }),
  });
  const { problems } = await open(page, w, "/en/account/admin/stats");
  const figures = page.getByRole("list", { name: "The period at a glance" }).locator("li");
  await expect(figures.nth(2)).toContainText("Ranked games0Finished in the period. Void: – · with an AI player: –");
  await expect(figures.nth(3)).toContainText("People against AI–No game between a person and an AI player");
  await expect(figures.nth(4)).toContainText("Active people–Not counted yet");
  await expect(page.getByText("No season is running.")).toBeVisible();
  await expect(page.getByText("No ranked game finished in the period.")).toBeVisible();
  await expect(page.getByText("No account was made in the last twelve weeks.")).toBeVisible();
  await expect(cells(page, "admin-stats-formats-title", 0)).toHaveText(["Standard", "0", "–", "0", "0", "–", "–", "–"]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("a read that fails is said and tried again; a lost role is said as such", async ({ page }) => {
  const w = world({ failing: { statistics: 0 } });
  const { seen, problems } = await open(page, w, "/en/account/admin/stats");
  await expect(page.getByRole("alert")).toBeVisible();
  w.failing = {};
  await button(page, "Try again").click();
  await expect(page.getByRole("list", { name: "The period at a glance" }).locator("li")).toHaveCount(5);
  // the role gone meanwhile: Central refuses, and the page says why
  w.admin = false;
  const from = seen.length;
  await button(page, "Refresh").click();
  await expect(page.getByRole("alert")).toHaveText("Your account no longer holds the administrator role.");
  expect(reads(seen, from)).toEqual([{ action: "statistics", days: 30 }]);
  expect(changes(seen)).toEqual([]);
  expect(problems).toEqual([]);
});

test("in German: its words, and a share written with a space", async ({ page }) => {
  const w = world();
  const { problems } = await open(page, w, "/de/account/admin/stats");
  await expect(page.locator("h1")).toHaveText("Statistik");
  const figures = page.getByRole("list", { name: "Der Zeitraum auf einen Blick" }).locator("li");
  await expect(figures.nth(0)).toContainText("Konten1.234");
  await expect(figures.nth(3)).toContainText("Menschen gegen KI33 %");
  await expect(cells(page, "admin-stats-leagues-title", 0)).toHaveText(["Standard", "Unplatziert", "12", "0"]);
  await sound(page);
  expect(problems).toEqual([]);
});
