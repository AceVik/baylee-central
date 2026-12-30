import { expect, test, type Page } from "@playwright/test";

import { ASSISTANT, PASSWORD, THEN, button, changes, open, sound, world } from "./admin-central.ts";

// The assistant's page (crates/central-web/src/islands/admin/assistant/,
// docs/website/assistant-settings.md §8) in a real browser against a stand-in Central
// (admin-central.ts): what stands now as figures, the settings as read, a
// number typed or chosen from the powers of two, a save checked before it is
// sent, the password once more, and a key that goes in once and is never
// shown again.

test.use({ serviceWorkers: "block" });

const PAGE = "/en/account/admin/assistant";
const KEY = "fake-key-for-tests-only";
const NO_KEY =
  "No key is stored: Central asks the provider without one, as local servers such as LM Studio expect. A key is sealed when it is saved and never shown again.";

/** The figures above the form: what is saved and what the service counts. */
const figures = (page: Page) => page.getByRole("list", { name: "The assistant now" }).getByRole("listitem");
const values = (page: Page) => figures(page).locator(".admin-figure-value");
/** The line under a figure; a figure with nothing to add has none. */
const sub = (page: Page, at: number) => figures(page).nth(at).locator(".admin-figure-sub");
/** The list a number's field offers. */
const offered = (page: Page, label: string) => page.getByRole("listbox", { name: label }).getByRole("option");
/** Takes `value` from the list of the choice's field `id` (islands/choice.rs). */
async function choose(page: Page, id: string, value: string) {
  await page.locator(id).click();
  await page.locator(`${id}-list [data-value="${value}"]`).click();
  await expect(page.locator(id)).toHaveAttribute("data-value", value);
}
/** The switch of the page, by its label alone (its question mark names the label too). */
const offer = (page: Page) => page.getByLabel("Offer the assistant in the game", { exact: true });

