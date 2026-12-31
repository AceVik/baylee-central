import { expect, test, type Locator } from "@playwright/test";

import { axe, onlyDesktop, targets, watch } from "./check.ts";

const PAGES = [
  "",
  "download",
  "gateways",
  "faq",
  "security",
  "donate",
  "contact",
  "impressum",
  "privacy",
  "terms",
  "fan-content",
  "signin",
  "register",
  "reset",
  "account",
  "account/security",
  "account/chat",
  "account/contacts",
  "account/notifications",
  "account/privacy",
  "nope",
];
const LANGS = ["en"];
const WIDTHS = [320, 375, 768, 1024, 1440, 2560];

for (const lang of LANGS) {
  for (const slug of PAGES) {
    for (const scheme of ["light", "dark"] as const) {
      test(`${lang}/${slug} in ${scheme}: WCAG 2.2 AA, nothing from elsewhere, no error`, async ({ page, baseURL }) => {
        const problems = watch(page, baseURL ?? "", slug === "nope");
        // The Impressum starts its puzzle once it has loaded (owner,
        // 10.12.2026); the service that answers it is Baylee's and does not
        // run here, so the challenge is held open and the page is checked
        // while it solves (impressum.spec.ts checks the details it shows).
        if (slug === "impressum") await page.route("**/site/impressum/challenge**", () => new Promise<void>(() => {}));
        await page.emulateMedia({ colorScheme: scheme });
        const response = await page.goto(`/${lang}/${slug}`);
        expect(response?.status()).toBe(slug === "nope" ? 404 : 200);
        await expect(page.locator("h1")).toHaveCount(1);
        expect(await axe(page)).toEqual([]);
        expect(await targets(page)).toEqual([]);
        expect(problems).toEqual([]);
      });
    }
  }
}

// a test for each size of the window, so that each has its own time and they
// run beside each other: a size loads every page
for (const width of WIDTHS) {
  for (const height of [width < 1024 ? 812 : 900, 360]) {
    test(`no page needs sideways scrolling at ${width}×${height}`, async ({ page }, info) => {
      onlyDesktop(info, "sets its own window size, so the project's size is irrelevant");
      await page.setViewportSize({ width, height });
      for (const slug of PAGES) {
        await page.goto(`/en/${slug}`);
        const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
        expect(wide, slug).toBeLessThanOrEqual(0);
      }
    });
  }
}

for (const width of [375, 1440]) {
  test(`nor while signed in at ${width} px, where the bar names the account`, async ({ page }, info) => {
    onlyDesktop(info, "sets its own window size, so the project's size is irrelevant");
    await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
    await page.setViewportSize({ width, height: width < 1024 ? 812 : 900 });
    for (const slug of ["", "download", "account", "account/chat"]) {
      await page.goto(`/en/${slug}`);
      await expect(page.locator("a.nav-account")).toHaveAttribute("href", "/en/account");
      const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
      expect(wide, slug).toBeLessThanOrEqual(0);
    }
  });
}

test("the skip link comes first and moves to the content", async ({ page }) => {
  await page.goto("/en/download");
  await page.keyboard.press("Tab");
  const skip = page.locator("a.skip");
  await expect(skip).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/#main$/);
});

test("the big logo opens Baylee's album, Escape closes it and focus returns", async ({ page }) => {
  await page.goto("/en/");
  const logo = page.locator("button.memorial-open");
  await logo.focus();
  await page.keyboard.press("Enter");
  const album = page.locator("dialog#album");
  await expect(album).toBeVisible();
  // the book has opened (its cover swings away first: album.spec.ts)
  await expect(album).not.toHaveAttribute("data-folding");
  await expect(album.locator("h2")).toHaveText("Baylee");
  expect(await axe(page)).toEqual([]);
  // one chapter at a time: the tabs and the arrows turn the pages
  await expect(album.locator('[role="tabpanel"]:visible')).toHaveCount(1);
  await album.locator("#chapter-tab-3").click();
  await expect(album.locator("#chapter-3")).toBeVisible();
  await expect(album.locator("#chapter-1")).toBeHidden();
  await page.keyboard.press("ArrowRight");
  await expect(album.locator("#chapter-tab-4")).toBeFocused();
  await expect(album.locator("[data-chapter-count]")).toHaveText("4 / 8");
  // one photograph at a time, its words beneath it
  await album.locator('[data-photo-step="1"]').first().click();
  await expect(album.locator("[data-caption]")).toHaveText("Baylee looking out from the flowered duvet.");
  // the full photograph, to zoom into; Escape closes it, then the album
  await album.locator(".album-photo-open").click();
  const viewer = page.locator("dialog#photo-viewer");
  await expect(viewer).toBeVisible();
  await expect(viewer.locator("[data-viewer-image]")).toHaveAttribute("src", /memorial\/full\/baylee-2/);
  await viewer.locator('[data-zoom="1"]').click();
  await expect(viewer.locator("[data-zoom-level]")).toHaveText("150 %");
  await page.keyboard.press("Escape");
  await expect(viewer).toBeHidden();
  await page.keyboard.press("Escape");
  await expect(album).toBeHidden();
  await expect(logo).toBeFocused();
});

