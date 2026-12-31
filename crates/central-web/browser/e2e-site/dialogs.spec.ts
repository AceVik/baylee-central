import { expect, test, type Page } from "@playwright/test";

import { axe, onlyDesktop, targets, watch } from "./check.ts";

/** Presses the bar's sign-in link; on a phone it lies in the menu. */
async function ask(page: Page): Promise<void> {
  const menu = page.locator(".menu-btn");
  if (await menu.isVisible()) await menu.click();
  await page.locator("a.nav-account").click();
}

test("signing in opens over the page that asked, and fetches its WebAssembly only then", async ({ page, baseURL }) => {
  const problems = watch(page, baseURL ?? "");
  const wasm: string[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith(".wasm")) wasm.push(request.url());
  });
  await page.goto("/en/faq");
  await page.waitForLoadState("load");
  await page.waitForTimeout(1200);
  expect(wasm).toEqual([]);
  const dialog = page.locator("#auth-signin");
  await expect(dialog).toBeHidden();

  await ask(page);
  await expect(dialog).toBeVisible();
  // the dialog has its address (one step in the history), and the page that
  // asked stays beneath it
  await expect(page).toHaveURL(/\/en\/signin$/);
  await expect(page.locator("main h1")).toHaveText("Questions and answers");
  // the keyboard is in the first field, and what is typed before the
  // island runs stays
  const name = dialog.getByLabel("Sign-in name");
  await expect(name).toBeFocused();
  await name.fill("early_erika");
  await expect(dialog.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
  expect(wasm).toHaveLength(1);
  await expect(name).toHaveValue("early_erika");
  // the password never has a name a browser could send it under
  const password = dialog.locator("#signin-password");
  await expect(password).not.toHaveAttribute("name", /.*/);
  await expect(name).not.toHaveAttribute("name", /.*/);

  // the eye inside the field shows what was typed, and hides it again
  const eye = dialog.getByRole("button", { name: "Show the password" });
  await password.fill("violet lantern harbour");
  await expect(password).toHaveAttribute("type", "password");
  await eye.click();
  await expect(eye).toHaveAttribute("aria-pressed", "true");
  await expect(password).toHaveAttribute("type", "text");
  await expect(password).toHaveValue("violet lantern harbour");
  await eye.click();
  await expect(password).toHaveAttribute("type", "password");

  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);

  // an empty form is refused in place
  await name.fill("");
  await dialog.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(dialog.getByRole("alert")).toHaveText("Enter your sign-in name and password.");
  expect(problems).toEqual([]);
});

test("the two dialogs lead to each other, and close by Escape, their button and the veil", async ({ page }) => {
  await page.goto("/en/");
  await ask(page);
  const signin = page.locator("#auth-signin");
  const register = page.locator("#auth-register");
  await expect(signin).toBeVisible();

  await signin.getByRole("link", { name: "Create one" }).click();
  await expect(register).toBeVisible();
  await expect(signin).toBeHidden();
  // the form's address replaces the other's: still one step in the history
  await expect(page).toHaveURL(/\/en\/register$/);
  await expect(register.getByLabel("Sign-in name")).toBeFocused();
  await expect(register.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
  // each password has an eye of its own
  const eyes = register.getByRole("button", { name: "Show the password" });
  await expect(eyes).toHaveCount(2);
  await eyes.first().click();
  await expect(register.locator("#register-password")).toHaveAttribute("type", "text");
  await expect(register.locator("#register-repeat")).toHaveAttribute("type", "password");
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);

  await register.getByRole("link", { name: "Sign in" }).click();
  await expect(signin).toBeVisible();
  await expect(register).toBeHidden();
  await expect(page).toHaveURL(/\/en\/signin$/);

  // closing goes that one step back, to the page that asked
  await page.keyboard.press("Escape");
  await expect(signin).toBeHidden();
  await expect(page).toHaveURL(/\/en\/$/);

  await ask(page);
  await expect(signin).toBeVisible();
  await signin.getByRole("button", { name: "Close" }).click();
  await expect(signin).toBeHidden();
  await expect(page).toHaveURL(/\/en\/$/);

  await ask(page);
  await expect(signin).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(signin).toBeHidden();
  await expect(page).toHaveURL(/\/en\/$/);
});

