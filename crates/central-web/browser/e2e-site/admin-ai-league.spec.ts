import { expect, test } from "@playwright/test";

import { boardOf, deckOf, desk, main, setupOf, versionOf } from "./admin-ai-central.ts";
import { ID, OWN, THEN, button, changesAi, hex, open, sound, world } from "./admin-central.ts";

// The AIs of the upper leagues (crates/central-web/src/islands/admin/ai/
// leagues.rs and seat.rs, docs/play/ai-setup.md §13) against a stand-in Central
// (admin-ai-central.ts). All of it is synthetic.

test.use({ serviceWorkers: "block" });

const LIST = "/en/account/admin/ai";
const MODEL = ID.erika;

const platinum = { league: "platinum", division: 3, champion_place: null };
const rating = (format: string, elo: number, more: Record<string, unknown> = {}) => ({
  format, elo, rank: platinum, games: 4, wins: 2, losses: 2, draws: 0, by_hand: null, first_games: 4, in_reach: 0, ...more,
});

const all = (enabled = false) => {
  const board = boardOf();
  board.leagues[0] = { ...board.leagues[0], plan: { league: "platinum", players: 2, effort: "low" }, present: 1 };
  board.providers[0].paths = [
    { path: "subscription", state: "quota_used", until: THEN, games_today: 6, at: THEN },
    { path: "key", state: "missing", at: THEN },
  ];
  return world({
    aiPlayers: [{
      account: MODEL, display_name: "Neu-1a2b3c4d", tag: 0x1a2b,
      settings: { kind: "model", profile: "model:haiku", label: "Claude Haiku 5.5", max_games: 1, daily_games: null, display_name: "Neu-1a2b3c4d" },
      enabled, live_matches: 0, games_today: 0, offers: [], last_sign_in: THEN, set_at: THEN,
    }],
    ai: desk({
      board,
      setups: [setupOf(MODEL, {
        decks: [{
          ...deckOf(1, "highlander", "Welle", [versionOf(1, [main(60, "Island")], { by: OWN })]), reserve: [main(2, "Opt")], exchanges: 1,
        }],
        ratings: [rating("highlander", 1850), rating("standard", 2010, { rank: { ...platinum, league: "diamond" } })],
        changes: { after_loss: 1, after_drop: 3, colours: null, sets: [], forbidden: [] },
        names: [{ name: "Mira-Quell", verdict: "fine" }, { name: "Baylee-Team", verdict: "office" }],
        seat: {
          plan: { league: "platinum", model: "haiku", start_elo: 1850 }, named: false, mind_since: THEN, others_today: 2, house_today: 1,
          paths: board.providers[0].paths,
        },
        runner: "current", read_at: THEN,
      })],
    }),
  });
};

test("the leagues, their models and the providers' limits are set on the list's page", async ({ page }) => {
  const { seen, problems } = await open(page, all(), LIST);
  const leagues = page.locator("section").filter({ has: page.locator("#ai-leagues-title") });
  await expect(leagues.locator(".ai-league")).toHaveCount(5);
  await expect(leagues.locator(".ai-league").first()).toContainText("There now: 1");
  // nothing typed, nothing sent
  await leagues.locator("#ai-leagues-save").click();
  await expect(page.locator("#ai-wrong-leagues")).toHaveText("Nothing has changed here.");
  await leagues.locator("#ai-league-diamond").fill("9");
  await leagues.locator("#ai-leagues-save").click();
  await expect(page.locator("#ai-wrong-leagues")).toHaveText("A league has 0 to 8 AIs.");
  await leagues.locator("#ai-league-diamond").fill("3");
  await leagues.locator("#ai-leagues-save").click();
  await expect(page.locator("#admin-done")).toHaveText(/^Saved\./);
  await expect(leagues.locator("#ai-leagues-fill")).toHaveText("Create the missing AIs (4)");
  await leagues.locator("#ai-leagues-fill").click();
  await expect(leagues).toContainText("Create 4 AIs?");
  await leagues.locator("#ai-act").click();
  await expect(page.locator("#admin-done")).toHaveText("The missing AIs are created.");
  await expect(leagues.locator("#ai-leagues-fill")).toBeHidden();

  const models = page.locator("section").filter({ has: page.locator("#ai-models-title") });
  await expect(models.locator(".ai-deck")).toHaveCount(4);
  await expect(models).toContainText("Subscription, then API key");
  await models.locator("#ai-model-new").click();
  await models.locator("#ai-model-key").fill("nova");
  await models.locator("#ai-model-id").fill("nova 2");
  await models.locator("#ai-model-label").fill("Nova");
  await models.locator("#ai-model-save").click();
  await expect(page.locator("#ai-wrong-models")).toHaveText("This field is not filled in correctly.");
  await expect(models.locator("#ai-model-id")).toBeFocused();
  await models.locator("#ai-model-id").fill("nova-2");
  await sound(page);
  await models.locator("#ai-model-save").click();
  await expect(models.locator(".ai-deck")).toHaveCount(5);

  const providers = page.locator("section").filter({ has: page.locator("#ai-providers-title") });
  await expect(providers.locator(".ai-provider").first()).toContainText("Quota used up");
  await expect(providers.locator(".ai-provider").nth(2)).toContainText("No runner has said anything yet.");
  await expect(providers.locator("#ai-limit-google-daily")).toHaveCount(0);
  await providers.locator("#ai-limit-google-month").fill("30");
  await providers.locator("#ai-providers-save").click();
  await expect(page.locator("#admin-done")).toHaveText(/^Saved\./);
  expect(changesAi(seen)).toEqual([
    { action: "league", ask: "set_league", plan: { league: "diamond", players: 3, effort: "low" } },
    { action: "league", ask: "fill" },
    {
      action: "league", ask: "set_model",
      model: { key: "nova", provider: "openai", model: "nova-2", label: "Nova", from: "platinum", paths: ["subscription", "key"], plays: true, substitute: null },
    },
    {
      action: "league", ask: "set_limits",
      limits: { provider: "google", subscription_daily: null, subscription_at_once: 1, month_cents: 3000, day_cents: null },
    },
  ]);
  await sound(page);
  expect(problems).toEqual([]);
});

