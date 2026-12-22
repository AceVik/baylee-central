import path from "node:path";

import { expect, test, type Page } from "@playwright/test";

import { type Assistant, type Desk, type Setup, deckOf, desk, main, setupOf, versionOf } from "./admin-ai-central.ts";
import { ID, OWN, THEN, button, changesAi, hex, open, sound, world } from "./admin-central.ts";

// One AI player's page and the list at a glance
// (crates/central-web/src/islands/admin/ai/, docs/ai-players.md §11, §12)
// against a stand-in Central (admin-ai-central.ts). All of it is synthetic.

test.use({ serviceWorkers: "block" });

const LIST = "/en/account/admin/ai";
const pageOf = (account: number[]) => `${LIST}/${hex(account)}`;

const player = (account: number[], name: string, kind: "house" | "model" | "net", profile: string, more: Record<string, unknown> = {}) => ({
  account,
  display_name: name,
  tag: 0x1a2b,
  settings: { kind, profile, label: `${name} · KI`, max_games: 2, daily_games: 40, display_name: name },
  enabled: true,
  live_matches: 0,
  games_today: 7,
  offers: ["highlander"],
  last_sign_in: THEN,
  set_at: THEN,
  ...more,
});

const gold = { league: "gold", division: 2, champion_place: null };
const burn = [main(4, "Lightning Bolt"), main(20, "Mountain"), main(36, "Shock")];
const HOUSE = ID.ada;
const MODEL = ID.erika;
const OFF = ID.jonas;

const model = (more: Partial<Setup> = {}): Setup =>
  setupOf(MODEL, {
    decks: [
      deckOf(1, "highlander", "Rote Glut", [
        versionOf(2, [main(4, "Lightning Bolt"), main(20, "Mountain"), main(35, "Shock"), main(1, "Fireblast")], {
          by_model: true, note: "One Fireblast ends games that Shock leaves open.", moved: 1,
        }),
        versionOf(1, burn, { by: OWN }),
      ]),
      deckOf(2, "highlander", "Inselwache", [versionOf(1, [main(60, "Island")], { by: OWN, check: "waiting" })]),
      deckOf(3, "commander", "Wurzelwerk", [versionOf(1, [main(100, "Forest")], { by: OWN, check: { refused: ["The deck has no commander."] } })]),
    ],
    ratings: [
      { format: "highlander", elo: 1662, rank: gold, games: 48, wins: 26, losses: 21, draws: 1, by_hand: { elo: 1600, at: THEN } },
    ],
    by_hand: [{ format: "highlander", before: 1200, after: 1600, games: 12, reason: "Starts beside its sibling.", by: OWN, at: THEN }],
    prompts: [{ version: 1, text: "Play red.\nNo counterspells.", by: OWN, at: THEN }],
    changes: { cards_per_day: 4, colours: "R", sets: ["dmu"], forbidden: ["Sol Ring"] },
    moved_today: 1, runner: "behind", read_at: THEN, ...more,
  });

const ready = () => [
  { source: "house" as const, key: "azure-tempo", format: "highlander", name: "Azure Tempo", cards: [main(60, "Island")] },
  { source: "template" as const, key: "stone-march", format: "highlander", name: "Stone March", cards: [main(60, "Plains")] },
  { source: "template" as const, key: "deep-roots", format: "highlander", name: "Deep Roots", cards: [main(60, "Forest")] },
];

const all = (more: Partial<Desk> = {}, off: Record<string, unknown> = {}) =>
  world({
    aiPlayers: [
      player(HOUSE, "Inselfreund", "house", "house:expert"),
      player(MODEL, "Funkenflug", "model", "model:ember"),
      player(OFF, "Steinherz", "net", "net:r1-2", { enabled: false, offers: [], ...off }),
    ],
    ai: desk({
      setups: [
        setupOf(HOUSE, { runner: "current", read_at: THEN, ratings: [{ format: "standard", elo: 1540, rank: { ...gold, league: "silver" }, games: 30, wins: 15, losses: 15, draws: 0, by_hand: null }] }),
        model(),
        setupOf(OFF, { decks: [deckOf(4, "standard", "Granit", [versionOf(1, [main(60, "Plains")], { check: { refused: ["«Plains» is not legal here."] } })])], runner: "current", read_at: THEN }),
      ],
      templates: ready(),
      ...more,
    }),
  });

