import { readFile } from "node:fs/promises";
import { expect, type Page, type Route, test } from "@playwright/test";

import { afterReading, axe, narrow, schemes, targets, watch } from "./check.ts";

// The reset page (docs/accounts/account-reset.md) in a real browser, against a
// stand-in for Central's browser surface. The crypto is real: the committed
// central-web-crypto module in its Worker. A stand-in holds no account's
// OPAQUE key and no recovery wrapper, so what needs them (a vault kept with
// the recovery code, the sign-in afterwards) is e2e-real's. A registration
// response only has to be two valid group elements, so a new vault runs
// here to its end and the result's page is checked as a person sees it.
//
// Before the form stands the block that asks for a code by mail
// (`ResetMail`); a code that arrives in a mailbox is e2e-real's.

const ACCOUNT = [1, 2, 3, 4, 5, 6, 0x70, 8, 0x80, 10, 11, 12, 13, 14, 15, 16];
const CODE = "RESET-0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV-WXYZ";
const RECOVERY = "ZYXW-VTSR-QPNM-KJHG-FEDC-BA98-7654-3210";
const PASSWORD = "violet lantern harbour";
// ristretto255's base point: a valid element for the evaluated blind and
// for the server's key alike, which is all a registration's finish asks.
const POINT = [
  0xe2, 0xf2, 0xae, 0x0a, 0x6a, 0xbc, 0x4e, 0x71, 0xa8, 0x84, 0xa9, 0x61, 0xc5, 0x00, 0x51, 0x5f, 0x58, 0xe3, 0x0b, 0x6a, 0xa5, 0x82,
  0xdd, 0x8d, 0xb6, 0xa6, 0x59, 0x45, 0xe0, 0x8d, 0x2d, 0x76,
];

const MISSING = "Enter your sign-in name, the reset code and a new password.";
const REFUSED =
  "This sign-in name and reset code do not go together, or the code has expired or was used already. Check both. If nothing helps, ask for a new code.";
const NOT_OPENED =
  "This recovery code does not open your account's data. Check it and try again. Nothing was changed, and your reset code still works.";
const KEEP = "I have my recovery code. My data stays.";
const FRESH = "I do not have it. Start with an empty vault.";

type Body = Record<string, unknown> & { operation?: string };
/** How the stand-in answers; whatever is left out goes well. */
type Answers = {
  discover?: "unknown" | "legacy";
  start?: "refused";
  finish?: "refused" | "lost";
  /** The account's recovery wrapper, as `ResetChallenge` carries it. */
  recovery?: number[] | null;
  /** A code by mail: too many asked, a Central that sends none, one that is down, no answer. */
  mail?: "busy" | "none" | "down" | "lost";
};

function central(seen: Body[], answers: Answers = {}) {
  return (route: Route) => {
    const request = route.request();
    expect(request.headers()["x-baylee-central"]).toBe("1");
    const body = JSON.parse(request.postData() ?? "{}") as Body;
    seen.push(body);
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    const rejected = () => route.fulfill({ status: 401, body: "account request rejected\n" });
    const identity = { account: ACCOUNT, epoch: 1 };
    switch (body.operation) {
      case "discover":
        if (answers.discover === "unknown") return rejected();
        if (answers.discover === "legacy") return json({ result: "discovery", discovery: { kind: "legacy" } });
        return json({ result: "discovery", discovery: { kind: "central", identity } });
      case "reset_start":
        if (answers.start === "refused") return rejected();
        return json({
          result: "reset_challenge",
          attempt: Array(32).fill(7),
          identity,
          registration: [...POINT, ...POINT],
          recovery: answers.recovery ?? null,
        });
      case "reset_finish":
        if (answers.finish === "refused") return rejected();
        if (answers.finish === "lost") return route.abort("connectionreset");
        return json({ result: "done" });
      case "reset_mail":
        if (answers.mail === "busy") return route.fulfill({ status: 429, body: "busy\n" });
        if (answers.mail === "none") return rejected();
        if (answers.mail === "down") return route.fulfill({ status: 503, body: "unavailable\n" });
        if (answers.mail === "lost") return route.abort("connectionreset");
        return json({ result: "done" });
      default:
        return rejected();
    }
  };
}

/** Console and page errors, but for the refusals and the lost answer the stand-in gives on purpose. */
function errors(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  page.on("console", (message) => {
    const text = message.text();
    if (message.type() === "error" && !text.includes("status of 401") && !text.includes("ERR_CONNECTION_RESET")) problems.push(text);
  });
  return problems;
}

async function open(page: Page, lang = "en") {
  await page.goto(`/${lang}/reset`);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
}

/** Fills the form: with `recovery` the data is kept, without it a new vault is chosen and its warning confirmed. */
async function fill(page: Page, recovery?: string) {
  await form(page).getByLabel("Sign-in name").fill("Erika");
  await form(page).getByLabel("Reset code").fill(CODE);
  if (recovery === undefined) {
    await page.getByRole("radio", { name: FRESH }).check();
    await page.getByRole("checkbox", { name: "I understand that this data is lost for good." }).check();
  } else {
    await page.getByLabel("Recovery code", { exact: true }).fill(recovery);
  }
  await page.getByLabel("New password", { exact: true }).fill(PASSWORD);
  await page.getByLabel("Repeat new password").fill(PASSWORD);
}

