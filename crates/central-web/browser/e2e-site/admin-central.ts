// A stand-in for Central's browser surface as the administration's pages
// use it (crates/central-web/src/islands/admin/, crates/central-api/src/admin.rs),
// for the admin-*.spec.ts suites: it answers the reads and refuses the
// changes as Central's store does (central-postgres accounts/admin.rs): a
// stale sign-in, a missing role, an unknown account or gateway with 401,
// a taken or chat-bound tag with 409. All of it is synthetic.
//
// The password once more cannot be answered truthfully (OPAQUE), so that
// sign-in runs in a canned Worker, as admin.spec.ts does; the real Worker
// refusing the stand-in is the wrong password's path there.

import { expect, type Locator, type Page, type Route } from "@playwright/test";

import { type AiAsked, type Desk, type Player, change as changeAi, desk, drafted, playable, read as readAi } from "./admin-ai-central.ts";
import { narrow, schemes, targets } from "./check.ts";

export const id = (n: number) => Array.from({ length: 16 }, (_, i) => ({ 6: 0x70, 8: 0x80, 15: n })[i] ?? 0x10 + i);
export const hex = (bytes: number[]) => bytes.map((b) => b.toString(16).padStart(2, "0")).join("");

export const OWN = id(1);
export const OTHER = id(99);
export const PASSWORD = "violet lantern harbour";
export const THEN = 1_794_000_000;
/** A page of the stand-in: small, so that "Show more" is reached. */
export const PAGE = 3;

type Source = "registered" | "legacy";
type State = "pending" | "enrolled" | "restored";
export type Row = {
  id: number[];
  username: string;
  display_name: string | null;
  tag: number | null;
  source: Source;
  state: State;
  created_at: number;
  last_sign_in_at: number | null;
  admin: boolean;
  reset_until: number | null;
};
export type Account = { row: Row; recovery: boolean; chat: boolean };

export const accountOf = (n: number, username: string, more: Partial<Row> = {}, recovery = true, chat = false): Account => ({
  row: {
    id: id(n), username, display_name: null, tag: null, source: "registered", state: "restored",
    created_at: THEN - n * 3600, last_sign_in_at: THEN, admin: false, reset_until: null, ...more,
  },
  recovery,
  chat,
});

/** The accounts, newest first. */
export const ACCOUNTS = () => [
  accountOf(10, "erika", { display_name: "Erika", tag: 0x1a2b }),
  accountOf(11, "moritz", { display_name: "Moritz", tag: 0x2b3c, source: "legacy" }),
  accountOf(12, "ada", { display_name: "Ada", tag: 0x3c4d, admin: true }),
  accountOf(13, "neu", { state: "pending", last_sign_in_at: null }, false),
  // in Central chat: its tag stays
  accountOf(14, "chatty", { display_name: "Chatty", tag: 0x5e6f }, true, true),
  accountOf(15, "jonas", { display_name: "Jonas", tag: 0x4d5e, state: "enrolled", reset_until: THEN + 3600 }, false),
  accountOf(1, "chef", { display_name: "Chef", tag: 0x0c4e, admin: true }),
];
export const ID = { erika: id(10), moritz: id(11), ada: id(12), neu: id(13), chatty: id(14), jonas: id(15), chef: OWN };

export type Token = {
  id: number[];
  name: string;
  scopes: { sso: boolean; listing: boolean };
  created_at: number;
  expires_at: number;
  revoked_at: number | null;
  last_used_at: number | null;
};
export type Gateway = {
  id: number[];
  origin: string;
  metadata: { name: string; version: string; website: string };
  official: boolean;
  owner: number[] | null;
  owner_name: string | null;
  owner_tag: number | null;
  state: "pending" | "approved" | "disabled";
  online: boolean;
  last_seen: number | null;
  created_at: number;
  live_tokens: number;
  credential_pair: boolean;
  ranked_hosting: "verified" | "unverified";
  tokens: Token[];
};

const FAR = 4_102_444_800;

export const gatewayOf = (n: number, name: string, state: Gateway["state"], more: Partial<Gateway> = {}): Gateway => ({
  id: id(0x40 + n), origin: `https://${name.toLowerCase().replaceAll(" ", "-")}.example`,
  metadata: { name, version: "0.1.0", website: `https://${name.toLowerCase().replaceAll(" ", "-")}.example/` },
  official: false, owner: ID.erika, owner_name: "Erika", owner_tag: 0x1a2b, state, online: false, last_seen: null,
  created_at: THEN - n * 3600, live_tokens: 0, credential_pair: false, ranked_hosting: "unverified", tokens: [], ...more,
});

export const tokenOf = (n: number, name: string, more: Partial<Token> = {}): Token => ({
  id: id(0x60 + n), name, scopes: { sso: true, listing: true }, created_at: THEN, expires_at: FAR, revoked_at: null, last_used_at: null, ...more,
});

