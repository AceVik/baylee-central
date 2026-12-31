// The consent to a browser's sign-in at a gateway (/{lang}/authorize,
// docs/accounts/pairing.md "Signing in at a gateway from the browser"), against a
// stand-in for Central's browser surface and for the gateway's page. What is
// checked here is what no Rust test can see: that the request leaves the
// address at once and is never shown, that the browser goes only where Central
// says, that an early press does nothing, and the page by keyboard, for a
// screen reader, on a phone and in every language.
import { expect, type Page, type Route, test } from "@playwright/test";

import { afterReading, axe, onlyDesktop, schemes, targets, termsDigest } from "./check.ts";

const ACCOUNT = [1, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 10, 11, 12, 13, 14, 15, 16];
const GATEWAY = "https://gateway.example";
const CHALLENGE = "1f".repeat(32);
const STATE = "2e".repeat(32);
const CODE = "3d".repeat(32);
const CODE_BYTES = Array(32).fill(0x3d);
const FRAGMENT = `#gateway=${encodeURIComponent(GATEWAY)}&challenge=${CHALLENGE}&state=${STATE}`;
const LANGS = ["en", "de", "fr", "it", "es", "pt-br", "ru", "ja", "ko", "zh-hans", "zh-hant"];

/** The crypto Worker, canned: a registration and a sign-in that succeed (as in recovery.spec.ts). */
const WORKER = `
self.addEventListener("message", (event) => {
  const m = JSON.parse(event.data);
  const ok = (value) => self.postMessage(JSON.stringify({ id: m.id, ok: value }));
  const bytes = (n, v) => Array(n).fill(v);
  switch (m.op) {
    case "work_start": case "work_end": case "chat_unlock": case "keep": case "login_confirm": return ok({});
    case "work_search": return ok({ counter: m.part + 1 });
    case "enrollment_start": return ok({ message: bytes(32, 3) });
    case "enrollment_finish":
      return ok({ recovery_code: "0000-0000-0000-0000-0000-0000-0000-0000", recovery: bytes(73, 4), record: bytes(64, 5), wrapped_master: bytes(73, 6), document: bytes(16, 7) });
    case "login_start": return ok({ message: bytes(96, 1) });
    case "login_finish": return ok({ message: bytes(64, 2) });
    default: return self.postMessage(JSON.stringify({ id: m.id, error: "failed" }));
  }
});`;

type Body = { operation: string } & Record<string, unknown>;

/** What the stand-in for Central answers, beyond its defaults. */
interface Central {
  served?: boolean;
  signedIn?: boolean;
  /** Seconds since the password was typed. */
  proven?: number;
  target?: Record<string, unknown> | null;
  approved?: Record<string, unknown> | number;
}

