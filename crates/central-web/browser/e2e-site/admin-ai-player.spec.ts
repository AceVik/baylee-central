import path from "node:path";

import { expect, test, type Page } from "@playwright/test";

import { type Assistant, type Desk, type Setup, deckOf, desk, main, setupOf, versionOf } from "./admin-ai-central.ts";
import { ID, OWN, THEN, button, changesAi, hex, open, sound, world } from "./admin-central.ts";

// One AI player's page and the list at a glance
// (crates/central-web/src/islands/admin/ai/, docs/play/ai-setup.md §11, §12)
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
    by_hand: [
      { format: "highlander", before: 1200, after: 1600, games: 12, at_start: false, by: OWN, at: THEN },
      { format: "standard", before: null, after: 1500, games: 0, at_start: true, by: null, at: THEN },
    ],
    prompts: [{ version: 1, text: "Play red.\nNo counterspells.", by: OWN, at: THEN }],
    changes: { after_loss: 1, after_drop: 3, colours: "R", sets: ["dmu"], forbidden: ["Sol Ring"] },
    runner: "behind", read_at: THEN, ...more,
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
      player(OFF, "Steinherz", "net", "net:sample", { enabled: false, offers: [], ...off }),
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

test("an Elo is set by hand only while the AI is off, and stands in the history", async ({ page }) => {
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
  await sound(page);
  await button(form, "Set the Elo").click();
  const question = page.locator(".admin-confirm");
  await expect(question).toContainText("Set the Elo in Highlander to 1,800?");
  await expect(question).toContainText("so does what people won or lost against it");
  await button(question, "Set the Elo").click();
  await expect(done(page)).toHaveText("The Elo is set.");
  const rows = page.locator(".admin-table tbody tr");
  await expect(rows.first()).toContainText("1,662 → 1,800");
  await expect(rows.first()).toContainText("you");
  // what the AI was made with is marked, and one whose administrator is not named any more says so
  await expect(rows.last()).toContainText("– → 1,500 Starting Elo");
  await expect(rows.last()).toContainText("an administrator");
  expect(changesAi(seen)).toEqual([{ action: "set_rating", account: MODEL, format: "highlander", elo: 1800 }]);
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
  // and stands beside what holds now, before anything is written over
  await expect(page.locator("form").filter({ has: text })).toContainText("A match under way keeps the prompt it began with.");
  await button(page, "Save the prompt").click();
  await expect(page.locator("#ai-wrong-prompt")).toHaveText(/someone changed this meanwhile/);
  await expect(text).toHaveValue("Play red, and explain nothing.");
  const newer = page.getByRole("group", { name: "Someone changed this meanwhile" });
  await expect(newer).toContainText("Version 2");
  await expect(newer.locator(".ai-note")).toHaveText("Play blue.");
  await expect(button(page, "Save the prompt")).toBeHidden();
  await sound(page);
  await button(newer, "Keep what I typed").click();
  await expect(text).toHaveValue("Play red, and explain nothing.");
  await expect(text).toBeFocused();
  await button(page, "Save the prompt").click();
  await expect(done(page)).toHaveText(/The prompt is saved/);
  const rules = page.locator("section").filter({ has: page.locator("#ai-changes-title") });
  await expect(button(rules, "Red")).toHaveAttribute("aria-pressed", "true");
  await button(rules, "Blue").click();
  await rules.locator("#ai-changes-drop").fill("2");
  await sound(page);
  await button(rules, "Save the rules").click();
  await expect(done(page)).toHaveText("The rules are saved.");
  expect(changesAi(seen)).toEqual([
    { action: "set_guidance", account: MODEL, base: 1, text: "Play red, and explain nothing." },
    { action: "set_guidance", account: MODEL, base: 2, text: "Play red, and explain nothing." },
    { action: "set_deck_changes", account: MODEL, rules: { after_loss: 1, after_drop: 2, colours: "UR", sets: ["dmu"], forbidden: ["Sol Ring"] } },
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
  await expect(page.locator(".admin-gw .notice")).toHaveText(/^None of its decks may be played\. Put a deck/);
  await expect(button(page, "Switch on")).toBeDisabled();
  await expect(page.locator("#ai-prompt-text")).toHaveCount(0);
  await expect(page.locator("#ai-changes-on")).toHaveCount(0);
  // an id that is none of Central's
  await page.goto(pageOf(ID.neu));
  await expect(page.getByRole("alert").filter({ hasText: "does not exist any more" })).toBeVisible();
  expect(problems).toEqual([]);
});

test("what is typed for a deck outlives every other change, and another's version is taken or written over", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const one = deck(page, "Rote Glut");
  await button(one, "Cards and versions").click();
  const list = page.locator("#ai-deck-list");
  await expect(list).toHaveValue(/^Deck\n4 Lightning Bolt/);
  await expect(one).toContainText("A match under way keeps the deck it began with. A changed list leaves the draw");
  const mine = "4 Lightning Bolt\n21 Mountain\n35 Shock";
  await list.fill(mine);
  // another deck's switch reads the page again: the text stays
  await deck(page, "Inselwache").getByRole("switch", { name: "In the draw" }).click();
  await expect(done(page)).toHaveText(/out of the draw/);
  await expect(list).toHaveValue(mine);
  // closed, it waits at its deck; opened again, it is still there
  await button(one, "Close").click();
  await expect(one).toContainText("Unsaved changes");
  await button(one, "Cards and versions").click();
  await expect(list).toHaveValue(mine);
  // the model was faster: nothing is changed, and its version stands beside the text
  const held = w.ai.setups[1].decks[0];
  held.versions.unshift(versionOf(3, [main(4, "Lightning Bolt"), main(56, "Mountain")], { by_model: true, note: "<b>Fewer</b> spells, [more](https://example.test) land." }));
  await button(one, "Save the deck").click();
  await expect(one.getByRole("alert").filter({ hasText: "Nothing was changed" })).toBeVisible();
  await expect(list).toHaveValue(mine);
  const newer = one.getByRole("group", { name: "Someone changed this meanwhile" });
  await expect(newer).toContainText("Version 3");
  await expect(newer).toContainText("the model itself");
  await expect(newer.locator(".ai-moves li")).toHaveText(["−35 Shock", "−1 Fireblast", "+36 Mountain"]);
  await sound(page);
  await button(newer, "Keep what I typed").click();
  await button(one, "Save the deck").click();
  await expect(done(page)).toHaveText(/The deck is saved/);
  await expect(one.locator(".ai-version")).toHaveCount(4);
  await expect(newer).toHaveCount(0);
  // once more, and this time the other's version is taken
  await list.fill("60 Shock");
  held.versions.unshift(versionOf(5, [main(60, "Island")], { by: ID.ada }));
  await button(page, "Refresh").click();
  await expect(list).toHaveValue("60 Shock");
  await button(newer, "Take this version").click();
  await expect(list).toHaveValue("Deck\n60 Island\n");
  await expect(newer).toHaveCount(0);
  expect(changesAi(seen).filter((r) => r?.action === "change_deck").map((r) => r?.base)).toEqual([2, 3]);
  expect(problems).toEqual([]);
});

test("a deck another took away leaves what was typed as a new list", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  await button(deck(page, "Rote Glut"), "Cards and versions").click();
  await page.locator("#ai-deck-list").fill("60 Mountain");
  w.ai.setups[1].decks.shift();
  await button(page, "Refresh").click();
  const form = page.getByRole("form", { name: "Add decks" });
  await expect(form.getByRole("alert")).toHaveText(/This deck was removed meanwhile/);
  await expect(form.getByRole("textbox", { name: "Deck list" })).toHaveValue("60 Mountain");
  await expect(form.getByRole("textbox", { name: "Name of the deck" })).toHaveValue("Rote Glut");
  await button(form, "Add the deck").click();
  await expect(deck(page, "Rote Glut")).toHaveCount(1);
  expect(changesAi(seen).map((r) => r?.action)).toEqual(["add_deck"]);
  expect(problems).toEqual([]);
});

