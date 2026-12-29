// The consent to signing in Baylee's own page (/{lang}/authorize-page,
// docs/page-sign-in.md), against a stand-in for Central's browser surface and for
// the page. What is checked here is what no Rust test can see: that the request
// leaves the address at once and is never shown, that nothing happens without the
// password, that the seal's secret goes to the page and never to Central, and that
// the browser goes only where Central says. The seal itself is the crypto Worker's
// (crates/central-web-crypto), canned here.
import { expect, type Page, type Route, test } from "@playwright/test";

import { axe, onlyDesktop, schemes, targets } from "./check.ts";

const ACCOUNT = [1, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 10, 11, 12, 13, 14, 15, 16];
const PLAY = "https://play.example";
const KEY = "1f".repeat(32);
const CHALLENGE = "2e".repeat(32);
const STATE = "3d".repeat(32);
const CODE = "4c".repeat(32);
const SECRET = "5b".repeat(32);
const FRAGMENT = `#key=${KEY}&challenge=${CHALLENGE}&state=${STATE}`;
const LANGS = ["en", "de", "fr", "it", "es", "pt-br", "ru", "ja", "ko", "zh-hans", "zh-hant"];
const PASSWORD = "correct horse battery staple";

// Somebody signed in has the site's service worker, which would fetch the real crypto
// Worker past the canned one.
test.use({ serviceWorkers: "block" });

/** The crypto Worker, canned; it says what it was asked to seal. */
const WORKER = `
self.addEventListener("message", (event) => {
  const m = JSON.parse(event.data);
  const ok = (value) => self.postMessage(JSON.stringify({ id: m.id, ok: value }));
  const bytes = (n, v) => Array(n).fill(v);
  const same = (value, n, v) => Array.isArray(value) && value.length === n && value.every((b) => b === v);
  switch (m.op) {
    case "login_start": return ok({ message: bytes(96, 1) });
    case "login_finish": return ok({ message: bytes(64, 2) });
    case "pair_unlock": return ok({ key_check: bytes(32, 3), secret: bytes(32, 0x5b) });
    case "pair_approve":
      if (same(m.handle, 32, 0x4c) && same(m.public_key, 32, 0x1f) && same(m.challenge, 32, 0x2e) && m.expires_at === 4_102_444_800)
        return ok({ sealed: bytes(80, 4), proof: bytes(32, 5) });
  }
  return self.postMessage(JSON.stringify({ id: m.id, error: "failed" }));
});`;

type Body = { operation: string } & Record<string, unknown>;

interface Central {
  served?: string | null;
  signedIn?: boolean;
  /** The status a wrong password gets. */
  password?: number;
  started?: number;
  approved?: Record<string, unknown> | number;
}