test("a link to the registration in a page's text opens the dialog too; a modifier key keeps the link", async ({ page, context }) => {
  await page.goto("/en/");
  const link = page.locator('main a[href$="/register"]').first();
  await link.scrollIntoViewIfNeeded();
  await link.click();
  await expect(page.locator("#auth-register")).toBeVisible();
  await page.keyboard.press("Escape");
  const opened = context.waitForEvent("page");
  await link.click({ modifiers: ["ControlOrMeta"] });
  const tab = await opened;
  await tab.waitForLoadState("domcontentloaded");
  expect(new URL(tab.url()).pathname).toBe("/en/register");
  await expect(page.locator("#auth-register")).toBeHidden();
});

test("the addresses for signing in and registering show their dialog over the start page, and closing it leaves for the start page", async ({ page }) => {
  for (const slug of ["signin", "register"]) {
    await page.goto(`/en/${slug}`);
    const dialog = page.locator(`#auth-${slug}`);
    await expect(dialog).toBeVisible();
    await expect(dialog.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
    const eye = dialog.getByRole("button", { name: "Show the password" }).first();
    await eye.click();
    await expect(eye).toHaveAttribute("aria-pressed", "true");
    // the dialog stood open as the page came: there is no step to go back to
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(page).toHaveURL(/\/en\/$/);
  }
});

test("without script the link leads to the page", async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto("/en/faq");
  const menu = page.locator(".menu-btn");
  if (await menu.isVisible()) await menu.click();
  await page.locator("a.nav-account").click();
  await expect(page).toHaveURL(/\/en\/signin$/);
  await context.close();
});

