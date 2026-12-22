import React from "react";
import { AbsoluteFill, Easing, interpolate, useCurrentFrame, useVideoConfig } from "remotion";
import { normalizeTransition, type MotionTransition } from "./motionTypes";

export const OverlappingSceneWrapper: React.FC<{
  enterTransition: MotionTransition;
  enterOverlap: number;
  exitTransition: MotionTransition;
  exitOverlap: number;
  durationInFrames: number;
  children: React.ReactNode;
}> = ({
  enterTransition,
  enterOverlap,
  exitTransition,
  exitOverlap,
  durationInFrames,
  children,
}) => {
  const frame = useCurrentFrame();
  const enterTr = normalizeTransition(enterTransition);
  const exitTr = normalizeTransition(exitTransition);

  const inP =
    enterOverlap > 0 && enterTr !== "cut"
      ? interpolate(frame, [0, enterOverlap], [0, 1], {
          easing: Easing.out(Easing.cubic),
          extrapolateLeft: "clamp",
          extrapolateRight: "clamp",
        })
      : 1;

  const outStart = Math.max(0, durationInFrames - exitOverlap);
  const outP =
    exitOverlap > 0 && exitTr !== "cut" && frame >= outStart
      ? interpolate(frame, [outStart, durationInFrames], [0, 1], {
          easing: Easing.in(Easing.cubic),
          extrapolateLeft: "clamp",
          extrapolateRight: "clamp",
        })
      : 0;

  let opacity = 1;
  let transform = "none";
  let clipPath: string | undefined;

  if (inP < 1) {
    if (enterTr === "crossfade") {
      opacity = inP;
    } else if (enterTr === "whip_left") {
      transform = `translateX(${interpolate(inP, [0, 1], [100, 0]).toFixed(2)}%)`;
    } else if (enterTr === "whip_up") {
      transform = `translateY(${interpolate(inP, [0, 1], [100, 0]).toFixed(2)}%)`;
    } else if (enterTr === "zoom_through") {
      opacity = interpolate(inP, [0, 0.55], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
      transform = `scale(${interpolate(inP, [0, 1], [0.72, 1]).toFixed(3)})`;
    } else if (enterTr === "iris_open") {
      clipPath = `circle(${interpolate(inP, [0, 1], [0, 115]).toFixed(2)}% at 50% 50%)`;
    } else if (enterTr === "diagonal_wipe") {
      const k = interpolate(inP, [0, 1], [-30, 130]);
      clipPath = `polygon(-30% 0%, ${k.toFixed(1)}% 0%, ${(k + 30).toFixed(1)}% 100%, -30% 100%)`;
    } else if (enterTr === "shutter_split") {
      const inset = interpolate(inP, [0, 1], [50, 0]);
      clipPath = `inset(${inset.toFixed(2)}% 0% ${inset.toFixed(2)}% 0%)`;
    } else if (enterTr === "glitch_cut") {
      const jitter = (1 - inP) * Math.sin(frame * 3.8) * 28;
      opacity = inP > 0.12 ? 1 : inP * 8;
      transform = `translateX(${jitter.toFixed(1)}px) skewX(${((1 - inP) * Math.cos(frame * 3) * 8).toFixed(1)}deg)`;
    } else if (enterTr === "flash_burst") {
      opacity = inP >= 0.45 ? 1 : 0;
    } else if (enterTr === "flip_3d") {
      transform = `perspective(1400px) rotateY(${interpolate(inP, [0, 1], [-90, 0]).toFixed(2)}deg)`;
      opacity = inP > 0.08 ? 1 : 0;
    } else if (enterTr === "ribbon_sweep") {
      opacity = inP >= 0.48 ? 1 : 0;
    }
  } else if (outP > 0) {
    if (exitTr === "whip_left") {
      transform = `translateX(${interpolate(outP, [0, 1], [0, -35]).toFixed(2)}%)`;
    } else if (exitTr === "whip_up") {
      transform = `translateY(${interpolate(outP, [0, 1], [0, -35]).toFixed(2)}%)`;
    } else if (exitTr === "zoom_through") {
      transform = `scale(${interpolate(outP, [0, 1], [1, 1.32]).toFixed(3)})`;
      opacity = interpolate(outP, [0.4, 1], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
    } else if (exitTr === "flip_3d") {
      transform = `perspective(1400px) rotateY(${interpolate(outP, [0, 1], [0, 90]).toFixed(2)}deg)`;
      opacity = outP < 0.92 ? 1 : 0;
    }
  }

  return (
    <AbsoluteFill
      style={{
        opacity,
        transform,
        clipPath,
        WebkitClipPath: clipPath,
        overflow: "hidden",
      }}
    >
      {children}
    </AbsoluteFill>
  );
};

export const InterCutBridgeFx: React.FC<{
  transition: MotionTransition;
  durationInFrames: number;
  accentColor: string;
}> = ({ transition, durationInFrames, accentColor }) => {
  const frame = useCurrentFrame();
  const { width, height } = useVideoConfig();
  const tr = normalizeTransition(transition);
  if (durationInFrames <= 0 || tr === "cut" || tr === "crossfade") return null;

  const p = interpolate(frame, [0, Math.max(1, durationInFrames - 1)], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
  const midBell = 1 - Math.abs(p - 0.5) * 2; // 0 -> 1 -> 0

  if (tr === "iris_open") {
    const r = Math.hypot(width, height) * 0.6 * p;
    return (
      <AbsoluteFill style={{ pointerEvents: "none", alignItems: "center", justifyContent: "center" }}>
        <div
          style={{
            width: r * 2,
            height: r * 2,
            borderRadius: "50%",
            border: `8px solid ${accentColor}`,
            boxShadow: `0 0 36px ${accentColor}`,
            opacity: midBell * 0.95,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (tr === "diagonal_wipe") {
    const xPct = interpolate(p, [0, 1], [-18, 118]);
    return (
      <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            top: "-15%",
            bottom: "-15%",
            left: `${xPct.toFixed(1)}%`,
            width: 28,
            transform: "rotate(18deg)",
            background: `linear-gradient(90deg, transparent, ${accentColor}, #FFFFFF, ${accentColor}, transparent)`,
            boxShadow: `0 0 42px ${accentColor}`,
            opacity: midBell,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (tr === "whip_left" || tr === "whip_up") {
    const horiz = tr === "whip_left";
    return (
      <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden", opacity: midBell * 0.7 }}>
        {[0, 1, 2, 3, 4].map((i) => (
          <div
            key={i}
            style={{
              position: "absolute",
              ...(horiz
                ? { top: `${14 + i * 18}%`, left: 0, right: 0, height: 6 + (i % 2) * 8 }
                : { left: `${14 + i * 18}%`, top: 0, bottom: 0, width: 6 + (i % 2) * 8 }),
              background: i % 2 === 0 ? accentColor : "#FFFFFF",
              opacity: 0.65,
            }}
          />
        ))}
      </AbsoluteFill>
    );
  }

  if (tr === "glitch_cut") {
    return (
      <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden", opacity: midBell }}>
        {[0, 1, 2, 3].map((i) => (
          <div
            key={i}
            style={{
              position: "absolute",
              top: `${((i * 23 + frame * 17) % 88)}%`,
              left: 0,
              right: 0,
              height: 22 + (i % 2) * 20,
              background: i % 2 === 0 ? "rgba(0,245,212,0.55)" : "rgba(255,59,48,0.55)",
              mixBlendMode: "screen",
              transform: `translateX(${((i % 2 === 0 ? 1 : -1) * 32 * midBell).toFixed(1)}px)`,
            }}
          />
        ))}
      </AbsoluteFill>
    );
  }

  if (tr === "flash_burst") {
    return (
      <AbsoluteFill style={{ pointerEvents: "none" }}>
        <AbsoluteFill style={{ backgroundColor: accentColor, opacity: midBell * 0.65 }} />
        <AbsoluteFill style={{ backgroundColor: "#FFFFFF", opacity: Math.pow(midBell, 1.5) * 0.92 }} />
      </AbsoluteFill>
    );
  }

  if (tr === "ribbon_sweep") {
    const x1 = interpolate(p, [0, 1], [-125, 125]);
    const x2 = interpolate(p, [0, 1], [-140, 110]);
    return (
      <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            top: "-30%",
            bottom: "-30%",
            width: "120%",
            left: `${x1.toFixed(1)}%`,
            background: accentColor,
            transform: "skewX(-16deg)",
          }}
        />
        <div
          style={{
            position: "absolute",
            top: "-30%",
            bottom: "-30%",
            width: "40%",
            left: `${x2.toFixed(1)}%`,
            background: "#FFFFFF",
            transform: "skewX(-16deg)",
            opacity: 0.9,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (tr === "shutter_split") {
    return (
      <AbsoluteFill style={{ pointerEvents: "none", alignItems: "center", justifyContent: "center" }}>
        <div
          style={{
            width: "100%",
            height: 8 + midBell * 12,
            background: "#FFFFFF",
            boxShadow: `0 0 32px ${accentColor}`,
            opacity: midBell,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (tr === "zoom_through") {
    return (
      <AbsoluteFill
        style={{
          pointerEvents: "none",
          background: `radial-gradient(circle at 50% 50%, ${accentColor}88 0%, transparent 60%)`,
          opacity: midBell * 0.6,
        }}
      />
    );
  }

  return null;
};
