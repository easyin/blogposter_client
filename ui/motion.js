(function (root) {
  "use strict";

  const SPRINGS = {
    snappy: { stiffness: 420, damping: 32, mass: 1 },
    smooth: { stiffness: 280, damping: 28, mass: 1 },
    gentle: { stiffness: 210, damping: 24, mass: 1 },
    pop: { stiffness: 360, damping: 24, mass: 1 },
  };

  const activeAnimations = new WeakMap();

  function prefersReducedMotion() {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return false;
    }
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function resolveSpring(presetOrOpts) {
    if (typeof presetOrOpts === "string") {
      return SPRINGS[presetOrOpts] || SPRINGS.smooth;
    }
    return {
      stiffness: presetOrOpts?.stiffness ?? SPRINGS.smooth.stiffness,
      damping: presetOrOpts?.damping ?? SPRINGS.smooth.damping,
      mass: presetOrOpts?.mass ?? SPRINGS.smooth.mass,
      velocity: presetOrOpts?.velocity ?? 0,
      precision: presetOrOpts?.precision ?? 0.001,
      maxMs: presetOrOpts?.maxMs ?? 900,
      steps: presetOrOpts?.steps ?? 48,
    };
  }

  /**
   * Integrates a damped harmonic oscillator from 0 -> 1 in 1ms substeps,
   * resampling into normalized keyframes that preserve elastic overshoot.
   */
  function solveSpring(opts = {}) {
    const cfg = resolveSpring(opts);
    const k = cfg.stiffness;
    const c = cfg.damping;
    const m = Math.max(0.1, cfg.mass);
    const precision = cfg.precision ?? 0.001;
    const maxMs = Math.max(16, cfg.maxMs ?? 900);
    const steps = Math.max(8, cfg.steps ?? 48);

    let x = 0;
    let v = cfg.velocity ?? 0;
    const dt = 0.001;
    const samples = [0];

    for (let ms = 1; ms <= maxMs; ms++) {
      const a = (-k * (x - 1) - c * v) / m;
      v += a * dt;
      x += v * dt;
      samples.push(x);
      if (ms >= 32 && Math.abs(x - 1) < precision && Math.abs(v) < precision) {
        break;
      }
    }

    const durationMs = Math.max(16, samples.length - 1);
    const values = [];
    for (let i = 0; i <= steps; i++) {
      if (i === 0) {
        values.push(0);
      } else if (i === steps) {
        values.push(1);
      } else {
        const idx = Math.min(samples.length - 1, Math.round((i / steps) * (samples.length - 1)));
        values.push(samples[idx]);
      }
    }

    return { durationMs, values };
  }

  function cancelElementAnimation(el) {
    const prev = activeAnimations.get(el);
    if (prev) {
      prev.onfinish = null;
      prev.oncancel = null;
      if (typeof prev.cancel === "function") {
        try {
          prev.cancel();
        } catch (_) {
          // Ignore already-finished animation cancellation errors.
        }
      }
    }
    activeAnimations.delete(el);
  }

  function springAnimate(
    el,
    {
      fromTransform = "",
      toTransform = "",
      fromOpacity = null,
      toOpacity = null,
      preset = "smooth",
      onFinish = null,
    } = {}
  ) {
    if (!el || typeof el.animate !== "function" || prefersReducedMotion()) {
      if (typeof onFinish === "function") onFinish();
      return null;
    }

    cancelElementAnimation(el);
    const { durationMs, values } = solveSpring(preset);
    const useTransform = Boolean(fromTransform || toTransform);
    const useOpacity = fromOpacity !== null && toOpacity !== null;

    const frames = values.map((p, idx) => {
      const frame = {};
      if (useOpacity) {
        const t = Math.max(0, Math.min(1, idx / (values.length - 1)));
        const easedOp = fromOpacity + (toOpacity - fromOpacity) * Math.min(1, t * 1.35);
        frame.opacity = idx === values.length - 1 ? toOpacity : Number(easedOp.toFixed(4));
      }
      if (useTransform) {
        frame.transform = interpolateTransform(fromTransform, toTransform, p);
      }
      return frame;
    });

    const anim = el.animate(frames, {
      duration: durationMs,
      easing: "linear",
      fill: "none",
    });
    activeAnimations.set(el, anim);

    anim.onfinish = () => {
      if (activeAnimations.get(el) === anim) {
        activeAnimations.delete(el);
      }
      if (typeof onFinish === "function") onFinish();
    };
    anim.oncancel = () => {
      if (activeAnimations.get(el) === anim) {
        activeAnimations.delete(el);
      }
    };
    return anim;
  }

  function parseTransformParts(str) {
    const tMatch = String(str || "").match(/translate3d\(([^,]+),\s*([^,]+),\s*([^)]+)\)/i);
    const sMatch = String(str || "").match(/scale\(([^)]+)\)/i);
    return {
      x: tMatch ? parseFloat(tMatch[1]) || 0 : 0,
      y: tMatch ? parseFloat(tMatch[2]) || 0 : 0,
      z: tMatch ? parseFloat(tMatch[3]) || 0 : 0,
      s: sMatch ? parseFloat(sMatch[1]) || 1 : null,
    };
  }

  function interpolateTransform(fromStr, toStr, p) {
    const a = parseTransformParts(fromStr);
    const b = parseTransformParts(toStr);
    const x = a.x + (b.x - a.x) * p;
    const y = a.y + (b.y - a.y) * p;
    const z = a.z + (b.z - a.z) * p;
    const base = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, ${z.toFixed(2)}px)`;
    if (a.s !== null || b.s !== null) {
      const sa = a.s ?? 1;
      const sb = b.s ?? 1;
      const s = sa + (sb - sa) * p;
      return `${base} scale(${s.toFixed(4)})`;
    }
    return base;
  }

  function isRectVisible(rect) {
    return Boolean(rect && (rect.width > 0 || rect.height > 0));
  }

  /**
   * FLIP layout transition: measures visible elements before and after mutateFn(),
   * then runs spring GPU transforms for moved siblings and newly entered elements.
   */
  function flipGroup(getElementsFn, mutateFn, { preset = "smooth", enterOffsetY = 18 } = {}) {
    const getList = () => {
      try {
        return Array.from(getElementsFn() || []).filter(Boolean);
      } catch (_) {
        return [];
      }
    };

    const reduced = prefersReducedMotion();
    const firstRects = new Map();
    if (!reduced) {
      for (const el of getList()) {
        const rect = el.getBoundingClientRect();
        if (isRectVisible(rect)) {
          firstRects.set(el, rect);
        }
      }
    }

    mutateFn();

    if (reduced) return;

    for (const el of getList()) {
      const last = el.getBoundingClientRect();
      if (!isRectVisible(last)) continue;

      const first = firstRects.get(el);
      if (!first) {
        springAnimate(el, {
          fromTransform: `translate3d(0px, ${enterOffsetY}px, 0px) scale(0.985)`,
          toTransform: "translate3d(0px, 0px, 0px) scale(1)",
          fromOpacity: 0,
          toOpacity: 1,
          preset,
        });
        continue;
      }

      const dx = first.left - last.left;
      const dy = first.top - last.top;
      if (Math.abs(dx) > 0.5 || Math.abs(dy) > 0.5) {
        springAnimate(el, {
          fromTransform: `translate3d(${dx.toFixed(2)}px, ${dy.toFixed(2)}px, 0px)`,
          toTransform: "translate3d(0px, 0px, 0px)",
          preset,
        });
      }
    }
  }

  function animateExit(el, onDone, { offsetY = -8 } = {}) {
    if (!el || typeof el.animate !== "function" || prefersReducedMotion()) {
      if (typeof onDone === "function") onDone();
      return;
    }
    const rect = el.getBoundingClientRect();
    if (!isRectVisible(rect)) {
      if (typeof onDone === "function") onDone();
      return;
    }

    cancelElementAnimation(el);
    let finished = false;
    const anim = el.animate(
      [
        { opacity: 1, transform: "translate3d(0px, 0px, 0px) scale(1)" },
        { opacity: 0, transform: `translate3d(0px, ${offsetY}px, 0px) scale(0.98)` },
      ],
      { duration: 170, easing: "cubic-bezier(0.22, 1, 0.36, 1)", fill: "forwards" }
    );
    const done = () => {
      if (finished) return;
      finished = true;
      if (activeAnimations.get(el) === anim) {
        activeAnimations.delete(el);
      }
      if (typeof onDone === "function") onDone();
      anim.onfinish = null;
      anim.oncancel = null;
      if (typeof anim.cancel === "function") {
        try {
          anim.cancel();
        } catch (_) {
          // Ignore already-cancelled animation errors.
        }
      }
    };

    activeAnimations.set(el, anim);
    anim.onfinish = done;
    anim.oncancel = done;
  }

  function springShake(el) {
    if (!el) return;
    el.classList.add("is-shake-error");
    setTimeout(() => el.classList.remove("is-shake-error"), 460);

    if (typeof el.animate !== "function" || prefersReducedMotion()) return;
    cancelElementAnimation(el);

    const steps = 24;
    const frames = [];
    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const x = i === steps ? 0 : Math.sin(t * Math.PI * 5.5) * Math.exp(-t * 4.2) * 8.5;
      frames.push({ transform: `translate3d(${x.toFixed(2)}px, 0px, 0px)` });
    }
    const anim = el.animate(frames, { duration: 380, easing: "linear", fill: "none" });
    activeAnimations.set(el, anim);
    anim.onfinish = () => {
      if (activeAnimations.get(el) === anim) activeAnimations.delete(el);
    };
  }

  function springScaleX(el, fromRatio, toRatio, preset = "gentle") {
    if (!el) return;
    const from = Math.max(0, Math.min(1, Number(fromRatio) || 0));
    const to = Math.max(0, Math.min(1, Number(toRatio) || 0));
    el.style.transform = `scaleX(${to.toFixed(4)})`;

    if (typeof el.animate !== "function" || prefersReducedMotion() || Math.abs(to - from) < 0.002) {
      return;
    }

    cancelElementAnimation(el);
    const { durationMs, values } = solveSpring(preset);
    const frames = values.map((p) => {
      const s = Math.max(0, Math.min(1.02, from + (to - from) * p));
      return { transform: `scaleX(${s.toFixed(4)})` };
    });
    const anim = el.animate(frames, { duration: durationMs, easing: "linear", fill: "none" });
    activeAnimations.set(el, anim);
    anim.onfinish = () => {
      if (activeAnimations.get(el) === anim) activeAnimations.delete(el);
    };
  }

  function scrollAndFocus(containerEl, focusEl) {
    const run = () => {
      if (focusEl && typeof focusEl.focus === "function") {
        try {
          focusEl.focus({ preventScroll: true });
        } catch (_) {
          focusEl.focus();
        }
      }
      if (containerEl && typeof containerEl.scrollIntoView === "function") {
        containerEl.scrollIntoView({
          behavior: prefersReducedMotion() ? "auto" : "smooth",
          block: "nearest",
        });
      }
    };
    if (typeof requestAnimationFrame === "function") {
      requestAnimationFrame(run);
    } else {
      run();
    }
  }

  const api = {
    SPRINGS,
    prefersReducedMotion,
    solveSpring,
    springAnimate,
    flipGroup,
    animateExit,
    cancelAnimation: cancelElementAnimation,
    springShake,
    springScaleX,
    scrollAndFocus,
  };

  if (typeof module !== "undefined" && module.exports) {
    module.exports = api;
  }
  root.TossMotion = api;
})(typeof window !== "undefined" ? window : globalThis);
