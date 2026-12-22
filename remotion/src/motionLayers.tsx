import React from "react";
import {
  AbsoluteFill,
  Easing,
  interpolate,
  random,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import type {
  MotionBgFx,
  MotionCameraMotion,
  MotionOverlayFx,
  MotionTextAnim,
} from "./motionTypes";

export const BackgroundFxLayer: React.FC<{
  bgFx?: MotionBgFx;
  primaryColor: string;
  secondaryColor: string;
  accentColor: string;
  textColor: string;
  seedPrefix?: string;
}> = ({
  bgFx = "auto",
  primaryColor,
  secondaryColor,
  accentColor,
  textColor,
  seedPrefix = "bg",
}) => {
  const frame = useCurrentFrame();
  const { width, height } = useVideoConfig();
  const maxDim = Math.max(width, height);

  if (bgFx === "aurora_mesh") {
    const x1 = 30 + Math.sin(frame * 0.032) * 20;
    const y1 = 28 + Math.cos(frame * 0.025) * 18;
    const x2 = 72 + Math.cos(frame * 0.028) * 18;
    const y2 = 68 + Math.sin(frame * 0.034) * 18;
    return (
      <AbsoluteFill
        style={{
          background: `radial-gradient(60% 60% at ${x1.toFixed(1)}% ${y1.toFixed(1)}%, ${accentColor}55 0%, transparent 65%), radial-gradient(65% 65% at ${x2.toFixed(1)}% ${y2.toFixed(1)}%, ${primaryColor}CC 0%, transparent 72%), linear-gradient(155deg, ${secondaryColor}, ${primaryColor} 60%, ${secondaryColor})`,
        }}
      />
    );
  }

  if (bgFx === "starburst") {
    const rot = frame * 0.55;
    return (
      <AbsoluteFill style={{ background: `radial-gradient(circle at 50% 45%, ${primaryColor}, ${secondaryColor} 80%)`, overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            left: "50%",
            top: "50%",
            width: maxDim * 2,
            height: maxDim * 2,
            transform: `translate(-50%, -50%) rotate(${rot.toFixed(2)}deg)`,
            background: `repeating-conic-gradient(from 0deg, ${accentColor}30 0deg 9deg, transparent 9deg 22deg)`,
            WebkitMaskImage: "radial-gradient(circle, rgba(0,0,0,0.95) 0%, transparent 64%)",
            maskImage: "radial-gradient(circle, rgba(0,0,0,0.95) 0%, transparent 64%)",
          }}
        />
      </AbsoluteFill>
    );
  }

  if (bgFx === "cyber_grid") {
    const shiftY = (frame * 3.5) % 80;
    return (
      <AbsoluteFill style={{ background: `linear-gradient(180deg, ${secondaryColor} 0%, ${primaryColor} 100%)`, overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            left: "-20%",
            right: "-20%",
            bottom: "-10%",
            height: "75%",
            transformOrigin: "50% 100%",
            transform: `perspective(600px) rotateX(62deg) translateY(${shiftY.toFixed(1)}px)`,
            backgroundImage: `linear-gradient(${accentColor}44 2px, transparent 2px), linear-gradient(90deg, ${accentColor}44 2px, transparent 2px)`,
            backgroundSize: "80px 80px",
            WebkitMaskImage: "linear-gradient(to top, rgba(0,0,0,0.9), transparent 95%)",
            maskImage: "linear-gradient(to top, rgba(0,0,0,0.9), transparent 95%)",
          }}
        />
      </AbsoluteFill>
    );
  }

  if (bgFx === "liquid_blobs") {
    const blobs = [0, 1, 2].map((i) => {
      const bx = 25 + i * 25 + Math.sin(frame * (0.025 + i * 0.008) + i * 2) * 14;
      const by = 30 + (i % 2) * 38 + Math.cos(frame * (0.022 + i * 0.006) + i) * 16;
      const r = maxDim * (0.34 + random(`${seedPrefix}-bl-${i}`) * 0.16);
      const col = i === 1 ? accentColor : primaryColor;
      return (
        <div
          key={i}
          style={{
            position: "absolute",
            left: `${bx}%`,
            top: `${by}%`,
            width: r,
            height: r,
            transform: "translate(-50%, -50%)",
            borderRadius: "42% 58% 63% 37% / 41% 44% 56% 59%",
            background: col,
            opacity: i === 1 ? 0.35 : 0.65,
            filter: "blur(64px)",
          }}
        />
      );
    });
    return (
      <AbsoluteFill style={{ backgroundColor: secondaryColor, overflow: "hidden" }}>
        {blobs}
      </AbsoluteFill>
    );
  }

  if (bgFx === "halftone_pop") {
    const shift = (frame * 1.4) % 44;
    return (
      <AbsoluteFill style={{ background: `linear-gradient(145deg, ${primaryColor}, ${secondaryColor})`, overflow: "hidden" }}>
        <AbsoluteFill
          style={{
            backgroundImage: `radial-gradient(${accentColor}40 4px, transparent 4px)`,
            backgroundSize: "44px 44px",
            backgroundPosition: `${shift.toFixed(1)}px ${shift.toFixed(1)}px`,
            opacity: 0.72,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (bgFx === "speed_lines") {
    const lines = Array.from({ length: 24 }).map((_, i) => {
      const ang = (i / 24) * 360 + Math.sin(frame * 0.25 + i) * 2;
      const thick = 2 + Math.floor(random(`${seedPrefix}-sl-${i}`) * 5);
      const len = 32 + random(`${seedPrefix}-sll-${i}`) * 18;
      return (
        <div
          key={i}
          style={{
            position: "absolute",
            left: "50%",
            top: "50%",
            width: maxDim,
            height: thick,
            transformOrigin: "0 50%",
            transform: `rotate(${ang.toFixed(1)}deg) translateX(${(len * 4).toFixed(0)}px)`,
            background: `linear-gradient(90deg, transparent, ${accentColor}55, transparent)`,
            opacity: 0.45 + ((frame + i * 3) % 10) * 0.04,
          }}
        />
      );
    });
    return (
      <AbsoluteFill style={{ background: `radial-gradient(circle at 50% 50%, ${primaryColor}, ${secondaryColor} 80%)`, overflow: "hidden" }}>
        {lines}
      </AbsoluteFill>
    );
  }

  if (bgFx === "diagonal_stripes") {
    const off = (frame * 2.8) % 96;
    return (
      <AbsoluteFill style={{ backgroundColor: secondaryColor, overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            inset: "-25%",
            backgroundImage: `repeating-linear-gradient(-45deg, ${primaryColor} 0px, ${primaryColor} 48px, ${secondaryColor} 48px, ${secondaryColor} 96px)`,
            backgroundPosition: `${off.toFixed(1)}px 0px`,
          }}
        />
        <div
          style={{
            position: "absolute",
            inset: 0,
            background: `radial-gradient(circle at 50% 45%, transparent 10%, ${secondaryColor}AA 95%)`,
          }}
        />
      </AbsoluteFill>
    );
  }

  if (bgFx === "parallax_waves") {
    const shift = frame * 2.5;
    return (
      <AbsoluteFill style={{ background: `linear-gradient(180deg, ${secondaryColor}, ${primaryColor})`, overflow: "hidden" }}>
        {[0, 1, 2].map((i) => {
          const yBase = 58 + i * 14;
          const amp = 26 + i * 10;
          const phase = shift * (0.04 + i * 0.018) + i * 1.6;
          const d = `M 0 ${height} L 0 ${(height * yBase) / 100} Q ${width * 0.25} ${(height * yBase) / 100 + Math.sin(phase) * amp} ${width * 0.5} ${(height * yBase) / 100} T ${width} ${(height * yBase) / 100} L ${width} ${height} Z`;
          return (
            <svg key={i} width={width} height={height} style={{ position: "absolute", inset: 0 }}>
              <path d={d} fill={i === 1 ? accentColor : textColor} opacity={i === 1 ? 0.16 : 0.08 + i * 0.04} />
            </svg>
          );
        })}
      </AbsoluteFill>
    );
  }

  if (bgFx === "minimal_editorial") {
    return (
      <AbsoluteFill style={{ backgroundColor: primaryColor, overflow: "hidden" }}>
        <div
          style={{
            position: "absolute",
            inset: 0,
            backgroundImage: `linear-gradient(${textColor}0D 1px, transparent 1px), linear-gradient(90deg, ${textColor}0D 1px, transparent 1px)`,
            backgroundSize: "120px 120px",
          }}
        />
        <div
          style={{
            position: "absolute",
            top: 0,
            right: 0,
            width: "40%",
            height: "100%",
            background: `linear-gradient(180deg, ${secondaryColor}55, transparent)`,
          }}
        />
      </AbsoluteFill>
    );
  }

  return (
    <AbsoluteFill
      style={{
        background: `radial-gradient(circle at 50% 44%, ${primaryColor} 0%, ${secondaryColor} 80%)`,
      }}
    />
  );
};

const SparkleShape: React.FC<{ size: number; color: string; opacity: number; style?: React.CSSProperties }> = ({
  size,
  color,
  opacity,
  style,
}) => (
  <svg width={size} height={size} viewBox="0 0 24 24" style={{ position: "absolute", opacity, ...style }}>
    <path d="M12 0 L14.4 9.6 L24 12 L14.4 14.4 L12 24 L9.6 14.4 L0 12 L9.6 9.6 Z" fill={color} />
  </svg>
);

export const OverlayFxStack: React.FC<{
  overlayFx?: MotionOverlayFx[];
  accentColor: string;
  textColor: string;
  marqueeText?: string;
  bgText?: string;
  seedPrefix?: string;
}> = ({
  overlayFx = [],
  accentColor,
  textColor,
  marqueeText = "SPECIAL FEATURED",
  bgText = "MOTION",
  seedPrefix = "ov",
}) => {
  const frame = useCurrentFrame();
  const { width, height, fps } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const active = Array.isArray(overlayFx) ? overlayFx.slice(0, 3) : [];
  if (!active.length) return null;

  return (
    <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden" }}>
      {active.map((fx) => {
        if (fx === "sparkles") {
          return (
            <React.Fragment key={fx}>
              {Array.from({ length: 14 }).map((_, i) => {
                const x = random(`${seedPrefix}-sp-x-${i}`) * 90 + 5;
                const y = random(`${seedPrefix}-sp-y-${i}`) * 84 + 8;
                const sz = (14 + random(`${seedPrefix}-sp-s-${i}`) * 24) * s;
                const phase = (frame + i * 9) % 45;
                const op = interpolate(phase, [0, 22, 45], [0.08, 0.9, 0.08], {
                  extrapolateLeft: "clamp",
                  extrapolateRight: "clamp",
                });
                return (
                  <SparkleShape
                    key={i}
                    size={sz}
                    color={accentColor}
                    opacity={op}
                    style={{ left: `${x}%`, top: `${y}%` }}
                  />
                );
              })}
            </React.Fragment>
          );
        }

        if (fx === "light_leak") {
          const x = 15 + Math.sin(frame * 0.05) * 40;
          const y = 20 + Math.cos(frame * 0.038) * 30;
          const op = 0.22 + Math.sin(frame * 0.07) * 0.1;
          return (
            <AbsoluteFill
              key={fx}
              style={{
                background: `radial-gradient(55% 55% at ${x.toFixed(1)}% ${y.toFixed(1)}%, #FFB34788 0%, ${accentColor}44 35%, transparent 72%)`,
                mixBlendMode: "screen",
                opacity: op,
              }}
            />
          );
        }

        if (fx === "confetti_burst") {
          const cols = [accentColor, "#FFFFFF", "#FF6B6B", "#4ECDC4", "#FFE66D"];
          return (
            <React.Fragment key={fx}>
              {Array.from({ length: 24 }).map((_, i) => {
                const startX = random(`${seedPrefix}-cf-x-${i}`) * 100;
                const speed = 4 + random(`${seedPrefix}-cf-v-${i}`) * 7;
                const y = ((frame * speed + random(`${seedPrefix}-cf-y-${i}`) * height) % (height + 80)) - 40;
                const sway = Math.sin(frame * 0.09 + i) * 28 * s;
                const rot = frame * (4 + (i % 5) * 2);
                const w = (10 + (i % 3) * 6) * s;
                const h = w * 0.55;
                return (
                  <div
                    key={i}
                    style={{
                      position: "absolute",
                      left: `${startX}%`,
                      top: y,
                      width: w,
                      height: h,
                      background: cols[i % cols.length],
                      borderRadius: 2,
                      opacity: 0.82,
                      transform: `translateX(${sway.toFixed(1)}px) rotate(${rot.toFixed(0)}deg)`,
                    }}
                  />
                );
              })}
            </React.Fragment>
          );
        }

        if (fx === "film_grain") {
          const shiftX = (frame * 37) % 120;
          const shiftY = (frame * 53) % 120;
          return (
            <AbsoluteFill
              key={fx}
              style={{
                backgroundImage: `radial-gradient(rgba(255,255,255,0.22) 1px, transparent 0), radial-gradient(rgba(0,0,0,0.28) 1px, transparent 0)`,
                backgroundSize: "18px 18px",
                backgroundPosition: `${shiftX}px ${shiftY}px, ${-shiftX}px ${shiftY + 7}px`,
                opacity: 0.22,
                mixBlendMode: "overlay",
              }}
            />
          );
        }

        if (fx === "glitch_rgb") {
          const pulse = Math.sin(frame * 0.55) > 0.72;
          if (!pulse) return null;
          const sliceY = (random(`${seedPrefix}-gl-${Math.floor(frame / 2)}`) * 70 + 10).toFixed(1);
          return (
            <React.Fragment key={fx}>
              <div
                style={{
                  position: "absolute",
                  left: 0,
                  right: 0,
                  top: `${sliceY}%`,
                  height: 18 * s,
                  background: "rgba(0, 245, 212, 0.22)",
                  mixBlendMode: "screen",
                  transform: `translateX(${(Math.sin(frame * 2.1) * 18).toFixed(1)}px)`,
                }}
              />
              <div
                style={{
                  position: "absolute",
                  left: 0,
                  right: 0,
                  top: `${Number(sliceY) + 3}%`,
                  height: 10 * s,
                  background: "rgba(255, 59, 48, 0.24)",
                  mixBlendMode: "screen",
                  transform: `translateX(${(-Math.cos(frame * 2.4) * 20).toFixed(1)}px)`,
                }}
              />
            </React.Fragment>
          );
        }

        if (fx === "scanlines") {
          return (
            <AbsoluteFill
              key={fx}
              style={{
                backgroundImage: "repeating-linear-gradient(0deg, rgba(0,0,0,0.18) 0px, rgba(0,0,0,0.18) 2px, transparent 2px, transparent 6px)",
                opacity: 0.55,
              }}
            />
          );
        }

        if (fx === "floating_marquee") {
          const off = (frame * 5) % 480;
          return (
            <div
              key={fx}
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                bottom: 92 * s,
                padding: `${8 * s}px 0`,
                background: `${accentColor}E6`,
                color: "#0F172A",
                whiteSpace: "nowrap",
                overflow: "hidden",
                fontWeight: 900,
                fontSize: Math.round(24 * s),
                letterSpacing: "0.1em",
              }}
            >
              <div style={{ display: "inline-block", transform: `translateX(${-off}px)` }}>
                {`${marqueeText || "SPECIAL"}  ✦  `.repeat(10)}
              </div>
            </div>
          );
        }

        if (fx === "neon_frame") {
          const glow = 16 + Math.sin(frame * 0.14) * 8;
          return (
            <div
              key={fx}
              style={{
                position: "absolute",
                inset: 24 * s,
                borderRadius: 24 * s,
                border: `3px solid ${accentColor}`,
                boxShadow: `0 0 ${glow.toFixed(1)}px ${accentColor}, inset 0 0 ${(glow * 0.6).toFixed(1)}px ${accentColor}88`,
                opacity: 0.72,
              }}
            />
          );
        }

        if (fx === "pulse_rings") {
          return (
            <React.Fragment key={fx}>
              {[0, 1].map((i) => {
                const p = ((frame + i * 24) % 48) / 48;
                const sz = (180 + p * 860) * s;
                return (
                  <div
                    key={i}
                    style={{
                      position: "absolute",
                      left: "50%",
                      top: "50%",
                      width: sz,
                      height: sz,
                      borderRadius: "50%",
                      border: `3px solid ${accentColor}`,
                      transform: "translate(-50%, -50%)",
                      opacity: (1 - p) * 0.45,
                    }}
                  />
                );
              })}
            </React.Fragment>
          );
        }

        if (fx === "kinetic_bg_text") {
          const tx = -((frame * 2.5) % 400);
          return (
            <div
              key={fx}
              style={{
                position: "absolute",
                left: 0,
                right: 0,
                top: "6%",
                whiteSpace: "nowrap",
                fontSize: Math.round(130 * s),
                fontWeight: 900,
                color: "transparent",
                WebkitTextStroke: `2px ${textColor}22`,
                letterSpacing: "0.06em",
                transform: `translateX(${tx.toFixed(1)}px)`,
              }}
            >
              {`${(bgText || "MOTION").toUpperCase()} · `.repeat(8)}
            </div>
          );
        }

        if (fx === "vignette_cinema") {
          return (
            <AbsoluteFill
              key={fx}
              style={{
                background: "radial-gradient(circle at 50% 50%, transparent 48%, rgba(0,0,0,0.62) 100%)",
              }}
            />
          );
        }

        if (fx === "beat_flash") {
          const beatLen = Math.max(12, Math.round(fps / 2));
          const local = frame % beatLen;
          const op = interpolate(local, [0, 3, 9], [0.28, 0.08, 0], {
            extrapolateLeft: "clamp",
            extrapolateRight: "clamp",
          });
          return <AbsoluteFill key={fx} style={{ backgroundColor: accentColor, opacity: op, mixBlendMode: "screen" }} />;
        }

        return null;
      })}
    </AbsoluteFill>
  );
};

export const CameraMotionWrapper: React.FC<{
  cameraMotion?: MotionCameraMotion;
  children: React.ReactNode;
}> = ({ cameraMotion = "none", children }) => {
  const frame = useCurrentFrame();
  const { durationInFrames, fps } = useVideoConfig();
  const p = interpolate(frame, [0, Math.max(1, durationInFrames - 1)], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });

  if (cameraMotion === "none") {
    return <AbsoluteFill>{children}</AbsoluteFill>;
  }

  let transform = "none";
  if (cameraMotion === "push_in") {
    transform = `scale(${interpolate(p, [0, 1], [1.0, 1.1]).toFixed(4)})`;
  } else if (cameraMotion === "pull_out") {
    transform = `scale(${interpolate(p, [0, 1], [1.12, 1.0]).toFixed(4)})`;
  } else if (cameraMotion === "pan_left") {
    transform = `scale(1.09) translateX(${interpolate(p, [0, 1], [32, -32]).toFixed(1)}px)`;
  } else if (cameraMotion === "pan_right") {
    transform = `scale(1.09) translateX(${interpolate(p, [0, 1], [-32, 32]).toFixed(1)}px)`;
  } else if (cameraMotion === "handheld") {
    const hx = Math.sin(frame * 0.19) * 7 + Math.sin(frame * 0.43) * 3;
    const hy = Math.cos(frame * 0.17) * 6 + Math.cos(frame * 0.37) * 2.5;
    const rot = Math.sin(frame * 0.13) * 0.7;
    transform = `scale(1.05) translate(${hx.toFixed(1)}px, ${hy.toFixed(1)}px) rotate(${rot.toFixed(2)}deg)`;
  } else if (cameraMotion === "tilt_3d") {
    const ry = interpolate(p, [0, 1], [-5, 5]);
    const rx = Math.sin(p * Math.PI) * 3;
    transform = `perspective(1200px) scale(1.06) rotateY(${ry.toFixed(2)}deg) rotateX(${rx.toFixed(2)}deg)`;
  } else if (cameraMotion === "beat_zoom") {
    const beatLen = Math.max(12, Math.round(fps / 2));
    const local = frame % beatLen;
    const bump = interpolate(local, [0, 2, 12], [0.055, 0.025, 0], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    transform = `scale(${(1.0 + bump).toFixed(4)})`;
  }

  return (
    <AbsoluteFill style={{ transform, transformOrigin: "50% 50%", overflow: "hidden" }}>
      {children}
    </AbsoluteFill>
  );
};

export const AnimatedText: React.FC<{
  text: string;
  anim?: MotionTextAnim;
  delay?: number;
  accentColor: string;
  style?: React.CSSProperties;
}> = ({ text, anim = "spring_up", delay = 8, accentColor, style }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const f = Math.max(0, frame - delay);
  const content = String(text || "");
  if (!content) return null;

  if (anim === "slam_impact") {
    const sp = spring({ frame: f, fps, config: { damping: 9, stiffness: 280 } });
    return (
      <div
        style={{
          ...style,
          opacity: interpolate(f, [0, 5], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
          transform: `scale(${interpolate(sp, [0, 1], [1.85, 1]).toFixed(3)})`,
        }}
      >
        {content}
      </div>
    );
  }

  if (anim === "mask_reveal") {
    const p = interpolate(f, [0, 18], [0, 1], {
      easing: Easing.out(Easing.cubic),
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    return (
      <div style={{ overflow: "hidden", display: "inline-block" }}>
        <div style={{ ...style, transform: `translateY(${interpolate(p, [0, 1], [110, 0]).toFixed(1)}%)` }}>
          {content}
        </div>
      </div>
    );
  }

  if (anim === "wave_chars") {
    return (
      <div style={style}>
        {[...content].map((ch, i) => {
          const sp = spring({ frame: Math.max(0, f - i * 1.6), fps, config: { damping: 12, stiffness: 220 } });
          return (
            <span
              key={i}
              style={{
                display: "inline-block",
                opacity: interpolate(f - i * 1.6, [0, 6], [0, 1], {
                  extrapolateLeft: "clamp",
                  extrapolateRight: "clamp",
                }),
                transform: `translateY(${interpolate(sp, [0, 1], [34, 0]).toFixed(1)}px)`,
              }}
            >
              {ch === " " ? "\u00A0" : ch}
            </span>
          );
        })}
      </div>
    );
  }

  if (anim === "typewriter") {
    const chars = Math.floor(
      interpolate(f, [0, Math.max(12, content.length * 1.8)], [0, content.length], {
        extrapolateLeft: "clamp",
        extrapolateRight: "clamp",
      })
    );
    const blink = Math.floor(frame / 10) % 2 === 0;
    return (
      <div style={style}>
        {content.slice(0, chars)}
        {chars < content.length || blink ? (
          <span style={{ color: accentColor, marginLeft: 2 }}>|</span>
        ) : null}
      </div>
    );
  }

  if (anim === "blur_focus") {
    const p = interpolate(f, [0, 18], [0, 1], {
      easing: Easing.out(Easing.cubic),
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    return (
      <div
        style={{
          ...style,
          opacity: p,
          filter: `blur(${interpolate(p, [0, 1], [14, 0]).toFixed(1)}px)`,
          transform: `scale(${interpolate(p, [0, 1], [1.08, 1]).toFixed(3)})`,
        }}
      >
        {content}
      </div>
    );
  }

  if (anim === "glitch_in") {
    const active = f < 14;
    const jitter = active ? Math.sin(f * 3.1) * (14 - f) * 1.2 : 0;
    return (
      <div
        style={{
          ...style,
          opacity: interpolate(f, [0, 4], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
          transform: `translateX(${jitter.toFixed(1)}px)`,
          textShadow: active
            ? `-4px 0 rgba(0,245,212,0.85), 4px 0 rgba(255,59,48,0.85)`
            : style?.textShadow,
        }}
      >
        {content}
      </div>
    );
  }

  if (anim === "highlighter") {
    const scaleX = interpolate(f, [6, 24], [0, 1], {
      easing: Easing.out(Easing.cubic),
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    const sp = spring({ frame: f, fps, config: { damping: 14, stiffness: 160 } });
    return (
      <div
        style={{
          position: "relative",
          display: "inline-block",
          transform: `translateY(${interpolate(sp, [0, 1], [28, 0]).toFixed(1)}px)`,
          opacity: interpolate(f, [0, 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
        }}
      >
        <div
          style={{
            position: "absolute",
            left: -8,
            right: -8,
            bottom: "8%",
            height: "34%",
            background: `${accentColor}77`,
            borderRadius: 8,
            transformOrigin: "left center",
            transform: `scaleX(${scaleX.toFixed(3)})`,
          }}
        />
        <div style={{ ...style, position: "relative" }}>{content}</div>
      </div>
    );
  }

  // spring_up (default)
  const sp = spring({ frame: f, fps, config: { damping: 15, stiffness: 150 } });
  return (
    <div
      style={{
        ...style,
        opacity: interpolate(f, [0, 12], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
        transform: `translateY(${interpolate(sp, [0, 1], [46, 0]).toFixed(1)}px)`,
      }}
    >
      {content}
    </div>
  );
};
