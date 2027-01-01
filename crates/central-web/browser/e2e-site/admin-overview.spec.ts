import { expect, test } from "@playwright/test";

import { NAV, NAV_PATHS, asked, button, nav, open, sound, tabs, world } from "./admin-central.ts";

// The administration's navigation (the area's sidebar,
// crates/central-web/src/site/pages/account.rs) and its first view
// (islands/admin/overview.rs) in a real browser against a stand-in Central
// (admin-central.ts): only an administrator sees either, and anyone else's
// browser asks Central for no administration's read at all.

// a route does not see what a service worker fetches: the canned Worker
test.use({ serviceWorkers: "block" });

const PAGES = [
  ["/en/account/admin/overview", "Administration"],
  ["/en/account/admin/users", "Accounts"],
  [`/en/account/admin/users/${"0a".repeat(16)}`, "An account"],
  ["/en/account/admin/games", "Ranked games"],
  ["/en/account/admin/stats", "Statistics"],
  ["/en/account/admin/gateways", "Gateways"],
  ["/en/account/admin/audit", "Audit log"],
  ["/en/account/admin/legacy", "Legacy accounts"],
  ["/en/account/admin/ai", "AI players"],
  [`/en/account/admin/ai/${"0a".repeat(16)}`, "AI player"],
  ["/en/account/admin/assistant", "Assistant"],
  ["/en/account/admin/feedback-tokens", "Feedback tokens"],
  ["/en/account/admin", "Reset a login"],
] as const;

/** The pages under a page of the navigation, by their title: whose they are. */
const UNDER: Record<string, string> = { "An account": "Accounts", "AI player": "AI players" };

// a test a page, so that each has its own time and they run beside each other;
// the reported pictures' page too (its moderation is picture.spec.ts's)
for (const [path, title] of [...PAGES, ["/en/account/admin/pictures", "Reported profile pictures"] as const]) {
  test(`without the role ${path.slice("/en/account/".length)} says so, has no navigation and asks nothing`, async ({ page }) => {
    const { seen, problems } = await open(page, world({ admin: false }), path);
    await expect(page.locator("h1")).toHaveText(title);
    await expect(page.getByText("This page is only for administrators.")).toBeVisible();
    // the sidebar shows the account's rubrics, as on every other page
    await expect(nav(page)).toHaveCount(0);
    await expect(page.locator(".frame-nav").getByRole("link", { name: "Profile", exact: true })).toBeVisible();
    // (the language menu names the page itself in each language)
    await expect(page.locator(".frame a[href*='/account/admin']:visible")).toHaveCount(0);
    await expect(page.locator(":is(table, .admin-figures, .admin-gws, form):not(.admin-only *)")).toHaveCount(0);
    // what the server renders for administrators beside the island (the download counts under the statistics) stays hidden
    await expect(page.locator(".admin-only:visible")).toHaveCount(0);
    expect(seen.filter((body) => body.operation === "admin")).toEqual([]);
    expect(problems).toEqual([]);
  });
}

test("without the role the account leads nowhere there, and a note written by hand grants nothing", async ({ page }) => {
  const w = world({ admin: false });
  const { seen, problems } = await open(page, w, "/en/account");
  await expect(page.locator("section.me")).toBeVisible();
  await expect(page.locator("a[href*='/account/admin']")).toHaveCount(0);
  // the browser's note that an administrator is signed in grants nothing: written by hand, the page says the same, and the island takes it away
  await page.evaluate(() => localStorage.setItem("baylee-central-admin", "1"));
  await page.goto("/en/account/admin/overview");
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(page.getByText("This page is only for administrators.")).toBeVisible();
  await expect(nav(page)).toHaveCount(0);
  await expect(page.locator(".frame-nav").getByRole("link", { name: "Profile", exact: true })).toBeVisible();
  await expect.poll(() => page.evaluate(() => [document.documentElement.hasAttribute("data-admin"), localStorage.getItem("baylee-central-admin")])).toEqual([false, null]);
  expect(seen.filter((body) => body.operation === "admin")).toEqual([]);
  await sound(page);
  expect(problems).toEqual([]);
});