test("the settings are read into the figures and the form, and a number out of its range sends nothing", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, PAGE);
  await expect(page.locator("h1")).toHaveText("Assistant");
  await expect(figures(page).locator(".admin-figure-label")).toHaveText(["State", "Provider", "API key", "Requests today"]);
  await expect(values(page)).toHaveText(["Off", "DeepSeek", "None", "0 of 2,000"]);
  await expect(figures(page).locator(".admin-figure-sub")).toHaveText([
    "The game offers it to nobody.", "deepseek-flash", "Sealed when saved, never shown again.", "Players: 0 · Running now: 0",
  ]);
  await expect(page.locator("#assistant-changed")).toHaveText("Never saved: these are the defaults.");
  await expect(page.locator("#assistant-enabled")).not.toBeChecked();
  await expect(page.locator("#assistant-api")).toHaveAttribute("data-value", "deep_seek");
  await expect(page.locator("#assistant-api")).toHaveText("DeepSeek");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://api.deepseek.com/v1");
  await expect(page.locator("#assistant-model")).toHaveValue("deepseek-flash");
  await expect(page.locator("#assistant-name")).toHaveValue("DeepSeek");
  await expect(page.locator("#assistant-high-tokens")).toHaveValue("8192");
  await expect(page.locator("#assistant-medium-effort")).toHaveAttribute("data-value", "medium");
  await expect(page.locator("#assistant-key")).toHaveValue("");
  // the key is optional, and the field says so (owner, 4.12.2026)
  await expect(page.getByLabel("API key (optional)")).toHaveAttribute("id", "assistant-key");
  await expect(page.locator("#assistant-key")).toHaveAttribute("type", "password");
  await expect(page.locator("#assistant-key")).toHaveAttribute("autocomplete", "off");
  await expect(page.locator("#assistant-key-hint")).toHaveText(NO_KEY);
  // nothing to remove yet, and nothing typed
  await expect(page.locator("#assistant-key-remove")).toBeHidden();
  await expect(page.locator("#assistant-unsaved")).toBeEmpty();
  await expect(page.locator("#assistant-discard")).toHaveAttribute("aria-disabled", "true");
  // what the limits come to: every request of the day at the largest tier
  await expect(page.locator("#assistant-ceiling")).toHaveText("With these limits the model writes at most 16,384,000 tokens a day.");
  // a number's range stands in its label's line; what it counts is behind its question mark
  await expect(page.locator("#assistant-high-tokens-range")).toHaveText("256 – 131,072");
  await expect(page.locator("#assistant-high-tokens-hint")).toHaveText("The most the model may write for one answer.");
  await expect(page.locator("#assistant-low-secs-range")).toHaveText("5 – 1,024");
  await expect(page.locator("#assistant-low-secs-hint")).toHaveText("How long one answer may take.");
  // what the switch means is behind the question mark beside it, and described to a reader with the switch
  await expect(page.locator("#assistant-enabled")).toHaveAttribute("aria-describedby", "assistant-enabled-hint");
  await page.getByRole("button", { name: "What this means – Offer the assistant in the game" }).click();
  await expect(page.locator("#assistant-enabled-hint")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("#assistant-enabled-hint")).toBeHidden();
  // the three tiers stand one under another, each a row of its three fields
  const tiers = await page.locator(".assistant-tier").evaluateAll((all) => all.map((tier) => {
    const fields = [...tier.querySelectorAll(".admin-trio > .field")].map((field) => field.getBoundingClientRect());
    return { left: Math.round(tier.getBoundingClientRect().left), tops: new Set(fields.map((box) => Math.round(box.bottom))).size, fields: fields.length };
  }));
  expect(tiers).toEqual([{ left: tiers[0].left, tops: 1, fields: 3 }, { left: tiers[0].left, tops: 1, fields: 3 }, { left: tiers[0].left, tops: 1, fields: 3 }]);
  await sound(page);

  // a number out of its range is marked where it stands, and named at its field
  await page.locator("#assistant-enabled").check();
  await page.locator("#assistant-low-secs").fill("1025");
  await expect(page.locator("#assistant-low-secs")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("This number is outside its range.");
  await expect(page.locator("#assistant-low-secs")).toBeFocused();
  // a key that is not one, too
  await page.locator("#assistant-low-secs").fill("1024");
  await expect(page.locator("#assistant-low-secs")).not.toHaveAttribute("aria-invalid", "true");
  await page.locator("#assistant-key").fill("short");
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("A key is 20 to 255 visible characters without spaces.");
  await expect(page.locator("#assistant-key")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  // back to what is saved
  await button(page, "Discard changes").click();
  await expect(page.locator("#assistant-low-secs")).toHaveValue("20");
  await expect(page.locator("#assistant-key")).toHaveValue("");
  await expect(page.locator("#assistant-enabled")).not.toBeChecked();
  await expect(page.locator("#assistant-wrong")).toBeEmpty();
  await expect(page.locator("#assistant-unsaved")).toBeEmpty();
  expect(problems).toEqual([]);
});

