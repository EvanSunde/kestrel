import {test} from "node:test";
import assert from "node:assert/strict";
import {nextVersion} from "../scripts/release-version.mjs";

test("main increments the patch unless a larger version was prepared", () => {
  assert.equal(nextVersion("0.5.9","0.5.9",false),"0.5.10");
  assert.equal(nextVersion("0.6.0","0.5.10",false),"0.6.0");
  assert.equal(nextVersion("1.0.0","0.6.1",false),"1.0.0");
});

test("release retries use the existing version and reject downgrades", () => {
  assert.equal(nextVersion("0.5.0","0.5.0",true),"0.5.0");
  assert.throws(() => nextVersion("0.4.0","0.5.0",true));
  assert.throws(() => nextVersion("0.4.0","0.5.0",false));
  assert.throws(() => nextVersion("0.5.1-rc","0.5.0",false));
});