// the page that resets a login included
for (const [path, title] of PAGES) {
  test(`an administrator finds the navigation on ${path.slice("/en/account/".length)}`, async ({ page }) => {
    const { problems } = await open(page, world(), path);
    await expect(page.locator("h1")).toHaveText(title);
    const links = nav(page).getByRole("link");
    await expect(links).toHaveText(NAV);
    expect(await links.evaluateAll((all) => all.map((a) => a.getAttribute("href")))).toEqual(NAV_PATHS);
    // where the page is
    const current = await links.evaluateAll((all) => all.map((a) => a.getAttribute("aria-current")));
    const at = NAV.indexOf(title === "Administration" ? "Overview" : (UNDER[title] ?? title));
    expect(current).toEqual(NAV.map((_, i) => (i === at ? (title in UNDER ? "true" : "page") : null)));
    // in place of the account's rubrics, which the first link leads back to
    await expect(page.locator(".frame-nav .frame-own:visible")).toHaveCount(0);
    expect(problems).toEqual([]);
  });
}

test("the account's overview leads an administrator to the navigation, and the keyboard goes through it", async ({ page }) => {
  const w = world();
  const { problems } = await open(page, w, "/en/account");
  // the account area's overview leads to the administration's
  const link = page.locator(".admin-card").getByRole("link", { name: "Overview", exact: true });
  await expect(link).toHaveAttribute("href", "/en/account/admin/overview");
  await link.click();
  await expect(page).toHaveURL(/\/en\/account\/admin\/overview$/);
  // the keyboard goes through it in its order
  await page.goto("/en/account/admin/overview");
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  const links = nav(page).getByRole("link");
  await tabs(page, links.first(), NAV.slice(1).map((name) => nav(page).getByRole("link", { name, exact: true })));
  expect(problems).toEqual([]);
});

test("the overview counts, leads to the work, and says what waits", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/overview");
  const tiles = page.locator(".admin-tiles > li");
  await expect(tiles).toHaveCount(8);
  await expect(tiles.locator(".admin-figure-label")).toHaveText([
    "Accounts", "Awaiting approval", "Open reports", "Gateways in the list", "AI players", "Assistant", "Administrators", "Left to move",
  ]);
  await expect(tiles.locator(".admin-figure-value")).toHaveText(["6", "4", "7", "1", "0", "Off", "2", "3"]);
  const sub = (at: number) => tiles.nth(at).locator(".admin-figure-sub");
  await expect(sub(0)).toHaveText("2 new this week, 1 moved from the official gateway.");
  await expect(sub(1)).toHaveText("Approve each only after checking who runs its address.");
  await expect(sub(2)).toHaveText("New crashes waiting for you: 2.");
  await expect(sub(3)).toHaveText("1 online now, 1 disabled, 2 live tokens.");
  await expect(sub(4)).toHaveText("0 switched on, 0 in a game now.");
  await expect(sub(5)).toHaveText("Requests today: 0 of 2,000.");
  await expect(sub(6)).toHaveText("Every change they make is in the audit log.");
  await expect(sub(7)).toHaveText(/^Accounts of the official gateway that have not moved yet, until .+2026\.$/);
  // what asks for attention says so in its colour too
  await expect(tiles.nth(1)).toHaveClass(/admin-figure-warn/);
  await expect(tiles.nth(2)).toHaveClass(/admin-figure-warn/);
  await expect(tiles.nth(0)).not.toHaveClass(/admin-figure-warn/);
  await expect(tiles.nth(5)).not.toHaveClass(/admin-figure-warn/);
  const go = tiles.locator("a");
  await expect(go).toHaveText([
    "All accounts", "Review gateways", "Triage reports", "Approved gateways", "Manage AI players", "Provider and limits", "Audit log", "Legacy accounts",
  ]);
  expect(await go.evaluateAll((all) => all.map((a) => a.getAttribute("href")))).toEqual([
    "/en/account/admin/users", "/en/account/admin/gateways#state=pending", "/en/account/admin/feedback", "/en/account/admin/gateways#state=approved",
    "/en/account/admin/ai", "/en/account/admin/assistant", "/en/account/admin/audit", "/en/account/admin/legacy",
  ]);
  // the figures are cards of one size, four abreast on a wide page: two full rows
  const boxes = await tiles.evaluateAll((all) => all.map((li) => {
    const box = li.getBoundingClientRect();
    return { top: Math.round(box.top), width: Math.round(box.width), height: Math.round(box.height) };
  }));
  expect(new Set(boxes.map((box) => box.height)).size).toBe(1);
  expect(new Set(boxes.map((box) => box.width)).size).toBe(1);
  expect(boxes.map((box) => box.top)).toEqual([...Array(4).fill(boxes[0].top), ...Array(4).fill(boxes[4].top)]);
  // a whole card leads to its work: a click beside its link's words follows the link
  expect(await tiles.nth(0).evaluate((li) => {
    const box = li.getBoundingClientRect();
    return document.elementFromPoint(box.left + box.width / 2, box.top + 12)?.closest("a")?.getAttribute("href") ?? null;
  })).toBe("/en/account/admin/users");
  // seven reads (and the AI players' list), and nothing that changes
  expect(asked(seen).map((r) => r?.action).sort()).toEqual(["assistant_settings", "chat_media", "legacy_accounts", "overview", "registration", "report_facets", "telegram"]);
  expect(asked(seen).find((r) => r?.action === "report_facets")?.filter).toMatchObject({ statuses: ["new"] });
  await sound(page);
  await tabs(page, button(page, "Refresh"), [...(await go.all())]);
  // the approved gateways' link opens their filter
  await go.nth(3).click();
  await expect(page).toHaveURL(/\/en\/account\/admin\/gateways#state=approved$/);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(button(page, "Approved 1")).toHaveAttribute("aria-pressed", "true");
  expect(problems).toEqual([]);
});