test("a number is typed freely or chosen from the powers of two, by pointer and by keyboard", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, PAGE);
  const tokens = page.locator("#assistant-high-tokens");
  await expect(tokens).toHaveAttribute("role", "combobox");
  await expect(tokens).toHaveAttribute("aria-expanded", "false");
  // a click opens the list: the range's ends and every power of two between, the standing value marked
  await tokens.click();
  await expect(tokens).toHaveAttribute("aria-expanded", "true");
  await expect(offered(page, "Tokens per answer").locator(".ac-item-label")).toHaveText([
    "256", "512", "1,024", "2,048", "4,096", "8,192", "16,384", "32,768", "65,536", "131,072",
  ]);
  await expect(offered(page, "Tokens per answer").locator("small")).toHaveText([
    "minimum", "2⁹", "2¹⁰", "2¹¹", "2¹²", "2¹³", "2¹⁴", "2¹⁵", "2¹⁶", "maximum",
  ]);
  await sound(page);
  // the arrows walk it from the value that stands there, Enter takes the marked one and sends nothing
  await page.keyboard.press("ArrowDown");
  await expect(tokens).toHaveAttribute("aria-activedescendant", "assistant-high-tokens-option-5");
  await page.keyboard.press("ArrowDown");
  await expect(offered(page, "Tokens per answer").nth(6)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(tokens).toHaveValue("16384");
  await expect(tokens).toHaveAttribute("aria-expanded", "false");
  await expect(tokens).toBeFocused();
  expect(changes(seen)).toEqual([]);
  // typing narrows the list as an autocomplete does; Escape closes it and keeps what is typed
  await tokens.fill("1");
  await expect(offered(page, "Tokens per answer").locator(".ac-item-label")).toHaveText(["1,024", "16,384", "131,072"]);
  await expect(tokens).toHaveAttribute("aria-invalid", "true");
  await page.keyboard.press("Escape");
  await expect(tokens).toHaveAttribute("aria-expanded", "false");
  await expect(tokens).toHaveValue("1");
  // any number of the range may be typed, and only digits stay
  await tokens.fill("3 000 tokens");
  await expect(tokens).toHaveValue("3000");
  await expect(tokens).not.toHaveAttribute("aria-invalid", "true");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  // the button at the field's end opens the list too, and a click takes a value at once
  const secs = page.locator("#assistant-high-secs");
  await secs.locator("xpath=..").getByRole("button", { name: "Choose a value" }).click();
  await expect(offered(page, "Seconds per answer").locator(".ac-item-label")).toHaveText(["5", "8", "16", "32", "64", "128", "256", "512", "1,024"]);
  await offered(page, "Seconds per answer").filter({ hasText: "512" }).click();
  await expect(secs).toHaveValue("512");
  await expect(page.getByRole("listbox")).toHaveCount(0);
  // the limits take the top of their ranges
  await page.locator("#assistant-daily-account").fill("16384");
  await page.locator("#assistant-running").fill("128");
  await page.locator("#assistant-daily-all").click();
  await offered(page, "Requests a day in all").last().click();
  await expect(page.locator("#assistant-daily-all")).toHaveValue("1048576");
  await expect(page.locator("#assistant-ceiling")).toHaveText("With these limits the model writes at most 4,294,967,296 tokens a day.");
  await page.locator("#assistant-medium-tokens").fill("131072");
  await page.locator("#assistant-low-secs").fill("1024");
  await button(page, "Save settings").click();
  await expect(page.getByText("The assistant's settings are saved.")).toBeVisible();
  const saved = changes(seen);
  expect(saved).toHaveLength(1);
  expect(saved[0]?.settings?.tiers.map((tier) => [tier.max_tokens, tier.within_secs])).toEqual([[2048, 1024], [131072, 45], [3000, 512]]);
  expect(saved[0]?.settings).toMatchObject({ daily_per_account: 16384, running: 128, daily_all: 1048576 });
  await expect(values(page).nth(3)).toHaveText("0 of 1,048,576");
  await expect(page.locator("#assistant-unsaved")).toBeEmpty();
  // the defaults of the tiers and the limits come back with one button, and are only typed until saved
  await button(page, "Default tiers and limits").click();
  await expect(tokens).toHaveValue("8192");
  await expect(secs).toHaveValue("90");
  await expect(page.locator("#assistant-daily-all")).toHaveValue("2000");
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  expect(changes(seen)).toHaveLength(1);
  await sound(page);
  expect(problems).toEqual([]);
});

