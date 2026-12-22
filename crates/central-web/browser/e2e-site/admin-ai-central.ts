// How AI players play, as Central answers it (crates/central-api/src/admin/ai.rs,
// docs/ai-players.md §11, §12), for the stand-in Central of admin-central.ts:
// decks with their versions and checks, the draw, ratings set by hand, prompts
// and a language model's own changes. Refusals are the store's: 409 for a
// change from an old version, a full format, a rating while it plays, and to
// switch on what has nothing to play. All of it is synthetic.

export type Id = number[];
export type Card = { count: number; name: string; section: "commander" | "main" | "side" };
export type Check = "waiting" | "passed" | { refused: string[] };
export type Version = {
  version: number; cards: Card[]; moved: number; by_model: boolean; by: Id | null; note: string | null; at: number; check: Check;
};
export type Deck = { id: Id; format: string; name: string; in_draw: boolean; versions: Version[] };
export type Rating = {
  format: string; elo: number; rank: { league: string; division: number | null; champion_place: number | null };
  games: number; wins: number; losses: number; draws: number; by_hand: { elo: number; at: number } | null;
};
export type Rules = { cards_per_day: number; colours: string | null; sets: string[]; forbidden: string[] };
export type Setup = {
  account: Id; decks: Deck[]; ratings: Rating[]; prompts: { version: number; text: string | null; by: Id | null; at: number }[];
  changes: Rules | null; moved_today: number; runner: "never" | "behind" | "current"; read_at: number | null; problem: string | null;
  by_hand: { format: string; before: number | null; after: number; games: number; reason: string | null; by: Id | null; at: number }[];
};
export type Template = { source: "house" | "template"; key: string; format: string; name: string; cards: Card[] };
/** What the assistant answers the next question with, or why there is none. */
export type Answered = { said: string | null; drafts: Record<string, unknown>[] } | { cause: string };
export type Desk = {
  setups: Setup[]; minds: { profile: string; seen_at: number | null }[]; templates: Template[];
  /** The assistant, or none where it is not offered (docs/assistant.md, "Drafts for AI players"). */
  assistant: Assistant | null;
};
export type Assistant = { provider: string; left: number; next: Answered; polls: number };
/** An AI player as the list holds it: what the desk reads of it. */
export type Player = { account: Id; enabled: boolean; live_matches: number };
/** One request of the family, its fields as Central reads them. */
export type AiAsked = { action?: string } & Record<string, unknown>;

const NOON = 1_794_000_000;
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
const own = (n: number): Id => Array.from({ length: 16 }, (_, i) => ({ 6: 0x70, 8: 0x80, 15: n })[i] ?? 0x30 + i);

export const HOUSE = ["novice", "casual", "steady", "sharp", "expert"].map((level) => ({ profile: `house:${level}`, seen_at: NOON as number | null }));
export const desk = (more: Partial<Desk> = {}): Desk => ({ setups: [], minds: HOUSE, templates: [], assistant: null, ...more });
export const setupOf = (account: Id, more: Partial<Setup> = {}): Setup => ({
  account, decks: [], ratings: [], prompts: [], changes: null, moved_today: 0, runner: "never", read_at: null, problem: null, by_hand: [], ...more,
});
export const versionOf = (version: number, cards: Card[], more: Partial<Version> = {}): Version => ({
  version, cards, moved: 0, by_model: false, by: null, note: null, at: NOON, check: "passed", ...more,
});
export const deckOf = (n: number, format: string, name: string, versions: Version[], in_draw = true): Deck => ({ id: own(n), format, name, in_draw, versions });
export const main = (count: number, name: string): Card => ({ count, name, section: "main" });

/** The rank of a rating by the ladder's bands, close enough for a stand-in. */
const rankOf = (elo: number) => {
  const league = [[2000, "diamond"], [1800, "platinum"], [1600, "gold"], [1400, "silver"], [1200, "bronze"], [900, "iron"], [700, "wood"]]
    .find(([from]) => elo >= (from as number))?.[1] ?? "paper";
  return { league: league as string, division: 2, champion_place: null };
};

