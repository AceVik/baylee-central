// The consent to signing in Baylee's own page (/{lang}/authorize-page,
// docs/accounts/page-sign-in.md), against a stand-in for Central's browser surface and for
// the page. What is checked here is what no Rust test can see: that the request
// leaves the address at once and is never shown, that nothing happens without the
// password, that a request which is not the game's own is never asked about, that the
// seal's secret goes to the page and never to Central, that nobody stays signed in here
// who was not before, and that the browser goes only where Central says. The seal itself
// is the crypto Worker's
// (crates/central-web-crypto), canned here.
import { createHash } from "node:crypto";

import { expect, type Page, type Response, type Route, test } from "@playwright/test";

import { axe, onlyDesktop, schemes, targets, termsDigest } from "./check.ts";

const ACCOUNT = [1, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 10, 11, 12, 13, 14, 15, 16];
const PLAY = "https://play.example";
const KEY = "1f".repeat(32);
const CHALLENGE = "2e".repeat(32);
const STATE = "3d".repeat(32);
const CODE = "4c".repeat(32);
const SECRET = "5b".repeat(32);
const FRAGMENT = `#key=${KEY}&challenge=${CHALLENGE}&state=${STATE}`;
/** The mark of a request, as `central_api::page::request_digest` makes it. */
const markOf = (fragment: string) =>
  createHash("sha256").update("baylee-central/page-request/v1\0").update(Buffer.from((fragment.match(/[0-9a-f]{64}/g) ?? []).join(""), "hex")).digest("hex");
const MARK = markOf(FRAGMENT);
/** A well-formed request that is not the game's. */
const THEIRS = `#key=${"6a".repeat(32)}&challenge=${"79".repeat(32)}&state=${"88".repeat(32)}`;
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
  /** Central's own terms, to be accepted before anything else. */
  terms?: { version: { version: string; digest: number[] }; texts: { lang: string; updated: string; markdown: string }[] };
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
        return json({ result: "terms_status", current: says.terms?.version ?? null, accepted: false });
      case "terms":
        return json({ result: "terms", terms: says.terms ?? null });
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
      case "logout":
        return json({ result: "done" });
      default:
        return refused();
    }
  });
  // Baylee's page, somebody else's, and nothing else of the world.
  await page.route(/^https:\/\/play\.example(\.evil\.example)?\//, (route) => route.fulfill({ status: 200, contentType: "text/html", body: "<!doctype html><title>Baylee</title><h1>Baylee</h1>" }));
  return seen;
}

/** The one link of the page that stands open: to `href`, saying as much of where it stands as `policy` lets it. */
const offer = (page: Page, href: string, policy: string) =>
  page.evaluate((attributes) => {
    const link = document.createElement("a");
    Object.assign(link, attributes);
    document.body.replaceChildren(link);
  }, { href, referrerPolicy: policy, rel: "noopener", textContent: "Sign in" });

/** Baylee's page sends the browser on, by the one link of its that says where it comes
 * from; `from` is another page that tries the same. */
async function fromGame(page: Page, path = `/en/authorize-page?request=${MARK}${FRAGMENT}`, from = PLAY, policy = "origin"): Promise<Response> {
  await page.goto(`${from}/`);
  const href = new URL(path, test.info().project.use.baseURL).href;
  await offer(page, href, policy);
  const arrived = (response: Response) => response.request().isNavigationRequest() && response.status() === 200 && response.url().startsWith(new URL(href).origin);
  const [response] = await Promise.all([page.waitForResponse(arrived), page.getByRole("link").click()]);
  await page.waitForLoadState();
  return response;
}

/** Sets the tab's address from outside the page, as the person's own typing does. */
async function setAddress(page: Page, address: string): Promise<void> {
  const protocol = await page.context().newCDPSession(page);
  await protocol.send("Page.navigate", { url: new URL(address, test.info().project.use.baseURL).href });
  await protocol.detach();
}

/** The request came to nothing: said, with the way back, and never asked about. */
async function refusedAsChanged(page: Page, seen: Body[]): Promise<void> {
  await expect(title(page)).toHaveText("The request was changed");
  await expect(steps(page)).toContainText("Nothing has been passed on.");
  await expect(steps(page).locator("button, input")).toHaveCount(0);
  await expect(steps(page).getByRole("link", { name: "Back to the game" })).toHaveAttribute("href", `${PLAY}/`);
  expect(page.url()).toMatch(/\/en\/authorize-page$/);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize-page"))).toBeNull();
  expect(seen.map((body) => body.operation).filter((operation) => /login|page_(start|approve)/.test(operation))).toEqual([]);
}

