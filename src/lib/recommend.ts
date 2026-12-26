import type { Game, SearchHit } from "./api";

const key = (s:string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
const positive = (g:Game) => !g.hidden && g.status !== "dropped" && (g.rating ?? 3) >= 3;

// Cap each signal so a long idle game can't dominate the library.
export function preference(g:Game, now:number) {
  if (!positive(g)) return 0;
  const recent = g.last_played ? 3 / (1 + Math.max(0, now - g.last_played) / (30 * 86400)) : 0;
  return (g.favorite ? 6 : 0) + 3 * ((g.rating ?? 3) - 3)
    + (g.status === "completed" ? 3 : g.status === "playing" ? 2 : 0)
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
  const picks = games.filter(g => positive(g) && g.installed && g.status !== "completed").map(game => {
    let score = game.status === "backlog" ? 6 : !game.playtime ? 4 : game.status === "playing" ? 2 : 0;
    let reason = game.status === "backlog" ? "On your backlog" : !game.playtime ? "Unplayed" : "Pick up again";
    let strongest = 0;
    for (const [kind,name,factor] of traits(game)) {
      const seed = examples.get(kind + "/" + name.toLowerCase())?.find(s => s.game.id !== game.id);
      if (!seed) continue;
      const value = seed.weight * factor;
      score += value / 4;
      if (value > strongest) {
        strongest = value;
        reason = (kind === "studio" ? "Same studio as " : name + " like ") + seed.game.title;
      }
    }
    return {game,score,reason};
  }).sort((a,b) => b.score-a.score || a.game.playtime-b.game.playtime);
  return { seeds:seeds.filter(s => s.game.steam_appid).slice(0,3), picks };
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
