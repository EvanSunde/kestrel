import { test } from "node:test";
import assert from "node:assert/strict";
import { profile, combine, preference } from "../src/lib/recommend.ts";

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