const signedIn = (page: Page) => page.evaluate(() => localStorage.getItem("baylee-central-session") !== null);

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
  const response = await fromGame(page);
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
  expect(asked(seen, "page_approve")).toEqual([{ operation: "page_approve", code: Array(32).fill(0x4c), sealed: Array(80).fill(4), proof: Array(32).fill(5), sign_out: false }]);
  expect(asked(seen, "logout")).toEqual([]);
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
  await fromGame(page);
  expect(await page.evaluate(() => location.href)).toMatch(/\/en\/authorize-page$/);
  expect(await page.evaluate(() => Object.keys(sessionStorage))).toEqual(["baylee-authorize-page"]);
  expect(await page.evaluate(() => Object.keys(localStorage).filter((key) => (localStorage.getItem(key) ?? "").includes("1f1f")))).toEqual([]);
});

test("the unprefixed address keeps the request on its way to the visitor's language", async ({ page }) => {
  await central(page);
  // and where the browser came from, which the redirect must not swallow
  await fromGame(page, `/authorize-page?request=${MARK}${FRAGMENT}`);
  await expect(go(page)).toBeVisible();
  expect(page.url()).toMatch(/\/en\/authorize-page$/);
});

test("nobody signed in here can do it in one step, and without a password nothing is asked of Central", async ({ page }) => {
  const seen = await central(page, { signedIn: false });
  await fromGame(page);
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
  // The approval ends the website's session with it: it was made for this alone.
  expect(asked(seen, "page_approve").map((body) => body.sign_out)).toEqual([true]);
  await page.goto("/en/terms");
  expect(await signedIn(page)).toBe(false);
});

test("who was not signed in here is not afterwards, whatever came of it", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const submit = async () => {
    await page.locator("#authorize-name").fill("Erika");
    await page.locator("#authorize-secret").fill(PASSWORD);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
  };
  // the approval fails: the code is taken back, then the sign-in
  let seen = await central(page, { signedIn: false, approved: 503 });
  await fromGame(page);
  await submit();
  await expect(steps(page).getByRole("alert")).not.toBeEmpty();
  expect(seen.map((body) => body.operation).slice(-3)).toEqual(["page_approve", "page_cancel", "logout"]);
  expect(await signedIn(page)).toBe(false);

  // Central's terms come between, over a reload, and are declined
  await page.evaluate(() => sessionStorage.clear());
  await page.unroute("**/api/v1");
  const texts = [{ lang: "en", updated: "2026-12-01", markdown: "# Terms\n\nText." }];
  seen = await central(page, { signedIn: false, started: 403, terms: { version: { version: "t-1", digest: termsDigest(texts) }, texts } });
  await fromGame(page);
  await submit();
  const cancel = steps(page).getByRole("button", { name: "Cancel" });
  await expect(steps(page).locator(".terms-text")).toBeVisible();
  expect(await signedIn(page)).toBe(true);
  await page.reload();
  await expect(steps(page).locator(".terms-text")).toBeVisible();
  await cancel.click();
  await expect(title(page)).toHaveText("Cancelled");
  await expect.poll(() => signedIn(page)).toBe(false);
  expect(asked(seen, "logout")).toHaveLength(1);
});

test("who was signed in here stays so, whatever came of it", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page, { approved: 503 });
  await fromGame(page);
  for (let round = 0; round < 2; round++) {
    await page.locator("#authorize-secret").fill(PASSWORD);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
    await expect(steps(page).getByRole("alert")).not.toBeEmpty();
    await expect(page.locator("#authorize-secret")).toHaveValue("");
  }
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(title(page)).toHaveText("Cancelled");
  expect(asked(seen, "page_approve").map((body) => body.sign_out)).toEqual([false, false]);
  expect(asked(seen, "logout")).toEqual([]);
  expect(await signedIn(page)).toBe(true);
});

test("a request that did not come straight from the game is not asked about", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  const own = `/en/authorize-page?request=${MARK}${FRAGMENT}`;
  // typed, opened by a program, or by a link that hides where it stands
  await page.goto(own);
  await refusedAsChanged(page, seen);
  await setAddress(page, own);
  await refusedAsChanged(page, seen);
  await fromGame(page, own, PLAY, "no-referrer");
  await refusedAsChanged(page, seen);
  // from somebody else's page, which says so or names more
  for (const policy of ["origin", "unsafe-url"]) {
    await fromGame(page, own, `${PLAY}.evil.example`, policy);
    await refusedAsChanged(page, seen);
  }
  // from this website itself
  await page.goto("/en/terms");
  await page.evaluate((to) => { location.assign(to); }, own);
  await refusedAsChanged(page, seen);
  // and the game's own is still good afterwards
  await fromGame(page);
  await expect(go(page)).toBeVisible();
});

test("an anchor of the page's own leaves the game's request alone", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  await central(page);
  await fromGame(page);
  await expect(go(page)).toBeVisible();
  await page.locator("a.skip").focus();
  await page.keyboard.press("Enter");
  await expect.poll(() => page.url()).toMatch(/\/en\/authorize-page$/);
  await expect(go(page)).toBeVisible();
  await page.reload();
  await expect(go(page)).toBeVisible();
});