test("rules and limits that another changed are not written over unseen", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const rules = page.locator("section").filter({ has: page.locator("#ai-changes-title") });
  const cards = rules.locator("#ai-changes-drop");
  await expect(cards).toHaveValue("3");
  await cards.fill("1");
  w.ai.setups[1].changes = { after_loss: 1, after_drop: 2, colours: "R", sets: [], forbidden: [] };
  await button(rules, "Save the rules").click();
  await expect(page.locator("#ai-wrong-changes")).toHaveText(/someone changed this meanwhile/);
  const newer = page.getByRole("group", { name: "Someone changed this meanwhile" });
  await expect(newer.locator("dd").nth(1)).toHaveText("2");
  await expect(cards).toHaveValue("1");
  await button(newer, "Take this version").click();
  await expect(cards).toHaveValue("2");
  const limits = page.locator("section").filter({ has: page.locator("#ai-edit-title") });
  await expect(limits.locator("#ai-edit-label")).toHaveValue("Funkenflug · KI");
  await limits.locator("#ai-edit-label").fill("Funke · KI");
  (w.aiPlayers[1] as { settings: { max_games: number } }).settings.max_games = 5;
  await button(limits, "Save changes").click();
  await expect(page.locator("#ai-wrong-edit")).toHaveText(/someone changed this meanwhile/);
  await expect(newer).toContainText("2 → 5");
  await button(newer, "Keep what I typed").click();
  await expect(newer).toHaveCount(0);
  await expect(limits.locator("#ai-edit-label")).toHaveValue("Funke · KI");
  expect(changesAi(seen)).toEqual([]);
  expect(problems).toEqual([]);
});