test("a key is saved with the password once more, and only its host comes back", async ({ page }) => {
  const w = world({ stale: true });
  const { seen, problems } = await open(page, w, PAGE);
  await offer(page).check();
  await page.locator("#assistant-key").fill(`  ${KEY}  `);
  await page.locator("#assistant-low-offered").uncheck();
  await button(page, "Save settings").click();
  await expect(page.locator("#admin-password")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  await page.locator("#admin-password").fill(PASSWORD);
  await page.locator(".admin-confirm").getByRole("button", { name: "Save settings", exact: true }).click();
  await expect(page.getByText("The assistant's settings are saved.")).toBeVisible();
  const saved = changes(seen);
  expect(saved).toHaveLength(1);
  expect(saved[0]?.key).toEqual({ key: "set", value: KEY });
  expect(saved[0]?.settings?.enabled).toBe(true);
  expect(saved[0]?.settings?.tiers[0]?.offered).toBe(false);
  expect(w.assistantKey).toBe(KEY);
  // read again: on, the key's host and since when, the field empty
  await expect(values(page)).toHaveText(["On", "DeepSeek", "Stored", "0 of 2,000"]);
  await expect(sub(page, 0)).toHaveText("Players are offered it now.");
  await expect(sub(page, 2)).toContainText("api.deepseek.com · since");
  await expect(figures(page).first()).toHaveClass(/admin-figure-good/);
  await expect(page.locator("#assistant-key-hint")).toContainText("A key for api.deepseek.com has been stored since");
  await expect(page.locator("#assistant-key")).toHaveValue("");
  await expect(page.locator("#assistant-key-remove")).toBeVisible();
  await expect(page.locator("#assistant-low-offered")).not.toBeChecked();
  await expect(page.locator("#assistant-unsaved")).toBeEmpty();
  // the key went in once, and no answer carried it back
  const sent = JSON.stringify(seen);
  expect(sent.split(KEY)).toHaveLength(2);
  expect(sent).not.toContain(PASSWORD);
  await sound(page);
  expect(problems).toEqual([]);
});

test("the assistant is switched on without a key, as a local server expects", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, PAGE);
  await choose(page, "#assistant-api", "compatible");
  await page.locator("#assistant-base-url").fill("http://127.0.0.1:1234/v1");
  await page.locator("#assistant-model").fill("local-model");
  await page.locator("#assistant-name").fill("LM Studio");
  await offer(page).check();
  await button(page, "Save settings").click();
  await expect(page.getByText("The assistant's settings are saved.")).toBeVisible();
  expect(changes(seen).at(-1)?.key).toEqual({ key: "keep" });
  expect(changes(seen).at(-1)?.settings).toMatchObject({ enabled: true, api: "compatible", base_url: "http://127.0.0.1:1234/v1" });
  await expect(values(page)).toHaveText(["On", "LM Studio", "None", "0 of 2,000"]);
  await expect(page.locator("#assistant-key-hint")).toHaveText(NO_KEY);
  expect(problems).toEqual([]);
});