/** The form that redeems a code; the block before it has a sign-in name of its own. */
const form = (page: Page) => page.locator("#reset-steps");
/** The block that asks for a code by mail. */
const mail = (page: Page) => page.locator("section[aria-labelledby=reset-mail-title]");
const mailName = (page: Page) => page.locator("#reset-mail-name");
const send = (page: Page) => mail(page).getByRole("button", { name: "Send a code by e-mail" });
const SENT = "If this account has a confirmed e-mail address, a reset code is on its way to it. It is valid for one hour.";
const submit = (page: Page) => page.getByRole("button", { name: "Set new password" });
const operations = (seen: Body[]) => seen.map((body) => body.operation);

test("every field is labelled, the data is kept unless chosen otherwise, and the warning stands before a new vault", async ({ page, baseURL }) => {
  const problems = watch(page, baseURL ?? "");
  await open(page);
  // the form stands in a dialog, which its address opens
  await expect(page.locator("#auth-reset").getByRole("heading", { level: 2, name: "Set a new password" })).toBeVisible();
  const recovery = page.getByLabel("Recovery code", { exact: true });
  const password = page.getByLabel("New password", { exact: true });
  for (const field of [form(page).getByLabel("Sign-in name"), form(page).getByLabel("Reset code"), recovery, password, page.getByLabel("Repeat new password")]) {
    await expect(field).toBeVisible();
    await expect(field).toBeEditable();
  }
  // nothing a person types has a name a browser could send it under
  for (const id of ["reset-name", "reset-code", "reset-recovery", "reset-password", "reset-repeat", "reset-confirm"]) {
    await expect(page.locator(`#${id}`)).not.toHaveAttribute("name", /.*/);
  }
  await expect(page.getByRole("group", { name: "Your encrypted data" })).toBeVisible();
  const keep = page.getByRole("radio", { name: KEEP });
  const fresh = page.getByRole("radio", { name: FRESH });
  await expect(keep).toBeChecked();
  await expect(fresh).not.toBeChecked();
  const warning = page.locator("#reset-warning");
  const confirm = page.getByRole("checkbox", { name: "I understand that this data is lost for good." });
  await expect(warning).toBeHidden();
  await expect(confirm).toBeHidden();
  // the choice that loses the data says so before it is taken
  await expect(fresh).toHaveAccessibleDescription(/your encrypted data is lost for good.*Nobody can bring it back/);
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);

  await recovery.fill(RECOVERY);
  await fresh.check();
  await expect(warning).toBeVisible();
  await expect(warning).toContainText("the settings saved in your account, your deck backups and your chat history");
  await expect(warning).toContainText("Your account, your display name and your contacts stay.");
  await expect(confirm).toBeVisible();
  await expect(confirm).not.toBeChecked();
  await expect(recovery).toBeHidden();
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  // back again: the recovery code that was typed is still there
  await keep.check();
  await expect(warning).toBeHidden();
  await expect(recovery).toHaveValue(RECOVERY);

  // each password has an eye of its own; the codes are text from the start
  const eyes = page.getByRole("button", { name: "Show the password" });
  await expect(eyes).toHaveCount(2);
  await password.fill(PASSWORD);
  await expect(password).toHaveAttribute("type", "password");
  await eyes.first().click();
  await expect(password).toHaveAttribute("type", "text");
  await expect(password).toHaveValue(PASSWORD);
  await expect(page.locator("#reset-repeat")).toHaveAttribute("type", "password");
  await expect(password).toHaveAttribute("autocomplete", "new-password");
  expect(problems).toEqual([]);
});

test("nothing is sent before the form is complete, and no new vault before the warning is confirmed", async ({ page }) => {
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen));
  await open(page);
  const alert = page.getByRole("alert");
  await submit(page).click();
  await expect(alert).toHaveText(MISSING);
  await form(page).getByLabel("Sign-in name").fill("erika");
  await page.getByLabel("New password", { exact: true }).fill(PASSWORD);
  await page.getByLabel("Repeat new password").fill(PASSWORD);
  // a recovery code is no reset code
  await form(page).getByLabel("Reset code").fill(RECOVERY);
  await submit(page).click();
  await expect(alert).toHaveText("That is not a reset code. It starts with RESET, followed by eight groups of four characters.");
  await form(page).getByLabel("Reset code").fill(CODE);
  await submit(page).click();
  await expect(alert).toHaveText("Enter your recovery code, or choose the empty vault.");
  await page.getByRole("radio", { name: FRESH }).check();
  await submit(page).click();
  await expect(alert).toHaveText("Confirm first that you know what is lost.");
  await page.getByRole("checkbox", { name: "I understand that this data is lost for good." }).check();
  await page.getByLabel("Repeat new password").fill("another harbour");
  await submit(page).click();
  await expect(alert).toHaveText("The two passwords are not the same.");
  await page.getByLabel("New password", { exact: true }).fill("short");
  await page.getByLabel("Repeat new password").fill("short");
  await submit(page).click();
  await expect(alert).toHaveText("The password needs at least 8 characters.");
  expect(seen).toEqual([]);
});