test("a deck and an AI player are removed after their question, which says what follows", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  await button(deck(page, "Inselwache"), "Remove").click();
  const question = page.locator(".admin-confirm");
  await expect(question).toContainText("Remove the deck “Inselwache”?");
  await expect(question).toContainText("one under way is played to its end with it");
  await button(question, "Back").click();
  expect(changesAi(seen)).toEqual([]);
  await button(deck(page, "Inselwache"), "Remove").click();
  await button(question, "Remove").click();
  await expect(done(page)).toHaveText("The deck is removed.");
  await expect(deck(page, "Inselwache")).toHaveCount(0);
  expect(changesAi(seen).map((r) => r?.action)).toEqual(["remove_deck"]);
  await page.locator("#ai-remove").click();
  await expect(question).toContainText("Funkenflug");
  await button(question, "Remove").click();
  await expect(page.getByRole("alert").filter({ hasText: "does not exist any more" })).toBeVisible();
  expect(seen.filter((body) => body.request?.action === "remove_ai_player")).toHaveLength(1);
  // nothing typed is left to ask about: the list is a press away
  await page.getByRole("link", { name: "All AI players" }).click();
  await expect(page.locator("#ai-players > li")).toHaveCount(2);
  expect(problems).toEqual([]);
});

test("an answer that was lost is told as such, and the page shows what became of the change", async ({ page }) => {
  const w = all();
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const text = page.locator("#ai-prompt-text");
  await text.fill("Play red, and explain nothing.");
  w.next = "lost";
  await button(page, "Save the prompt").click();
  await expect(page.locator("#admin-note")).toHaveText(/answer/);
  // it was made: the page read it, and it is no other's version
  await expect(page.getByRole("group", { name: "Someone changed this meanwhile" })).toHaveCount(0);
  await expect(text).toHaveValue("Play red, and explain nothing.");
  await expect(page.locator("section").filter({ has: text }).locator(".ai-version")).toHaveCount(2);
  expect(changesAi(seen)).toHaveLength(1);
  expect(problems).toEqual([]);
});

