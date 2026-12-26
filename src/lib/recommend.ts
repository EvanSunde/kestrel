import type { Game, SearchHit } from "./api";

// Keep derived progress out of saved game edits. Only completion and an
// explicit drop need to survive a restart independently of session history.
export const inactiveAfter = 30 * 86400;
export function progress(g: Game, now: number, running = false) {
  if (g.status === "completed") return "completed";
  if (running) return "playing";
  if (g.status === "dropped" || (!g.installed && (g.playtime > 0 || g.last_played))) return "dropped";
  if (g.last_played && now - g.last_played < inactiveAfter) return "playing";
  return "backlog";
}

export function recentGames(games: Game[]) {
  return games.filter(g => g.installed && !g.hidden && g.last_played)
    .sort((a,b) => b.last_played! - a.last_played!);
}

const key = (s:string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
const positive = (g:Game, now:number) => !g.hidden && progress(g,now) !== "dropped" && (g.rating ?? 3) >= 3;

// Cap each signal so a long idle game can't dominate the library.
export function preference(g:Game, now:number) {
  if (!positive(g,now)) return 0;
  const recent = g.last_played ? 3 / (1 + Math.max(0, now - g.last_played) / (30 * 86400)) : 0;
  return (g.favorite ? 6 : 0) + 3 * ((g.rating ?? 3) - 3)
    + (g.status === "completed" ? 3 : progress(g,now) === "playing" ? 2 : 0)
    + Math.min(4, Math.log2(1 + g.playtime / 3600))
    + Math.min(3, Math.log2(1 + g.play_count)) + recent;
}

function traits(g:Game): [string,string,number][] {
  const items: [string,string,number][] = g.genres.map(name => ["genre",name,1]);
  if (g.developer) items.push(["studio",g.developer,1.8]);
  for (const tag of g.tags) {
    if (!/^(single-player|multi-player|full controller support|steam .*)$/i.test(tag)) items.push(["tag",tag,0.6]);
  }
  return items;
}

export type Seed = { game:Game; weight:number };
export function profile(games:Game[], now = Date.now()/1000) {
  const frequencies = new Map<string,number>();
  for (const g of games) {
    if (!g.hidden) for (const [kind,name] of traits(g)) {
      const id = kind + "/" + name.toLowerCase();
      frequencies.set(id,(frequencies.get(id) ?? 0) + 1);
    }
  }
  const seeds = games.map(game => ({game, weight:preference(game,now)})).filter(s => s.weight > 0).sort((a,b) => b.weight-a.weight);
  // Retain the two strongest examples for each trait to avoid self-recommendations.
  const examples = new Map<string, Seed[]>();
  for (const seed of seeds) {
    for (const [kind, name] of traits(seed.game)) {
      const id = kind + "/" + name.toLowerCase();
      const list = examples.get(id) ?? [];
      if (list.length < 2) { list.push(seed); examples.set(id,list); }
    }
  }
  const picks = games.filter(g => positive(g,now) && g.installed && g.status !== "completed").map(game => {
    const fresh = !game.last_played && !game.playtime;
    let score = fresh ? (game.status === "backlog" ? 9 : 8) : progress(game,now) === "backlog" ? 5 : 0;
    let reason = fresh ? "You haven’t tried this one yet" : progress(game,now) === "backlog" ? "Worth another look from your backlog" : "Continue where you left off";
    let strongest = 0;
    for (const [kind,name,factor] of traits(game)) {
      const id = kind + "/" + name.toLowerCase();
      const related = examples.get(id)?.filter(s => s.game.id !== game.id);
      if (!related?.length) continue;
      const seed = related[0];
      const specificity = Math.log2(1 + games.length / (frequencies.get(id) ?? 1));
      const value = (seed.weight + (related[1]?.weight ?? 0) * 0.35) * factor * specificity;
      score += value / 10;
      if (value > strongest) {
        strongest = value;
        reason = kind === "studio" ? "From the makers of " + seed.game.title :
          name + " · Like " + seed.game.title;
      }
    }
    return {game,score,reason};
  }).sort((a,b) => b.score-a.score || a.game.playtime-b.game.playtime);
  const used = new Set<number>();
  const store = seeds.filter(({game}) => {
    if (!game.steam_appid || used.has(game.steam_appid)) return false;
    used.add(game.steam_appid);
    return true;
  });
  return { seeds:store.slice(0,3), picks };
}

export function combine(games:Game[], groups:{seed?:Seed; hits:SearchHit[]}[]) {
  const titles = new Set(games.map(g => key(g.title)));
  const ids = new Set(games.map(g => String(g.steam_appid)));
  const found = new Map<string,{hit:SearchHit; reasons:string[]; score:number}>();
  for (const {seed,hits} of groups) {
    hits.forEach((hit,index) => {
      if (ids.has(hit.id) || titles.has(key(hit.name))) return;
      const item = found.get(hit.id) ?? {hit, reasons:[], score:0};
      if (seed && !item.reasons.includes(seed.game.title)) item.reasons.push(seed.game.title);
      item.score += (seed?.weight ?? 1) / (1 + index / 6);
      found.set(hit.id,item);
    });
  }
  return [...found.values()].sort((a,b) => b.score-a.score);
}