async function central(page: Page, says: Central = {}): Promise<Body[]> {
  const seen: Body[] = [];
  if (says.signedIn ?? true) {
    await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  }
  await page.route("**/assets/crypto-worker*.js", (route) => route.fulfill({ status: 200, contentType: "text/javascript", body: WORKER }));
  await page.route("**/api/v1", (route: Route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as Body;
    seen.push(body);
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    const refused = (status = 401) => route.fulfill({ status, body: "account request rejected\n" });
    switch (body.operation) {
      case "page_served":
        return says.served === null ? refused() : json({ result: "page_served", origin: says.served ?? PLAY });
      case "account_summary":
        return json({
          result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
          source: "registered", recovery: true, admin: false, signed_in_at: Math.floor(Date.now() / 1000) - 60, expires_at: 4_102_444_800,
        });
      case "terms_status":
        return json({ result: "terms_status", current: null, accepted: false });
      case "discover":
        return json({ result: "discovery", discovery: { kind: "central", identity: { account: ACCOUNT, epoch: 1 } } });
      case "login_start":
        return json({ result: "login_challenge", attempt: Array(32).fill(7), message: Array(320).fill(8) });
      case "login_finish":
        if (says.password !== undefined) return refused(says.password);
        return json({ result: "browser_session", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", wrapped_master: Array(73).fill(9), expires_at: 4_102_444_800 });
      case "key_check_status":
        return json({ result: "key_check", set: true });
      case "page_start":
        if (says.started !== undefined) return refused(says.started);
        return json({ result: "page_started", code: Array(32).fill(0x4c), expires_at: 4_102_444_800 });
      case "page_approve":
        if (typeof says.approved === "number") return refused(says.approved);
        return json({ result: "page_approved", return_to: `${PLAY}/`, ...says.approved });
      case "page_cancel":
        return json({ result: "done" });
      default:
        return refused();
    }
  });
  // Baylee's page, and nothing else of the world.
  await page.route(`${PLAY}/**`, (route) => route.fulfill({ status: 200, contentType: "text/html", body: "<!doctype html><title>Baylee</title><h1>Baylee</h1>" }));
  return seen;
}

const asked = (seen: Body[], operation: string) => seen.filter((body) => body.operation === operation);
const steps = (page: Page) => page.locator("#authorize-steps");
const go = (page: Page) => page.locator("#authorize-go");
const title = (page: Page) => steps(page).getByRole("heading", { level: 2 });

test("the request leaves the address, the page is named and what it gets is said, and the password takes the browser back", async ({ page }) => {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  const elsewhere: string[] = [];
  page.on("request", (request) => {
    if (/(1f){8}|(2e){8}|(3d){8}|(5b){8}/.test(request.url()) || /(1f){8}|(2e){8}|(3d){8}|(5b){8}/.test(request.headers().referer ?? "")) elsewhere.push(request.url());
  });
  const seen = await central(page);
  const response = await page.goto(`/en/authorize-page${FRAGMENT}`);
  const headers = response?.headers() ?? {};
  expect(headers["content-security-policy"]).toContain("frame-ancestors 'none'");
  expect(headers["x-frame-options"]).toBe("DENY");
  expect(headers["referrer-policy"]).toBe("no-referrer");
  expect(page.url()).toMatch(/\/en\/authorize-page$/);

  await expect(title(page)).toHaveText("Sign in to play.example?");
  await expect(title(page)).toBeFocused();
  await expect(steps(page)).toContainText(PLAY);
  await expect(steps(page)).toContainText("the key that opens your decks, chats and settings");
  await expect(steps(page)).toContainText("After 30 minutes without use, and 12 hours from now at the latest.");
  await expect(go(page)).toHaveAccessibleDescription(/only if you have just opened the game yourself/);
  for (const secret of [KEY, CHALLENGE, STATE]) expect(await page.content()).not.toContain(secret);
  // who is signed in here is only where the form begins
  await expect(page.locator("#authorize-name")).toHaveValue("erika");

  await page.locator("#authorize-secret").fill(PASSWORD);
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await page.waitForURL(`${PLAY}/**`);
  expect(page.url()).toBe(`${PLAY}/#code=${CODE}&secret=${SECRET}&state=${STATE}`);
  expect(asked(seen, "page_start")).toEqual([{ operation: "page_start", public_key: Array(32).fill(0x1f), challenge: Array(32).fill(0x2e) }]);
  expect(asked(seen, "page_approve")).toEqual([{ operation: "page_approve", code: Array(32).fill(0x4c), sealed: Array(80).fill(4), proof: Array(32).fill(5) }]);
  // the state is the page's alone, and the seal's secret and the password are nobody's
  const said = JSON.stringify(seen);
  expect(said).not.toContain(STATE);
  expect(said).not.toContain(SECRET);
  expect(said).not.toContain(JSON.stringify(Array(32).fill(0x5b)));
  expect(said).not.toContain(PASSWORD);
  expect(elsewhere).toEqual([]);
  expect(problems).toEqual([]);
});

test("the first script takes the fragment, for this tab and under a name of its own", async ({ page }) => {
  await central(page);
  await page.route("**/assets/*.{js,wasm}", (route) => (/\/boot\./.test(route.request().url()) ? route.continue() : route.abort()));
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  expect(await page.evaluate(() => location.href)).not.toContain("#");
  expect(await page.evaluate(() => Object.keys(sessionStorage))).toEqual(["baylee-authorize-page"]);
  expect(await page.evaluate(() => Object.keys(localStorage).filter((key) => (localStorage.getItem(key) ?? "").includes("1f1f")))).toEqual([]);
});

test("the unprefixed address keeps the request on its way to the visitor's language", async ({ page }) => {
  await central(page);
  await page.goto(`/authorize-page${FRAGMENT}`);
  await expect(go(page)).toBeVisible();
  expect(page.url()).toMatch(/\/en\/authorize-page$/);
});

test("nobody signed in here can do it in one step, and without a password nothing is asked of Central", async ({ page }) => {
  const seen = await central(page, { signedIn: false });
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await expect(page.locator("#authorize-name")).toHaveValue("");
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await expect(steps(page).getByRole("alert")).not.toBeEmpty();
  expect(seen.map((body) => body.operation)).toEqual(["page_served"]);
  await page.locator("#authorize-name").fill("Erika");
  await page.locator("#authorize-secret").fill(PASSWORD);
  await page.keyboard.press("Enter");
  await page.waitForURL(`${PLAY}/**`);
  expect(asked(seen, "discover")).toEqual([{ operation: "discover", username: "erika" }]);
});

test("a wrong password is said in the form, and nothing was begun", async ({ page }) => {
  const seen = await central(page, { password: 401 });
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await page.locator("#authorize-secret").fill("not the password");
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await expect(steps(page).getByRole("alert")).not.toBeEmpty();
  await expect(page.locator("#authorize-secret")).toHaveValue("");
  await expect(title(page)).toHaveText("Sign in to play.example?");
  expect(asked(seen, "page_start")).toEqual([]);
});

test("an approval that fails, or would lead elsewhere, is taken back and leads nowhere", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const bad: Central["approved"][] = [
    503,
    { return_to: "https://evil.example/" },
    { return_to: `${PLAY}.evil.example/` },
    { return_to: `${PLAY}/play/` },
    { return_to: "javascript:alert(1)" },
  ];
  for (const approved of bad) {
    await page.unroute("**/api/v1");
    const seen = await central(page, { approved });
    await page.goto("about:blank");
    await page.goto(`/en/authorize-page${FRAGMENT}`);
    await page.locator("#authorize-secret").fill(PASSWORD);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
    await expect(steps(page).getByRole("alert")).not.toBeEmpty();
    expect(page.url()).toMatch(/\/en\/authorize-page$/);
    expect(asked(seen, "page_cancel")).toEqual([{ operation: "page_cancel", code: Array(32).fill(0x4c) }]);
  }
});

/** What a link may carry that is not a request. */
const NOT_REQUESTS = [
  "#",
  `${FRAGMENT}&origin=https%3A%2F%2Fevil.example`,
  `${FRAGMENT}&return_to=https%3A%2F%2Fevil.example%2F`,
  `${FRAGMENT}&state=${STATE}`,
  FRAGMENT.replace(KEY, KEY.toUpperCase()),
  FRAGMENT.replace(KEY, KEY.slice(1)),
  FRAGMENT.replace(`&challenge=${CHALLENGE}`, ""),
  // a gateway's request is none for this page
  `#gateway=https%3A%2F%2Fgateway.example&challenge=${CHALLENGE}&state=${STATE}`,
  `${FRAGMENT}&${"x".repeat(2000)}`,
];

test("a request that is not one gets an error page and no password box", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  for (const fragment of NOT_REQUESTS) {
    await page.goto("about:blank");
    await page.goto(`/en/authorize-page${fragment}`);
    await expect(title(page), fragment).toHaveText("This link does not work");
    await expect(steps(page).locator("a, button, input")).toHaveCount(0);
  }
  expect(seen).toEqual([]);
});

