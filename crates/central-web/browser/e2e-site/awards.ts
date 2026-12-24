// What Central tells of a player's awards (`Request::OwnAwards` and
// `Request::PlayerAwards`), synthetic, for the pages that draw them.

/** A new account: nothing earned and nothing to come. */
export const NO_AWARDS = { season: null, best_rank: null, standings: [], distinctions: [], medals: [] };

const SEASON = Array(16).fill(7) as number[];
const EARLIER = Array(16).fill(6) as number[];

const rank = (league: string, division: number | null) => ({ league, division, champion_place: null });

const standing = (format: string, track: string, held: ReturnType<typeof rank>, elo: number, games: number) => ({
  career: { games, wins: Math.ceil(games * 0.6), losses: Math.floor(games * 0.4), draws: 0 },
  placement_games: Math.min(games, 10), format, track, deck: track === "deck" ? Array(32).fill(3) : null, elo, games,
  wins: Math.ceil(games * 0.6), losses: Math.floor(games * 0.4), draws: 0, rank: held,
});

const honour = (kind: string, format: string, season: number[], held: ReturnType<typeof rank>) =>
  ({ kind, format, track: "player", season, rank: held });

const medal = (kind: string, count: number, tier: string | null, next: number | null) => ({ kind, count, tier, next });

/** A player who has a bit of everything, in the order Central sends. */
export const AWARDS = {
  season: { id: SEASON, name: "Winter 2026", starts: 1_796_083_200, ends: null },
  best_rank: rank("gold", 2),
  standings: [
    standing("commander", "player", rank("gold", 2), 1712, 41),
    standing("standard", "player", rank("silver", 1), 1584, 28),
    standing("highlander", "player", rank("unranked", null), 1500, 4),
  ],
  distinctions: [
    honour("peak", "commander", SEASON, rank("platinum", 4)),
    honour("season_finish", "commander", EARLIER, rank("gold", 1)),
    honour("season_finish", "standard", EARLIER, rank("silver", 3)),
  ],
  medals: [
    medal("weekly", 30, "platinum", 52),
    medal("daily", 24, "silver", 30),
    medal("tactician", 12, "silver", 20),
    medal("regular", 5, "silver", 12),
    medal("first_try", 0, null, 1),
    medal("tower_pathfinder", 264, "obsidian", null),
    medal("echoes_victories", 31, "silver", 50),
    medal("echoes_ascents", 2, "bronze", 3),
    medal("tower_summit", 1, "bronze", 4),
    medal("echoes_unbroken", 0, null, 1),
    medal("tower_unbroken", 0, null, 1),
    medal("advent", 2, "silver", 3),
    medal("bug_hunter", 12, null, null),
    medal("recruiter", 0, null, 1),
  ],
};
