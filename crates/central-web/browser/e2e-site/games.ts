// What Central tells of a player's finished ranked games
// (`Request::PlayerGames`), synthetic, for the page that lists them.

/** The most games in one answer (`central_api::games::GAMES_PAGE`). */
export const GAMES_PAGE = 25;

type Opponent = "unnamed" | { person: { name: string; tag: number } } | { ai: { name: string; tag: number; badge: { kind: string; label: string } } };
type Game = { day: number; format: string; season: string; result: string; delta: number; elo: number; opponent: Opponent };
type Cursor = { day: number; left: number };

const DAY = 20_810; // 23 December 2026
const FORMATS = ["commander", "standard", "highlander"];
const RESULTS = ["won", "lost", "won", "drawn"];
const OPPONENTS: Opponent[] = [
  { person: { name: "Mara", tag: 0x0c4d } },
  "unnamed",
  { ai: { name: "Quarzwächterin", tag: 0x0a11, badge: { kind: "house", label: "House AI · Expert" } } },
  // the longest name Central takes, in its widest letters
  { person: { name: "W".repeat(24), tag: 0x01ab_cdef } },
];

const at = <T>(all: T[], index: number): T => all[index % all.length] as T;

/** `count` games, the newest first, three of them on one day. */
export function games(count: number): Game[] {
  let elo = 1712;
  return Array.from({ length: count }, (_, index) => {
    const result = at(RESULTS, index);
    const delta = result === "won" ? 12 : result === "lost" ? -9 : 0;
    const game = {
      day: DAY - Math.floor(index / 3), format: at(FORMATS, index), season: index < 40 ? "Winter 2026" : "Herbst 2026",
      result, delta, elo, opponent: at(OPPONENTS, index),
    };
    elo -= delta;
    return game;
  });
}

/** The page of `all` that begins at `after`, cut as Central cuts it. */
export function page(all: Game[], after: Cursor | null): { games: Game[]; next: Cursor | null } {
  const rest = after ? all.filter((game, index) => game.day < after.day || (game.day === after.day && earlier(all, index) < after.left)) : all;
  const cut = rest.slice(0, GAMES_PAGE);
  const last = cut.at(-1);
  if (rest.length <= GAMES_PAGE || !last) return { games: cut, next: null };
  return { games: cut, next: { day: last.day, left: earlier(all, all.indexOf(last)) } };
}

/** How many games of the same day are older than the one at `index`. */
const earlier = (all: Game[], index: number): number => all.slice(index + 1).filter((game) => game.day === all[index]?.day).length;