test("a request put in the place of the game's while the question stands ends both", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  for (const theirs of [`/en/authorize-page${THEIRS}`, `/en/authorize-page?request=${markOf(THEIRS)}${THEIRS}`, `/authorize-page?request=${markOf(THEIRS)}${THEIRS}`]) {
    await fromGame(page);
    await expect(go(page)).toBeVisible();
    await page.locator("#authorize-secret").fill(PASSWORD);
    await setAddress(page, theirs);
    await refusedAsChanged(page, seen);
  }
  // the same words again are no better: the question was not theirs to repeat
  await fromGame(page);
  await expect(go(page)).toBeVisible();
  await setAddress(page, `/en/authorize-page${FRAGMENT}`);
  await refusedAsChanged(page, seen);
});

test("a request exchanged before the first script ran is known by its mark", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  const held = Promise.withResolvers<void>();
  await page.route("**/assets/boot*.js", async (route) => {
    await held.promise;
    await route.continue();
  });
  const own = `/en/authorize-page?request=${MARK}`;
  await page.goto(`${PLAY}/`);
  await offer(page, new URL(`${own}${FRAGMENT}`, info.project.use.baseURL).href, "origin");
  await page.getByRole("link").click({ noWaitAfter: true });
  // The document stands and waits for its first script. The move is one within it: it
  // keeps the game as where it came from, and nobody is told.
  await page.waitForURL(`**${own}${FRAGMENT}`, { waitUntil: "commit" });
  await setAddress(page, `${own}${THEIRS}`);
  expect(await page.evaluate(() => [document.referrer, location.hash])).toEqual([`${PLAY}/`, THEIRS]);
  held.resolve();
  await refusedAsChanged(page, seen);
});

test("back in the game and off again, the newest request is the one that counts", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  await central(page);
  await fromGame(page);
  await expect(go(page)).toBeVisible();
  await page.goBack();
  await page.waitForURL(`${PLAY}/`);
  await fromGame(page, `/en/authorize-page?request=${markOf(THEIRS)}${THEIRS}`);
  await expect(go(page)).toBeVisible();
  const kept = await page.evaluate(() => sessionStorage.getItem("baylee-authorize-page"));
  expect((JSON.parse(kept ?? "{}") as { asked?: string }).asked).toBe(THEIRS);
});

test("a wrong password is said in the form, and nothing was begun", async ({ page }) => {
  const seen = await central(page, { password: 401 });
  await fromGame(page);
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
    await fromGame(page);
    await page.locator("#authorize-secret").fill(PASSWORD);
    await expect(go(page)).toHaveAttribute("aria-disabled", "false");
    await go(page).click();
    await expect(steps(page).getByRole("alert")).not.toBeEmpty();
    expect(page.url()).toMatch(/\/en\/authorize-page$/);
    expect(asked(seen, "page_cancel")).toEqual([{ operation: "page_cancel", code: Array(32).fill(0x4c) }]);
    await page.evaluate(() => sessionStorage.clear());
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
    await fromGame(page, `/en/authorize-page?request=${MARK}${fragment}`);
    await expect(title(page), fragment).toHaveText("This link does not work");
    await expect(steps(page).locator("a, button, input")).toHaveCount(0);
  }
  expect(seen).toEqual([]);
});

test("a request that grew old under the open question is not approved", async ({ page }, info) => {
  onlyDesktop(info, "no width changes it");
  const seen = await central(page);
  await fromGame(page);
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
  await fromGame(page);
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(title(page)).toHaveText("Cancelled");
  await expect(steps(page).getByRole("link")).toHaveAttribute("href", `${PLAY}/`);
  expect(await page.evaluate(() => sessionStorage.getItem("baylee-authorize-page"))).toBeNull();
  expect(asked(seen, "page_start")).toEqual([]);
});

test("where Central signs no page in, and without a request, no password is asked for", async ({ page }) => {
  await central(page, { served: null });
  await fromGame(page);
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
  await fromGame(page);
  await expect(steps(page)).not.toContainText("play.example");
  await expect(steps(page).locator("input")).toHaveCount(0);
});

test("the question passes axe-core in both schemes and gives every target its size, in every language", async ({ page }) => {
  // eleven languages, and each comes by the game's page
  test.slow();
  await central(page);
  for (const lang of LANGS) {
    await fromGame(page, `/${lang}/authorize-page?request=${MARK}${FRAGMENT}`);
    await expect(go(page), lang).toHaveAttribute("aria-disabled", "false");
    expect(await axe(page), lang).toEqual([]);
    expect(await targets(page), lang).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), lang).toBe(true);
    await page.evaluate(() => sessionStorage.clear());
  }
  expect(await schemes(page)).toEqual([]);
});
