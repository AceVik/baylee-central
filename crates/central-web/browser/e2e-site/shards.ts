// Mean seconds per spec in three loaded runs, summed by
// project (Playwright's JSON reporter, results[].duration in ms).
// These are weights only. Playwright still discovers the tests.
const seconds: Record<string, [desktop: number, phone?: number]> = {
  "account": [51],
  "admin": [50],
  "admin-ai": [18],
  "admin-ai-league": [18],
  "admin-ai-player": [88],
  "admin-assistant": [27],
  "admin-audit": [14],
  "admin-games": [13],
  "admin-gateways": [21],
  "admin-overview": [51],
  "admin-stats": [19],
  "admin-tokens": [18],
  "admin-users": [47],
  "album": [102],
  "authorize": [180, 88],
  "authorize-page": [86, 44],
  "awards": [46, 17],
  "bimi": [6],
  "calendar": [11],
  "chat": [68, 50],
  "devices": [6],
  "dialogs": [44, 37],
  "echoes-export": [13],
  "email": [84],
  "feedback": [40],
  "feedback-report": [31],
  "games": [22, 11],
  "impressum": [5],
  "languages": [44],
  "modules": [8],
  "password": [9],
  "picture": [43],
  "pwa": [20, 14],
  "ranked": [55, 51],
  "recovery": [122, 76],
  "reset": [133],
  "security": [28, 21],
  "site": [264, 163],
  "strip": [22, 6],
  "theme": [14, 15],
};

const SHARDS = 4;

/** Give the next longest file to the lightest shard. Keep new files
 * on the first shard until we have a measurement for them. */
export function otherShards(project: "desktop" | "phone"): RegExp[] {
  const requested = process.env.CENTRAL_WEB_SHARD;
  if (requested === undefined) return [];
  const shard = Number(requested);
  if (!Number.isInteger(shard) || shard < 1 || shard > SHARDS) throw new Error("Invalid CENTRAL_WEB_SHARD");

  const files = Object.entries(seconds).flatMap(([name, durations]) =>
    durations.map((duration, index) => ({ name, duration: duration ?? 0, project: index === 0 ? "desktop" : "phone" })),
  );
  const totals = Array<number>(SHARDS).fill(0);
  const names: string[] = [];
  for (const file of files.sort((a, b) => b.duration - a.duration)) {
    const lightest = totals.indexOf(Math.min(...totals));
    totals[lightest] += file.duration;
    if (file.project !== project) continue;
    if (!/^[a-z0-9-]+$/.test(file.name)) throw new Error("Invalid spec name");
    if (shard === 1 ? lightest !== 0 : lightest === shard - 1) names.push(file.name);
  }
  const members = `/e2e-site/(?:${names.join("|")})\\.spec\\.ts$`;
  return [new RegExp(shard === 1 ? members : `^(?!.*${members})`)];
}