test("a page of the album turns as a leaf that leaves nothing behind, and a photograph is laid on the one before", async ({ page }) => {
  await page.goto("/en/");
  await page.locator("button.memorial-open").click();
  const album = page.locator("dialog#album");
  await expect(album).toBeVisible();
  await expect(album).not.toHaveAttribute("data-folding");
  const turning = album.locator("[data-turning]");
  // A button pressed from within the page, and what the press left in the
  // book read in the same task: a leaf lasts under a second, which a busy
  // machine may spend between a click and a look.
  const press = (selector: string) =>
    page.evaluate((which) => {
      const book = document.querySelector("#album");
      const button = book?.querySelector(which);
      if (button instanceof HTMLElement) button.click();
      const leaf = book?.querySelector(".story-turning-leaf");
      return {
        leaves: book?.querySelectorAll(".story-turning-leaf").length ?? 0,
        way: leaf?.classList.contains("forward") ? "forward" : leaf?.classList.contains("backward") ? "backward" : "",
        strips: leaf?.querySelectorAll(".leaf-strip").length ?? 0,
        hidden: leaf?.getAttribute("aria-hidden") ?? "",
        under: book?.querySelectorAll(".story-under").length ?? 0,
        laid: book?.querySelectorAll(".photo-preview img.under").length ?? 0,
      };
    }, selector);
  // going on: the chapter being left lifts away as a leaf of strips, hidden from a screen reader
  expect(await press('[data-chapter-step="1"]')).toMatchObject({ leaves: 1, way: "forward", strips: 10, hidden: "true" });
  await expect(album.locator("#chapter-2")).toBeVisible();
  await expect(turning).toHaveCount(0);
  // going back: the earlier chapter is laid down over the one being left
  expect(await press('[data-chapter-step="-1"]')).toMatchObject({ leaves: 1, way: "backward", under: 1 });
  await expect(turning).toHaveCount(0);
  await expect(album.locator("#chapter-1")).toBeVisible();
  // the copies carry no second id into the page
  expect(await page.evaluate(() => document.querySelectorAll("#chapter-1").length)).toBe(1);
  // a turn before the last one ended makes way for the next
  await press('[data-chapter-step="1"]');
  expect(await press('[data-chapter-step="1"]')).toMatchObject({ leaves: 1 });
  await expect(turning).toHaveCount(0);
  await expect(album.locator("[data-chapter-count]")).toHaveText("3 / 8");
  // a photograph lies on the one before until it has settled
  expect(await press('[data-photo-step="1"]')).toMatchObject({ laid: 1 });
  await expect(album.locator(".photo-preview img:not([hidden])")).toHaveCount(1);
  await expect(album.locator(".photo-preview img.under")).toHaveCount(0);
});

test("with less motion the album changes its page and its photograph at once", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/en/");
  await page.locator("button.memorial-open").click();
  const album = page.locator("dialog#album");
  await album.locator('[data-chapter-step="1"]').click();
  await expect(album.locator("#chapter-2")).toBeVisible();
  await expect(album.locator("[data-turning]")).toHaveCount(0);
  await album.locator('[data-photo-step="1"]').first().click();
  await expect(album.locator(".photo-preview img:not([hidden])")).toHaveCount(1);
  await expect(album.locator(".photo-preview img.under")).toHaveCount(0);
});