test("a name or a code that Central refuses reads the same, whichever it was", async ({ page }) => {
  const problems = errors(page);
  const cases: [Answers, string[]][] = [
    [{ discover: "unknown" }, ["discover"]],
    [{ discover: "legacy" }, ["discover"]],
    [{ start: "refused" }, ["discover", "reset_start"]],
  ];
  for (const [answers, asked] of cases) {
    const seen: Body[] = [];
    await page.unrouteAll();
    await page.route("**/api/v1", central(seen, answers));
    await open(page);
    await fill(page);
    await submit(page).click();
    await expect(page.getByRole("alert")).toHaveText(REFUSED, { timeout: 30_000 });
    expect(operations(seen)).toEqual(asked);
    expect(seen[0]).toEqual({ operation: "discover", username: "erika" });
    // the form is back with what it held, but for the passwords
    await expect(form(page).getByLabel("Sign-in name")).toBeFocused();
    await expect(form(page).getByLabel("Sign-in name")).toHaveValue("Erika");
    await expect(form(page).getByLabel("Reset code")).toHaveValue(CODE);
    await expect(page.getByRole("radio", { name: FRESH })).toBeChecked();
    await expect(page.getByLabel("New password", { exact: true })).toHaveValue("");
    await expect(page.getByLabel("Repeat new password")).toHaveValue("");
    // the password never left the Worker
    expect(JSON.stringify(seen)).not.toContain("lantern");
    if (asked.length === 2) {
      const start = seen[1] as { username: string; code: string; registration: number[] };
      expect(Object.keys(start).sort()).toEqual(["code", "operation", "registration", "username"]);
      expect(start.username).toBe("erika");
      expect(start.code).toBe(CODE);
      expect(start.registration).toHaveLength(32);
    }
  }
  expect(problems).toEqual([]);
});

test("a recovery code that is none, or that opens nothing, stops the reset before the code is spent", async ({ page }) => {
  const problems = errors(page);
  const cases: [string, Answers, string[]][] = [
    // not a recovery code at all: the reset code goes nowhere
    ["certainly not a code", {}, ["discover"]],
    // well formed, and the wrapper is not its own
    [RECOVERY, { recovery: Array(73).fill(0) }, ["discover", "reset_start"]],
    // an account that has no recovery wrapper
    [RECOVERY, { recovery: null }, ["discover", "reset_start"]],
  ];
  for (const [recovery, answers, asked] of cases) {
    const seen: Body[] = [];
    await page.unrouteAll();
    await page.route("**/api/v1", central(seen, answers));
    await open(page);
    await fill(page, recovery);
    await submit(page).click();
    await expect(page.getByRole("alert")).toHaveText(NOT_OPENED, { timeout: 30_000 });
    // no finish: the reset code is not spent
    expect(operations(seen)).toEqual(asked);
    await expect(page.getByLabel("Recovery code", { exact: true })).toHaveValue(recovery);
    await expect(page.getByLabel("New password", { exact: true })).toHaveValue("");
    // neither the password nor the recovery code left the Worker
    expect(JSON.stringify(seen)).not.toContain("lantern");
    expect(JSON.stringify(seen)).not.toContain(recovery);
    expect(JSON.stringify(seen)).not.toContain(recovery.replaceAll("-", ""));
  }
  expect(problems).toEqual([]);
});