/** The gateways, newest first. */
export const GATEWAYS = () => [
  gatewayOf(1, "Garden Table", "pending", { live_tokens: 1, tokens: [tokenOf(1, "garden box")] }),
  gatewayOf(2, "Moon Hall", "pending", { owner: ID.moritz, owner_name: "Moritz", owner_tag: 0x2b3c }),
  gatewayOf(3, "Old Mill", "pending", { owner: ID.jonas, owner_name: null, owner_tag: null, credential_pair: true }),
  gatewayOf(4, "Night Owls", "pending"),
  gatewayOf(5, "Sun Court", "approved", {
    online: true, last_seen: THEN, live_tokens: 1,
    tokens: [tokenOf(2, "court main", { last_used_at: THEN }), tokenOf(3, "old key", { revoked_at: THEN - 60 }), tokenOf(4, "listing only", { scopes: { sso: false, listing: true }, expires_at: THEN })],
  }),
  gatewayOf(6, "Baylee", "approved", { official: true, owner: null, owner_name: null, owner_tag: null, online: true, last_seen: THEN }),
  gatewayOf(7, "Closed Door", "disabled"),
];
export const GW = { garden: id(0x41), moon: id(0x42), mill: id(0x43), owls: id(0x44), sun: id(0x45), official: id(0x46), closed: id(0x47) };

export type Right = "file" | "read" | "triage" | "purge";
/** A report token as the administration lists it (docs/operations/report-tokens.md, "Report tokens"). */
export type ReportToken = {
  id: number[]; name: string; scopes: Right[]; created_by: number[]; created_by_name: string | null; created_by_tag: number | null;
  suspended: boolean; created_at: number; expires_at: number; revoked_at: number | null; revoked_by: number[] | null;
  revoked_by_name: string | null; revoked_by_tag: number | null; last_used_at: number | null;
};

export const reportTokenOf = (n: number, name: string, more: Partial<ReportToken> = {}): ReportToken => ({
  id: id(0xc0 + n), name, scopes: ["file"], created_by: OWN, created_by_name: "Chef", created_by_tag: 0x0c4e, suspended: false, created_at: THEN,
  expires_at: FAR, revoked_at: null, revoked_by: null, revoked_by_name: null, revoked_by_tag: null, last_used_at: null, ...more,
});

/** The report tokens, the live ones first. */
export const REPORT_TOKENS = () => [
  reportTokenOf(1, "Triage agent", { scopes: ["read", "triage"], last_used_at: THEN }),
  reportTokenOf(2, "Nightly build", { scopes: ["file", "read"] }),
  // its maker is no administrator any more
  reportTokenOf(3, "Old helper", { scopes: ["read"], created_by: ID.erika, created_by_name: "Erika", created_by_tag: 0x1a2b, suspended: true }),
  reportTokenOf(4, "Leaked", { revoked_at: THEN, revoked_by: ID.ada, revoked_by_name: "Ada", revoked_by_tag: 0x3c4d }),
  reportTokenOf(5, "Last year", { scopes: ["file", "read", "triage", "purge"], created_by: id(77), created_by_name: null, created_by_tag: null, expires_at: THEN }),
];
/** The token the stand-in makes, and its text form. */
export const SECRET = Array.from({ length: 32 }, (_, i) => (i * 7 + 160) % 256);

export type Event = { id: number[]; at: number; actor: number[] | null; action: string; account: number[] | null; gateway: number[] | null; beta_key: null };

export const eventOf = (n: number, action: string, actor: number[] | null, account: number[] | null, gateway: number[] | null = null): Event => ({
  id: id(0x80 + n), at: THEN - n * 60, actor, action, account, gateway, beta_key: null,
});

/** The audit log, newest first. */
export const EVENTS = () => [
  eventOf(1, "account.admin_granted", OWN, ID.ada),
  eventOf(2, "gateway.approved", OWN, null, GW.sun),
  eventOf(3, "account.tag_changed", OWN, ID.erika),
  eventOf(4, "account.reset_issued", OWN, ID.jonas),
  // an account deleted since, and a gateway too: only their ids are left
  eventOf(5, "gateway.token_revoked", id(77), null, id(0x4f)),
  eventOf(6, "registration.closed", OWN, null),
  eventOf(7, "account.admin_granted", null, OWN),
  eventOf(8, "account.locked", OWN, ID.moritz),
];

export type Legacy = {
  deadline: number | null;
  accounts: {
    legacy_id: string; username: string; display_name: string | null; tag: number | null;
    progress: "unstarted" | "reserved" | "enrolled" | "restored"; imported_at: number; failures: number;
    locked_until: number | null; must_change_password: boolean; banned: boolean; snapshot_bytes: number;
  }[];
};

export const LEGACY = (): Legacy => ({
  deadline: THEN + 30 * 86_400,
  accounts: [
    { legacy_id: "101", username: "oldtimer", display_name: "Oldtimer", tag: 0x77, progress: "unstarted", imported_at: THEN - 86_400, failures: 0, locked_until: null, must_change_password: false, banned: false, snapshot_bytes: 900 },
    { legacy_id: "102", username: "halfway", display_name: null, tag: null, progress: "reserved", imported_at: THEN - 86_400, failures: 3, locked_until: FAR, must_change_password: true, banned: true, snapshot_bytes: 1200 },
    { legacy_id: "103", username: "settler", display_name: "Settler", tag: 0x1234, progress: "restored", imported_at: THEN - 86_400, failures: 1, locked_until: THEN - 60, must_change_password: false, banned: false, snapshot_bytes: 300 },
  ],
});

