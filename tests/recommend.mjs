import { test } from "node:test";
import assert from "node:assert/strict";
import { profile, combine, preference, progress, recentGames } from "../src/lib/recommend.ts";

const now = 1800000000;
const game = (id, fields = {}) => ({
  id, title:"Title " + id, steam_appid:id, playtime:0, play_count:0,
  genres:[], tags:[], developer:"", status:"none", installed:true, ...fields
});

test("cold start puts backlog first and excludes unwanted titles", () => {
  const {picks, seeds} = profile([
    game(1), game(2,{status:"backlog"}), game(3,{hidden:true}), game(4,{rating:1}),
    game(5,{status:"dropped",favorite:true}), game(6,{installed:false}), game(7,{status:"completed"})
  ],now);
  assert.deepEqual(picks.map(p=>p.game.id),[2,1]);
  assert.deepEqual(seeds.map(s=>s.game.id),[7]);
});

test("recent repeat plays and ratings influence suggestions", () => {
  const recent = game(1,{playtime:3600,play_count:3,last_played:now,genres:["Strategy"]});
  const older = game(2,{playtime:3600,play_count:1,last_played:now-86400*90,genres:["Sports"]});
  const library = [recent,older,game(3,{genres:["Sports"]}),game(4,{genres:["Strategy"]})];
  assert.ok(preference(recent,now)>preference(older,now));
  const {picks} = profile(library,now);
  assert.equal(picks[0].game.id,4);
  assert.match(picks[0].reason,/Title 1/);
  older.favorite = true;
  older.rating = 5;
  assert.equal(profile(library,now).picks[0].game.id,3);
});

test("similar titles merge across seeds and exclude games already owned", () => {
  const games = [game(1,{favorite:true}),game(2,{favorite:true})];
  const hits = [{id:"1",name:"Other name"},{id:"9",name:"TITLE-2"},{id:"3",name:"New"}];
  const results = combine(games,profile(games,now).seeds.map(seed=>({seed,hits})));
  assert.equal(results.length,1);
  assert.equal(results[0].hit.id,"3");
  assert.equal(results[0].reasons.length,2);
});

test("progress follows real sessions and install state without guessing an ending", () => {
  const g = game(1);
  assert.equal(progress(g,now),"backlog");
  assert.equal(progress(g,now,true),"playing");
  Object.assign(g,{last_played:now,playtime:350});
  assert.equal(progress(g,now+29*86400),"playing");
  assert.equal(progress(g,now+30*86400),"backlog");
  g.installed=false;
  assert.equal(progress(g,now),"dropped");
  assert.equal(profile([g],now).seeds.length,0);
  g.status="completed";
  assert.equal(progress(g,now+366*86400),"completed");
  assert.equal(profile([g],now).seeds.length,1);
  assert.equal(progress(game(2,{installed:false}),now),"backlog");
});

test("recent only contains played, visible, installed games, newest first",()=>{
  const recent=recentGames([game(1,{last_played:1}),game(2,{hidden:true,last_played:2}),
    game(3,{last_played:3,installed:false}),game(4),game(5,{last_played:8})]);
  assert.deepEqual(recent.map(g=>g.id),[5,1]);
});