test("a new vault: its recovery code is shown once, copied or saved, and kept before the way on", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const problems = errors(page);
  const seen: Body[] = [];
  // this browser remembers a session the reset ended
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", central(seen));
  await open(page);
  await fill(page);
  await submit(page).click();
  await expect(page.locator("#reset-steps [role=status]")).toHaveText("Securing your password … this takes a moment and happens only in your browser.");
  await expect(page.getByRole("heading", { name: "Your new password is set" })).toBeFocused({ timeout: 60_000 });
  await expect(page.getByText("You start with an empty vault and are signed out everywhere.")).toBeVisible();
  // the block that asks for a code went with the form
  await expect(mail(page)).toBeHidden();

  expect(operations(seen).filter((op) => op !== "refresh_session")).toEqual(["discover", "reset_start", "reset_finish", "account_summary"]);
  const finish = seen[2] as { attempt: number[]; record: number[]; wrapped_master: number[]; vault: { kind: string; document: number[]; recovery: number[] } };
  expect(Object.keys(finish).sort()).toEqual(["attempt", "operation", "record", "vault", "wrapped_master"]);
  expect(finish.attempt).toEqual(Array(32).fill(7));
  expect(finish.record).toHaveLength(192);
  expect(finish.wrapped_master).toHaveLength(73);
  expect(Object.keys(finish.vault).sort()).toEqual(["document", "kind", "recovery"]);
  expect(finish.vault.kind).toBe("new");
  expect(finish.vault.recovery).toHaveLength(73);
  expect(finish.vault.document.length).toBeGreaterThan(16);

  // the code is the Worker's own and never went to Central; nor did the password
  const shown = (await page.locator("#reset-steps .secret code").textContent()) ?? "";
  expect(shown).toMatch(/^([0-9A-HJKMNP-TV-Z]{4}-){7}[0-9A-HJKMNP-TV-Z]{4}$/);
  expect(JSON.stringify(seen)).not.toContain(shown);
  expect(JSON.stringify(seen)).not.toContain("lantern");
  // the session Central no longer knows is forgotten
  expect(await page.evaluate(() => localStorage.getItem("baylee-central-session"))).toBeNull();
  // the form's fields are gone, and with them what they held
  await expect(page.locator("#reset-steps input[type=password], #reset-steps input[type=text]")).toHaveCount(0);

  // the registration's ways to keep it (keep.rs), each made only when it is asked for
  const steps = page.locator("#reset-steps");
  const way = (name: string) => steps.getByRole("button", { name, exact: true });
  for (const name of ["Copy recovery code", "Save as a text file", "Print", "Mail it to myself"]) await expect(way(name)).toBeVisible();
  const before = await page.content();
  expect(before.split(shown)).toHaveLength(2);
  expect(before).not.toContain("data:text");
  expect(before).not.toContain("mailto:");
  await expect(page.locator("a[download], a[href^='mailto:'], .code-sheet")).toHaveCount(0);

  await way("Copy recovery code").click();
  await expect(way("Recovery code copied")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(shown);
  // the file names the account the reset was for, and its link is gone again
  const [download] = await Promise.all([page.waitForEvent("download"), way("Save as a text file").click()]);
  expect(download.suggestedFilename()).toBe("baylee-recovery-code.txt");
  const file = await readFile(await download.path(), "utf8");
  expect(file.split("\n").slice(0, 4)).toEqual(["Baylee recovery code", "Sign-in name: erika", "", shown]);
  await expect(page.locator("a[download]")).toHaveCount(0);
  // the mail knows no address here: its mail program asks for one
  const asked: string[] = [];
  const protocol = await page.context().newCDPSession(page);
  await protocol.send("Page.enable");
  protocol.on("Page.frameRequestedNavigation", (event) => asked.push(event.url));
  // the first press unfolds the warning, the second hands the draft over
  await way("Mail it to myself").click();
  await expect(way("Mail it to myself")).toHaveAttribute("aria-expanded", "true");
  expect(asked).toEqual([]);
  await way("Mail it to myself").click();
  await expect.poll(() => asked.length).toBe(1);
  const mailto = new URL(asked[0] ?? "");
  expect(mailto.protocol).toBe("mailto:");
  expect(mailto.pathname).toBe("");
  expect(mailto.searchParams.get("body")).toBe(file.replaceAll("\n", "\r\n"));
  expect(await page.content()).not.toContain("mailto:");
  await expect(page).toHaveURL(/\/en\/reset$/);
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  // the code's one line and its ways to keep it hold on the narrowest phone
  expect(await narrow(page)).toBe(0);

  // no way on before the person says the code is saved
  const on = page.locator("#reset-steps").getByRole("button", { name: "Sign in" });
  await on.click();
  await expect(page.locator("#reset-steps [role=alert]")).toHaveText("Save the code first, then confirm it.");
  await expect(page).toHaveURL(/\/en\/reset$/);
  await page.getByLabel("I have saved my recovery code").check();
  await on.click();
  await expect(page).toHaveURL(/\/en\/signin$/);
  expect(problems).toEqual([]);
});

// German has the longest words: the new vault's code step, with the
// registration's ways to keep the code (keep.rs), at 320 px in both
// schemes, and its print is the sheet alone.
test("a new vault's code step holds in German at 320 px in both schemes, and its print is the sheet alone", async ({ page }) => {
  const problems = errors(page);
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen));
  // the print dialog, counted instead of shown
  await page.addInitScript(() => {
    let printed = 0;
    Object.defineProperty(window, "print", { configurable: true, value: () => (printed += 1) });
    Object.defineProperty(window, "printed", { get: () => printed });
  });
  await page.setViewportSize({ width: 320, height: 760 });
  await open(page, "de");
  await page.locator("#reset-name").fill("Erika");
  await page.locator("#reset-code").fill(CODE);
  await page.locator("#reset-new").check();
  await page.locator("#reset-confirm").check();
  await page.locator("#reset-password").fill(PASSWORD);
  await page.locator("#reset-repeat").fill(PASSWORD);
  await form(page).locator("button[type=submit]").click();
  await expect(page.locator("#reset-done-title")).toBeFocused({ timeout: 60_000 });
  const shown = (await form(page).locator(".secret code").textContent()) ?? "";
  expect(shown).toMatch(/^([0-9A-HJKMNP-TV-Z]{4}-){7}[0-9A-HJKMNP-TV-Z]{4}$/);
  for (const name of ["Als Textdatei speichern", "Drucken", "Im Passwortmanager speichern"]) {
    await expect(form(page).getByRole("button", { name, exact: true })).toBeVisible();
  }
  // nothing of the step reaches past its card, and the page needs no sideways scrolling
  const card = form(page).locator("section.card");
  expect(
    await card.evaluate((el) => {
      const edge = el.getBoundingClientRect().right + 0.5;
      const beyond = [...el.querySelectorAll("*")]
        .filter((node) => {
          const box = node.getBoundingClientRect();
          return box.width > 0 && box.right > edge;
        })
        .map((node) => `${node.tagName.toLowerCase()}.${node.className}#${node.id}:${Math.round(node.getBoundingClientRect().right - edge)}`);
      return { beyond, scroll: el.scrollWidth - el.clientWidth };
    }),
  ).toEqual({ beyond: [], scroll: 0 });
  expect(await narrow(page)).toBe(0);
  expect(await targets(page)).toEqual([]);
  expect(await schemes(page)).toEqual([]);

  await form(page).getByRole("button", { name: "Drucken", exact: true }).click();
  await expect.poll(() => page.evaluate(() => Reflect.get(window, "printed"))).toBe(1);
  await page.emulateMedia({ media: "print" });
  await expect(page.locator(".code-sheet")).toBeVisible();
  const printed = (await page.evaluate(() => document.body.innerText.trim())).split("\n").filter((line) => line.trim() !== "");
  expect(printed.slice(0, 4)).toEqual(["Baylee", "Baylee-Wiederherstellungscode", "Anmeldename: erika", shown]);
  expect(printed).toHaveLength(6);
  await page.emulateMedia({ media: "screen" });
  await expect(page.locator(".code-sheet")).toBeHidden();
  expect(JSON.stringify(seen)).not.toContain(shown);
  expect(problems).toEqual([]);
});