/** A player of a finished ranked game, as Central's admin::games names one. */
export type GamePlayer = {
  account: number[]; display_name: string | null; tag: number | null; ai: { kind: "house" | "model" | "net"; label: string } | null;
  result: "win" | "loss" | "draw"; delta: number | null;
};
/** A finished ranked game. */
export type Game = {
  id: number[]; format: "standard" | "highlander" | "commander"; finished_at: number; seconds: number; origin: string;
  arranged: "fill_in" | "carousel" | null; players: [GamePlayer, GamePlayer];
};
export type GameFilter = { format: Game["format"] | null; seats: "everyone" | "people" | "mixed" | "ai"; from: number; until: number };

/** The browser's clock when the suite began, in Unix seconds: the games lie in the last 30 days. */
export const NOW = Math.floor(Date.now() / 1000);
export const AI = { house: id(30), model: id(31) };
const HOUSE = { kind: "house", label: "Haus-KI · Expert" } as const;
const MODEL = { kind: "model", label: "Modell-KI" } as const;
type Who = { account: number[]; display_name: string | null; tag: number | null; ai: GamePlayer["ai"] };
export const WHO: Record<string, Who> = {
  erika: { account: ID.erika, display_name: "Erika", tag: 0x1a2b, ai: null },
  moritz: { account: ID.moritz, display_name: "Moritz", tag: 0x2b3c, ai: null },
  jonas: { account: ID.jonas, display_name: "Jonas", tag: 0x4d5e, ai: null },
  // an account without a display name yet: the end of its id names it
  nameless: { account: id(77), display_name: null, tag: null, ai: null },
  house: { account: AI.house, display_name: "Haus", tag: 0x0aa1, ai: HOUSE },
  model: { account: AI.model, display_name: "Modell", tag: 0x0aa2, ai: MODEL },
};

/** The game `n` hours ago between `first` and `second`; `won` the seat that won (0 a draw), each moving `delta` Elo. */
export const gameOf = (
  n: number, first: Who, second: Who, format: Game["format"], won: 0 | 1 | 2, delta: number, arranged: Game["arranged"] = null, seconds = 840,
): Game => ({
  id: id(0xa0 + n), format, finished_at: NOW - n * 3600, seconds, origin: "https://sun-court.example", arranged,
  players: [
    { ...first, result: won === 0 ? "draw" : won === 1 ? "win" : "loss", delta: won === 0 ? 0 : won === 1 ? delta : -delta },
    { ...second, result: won === 0 ? "draw" : won === 2 ? "win" : "loss", delta: won === 0 ? 0 : won === 2 ? delta : -delta },
  ],
});

/** The finished ranked games, newest first. */
export const GAMES = (): Game[] => [
  gameOf(1, WHO.erika, WHO.moritz, "standard", 1, 12),
  gameOf(2, WHO.house, WHO.erika, "highlander", 0, 0, "fill_in", 1210),
  gameOf(3, WHO.house, WHO.model, "standard", 2, 9, "carousel", 600),
  gameOf(4, WHO.moritz, WHO.nameless, "commander", 2, 8),
  gameOf(5, WHO.model, WHO.jonas, "commander", 1, 15, "fill_in"),
  gameOf(6, WHO.erika, WHO.jonas, "standard", 2, 11),
  gameOf(7, WHO.house, WHO.model, "highlander", 1, 7, "carousel"),
];

/** How many AI players a filter's seats keep: none for every game. */
const SEATS: Record<GameFilter["seats"], number | null> = { everyone: null, people: 0, mixed: 1, ai: 2 };

/** Whether Central takes the period: a real one of at most 366 days (GameFilter::valid). */
export const validPeriod = (f: GameFilter) => f.from >= 0 && f.until > f.from && f.until - f.from <= 366 * 86_400;

/** Today as Central counts it: days since 1970-01-01 in UTC. */
export const TODAY = Math.floor(NOW / 86_400);
/** The Monday of the week `day` is in (1970-01-01 was a Thursday). */
export const mondayOf = (day: number) => day - (((day + 3) % 7) + 7) % 7;

/** Central's statistics of the last `days` days (`admin::stats::Statistics`): counts only, and only of days in the period. */
export const STATISTICS = (days: number) => {
  const first = TODAY - days + 1;
  const within = <T extends { day: number }>(rows: T[]) => rows.filter((row) => row.day >= first);
  const week = mondayOf(TODAY);
  return {
    first_day: first,
    accounts: { people: 1234, ai: 7 },
    new_accounts: within([{ day: TODAY - 10, count: 5 }, { day: TODAY - 1, count: 2 }, { day: TODAY, count: 3 }]),
    games: within([
      { day: TODAY - 20, format: "highlander", finished: 5, void: 1, fill_in: 1, carousel: 0 },
      { day: TODAY - 1, format: "commander", finished: 10, void: 0, fill_in: 0, carousel: 0 },
      { day: TODAY, format: "standard", finished: 40, void: 2, fill_in: 6, carousel: 4 },
    ]),
    people_against_ai: { wins: 3, losses: 5, draws: 1 },
    leagues: [
      { format: "standard", league: "unranked", people: 12, ai: 0 },
      { format: "standard", league: "gold", people: 8, ai: 2 },
      { format: "commander", league: "diamond", people: 1, ai: 1 },
    ],
    hosts: [{ origin: "https://play.baylee.app", games: 45 }, { origin: "https://garden.example", games: 10 }],
    durations: [{ format: "standard", games: 40, median: 1260, p90: 2400 }],
    activity: within([{ day: TODAY - 1, daily: 13, weekly: 58 }, { day: TODAY, daily: 17, weekly: 61 }]),
    retention: [
      { cohort: week - 7, week: week - 7, accounts: 4 },
      { cohort: week - 7, week, accounts: 2 },
      { cohort: week, week, accounts: 3 },
    ],
    cohorts: [{ day: week - 7, count: 5 }, { day: week, count: 3 }],
  };
};