test("whoever types her name sees a cat walk by, and a field keeps what is typed into it", async ({ page }) => {
  await page.goto("/en/gateways");
  const paws = page.locator(".paws");
  // into a field it is a search like any other
  await page.locator("#dir-find").pressSequentially("baylee");
  await expect(paws).toHaveCount(0);
  await page.locator("#dir-find").fill("");
  await page.locator("h1").click();
  await page.keyboard.type("Baylee");
  await expect(paws).toHaveCount(1);
  await expect(paws).toHaveAttribute("aria-hidden", "true");
  expect(await paws.locator(".paw").count()).toBeGreaterThanOrEqual(6);
  // nothing in the way of the page, and nothing left of it afterwards
  expect(await paws.evaluate((trail) => getComputedStyle(trail).pointerEvents)).toBe("none");
  expect(await axe(page)).toEqual([]);
  await expect(paws).toHaveCount(0, { timeout: 8000 });
});

test("each card number explains itself by keyboard", async ({ page }) => {
  await page.goto("/en/#cards");
  const tip = page.locator("button[popovertarget=tip-generated]");
  const note = page.locator("#tip-generated");
  await tip.focus();
  // Where the browser has interest invokers, the keyboard's focus shows the
  // explanation by itself after half a second, and Escape puts it away for
  // as long as the focus stays. Pressing Enter before that moment would be a
  // race with the focus (opened, closed, then opened by the focus after all),
  // so the focus's own showing is waited for.
  if (await page.evaluate(() => "interestForElement" in HTMLButtonElement.prototype)) {
    await expect(note).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(note).toBeHidden();
  }
  // The button itself, in every browser.
  await page.keyboard.press("Enter");
  await expect(note).toBeVisible();
  await expect(note).toContainText("not yet tested by hand");
  await page.keyboard.press("Escape");
  await expect(note).toBeHidden();
});

test("the contact form hydrates, checks before it sends, and says what failed", async ({ page }) => {
  await page.goto("/en/contact");
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await page.getByRole("button", { name: "Send message" }).click();
  await expect(page.getByRole("alert")).toHaveText("Write a message first.");
  await expect(page.locator("#contact-message")).toHaveAttribute("aria-invalid", "true");
  await page.locator("#contact-message").fill("Hello");
  await page.locator("#contact-email").fill("not an address");
  await page.getByRole("button", { name: "Send message" }).click();
  await expect(page.getByRole("alert")).toHaveText("This does not look like an e-mail address.");
  await page.locator("#contact-email").fill("");
  await page.getByRole("button", { name: "Send message" }).click();
  // No feedback service runs here: the form says so and keeps the text.
  await expect(page.getByRole("alert")).toContainText("could not be sent");
  await expect(page.locator("#contact-message")).toHaveValue("Hello");
  // Sent: the form goes, and its confirmation takes the focus.
  await page.route("**/site/contact", (route) => route.fulfill({ status: 201, body: "" }));
  await page.getByRole("button", { name: "Send message" }).click();
  await expect(page.getByRole("heading", { name: "Thank you" })).toBeFocused();
});

test("the Impressum's puzzle starts by itself and fails gracefully without the feedback service", async ({ page }) => {
  await page.goto("/de/impressum");
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  // no click: the puzzle starts once the page has loaded, and fails here
  await expect(page.getByRole("alert")).toContainText("konnten nicht geladen werden");
  await expect(page.getByRole("button", { name: "Angaben anzeigen" })).not.toBeFocused();
  await page.getByRole("button", { name: "Angaben anzeigen" }).click();
  await expect(page.getByRole("alert")).toContainText("konnten nicht geladen werden");
  // the button went while solving; back after a click, it takes the focus again
  await expect(page.getByRole("button", { name: "Angaben anzeigen" })).toBeFocused();
});