const deck = (page: Page, name: string) => page.locator(".ai-deck").filter({ has: page.getByRole("heading", { name, exact: true }) });
const done = (page: Page) => page.locator("#admin-done");

test("the list says of each AI player how it stands, its Elo, its games of today and its decks", async ({ page }) => {
  const { problems } = await open(page, all(), LIST);
  const cards = page.locator("#ai-players > li");
  await expect(cards).toHaveCount(3);
  await expect(cards.nth(0).locator(".pill").last()).toHaveText("On");
  await expect(cards.nth(0)).toContainText("On its runner's machine");
  await expect(cards.nth(1)).toContainText("7 of 40");
  await expect(cards.nth(1)).toContainText("in the draw: 1 · being checked: 1 · refused: 1");
  await expect(cards.nth(1).locator(".ai-rate-elo")).toHaveText(["–", "1,662", "–"]);
  await expect(cards.nth(1).getByRole("img", { name: "Set by hand" })).toBeVisible();
  // off, and why it cannot be switched on
  await expect(cards.nth(2).locator(".pill").last()).toHaveText("Off");
  await expect(cards.nth(2).locator(".ai-why")).toHaveText(/None of its decks may be played/);
  await sound(page);
  // to its own page, and back to the list, which the navigation marks
  await cards.nth(1).getByRole("link", { name: "Funkenflug" }).click();
  await expect(page).toHaveURL(new RegExp(`${pageOf(MODEL)}$`));
  await expect(page.locator("#ai-one-title")).toContainText("Funkenflug");
  await page.getByRole("link", { name: "All AI players" }).click();
  await expect(page.locator("#ai-players > li")).toHaveCount(3);
  expect(problems).toEqual([]);
});