/** Central's country counts (`admin::countries`): by month, newest first, a count below five as `null`. */
export const COUNTRIES = () => {
  const now = new Date(NOW * 1000);
  const month = (back: number) => Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, 1) / 86_400_000;
  return [
    { month: month(0), country: "AT", event: "sign_in", count: null },
    { month: month(0), country: "DE", event: "registration", count: 14 },
    { month: month(0), country: "DE", event: "sign_in", count: 120 },
    { month: month(0), country: "US", event: "registration", count: null },
    { month: month(0), country: "ZZ", event: "sign_in", count: 7 },
    { month: month(1), country: "FR", event: "sign_in", count: 9 },
  ];
};

/** A page of games as Central answers it: by the filter or of one account, below the cursor, with where the next begins. */
function games(w: World, asked: Asked) {
  let found = w.games;
  if (asked.action === "games") {
    const f = asked.filter as GameFilter;
    if (w.gamesShort > 0) {
      // nothing among the matches Central read, and a next to go on below them
      w.gamesShort -= 1;
      return { answer: "games", games: [], next: id(0xee) };
    }
    const seats = SEATS[f.seats];
    found = found.filter((g) =>
      (f.format === null || g.format === f.format) && (seats === null || g.players.filter((p) => p.ai !== null).length === seats)
      && g.finished_at >= f.from && g.finished_at < f.until,
    );
  } else {
    found = found.filter((g) => g.players.some((p) => same(p.account, asked.account)));
  }
  const at = asked.before ? found.findIndex((g) => same(g.id, asked.before)) : -1;
  if (at >= 0) found = found.slice(at + 1);
  const page = found.slice(0, PAGE);
  return { answer: "games", games: page, next: found.length > PAGE ? page[PAGE - 1].id : null };
}

export type World = {
  accounts: Account[];
  gateways: Gateway[];
  events: Event[];
  reportTokens: ReportToken[];
  /** None: this Central keeps no legacy store (Central refuses the read). */
  legacy: Legacy | null;
  /** The reports' facets under "new": the open statuses and the new crashes; none where Central refuses. */
  reports: { statuses: [string, number][]; crashes: number } | null;
  /** The browser's account holds the role. */
  admin: boolean;
  /** Central counts the sign-in as older than 30 minutes; a sign-in once more makes it fresh. */
  stale: boolean;
  /** The account this browser's session is. */
  as: number[];
  /** Central no longer knows the session. */
  gone: boolean;
  /** How the next change ends instead: a status, an answer of another kind, or no answer after it was made. */
  next: number | "lost" | "other" | null;
  /** The AI players, as `AdminRequest::AiPlayers` lists them. */
  aiPlayers: unknown[];
  /** Their decks, ratings and prompts, and what a new one can be made from (`admin-ai-central.ts`). */
  ai: Desk;
  /** A read that is refused or unanswered instead, by its action. */
  failing: Record<string, number>;
  /** The assistant's settings, what Central says of its key and what its running service counts today (docs/website/assistant-settings.md §8); the key itself the stand-in keeps apart, as Central seals it. */
  assistant: { settings: AssistantSettings; key: { host: string | null; set_at: number | null; unreadable: boolean }; changed_at: number | null; usage?: AssistantUsage };
  /** The key the last save set, never answered back. */
  assistantKey: string | null;
  /** The finished ranked games, newest first (Central's admin::games). */
  games: Game[];
  /** How many of the next reads of every game answer a short page: nothing among the matches Central read, and a next. */
  gamesShort: number;
  /** The reads of games in flight now, and the most there ever were at once. */
  gamesFlying: number;
  gamesMost: number;
  /** The periods the statistics were asked for, in days, in order. */
  statsAsked: number[];
  /** What Central answers for a period of `days` days. */
  statistics: (days: number) => unknown;
  /** The country counts Central answers (`admin::countries`). */
  countries: unknown[];
};

export type AssistantTier = { offered: boolean; effort: "low" | "medium" | "high" | null; max_tokens: number; within_secs: number };
export type AssistantSettings = {
  enabled: boolean; api: "deep_seek" | "gemini" | "open_ai" | "anthropic" | "compatible"; base_url: string; model: string; provider: string;
  tiers: AssistantTier[]; daily_per_account: number; running: number; daily_all: number;
};

/** What the running service says of the day: whether players are offered the assistant now, whether the provider rests, and the day's counts. */
export type AssistantUsage = { offered: boolean; resting: boolean; today: number; accounts: number; running: number };