test("a name, a note and an answer with markup are text and nothing else", async ({ page }) => {
  const w = all({ assistant: { ...drafting(), next: { said: "<img src=x onerror=alert(1)> <b>bold</b>", drafts: [{ draft: "guidance", account: MODEL, base: 1, text: "<script>alert(1)</script>" }] } } });
  const held = w.ai.setups[1].decks[0];
  held.name = "<i>Glut</i> & “Rauch”";
  held.versions[0].note = "<b>Fireblast</b> [here](https://example.test) <script>alert(1)</script>";
  const { problems } = await open(page, w, pageOf(MODEL));
  const one = deck(page, "<i>Glut</i> & “Rauch”");
  await button(one, "Cards and versions").click();
  await expect(one.locator(".ai-note")).toHaveText("<b>Fireblast</b> [here](https://example.test) <script>alert(1)</script>");
  await page.getByRole("textbox", { name: "What do you want?" }).fill("Say something.");
  await page.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(page.locator("#ai-drafts-answer > .ai-said")).toHaveText("<img src=x onerror=alert(1)> <b>bold</b>");
  await expect(page.locator(".ai-draft .ai-note")).toHaveText("<script>alert(1)</script>");
  await expect(page.locator(".ai-stack :is(i, b, img, script)")).toHaveCount(0);
  await expect(page.locator(".ai-note a, .ai-said a")).toHaveCount(0);
  expect(problems).toEqual([]);
});

test("the browser asks before a page with something typed goes", async ({ page }) => {
  await open(page, all(), pageOf(MODEL));
  const text = page.locator("#ai-prompt-text");
  const back = page.getByRole("link", { name: "All AI players" });
  const leave = async (stay: boolean) => {
    const asked = page.waitForEvent("dialog", { timeout: 10_000 });
    const gone = back.click();
    const dialog = await asked;
    expect(dialog.type()).toBe("beforeunload");
    await (stay ? dialog.dismiss() : dialog.accept());
    await gone;
  };
  await text.fill("Play green.");
  await leave(true);
  await expect(text).toHaveValue("Play green.");
  await leave(false);
  await expect(page.locator("#ai-players > li")).toHaveCount(3);
});

test("a page with nothing typed goes without a question", async ({ page }) => {
  await open(page, all(), pageOf(MODEL));
  await expect(page.locator("#ai-prompt-text")).toHaveValue("Play red.\nNo counterspells.");
  let asked = 0;
  page.on("dialog", (dialog) => { asked += 1; void dialog.dismiss(); });
  await page.getByRole("link", { name: "All AI players" }).click();
  await expect(page.locator("#ai-players > li")).toHaveCount(3);
  expect(asked).toBe(0);
});

/** An assistant that answers with three drafts. */
const drafting = (): Assistant => ({
  provider: "Beispiel-KI", left: 12, polls: 0,
  next: {
    said: "Funkenflug stands above its league, so I drafted a rest and a new Elo. Its matches must end before the Elo is set.",
    drafts: [
      { draft: "switch", account: MODEL, enabled: false },
      { draft: "rating", account: MODEL, format: "highlander", elo: 1800 },
      { draft: "guidance", account: MODEL, base: 1, text: "Play red.\nNever counter a commander." },
    ],
  },
});