const setupIn = (d: Desk, players: Player[], account: unknown): Setup | null => {
  const held = d.setups.find((s) => same(s.account, account));
  if (held) return held;
  if (!players.some((p) => same(p.account, account))) return null;
  const made = setupOf(account as Id);
  d.setups.push(made);
  return made;
};

/** Whether the AI has something to play, or plays its runner's decks. */
export const playable = (d: Desk, account: unknown) => {
  const decks = d.setups.find((s) => same(s.account, account))?.decks ?? [];
  return decks.length === 0 || decks.some((deck) => deck.in_draw && deck.versions[0].check === "passed");
};

/** A read's answer, or none where the request is no read. */
export function read(d: Desk, players: Player[], asked: AiAsked): unknown {
  switch (asked.action) {
    case "setups":
      return {
        kind: "setups",
        setups: players.map((player) => {
          const { prompts, by_hand: _, decks, ...rest } = setupIn(d, players, player.account) ?? setupOf(player.account);
          return {
            ...rest,
            guidance: prompts[0]?.text ? prompts[0].version : null,
            decks: decks.map(({ versions: [now], ...deck }) => ({
              ...deck, version: now.version, copies: now.cards.reduce((sum, card) => sum + card.count, 0), check: now.check,
              changed_at: now.at, by_model: now.by_model,
            })),
          };
        }),
      };
    case "history": {
      const setup = setupIn(d, players, asked.account);
      return { kind: "history", guidance: setup?.prompts ?? [], ratings: setup?.by_hand ?? [] };
    }
    case "choices":
      return { kind: "choices", minds: d.minds, templates: d.templates.map(({ source, key, format, name }) => ({ source, key, format, name })) };
    case "template": {
      const template = d.templates.find((t) => t.format === asked.format && t.source === asked.source && t.key === asked.key);
      return template ? { kind: "template", template } : { kind: "gone" };
    }
    case "standing":
      return { kind: "standing", rank: rankOf(asked.elo as number), place: 12, players: 84 };
    case "deck": {
      const deck = d.setups.flatMap((s) => s.decks).find((one) => same(one.id, asked.deck));
      return deck ? { kind: "deck", versions: deck.versions } : { kind: "gone" };
    }
    default:
      return null;
  }
}

const JOB = own(0xf0);

/** One step of the assistant's: it is pending once and then done, and changes nothing. */
export function drafted(d: Desk, asked: { step?: string } & Record<string, unknown>): unknown {
  const a = d.assistant;
  switch (asked.step) {
    case "offer":
      return { kind: "offer", provider: a?.provider ?? "", left: a?.left ?? 0 };
    case "ask":
      if (!a) return { kind: "declined", reason: "not_offered" };
      a.left -= 1;
      a.polls = 0;
      return { kind: "asked", job: JOB, within_secs: 60 };
    case "poll":
      if (!a) return { kind: "gone" };
      a.polls += 1;
      if (a.polls === 1) return { kind: "pending", secs: 1 };
      return "cause" in a.next ? { kind: "failed", cause: a.next.cause } : { kind: "done", drafts: a.next, left: a.left };
    default:
      return { kind: "cancelled" };
  }
}

/** The cards a new deck comes to, and its name. */
function cardsOf(d: Desk, deck: { format: string; name: string | null; source: Record<string, unknown> }): { name: string; cards: Card[] } | null {
  if (deck.source.from === "list") return { name: deck.name ?? "", cards: deck.source.cards as Card[] };
  if (deck.source.from === "template") {
    const found = d.templates.find((t) => t.format === deck.format && t.source === deck.source.source && t.key === deck.source.key);
    return found ? { name: deck.name ?? found.name, cards: found.cards } : null;
  }
  const found = d.setups.flatMap((s) => s.decks).find((one) => same(one.id, deck.source.deck));
  return found ? { name: deck.name ?? found.name, cards: found.versions[0].cards } : null;
}

let made = 0x90;
const add = (d: Desk, setup: Setup, asked: unknown, by: Id): boolean => {
  const deck = asked as { format: string; name: string | null; source: Record<string, unknown> };
  const cards = cardsOf(d, deck);
  if (!cards || setup.decks.filter((one) => one.format === deck.format).length >= 16) return false;
  made += 1;
  setup.decks.push(deckOf(made, deck.format, cards.name, [versionOf(1, cards.cards, { by, check: "waiting" })]));
  return true;
};