test("a calm overview, and a figure whose read gives nothing keeps its place and says so", async ({ page }) => {
  const w = world({ legacy: null, reports: null });
  w.gateways = w.gateways.filter((g) => g.state !== "pending");
  await open(page, w, "/en/account/admin/overview");
  const tiles = page.locator(".admin-tiles > li");
  // every figure stands where it always stands, whatever was read
  await expect(tiles.locator(".admin-figure-label")).toHaveText([
    "Accounts", "Awaiting approval", "Open reports", "Gateways in the list", "AI players", "Assistant", "Administrators", "Left to move",
  ]);
  for (const at of [2, 7]) {
    await expect(tiles.nth(at).locator(".admin-figure-value")).toHaveText("–");
    await expect(tiles.nth(at).locator(".admin-figure-sub")).toHaveText("Baylee Central did not say how many there are.");
    await expect(tiles.nth(at)).not.toHaveClass(/admin-figure-(warn|wait)/);
  }
  // their ways to the work stay
  await expect(tiles.nth(2).locator("a")).toHaveAttribute("href", "/en/account/admin/feedback");
  // nothing is still read: no stand-in is left
  await expect(page.locator(".admin-figure-wait")).toHaveCount(0);
  await expect(tiles.nth(1).locator(".admin-figure-value")).toHaveText("0");
  await expect(tiles.nth(1).locator(".admin-figure-sub")).toHaveText("Nothing waits for you.");
  await expect(tiles.nth(1)).not.toHaveClass(/admin-figure-warn/);
  await sound(page);
  // no new crash: the reports' figure is calm
  w.reports = { statuses: [["new", 1]], crashes: 0 };
  w.legacy = { deadline: null, accounts: [] };
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(tiles).toHaveCount(8);
  await expect(tiles.nth(2).locator(".admin-figure-sub")).toHaveText("No new crash. Bugs, ideas and feedback from the players.");
  await expect(tiles.nth(2)).not.toHaveClass(/admin-figure-warn/);
  await expect(tiles.nth(7).locator(".admin-figure-sub")).toHaveText("No deadline is set: the rows stay until the operator sets one.");
});