test("the assistant drafts, and nothing changes until a draft is confirmed", async ({ page }) => {
  const assistant = drafting();
  const w = all({ assistant });
  const { seen, problems } = await open(page, w, pageOf(MODEL));
  const card = page.locator("section").filter({ has: page.locator("#ai-drafts-title") });
  await expect(card.locator("#ai-drafts-goes")).toHaveText(/goes to Beispiel-KI.*left today: 12/);
  await card.getByRole("textbox", { name: "What do you want?" }).fill("Put Funkenflug into Platinum and forbid it to counter commanders.");
  await button(card, "Ask").click();
  await expect(card.locator("#ai-drafts-working")).toBeVisible();
  const drafts = card.locator(".ai-draft");
  await expect(drafts).toHaveCount(3);
  await expect(card.locator(".ai-said")).toContainText("drafted a rest and a new Elo");
  await expect(card.locator("#ai-drafts-goes")).toHaveText(/left today: 11/);
  await expect(drafts.nth(0).getByRole("heading")).toHaveText("Switch Funkenflug#1a2b off");
  // each says what follows from it, as the same by hand does
  await expect(drafts.nth(0)).toContainText("the matches it plays now end normally");
  await expect(drafts.nth(1)).toContainText("1,662 → 1,800");
  await expect(drafts.nth(1).locator(".ai-place")).toHaveText("Platinum II, place 12 of 84");
  await expect(drafts.nth(1)).toContainText("so does what people won or lost against it");
  await expect(drafts.nth(2).locator(".ai-note")).toHaveText("Play red.\nNever counter a commander.");
  await expect(drafts.nth(2)).toContainText("A match under way keeps the prompt it began with.");
  await expect(button(drafts.nth(1), "Confirm")).toHaveAccessibleDescription(/Set the Elo of Funkenflug#1a2b in Highlander to 1,800/);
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
  // no usable answer: what was typed stays, why is said, and the draft that waits stays too
  assistant.next = { cause: "unreadable" };
  await button(card, "Ask").click();
  await expect(card.getByRole("alert").filter({ hasText: "no usable answer" })).toBeVisible();
  await expect(card.getByRole("textbox")).toHaveValue(/Put Funkenflug into Platinum/);
  await expect(drafts).toHaveCount(1);
  // decks that are only named are shown with their cards before one is taken
  assistant.next = {
    said: null,
    drafts: [
      { draft: "add_deck", account: MODEL, deck: { format: "highlander", name: "Azure Tempo", source: { from: "template", source: "house", key: "azure-tempo" } } },
      { draft: "add_deck", account: MODEL, deck: { format: "standard", name: "Zweiter Granit", source: { from: "copy", deck: w.ai.setups[2].decks[0].id } } },
      { draft: "add_deck", account: MODEL, deck: { format: "highlander", name: "Fort", source: { from: "template", source: "house", key: "gone" } } },
    ],
  };
  await button(card, "Ask").click();
  await expect(drafts).toHaveCount(4);
  await expect(drafts.nth(0).getByRole("heading")).toContainText("Set the Elo");
  await expect(drafts.nth(1).locator(".ai-cards li")).toHaveText("60 Island");
  await expect(drafts.nth(2)).toContainText("Steinherz#1a2b · Granit");
  await expect(drafts.nth(2).locator(".ai-cards li")).toHaveText("60 Plains");
  await expect(drafts.nth(3).getByRole("alert").first()).toHaveText("This deck does not exist any more.");
  await sound(page);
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
    const w = all({ assistant: drafting() });
    await open(page, w, LIST);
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
    // a deck changed meanwhile, and a deck as a draft
    await page.goto(pageOf(MODEL));
    const one = deck(page, "Rote Glut");
    await button(one, "Cards and versions").click();
    await page.locator("#ai-deck-list").fill("4 Lightning Bolt\n21 Mountain\n35 Shock");
    w.ai.setups[1].decks[0].versions.unshift(versionOf(3, [main(4, "Lightning Bolt"), main(56, "Mountain")], { by_model: true, note: "More land." }));
    await button(page, "Refresh").click();
    await expect(one.getByRole("group", { name: "Someone changed this meanwhile" })).toBeVisible();
    await one.screenshot({ path: path.join(SHOTS ?? "", `newer-${name}.png`) });
    if (w.ai.assistant)
      w.ai.assistant.next = { said: null, drafts: [{ draft: "add_deck", account: MODEL, deck: { format: "highlander", name: "Azure Tempo", source: { from: "template", source: "house", key: "azure-tempo" } } }] };
    await page.getByRole("textbox", { name: "What do you want?" }).fill("Give Funkenflug the blue deck.");
    await page.getByRole("button", { name: "Ask", exact: true }).click();
    await expect(page.locator(".ai-draft .ai-cards li")).toHaveCount(1);
    await page.locator("#ai-drafts-answer").screenshot({ path: path.join(SHOTS ?? "", `draft-${name}.png`) });
  });
}