/**
 * A change by the administrator `by`: a status where it is refused, an answer
 * of its own, or none where Central says that it is done.
 */
export function change(d: Desk, players: Player[], asked: AiAsked, by: Id): number | { answer: unknown } | null {
  const setup = setupIn(d, players, asked.account);
  const deck = d.setups.flatMap((s) => s.decks).find((one) => same(one.id, asked.deck));
  const holder = d.setups.find((s) => deck !== undefined && s.decks.includes(deck));
  const step = (cards: Card[]) => {
    if (!deck || !holder) return;
    deck.versions.unshift(versionOf(deck.versions[0].version + 1, cards, { by, check: "waiting", moved: 1 }));
    holder.runner = holder.runner === "never" ? "never" : "behind";
  };
  switch (asked.action) {
    case "create": {
      const plan = asked.plan as Record<string, unknown>;
      made += 1;
      const account = own(made);
      const settings = plan.settings as Record<string, unknown>;
      const setupNew = setupOf(account, {
        ratings: (plan.ratings as { format: string; elo: number }[]).map(({ format, elo }) => ({
          format, elo, rank: rankOf(elo), games: 0, wins: 0, losses: 0, draws: 0, by_hand: { elo, at: NOON },
        })),
        prompts: plan.guidance ? [{ version: 1, text: plan.guidance as string, by, at: NOON }] : [],
        changes: (plan.changes as Rules | null) ?? null,
      });
      if (!(plan.decks as unknown[]).every((one) => add(d, setupNew, one, by))) return 409;
      d.setups.push(setupNew);
      players.push({
        account, display_name: settings.display_name, tag: 0x3c4d, settings, enabled: false, live_matches: 0, games_today: 0, offers: [],
        last_sign_in: null, set_at: NOON,
      } as unknown as Player);
      return { answer: { kind: "created", account, tag: 0x3c4d } };
    }
    case "set_rating": {
      const player = players.find((one) => same(one.account, asked.account));
      if (!setup || !player) return 401;
      if (player.enabled || player.live_matches > 0) return 409;
      const elo = asked.elo as number;
      const held = setup.ratings.find((one) => one.format === asked.format);
      setup.by_hand.unshift({
        format: asked.format as string, before: held?.elo ?? null, after: elo, games: held?.games ?? 0, reason: asked.reason as string, by, at: NOON,
      });
      const next = { elo, rank: rankOf(elo), by_hand: { elo, at: NOON } };
      if (held) Object.assign(held, next);
      else setup.ratings.push({ format: asked.format as string, games: 0, wins: 0, losses: 0, draws: 0, ...next });
      return null;
    }
    case "add_deck":
      return setup && add(d, setup, asked.deck, by) ? null : 409;
    case "change_deck":
      if (!deck || deck.versions[0].version !== asked.base) return 409;
      deck.name = asked.name as string;
      if (!same(deck.versions[0].cards, asked.cards)) step(asked.cards as Card[]);
      return null;
    case "restore_deck": {
      const older = deck?.versions.find((one) => one.version === asked.version);
      if (!deck || !older || deck.versions[0].version !== asked.base) return 409;
      step(older.cards);
      return null;
    }
    case "set_deck_in_draw":
      if (!deck) return 409;
      deck.in_draw = asked.in_draw === true;
      return null;
    case "remove_deck":
      if (!deck || !holder) return 409;
      holder.decks = holder.decks.filter((one) => one !== deck);
      return null;
    case "set_guidance":
      if (!setup) return 401;
      if ((setup.prompts[0]?.version ?? 0) !== asked.base) return 409;
      setup.prompts.unshift({ version: (asked.base as number) + 1, text: (asked.text as string | null) ?? null, by, at: NOON });
      return null;
    case "set_deck_changes":
      if (!setup) return 401;
      setup.changes = (asked.rules as Rules | null) ?? null;
      return null;
    default:
      return 401;
  }
}
