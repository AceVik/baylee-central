import { expect, test } from "@playwright/test";

import { ASSISTANT, PASSWORD, THEN, button, changes, open, sound, world } from "./admin-central.ts";

// The assistant's page (crates/central-web/src/islands/admin/assistant/,
// docs/assistant.md §8) in a real browser against a stand-in Central
// (admin-central.ts): the settings as read, a save checked before it is
// sent, the password once more, and a key that goes in once and is never
// shown again.

test.use({ serviceWorkers: "block" });

const PAGE = "/en/account/admin/assistant";
const KEY = "fake-key-for-tests-only";

test("the settings are read into the form, and switching on without a key sends nothing", async ({ page }) => {
  const w = world();
  const { seen, problems } = await open(page, w, PAGE);
  await expect(page.locator("h1")).toHaveText("Assistant");
  await expect(page.getByText("The assistant is off: the game offers it to nobody.")).toBeVisible();
  await expect(page.getByText("Never saved: these are the defaults.")).toBeVisible();
  await expect(page.locator("#assistant-api")).toHaveValue("deep_seek");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://api.deepseek.com/v1");
  await expect(page.locator("#assistant-model")).toHaveValue("deepseek-flash");
  await expect(page.locator("#assistant-name")).toHaveValue("DeepSeek");
  await expect(page.locator("#assistant-high-tokens")).toHaveValue("8192");
  await expect(page.locator("#assistant-medium-effort")).toHaveValue("medium");
  await expect(page.locator("#assistant-key")).toHaveValue("");
  await expect(page.locator("#assistant-key")).toHaveAttribute("type", "password");
  await expect(page.locator("#assistant-key")).toHaveAttribute("autocomplete", "off");
  await expect(page.locator("#assistant-key-hint")).toHaveText("No key is stored. A key is sealed when it is saved and never shown again.");
  // nothing to remove yet
  await expect(page.locator("#assistant-key-remove")).toBeHidden();
  await sound(page);

  await page.getByLabel("Offer the assistant in the game").check();
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("The assistant needs a key for this API URL.");
  await expect(page.locator("#assistant-key")).toBeFocused();
  // a number out of its range is named at its field
  await page.locator("#assistant-key").fill(KEY);
  await page.locator("#assistant-low-secs").fill("500");
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("This number is outside its range.");
  await expect(page.locator("#assistant-low-secs")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  expect(problems).toEqual([]);
});

test("a key is saved with the password once more, and only its host comes back", async ({ page }) => {
  const w = world({ stale: true });
  const { seen, problems } = await open(page, w, PAGE);
  await page.getByLabel("Offer the assistant in the game").check();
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
  await expect(page.getByText("The assistant is on.")).toBeVisible();
  await expect(page.locator("#assistant-key-hint")).toContainText("A key for api.deepseek.com has been stored since");
  await expect(page.locator("#assistant-key")).toHaveValue("");
  await expect(page.locator("#assistant-key-remove")).toBeVisible();
  await expect(page.locator("#assistant-low-offered")).not.toBeChecked();
  // the key went in once, and no answer carried it back
  const sent = JSON.stringify(seen);
  expect(sent.split(KEY)).toHaveLength(2);
  expect(sent).not.toContain(PASSWORD);
  expect(problems).toEqual([]);
});

test("another kind fills in its address and name, and a key stays with the host it was entered for", async ({ page }) => {
  const stored = ASSISTANT();
  stored.key = { host: "api.deepseek.com", set_at: THEN, unreadable: false };
  stored.changed_at = THEN;
  const w = world({ assistant: stored });
  const { seen, problems } = await open(page, w, PAGE);
  await page.locator("#assistant-api").selectOption("gemini");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://generativelanguage.googleapis.com/v1beta/openai");
  await expect(page.locator("#assistant-name")).toHaveValue("Google Gemini");
  await page.locator("#assistant-model").fill("gemini-neon");
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText(
    "The stored key belongs to another host. Enter the key for this API URL, or remove the stored one.",
  );
  await expect(page.locator("#assistant-key")).toBeFocused();
  expect(changes(seen)).toEqual([]);
  // what was typed stays when the kind changes again
  await page.locator("#assistant-api").selectOption("compatible");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://");
  await page.locator("#assistant-base-url").fill("https://llm.example.org/v1");
  await page.locator("#assistant-name").fill("Example");
  await page.locator("#assistant-api").selectOption("open_ai");
  await expect(page.locator("#assistant-base-url")).toHaveValue("https://llm.example.org/v1");
  await expect(page.locator("#assistant-name")).toHaveValue("Example");
  // removing the stored key lets the address change while the assistant is off
  await page.getByLabel("Remove the stored key").check();
  await button(page, "Save settings").click();
  await expect(page.getByText("The assistant's settings are saved.")).toBeVisible();
  expect(changes(seen).at(-1)?.key).toEqual({ key: "remove" });
  await expect(page.locator("#assistant-key-hint")).toHaveText("No key is stored. A key is sealed when it is saved and never shown again.");
  await expect(page.locator("#assistant-key-remove")).toBeHidden();
  expect(problems).toEqual([]);
});

test("a key that does not open on this server is said so, and asked for again before switching on", async ({ page }) => {
  const stored = ASSISTANT();
  stored.key = { host: "api.deepseek.com", set_at: THEN, unreadable: true };
  const w = world({ assistant: stored });
  const { seen, problems } = await open(page, w, PAGE);
  await expect(page.locator("#assistant-key-hint")).toHaveText(
    "A key for api.deepseek.com is stored, but it does not open on this server. Enter it again.",
  );
  await page.getByLabel("Offer the assistant in the game").check();
  await button(page, "Save settings").click();
  await expect(page.locator("#assistant-wrong")).toHaveText("The assistant needs a key for this API URL.");
  expect(changes(seen)).toEqual([]);
  await sound(page);
  expect(problems).toEqual([]);
});