/** Central's defaults (migration 000059), on a service that counted nothing yet. */
export const ASSISTANT = (): World["assistant"] => ({
  settings: {
    enabled: false, api: "deep_seek", base_url: "https://api.deepseek.com/v1", model: "deepseek-flash", provider: "DeepSeek",
    tiers: [
      { offered: true, effort: "low", max_tokens: 2048, within_secs: 20 },
      { offered: true, effort: "medium", max_tokens: 4096, within_secs: 45 },
      { offered: true, effort: "high", max_tokens: 8192, within_secs: 90 },
    ],
    daily_per_account: 30, running: 8, daily_all: 2000,
  },
  key: { host: null, set_at: null, unreadable: false },
  changed_at: null,
  usage: { offered: false, resting: false, today: 0, accounts: 0, running: 0 },
});

export const world = (more: Partial<World> = {}): World => ({
  accounts: ACCOUNTS(), gateways: GATEWAYS(), events: EVENTS(), reportTokens: REPORT_TOKENS(), legacy: LEGACY(),
  reports: { statuses: [["new", 4], ["triaged", 2], ["in_progress", 1], ["resolved", 9]], crashes: 2 },
  admin: true, stale: false, as: OWN, gone: false, next: null, failing: {}, aiPlayers: [], ai: desk(), assistant: ASSISTANT(), assistantKey: null,
  games: GAMES(), gamesShort: 0, gamesFlying: 0, gamesMost: 0, statsAsked: [], statistics: STATISTICS, countries: COUNTRIES(), ...more,
});

export type Asked = {
  action?: string; query?: string | null; before?: number[] | null; account?: number[] | null; admin?: boolean;
  tag?: number; gateway?: number[]; enabled?: boolean; verified?: boolean; token?: number[]; state?: string | null; filter?: unknown;
  name?: string; scopes?: Right[]; days?: number;
  settings?: AssistantSettings; key?: { key: "keep" | "set" | "remove"; value?: string };
  /** One request about how an AI plays. */
  request?: AiAsked;
};
export type Body = { operation?: string; request?: Asked; identity?: unknown } & Record<string, unknown>;

const same = (a: number[] | null | undefined, b: number[] | null | undefined) =>
  a !== null && a !== undefined && b !== null && b !== undefined && a.length === b.length && a.every((v, i) => v === b[i]);

type Answer = (value: unknown) => Promise<void>;

/** A facet's counts as Central writes them. */
const counts = (list: [string, number][]) => list.map(([value, count]) => ({ value, count }));

function named(w: World, events: Event[]) {
  const accounts = new Map<string, { id: number[]; display_name: string | null; tag: number | null }>();
  const gateways = new Map<string, { id: number[]; name: string; origin: string }>();
  for (const event of events) {
    for (const who of [event.actor, event.account]) {
      const one = w.accounts.find(({ row }) => same(row.id, who));
      if (one) accounts.set(hex(one.row.id), { id: one.row.id, display_name: one.row.display_name, tag: one.row.tag });
    }
    const gateway = w.gateways.find((g) => same(g.id, event.gateway));
    if (gateway) gateways.set(hex(gateway.id), { id: gateway.id, name: gateway.metadata.name, origin: gateway.origin });
  }
  return { accounts: [...accounts.values()], gateways: [...gateways.values()] };
}

const rowOf = (g: Gateway) => {
  const { tokens: _, ...row } = g;
  return row;
};

function overview(w: World) {
  const live = w.gateways.flatMap((g) => g.tokens).filter((t) => t.revoked_at === null && t.expires_at > Date.now() / 1000).length;
  const counted = w.gateways.filter((g) => !g.official);
  const enrolled = w.accounts.filter(({ row }) => row.state !== "pending");
  return {
    accounts: enrolled.length, accounts_week: 2, moved: enrolled.filter(({ row }) => row.source === "legacy").length,
    admins: w.accounts.filter(({ row }) => row.admin).length,
    pending: counted.filter((g) => g.state === "pending").length, approved: counted.filter((g) => g.state === "approved").length,
    disabled: counted.filter((g) => g.state === "disabled").length, online: counted.filter((g) => g.online).length, live_tokens: live,
  };
}

