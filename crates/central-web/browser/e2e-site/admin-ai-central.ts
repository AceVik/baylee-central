// How AI players play, as Central answers it (crates/central-api/src/admin/ai.rs,
// docs/play/ai-setup.md §11, §12), for the stand-in Central of admin-central.ts:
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
export type Deck = { id: Id; format: string; name: string; in_draw: boolean; versions: Version[]; reserve?: Card[]; exchanges?: number };
export type Rating = {
  format: string; elo: number; rank: { league: string; division: number | null; champion_place: number | null };
  games: number; wins: number; losses: number; draws: number; by_hand: { elo: number; at: number } | null;
};
export type Rules = { after_loss: number; after_drop: number; colours: string | null; sets: string[]; forbidden: string[] };
export type Setup = {
  account: Id; decks: Deck[]; ratings: Rating[]; prompts: { version: number; text: string | null; by: Id | null; at: number }[];
  changes: Rules | null; name_wanted: boolean; names: { name: string; verdict: string }[]; seat: Seat | null; runner: "never" | "behind" | "current"; read_at: number | null; problem: string | null;
  by_hand: { format: string; before: number | null; after: number; games: number; at_start: boolean; by: Id | null; at: number }[];
};
export type Path = {
  path: "subscription" | "key"; state: string; until?: number; games_today?: number; month_cents?: number; at: number;
};
export type Model = {
  key: string; provider: string; model: string; label: string; from: string; paths: string[]; plays: boolean; substitute: number | null;
};
/** A language model's place in an upper league (docs/play/ai-setup.md §13). */
export type Seat = { plan: { league: string; model: string; start_elo: number }; named: boolean; mind_since: number | null; others_today: number; house_today: number; paths: Path[] };
export type Limits = {
  provider: string; subscription_daily: number | null; subscription_at_once: number; month_cents: number | null; day_cents: number | null;
};
export type Board = {
  leagues: { plan: { league: string; players: number; effort: string }; present: number; decks: [string, number][] }[];
  models: Model[]; providers: { limits: Limits; paths: Path[] }[];
};
export type Template = { source: "house" | "template"; key: string; format: string; name: string; cards: Card[] };
/** What the assistant answers the next question with, or why there is none. */
export type Answered = { said: string | null; drafts: Record<string, unknown>[] } | { cause: string };
export type Desk = {
  setups: Setup[]; board: Board; minds: { profile: string; seen_at: number | null }[]; templates: Template[];
  /** The assistant, or none where it is not offered (docs/website/assistant.md, "Drafts for AI players"). */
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
const modelOf = (key: string, provider: string, model: string, label: string, from: string, more: Partial<Model> = {}): Model => ({
  key, provider, model, label, from, paths: provider === "anthropic" || provider === "openai" ? ["subscription", "key"] : ["key"], plays: true, substitute: null, ...more,
});
export const boardOf = (): Board => ({
  leagues: ["platinum", "diamond", "master", "grandmaster", "champion"].map((league) => ({
    plan: { league, players: 0, effort: league === "platinum" || league === "diamond" ? "low" : "medium" }, present: 0,
    decks: [["standard", 4], ["highlander", 4], ["commander", 4]],
  })),
  models: [
    modelOf("haiku", "anthropic", "claude-haiku-5-5", "Claude Haiku 5.5", "platinum"),
    modelOf("opus", "anthropic", "claude-opus-5-6", "Claude Opus 5.6", "champion"),
    modelOf("deepseek", "deepseek", "deepseek-flash", "DeepSeek V4.1 Flash", "platinum", { plays: false, substitute: 1 }),
    modelOf("mistral", "mistral", "mistral-5-flash", "Mistral 5 Flash", "platinum", { plays: false, substitute: 2 }),
  ],
  providers: ["anthropic", "openai", "google", "deepseek", "mistral"].map((provider) => ({
    limits: { provider, subscription_daily: null, subscription_at_once: 1, month_cents: null, day_cents: null }, paths: [],
  })),
});
export const desk = (more: Partial<Desk> = {}): Desk => ({ board: boardOf(), setups: [], minds: HOUSE, templates: [], assistant: null, ...more });
export const setupOf = (account: Id, more: Partial<Setup> = {}): Setup => ({
  account, decks: [], ratings: [], prompts: [], changes: null, name_wanted: false, names: [], seat: null, runner: "never", read_at: null, problem: null, by_hand: [], ...more,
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
            decks: decks.map(({ versions: [now], reserve, exchanges, ...deck }) => ({
              ...deck, version: now.version, copies: now.cards.reduce((sum, card) => sum + card.count, 0), check: now.check,
              changed_at: now.at, by_model: now.by_model, reserve: (reserve ?? []).reduce((sum, card) => sum + card.count, 0), exchanges: exchanges ?? 0,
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
      return deck ? { kind: "deck", versions: deck.versions, reserve: deck.reserve ?? [] } : { kind: "gone" };
    }
    case "league":
      return asked.ask === "board" ? { kind: "league", board: d.board } : null;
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

/** A change of the upper leagues: a status where it is refused, an answer of its own, or none. */
function leagues(d: Desk, players: Player[], asked: AiAsked): number | { answer: unknown } | null {
  const board = d.board;
  switch (asked.ask) {
    case "set_league": {
      const plan = asked.plan as Board["leagues"][0]["plan"];
      const line = board.leagues.find((one) => one.plan.league === plan.league);
      if (!line) return 401;
      line.plan = plan;
      return null;
    }
    case "set_model": {
      const model = asked.model as Model;
      const at = board.models.findIndex((one) => one.key === model.key);
      if (at < 0) board.models.push(model);
      else if (board.models[at].provider !== model.provider) return 409;
      else board.models[at] = model;
      return null;
    }
    case "remove_model":
      if (d.setups.some((one) => one.seat?.plan.model === asked.key)) return 409;
      board.models = board.models.filter((one) => one.key !== asked.key);
      return null;
    case "set_limits": {
      const limits = asked.limits as Limits;
      const line = board.providers.find((one) => one.limits.provider === limits.provider);
      if (!line) return 401;
      line.limits = limits;
      return null;
    }
    case "set_seat": {
      const setup = setupIn(d, players, asked.account);
      const player = players.find((one) => same(one.account, asked.account));
      if (!setup || !player) return 401;
      if (player.enabled || player.live_matches > 0) return 409;
      const plan = asked.seat as Seat["plan"] | null;
      setup.seat = plan && { plan, named: setup.seat?.named ?? true, mind_since: NOON, others_today: 0, house_today: 0, paths: setup.seat?.paths ?? [] };
      return null;
    }
    case "fill": {
      const created = board.leagues.reduce((sum, one) => sum + Math.max(0, one.plan.players - one.present), 0);
      for (const one of board.leagues) one.present = Math.max(one.present, one.plan.players);
      return { answer: { kind: "filled", created, decks: created * 3 } };
    }
    default:
      return 401;
  }
}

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
        format: asked.format as string, before: held?.elo ?? null, after: elo, games: held?.games ?? 0, at_start: false, by, at: NOON,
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
    case "set_reserve":
      if (!deck) return 409;
      deck.reserve = asked.cards as Card[];
      return null;
    case "ask_names":
      if (!setup) return 401;
      Object.assign(setup, { name_wanted: true, names: [] });
      return null;
    case "set_name": {
      const player = players.find((one) => same(one.account, asked.account)) as (Player & { display_name?: unknown }) | undefined;
      if (!setup || !player) return 401;
      player.display_name = asked.name;
      Object.assign(setup, { name_wanted: false, names: [] });
      if (setup.seat) setup.seat.named = true;
      return null;
    }
    case "league":
      return leagues(d, players, asked);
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