test("a finish whose answer is lost is not called done, and the code that may count is still shown", async ({ page }) => {
  const problems = errors(page);
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen, { finish: "lost" }));
  await open(page);
  await fill(page);
  await submit(page).click();
  await expect(page.getByRole("heading", { name: "No answer came back" })).toBeFocused({ timeout: 60_000 });
  await expect(page.getByRole("heading", { name: "Your new password is set" })).toHaveCount(0);
  await expect(page.getByText("we cannot tell whether your new password was set")).toBeVisible();
  await expect(page.getByText("If your new password does not work, this code is worth nothing.")).toBeVisible();
  await expect(page.locator("#reset-steps .secret code")).toHaveText(/^([0-9A-Z]{4}-){7}[0-9A-Z]{4}$/);
  expect(operations(seen)).toEqual(["discover", "reset_start", "reset_finish"]);
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  expect(problems).toEqual([]);
});

test("a finish that Central refuses changes nothing and shows no code", async ({ page }) => {
  const problems = errors(page);
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen, { finish: "refused" }));
  await open(page);
  await fill(page);
  await submit(page).click();
  await expect(page.getByRole("alert")).toHaveText("Something went wrong. Try again, and if it keeps happening, tell us.", { timeout: 60_000 });
  await expect(page.locator(".secret")).toHaveCount(0);
  await expect(form(page).getByLabel("Reset code")).toHaveValue(CODE);
  expect(operations(seen)).toEqual(["discover", "reset_start", "reset_finish"]);
  expect(problems).toEqual([]);
});

test("someone without a code asks for one by mail: only a name is sent, not at a robot's pace, and no mail is promised", async ({ page }) => {
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen));
  await open(page);
  const block = mail(page);
  const alert = block.getByRole("alert");
  const said = block.getByRole("status");
  // a form filled in faster than a person types is not sent, and says so
  await mailName(page).fill("  Erika ");
  await send(page).click();
  await expect(alert).toHaveText("That was too quick. Try again in a moment.");
  expect(seen).toEqual([]);

  // the block stands before the form, with a heading and a field of its own
  await expect(block.getByRole("heading", { level: 2, name: "No reset code?" })).toBeVisible();
  await expect(page.locator("section.reset-mail + #reset-steps")).toHaveCount(1);
  await expect(block).toContainText("If your account has a confirmed e-mail address, we send a reset code to it.");
  await expect(block.getByLabel("Sign-in name")).toHaveAttribute("id", "reset-mail-name");
  await expect(mailName(page)).toHaveAccessibleDescription("The name you sign in with, not your e-mail address.");
  await expect(mailName(page)).toHaveAttribute("autocomplete", "username");
  await expect(mailName(page)).not.toHaveAttribute("name", /.*/);
  // the form says where a code comes from, and for how long each kind works
  await expect(page.locator("#auth-reset .auth-lead")).toHaveText(
    "For when you forgot your password: with a reset code you set a new one here. The code comes by e-mail to your confirmed address, or from an administrator.",
  );
  await expect(form(page).getByLabel("Reset code")).toHaveAccessibleDescription(
    "By e-mail or from an administrator. It starts with RESET and works once: for one hour if it came by e-mail, for 24 hours if an administrator made it.",
  );
  // with the block's refusal showing, in the dark scheme and in the light one
  expect(await schemes(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  expect(await narrow(page)).toBe(0);
  // by keyboard: the name, its button, then the form below
  await mailName(page).focus();
  for (const next of [send(page), form(page).getByLabel("Sign-in name"), form(page).getByLabel("Reset code")]) {
    await page.keyboard.press("Tab");
    await expect(next).toBeFocused();
  }

  // what is no sign-in name goes nowhere: Central's refusal would read as "no mail here"
  await afterReading(page);
  const none = "That is not a sign-in name. Enter the name you sign in with, not your e-mail address.";
  for (const typed of ["", "er", "erika@example.org", "erika mustermann"]) {
    await mailName(page).fill(typed);
    await send(page).click();
    await expect(alert).toHaveText(none);
  }
  expect(seen).toEqual([]);
  await expect(form(page).getByLabel("Sign-in name")).toHaveValue("");

  await mailName(page).fill("  Erika ");
  await mailName(page).press("Enter");
  await expect(said).toHaveText(SENT);
  await expect(alert).toBeHidden();
  // the name as Central keeps names, the page's language, and nothing else
  expect(seen).toEqual([{ operation: "reset_mail", username: "erika", lang: "en" }]);
  // the code that arrives is redeemed below, for this name
  await expect(form(page).getByLabel("Sign-in name")).toHaveValue("erika");
  await expect(mailName(page)).toBeFocused();
  // with what the block says of the mail showing
  expect(await schemes(page)).toEqual([]);
  expect(await narrow(page)).toBe(0);
});