test("the figures are read again on request, and an assistant that is on and not offered asks for a look", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, "/en/account/admin/overview");
  const tiles = page.locator(".admin-tiles > li");
  await expect(tiles).toHaveCount(8);
  // the page's first reads are through: none of the figures is still a stand-in
  await expect(page.locator(".admin-tiles .admin-figure-wait")).toHaveCount(0);
  await expect(button(page, "Refresh")).not.toHaveAttribute("aria-busy", "true");
  w.assistant.settings.enabled = true;
  w.assistant.usage = { offered: false, resting: true, today: 7, accounts: 2, running: 0 };
  w.reports = { statuses: [["new", 1]], crashes: 0 };
  const from = seen.length;
  await button(page, "Refresh").click();
  await expect(tiles.nth(5).locator(".admin-figure-value")).toHaveText("Paused");
  await expect(tiles.nth(5)).toHaveClass(/admin-figure-warn/);
  await expect(tiles.nth(5).locator(".admin-figure-sub")).toHaveText("Requests today: 7 of 2,000.");
  await expect(tiles.nth(2).locator(".admin-figure-value")).toHaveText("1");
  await expect(tiles.nth(2)).not.toHaveClass(/admin-figure-warn/);
  // what stood stayed while Central answered: the figures were never taken away
  await expect(tiles).toHaveCount(8);
  // the button is no longer busy once all of it is read, one read after another
  await expect(button(page, "Refresh")).not.toHaveAttribute("aria-busy", "true");
  // registration's switch is read again with them
  expect(asked(seen, from).map((r) => r?.action).sort()).toEqual(["assistant_settings", "chat_media", "legacy_accounts", "overview", "registration", "report_facets"]);
  // a service that runs no assistant counts nothing
  delete w.assistant.usage;
  await button(page, "Refresh").click();
  await expect(tiles.nth(5).locator(".admin-figure-value")).toHaveText("On");
  await expect(tiles.nth(5).locator(".admin-figure-sub")).toHaveText("This server runs no assistant, so nothing is counted.");
  await sound(page);
  expect(problems).toEqual([]);
});

test("counts that do not come are said, and asked for again", async ({ page }) => {
  const w = world({ failing: { overview: 503 } });
  const { seen } = await open(page, w, "/en/account/admin/overview");
  await expect(page.getByRole("alert")).toHaveText("Baylee Central did not say how many there are.");
  await expect(page.locator(".admin-tiles")).toHaveCount(0);
  await sound(page);
  w.failing = {};
  const from = seen.length;
  await button(page, "Try again").click();
  await expect(page.locator(".admin-tiles > li")).toHaveCount(8);
  expect(asked(seen, from).map((r) => r?.action)).toEqual(["overview"]);
  // the role gone meanwhile: said as such
  w.admin = false;
  await page.reload();
  await expect(page.getByText("This page is only for administrators.")).toBeVisible();
});

test("German holds at 320 px", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 812 });
  const w = world();
  await open(page, w, "/de/account/admin/overview");
  await expect(page.locator("h1")).toHaveText("Administration");
  const links = nav(page).getByRole("link");
  await expect(links).toHaveText(["Dein Account", "Übersicht", "Statistik", "Protokoll", "Accounts", "Ranked-Partien", "Anmeldung zurücksetzen", "Alte Konten", "Gemeldete Bilder", "Gateways", "KI-Spieler", "Assistent", "Berichte", "Feedback-Tokens"]);
  await expect(page.locator(".admin-tiles .admin-figure-label")).toHaveText([
    "Accounts", "Wartet auf Freigabe", "Offene Meldungen", "Gateways in der Liste", "KI-Spieler", "Assistent", "Administratoren", "Noch umzuziehen",
  ]);
  await sound(page);
});

test("the figures stand from the start, and Central is never asked more than it answers at a time", async ({ page }) => {
  // the stand-in refuses an address's fifth request in flight as Central does (429): none may be refused
  const w = world();
  const refused: number[] = [];
  page.on("response", (response) => {
    if (response.url().endsWith("/api/v1") && response.status() === 429) refused.push(response.status());
  });
  const { problems } = await open(page, w, "/en/account/admin/overview");
  const tiles = page.locator(".admin-tiles > li");
  await expect(tiles).toHaveCount(8);
  await expect(tiles.locator(".admin-figure-value")).toHaveText(["6", "4", "7", "1", "0", "Off", "2", "3"]);
  await expect(page.locator("#registration-title")).toBeVisible();
  await expect(page.getByText("Open: anyone may create an account after solving the proof of work.")).toBeVisible();
  for (let again = 0; again < 3; again += 1) {
    await button(page, "Refresh").click();
    await expect(button(page, "Refresh")).not.toHaveAttribute("aria-busy", "true");
  }
  await expect(tiles.locator(".admin-figure-value")).toHaveText(["6", "4", "7", "1", "0", "Off", "2", "3"]);
  expect(refused).toEqual([]);
  // what registration's switch is for is behind the question mark at its heading's end
  await page.getByRole("button", { name: "What this means – Registration" }).click();
  await expect(page.locator("#registration-title-help")).toBeVisible();
  await expect(page.locator("#registration-title-help")).toHaveText("While closed, new accounts can still join through a personal friend invite.");
  await page.keyboard.press("Escape");
  expect(problems).toEqual([]);
});