/** A change, as Central's store makes or refuses it; `answer` for the one that answers with what it made. */
function change(w: World, asked: Asked, answer: Answer, done: (other: boolean) => Promise<void>, refused: (status: number) => Promise<void>, abort: () => Promise<void>) {
  const next = w.next;
  w.next = null;
  if (typeof next === "number") return refused(next);
  if (w.stale) return refused(401);
  let made = false;
  switch (asked.action) {
    case "set_admin": {
      const one = w.accounts.find(({ row }) => same(row.id, asked.account));
      if (asked.admin === false && same(asked.account, w.as)) return refused(401);
      if (!one || (asked.admin && one.row.state === "pending")) return refused(401);
      one.row.admin = asked.admin === true;
      made = true;
      break;
    }
    case "set_tag": {
      const one = w.accounts.find(({ row }) => same(row.id, asked.account));
      const tag = asked.tag ?? 0;
      if (tag < 1 || tag > 0x7fffffff || !one || one.row.state === "pending") return refused(401);
      if (one.row.tag === tag) break;
      if (w.accounts.some(({ row }) => row.tag === tag) || one.chat) return refused(409);
      one.row.tag = tag;
      made = true;
      break;
    }
    case "set_gateway_approval": {
      const one = w.gateways.find((g) => same(g.id, asked.gateway));
      if (!one) return refused(401);
      one.state = asked.enabled ? "approved" : "disabled";
      if (!asked.enabled) one.ranked_hosting = "unverified";
      made = true;
      break;
    }
    case "set_ranked_verification": {
      const one = w.gateways.find((g) => same(g.id, asked.gateway));
      if (!one) return refused(401);
      if (asked.verified && one.state !== "approved") return refused(409);
      one.ranked_hosting = asked.verified ? "verified" : "unverified";
      made = true;
      break;
    }
    case "revoke_gateway_token": {
      const gateway = w.gateways.find((g) => g.tokens.some((t) => same(t.id, asked.token)));
      const token = gateway?.tokens.find((t) => same(t.id, asked.token));
      if (!gateway || !token) return refused(401);
      if (token.revoked_at === null) {
        token.revoked_at = THEN;
        gateway.live_tokens = Math.max(0, gateway.live_tokens - 1);
      }
      made = true;
      break;
    }
    case "create_report_token": {
      const issued = reportTokenOf(9, asked.name ?? "", { scopes: asked.scopes ?? [] });
      w.reportTokens.unshift(issued);
      if (next === "lost") return abort();
      if (next === "other") return done(true);
      return answer({ answer: "report_token_created", id: issued.id, token: SECRET, expires_at: FAR });
    }
    case "revoke_report_token": {
      const token = w.reportTokens.find((t) => same(t.id, asked.token));
      if (!token) return refused(401);
      Object.assign(token, { revoked_at: THEN, revoked_by: w.as, revoked_by_name: "Chef", revoked_by_tag: 0x0c4e });
      made = true;
      break;
    }
    case "ai": {
      const came = changeAi(w.ai, w.aiPlayers as Player[], asked.request ?? {}, w.as);
      if (typeof came === "number") return refused(came);
      if (came !== null) return next === "lost" ? abort() : answer({ answer: "ai", reply: came.answer });
      made = true;
      break;
    }
    case "set_ai_player": {
      const player = (w.aiPlayers as (Player & { settings: unknown; display_name: unknown })[]).find((one) => same(one.account, asked.account));
      if (!player) return refused(401);
      player.settings = asked.settings;
      player.display_name = (asked.settings as unknown as { display_name: string }).display_name;
      made = true;
      break;
    }
    case "remove_ai_player": {
      const at = (w.aiPlayers as Player[]).findIndex((one) => same(one.account, asked.account));
      if (at < 0) return refused(401);
      w.aiPlayers.splice(at, 1);
      made = true;
      break;
    }
    case "set_ai_enabled": {
      const player = (w.aiPlayers as Player[]).find((one) => same(one.account, asked.account));
      if (!player) return refused(401);
      if (asked.enabled && !playable(w.ai, asked.account)) return refused(409);
      player.enabled = asked.enabled === true;
      made = true;
      break;
    }
    case "set_assistant_settings": {
      // as central-postgres accounts/assistant.rs: the key is bound to the
      // address's host with its port, and optional (on without one is saved)
      const settings = asked.settings;
      if (!settings || !asked.key) return refused(401);
      const host = new URL(settings.base_url).host;
      const key = { ...w.assistant.key };
      if (asked.key.key === "set") {
        Object.assign(key, { host, set_at: THEN, unreadable: false });
        w.assistantKey = asked.key.value ?? null;
      } else if (asked.key.key === "remove") {
        Object.assign(key, { host: null, set_at: null, unreadable: false });
        w.assistantKey = null;
      } else if (key.host !== null && key.host !== host) {
        return refused(401);
      }
      // the running service takes a save at once: offered where it is on, and no longer resting
      const usage = w.assistant.usage && { ...w.assistant.usage, offered: settings.enabled, resting: false };
      w.assistant = { settings, key, changed_at: THEN, ...(usage ? { usage } : {}) };
      made = true;
      break;
    }
    default:
      return refused(401);
  }
  // made, and its answer lost on the way, or of another kind
  if (next === "lost" && made) return abort();
  return done(next === "other");
}