test("on a phone the menu button opens the sections, and Escape closes them", async ({ page, isMobile }) => {
  test.skip(!isMobile, "phones only");
  await page.goto("/de/");
  const nav = page.locator("#nav");
  await expect(nav).toBeHidden();
  const button = page.locator(".menu-btn");
  await button.click();
  await expect(nav).toBeVisible();
  await expect(nav.getByRole("link", { name: "Kontakt" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(nav).toBeHidden();
  await expect(button).toBeFocused();
});

test("the language menu opens from the bar, offers this page in German, and closes with Escape", async ({ page }) => {
  await page.goto("/en/download");
  const menu = page.locator("details.lang");
  await menu.locator("summary").click();
  const german = menu.getByRole("link", { name: /Deutsch/ });
  await expect(german).toBeVisible();
  await expect(german).toHaveAttribute("href", "/de/download");
  await page.keyboard.press("Escape");
  await expect(german).toBeHidden();
  await expect(menu.locator("summary")).toBeFocused();
});

test("the download offers every other system from its menu", async ({ page }) => {
  await page.goto("/en/");
  const more = page.locator(".dl-more");
  await more.locator("summary").click();
  await expect(more.locator(".menu-item")).not.toHaveCount(0);
  for (const href of await more.locator(".menu-item").evaluateAll((all) => all.map((a) => a.getAttribute("href")))) {
    // a file on GitHub, or Android's card, where what a test version is stands beside it
    expect(href).toMatch(/^https:\/\/github\.com\/|^\/en\/download#android-arm64$/);
  }
  // a press outside closes it
  await page.locator("h1").click();
  await expect(more.locator(".menu")).toBeHidden();
});

test("a screenshot opens large, the arrows step, and Escape closes it", async ({ page }) => {
  await page.goto("/en/");
  const shots = page.locator(".shot-open");
  // the screenshots come from a Baylee checkout (BAYLEE_SRC); a build without one has none
  test.skip((await shots.count()) === 0, "built without Baylee's screenshots");
  await shots.nth(1).scrollIntoViewIfNeeded();
  await shots.nth(1).click();
  const viewer = page.locator("dialog#shot-viewer");
  await expect(viewer).toBeVisible();
  // the first two places show whichever recordings the build has (shots.rs)
  const still = async (place: number): Promise<string> => (await shots.nth(place).getAttribute("data-still")) ?? "";
  const [first, second] = [await still(0), await still(1)];
  expect(first).toMatch(/\/shot-[a-z-]+-1200\./);
  expect(second).toMatch(/\/shot-(adventure|game-log)-1200\./);
  await expect(viewer.locator("[data-shot-image]")).toHaveAttribute("src", second);
  await expect(viewer.locator("[data-shot-caption] strong")).toHaveText(/^(Adventure:|The game log)$/);
  await page.keyboard.press("ArrowRight");
  await expect(viewer.locator("[data-shot-image]")).toHaveAttribute("src", /shot-table-ring-1200/);
  await viewer.locator('[data-shot-step="-1"]').click();
  await page.keyboard.press("ArrowLeft");
  await expect(viewer.locator("[data-shot-image]")).toHaveAttribute("src", first);
  expect(await axe(page)).toEqual([]);
  await page.keyboard.press("Escape");
  await expect(viewer).toBeHidden();
  await expect(shots.nth(1)).toBeFocused();
});

test("a gateway's address is copied from its card, and the page says so", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("/en/");
  const card = page.locator(".gw").first();
  const copy = card.locator("button[data-copy]");
  await expect(copy).toBeVisible();
  await copy.click();
  await expect(copy).toHaveAttribute("data-copied", "");
  await expect(copy).toHaveText("Copied");
  await expect(page.getByRole("status").filter({ hasText: "Address copied." })).toHaveCount(1);
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(await copy.getAttribute("data-copy"));
  await expect(copy).not.toHaveAttribute("data-copied", "", { timeout: 4000 });
  await expect(copy).toHaveText("Copy address");
});

test("the start page fetches no WebAssembly, however far it is read", async ({ page }) => {
  const wasm: string[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith(".wasm")) wasm.push(request.url());
  });
  await page.goto("/en/", { waitUntil: "load" });
  await page.locator("#trust").scrollIntoViewIfNeeded();
  await page.locator("footer.foot").scrollIntoViewIfNeeded();
  await page.waitForTimeout(1200);
  expect(wasm).toEqual([]);
  // the form is a page of its own, one step from here
  await page.locator('#trust a[href="/en/contact"]').click();
  await expect(page.locator("#contact-message")).toBeVisible();
});

test("the gateway directory finds by name or address, narrows, sorts and lays out, and its address says what is shown", async ({ page }) => {
  await page.goto("/en/gateways");
  const field = page.getByRole("searchbox", { name: "Find a gateway" });
  const cards = page.locator("[data-directory] > li:visible");
  const count = page.locator("[data-dir-count]");
  const every = page.getByRole("button", { name: /^All/ });
  const online = page.getByRole("button", { name: /^Online/ });
  await expect(cards).toHaveCount(7);
  // the directory in numbers, from the server: five of seven online, and
  // what the online ones report added up
  await expect(page.locator(".dir-stat")).toHaveCount(4);
  await expect(page.locator(".dir-stat dt")).toHaveText(["Online now", "Players online", "Games running", "Open tables"]);
  await expect(page.locator(".dir-stat dd .num")).toHaveText(["5", "44", "12", "4"]);
  await expect(page.locator(".dir-stat-of")).toHaveText("/ 7");
  // each chip says how many it would show
  await expect(every).toHaveText(/7$/);
  await expect(online).toHaveText(/5$/);
  await expect(count).toHaveText("7 of 7 shown");
  await field.fill("kitchen");
  await expect(cards).toHaveCount(1);
  await expect(count).toHaveText("1 of 7 shown");
  await expect(page).toHaveURL(/\/en\/gateways\?q=kitchen$/);
  await field.press("Escape");
  await expect(cards).toHaveCount(7);
  await online.click();
  await expect(online).toHaveAttribute("aria-pressed", "true");
  await expect(every).toHaveAttribute("aria-pressed", "false");
  await expect(cards).toHaveCount(5);
  await expect(page).toHaveURL(/\?show=online$/);
  // Kitchen is the one that is offline
  await field.fill("kitchen");
  await expect(page.locator("[data-no-match]")).toBeVisible();
  await page.getByRole("button", { name: "Show all" }).click();
  await expect(cards).toHaveCount(7);
  await expect(field).toBeFocused();
  await expect(count).toHaveText("7 of 7 shown");
  await expect(every).toHaveAttribute("aria-pressed", "true");
  await expect(page).toHaveURL(/\/en\/gateways$/);
  // a pressed chip pressed again shows all
  await online.click();
  await online.click();
  await expect(cards).toHaveCount(7);
  // by name Atelier comes first; recommended is the server's order again
  const sort = page.getByRole("combobox", { name: "Sort by" });
  await sort.selectOption("name");
  await expect(cards.first()).toContainText("Atelier");
  await expect(page).toHaveURL(/\?sort=name$/);
  await sort.selectOption("players");
  await expect(cards.first()).toContainText("Tavern of the Seven Lands");
  await sort.selectOption("tables");
  await expect(cards.first()).toContainText("Sanctuary");
  await sort.selectOption("");
  await expect(cards.first()).toContainText("Sanctuary");
  // the list, where a row has the room for it
  const list = page.getByRole("button", { name: "List", exact: true });
  if (await list.isVisible()) {
    await list.click();
    await expect(list).toHaveAttribute("aria-pressed", "true");
    await expect(page.locator("[data-directory]")).toHaveAttribute("data-view", "list");
    await expect(page).toHaveURL(/\?view=list$/);
    expect(await axe(page)).toEqual([]);
    expect(await targets(page)).toEqual([]);
    await page.getByRole("button", { name: "Cards", exact: true }).click();
    await expect(page.locator("[data-directory]")).not.toHaveAttribute("data-view", /.*/);
  }
  // Ctrl+K finds the field from anywhere on the page
  await page.locator("h1").click();
  await page.keyboard.press("Control+k");
  await expect(field).toBeFocused();

  // the address asks for a view, and gets it
  await page.goto("/en/gateways?q=sanc&show=online&sort=name");
  await expect(cards).toHaveCount(1);
  await expect(cards.first()).toContainText("Sanctuary");
  await expect(field).toHaveValue("sanc");
  await expect(online).toHaveAttribute("aria-pressed", "true");
  await expect(sort).toHaveValue("name");
  // there are no official gateways, and no chip for them: an old address
  // that asked for them shows every gateway
  await page.goto("/en/gateways?show=official");
  await expect(cards).toHaveCount(7);
  await expect(every).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("[data-show]")).toHaveText([/^All/, /^Online/, /^With open tables/, /^Current version/]);
  // what it asks for and the page does not offer is left out
  await page.goto("/en/gateways?show=nothing&sort=%3Cscript%3E&view=sideways");
  await expect(cards).toHaveCount(7);
  await expect(every).toHaveAttribute("aria-pressed", "true");
  await expect(sort).toHaveValue("");
  await expect(page).toHaveURL(/\/en\/gateways$/);
});