async function central(page: Page, says: Central = {}): Promise<Body[]> {
  const seen: Body[] = [];
  const signedIn = says.signedIn ?? true;
  if (signedIn) {
    await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  }
  await page.route("**/api/v1", (route: Route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as Body;
    seen.push(body);
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    const refused = (status = 401) => route.fulfill({ status, body: "account request rejected\n" });
    switch (body.operation) {
      case "web_play_served":
        return says.served === false ? refused() : json({ result: "done" });
      case "account_summary":
        return json({
          result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
          source: "registered", recovery: true, admin: false, signed_in_at: Math.floor(Date.now() / 1000) - (says.proven ?? 60), expires_at: 4_102_444_800,
        });
      case "terms_status":
        return json({ result: "terms_status", current: null, accepted: false });
      case "web_play_target":
        if (says.target === null) return refused();
        return json({ result: "web_play_target", origin: GATEWAY, name: "The Gateway", official: false, terms: null, ...says.target });
      case "web_play_approve":
        if (typeof says.approved === "number") return refused(says.approved);
        return json({ result: "web_play_approved", code: CODE_BYTES, return_to: `${GATEWAY}/play/`, expires_at: Math.floor(Date.now() / 1000) + 60, ...says.approved });
      case "accept_terms":
      case "enrollment_finish":
        return json({ result: "done" });
      case "register_challenge_for":
        return json({ result: "register_work", nonce: "ab".repeat(32), parts: 8, difficulty: 10, memory: 16_384, passes: 1, expires_at: Math.floor(Date.now() / 1000) + 1200 });
      case "register":
        return json({ result: "enrollment", identity: { account: ACCOUNT, epoch: 1 }, ticket: Array(32).fill(5) });
      case "enrollment_start":
        return json({ result: "enrollment_challenge", message: Array(64).fill(6) });
      case "discover":
        return json({ result: "discovery", discovery: { kind: "central", identity: { account: ACCOUNT, epoch: 1 } } });
      case "login_start":
        return json({ result: "login_challenge", attempt: Array(32).fill(7), message: Array(320).fill(8) });
      case "login_finish":
        return json({ result: "browser_session", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", wrapped_master: Array(73).fill(9), expires_at: 4_102_444_800 });
      case "email":
        return json({ result: "email", state: { mail: false, address: null, confirmed_at: null, pending: null, pending_until: null } });
      default:
        return refused();
    }
  });
  // The gateway's page, and nothing else of the world.
  await page.route(`${GATEWAY}/**`, (route) => route.fulfill({ status: 200, contentType: "text/html", headers: { "referrer-policy": "no-referrer" }, body: "<!doctype html><title>Gateway</title><h1>Gateway</h1>" }));
  return seen;
}

const asked = (seen: Body[], operation: string) => seen.filter((body) => body.operation === operation);
const steps = (page: Page) => page.locator("#authorize-steps");
const go = (page: Page) => page.locator("#authorize-go");

test("the request leaves the address at once, the registry's answer is shown, and Continue goes where Central says", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  const elsewhere: string[] = [];
  page.on("request", (request) => {
    if (/(1f){8}|(2e){8}/.test(request.url()) || /(1f){8}|(2e){8}/.test(request.headers().referer ?? "")) elsewhere.push(request.url());
  });
  const seen = await central(page, { target: { name: "baylee.app" } });
  const response = await page.goto(`/en/authorize${FRAGMENT}`);
  // no framing, no address passed on, nothing kept by a cache
  const headers = response?.headers() ?? {};
  expect(headers["content-security-policy"]).toContain("frame-ancestors 'none'");
  expect(headers["x-frame-options"]).toBe("DENY");
  expect(headers["referrer-policy"]).toBe("no-referrer");
  expect(headers["cross-origin-opener-policy"]).toBe("same-origin");
  expect(page.url()).toMatch(/\/en\/authorize$/);

  // the question names the address, never the name the gateway gave itself
  const card = steps(page);
  await expect(card.getByRole("heading", { level: 2 })).toHaveText("Play at gateway.example?");
  await expect(card).toContainText(GATEWAY);
  await expect(card).toContainText("baylee.app");
  await expect(card).toContainText("Erika#1a2b");
  // nothing of the request itself, and no way on but the one button
  expect(await page.content()).not.toContain(CHALLENGE);
  expect(await page.content()).not.toContain(STATE);
  await expect(card.getByRole("link")).toHaveCount(0);

  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${GATEWAY}/**`);
  expect(page.url()).toBe(`${GATEWAY}/play/#code=${CODE}&state=${STATE}`);
  expect(asked(seen, "web_play_target")).toEqual([{ operation: "web_play_target", gateway: GATEWAY }]);
  expect(asked(seen, "web_play_approve")).toEqual([{ operation: "web_play_approve", gateway: GATEWAY, challenge: Array(32).fill(0x1f) }]);
  // the state is the gateway's page's alone: Central never hears it
  expect(JSON.stringify(seen)).not.toContain(STATE);
  expect(elsewhere).toEqual([]);
  // Back does not lead to a consent that was given
  expect(await page.evaluate(() => history.length)).toBeLessThanOrEqual(2);
  expect(problems).toEqual([]);
});

test("the first script takes the fragment, before anything else of the page runs", async ({ page }) => {
  await central(page);
  // No script but the first one: the islands' loader and module are held back.
  await page.route("**/assets/*.{js,wasm}", (route) => (/\/boot\./.test(route.request().url()) ? route.continue() : route.abort()));
  await page.goto(`/en/authorize${FRAGMENT}`);
  expect(await page.evaluate(() => location.href)).not.toContain("#");
  expect(await page.evaluate(() => Object.keys(sessionStorage))).toContain("baylee-authorize");
  expect(await page.evaluate(() => Object.keys(localStorage).filter((key) => (localStorage.getItem(key) ?? "").includes("1f1f")))).toEqual([]);
});

test("the address gateways link answers in the visitor's language, which its address then says", async ({ page }) => {
  await central(page);
  await page.goto(`/authorize${FRAGMENT}`);
  await expect(go(page)).toBeVisible();
  expect(page.url()).toMatch(/\/en\/authorize$/);
  await page.goto("/authorize");
  expect(page.url()).toMatch(/\/en\/authorize$/);
});

test("a press in the first 600 ms does nothing, and neither does one right after the window came back", async ({ page }) => {
  const seen = await central(page);
  await page.goto(`/en/authorize${FRAGMENT}`);
  // pressed in the very moment the button is there
  await page.evaluate(
    () =>
      new Promise<void>((done) => {
        const press = () => {
          const button = document.querySelector<HTMLButtonElement>("#authorize-go");
          if (!button) return false;
          for (let i = 0; i < 20; i += 1) button.click();
          done();
          return true;
        };
        if (!press()) {
          const watch = new MutationObserver(() => {
            if (press()) watch.disconnect();
          });
          watch.observe(document.body, { childList: true, subtree: true });
        }
      }),
  );
  await expect(go(page)).toHaveAttribute("aria-disabled", "true");
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  expect(asked(seen, "web_play_approve")).toEqual([]);
  // another window was in front, and goes away under the click
  await page.evaluate(() => {
    window.dispatchEvent(new Event("focus"));
    document.querySelector<HTMLButtonElement>("#authorize-go")?.click();
  });
  await expect(go(page)).toHaveAttribute("aria-disabled", "true");
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  expect(asked(seen, "web_play_approve")).toEqual([]);
  await go(page).click();
  await page.waitForURL(`${GATEWAY}/**`);
  expect(asked(seen, "web_play_approve")).toHaveLength(1);
});

test("by keyboard alone, with the question read first", async ({ page }) => {
  await central(page);
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(title(page)).toBeFocused();
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await expect(go(page)).toHaveAccessibleDescription("The gateway never needs your password. If one of its pages asks for it, close that page.");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Cancel" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(go(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await page.waitForURL(`${GATEWAY}/play/**`);
});

test("cancelling passes nothing on and forgets the request", async ({ page }) => {
  const seen = await central(page);
  await page.goto(`/en/authorize${FRAGMENT}`);
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(title(page)).toHaveText("Cancelled");
  await expect(title(page)).toBeFocused();
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize"))).toBeNull();
  await page.reload();
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("Nothing to confirm");
  expect(asked(seen, "web_play_approve")).toEqual([]);
});

/** What a link may carry that is not a request, each its own test. */
const NOT_REQUESTS = [
  "#",
  "#x",
  `${FRAGMENT}&return_to=https%3A%2F%2Fevil.example`,
  `${FRAGMENT}&state=${STATE}`,
  // a state that is not 64 lowercase hex digits
  FRAGMENT.replace(STATE, STATE.toUpperCase()),
  FRAGMENT.replace(STATE, STATE.slice(1)),
  FRAGMENT.replace(STATE, `${STATE}0`),
  FRAGMENT.replace(STATE, `${STATE.slice(1)}g`),
  FRAGMENT.replace(STATE, ""),
  FRAGMENT.replace(`&state=${STATE}`, ""),
  FRAGMENT.replace(`&state=${STATE}`, `&state=${STATE}%00`),
  FRAGMENT.replace(CHALLENGE, "1f"),
  FRAGMENT.replace(`&challenge=${CHALLENGE}`, ""),
  `${FRAGMENT}&${"x".repeat(2000)}`,
];

for (const [at, fragment] of NOT_REQUESTS.entries()) {
  test(`a request that is not one (${at + 1}) gets an error page without a way on`, async ({ page }, info) => {
    onlyDesktop(info, "no width changes it");
    const seen = await central(page);
    await page.goto(`/en/authorize${fragment}`);
    await expect(steps(page).getByRole("heading", { level: 2 }), fragment).toHaveText("This link does not work");
    await expect(steps(page).locator("a, button")).toHaveCount(0);
    expect(page.url()).toMatch(/\/en\/authorize$/);
    expect(seen).toEqual([]);
  });
}

test("a request ten minutes old, or from a clock set back, gets the same page", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  for (const at of [Date.now() - 600_001, Date.now() + 60_000]) {
    await page.goto("/en/security");
    await page.evaluate((kept) => sessionStorage.setItem("baylee-authorize", JSON.stringify(kept)), { at, asked: FRAGMENT });
    await page.goto("/en/authorize");
    await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("This link does not work");
  }
  expect(seen).toEqual([]);
});

test("a request that grew old under the open question is not approved", async ({ page }) => {
  const seen = await central(page);
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await page.evaluate(() => {
    const kept = JSON.parse(sessionStorage.getItem("baylee-authorize") ?? "{}") as { at: number; asked: string };
    sessionStorage.setItem("baylee-authorize", JSON.stringify({ ...kept, at: kept.at - 600_000 }));
  });
  await go(page).click();
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("This link does not work");
  await expect(steps(page)).toContainText("more than ten minutes old");
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(page.url()).toMatch(/\/en\/authorize$/);
  expect(asked(seen, "web_play_approve")).toEqual([]);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize"))).toBeNull();
});

test("opened without a request, the page has nothing to confirm and asks for no password", async ({ page }) => {
  const seen = await central(page, { signedIn: false });
  await page.goto("/en/authorize");
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("Nothing to confirm");
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(seen.map((body) => body.operation)).toEqual(["web_play_served"]);
});

test("a gateway Central refuses, and an answer that leads elsewhere, lead nowhere", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  let seen = await central(page, { target: null });
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("Not possible at this gateway");
  await expect(steps(page)).not.toContainText("gateway.example");
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(asked(seen, "web_play_approve")).toEqual([]);
  for (const return_to of ["https://evil.example/play/", `${GATEWAY}.evil.example/play/`, `${GATEWAY}/other/`, "javascript:alert(1)"]) {
    await page.unroute("**/api/v1");
    seen = await central(page, { approved: { return_to } });
    await page.goto("about:blank");
    await page.goto(`/en/authorize${FRAGMENT}`);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
    await expect(steps(page)).toContainText("Try again");
    expect(page.url(), return_to).toMatch(/\/en\/authorize$/);
    expect(await page.content()).not.toContain(CODE);
  }
});

test("while the operator has it turned off, the page says so and asks nothing more", async ({ page }) => {
  const seen = await central(page, { served: false });
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("Not available yet");
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(seen.map((body) => body.operation)).toEqual(["web_play_served"]);
  expect(await axe(page)).toEqual([]);
});

test("nobody signed in: the password is asked for here, and the way back is this page", async ({ page }) => {
  const seen = await central(page, { signedIn: false });
  await page.goto(`/de/authorize${FRAGMENT}`);
  await expect(steps(page).getByRole("heading", { level: 2 })).toHaveText("Melde dich zuerst an");
  await expect(steps(page).getByRole("link", { name: "Anmelden" })).toHaveAttribute("href", "/de/signin?next=/de/authorize");
  await expect(steps(page).getByRole("link", { name: "Konto anlegen" })).toHaveAttribute("href", "/de/register?next=/de/authorize");
  // what asked stays in this tab over the sign-in, and not in any address
  await steps(page).getByRole("link", { name: "Anmelden" }).click();
  await expect(page.locator("#auth-signin")).toBeVisible();
  expect(page.url()).not.toContain("gateway");
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize"))).toContain(CHALLENGE);
  expect(asked(seen, "web_play_target")).toEqual([]);
});

// What a page of the service worker's fetches a route does not see.
test.describe("signing in on the way", () => {
  test.use({ serviceWorkers: "block" });

  test("from the sign-in back to the question, and on to the gateway", async ({ page }) => {
    const seen = await central(page, { signedIn: false });
    await page.route("**/assets/crypto-worker.*.js", (route) => route.fulfill({ contentType: "text/javascript", body: WORKER }));
    await page.goto(`/en/authorize${FRAGMENT}`);
    await steps(page).getByRole("link", { name: "Sign in" }).click();
    await expect(page).toHaveURL(/\/en\/signin\?next=/);
    const signin = page.locator("#auth-signin");
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(signin.locator("leptos-island")).toHaveAttribute("data-hydrated", "");
    await signin.getByLabel("Sign-in name").fill("erika");
    await signin.getByLabel("Password", { exact: true }).fill("violet lantern harbour");
    await signin.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL(/\/en\/authorize$/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
    await page.waitForURL(`${GATEWAY}/**`);
    expect(page.url()).toBe(`${GATEWAY}/play/#code=${CODE}&state=${STATE}`);
    expect(asked(seen, "web_play_approve")).toHaveLength(1);
  });

  test("the sign-in leads on to a page of this site, and brings no request to it", async ({ page }, info) => {
    onlyDesktop(info, "no width changes it");
    const seen = await central(page, { signedIn: false });
    await page.route("**/assets/crypto-worker.*.js", (route) => route.fulfill({ contentType: "text/javascript", body: WORKER }));
    await page.goto(`/en/signin?next=${encodeURIComponent(`/en/authorize${FRAGMENT}`)}`);
    const signin = page.locator("#auth-signin");
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(signin.locator("leptos-island")).toHaveAttribute("data-hydrated", "");
    await expect(signin.getByRole("link", { name: "Create one" })).toHaveAttribute("href", "/en/register?next=%2Fen%2Fauthorize");
    await signin.getByLabel("Sign-in name").fill("erika");
    await signin.getByLabel("Password", { exact: true }).fill("violet lantern harbour");
    await signin.getByRole("button", { name: "Sign in", exact: true }).click();
    await page.waitForURL(/\/en\/authorize$/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(title(page)).toHaveText("Nothing to confirm");
    expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize"))).toBeNull();
    expect(asked(seen, "web_play_target")).toEqual([]);
  });

  test("from a new account back to the question", async ({ page }) => {
    test.slow();
    await central(page, { signedIn: false });
    await page.route("**/assets/crypto-worker.*.js", (route) => route.fulfill({ contentType: "text/javascript", body: WORKER }));
    await page.goto(`/en/authorize${FRAGMENT}`);
    // by way of the other form: both lead back here
    await steps(page).getByRole("link", { name: "Sign in" }).click();
    await expect(page).toHaveURL(/\/en\/signin\?next=/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await page.locator("#auth-signin").getByRole("link", { name: "Create one" }).click();
    await page.waitForURL(/\/en\/register\?next=/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    const register = page.locator("#auth-register");
    await expect(register.getByRole("link", { name: /sign in/i })).toHaveAttribute("href", "/en/signin?next=%2Fen%2Fauthorize");
    await register.getByLabel("Sign-in name").fill("erika");
    await register.getByLabel("Display name").fill("Erika");
    await register.getByLabel("Password", { exact: true }).fill("violet lantern harbour");
    await register.getByLabel("Repeat password").fill("violet lantern harbour");
    await register.getByLabel("I am 13 or older.").check();
    await register.getByRole("checkbox", { name: /I accept the terms of use/ }).check();
    await afterReading(page);
    await register.getByRole("button", { name: "Create account" }).click();
    await page.locator("#code-kept").check({ timeout: 30_000 });
    await page.locator("section[aria-labelledby=code-title]").getByRole("button", { name: "Continue", exact: true }).click();
    await page.waitForURL(/\/en\/authorize$/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(go(page)).toBeVisible();
  });
});

test("a password typed eleven hours ago is asked for again", async ({ page }) => {
  const seen = await central(page, { proven: 11 * 3_600 + 60 });
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(steps(page)).toContainText("This needs a recent sign-in.");
  await expect(steps(page).getByLabel("Password", { exact: true })).toBeVisible();
  expect(asked(seen, "web_play_target")).toEqual([]);
});

const title = (page: Page) => steps(page).getByRole("heading", { level: 2 });
const BROKEN = "This link does not work";
/** What the page says when the browser did not come from the gateway's page. */
const CHANGED = "The request was changed";
/** The game's own page at a gateway, as the clients up to 0.5.4 leave it: by script, and without its name. */
async function fromGame(page: Page, fragment = FRAGMENT, game = GATEWAY): Promise<void> {
  await page.route(`${game}/play/`, (route) =>
    route.fulfill({ status: 200, contentType: "text/html", headers: { "referrer-policy": "no-referrer" }, body: "<!doctype html><title>Game</title><h1>Game</h1>" }),
  );
  await page.goto(`${game}/play/`);
  await leaveGame(page, fragment);
}
/** The same page as the clients from 0.6.0 on leave it: by a link of its own, which names it. */
async function fromNamedGame(page: Page, fragment = FRAGMENT, game = GATEWAY): Promise<void> {
  await page.goto(`${game}/play/`);
  const site = test.info().project.use.baseURL ?? "";
  await page.evaluate((address) => {
    const link = document.createElement("a");
    link.href = address;
    link.referrerPolicy = "origin";
    setTimeout(() => { link.click(); }, 0);
  }, `${site}/authorize${fragment}`);
  await page.waitForURL(/\/authorize/, { waitUntil: "commit" });
}
async function leaveGame(page: Page, fragment: string): Promise<void> {
  const site = test.info().project.use.baseURL ?? "";
  await page.evaluate((address) => { setTimeout(() => { location.assign(address); }, 0); }, `${site}/authorize${fragment}`);
  await page.waitForURL(/\/authorize/, { waitUntil: "commit" });
}
const OTHER = FRAGMENT.replace(CHALLENGE, "5a".repeat(32)).replace(STATE, "6b".repeat(32));
/** Nothing was approved, nothing is held, and there is no way on from here. */
async function nothingPassed(page: Page, seen: Body[], said = BROKEN): Promise<void> {
  await expect(title(page)).toHaveText(said);
  await expect(steps(page)).toContainText("Nothing has been passed on.");
  await expect(steps(page).locator("a, button")).toHaveCount(0);
  expect(page.url()).toMatch(/\/en\/authorize$/);
  expect(asked(seen, "web_play_approve")).toEqual([]);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize"))).toBeNull();
}

test("the game's request is asked about and approved", async ({ page }) => {
  const seen = await central(page);
  await fromGame(page);
  await expect(title(page)).toHaveText("Play at gateway.example?");
  expect(page.url()).toMatch(/\/en\/authorize$/);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${GATEWAY}/**`);
  expect(page.url()).toBe(`${GATEWAY}/play/#code=${CODE}&state=${STATE}`);
  expect(asked(seen, "web_play_approve")).toEqual([{ operation: "web_play_approve", gateway: GATEWAY, challenge: Array(32).fill(0x1f) }]);
});

test("one opening of the page brings one request", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await fromGame(page);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await Promise.all([page.waitForEvent("load"), page.evaluate((hash) => { location.hash = hash; }, OTHER)]);
  await nothingPassed(page, seen);
  expect(asked(seen, "web_play_target")).toHaveLength(1);
});

/** Leaves the game, and lets the site's first script run once `before` is through. */
async function beforeTheFirstScript(page: Page, before: () => Promise<unknown>): Promise<void> {
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  await page.route("**/assets/boot.*.js", async (route) => {
    await held;
    await route.continue();
  });
  await fromGame(page);
  await before();
  release();
}

test("a page asks for the request it was opened with", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await beforeTheFirstScript(page, () => page.evaluate((hash) => { location.hash = hash; }, OTHER));
  await nothingPassed(page, seen);
});

test("a page loaded again brings no request of its own", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await beforeTheFirstScript(page, async () => {
    await page.evaluate((hash) => { location.hash = hash; }, OTHER);
    await page.reload({ waitUntil: "commit" });
  });
  await nothingPassed(page, seen);
});

test("back in the game and off again, the newest request is the one that counts", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await fromGame(page);
  await expect(go(page)).toBeVisible();
  await page.goBack();
  await page.waitForURL(`${GATEWAY}/play/`);
  await fromGame(page, OTHER);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${GATEWAY}/**`);
  expect(page.url()).toBe(`${GATEWAY}/play/#code=${CODE}&state=${"6b".repeat(32)}`);
  expect(asked(seen, "web_play_approve").map((body) => body.challenge)).toEqual([Array(32).fill(0x5a)]);
});

test("only what the question named is approved", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await fromGame(page);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await page.evaluate((other) => {
    const kept = JSON.parse(sessionStorage.getItem("baylee-authorize") ?? "{}") as object;
    sessionStorage.setItem("baylee-authorize", JSON.stringify({ ...kept, asked: other }));
  }, OTHER);
  await go(page).click();
  await nothingPassed(page, seen);
  expect(asked(seen, "web_play_target")).toHaveLength(1);
});

test("a gateway of this site is asked for by a page of this site", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  // The site is 127.0.0.1 here, whatever the port; `localhost` is another one.
  const own = "http://127.0.0.1:28999";
  const wanted = FRAGMENT.replace(encodeURIComponent(GATEWAY), encodeURIComponent(own));
  const says = { target: { origin: own }, approved: { return_to: `${own}/play/` } };
  const seen = await central(page, says);
  for (const elsewhere of ["http://localhost:28999", GATEWAY]) {
    await fromGame(page, wanted, elsewhere);
    await nothingPassed(page, seen, CHANGED);
  }
  // nobody's page: typed, or out of another program
  await page.goto("about:blank");
  await page.goto(`/authorize${wanted}`);
  await nothingPassed(page, seen, CHANGED);

  await fromGame(page, wanted, own);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${own}/play/**`);
  expect(page.url()).toBe(`${own}/play/#code=${CODE}&state=${STATE}`);
});

test("a gateway whose page names itself is asked for by that page alone", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const says = { target: { referrer: true } };
  const seen = await central(page, says);
  // a page that names itself, and is not the gateway's
  await page.route("https://other.example/**", (route) => route.fulfill({ status: 200, contentType: "text/html", headers: { "referrer-policy": "no-referrer" }, body: "<!doctype html><title>Other</title>" }));
  await fromNamedGame(page, FRAGMENT, "https://other.example");
  await nothingPassed(page, seen, CHANGED);
  // the gateway's own, which does not
  await fromGame(page);
  await nothingPassed(page, seen, CHANGED);
  await expect(steps(page)).toContainText("reload the page there and sign in again. If this happens every time, a browser extension may be hiding which page you come from");
  // nobody's page
  await page.goto("about:blank");
  await page.goto(`/authorize${FRAGMENT}`);
  await nothingPassed(page, seen, CHANGED);

  await fromNamedGame(page);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${GATEWAY}/**`);
  expect(page.url()).toBe(`${GATEWAY}/play/#code=${CODE}&state=${STATE}`);

  // as long as Central does not say so, each of them is asked for
  says.target.referrer = false;
  for (const from of [fromGame, fromNamedGame]) {
    await from(page);
    await expect(title(page)).toHaveText("Play at gateway.example?");
  }
});

test("a browser that keeps no note of how the page was opened, or says nothing of where it came from, signs in too", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await page.addInitScript(() => { performance.getEntriesByType = () => []; });
  await fromGame(page);
  await expect(title(page)).toHaveText("Play at gateway.example?");
  expect(await page.evaluate(() => (JSON.parse(sessionStorage.getItem("baylee-authorize") ?? "{}") as { came?: string }).came)).toBe("");
  // what comes into the address later is no request there either, with none held any more
  await steps(page).getByRole("button", { name: "Cancel" }).click();
  await expect(title(page)).toHaveText("Cancelled");
  await Promise.all([page.waitForEvent("load"), page.evaluate((hash) => { location.hash = hash; }, OTHER)]);
  await nothingPassed(page, seen);
});

test("an anchor of the page's own leaves the request alone, also when the page is loaded again", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  await central(page);
  await fromGame(page);
  await expect(go(page)).toBeVisible();
  await page.locator("a.skip").focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => page.url()).toMatch(/\/en\/authorize$/);
  await expect(go(page)).toBeVisible();
  await page.reload();
  await expect(title(page)).toHaveText("Play at gateway.example?");
});

test("the service worker leaves the consent to the network", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  await central(page);
  await page.goto("/en/");
  await page.evaluate(async () => { await navigator.serviceWorker.ready; });
  await page.reload();
  expect(await page.evaluate(() => navigator.serviceWorker.controller !== null)).toBe(true);
  expect((await page.goto("/en/security"))?.fromServiceWorker()).toBe(true);
  for (const address of ["/authorize", "/en/authorize"]) {
    expect((await page.goto(address))?.fromServiceWorker(), address).toBe(false);
    await expect(title(page)).toHaveText("Nothing to confirm");
  }
});

test("a gateway's own terms are read to their end, lead nowhere, and are accepted for that gateway", async ({ page }) => {
  const markdown = `# Terms\n\n${"A line of the gateway's terms.\n\n".repeat(60)}[Press here](https://evil.example/phish) and <https://evil.example/auto>.`;
  const texts = [{ lang: "de", updated: "2026-12-01", markdown: "# B\n\nText." }, { lang: "en", updated: "2026-12-01", markdown }];
  const open = { version: { version: "g-1", digest: termsDigest(texts) }, texts };
  const says: Central = { target: { terms: open } };
  const seen = await central(page, says);
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(steps(page).getByRole("heading", { level: 2, name: "Terms of gateway.example" })).toBeFocused();
  const text = steps(page).locator(".terms-text");
  await expect(text.locator("a")).toHaveCount(0);
  await expect(text).toContainText("Press here (https://evil.example/phish)");
  const accept = steps(page).getByRole("button", { name: "Accept" });
  await expect(accept).toHaveAttribute("aria-disabled", "true");
  await accept.click({ force: true });
  expect(asked(seen, "accept_terms")).toEqual([]);
  await text.evaluate((box) => box.scrollTo(0, box.scrollHeight));
  await expect(accept).toHaveAttribute("aria-disabled", "false");
  says.target = { terms: null };
  await accept.click();
  await expect(go(page)).toBeVisible();
  expect(asked(seen, "accept_terms")).toEqual([
    { operation: "accept_terms", subject: { kind: "gateway", origin: GATEWAY }, version: "g-1", digest: open.version.digest },
  ]);
});

test("terms that are not what their digest says are not offered", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const texts = [{ lang: "en", updated: "2026-12-01", markdown: "# A\n\nText." }];
  await central(page, { target: { terms: { version: { version: "g-1", digest: Array(32).fill(7) }, texts } } });
  await page.goto(`/en/authorize${FRAGMENT}`);
  await expect(steps(page).getByRole("button", { name: "Try again" })).toBeVisible();
  await expect(steps(page).getByRole("button", { name: "Accept" })).toHaveCount(0);
});

test("the account page lists the browsers at gateways and ends one", async ({ page }) => {
  let sessions = [
    { id: ACCOUNT, origin: GATEWAY, name: "The Gateway", official: false, started_at: 1_794_000_000, expires_at: 4_102_444_800, ends_at: 4_102_444_800 },
  ];
  const ended: unknown[] = [];
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as Body & { request?: { action: string; session?: number[] } };
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    if (body.operation === "account_summary") {
      return json({
        result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
        source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
      });
    }
    if (body.request?.action === "sessions") return json({ result: "owner", answer: { answer: "sessions", sessions: [] } });
    if (body.request?.action === "play_sessions") return json({ result: "owner", answer: { answer: "play_sessions", sessions } });
    if (body.request?.action === "end_play_session") {
      ended.push(body.request.session);
      sessions = [];
      return json({ result: "done" });
    }
    return route.fulfill({ status: 401, body: "account request rejected\n" });
  });
  await page.goto("/en/account/security");
  const list = page.getByRole("region", { name: "Browsers at gateways" });
  await expect(list).toContainText("gateway.example");
  expect(await axe(page)).toEqual([]);
  await list.getByRole("button", { name: "Sign out there (gateway.example)" }).click();
  await expect(list).toContainText("The browser is signed out there.");
  await expect(list).toContainText("No browser is signed in at a gateway.");
  await expect(list.getByRole("heading", { level: 2 })).toBeFocused();
  expect(ended).toEqual([ACCOUNT]);
});

test("a sign-out that failed says so, and the next one signs out", async ({ page }) => {
  const answers = [503, 429, 0, 200];
  const heard: string[] = [];
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("begun")) localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 }));
    sessionStorage.setItem("begun", "1");
  });
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as Body & { request?: { action: string } };
    heard.push(body.operation);
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    if (body.operation === "account_summary") {
      return json({
        result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
        source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
      });
    }
    if (body.operation === "owner") return json({ result: "owner", answer: { answer: body.request?.action, sessions: [] } });
    if (body.operation === "logout") {
      const status = answers.shift() ?? 200;
      if (status === 0) return route.abort();
      return status === 200 ? json({ result: "done" }) : route.fulfill({ status, body: "account request rejected\n" });
    }
    return route.fulfill({ status: 401, body: "account request rejected\n" });
  });
  const record = () => page.evaluate(() => localStorage.getItem("baylee-central-session"));
  await page.goto("/en/account/security");
  const leave = page.getByRole("button", { name: "Sign out here" });
  for (const failure of ["unavailable", "too many requests", "no answer"]) {
    const before = heard.filter((operation) => operation === "logout").length;
    await leave.click();
    await expect.poll(() => heard.filter((operation) => operation === "logout").length).toBe(before + 1);
    await expect(page.getByRole("alert").filter({ hasText: "You are still signed in here." }), failure).toBeVisible();
    expect(page.url()).toContain("/en/account/security");
    expect(await record(), failure).not.toBeNull();
  }
  await leave.click();
  await page.waitForURL(/\/en\/$/);
  expect(await record()).toBeNull();
});

/** How the question begins in English, and in no other language. */
const ENGLISH = "Play at";

// a test a language, so that each has its own time and they run beside each other
for (const lang of LANGS) {
  test(`${lang}: the question in its own words, dark and light, with targets for a thumb`, async ({ page }) => {
    await central(page, { target: { origin: `https://${"a-long-name.".repeat(6)}example` } });
    await page.goto(`/${lang}/authorize${FRAGMENT}`);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
      if (lang === "en") await expect(title(page)).toContainText(ENGLISH);
    else await expect(title(page)).not.toContainText(ENGLISH);
    // an address that breaks gains no hyphen: it would read as another one
    await expect(title(page)).toHaveCSS("hyphens", "none");
    expect(await targets(page)).toEqual([]);
    const width = await page.evaluate(() => [document.documentElement.scrollWidth, document.documentElement.clientWidth]);
    expect(width[0], "nothing runs out of the window").toBeLessThanOrEqual(width[1] ?? 0);
    await expect(page.locator("head meta[name=robots]")).toHaveAttribute("content", /noindex/);
    expect(await schemes(page)).toEqual([]);
  });
}