/** What Central answers an administrator. */
function admin(w: World, asked: Asked, answer: Answer, done: (other: boolean) => Promise<void>, refused: (status: number) => Promise<void>, abort: () => Promise<void>) {
  if (!w.admin) return refused(401);
  const failing = w.failing[asked.action ?? ""];
  if (failing !== undefined) return failing === 0 ? abort() : refused(failing);
  switch (asked.action) {
    case "accounts": {
      const query = asked.query?.trim().toLowerCase() ?? null;
      let found = w.accounts.filter(({ row }) => {
        if (query === null) return true;
        if (query.startsWith("#")) return row.tag === Number.parseInt(query.slice(1), 16);
        return row.username.includes(query) || (row.display_name ?? "").toLowerCase().includes(query);
      });
      if (asked.before) found = found.slice(found.findIndex(({ row }) => same(asked.before, row.id)) + 1);
      return answer({ answer: "accounts", accounts: found.slice(0, PAGE).map(({ row }) => row), more: found.length > PAGE });
    }
    case "account": {
      const one = w.accounts.find(({ row }) => same(asked.account, row.id));
      if (!one) return refused(401);
      const gateways = w.gateways.filter((g) => same(g.owner, one.row.id)).map((g) => ({ id: g.id, origin: g.origin, approved: g.state === "approved" }));
      const audit = w.events.filter((e) => same(e.account, one.row.id) || same(e.actor, one.row.id));
      return answer({ answer: "account", account: one.row, recovery: one.recovery, gateways, audit });
    }
    case "overview":
      return answer({ answer: "overview", overview: overview(w) });
    case "gateways": {
      let found = w.gateways.filter((g) => asked.state === null || asked.state === undefined || g.state === asked.state);
      if (asked.before) found = found.slice(found.findIndex((g) => same(asked.before, g.id)) + 1);
      return answer({ answer: "gateways", gateways: found.slice(0, PAGE).map(rowOf), more: found.length > PAGE });
    }
    case "gateway": {
      const one = w.gateways.find((g) => same(asked.gateway, g.id));
      if (!one) return refused(401);
      return answer({ answer: "gateway", gateway: rowOf(one), tokens: one.tokens });
    }
    case "audit": {
      let found = w.events.filter((e) => !asked.account || same(e.account, asked.account));
      if (asked.before) found = found.slice(found.findIndex((e) => same(asked.before, e.id)) + 1);
      const page = found.slice(0, PAGE);
      return answer({ answer: "audit", events: page, more: found.length > PAGE, ...named(w, page) });
    }
    case "legacy_accounts":
      if (w.legacy === null) return refused(401);
      return answer({ answer: "legacy_accounts", store: w.legacy });
    case "report_facets": {
      if (w.reports === null) return refused(401);
      return answer({
        answer: "report_facets",
        facets: {
          statuses: counts(w.reports.statuses), kinds: counts([["bug", 1], ["crash", w.reports.crashes]]), priorities: [], assignees: [],
          labels: [], gateways: [], channels: [], reporters: [], total: 4,
        },
      });
    }
    case "registration":
      return answer({ answer: "registration", open: true, changed_at: null });
    case "report_tokens":
      return answer({ answer: "report_tokens", tokens: w.reportTokens });
    case "ai_players":
      return answer({ answer: "ai_players", players: w.aiPlayers });
    case "ai_settings":
      return answer({
        answer: "ai_settings",
        settings: { fill_in: true, fill_in_after: 60, drain_minutes: 120, global_seats: 8, host_reserve: 2, carousel_games: 0, carousel_daily: 0 },
        changed_at: null,
      });
    case "ai_runner_tokens":
      return answer({ answer: "ai_runner_tokens", tokens: [] });
    case "games":
      if (!validPeriod(asked.filter as GameFilter)) return refused(401);
      return answer(games(w, asked));
    case "account_games":
      return answer(games(w, asked));
    case "statistics": {
      const days = asked.days as number;
      if (!Number.isInteger(days) || days < 1 || days > 366) return refused(401);
      w.statsAsked.push(days);
      return answer({ answer: "statistics", statistics: w.statistics(days) });
    }
    case "countries":
      return answer({ answer: "countries", counts: w.countries });
    case "assistant_settings":
      return answer({ answer: "assistant_settings", ...w.assistant });
    case "ai": {
      const read = readAi(w.ai, w.aiPlayers as Player[], asked.request ?? {});
      if (read !== null) return answer({ answer: "ai", reply: read });
      return change(w, asked, answer, done, refused, abort);
    }
    case "ai_drafts":
      return answer({ answer: "ai_drafts", reply: drafted(w.ai, (asked.request ?? {}) as Record<string, unknown>) });
    case "set_ai_enabled":
    case "set_ai_player":
    case "remove_ai_player":
    case "set_assistant_settings":
      return change(w, asked, answer, done, refused, abort);
    case "set_admin":
    case "set_tag":
    case "set_gateway_approval":
    case "set_ranked_verification":
    case "revoke_gateway_token":
    case "create_report_token":
    case "revoke_report_token":
      return change(w, asked, answer, done, refused, abort);
    default:
      return refused(401);
  }
}

/** How many requests of one address Central answers at a time; one more is refused as busy (`IN_FLIGHT`, central-http's browser.rs). */
const IN_FLIGHT = 4;
/** How long the stand-in holds an answer, in milliseconds: requests a page sends at once are in flight together, as against a real Central. */
const HELD = 20;

function central(seen: Body[], w: World) {
  let flying = 0;
  return async (route: Route) => {
    const request = route.request();
    expect(request.headers()["x-baylee-central"]).toBe("1");
    // nothing typed or shown travels in an address
    expect(new URL(request.url()).search).toBe("");
    const body = JSON.parse(request.postData() ?? "{}") as Body;
    seen.push(body);
    if (flying >= IN_FLIGHT) return route.fulfill({ status: 429, body: "busy\n" });
    flying += 1;
    const game = body.operation === "admin" && ["games", "account_games"].includes(body.request?.action ?? "");
    if (game) {
      w.gamesFlying += 1;
      w.gamesMost = Math.max(w.gamesMost, w.gamesFlying);
    }
    try {
      await new Promise((resolve) => setTimeout(resolve, HELD));
      await answered(route, body, w);
    } finally {
      flying -= 1;
      if (game) w.gamesFlying -= 1;
    }
  };
}