test("a code by mail that Central does not send is said as what it is", async ({ page }) => {
  const seen: Body[] = [];
  const answers: Answers = {};
  await page.route("**/api/v1", central(seen, answers));
  await open(page);
  const alert = mail(page).getByRole("alert");
  await mailName(page).fill("erika");
  await afterReading(page);
  const cases: [NonNullable<Answers["mail"]>, string][] = [
    ["busy", "Too many requests for now. Try again later."],
    ["none", "This server sends no mail. Ask an administrator for a reset code."],
    ["down", "Baylee Central is not answering right now. Try again in a moment."],
    ["lost", "No connection. Check your network and try again."],
  ];
  for (const [answer, text] of cases) {
    answers.mail = answer;
    await send(page).click();
    await expect(alert).toHaveText(text);
    // nothing reads as a sent mail, as a wrong name or as a refused code
    await expect(mail(page).locator("[role=status]")).toHaveText("");
    await expect(form(page).getByRole("alert")).toBeHidden();
  }
  expect(operations(seen)).toEqual(["reset_mail", "reset_mail", "reset_mail", "reset_mail"]);
  // the button is the page's again after each answer
  await expect(send(page)).not.toHaveAttribute("aria-disabled", "true");
  delete answers.mail;
  await send(page).click();
  await expect(mail(page).getByRole("status")).toHaveText(SENT);
  await expect(alert).toBeHidden();
  expect(await axe(page)).toEqual([]);
});

test("the sign-in form leads to it by a plain link, on its address and over another page", async ({ page, baseURL }) => {
  const problems = watch(page, baseURL ?? "");
  // its address shows the form's dialog over the start page
  await page.goto("/en/signin");
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  const link = page.locator("#auth-signin").getByRole("link", { name: "Set a new one with a reset code" });
  await expect(link).toHaveAttribute("href", "/en/reset");
  await expect(page.locator("#auth-signin").getByText("Forgot your password?")).toBeVisible();
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  await link.click();
  await expect(page).toHaveURL(/\/en\/reset$/);
  // the link opens the reset's dialog in place of the sign-in's
  await expect(page.locator("#auth-reset").getByRole("heading", { level: 2, name: "Set a new password" })).toBeVisible();
  await expect(page.locator("#auth-signin")).toBeHidden();

  await page.goto("/en/faq");
  const answer = page.locator("section.qa").filter({ hasText: "I forgot my password" });
  await expect(answer.getByRole("link", { name: "on this page" })).toHaveAttribute("href", "/en/reset");
  await expect(answer).not.toContainText("cannot be redeemed");
  // the answer names the mail, and the administrator for an account without an address
  await expect(answer).toContainText("If your account has a confirmed e-mail address, you can have the code sent to it there. Otherwise, an administrator gives you one.");
  const menu = page.locator(".menu-btn");
  if (await menu.isVisible()) await menu.click();
  await page.locator("a.nav-account").click();
  const dialog = page.locator("#auth-signin");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator("leptos-island")).toHaveAttribute("data-hydrated", "", { timeout: 15_000 });
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  await dialog.getByRole("link", { name: "Set a new one with a reset code" }).click();
  await expect(page).toHaveURL(/\/en\/reset$/);
  await expect(page.locator("dialog[open]")).toHaveCount(1);
  await expect(page.locator("#auth-reset")).toBeVisible();
  await expect(form(page).getByLabel("Reset code")).toBeVisible();
  expect(problems).toEqual([]);
});