test("another kind fills in its address and name, and a key stays with the host it was entered for", async ({ page }) => {
  const stored = ASSISTANT();
  stored.key = { host: "api.deepseek.com", set_at: THEN, unreadable: false };
  stored.changed_at = THEN;
  const w = world({ assistant: stored });
  const { seen, problems } = await open(page, w, PAGE);
  await expect(page.locator("#assistant-changed")).toContainText("Last saved");
  await choose(page, "#assistant-api", "anthropic");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://api.anthropic.com/v1");
  await expect(page.locator("#assistant-name")).toHaveValue("Anthropic");
  await choose(page, "#assistant-api", "gemini");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://generativelanguage.googleapis.com/v1beta/openai");
  await expect(page.locator("#assistant-name")).toHaveValue("Google Gemini");
  await page.locator("#assistant-model").fill("gemini-neon");
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText(
    "The stored key belongs to another host. Enter the key for this API URL, or remove the stored one.",
  );
  await expect(page.locator("#assistant-key")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  // the figures say what is saved, not what is typed
  await expect(values(page).nth(1)).toHaveText("DeepSeek");
  // what was typed stays when the kind changes again
  await choose(page, "#assistant-api", "compatible");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://");
  await page.locator("#assistant-base-url").fill("https://llm.example.org/v1");
  await page.locator("#assistant-name").fill("Example");
  await choose(page, "#assistant-api", "open_ai");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://llm.example.org/v1");
  await expect(page.locator("#assistant-name")).toHaveValue("Example");
  // removing the stored key lets the address change while the assistant is off
  await page.getByLabel("Remove the stored key").check();
  await button(page, "Save settings").click();
  await expect(page.getByText("The assistant's settings are saved.")).toBeVisible();
  expect(changes(seen).at(-1)?.key).toEqual({ key: "remove" });
  await expect(page.locator("#assistant-key-hint")).toHaveText(NO_KEY);
  await expect(page.locator("#assistant-key-remove")).toBeHidden();
  await expect(values(page)).toHaveText(["Off", "Example", "None", "0 of 2,000"]);
  expect(problems).toEqual([]);
});

test("a key that does not open on this server is said so, and asked for again before switching on", async ({ page }) => {
  const stored = ASSISTANT();
  stored.key = { host: "api.deepseek.com", set_at: THEN, unreadable: true };
  const w = world({ assistant: stored });
  const { seen, problems } = await open(page, w, PAGE);
  await expect(values(page).nth(2)).toHaveText("Does not open");
  await expect(figures(page).nth(2)).toHaveClass(/admin-figure-warn/);
  await expect(page.locator("#assistant-key-hint")).toHaveText(
    "A key for api.deepseek.com is stored, but it does not open on this server. Enter it again.",
  );
  await offer(page).check();
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("The stored key cannot be opened on this server. Enter it again or remove it.");
  await expect(page.locator("#assistant-key")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("the day's requests are counted, read again on request, and what is typed stays", async ({ page }) => {
  const stored = ASSISTANT();
  stored.settings.enabled = true;
  stored.changed_at = THEN;
  stored.usage = { offered: true, resting: false, today: 500, accounts: 37, running: 3 };
  const w = world({ assistant: stored });
  const { seen, problems } = await open(page, w, PAGE);
  await expect(values(page)).toHaveText(["On", "DeepSeek", "None", "500 of 2,000"]);
  await expect(sub(page, 3)).toHaveText("Players: 37 · Running now: 3");
  const bar = figures(page).nth(3).locator("progress");
  await expect(bar).toHaveAttribute("value", "500");
  await expect(bar).toHaveAttribute("max", "2000");
  await sound(page);
  // the provider refused: paused, and said why nothing is offered
  await page.locator("#assistant-model").fill("typed-and-kept");
  w.assistant.usage = { offered: false, resting: true, today: 501, accounts: 38, running: 0 };
  await button(page, "Refresh").click();
  await expect(values(page)).toHaveText(["Paused", "DeepSeek", "None", "501 of 2,000"]);
  await expect(sub(page, 0)).toHaveText("The provider refused or failed. It is tried again shortly, or at once after a save.");
  await expect(figures(page).first()).toHaveClass(/admin-figure-warn/);
  await expect(page.locator("#assistant-model")).toHaveValue("typed-and-kept");
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  // the day's requests are used up
  w.assistant.usage = { offered: false, resting: false, today: 2000, accounts: 90, running: 0 };
  await button(page, "Refresh").click();
  await expect(values(page)).toHaveText(["Used up", "DeepSeek", "None", "2,000 of 2,000"]);
  await expect(figures(page).nth(3)).toHaveClass(/admin-figure-warn/);
  // on, yet nothing is offered for another reason
  w.assistant.usage = { offered: false, resting: false, today: 4, accounts: 2, running: 0 };
  await button(page, "Refresh").click();
  await expect(values(page).first()).toHaveText("Not offered");
  await expect(sub(page, 0)).toHaveText("It is on, but nothing is offered. Check the key and the limits.");
  // a service that runs no assistant counts nothing
  delete w.assistant.usage;
  await button(page, "Refresh").click();
  await expect(values(page)).toHaveText(["On", "DeepSeek", "None", "–"]);
  await expect(sub(page, 3)).toHaveText("This server runs no assistant, so nothing is counted.");
  // five reads and no change
  expect(changes(seen)).toEqual([]);
  expect(problems).toEqual([]);
});