test("a deck rests or joins the draw, and one that did not pass is said with its reasons", async ({ page }) => {
  const { seen, problems } = await open(page, all(), pageOf(MODEL));
  await expect(page.locator(".ai-format").first().locator("> .meta")).toHaveText("One deck in the draw: it plays this one in every match.");
  await expect(deck(page, "Inselwache").locator(".pill")).toHaveText("Being checked");
  await expect(deck(page, "Wurzelwerk").locator(".ai-problems")).toHaveText("The deck has no commander.");
  const draw = deck(page, "Rote Glut").getByRole("switch", { name: "In the draw" });
  await expect(draw).toBeChecked();
  await draw.click();
  await expect(done(page)).toHaveText(/out of the draw/);
  await expect(draw).not.toBeChecked();
  await expect(page.locator(".admin-gw .notice")).toHaveText(/still being checked/);
  expect(changesAi(seen)).toEqual([{ action: "set_deck_in_draw", deck: expect.any(Array), in_draw: false }]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("several ready-made decks are found, looked at and added at once; a pasted list says how it reads", async ({ page }) => {
  const { seen, problems } = await open(page, all(), pageOf(MODEL));
  await page.locator("#ai-add").click();
  const form = page.getByRole("form", { name: "Add decks" });
  await button(form, "Highlander").click();
  await expect(form.getByRole("checkbox")).toHaveCount(3);
  await form.getByLabel("Azure Tempo", { exact: true }).check();
  await form.getByRole("textbox", { name: "Search decks" }).fill("stone");
  // what is picked stays in sight beside what is found
  await expect(form.getByRole("checkbox")).toHaveCount(2);
  await button(form, "Look at the cards of Stone March").click();
  await expect(form.locator(".ai-cards li")).toHaveText("60 Plains");
  await form.getByLabel("Stone March", { exact: true }).check();
  await sound(page);
  await button(form, "Add 2 decks").click();
  await expect(done(page)).toHaveText(/The decks are added/);
  expect(changesAi(seen).map((r) => [r?.action, (r?.deck as { source: unknown } | undefined)?.source])).toEqual([
    ["add_deck", { from: "template", source: "house", key: "azure-tempo" }],
    ["add_deck", { from: "template", source: "template", key: "stone-march" }],
  ]);
  await expect(deck(page, "Azure Tempo").locator(".pill")).toHaveText("Being checked");
  // a pasted list
  const from = seen.length;
  await page.locator("#ai-add").click();
  await button(form, "A pasted list").click();
  await form.getByRole("textbox", { name: "Name of the deck" }).fill("Nebelpfad");
  const list = form.getByRole("textbox", { name: "Deck list" });
  await list.fill("60 Island\n0 Swamp");
  await expect(form.locator(".ai-said")).toHaveText("Line 2 cannot be read as a card with its count.");
  await button(form, "Add the deck").click();
  await expect(list).toBeFocused();
  expect(changesAi(seen, from)).toEqual([]);
  await list.fill("60 Island\n\nSideboard\n15 Swamp");
  await expect(form.locator(".ai-said")).toHaveText("Reads as: main deck 60, sideboard 15.");
  await button(form, "Add the deck").click();
  await expect(deck(page, "Nebelpfad")).toHaveCount(1);
  expect(changesAi(seen, from)).toEqual([
    {
      action: "add_deck", account: MODEL,
      deck: {
        format: "highlander", name: "Nebelpfad",
        source: { from: "list", cards: [main(60, "Island"), { count: 15, name: "Swamp", section: "side" }] },
      },
    },
  ]);
  expect(problems).toEqual([]);
});

test("a version the model made shows what it moved and why, and is taken back", async ({ page }) => {
  const { seen, problems } = await open(page, all(), pageOf(MODEL));
  const one = deck(page, "Rote Glut");
  await expect(one).toContainText("last changed by the model itself");
  await button(one, "Cards and versions").click();
  const versions = one.locator(".ai-version");
  await expect(versions).toHaveCount(2);
  await expect(versions.nth(0).locator(".ai-moves li")).toHaveText(["−1 Shock", "+1 Fireblast"]);
  await expect(versions.nth(0).locator(".ai-note")).toHaveText("One Fireblast ends games that Shock leaves open.");
  await sound(page);
  await button(versions.nth(1), "Bring back").click();
  await expect(done(page)).toHaveText(/earlier version is back/);
  await expect(versions).toHaveCount(3);
  await expect(one.locator("> .ai-deck-head .pill")).toHaveText("Being checked");
  expect(changesAi(seen)).toEqual([{ action: "restore_deck", deck: expect.any(Array), base: 2, version: 1 }]);
  expect(problems).toEqual([]);
});

test("an Elo is set by hand only while the AI is off, with a reason, and stands in the history", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  await expect(page.locator("#ai-rating-elo")).toBeHidden();
  await expect(page.getByText("The Elo is set by hand only while the AI player is switched off.")).toBeVisible();
  await button(page, "Switch off").click();
  await button(page.locator(".admin-confirm"), "Switch off").click();
  await expect(done(page)).toHaveText("The AI player is switched off.");
  const form = page.getByRole("form", { name: "Set the Elo by hand" });
  await button(form, "Highlander").click();
  await form.getByRole("combobox", { name: "New Elo" }).fill("1800");
  await expect(page.locator("#ai-rating-place")).toHaveText("Platinum II, place 12 of 84");
  await button(form, "Set the Elo").click();
  await expect(form.getByRole("alert")).toHaveText(/Give a reason/);
  await expect(page.locator("#ai-rating-reason")).toBeFocused();
  await page.locator("#ai-rating-reason").fill("Plays above its league.");
  await sound(page);
  await button(form, "Set the Elo").click();
  const question = page.locator(".admin-confirm");
  await expect(question).toContainText("Set the Elo in Highlander to 1,800?");
  await expect(question).toContainText("so does what people won or lost against it");
  await button(question, "Set the Elo").click();
  await expect(done(page)).toHaveText("The Elo is set.");
  await expect(page.locator(".admin-table tbody tr").first()).toContainText("1,662 → 1,800");
  await expect(page.locator(".admin-table tbody tr").first()).toContainText("Plays above its league.");
  expect(changesAi(seen)).toEqual([{ action: "set_rating", account: MODEL, format: "highlander", elo: 1800, reason: "Plays above its league." }]);
  expect(problems).toEqual([]);
});

test("a language model has a prompt and rules for its own changes, and nobody's change is overwritten", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const text = page.locator("#ai-prompt-text");
  await expect(text).toHaveValue("Play red.\nNo counterspells.");
  await text.fill("Play red, and explain nothing.");
  await expect(page.locator("#ai-prompt-length")).toHaveText("30 of 4,000 characters");
  // another administrator was faster: what was typed stays typed
  w.ai.setups[1].prompts.unshift({ version: 2, text: "Play blue.", by: ID.ada, at: THEN });
  await button(page, "Save the prompt").click();
  await expect(page.locator("#ai-wrong-prompt")).toHaveText(/someone changed this meanwhile/);
  await expect(text).toHaveValue("Play red, and explain nothing.");
  await button(page, "Save the prompt").click();
  await expect(done(page)).toHaveText(/The prompt is saved/);
  const rules = page.locator("section").filter({ has: page.locator("#ai-changes-title") });
  await expect(rules).toContainText("Changed today: 1 of 4 cards.");
  await expect(button(rules, "Red")).toHaveAttribute("aria-pressed", "true");
  await button(rules, "Blue").click();
  await rules.getByRole("combobox", { name: "Cards a day" }).fill("6");
  await sound(page);
  await button(rules, "Save the rules").click();
  await expect(done(page)).toHaveText("The rules are saved.");
  expect(changesAi(seen)).toEqual([
    { action: "set_guidance", account: MODEL, base: 1, text: "Play red, and explain nothing." },
    { action: "set_guidance", account: MODEL, base: 2, text: "Play red, and explain nothing." },
    { action: "set_deck_changes", account: MODEL, rules: { cards_per_day: 6, colours: "UR", sets: ["dmu"], forbidden: ["Sol Ring"] } },
  ]);
  expect(problems).toEqual([]);
});

test("the mind stays, and the way to another one copies everything else", async ({ page }) => {
  const { seen, problems } = await open(page, all(), pageOf(MODEL));
  const mind = page.locator("section").filter({ has: page.locator("#ai-mind-title") });
  await expect(mind).toContainText("Language model · model:ember");
  await expect(mind).toContainText("It stays for good");
  await button(mind, "Copy as new AI").click();
  await expect(mind.locator("#ai-copy-title")).toBeFocused();
  await expect(mind.locator("#ai-copy-along")).toContainText("decks of Funkenflug#1a2b along (3)");
  // for a mind that is no language model the prompt stays behind
  await expect(mind.locator("#ai-copy-along")).toContainText("The prompt and the rules");
  await mind.getByRole("combobox", { name: "Kind" }).press("h");
  await expect(mind.locator("#ai-copy-along")).not.toContainText("The prompt and the rules");
  await mind.locator("#ai-new-name").fill("Zweitfunke");
  await sound(page);
  await mind.locator("#ai-submit-new").click();
  await expect(done(page)).toHaveText(/created and switched off/);
  await expect(mind.getByRole("link", { name: "Open the new AI player" })).toBeVisible();
  const [sent] = changesAi(seen) as { action: string; plan: { decks: { source: { from: string } }[]; guidance: unknown; changes: unknown } }[];
  expect(sent.action).toBe("create");
  expect(sent.plan.decks.map((one) => one.source.from)).toEqual(["copy", "copy", "copy"]);
  expect([sent.plan.guidance, sent.plan.changes]).toEqual([null, null]);
  expect(problems).toEqual([]);
});

test("an AI without a playable deck stays off, and a house AI has no prompt", async ({ page }) => {
  const { problems } = await open(page, all(), pageOf(OFF));
  await expect(page.locator(".admin-gw .notice")).toHaveText(/None of its decks may be played, so it stays off/);
  await expect(button(page, "Switch on")).toBeDisabled();
  await expect(page.locator("#ai-prompt-text")).toHaveCount(0);
  await expect(page.locator("#ai-changes-on")).toHaveCount(0);
  // an id that is none of Central's
  await page.goto(pageOf(ID.neu));
  await expect(page.getByRole("alert").filter({ hasText: "does not exist any more" })).toBeVisible();
  expect(problems).toEqual([]);
});

/** An assistant that answers with three drafts. */
const drafting = (): Assistant => ({
  provider: "DeepSeek", left: 12, polls: 0,
  next: {
    said: "Funkenflug stands above its league, so I drafted a rest and a new Elo. Its matches must end before the Elo is set.",
    drafts: [
      { draft: "switch", account: MODEL, enabled: false },
      { draft: "rating", account: MODEL, format: "highlander", elo: 1800, reason: "Wins two of three." },
      { draft: "guidance", account: MODEL, base: 1, text: "Play red.\nNever counter a commander." },
    ],
  },
});

test("the assistant drafts, and nothing changes until a draft is confirmed", async ({ page }) => {
  const assistant = drafting();
  const w = all({ assistant });
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const card = page.locator("section").filter({ has: page.locator("#ai-drafts-title") });
  await expect(card.locator("#ai-drafts-goes")).toHaveText(/goes to DeepSeek.*left today: 12/);
  await card.getByRole("textbox", { name: "What do you want?" }).fill("Put Funkenflug into Platinum and forbid it to counter commanders.");
  await button(card, "Ask").click();
  await expect(card.locator("#ai-drafts-working")).toBeVisible();
  const drafts = card.locator(".ai-draft");
  await expect(drafts).toHaveCount(3);
  await expect(card.locator(".ai-said")).toContainText("drafted a rest and a new Elo");
  await expect(card.locator("#ai-drafts-goes")).toHaveText(/left today: 11/);
  await expect(drafts.nth(0).getByRole("heading")).toHaveText("Switch Funkenflug#1a2b off");
  await expect(drafts.nth(1)).toContainText("1,662 → 1,800");
  await expect(drafts.nth(2).locator(".ai-note")).toHaveText("Play red.\nNever counter a commander.");
  await sound(page);
  // asked and answered, nothing is changed
  expect(changesAi(seen)).toEqual([]);
  expect(seen.filter((body) => body.request?.action === "set_ai_enabled")).toEqual([]);
  // one is thrown away, one that cannot be made yet says why, one is made
  await button(drafts.nth(1), "Confirm").click();
  await expect(drafts.nth(1).getByRole("alert")).toHaveText(/still switched on or in a match/);
  await button(drafts.nth(0), "Discard").click();
  await expect(drafts).toHaveCount(2);
  await button(drafts.nth(1), "Confirm").click();
  await expect(done(page)).toHaveText("The change is made.");
  await expect(drafts).toHaveCount(1);
  // the prompt's own field shows the text in force, so an older one is not saved over it
  await expect(page.locator("#ai-prompt-text")).toHaveValue("Play red.\nNever counter a commander.");
  expect(changesAi(seen).at(-1)).toEqual({ action: "set_guidance", account: MODEL, base: 1, text: "Play red.\nNever counter a commander." });
  // no usable answer: what was typed stays, and why is said
  assistant.next = { cause: "unreadable" };
  await button(card, "Ask").click();
  await expect(card.getByRole("alert").filter({ hasText: "no usable answer" })).toBeVisible();
  await expect(card.getByRole("textbox")).toHaveValue(/Put Funkenflug into Platinum/);
  await expect(drafts).toHaveCount(0);
  expect(problems).toEqual([]);
});

test("without an assistant its card does not stand on the page", async ({ page }) => {
  const { problems } = await open(page, all(), LIST);
  await expect(page.locator("#ai-players > li")).toHaveCount(3);
  await expect(page.locator("#ai-drafts-title")).toHaveCount(0);
  expect(problems).toEqual([]);
});

// ---- Screens for a person to look at (ADMIN_SHOTS=<folder>) ----------------

const SHOTS = process.env["ADMIN_SHOTS"];

for (const [name, width, height] of [["1920", 1920, 1080], ["1280", 1280, 720], ["phone", 412, 915]] as const) {
  test(`the AI pages at ${name}`, async ({ page }) => {
    test.skip(!SHOTS, "only when ADMIN_SHOTS names a folder");
    await page.setViewportSize({ width, height });
    const shot = (what: string, fullPage = true) => page.screenshot({ path: path.join(SHOTS ?? "", `${what}-${name}.png`), fullPage });
    await open(page, all({ assistant: drafting() }), LIST);
    await expect(page.locator("#ai-players > li")).toHaveCount(3);
    await shot("list");
    await page.goto(pageOf(MODEL));
    await expect(page.locator("#ai-one-title")).toContainText("Funkenflug");
    await page.getByRole("textbox", { name: "What do you want?" }).fill("Put Funkenflug into Platinum and forbid it to counter commanders.");
    await page.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(page.locator(".ai-draft")).toHaveCount(3);
    await deck(page, "Rote Glut").getByRole("button", { name: "Cards and versions" }).click();
    await expect(page.locator(".ai-version").first()).toBeVisible();
    await page.evaluate(() => window.scrollTo(0, 0));
    await shot("player");
    await page.locator("#ai-add").click();
    await button(page.getByRole("form", { name: "Add decks" }), "Highlander").click();
    await page.getByLabel("Azure Tempo", { exact: true }).check();
    await page.locator("#ai-add-title").scrollIntoViewIfNeeded();
    await shot("add", false);
    await page.goto(pageOf(OFF));
    await expect(page.locator("#ai-one-title")).toContainText("Steinherz");
    await shot("off");
  });
}