test("the page speaks German by hand", async ({ page }) => {
  await open(page, "de");
  await expect(page.locator("#auth-reset").getByRole("heading", { level: 2, name: "Neues Passwort setzen" })).toBeVisible();
  await page.getByRole("radio", { name: "Ich habe ihn nicht. Mit einem leeren Tresor neu anfangen." }).check();
  await expect(page.locator("#reset-warning")).toContainText("Niemand kann sie zurückholen, auch wir nicht.");
  expect(await axe(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  // the warning and its box, in the longer words, on the narrowest phone
  expect(await narrow(page)).toBe(0);

  // the block that asks for a code by mail, in the page's language
  const seen: Body[] = [];
  await page.route("**/api/v1", central(seen));
  const block = mail(page);
  await expect(block.getByRole("heading", { level: 2, name: "Kein Reset-Code?" })).toBeVisible();
  await mailName(page).fill("erika");
  await afterReading(page);
  await block.getByRole("button", { name: "Code per E-Mail schicken" }).click();
  await expect(block.getByRole("status")).toHaveText(
    "Wenn dieser Account eine bestätigte E-Mail-Adresse hat, ist ein Reset-Code dorthin unterwegs. Er gilt eine Stunde.",
  );
  expect(seen).toEqual([{ operation: "reset_mail", username: "erika", lang: "de" }]);
  expect(await schemes(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  expect(await narrow(page)).toBe(0);
});

test.describe("without script", () => {
  test.use({ javaScriptEnabled: false });

  // Playwright's text matching passes over what a <noscript> holds, so the
  // notice is read from the page itself: the browser made an element of
  // it and drew it, in the form's own box.
  test("the page says that it needs script, and why", async ({ page }) => {
    await page.goto("/en/reset");
    const notice = await page.locator("noscript > p.notice.auth-noscript").evaluateAll((all) =>
      all.map((element) => ({ text: element.textContent, height: element.getBoundingClientRect().height })),
    );
    expect(notice).toHaveLength(1);
    expect(notice[0].text).toBe(
      "Setting a new password needs JavaScript: your password and your recovery code are processed in your browser and never sent to us.",
    );
    expect(notice[0].height).toBeGreaterThan(20);
    // the form stands in a dialog that only script opens: it stays shut, but
    // its fields, their labels and the choice are in the markup all the same
    await expect(page.locator("leptos-island").first()).not.toHaveAttribute("data-hydrated", /.*/);
    await expect(page.locator("dialog[open]")).toHaveCount(0);
    await expect(form(page).getByLabel("Reset code")).toHaveCount(1);
    await expect(page.getByLabel(KEEP)).toBeChecked();
  });
});

test.describe("before the islands run", () => {
  // the service worker would fetch the WebAssembly past the page's routes
  test.use({ serviceWorkers: "block" });

  test("a submit sends nothing: the codes and the password stay in the page", async ({ page }) => {
    const posted: string[] = [];
    page.on("request", (request) => {
      if (request.method() !== "GET" && request.method() !== "HEAD") posted.push(`${request.method()} ${request.url()} ${request.postData() ?? ""}`);
    });
    // the WebAssembly never arrives: the island never takes the form over
    await page.route("**/assets/islands.*.wasm", (route) => route.abort());
    await page.goto("/en/reset");
    // the block that asks for a code by mail is a form as well
    await page.locator("#reset-mail-name").fill("erika");
    await page.locator("#reset-mail-name").press("Enter");
    await page.locator("#reset-mail-name").evaluate((field: HTMLInputElement) => field.form?.requestSubmit());
    await page.locator("#reset-name").fill("erika");
    await page.locator("#reset-code").fill(CODE);
    await page.locator("#reset-recovery").fill(RECOVERY);
    await page.locator("#reset-password").fill(PASSWORD);
    await page.locator("#reset-repeat").fill(PASSWORD);
    await page.locator("#reset-repeat").press("Enter");
    await page.locator("#reset-repeat").evaluate((field: HTMLInputElement) => field.form?.requestSubmit());
    await page.waitForTimeout(500);
    await expect(page).toHaveURL(/\/en\/reset$/);
    expect(posted).toEqual([]);
  });
});

/**
 * Every request but the page's own navigations, with the Referer it
 * carries. A browser sends no fragment; Playwright reports a navigation's
 * address with the fragment it was given, so the navigations are left out.
 */
function requests(page: Page): string[] {
  const sent: string[] = [];
  page.on("request", (request) => {
    if (request.isNavigationRequest()) return;
    sent.push(`${request.method()} ${request.url()} ${request.headers()["referer"] ?? ""} ${request.postData() ?? ""}`);
  });
  return sent;
}

// The reset mail's button links to `/{lang}/reset#code=RESET-…` (docs/accounts/email.md,
// "The code in the button's link"): the island fills the field from the
// fragment, removes it from the address bar at once and sends nothing until
// the person sends the form.
test.describe("the code from the mail's button", () => {
  // the service worker would fetch the WebAssembly past the page's routes
  test.use({ serviceWorkers: "block" });

  test("fills the code's field, leaves the address bar and the history at once, and sends nothing until the form is sent", async ({ page, baseURL }) => {
    const problems = watch(page, baseURL ?? "");
    const seen: Body[] = [];
    await page.route("**/api/v1", central(seen));
    const sent = requests(page);
    await page.goto("/en/");
    const before = await page.evaluate(() => history.length);
    await page.goto(`/en/reset#code=${CODE}`);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(form(page).getByLabel("Reset code")).toHaveValue(CODE);
    // the address bar and the history's current entry hold no code, and
    // the entry was replaced, not added
    await expect(page).toHaveURL(/\/en\/reset$/);
    expect(await page.evaluate(() => ({ hash: location.hash, href: location.href, length: history.length }))).toEqual({
      hash: "",
      href: `${baseURL}/en/reset`,
      length: before + 1,
    });
    // nothing was asked of Central, and no request held the code
    await expect(submit(page)).toBeEnabled();
    expect(seen).toEqual([]);
    expect(sent.filter((line) => line.includes(CODE) || line.includes("code="))).toEqual([]);
    // back and forth: the entry is the page without the code
    await page.goBack();
    await expect(page).toHaveURL(/\/en\/$/);
    await page.goForward();
    await expect(page).toHaveURL(/\/en\/reset$/);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    expect(await page.evaluate(() => location.hash)).toBe("");
    await page.reload();
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(form(page).getByLabel("Reset code")).toHaveValue("");

    // the form sends the code only once the person sends it
    await page.goto("/en/");
    await page.goto(`/en/reset#code=${CODE}`);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(form(page).getByLabel("Reset code")).toHaveValue(CODE);
    await form(page).getByLabel("Sign-in name").fill("Erika");
    await page.getByRole("radio", { name: FRESH }).check();
    await page.getByRole("checkbox", { name: "I understand that this data is lost for good." }).check();
    await page.getByLabel("New password", { exact: true }).fill(PASSWORD);
    await page.getByLabel("Repeat new password").fill(PASSWORD);
    expect(seen).toEqual([]);
    expect(sent.filter((line) => line.includes(CODE) || line.includes("code="))).toEqual([]);
    await submit(page).click();
    await expect.poll(() => operations(seen), { timeout: 60_000 }).toContain("reset_start");
    expect(seen[0]).toEqual({ operation: "discover", username: "erika" });
    expect((seen[1] as { code: string }).code).toBe(CODE);
    await expect(page.getByRole("heading", { name: "Your new password is set" })).toBeVisible({ timeout: 60_000 });
    const shown = (await page.locator("#reset-steps .secret code").textContent()) ?? "";
    expect(shown).not.toBe("");

    // The link opened in the tab that shows the page already: a move within
    // the page, which runs no island. The fragment goes; the page stays as
    // it was, the new vault's recovery code still shown once.
    const asked = seen.length;
    await page.goto(`/en/reset#code=${CODE}`);
    await expect(page).toHaveURL(/\/en\/reset$/);
    expect(await page.evaluate(() => location.hash)).toBe("");
    await expect(page.locator("#reset-steps .secret code")).toHaveText(shown);
    await expect(page.getByRole("heading", { name: "Your new password is set" })).toBeVisible();
    expect(seen.length).toBe(asked);
    expect(problems).toEqual([]);
  });

  test("lower case and without hyphens, as a person might type it, it is filled in as printed", async ({ page }) => {
    const seen: Body[] = [];
    await page.route("**/api/v1", central(seen));
    await page.goto(`/en/reset#code=${CODE.toLowerCase().replaceAll("-", "")}`);
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(form(page).getByLabel("Reset code")).toHaveValue(CODE);
    await expect(page).toHaveURL(/\/en\/reset$/);
    expect(seen).toEqual([]);
  });

  for (const [what, hash] of [
    ["a confirmation code", "#code=000G-40R4"],
    ["a recovery code", `#code=${RECOVERY}`],
    ["a code cut short", `#code=${CODE.slice(0, 30)}`],
    ["an encoded character", `#code=${CODE.slice(0, 20)}%2D${CODE.slice(21)}`],
    ["a second field", `#code=${CODE}&code=${CODE}`],
    ["nothing", "#code="],
  ] as const) {
    test(`${what} in the fragment fills nothing, and the fragment goes all the same`, async ({ page, baseURL }) => {
      const problems = watch(page, baseURL ?? "");
      const seen: Body[] = [];
      await page.route("**/api/v1", central(seen));
      await page.goto(`/en/reset${hash}`);
      await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
      await expect(page).toHaveURL(/\/en\/reset$/);
      expect(await page.evaluate(() => location.hash)).toBe("");
      await expect(form(page).getByLabel("Reset code")).toHaveValue("");
      await page.waitForTimeout(300);
      expect(seen).toEqual([]);
      expect(problems).toEqual([]);
    });
  }

  test("another fragment, a place on the page, stays", async ({ page }) => {
    await page.goto("/en/reset#reset-mail-title");
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(page).toHaveURL(/\/en\/reset#reset-mail-title$/);
    await expect(form(page).getByLabel("Reset code")).toHaveValue("");
  });

  test("a code typed before the islands ran stays, and the fragment goes", async ({ page }) => {
    let release: (() => void) | undefined;
    const typed = new Promise<void>((resolve) => {
      release = resolve;
    });
    await page.route("**/assets/islands.*.wasm", async (route) => {
      await typed;
      await route.continue();
    });
    await page.goto(`/en/reset#code=${CODE}`);
    const other = "RESET-ZYXW-VTSR-QPNM-KJHG-FEDC-BA98-7654-3210";
    await page.locator("#reset-code").fill(other);
    release?.();
    await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
    await expect(form(page).getByLabel("Reset code")).toHaveValue(other);
    await expect(page).toHaveURL(/\/en\/reset$/);
  });
});