test("an AI's place, its name and its deck's reserve are set on its page", async ({ page }) => {
  const { seen, problems } = await open(page, all(), `${LIST}/${hex(MODEL)}`);
  // it stays off until it has a name, and the page says where it stands
  await expect(page.locator("p.notice").first()).toContainText("It still has its working name.");
  await expect(page.locator("#ai-switch")).toBeDisabled();
  const seat = page.locator("section").filter({ has: page.locator("#ai-seat-title") });
  await expect(seat).toContainText("It is no longer in the league it was put into.");
  await expect(seat).toContainText("Taken over today by another model: 2, by the house: 1.");
  await expect(seat).toContainText("Quota used up");
  await expect(page.locator("body")).toContainText("no opponents in range yet");
  await expect(page.locator("body")).toContainText("first games: 4 of 30");
  await seat.locator("#ai-seat-elo").fill("2701");
  await seat.locator("#ai-seat-save").click();
  await expect(page.locator("#ai-wrong-seat")).toHaveText("Choose a model and enter an Elo from 500 to 2,700.");
  await seat.locator("#ai-seat-elo").fill("1900");
  await seat.locator("#ai-seat-save").click();
  await expect(seat).toContainText("Put it into Platinum?");
  await seat.locator("#ai-act").click();
  await expect(page.locator("#admin-done")).toHaveText("The AI player is changed.");
  // only a free name can be taken
  await expect(seat.locator(".ai-name")).toHaveCount(2);
  await expect(seat.locator(".ai-name").nth(1)).toContainText("Sounds like staff");
  await expect(seat.locator(".ai-name").nth(1).getByRole("button")).toHaveCount(0);
  await sound(page);
  await button(seat.locator(".ai-name").first(), "Take").click();
  await seat.locator("#ai-act").click();
  await expect(page.locator("#ai-one-title")).toContainText("Mira-Quell");
  const deck = page.locator(".ai-deck").first();
  await expect(deck).toContainText("2 cards in reserve");
  await expect(deck).toContainText("may swap 1 card now");
  await button(deck, "Cards and versions").click();
  await expect(deck.locator("#ai-deck-reserve")).toHaveValue(/2 Opt/);
  await deck.locator("#ai-deck-reserve").fill("3 Opt");
  await button(deck, "Save the reserve").click();
  await expect(deck).toContainText("3 cards in reserve");
  expect(changesAi(seen)).toEqual([
    { action: "league", ask: "set_seat", account: MODEL, seat: { league: "platinum", model: "haiku", start_elo: 1900 } },
    { action: "set_name", account: MODEL, name: "Mira-Quell" },
    { action: "set_reserve", deck: expect.any(Array), cards: [main(3, "Opt")] },
  ]);
  expect(problems).toEqual([]);
});