test("a request that grew old under the open question is not approved", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await page.locator("#authorize-secret").fill(PASSWORD);
  await page.evaluate(() => {
    const kept = JSON.parse(sessionStorage.getItem("baylee-authorize-page") ?? "{}") as { at: number; asked: string };
    sessionStorage.setItem("baylee-authorize-page", JSON.stringify({ ...kept, at: kept.at - 600_000 }));
  });
  await expect(go(page)).toHaveAttribute("aria-disabled", "false");
  await go(page).click();
  await expect(title(page)).toHaveText("This link does not work");
  expect(asked(seen, "login_start")).toEqual([]);
  expect(asked(seen, "page_start")).toEqual([]);
});

test("cancelling passes nothing on, forgets the request and offers the way back", async ({ page }) => {
  const seen = await central(page);
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(title(page)).toHaveText("Cancelled");
  await expect(steps(page).getByRole("link")).toHaveAttribute("href", `${PLAY}/`);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize-page"))).toBeNull();
  expect(asked(seen, "page_start")).toEqual([]);
});

test("where Central signs no page in, and without a request, no password is asked for", async ({ page }) => {
  await central(page, { served: null });
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await expect(title(page)).toHaveText("Not available yet");
  await expect(steps(page).locator("a, button, input")).toHaveCount(0);
  await page.unroute("**/api/v1");
  await central(page);
  await page.goto("/en/authorize-page");
  await expect(title(page)).toHaveText("Nothing to confirm");
  await expect(steps(page).locator("a, button, input")).toHaveCount(0);
});

test("an origin of Central's that is not secure is shown to nobody", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  await central(page, { served: "http://play.example" });
  await page.goto(`/en/authorize-page${FRAGMENT}`);
  await expect(steps(page)).not.toContainText("play.example");
  await expect(steps(page).locator("input")).toHaveCount(0);
});

test("the question passes axe-core in both schemes and gives every target its size, in every language", async ({ page }) => {
  await central(page);
  for (const lang of LANGS) {
    await page.goto("about:blank");
    await page.goto(`/${lang}/authorize-page${FRAGMENT}`);
    await expect(go(page), lang).toHaveAttribute("aria-disabled", "false");
    expect(await axe(page), lang).toEqual([]);
    expect(await targets(page), lang).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), lang).toBe(true);
  }
  expect(await schemes(page)).toEqual([]);
});