/** What Central answers `body`. */
function answered(route: Route, body: Body, w: World) {
  const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
  const refused = (status: number) => route.fulfill({ status, body: "account request rejected\n" });
  if (w.gone) return refused(401);
  const now = Math.floor(Date.now() / 1000);
  switch (body.operation) {
    case "account_summary":
      return json({
        result: "account_summary", identity: { account: w.as, epoch: 1 }, username: "chef", display_name: "Chef", tag: 0x0c4e,
        source: "registered", recovery: true, admin: w.admin, signed_in_at: w.stale ? now - 3600 : now - 60, expires_at: FAR,
      });
    case "admin":
      return admin(
        w, body.request ?? {}, (value) => json({ result: "admin", answer: value }),
        (other) => json(other ? { result: "renewed", expires_at: FAR } : { result: "done" }), refused, () => route.abort(),
      );
    case "login_start":
      return json({ result: "login_challenge", attempt: Array(32).fill(7), message: Array.from({ length: 320 }, (_, i) => (i * 37) % 251) });
    case "login_finish":
      // a sign-in once more: the session's password is fresh again
      w.stale = false;
      return json({
        result: "browser_session", identity: { account: w.as, epoch: 1 }, username: "chef",
        wrapped_master: Array(73).fill(9), expires_at: FAR,
      });
    default:
      return refused(401);
  }
}

/** The sign-in once more, canned: the stand-in's OPAQUE answers are none. */
const WORKER = `
self.addEventListener("message", (event) => {
  const m = JSON.parse(event.data);
  const ok = (value) => self.postMessage(JSON.stringify({ id: m.id, ok: value }));
  switch (m.op) {
    case "login_start": return ok({ message: Array(96).fill(1) });
    case "login_finish": return ok({ message: Array(64).fill(2) });
    default: return self.postMessage(JSON.stringify({ id: m.id, error: "failed" }));
  }
});`;

export type Opened = { seen: Body[]; problems: string[] };

/** Opens `path` signed in, against the stand-in `w`. */
export async function open(page: Page, w: World, path: string): Promise<Opened> {
  const seen: Body[] = [];
  const problems: string[] = [];
  page.on("pageerror", (error) => problems.push(error.message));
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("seeded")) {
      sessionStorage.setItem("seeded", "1");
      localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 }));
    }
  });
  await page.route("**/api/v1", central(seen, w));
  await page.route("**/assets/crypto-worker.*.js", (route) => route.fulfill({ contentType: "text/javascript", body: WORKER }));
  await page.goto(path);
  await expect(page.locator("html")).toHaveAttribute("data-islands", "ready");
  return { seen, problems };
}

/** The administration's requests since `from`. */
/** The administration's requests since `from`, without the AI players' list that every page naming accounts reads once to mark theirs. */
export const asked = (seen: Body[], from = 0) =>
  seen
    .slice(from)
    .filter((body) => body.operation === "admin" && body.request?.action !== "ai_players")
    .map((body) => body.request);
/** The operations since `from`. */
export const operations = (seen: Body[], from: number) => seen.slice(from).map((body) => body.operation);
/** The changes since `from`. */
export const changes = (seen: Body[], from = 0) =>
  asked(seen, from).filter((r) =>
    ["set_admin", "set_tag", "set_gateway_approval", "set_ranked_verification", "revoke_gateway_token", "create_report_token", "revoke_report_token", "set_assistant_settings"].includes(r?.action ?? ""),
  );

/** The changes of how an AI plays since `from`, as they were asked for. */
export const changesAi = (seen: Body[], from = 0) =>
  asked(seen, from)
    .filter((r) => r?.action === "ai")
    .map((r) => r?.request)
    .filter((r) => !["setups", "history", "choices", "template", "standing", "deck"].includes(r?.action ?? ""))
    // the leagues' board is read with every list
    .filter((r) => !(r?.action === "league" && r?.ask === "board"));

export const button = (scope: Page | Locator, name: string) => scope.getByRole("button", { name, exact: true });

/** The page as it stands passes the checks every page passes: axe in both schemes, the targets, 320 px. */
export async function sound(page: Page) {
  expect(await schemes(page)).toEqual([]);
  expect(await targets(page)).toEqual([]);
  expect(await narrow(page)).toBe(0);
}

/** Tab leads through `stops` in this order, starting behind `from`. */
export async function tabs(page: Page, from: Locator, stops: Locator[]) {
  await from.focus();
  for (const stop of stops) {
    await page.keyboard.press("Tab");
    await expect(stop).toBeFocused();
  }
}

/** The administration's rubrics in the area's navigation, in their order: the way back to the account, then its pages by what they are for. */
export const NAV = ["Your account", "Overview", "Statistics", "Audit log", "Accounts", "Ranked games", "Reset a login", "Legacy accounts", "Reported pictures", "Gateways", "AI players", "Assistant", "Reports", "Feedback tokens"];
/** Where each of them leads, in the same order. */
export const NAV_PATHS = [
  "/en/account", "/en/account/admin/overview", "/en/account/admin/stats", "/en/account/admin/audit", "/en/account/admin/users", "/en/account/admin/games", "/en/account/admin", "/en/account/admin/legacy",
  "/en/account/admin/pictures", "/en/account/admin/gateways", "/en/account/admin/ai", "/en/account/admin/assistant", "/en/account/admin/feedback", "/en/account/admin/feedback-tokens",
];
/** The area's navigation where it shows the administration's rubrics, which only an administrator's does: the page holds them for everyone, and the style sheet shows them once Central said who asks. */
export const nav = (page: Page) => page.locator(".frame-nav").filter({ has: page.locator(".frame-admin:visible") });