// The step after a registration is a card with a heading, and in German
// that heading is one long word. The dialog's card is a grid: its column
// took the word's width and the dialog cut the step off at its edge
// (12.11.2026). The stand-in Central of this suite registers nobody, so
// the step's heading is put where the island puts it and measured there:
// once with the German word, which hyphenation breaks, and once with a word
// no language hyphenates, which only the card's own width can hold.
for (const [what, word] of [
  ["the German heading", "Dein Wiederherstellungscode"],
  ["a word nothing hyphenates", "MMMMMMMMMMMMMMMMMMMMMMMMMMMMMM"],
] as const) {
  test(`a step with a long word in its heading stays inside the registration dialog at 320 px: ${what}`, async ({ page }, info) => {
    onlyDesktop(info, "sets its own window size, so the project's size is irrelevant");
    await page.setViewportSize({ width: 320, height: 760 });
    await page.goto("/de/");
    await ask(page);
    await page.locator("#auth-signin a[href$='/register']").click();
    const dialog = page.locator("#auth-register");
    await expect(dialog).toBeVisible();
    await expect(dialog.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
    const measured = await dialog.evaluate((el, text) => {
      const steps = el.querySelector("#register-steps");
      if (steps === null) return null;
      const step = document.createElement("section");
      step.className = "card step";
      const heading = document.createElement("h2");
      heading.textContent = text;
      step.append(heading);
      steps.replaceChildren(step);
      const edge = el.getBoundingClientRect().right + 0.5;
      const beyond = [...el.querySelectorAll("*")]
        .filter((node) => {
          const box = node.getBoundingClientRect();
          return box.width > 0 && box.right > edge;
        })
        .map((node) => `${node.tagName.toLowerCase()}.${node.className}`);
      return { beyond, scroll: el.scrollWidth - el.clientWidth, lines: Math.round(heading.getBoundingClientRect().height / parseFloat(getComputedStyle(heading).lineHeight)) };
    }, word);
    expect(measured).not.toBeNull();
    expect(measured?.beyond).toEqual([]);
    expect(measured?.scroll).toBe(0);
    // the word broke and did not run out of the card
    expect(measured?.lines).toBeGreaterThanOrEqual(2);
  });
}

// The owner, 12.11.2026: with a scrollbar the dialogs looked broken at their
// right edge, and registering may take more room where there is some. The
// card scrolls inside the dialog's rounded edge, on a thin bar in the
// page's ink with no track; the registration is wider than signing in.
test("a dialog that needs more room scrolls its card on a thin bar, and the registration is wider where there is room", async ({ page }, info) => {
  await page.setViewportSize({ width: info.project.name === "phone" ? 412 : 1300, height: 560 });
  await page.goto("/de/faq");
  await ask(page);
  const signin = page.locator("#auth-signin");
  await expect(signin).toBeVisible();
  // the layout's width, which an opening transition's scale does not change
  const signinWidth = await signin.evaluate((dialog) => (dialog as HTMLElement).offsetWidth);
  await signin.locator("a[href$='/register']").click();
  const register = page.locator("#auth-register");
  await expect(register).toBeVisible();
  // the keyboard is in the first field, not on the scrolling dialog
  await expect(register.locator("#register-name")).toBeFocused();
  const measured = await register.evaluate((dialog) => {
    const style = getComputedStyle(dialog);
    return {
      scrolls: dialog.scrollHeight > dialog.clientHeight,
      bar: style.scrollbarWidth,
      track: style.scrollbarColor.split(") ").pop(),
      // the bar runs inside a transparent border as tall as the corner
      border: [style.borderTopColor, parseFloat(style.borderTopWidth) >= parseFloat(style.borderTopRightRadius)],
      edge: [style.outlineStyle, style.outlineWidth],
      width: (dialog as HTMLElement).offsetWidth,
    };
  });
  expect(measured.scrolls).toBe(true);
  expect(measured.bar).toBe("thin");
  expect(measured.track).toBe("rgba(0, 0, 0, 0)");
  expect(measured.border).toEqual(["rgba(0, 0, 0, 0)", true]);
  expect(measured.edge).toEqual(["solid", "1px"]);
  if (info.project.name === "phone") {
    // no room to spare: both as wide as the screen allows
    expect(measured.width).toBe(signinWidth);
  } else {
    expect(measured.width).toBeGreaterThanOrEqual(640);
    expect(measured.width).toBeGreaterThan(signinWidth + 100);
  }
  // it scrolls to its last control, and back to the close button
  await register.evaluate((dialog) => dialog.scrollTo({ top: dialog.scrollHeight }));
  await expect(register.getByRole("button", { name: "Account anlegen" })).toBeInViewport();
  await register.evaluate((dialog) => dialog.scrollTo({ top: 0 }));
  await expect(register.locator(".auth-close")).toBeInViewport();
  await page.waitForTimeout(400);
  expect(await targets(page)).toEqual([]);
});

test("signed in, a gateway's button opens the dialog that hands it to the client", async ({ page, baseURL }) => {
  const problems = watch(page, baseURL ?? "");
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}");
    if (body.operation !== "account_summary") return route.fulfill({ status: 401, body: "rejected\n" });
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({
        result: "account_summary", identity: { account: Array.from({ length: 16 }, (_, i) => ({ 6: 0x70, 8: 0x80 })[i] ?? 0x10 + i), epoch: 1 },
        username: "erika", display_name: "Erika", tag: 0x1a2b,
        source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
      }),
    });
  });
  const dialog = page.locator("#auth-pair");
  const plain = dialog.getByRole("link", { name: "Open without auto sign-in" });
  for (const path of ["/en/gateways", "/en/"]) {
    await page.goto(path);
    const buttons = page.locator("a[data-gw-open]");
    // the first opening is what starts the island, with the gateway already
    // on the dialog: it once panicked there and said "Loading …" for ever
    const first = buttons.first();
    const origin = (await first.getAttribute("data-gw-open")) ?? "";
    await first.click();
    await expect(dialog).toBeVisible();
    await expect(dialog.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
    await expect(dialog.locator(".gw-pair-origin")).toHaveText(origin);
    await expect(dialog.locator("#gw-pair-password")).toBeVisible();
    await expect(dialog.getByRole("button", { name: "Open & sign in" })).toBeVisible();
    await expect(plain).toHaveAttribute("href", `baylee://gateway/add?origin=${encodeURIComponent(origin)}`);
    expect(await axe(page)).toEqual([]);
    expect(await targets(page)).toEqual([]);
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
  }

  // another gateway's button, with the island running: its own address
  await page.goto("/en/gateways");
  const second = page.locator("a[data-gw-open]").nth(1);
  const other = (await second.getAttribute("data-gw-open")) ?? "";
  await page.locator("a[data-gw-open]").first().click();
  await expect(plain).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await second.click();
  await expect(dialog.locator(".gw-pair-origin")).toHaveText(other);
  await expect(plain).toHaveAttribute("href", `baylee://gateway/add?origin=${encodeURIComponent(other)}`);
  // Close and reopen before the browser delivers the queued close event.
  const again = await page.evaluate(async () => {
    const pair = document.querySelector<HTMLDialogElement>("#auth-pair");
    const link = document.querySelector<HTMLAnchorElement>("a[data-gw-open]");
    if (!pair || !link) throw new Error("Missing pairing dialog or gateway");
    const closed = new Promise<void>((done) => pair.addEventListener("close", () => done(), { once: true }));
    pair.close();
    link.click();
    await closed;
    return link.dataset.gwOpen ?? "";
  });
  await expect(dialog).toHaveAttribute("data-origin", again);
  await expect(dialog.locator(".gw-pair-origin")).toHaveText(again);
  await expect(plain).toHaveAttribute("href", `baylee://gateway/add?origin=${encodeURIComponent(again)}`);
  expect(problems).toEqual([]);
});
