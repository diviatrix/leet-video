import assert from "node:assert/strict";
import test from "node:test";
import { RequestSequence } from "./requestSequence.mjs";

test("new requests supersede earlier requests", () => {
  const requests = new RequestSequence();
  const first = requests.begin();
  const second = requests.begin();

  assert.equal(requests.current(first), false);
  assert.equal(requests.current(second), true);
});

test("clearing invalidates pending requests", () => {
  const requests = new RequestSequence();
  const pending = requests.begin();

  requests.invalidate();

  assert.equal(requests.current(pending), false);
});