test("no gateway is called official, on the start page or in the directory", async ({ page }) => {
  // the synthetic directory names Central's official origin; the site does not show it as such
  for (const [path, word] of [
    ["/en/", /\bofficial\b/i],
    ["/en/gateways", /\bofficial\b/i],
    ["/de/", /\boffiziell/i],
    ["/de/gateways", /\boffiziell/i],
  ] as const) {
    await page.goto(path);
    const gateways = page.locator("li.gw");
    await expect(gateways.first()).toContainText("Sanctuary");
    for (const card of await gateways.all()) await expect(card).not.toContainText(word);
    await expect(page.locator(".gw-official, .gw-is-official, [data-official]")).toHaveCount(0);
    // nor anywhere else in what the page says about gateways ("Unofficial Fan Content" is another matter)
    const section = path.endsWith("/") ? page.locator("#gateways") : page.locator("main");
    await expect(section).not.toContainText(word);
  }
});

test("what is typed before the islands run stays when they take the forms over", async ({ page }) => {
  // the WebAssembly is held back until the fields are filled
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  await page.route("**/assets/islands.*.wasm", async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/en/contact");
  await page.locator("#contact-name").fill("Early");
  await page.locator("#contact-message").fill("Typed before the islands ran");
  release();
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(page.locator("#contact-name")).toHaveValue("Early");
  await expect(page.locator("#contact-message")).toHaveValue("Typed before the islands ran");
  // and the form works with it: the count follows the text that was there,
  // and what is typed next
  await expect(page.locator("#contact-count")).toContainText("28");
  await page.locator("#contact-message").press("End");
  await page.keyboard.type("!");
  await expect(page.locator("#contact-count")).toContainText("29");
});

test("the next accessibility check sees a newly unlabelled button and its repair", async ({ page }) => {
  await page.setContent('<html lang="en"><title>Test</title><main><h1>Test</h1><button>Submit</button></main></html>');
  expect(await axe(page)).toEqual([]);
  await page.locator("button").evaluate((button) => { button.textContent = ""; });
  expect(await axe(page)).toContainEqual(expect.stringMatching(/^button-name: /));
  await page.locator("button").evaluate((button) => { button.textContent = "Submit"; });
  expect(await axe(page)).toEqual([]);
});

test("the sign-in and the registration keep what was typed before the islands ran", async ({ page }) => {
  let { promise: held, resolve: release } = Promise.withResolvers<void>();
  await page.route("**/assets/islands.*.wasm", async (route) => {
    await held;
    await route.continue();
  });
  // both forms stand in dialogs, which their addresses open
  await page.goto("/en/signin");
  const signin = page.locator("#auth-signin");
  await signin.getByLabel("Sign-in name").fill("early_erika");
  await expect(signin.getByRole("button", { name: "Sign in", exact: true })).toBeDisabled();
  release();
  await expect(signin.getByRole("button", { name: "Sign in", exact: true })).toBeEnabled();
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(signin.getByLabel("Sign-in name")).toHaveValue("early_erika");
  ({ promise: held, resolve: release } = Promise.withResolvers<void>());
  await page.goto("/en/register");
  const register = page.locator("#auth-register");
  await register.getByLabel("Sign-in name").fill("early_erika");
  await register.getByLabel("Display name").fill("Erika");
  await register.getByLabel("I am 13 or older.").check();
  await expect(register.getByRole("button", { name: "Create account", exact: true })).toBeDisabled();
  release();
  await expect(register.getByRole("button", { name: "Create account", exact: true })).toBeEnabled();
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  await expect(register.getByLabel("Sign-in name")).toHaveValue("early_erika");
  await expect(register.getByLabel("I am 13 or older.")).toBeChecked();
  // the island knows them too: only the missing password is named
  await register.getByRole("button", { name: "Create account" }).click();
  await expect(register.locator(".error[role=alert]")).not.toContainText(/name/i);
});

test("the first screen says what Baylee is, offers the download and shows the game", async ({ page, isMobile }) => {
  await page.goto("/en/");
  // measured with the page's own faces, as a reader sees it once they arrive
  await page.evaluate(async () => {
    await document.fonts.ready;
  });
  const heading = page.locator("h1");
  await expect(heading).toContainText("Magic: The Gathering");
  await expect(heading).toContainText("rules engine");
  const viewport = page.viewportSize();
  if (viewport === null) throw new Error("no viewport");
  /** Whether the element's box lies wholly within the first screen. */
  const within = async (selector: string) => {
    const box = await page.locator(selector).first().boundingBox();
    return box !== null && box.y >= 0 && box.y + box.height <= viewport.height && box.x >= 0 && box.x + box.width <= viewport.width;
  };
  expect(await within("h1")).toBe(true);
  const shot = page.locator(".hero-shot");
  // the download, the one action, is in the first screen; so is the lead on
  // a desktop, while a phone shows the game's picture and the download first
  // (beside a recording, which production always has) and the lead below
  if (!isMobile || (await shot.count()) > 0) expect(await within(".hero .dl-main")).toBe(true);
  if (!isMobile) expect(await within(".hero .lead")).toBe(true);
  // the recordings come from a Baylee checkout (BAYLEE_SRC); a build without one has none
  test.skip((await shot.count()) === 0, "built without Baylee's screenshots");
  const picture = shot.locator("img");
  await expect(picture).toBeVisible();
  // the picture's middle is in the first screen, at once, without a scroll
  const box = await picture.boundingBox();
  if (box === null) throw new Error("the recording has no box");
  expect(box.y + box.height / 2).toBeLessThan(viewport.height);
  if (!isMobile) expect(await within(".hero-shot img")).toBe(true);
  // drawn at its own shape, and the credit beside it
  expect(Math.abs(box.width / box.height - 1200 / 703)).toBeLessThan(0.02);
  await expect(shot.locator("figcaption")).toContainText("Card images: Scryfall · © Wizards of the Coast");
  // nothing tints, fades or covers it once the page has settled
  const look = await picture.evaluate((img) => {
    const style = getComputedStyle(img);
    const rect = img.getBoundingClientRect();
    const top = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
    return { filter: style.filter, opacity: style.opacity, covered: top !== img };
  });
  expect(look).toEqual({ filter: "none", opacity: "1", covered: false });
});

for (const size of [{ width: 1280, height: 720 }, { width: 1366, height: 650 }, { width: 1100, height: 700 }]) {
  test(`at ${size.width}×${size.height} on short screens and in long languages the first screen still holds the heading, the download and the game`, async ({ page }, info) => {
    onlyDesktop(info, "sets its own window sizes, so the project's size is irrelevant");
    await page.setViewportSize(size);
    for (const lang of ["en", "de", "fr", "ru", "pt-br"]) {
      await page.goto(`/${lang}/`);
      await page.evaluate(() => document.fonts.ready.then(() => undefined));
      const shots = await page.locator(".hero-shot").count();
      // the short screens' rules apply beside a recording, which production
      // always has; a build without one keeps the heading in the first screen
      for (const selector of ["h1", ...(shots > 0 ? [".hero .dl-main", ".hero-shot img"] : [])]) {
        const box = await page.locator(selector).first().boundingBox();
        expect(box, `${lang} ${size.width}×${size.height}: ${selector}`).not.toBeNull();
        if (box === null) continue;
        expect(box.y + box.height, `${lang} ${size.width}×${size.height}: ${selector}`).toBeLessThanOrEqual(size.height);
      }
    }
  });
}

test("the painting, not the recording, is the start page's largest paint", async ({ page }, info) => {
  onlyDesktop(info, "the desktop's first screen is the one measured");
  await page.goto("/en/");
  test.skip((await page.locator(".hero-shot").count()) === 0, "built without Baylee's screenshots");
  const largest = await page.evaluate(
    () =>
      new Promise<string>((resolve) => {
        new PerformanceObserver((list) => {
          const entries = list.getEntries();
          const element = (entries[entries.length - 1] as unknown as { element: Element | null }).element;
          resolve(element?.closest(".hero-shot") ? "recording" : element?.closest(".sky-painting") ? "painting" : (element?.tagName ?? "none"));
        }).observe({ type: "largest-contentful-paint", buffered: true });
      }),
  );
  expect(largest).not.toBe("recording");
});

test("on a phone the heading, the game and the download share the first screen in long languages too", async ({ page, isMobile }) => {
  test.skip(!isMobile, "a phone's first screen");
  for (const lang of ["en", "de", "fr", "ru", "pt-br", "ja"]) {
    await page.goto(`/${lang}/`);
    await page.evaluate(async () => {
      await document.fonts.ready;
    });
    const height = page.viewportSize()?.height ?? 0;
    const shots = await page.locator(".hero-shot").count();
    for (const selector of ["h1", ".hero .dl-main"]) {
      const box = await page.locator(selector).first().boundingBox();
      expect(box, `${lang}: ${selector}`).not.toBeNull();
      if (box === null) continue;
      // the download is the first screen's only when the recording moved it there
      if (selector === ".hero .dl-main" && shots === 0) continue;
      expect(box.y + box.height, `${lang}: ${selector}`).toBeLessThanOrEqual(height);
    }
  }
});

/** The file the browser drew. */
const chosen = (image: Locator): Promise<string> => image.evaluate((node) => (node as HTMLImageElement).currentSrc);

test("a recording's loop moves only without reduced motion; otherwise its still poster stands", async ({ page }, info) => {
  onlyDesktop(info, "the pictures' choice depends on the motion setting, not the window");
  for (const motion of ["no-preference", "reduce"] as const) {
    await page.emulateMedia({ reducedMotion: motion });
    await page.goto("/en/");
    // (the gallery's get their source once they are in sight, the hero's
    // once the page has loaded)
    const loops = page.locator(".shot-open picture, .hero-shot picture[data-movings]");
    // the loops come from a Baylee checkout (BAYLEE_SRC); a build without them has none
    test.skip((await loops.count()) === 0, "built without Baylee's looping recordings");
    for (const picture of await loops.all()) {
      await picture.scrollIntoViewIfNeeded();
      await expect(picture.locator("source[media]")).toHaveCount(1);
      // the AVIF loop is the first source, under its condition, the poster after it
      const order = await picture.evaluate((node) =>
        Array.from(node.children).map((child) => `${child.tagName.toLowerCase()}:${child.getAttribute("type") ?? ""}:${child.getAttribute("media") ?? ""}`),
      );
      expect(order[0]).toBe("source:image/avif:(prefers-reduced-motion: no-preference)");
      expect(order.at(-1)).toBe("img::");
      const image = picture.locator("img");
      await expect(image).toHaveJSProperty("complete", true);
      // a poster stands until its loop has arrived
      const poster = /\/shot-[a-z-]+-(still-(640|1200)\.[0-9a-f]+\.avif|(640|1200)\.[0-9a-f]+\.webp)$/;
      if (motion === "reduce") await expect.poll(() => chosen(image), motion).toMatch(poster);
      else await expect.poll(() => chosen(image), motion).toMatch(/\/shot-[a-z]+(-[a-z]+)?-(640|1200)\.[0-9a-f]+\.avif$/);
    }
  }
});

test("the first screen's picture is there without a script, and moves once the page has loaded", async ({ browser, page, isMobile }) => {
  const context = await browser.newContext({ javaScriptEnabled: false, viewport: page.viewportSize() });
  const quiet = await context.newPage();
  await quiet.goto("/en/");
  const still = quiet.locator(".hero-shot img");
  // the shot comes from a Baylee checkout (BAYLEE_SRC); a build without one has none
  test.skip((await still.count()) === 0, "built without Baylee's recordings");
  await expect(still).toHaveJSProperty("complete", true);
  expect(await still.evaluate((image) => (image as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  expect(await chosen(still)).toMatch(/\.webp$|-still-/);
  await context.close();
  await page.goto("/en/");
  const moving = page.locator(".hero-shot source[data-moving-source]");
  await expect(moving).toHaveCount(1);
  // a phone is offered the smaller recording alone
  const widths = ((await moving.getAttribute("srcset")) ?? "").split(", ").map((file) => file.split(" ")[1]);
  expect(widths).toEqual(isMobile ? ["640w"] : ["640w", "1200w"]);
});

test("what stands on the first screen does not wait to be revealed", async ({ page }) => {
  await page.goto("/en/download");
  await expect(page.locator("[data-seen]").first()).toBeAttached();
  await page.goto("/en/");
  // what lies further down keeps its entrance
  await expect(page.locator("#trust .reveal").first()).toBeAttached();
  await expect(page.locator("#trust [data-seen]")).toHaveCount(0);
});

test("the download page counts the client's downloads and folds every release until asked", async ({ page }) => {
  await page.goto("/en/download");
  const counts = page.locator("#download-counts");
  // the server's reading (tests/data/downloads.json): the newest release and all of them
  await expect(counts).toContainText("downloads, not people");
  await expect(counts.locator(".dl-counts").first().locator("tfoot td")).toHaveText(["2,442", "7,065"]);
  const every = counts.locator("details.dl-counts-every");
  await expect(every.locator("table")).toBeHidden();
  await every.locator("summary").click();
  await expect(every.locator("tbody tr")).toHaveCount(3);
  await expect(every.locator("tfoot th")).toHaveText("All releases");
  // a table wider than the window scrolls in its own frame, never the page
  expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBeLessThanOrEqual(0);
});
