import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const motion = require("./motion.js");

test("solveSpring starts at 0, settles at 1, and exhibits underdamped overshoot", () => {
  const { durationMs, values } = motion.solveSpring("pop");
  assert.ok(durationMs >= 100 && durationMs <= 900, `unexpected duration ${durationMs}`);
  assert.equal(values[0], 0);
  assert.equal(values[values.length - 1], 1);
  const peak = Math.max(...values);
  assert.ok(peak > 1.0, `expected underdamped overshoot > 1.0, got ${peak}`);
});

test("flipGroup computes First-to-Last delta and invokes GPU transform animation", () => {
  const calls = [];
  let boxTop = 100;
  let newVisible = false;

  const existingEl = {
    getBoundingClientRect: () => ({ left: 20, top: boxTop, width: 300, height: 48 }),
    animate: (keyframes, options) => {
      calls.push({ el: "existing", keyframes, options });
      return { cancel() {}, onfinish: null, oncancel: null };
    },
  };

  const newEl = {
    getBoundingClientRect: () =>
      newVisible
        ? { left: 20, top: 160, width: 300, height: 120 }
        : { left: 0, top: 0, width: 0, height: 0 },
    animate: (keyframes, options) => {
      calls.push({ el: "new", keyframes, options });
      return { cancel() {}, onfinish: null, oncancel: null };
    },
  };

  motion.flipGroup(
    () => [existingEl, newEl],
    () => {
      boxTop = 40; // moved up by 60px -> invert dy should start at +60px
      newVisible = true; // newly mounted element -> spring entrance
    },
    { preset: "smooth", enterOffsetY: 20 }
  );

  assert.equal(calls.length, 2);
  const existingCall = calls.find((c) => c.el === "existing");
  const newCall = calls.find((c) => c.el === "new");
  assert.ok(existingCall.keyframes[0].transform.includes("60.00px"));
  assert.equal(existingCall.keyframes.at(-1).transform, "translate3d(0.00px, 0.00px, 0.00px)");
  assert.equal(newCall.keyframes[0].opacity, 0);
  assert.equal(newCall.keyframes.at(-1).opacity, 1);
});

test("animateExit clears forwards fill after onDone and cancels cleanly when superseded", () => {
  const events = [];
  const createMockEl = () => ({
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 320, height: 240 }),
    animate: (_keyframes, options) => {
      const anim = {
        options,
        onfinish: null,
        oncancel: null,
        cancel() {
          events.push("cancel");
          if (typeof this.oncancel === "function") this.oncancel();
        },
      };
      return anim;
    },
  });

  // 1. animateExit calls onDone before cancelling to release fill: "forwards"
  const el1 = createMockEl();
  let exitAnim;
  const origAnimate1 = el1.animate;
  el1.animate = (kf, opts) => {
    exitAnim = origAnimate1(kf, opts);
    return exitAnim;
  };
  motion.animateExit(el1, () => events.push("onDone"));
  assert.equal(exitAnim.options.fill, "forwards");
  exitAnim.onfinish();
  assert.deepEqual(events, ["onDone", "cancel"]);

  // 2. Superseded by springAnimate while animateExit is in flight -> stale onDone must not run
  events.length = 0;
  let staleCalled = false;
  const el2 = createMockEl();
  motion.animateExit(el2, () => {
    staleCalled = true;
  });
  motion.springAnimate(el2, { fromOpacity: 0, toOpacity: 1, preset: "pop" });
  assert.equal(staleCalled, false);
  assert.deepEqual(events, ["cancel"]);
});
