import React from "react";
import {
  AbsoluteFill,
  Audio,
  Easing,
  Img,
  Sequence,
  interpolate,
  interpolateColors,
  random,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import {
  computeMotionTimeline,
  type MotionBgFx,
  type MotionOverlayFx,
  type MotionStudioProps,
} from "./motionTypes";
import {
  AnimatedText,
  BackgroundFxLayer,
  CameraMotionWrapper,
  OverlayFxStack,
} from "./motionLayers";
import { InterCutBridgeFx, OverlappingSceneWrapper } from "./motionTransitions";

const KOREAN_FONT_STACK =
  '"Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", "Noto Sans KR", "Noto Sans CJK KR", sans-serif';

const Sparkle: React.FC<{ size: number; color: string; opacity: number; style?: React.CSSProperties }> = ({
  size,
  color,
  opacity,
  style,
}) => (
  <svg width={size} height={size} viewBox="0 0 24 24" style={{ position: "absolute", opacity, ...style }}>
    <path d="M12 0 L14.4 9.6 L24 12 L14.4 14.4 L12 24 L9.6 14.4 L0 12 L9.6 9.6 Z" fill={color} />
  </svg>
);

const BackdropImageWash: React.FC<{
  imageUrl?: string;
  secondaryColor: string;
  opacity?: number;
}> = ({ imageUrl, secondaryColor, opacity = 0.24 }) => {
  if (!imageUrl) return null;
  return (
    <AbsoluteFill style={{ pointerEvents: "none", overflow: "hidden" }}>
      <Img
        src={imageUrl}
        style={{
          width: "100%",
          height: "100%",
          objectFit: "cover",
          opacity,
          filter: "blur(26px) saturate(1.2)",
          transform: "scale(1.16)",
        }}
      />
      <AbsoluteFill
        style={{
          background: `linear-gradient(180deg, ${secondaryColor}99 0%, transparent 40%, ${secondaryColor}CC 100%)`,
        }}
      />
    </AbsoluteFill>
  );
};

const TopEditorialBar: React.FC<{
  brandName: string;
  eyebrow: string;
  accentColor: string;
  textColor: string;
  scaleFactor: number;
}> = ({ brandName, eyebrow, accentColor, textColor, scaleFactor }) => (
  <div
    style={{
      width: "100%",
      display: "flex",
      alignItems: "center",
      justifyContent: "space-between",
      gap: 16 * scaleFactor,
      paddingBottom: 14 * scaleFactor,
      borderBottom: `1.5px solid ${textColor}2A`,
    }}
  >
    <span
      style={{
        color: textColor,
        opacity: 0.9,
        fontWeight: 900,
        fontSize: Math.round(24 * scaleFactor),
        letterSpacing: "0.14em",
        textTransform: "uppercase",
      }}
    >
      {brandName || "MOTION"}
    </span>
    {eyebrow ? (
      <span
        style={{
          padding: `${6 * scaleFactor}px ${18 * scaleFactor}px`,
          borderRadius: 999,
          background: accentColor,
          color: "#0F172A",
          fontWeight: 900,
          fontSize: Math.round(22 * scaleFactor),
          letterSpacing: "0.06em",
        }}
      >
        {eyebrow}
      </span>
    ) : null}
  </div>
);

const HeroMediaCard: React.FC<{
  imageUrl?: string;
  brandName: string;
  accentColor: string;
  size: number;
  width?: number;
  height?: number;
  shineProgress?: number;
  radiusRatio?: number;
}> = ({ imageUrl, brandName, accentColor, size, width, height, shineProgress = -1, radiusRatio = 0.06 }) => {
  const cardW = width ?? size;
  const cardH = height ?? size;
  const baseDim = Math.min(cardW, cardH);
  return (
    <div
      style={{
        position: "relative",
        width: cardW,
        height: cardH,
        borderRadius: Math.round(baseDim * radiusRatio),
        overflow: "hidden",
        boxShadow: "0 30px 76px rgba(0,0,0,0.48)",
        border: `2px solid rgba(255,255,255,0.24)`,
        background: imageUrl
          ? "#0F172A"
          : `radial-gradient(circle at 28% 22%, ${accentColor}66, rgba(15,23,42,0.96) 72%)`,
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      {imageUrl ? (
        <Img src={imageUrl} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
      ) : (
        <div style={{ textAlign: "center", padding: 28 }}>
          <div
            style={{
              width: baseDim * 0.34,
              height: baseDim * 0.34,
              margin: "0 auto 20px",
              borderRadius: "28%",
              background: `linear-gradient(135deg, ${accentColor}, #FFFFFF33)`,
              transform: "rotate(12deg)",
              boxShadow: `0 16px 40px ${accentColor}55`,
            }}
          />
          <div style={{ color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(baseDim * 0.1), letterSpacing: "-0.02em" }}>
            {brandName || "MOTION"}
          </div>
        </div>
      )}
      {shineProgress >= 0 && shineProgress <= 1 ? (
        <div
          style={{
            position: "absolute",
            inset: 0,
            pointerEvents: "none",
            background: `linear-gradient(115deg, transparent ${(shineProgress * 140 - 40).toFixed(1)}%, rgba(255,255,255,0.48) ${(shineProgress * 140 - 15).toFixed(1)}%, transparent ${(shineProgress * 140 + 10).toFixed(1)}%)`,
            mixBlendMode: "screen",
          }}
        />
      ) : null}
    </div>
  );
};

const FooterMark: React.FC<{ brandName: string; disclaimer: string; textColor: string; scaleFactor: number }> = ({
  brandName,
  disclaimer,
  textColor,
  scaleFactor,
}) => {
  if (!brandName && !disclaimer) return null;
  return (
    <div
      style={{
        position: "absolute",
        left: 48 * scaleFactor,
        right: 48 * scaleFactor,
        bottom: 30 * scaleFactor,
        display: "flex",
        justifyContent: "space-between",
        alignItems: "center",
        color: textColor,
        opacity: 0.72,
        fontSize: Math.round(22 * scaleFactor),
        fontWeight: 600,
      }}
    >
      <span>{disclaimer}</span>
      <span style={{ letterSpacing: "0.08em", fontWeight: 800 }}>{brandName}</span>
    </div>
  );
};

// 1. Hero Reveal (#51)
const HeroRevealScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;

  const rise = spring({ frame, fps, config: { damping: 13, stiffness: 130, mass: 0.9 } });
  const ctaIn = spring({ frame: Math.max(0, frame - 24), fps, config: { damping: 14, stiffness: 170 } });
  const flash = interpolate(frame, [10, 18, 32], [0, 0.28, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const shine = interpolate(frame, [22, 66], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const cardW = isWide ? width * 0.45 : width * 0.86;
  const cardH = isWide ? height * 0.74 : height * 0.46;

  const showBuiltinRays = !p.bgFx || p.bgFx === "auto";
  const sparkles = !p.overlayFx?.includes("sparkles")
    ? Array.from({ length: 12 }).map((_, i) => {
        const x = random(`hr-x-${i}`) * 90 + 5;
        const y = random(`hr-y-${i}`) * 84 + 8;
        const sz = (14 + random(`hr-s-${i}`) * 24) * s;
        const phase = (frame + i * 9) % 45;
        const op = interpolate(phase, [0, 22, 45], [0.1, 0.85, 0.1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
        return <Sparkle key={i} size={sz} color={p.accentColor} opacity={op} style={{ left: `${x}%`, top: `${y}%` }} />;
      })
    : null;

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden" }}>
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.22} />
      {showBuiltinRays ? (
        <div
          style={{
            position: "absolute",
            left: "50%",
            top: "44%",
            width: Math.max(width, height) * 1.9,
            height: Math.max(width, height) * 1.9,
            transform: `translate(-50%, -50%) rotate(${(frame * 0.45).toFixed(2)}deg)`,
            background: `repeating-conic-gradient(from 0deg, ${p.accentColor}26 0deg 10deg, transparent 10deg 24deg)`,
            WebkitMaskImage: "radial-gradient(circle, rgba(0,0,0,0.92) 0%, transparent 64%)",
            maskImage: "radial-gradient(circle, rgba(0,0,0,0.92) 0%, transparent 64%)",
          }}
        />
      ) : null}
      {sparkles}

      <AbsoluteFill
        style={{
          display: "flex",
          flexDirection: isWide ? "row" : "column",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 32 * s,
          padding: isWide ? `${56 * s}px ${64 * s}px ${76 * s}px` : `${64 * s}px ${56 * s}px ${92 * s}px`,
        }}
      >
        {!isWide ? (
          <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow} accentColor={p.accentColor} textColor={p.textColor} scaleFactor={s} />
        ) : null}

        <div
          style={{
            transform: `translateY(${interpolate(rise, [0, 1], [120, 0]).toFixed(1)}px) scale(${interpolate(rise, [0, 1], [0.84, 1]).toFixed(3)})`,
            opacity: interpolate(frame, [0, 12], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
          }}
        >
          <HeroMediaCard
            imageUrl={p.heroImageUrl}
            brandName={p.brandName}
            accentColor={p.accentColor}
            size={Math.min(cardW, cardH)}
            width={cardW}
            height={cardH}
            shineProgress={shine}
          />
        </div>

        <div
          style={{
            width: isWide ? width * 0.45 : "100%",
            textAlign: isWide ? "left" : "center",
            display: "flex",
            flexDirection: "column",
            alignItems: isWide ? "flex-start" : "center",
            gap: 18 * s,
          }}
        >
          {isWide && p.eyebrow ? (
            <div
              style={{
                display: "inline-block",
                padding: `${8 * s}px ${22 * s}px`,
                borderRadius: 999,
                background: p.accentColor,
                color: "#0F172A",
                fontWeight: 900,
                fontSize: Math.round(28 * s),
                letterSpacing: "0.06em",
              }}
            >
              {p.eyebrow}
            </div>
          ) : null}
          <AnimatedText
            text={p.headline}
            anim={p.textAnim}
            delay={10}
            accentColor={p.accentColor}
            style={{
              color: p.textColor,
              fontWeight: 900,
              fontSize: Math.round((isWide ? 80 : 92) * s),
              lineHeight: 1.1,
              letterSpacing: "-0.03em",
              wordBreak: "keep-all",
              textShadow: "0 8px 30px rgba(0,0,0,0.35)",
            }}
          />
          {p.subheadline ? (
            <div
              style={{
                color: p.textColor,
                opacity: 0.88,
                fontWeight: 600,
                fontSize: Math.round(38 * s),
                lineHeight: 1.38,
                wordBreak: "keep-all",
              }}
            >
              {p.subheadline}
            </div>
          ) : null}
          {p.ctaText ? (
            <div
              style={{
                marginTop: 8 * s,
                width: isWide ? undefined : "100%",
                padding: `${20 * s}px ${44 * s}px`,
                borderRadius: 999,
                border: `2.5px solid ${p.accentColor}`,
                background: `${p.accentColor}22`,
                color: p.textColor,
                fontWeight: 900,
                fontSize: Math.round(34 * s),
                textAlign: "center",
                transform: `scale(${interpolate(ctaIn, [0, 1], [0.86, 1]).toFixed(3)})`,
              }}
            >
              {p.ctaText}
            </div>
          ) : null}
        </div>
      </AbsoluteFill>
      {flash > 0 ? <AbsoluteFill style={{ backgroundColor: "#FFFFFF", opacity: flash, pointerEvents: "none" }} /> : null}
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 2. Shorts Beat 120BPM (#54)
const ShortsBeatScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const words = p.beatWords.length > 0 ? p.beatWords : ["오늘", "기분", "리프레시"];
  const beatLen = 15;
  const dropFrame = words.length * beatLen;
  const isWordPhase = frame < dropFrame;
  const beatIdx = Math.min(words.length - 1, Math.floor(frame / beatLen));
  const localBeat = frame - beatIdx * beatLen;
  const paletteCycle = [p.secondaryColor, p.primaryColor, p.accentColor];
  const bg = paletteCycle[beatIdx % paletteCycle.length];
  const isAccentBg = isWordPhase && beatIdx % paletteCycle.length === 2;
  const fg = isAccentBg ? "#0F172A" : p.textColor;

  const slam = spring({ frame: localBeat, fps, config: { damping: 9, stiffness: 260 } });
  const dropF = Math.max(0, frame - dropFrame);
  const dropSp = spring({ frame: dropF, fps, config: { damping: 7, stiffness: 150, mass: 0.85 } });
  const wobble = Math.sin(dropF * 0.45) * Math.exp(-dropF / 18) * 10;
  const pulse = dropF > 10 ? 1 + (1 - ((dropF % beatLen) / beatLen)) * 0.04 : 1;
  const cardW = isWide ? width * 0.46 : width * 0.84;
  const cardH = isWide ? height * 0.7 : height * 0.45;

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden" }}>
      {isWordPhase ? (
        <AbsoluteFill style={{ backgroundColor: bg, alignItems: "center", justifyContent: "space-between", padding: `${72 * s}px ${56 * s}px ${96 * s}px` }}>
          <div style={{ width: "100%", display: "flex", justifyContent: "space-between", alignItems: "center", color: fg, opacity: 0.75, fontWeight: 900, fontSize: Math.round(28 * s), letterSpacing: "0.14em" }}>
            <span>{p.brandName || "BEAT"}</span>
            <span>{`${String(beatIdx + 1).padStart(2, "0")} / ${String(words.length).padStart(2, "0")}`}</span>
          </div>
          <div style={{ position: "relative", display: "flex", alignItems: "center", justifyContent: "center", width: "100%" }}>
            <div
              style={{
                position: "absolute",
                fontSize: Math.round(220 * s),
                fontWeight: 900,
                color: "transparent",
                WebkitTextStroke: `3px ${fg}33`,
                letterSpacing: "-0.04em",
                whiteSpace: "nowrap",
                transform: `scale(${interpolate(slam, [0, 1], [1.45, 1.05]).toFixed(3)})`,
              }}
            >
              {words[beatIdx]}
            </div>
            <div
              style={{
                position: "relative",
                fontSize: Math.round(172 * s),
                fontWeight: 900,
                color: fg,
                letterSpacing: "-0.04em",
                transform: `scale(${interpolate(slam, [0, 1], [1.95, 1]).toFixed(3)}) rotate(${beatIdx % 2 === 0 ? -3 : 3}deg)`,
                textAlign: "center",
                wordBreak: "keep-all",
              }}
            >
              {words[beatIdx]}
            </div>
          </div>
          <div style={{ width: "100%", display: "flex", gap: 12 * s }}>
            {words.map((_, i) => (
              <div key={i} style={{ flex: 1, height: 10 * s, borderRadius: 999, background: i <= beatIdx ? fg : `${fg}33` }} />
            ))}
          </div>
        </AbsoluteFill>
      ) : (
        <AbsoluteFill style={{ overflow: "hidden" }}>
          <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.24} />
          <AbsoluteFill
            style={{
              display: "flex",
              flexDirection: isWide ? "row" : "column",
              alignItems: "center",
              justifyContent: "space-between",
              gap: 28 * s,
              padding: `${64 * s}px ${56 * s}px ${92 * s}px`,
            }}
          >
            {!isWide ? (
              <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow} accentColor={p.accentColor} textColor={p.textColor} scaleFactor={s} />
            ) : null}
            <div
              style={{
                transform: `translateY(${interpolate(dropSp, [0, 1], [-280, 0]).toFixed(1)}px) rotate(${wobble.toFixed(2)}deg) scale(${pulse.toFixed(3)})`,
              }}
            >
              <HeroMediaCard
                imageUrl={p.heroImageUrl}
                brandName={p.brandName}
                accentColor={p.accentColor}
                size={Math.min(cardW, cardH)}
                width={cardW}
                height={cardH}
              />
            </div>
            <div style={{ textAlign: isWide ? "left" : "center", width: isWide ? width * 0.44 : "100%" }}>
              <AnimatedText
                text={p.headline}
                anim={p.textAnim}
                delay={dropFrame}
                accentColor={p.accentColor}
                style={{ color: p.textColor, fontWeight: 900, fontSize: Math.round(84 * s), lineHeight: 1.12, letterSpacing: "-0.03em", wordBreak: "keep-all" }}
              />
              {p.subheadline ? (
                <div style={{ color: p.textColor, opacity: 0.88, fontWeight: 600, fontSize: Math.round(36 * s), marginTop: 14 * s }}>
                  {p.subheadline}
                </div>
              ) : null}
              {p.ctaText ? (
                <div
                  style={{
                    marginTop: 28 * s,
                    width: isWide ? undefined : "100%",
                    display: "inline-block",
                    padding: `${20 * s}px ${40 * s}px`,
                    borderRadius: 999,
                    background: p.accentColor,
                    color: "#0F172A",
                    fontWeight: 900,
                    fontSize: Math.round(34 * s),
                    transform: `scale(${pulse.toFixed(3)})`,
                  }}
                >
                  {p.ctaText}
                </div>
              ) : null}
            </div>
          </AbsoluteFill>
        </AbsoluteFill>
      )}
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={isWordPhase ? fg : p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 3. Feature Callout (#53)
const FeatureCalloutScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const heroIn = spring({ frame, fps, config: { damping: 14, stiffness: 130 } });
  const cardW = isWide ? width * 0.48 : width * 0.84;
  const cardH = isWide ? height * 0.66 : height * 0.48;
  const callouts = (p.callouts.length > 0
    ? p.callouts
    : [
        { label: "핵심 장점 1", detail: "설명 입력", x_pct: 32, y_pct: 38 },
        { label: "핵심 장점 2", detail: "설명 입력", x_pct: 68, y_pct: 52 },
        { label: "핵심 장점 3", detail: "설명 입력", x_pct: 36, y_pct: 66 },
      ]
  ).slice(0, 3);

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden" }}>
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.2} />
      <div style={{ position: "absolute", top: 56 * s, left: 52 * s, right: 52 * s, textAlign: "center" }}>
        {p.eyebrow ? (
          <div style={{ color: p.accentColor, fontWeight: 800, fontSize: Math.round(28 * s), letterSpacing: "0.08em", marginBottom: 8 * s }}>
            {p.eyebrow}
          </div>
        ) : null}
        <AnimatedText
          text={p.headline}
          anim={p.textAnim}
          delay={4}
          accentColor={p.accentColor}
          style={{ color: p.textColor, fontWeight: 900, fontSize: Math.round(74 * s), letterSpacing: "-0.03em", wordBreak: "keep-all" }}
        />
      </div>

      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", paddingTop: 40 * s }}>
        <div
          style={{
            transform: `scale(${interpolate(heroIn, [0, 1], [0.88, 1]).toFixed(3)})`,
            opacity: interpolate(frame, [0, 14], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
          }}
        >
          <HeroMediaCard
            imageUrl={p.heroImageUrl}
            brandName={p.brandName}
            accentColor={p.accentColor}
            size={Math.min(cardW, cardH)}
            width={cardW}
            height={cardH}
          />
        </div>
      </AbsoluteFill>

      <svg width={width} height={height} style={{ position: "absolute", inset: 0, pointerEvents: "none" }}>
        {callouts.map((c, idx) => {
          const delay = 14 + idx * 16;
          const prog = interpolate(frame, [delay, delay + 20], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
          const ax = (Math.max(15, Math.min(85, c.x_pct)) / 100) * width;
          const ay = (Math.max(22, Math.min(78, c.y_pct)) / 100) * height;
          const goRight = ax >= width * 0.5;
          const bx = goRight ? Math.min(width - 80 * s, ax + 110 * s) : Math.max(80 * s, ax - 110 * s);
          const by = ay + (idx === 0 ? -50 * s : idx === 1 ? 0 : 60 * s);
          const cx = goRight ? width - 48 * s : 48 * s;
          const d = `M ${ax} ${ay} L ${bx} ${by} L ${cx} ${by}`;
          const totalLen = 600;
          const pulseR = 12 + ((frame + idx * 12) % 30) * 1.1;
          const pulseOp = interpolate((frame + idx * 12) % 30, [0, 30], [0.85, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
          return (
            <g key={idx}>
              <circle cx={ax} cy={ay} r={pulseR * s} fill="none" stroke={p.accentColor} strokeWidth={3 * s} opacity={prog > 0.05 ? pulseOp : 0} />
              <circle cx={ax} cy={ay} r={9 * s} fill={p.accentColor} opacity={prog > 0 ? 1 : 0} />
              <path
                d={d}
                fill="none"
                stroke={p.accentColor}
                strokeWidth={4 * s}
                strokeLinecap="round"
                strokeDasharray={totalLen}
                strokeDashoffset={totalLen * (1 - prog)}
              />
            </g>
          );
        })}
      </svg>

      {callouts.map((c, idx) => {
        const delay = 24 + idx * 16;
        const cardSp = spring({ frame: Math.max(0, frame - delay), fps, config: { damping: 14, stiffness: 180 } });
        const ax = (Math.max(15, Math.min(85, c.x_pct)) / 100) * width;
        const ay = (Math.max(22, Math.min(78, c.y_pct)) / 100) * height;
        const goRight = ax >= width * 0.5;
        const by = ay + (idx === 0 ? -50 * s : idx === 1 ? 0 : 60 * s);
        return (
          <div
            key={idx}
            style={{
              position: "absolute",
              top: by - 48 * s,
              left: goRight ? undefined : 48 * s,
              right: goRight ? 48 * s : undefined,
              background: "rgba(15,23,42,0.88)",
              border: `2px solid ${p.accentColor}CC`,
              borderRadius: 18 * s,
              padding: `${14 * s}px ${24 * s}px`,
              maxWidth: width * 0.44,
              opacity: interpolate(frame, [delay, delay + 10], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
              transform: `scale(${interpolate(cardSp, [0, 1], [0.85, 1]).toFixed(3)})`,
              backdropFilter: "blur(8px)",
            }}
          >
            <div style={{ color: p.accentColor, fontWeight: 900, fontSize: Math.round(32 * s) }}>{c.label}</div>
            {c.detail ? (
              <div style={{ color: "#FFFFFF", opacity: 0.92, fontWeight: 600, fontSize: Math.round(25 * s), marginTop: 4 * s }}>
                {c.detail}
              </div>
            ) : null}
          </div>
        );
      })}

      {(p.subheadline || p.ctaText) ? (
        <div
          style={{
            position: "absolute",
            left: 52 * s,
            right: 52 * s,
            bottom: 84 * s,
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 18 * s,
            padding: `${18 * s}px ${28 * s}px`,
            borderRadius: 20 * s,
            background: "rgba(15,23,42,0.78)",
            border: `1.5px solid ${p.accentColor}66`,
            backdropFilter: "blur(10px)",
          }}
        >
          <span style={{ color: "#FFFFFF", fontWeight: 700, fontSize: Math.round(28 * s) }}>{p.subheadline || p.brandName}</span>
          {p.ctaText ? (
            <span style={{ padding: `${10 * s}px ${24 * s}px`, borderRadius: 999, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(26 * s), whiteSpace: "nowrap" }}>
              {p.ctaText}
            </span>
          ) : null}
        </div>
      ) : null}
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 4. Discount Promo (#55)
const DiscountPromoScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const marqueeOffset = (frame * 5) % 420;
  const pendRot = Math.sin(frame * 0.16) * Math.exp(-frame / 65) * 12;
  const strikeProg = interpolate(frame, [26, 44], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const newPriceSp = spring({ frame: Math.max(0, frame - 40), fps, config: { damping: 10, stiffness: 200 } });
  const cardW = isWide ? width * 0.4 : width * 0.8;
  const cardH = isWide ? height * 0.56 : height * 0.42;
  const starPoints = Array.from({ length: 44 })
    .map((_, i) => {
      const r = i % 2 === 0 ? 50 : 39;
      const a = (i / 44) * Math.PI * 2;
      return `${50 + Math.cos(a) * r},${50 + Math.sin(a) * r}`;
    })
    .join(" ");

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden" }}>
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.2} />
      {/* Top infinite marquee ribbon */}
      <div
        style={{
          position: "absolute",
          top: 38 * s,
          left: 0,
          right: 0,
          background: p.accentColor,
          color: "#0F172A",
          padding: `${12 * s}px 0`,
          overflow: "hidden",
          whiteSpace: "nowrap",
          fontWeight: 900,
          fontSize: Math.round(28 * s),
          letterSpacing: "0.08em",
        }}
      >
        <div style={{ display: "inline-block", transform: `translateX(${-marqueeOffset}px)` }}>
          {`${p.marqueeText || "SPECIAL PROMOTION"}   •   `.repeat(8)}
        </div>
      </div>

      {/* Bottom opposing marquee ribbon */}
      <div
        style={{
          position: "absolute",
          bottom: 72 * s,
          left: 0,
          right: 0,
          background: "rgba(15,23,42,0.82)",
          borderTop: `2px solid ${p.accentColor}`,
          borderBottom: `2px solid ${p.accentColor}`,
          color: p.accentColor,
          padding: `${10 * s}px 0`,
          overflow: "hidden",
          whiteSpace: "nowrap",
          fontWeight: 900,
          fontSize: Math.round(24 * s),
          letterSpacing: "0.1em",
        }}
      >
        <div style={{ display: "inline-block", transform: `translateX(${marqueeOffset - 420}px)` }}>
          {`${p.discountBadge || "LIMITED OFFER"}   ✦   ${p.brandName || "SPECIAL"}   ✦   `.repeat(8)}
        </div>
      </div>

      <AbsoluteFill
        style={{
          display: "flex",
          flexDirection: isWide ? "row" : "column",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 28 * s,
          padding: `${118 * s}px ${56 * s}px ${144 * s}px`,
        }}
      >
        <div style={{ position: "relative", transformOrigin: "50% 0%", transform: `rotate(${pendRot.toFixed(2)}deg)` }}>
          <HeroMediaCard
            imageUrl={p.heroImageUrl}
            brandName={p.brandName}
            accentColor={p.accentColor}
            size={Math.min(cardW, cardH)}
            width={cardW}
            height={cardH}
          />
          {p.discountBadge ? (
            <div
              style={{
                position: "absolute",
                top: -46 * s,
                right: -46 * s,
                width: 216 * s,
                height: 216 * s,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              <svg viewBox="0 0 100 100" style={{ position: "absolute", inset: 0, transform: `rotate(${(frame * 0.85).toFixed(1)}deg)` }}>
                <polygon points={starPoints} fill="#EF4444" stroke="#FFFFFF" strokeWidth="2.5" />
              </svg>
              <span style={{ position: "relative", color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(42 * s), textAlign: "center", lineHeight: 1.05 }}>
                {p.discountBadge}
              </span>
            </div>
          ) : null}
        </div>

        <div style={{ textAlign: isWide ? "left" : "center", width: isWide ? width * 0.46 : "100%" }}>
          <AnimatedText
            text={p.headline}
            anim={p.textAnim}
            delay={8}
            accentColor={p.accentColor}
            style={{ color: p.textColor, fontWeight: 900, fontSize: Math.round(70 * s), letterSpacing: "-0.03em", wordBreak: "keep-all" }}
          />
          <div style={{ marginTop: 18 * s, display: "flex", alignItems: "center", justifyContent: isWide ? "flex-start" : "center", gap: 28 * s, flexWrap: "wrap" }}>
            {p.originalPrice ? (
              <div style={{ position: "relative", color: p.textColor, opacity: 0.65, fontSize: Math.round(54 * s), fontWeight: 700 }}>
                {p.originalPrice}
                <div
                  style={{
                    position: "absolute",
                    left: -6,
                    right: -6,
                    top: "50%",
                    height: 7 * s,
                    background: "#EF4444",
                    transformOrigin: "left center",
                    transform: `rotate(-6deg) scaleX(${strikeProg.toFixed(3)})`,
                    borderRadius: 4,
                  }}
                />
              </div>
            ) : null}
            {p.salePrice ? (
              <div
                style={{
                  color: p.accentColor,
                  fontSize: Math.round(112 * s),
                  fontWeight: 900,
                  letterSpacing: "-0.03em",
                  lineHeight: 1,
                  opacity: interpolate(frame, [40, 48], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
                  transform: `scale(${interpolate(newPriceSp, [0, 1], [1.55, 1]).toFixed(3)})`,
                }}
              >
                {p.salePrice}
              </div>
            ) : null}
          </div>
          {p.ctaText ? (
            <div
              style={{
                marginTop: 28 * s,
                width: isWide ? undefined : "100%",
                display: "inline-block",
                padding: `${18 * s}px ${44 * s}px`,
                borderRadius: 999,
                background: p.accentColor,
                color: "#0F172A",
                fontWeight: 900,
                fontSize: Math.round(34 * s),
              }}
            >
              {p.ctaText}
            </div>
          ) : null}
        </div>
      </AbsoluteFill>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 5. Product Carousel (#52 & #57)
const ProductCarouselScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height, durationInFrames } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const items =
    p.items.length > 0
      ? p.items
      : [
          { name: p.headline || "시그니처 A", tag: "BEST", price: "", bg_color: p.primaryColor, imageUrl: p.heroImageUrl },
          { name: "시그니처 B", tag: "NEW", price: "", bg_color: "#312E81", imageUrl: p.heroImageUrl },
          { name: "시그니처 C", tag: "HOT", price: "", bg_color: "#14532D", imageUrl: p.heroImageUrl },
        ];
  const stepFrames = Math.max(28, durationInFrames / Math.max(1, items.length));
  let pos = 0;
  for (let i = 1; i < items.length; i++) {
    pos += spring({ frame: Math.max(0, frame - Math.round(i * stepFrames)), fps, config: { damping: 16, stiffness: 110 } });
  }
  const activeIdx = Math.min(items.length - 1, Math.round(pos));
  const bg =
    items.length > 1
      ? interpolateColors(pos, items.map((_, i) => i), items.map((it) => it.bg_color || p.primaryColor))
      : items[0].bg_color || p.primaryColor;
  const cardW = isWide ? width * 0.44 : width * 0.68;
  const cardH = isWide ? height * 0.62 : height * 0.48;

  return (
    <AbsoluteFill
      style={{
        background: `radial-gradient(circle at 50% 45%, ${bg}, #0B0D14 84%)`,
        fontFamily: KOREAN_FONT_STACK,
        overflow: "hidden",
      }}
    >
      <div
        style={{
          position: "absolute",
          top: "8%",
          left: "50%",
          transform: "translateX(-50%)",
          fontSize: Math.round(440 * s),
          fontWeight: 900,
          color: "rgba(255,255,255,0.08)",
          letterSpacing: "-0.05em",
          lineHeight: 1,
        }}
      >
        {String(activeIdx + 1).padStart(2, "0")}
      </div>
      <div style={{ position: "absolute", top: 58 * s, left: 0, right: 0, display: "flex", justifyContent: "center", gap: 14 * s }}>
        {items.map((_, i) => (
          <div
            key={i}
            style={{
              width: i === activeIdx ? 54 * s : 16 * s,
              height: 14 * s,
              borderRadius: 999,
              background: i === activeIdx ? p.accentColor : "rgba(255,255,255,0.3)",
            }}
          />
        ))}
      </div>
      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", perspective: 1200, paddingBottom: 110 * s }}>
        {items.map((item, i) => {
          const offset = i - pos;
          const dist = Math.abs(offset);
          const sc = Math.max(0.66, 1 - dist * 0.24);
          const tx = offset * (cardW * 0.82);
          return (
            <div
              key={i}
              style={{
                position: "absolute",
                transform: `translateX(${tx.toFixed(1)}px) scale(${sc.toFixed(3)}) rotateY(${(-offset * 18).toFixed(1)}deg)`,
                filter: `blur(${Math.min(7, dist * 4).toFixed(1)}px)`,
                opacity: Math.max(0.24, 1 - dist * 0.52),
                zIndex: Math.round(100 - dist * 20),
              }}
            >
              <HeroMediaCard
                imageUrl={item.imageUrl || p.heroImageUrl}
                brandName={item.name}
                accentColor={p.accentColor}
                size={Math.min(cardW, cardH)}
                width={cardW}
                height={cardH}
              />
              {/* Floor reflection */}
              <div
                style={{
                  position: "absolute",
                  top: "101%",
                  left: 0,
                  right: 0,
                  height: cardH * 0.22,
                  overflow: "hidden",
                  transform: "scaleY(-1)",
                  opacity: 0.22,
                  WebkitMaskImage: "linear-gradient(to top, rgba(0,0,0,0.85), transparent)",
                  maskImage: "linear-gradient(to top, rgba(0,0,0,0.85), transparent)",
                  pointerEvents: "none",
                }}
              >
                <HeroMediaCard
                  imageUrl={item.imageUrl || p.heroImageUrl}
                  brandName={item.name}
                  accentColor={p.accentColor}
                  size={Math.min(cardW, cardH)}
                  width={cardW}
                  height={cardH}
                />
              </div>
            </div>
          );
        })}
      </AbsoluteFill>
      <div
        style={{
          position: "absolute",
          bottom: 84 * s,
          left: 48 * s,
          right: 48 * s,
          padding: `${22 * s}px ${32 * s}px`,
          borderRadius: 24 * s,
          background: "rgba(11,13,20,0.72)",
          border: `1.5px solid ${p.accentColor}66`,
          backdropFilter: "blur(10px)",
          textAlign: "center",
        }}
      >
        {items[activeIdx]?.tag ? (
          <div style={{ display: "inline-block", padding: `${6 * s}px ${20 * s}px`, borderRadius: 999, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(24 * s), marginBottom: 10 * s }}>
            {items[activeIdx].tag}
          </div>
        ) : null}
        <div style={{ color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(68 * s), letterSpacing: "-0.02em" }}>
          {items[activeIdx]?.name || p.headline}
        </div>
        {items[activeIdx]?.price ? (
          <div style={{ color: p.accentColor, fontWeight: 900, fontSize: Math.round(48 * s), marginTop: 6 * s }}>
            {items[activeIdx].price}
          </div>
        ) : null}
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor="#FFFFFF" scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 6. Kinetic Story (#45 + #12)
const KineticStoryScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const cardSp = spring({ frame, fps, config: { damping: 14, stiffness: 110 } });
  const rotY = interpolate(cardSp, [0, 1], [-46, 0]);
  const shine = interpolate(frame, [20, 65], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const tags = p.beatWords.length > 0 ? p.beatWords.slice(0, 3) : ["POINT 01", "POINT 02", "POINT 03"];

  return (
    <AbsoluteFill
      style={{
        fontFamily: KOREAN_FONT_STACK,
        alignItems: "center",
        justifyContent: "center",
        perspective: 1200,
        padding: `${56 * s}px ${48 * s}px ${84 * s}px`,
      }}
    >
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.28} />
      <div
        style={{
          position: "relative",
          width: "92%",
          minHeight: "80%",
          background: "rgba(15, 23, 42, 0.8)",
          border: `2px solid ${p.accentColor}77`,
          borderRadius: 38 * s,
          padding: `${58 * s}px ${54 * s}px`,
          boxShadow: "0 36px 90px rgba(0,0,0,0.48)",
          transform: `rotateY(${rotY.toFixed(2)}deg) scale(${interpolate(cardSp, [0, 1], [0.9, 1]).toFixed(3)})`,
          overflow: "hidden",
          backdropFilter: "blur(12px)",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          gap: 28 * s,
        }}
      >
        <div
          style={{
            position: "absolute",
            inset: 0,
            background: `linear-gradient(115deg, transparent ${(shine * 150 - 40).toFixed(1)}%, rgba(255,255,255,0.22) ${(shine * 150 - 15).toFixed(1)}%, transparent ${(shine * 150 + 10).toFixed(1)}%)`,
            pointerEvents: "none",
          }}
        />
        <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow || "STORY"} accentColor={p.accentColor} textColor="#FFFFFF" scaleFactor={s} />

        <div>
          <AnimatedText
            text={p.headline}
            anim={p.textAnim || "highlighter"}
            delay={10}
            accentColor={p.accentColor}
            style={{ color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(90 * s), lineHeight: 1.14, letterSpacing: "-0.03em", wordBreak: "keep-all" }}
          />
          <div style={{ width: 96 * s, height: 8 * s, background: p.accentColor, borderRadius: 999, margin: `${28 * s}px 0` }} />
          {p.subheadline ? (
            <div style={{ color: "#FFFFFF", opacity: 0.88, fontWeight: 600, fontSize: Math.round(40 * s), lineHeight: 1.44, wordBreak: "keep-all" }}>
              {p.subheadline}
            </div>
          ) : null}
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 24 * s }}>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 14 * s }}>
            {tags.map((tag, i) => {
              const tSp = spring({ frame: Math.max(0, frame - (24 + i * 9)), fps, config: { damping: 14, stiffness: 180 } });
              return (
                <div
                  key={i}
                  style={{
                    padding: `${12 * s}px ${26 * s}px`,
                    borderRadius: 999,
                    background: "rgba(255,255,255,0.12)",
                    border: `2px solid ${p.accentColor}99`,
                    color: "#FFFFFF",
                    fontWeight: 800,
                    fontSize: Math.round(30 * s),
                    transform: `scale(${interpolate(tSp, [0, 1], [0.75, 1]).toFixed(3)})`,
                    opacity: interpolate(frame, [24 + i * 9, 32 + i * 9], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
                  }}
                >
                  {tag}
                </div>
              );
            })}
          </div>
          {p.ctaText ? (
            <div
              style={{
                width: "100%",
                padding: `${20 * s}px ${36 * s}px`,
                borderRadius: 20 * s,
                background: p.accentColor,
                color: "#0F172A",
                fontWeight: 900,
                fontSize: Math.round(34 * s),
                textAlign: "center",
              }}
            >
              {p.ctaText} →
            </div>
          ) : null}
        </div>
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 7. Split Showcase (NEW)
const SplitShowcaseScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height, durationInFrames } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const slideIn = spring({ frame, fps, config: { damping: 15, stiffness: 120 } });
  const zoom = interpolate(frame, [0, Math.max(1, durationInFrames)], [1.02, 1.15], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, display: "flex", flexDirection: isWide ? "row" : "column", overflow: "hidden", backgroundColor: p.secondaryColor }}>
      <div
        style={{
          position: "relative",
          flex: 1.12,
          overflow: "hidden",
          transform: isWide
            ? `translateX(${interpolate(slideIn, [0, 1], [-80, 0]).toFixed(1)}px)`
            : `translateY(${interpolate(slideIn, [0, 1], [-80, 0]).toFixed(1)}px)`,
          clipPath: isWide
            ? "polygon(0 0, 100% 0, 88% 100%, 0 100%)"
            : "polygon(0 0, 100% 0, 100% 88%, 0 100%)",
        }}
      >
        {p.heroImageUrl ? (
          <Img src={p.heroImageUrl} style={{ width: "100%", height: "100%", objectFit: "cover", transform: `scale(${zoom.toFixed(3)})` }} />
        ) : (
          <AbsoluteFill
            style={{
              background: `linear-gradient(135deg, ${p.accentColor}, ${p.primaryColor})`,
              alignItems: "center",
              justifyContent: "center",
              color: "#FFFFFF",
              fontSize: Math.round(104 * s),
              fontWeight: 900,
              letterSpacing: "-0.04em",
            }}
          >
            {p.brandName || "SPLIT"}
          </AbsoluteFill>
        )}
        <div style={{ position: "absolute", inset: 0, background: "linear-gradient(180deg, transparent 55%, rgba(0,0,0,0.45))" }} />
      </div>

      <div
        style={{
          flex: 0.88,
          display: "flex",
          flexDirection: "column",
          justifyContent: "center",
          padding: `${52 * s}px ${62 * s}px ${84 * s}px`,
          textAlign: "left",
          background: `linear-gradient(160deg, ${p.secondaryColor}, ${p.primaryColor})`,
        }}
      >
        {p.eyebrow ? (
          <div style={{ display: "inline-block", alignSelf: "flex-start", padding: `${8 * s}px ${20 * s}px`, borderRadius: 8, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(26 * s), marginBottom: 20 * s }}>
            {p.eyebrow}
          </div>
        ) : null}
        <AnimatedText
          text={p.headline}
          anim={p.textAnim}
          delay={8}
          accentColor={p.accentColor}
          style={{ color: p.textColor, fontWeight: 900, fontSize: Math.round((isWide ? 76 : 84) * s), lineHeight: 1.1, letterSpacing: "-0.03em", wordBreak: "keep-all" }}
        />
        <div style={{ width: 84 * s, height: 7 * s, background: p.accentColor, borderRadius: 999, margin: `${24 * s}px 0` }} />
        {p.subheadline ? (
          <div style={{ color: p.textColor, opacity: 0.88, fontWeight: 600, fontSize: Math.round(35 * s), lineHeight: 1.4, wordBreak: "keep-all" }}>
            {p.subheadline}
          </div>
        ) : null}
        {p.ctaText ? (
          <div style={{ marginTop: 30 * s, color: p.accentColor, fontWeight: 900, fontSize: Math.round(34 * s) }}>
            → {p.ctaText}
          </div>
        ) : null}
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 8. Stat Counter (NEW)
const StatCounterScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const rawStat = String(p.statValue || p.salePrice || "98%").trim();
  const m = rawStat.match(/^([^0-9.-]*)([0-9,.]+)(.*)$/);
  const prefix = m ? m[1] : "";
  const numTarget = m ? Number(m[2].replace(/,/g, "")) || 98 : 98;
  const suffix = m ? m[3] : rawStat ? "" : "%";
  const isFloat = m ? m[2].includes(".") : false;

  const prog = interpolate(frame, [6, 48], [0, 1], {
    easing: Easing.out(Easing.cubic),
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
  const curVal = numTarget * prog;
  const formatted = isFloat ? curVal.toFixed(1) : Math.round(curVal).toLocaleString("en-US");
  const radius = 250 * s;
  const circ = 2 * Math.PI * radius;
  const ringProg = Math.min(1, prog * (suffix === "%" ? Math.min(1, numTarget / 100) : 0.86));
  const bars = [
    { val: 0.72, lbl: p.beatWords[0] || "REACH" },
    { val: 0.94, lbl: p.beatWords[1] || "GROWTH" },
    { val: 0.81, lbl: p.beatWords[2] || "RETENTION" },
  ];

  return (
    <AbsoluteFill
      style={{
        fontFamily: KOREAN_FONT_STACK,
        alignItems: "center",
        justifyContent: "space-between",
        padding: `${72 * s}px ${56 * s}px ${98 * s}px`,
      }}
    >
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.18} />
      <div style={{ width: "100%", textAlign: "center" }}>
        <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow || "METRIC"} accentColor={p.accentColor} textColor={p.textColor} scaleFactor={s} />
        <div style={{ marginTop: 22 * s }}>
          <AnimatedText
            text={p.headline}
            anim={p.textAnim}
            delay={8}
            accentColor={p.accentColor}
            style={{ color: p.textColor, fontWeight: 900, fontSize: Math.round(76 * s), textAlign: "center", letterSpacing: "-0.03em", wordBreak: "keep-all" }}
          />
        </div>
      </div>

      <div style={{ position: "relative", width: radius * 2.32, height: radius * 2.32, display: "flex", alignItems: "center", justifyContent: "center" }}>
        <svg width={radius * 2.32} height={radius * 2.32} style={{ position: "absolute", transform: "rotate(-90deg)" }}>
          <circle cx={radius * 1.16} cy={radius * 1.16} r={radius} fill="none" stroke="rgba(255,255,255,0.16)" strokeWidth={24 * s} />
          <circle
            cx={radius * 1.16}
            cy={radius * 1.16}
            r={radius}
            fill="none"
            stroke={p.accentColor}
            strokeWidth={24 * s}
            strokeLinecap="round"
            strokeDasharray={circ}
            strokeDashoffset={circ * (1 - ringProg)}
          />
        </svg>
        <div style={{ textAlign: "center" }}>
          <div style={{ color: p.accentColor, fontWeight: 900, fontSize: Math.round(134 * s), letterSpacing: "-0.04em", lineHeight: 1 }}>
            {prefix}{formatted}{suffix}
          </div>
          <div style={{ color: p.textColor, opacity: 0.9, fontWeight: 800, fontSize: Math.round(36 * s), marginTop: 14 * s }}>
            {p.statLabel || p.eyebrow || "KEY METRIC"}
          </div>
        </div>
      </div>

      <div style={{ width: "100%", display: "flex", flexDirection: "column", gap: 18 * s }}>
        {bars.map((bar, i) => {
          const bp = spring({ frame: Math.max(0, frame - (16 + i * 7)), fps, config: { damping: 16, stiffness: 120 } });
          return (
            <div key={i} style={{ display: "flex", alignItems: "center", gap: 18 * s }}>
              <span style={{ width: 140 * s, color: p.textColor, opacity: 0.85, fontWeight: 800, fontSize: Math.round(24 * s), letterSpacing: "0.04em" }}>{bar.lbl}</span>
              <div style={{ flex: 1, height: 24 * s, borderRadius: 999, background: "rgba(255,255,255,0.16)", overflow: "hidden" }}>
                <div style={{ height: "100%", width: `${(bar.val * bp * 100).toFixed(1)}%`, borderRadius: 999, background: i === 1 ? p.accentColor : p.textColor, opacity: i === 1 ? 1 : 0.72 }} />
              </div>
            </div>
          );
        })}
        {p.ctaText ? (
          <div style={{ marginTop: 10 * s, width: "100%", padding: `${18 * s}px`, borderRadius: 999, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(32 * s), textAlign: "center" }}>
            {p.ctaText}
          </div>
        ) : null}
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 9. Magazine Editorial (NEW)
const MagazineEditorialScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { width, height, durationInFrames } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const zoom = interpolate(frame, [0, Math.max(1, durationInFrames)], [1.0, 1.12], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden" }}>
      {p.heroImageUrl ? (
        <Img
          src={p.heroImageUrl}
          style={{ position: "absolute", inset: 0, width: "100%", height: "100%", objectFit: "cover", transform: `scale(${zoom.toFixed(3)})` }}
        />
      ) : (
        <AbsoluteFill style={{ overflow: "hidden" }}>
          <div
            style={{
              position: "absolute",
              left: "50%",
              top: "42%",
              transform: "translate(-50%, -50%)",
              fontSize: Math.round(520 * s),
              fontWeight: 900,
              color: p.accentColor,
              opacity: 0.16,
              letterSpacing: "-0.06em",
              lineHeight: 0.9,
              whiteSpace: "nowrap",
            }}
          >
            {(p.brandName || "M").slice(0, 2).toUpperCase()}
          </div>
          <div
            style={{
              position: "absolute",
              left: 72 * s,
              right: 72 * s,
              top: "20%",
              bottom: "36%",
              border: `2px solid ${p.accentColor}55`,
              background: `linear-gradient(145deg, ${p.accentColor}22, transparent 70%)`,
            }}
          />
        </AbsoluteFill>
      )}
      <AbsoluteFill
        style={{
          background: p.heroImageUrl
            ? `linear-gradient(180deg, rgba(0,0,0,0.48) 0%, rgba(0,0,0,0.12) 44%, rgba(0,0,0,0.84) 100%)`
            : "transparent",
        }}
      />

      <div style={{ position: "absolute", inset: 36 * s, border: `1.5px solid ${p.textColor}55`, pointerEvents: "none" }} />
      <div style={{ position: "absolute", top: 62 * s, left: 66 * s, right: 66 * s, display: "flex", justifyContent: "space-between", alignItems: "center", color: p.heroImageUrl ? "#FFFFFF" : p.textColor }}>
        <span style={{ fontWeight: 900, fontSize: Math.round(34 * s), letterSpacing: "0.22em" }}>{(p.brandName || "ISSUE").toUpperCase()}</span>
        <span style={{ fontWeight: 800, fontSize: Math.round(24 * s), letterSpacing: "0.14em", opacity: 0.9 }}>{p.eyebrow || "EDITION 01"}</span>
      </div>

      <div
        style={{
          position: "absolute",
          right: 52 * s,
          top: "44%",
          transform: "rotate(90deg)",
          transformOrigin: "right center",
          color: p.accentColor,
          fontWeight: 800,
          fontSize: Math.round(22 * s),
          letterSpacing: "0.28em",
        }}
      >
        EDITORIAL FEATURE
      </div>

      <div style={{ position: "absolute", left: 64 * s, right: 64 * s, bottom: 96 * s }}>
        <AnimatedText
          text={p.headline}
          anim={p.textAnim}
          delay={10}
          accentColor={p.accentColor}
          style={{ color: p.heroImageUrl ? "#FFFFFF" : p.textColor, fontWeight: 900, fontSize: Math.round(98 * s), lineHeight: 1.05, letterSpacing: "-0.04em", wordBreak: "keep-all" }}
        />
        {p.subheadline ? (
          <div style={{ marginTop: 18 * s, color: p.heroImageUrl ? "#FFFFFF" : p.textColor, opacity: 0.88, fontWeight: 600, fontSize: Math.round(34 * s), maxWidth: "88%" }}>
            {p.subheadline}
          </div>
        ) : null}
        <div style={{ marginTop: 26 * s, display: "flex", alignItems: "center", gap: 18 * s }}>
          <div style={{ flex: 1, height: 3, background: `${p.accentColor}CC` }} />
          <span style={{ color: p.accentColor, fontWeight: 900, fontSize: Math.round(28 * s), letterSpacing: "0.1em" }}>
            {p.ctaText || "READ MORE"}
          </span>
        </div>
      </div>
    </AbsoluteFill>
  );
};

// 10. Polaroid Collage (NEW)
const PolaroidCollageScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const isWide = width > height;
  const s = Math.min(width, height) / 1080;
  const cards =
    p.items.length >= 2
      ? p.items.slice(0, 3)
      : [
          { name: p.beatWords[0] || "CUT 01", tag: "", price: "", bg_color: p.primaryColor, imageUrl: p.heroImageUrl },
          { name: p.beatWords[1] || "CUT 02", tag: "", price: "", bg_color: p.secondaryColor, imageUrl: p.heroImageUrl },
          { name: p.beatWords[2] || "CUT 03", tag: "", price: "", bg_color: p.accentColor, imageUrl: p.heroImageUrl },
        ];
  const layouts = isWide
    ? [
        { x: -width * 0.24, y: -height * 0.06, rot: -8 },
        { x: width * 0.24, y: -height * 0.08, rot: 8 },
        { x: 0, y: height * 0.04, rot: -2 },
      ]
    : [
        { x: -width * 0.17, y: -height * 0.2, rot: -10 },
        { x: width * 0.17, y: -height * 0.06, rot: 9 },
        { x: -width * 0.03, y: height * 0.1, rot: -3 },
      ];
  const cardW = isWide ? width * 0.28 : width * 0.56;

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, alignItems: "center", justifyContent: "center", overflow: "hidden" }}>
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.22} />
      <div style={{ position: "absolute", top: 56 * s, left: 52 * s, right: 52 * s }}>
        <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow || "COLLAGE"} accentColor={p.accentColor} textColor={p.textColor} scaleFactor={s} />
      </div>

      {cards.map((c, i) => {
        const sp = spring({ frame: Math.max(0, frame - i * 10), fps, config: { damping: 12, stiffness: 150 } });
        const lay = layouts[i % layouts.length];
        return (
          <div
            key={i}
            style={{
              position: "absolute",
              width: cardW,
              background: "#FAF8F5",
              padding: `${18 * s}px ${18 * s}px ${52 * s}px`,
              borderRadius: 12 * s,
              boxShadow: "0 24px 60px rgba(0,0,0,0.44)",
              transform: `translate(${lay.x.toFixed(1)}px, ${(lay.y + interpolate(sp, [0, 1], [-220, 0])).toFixed(1)}px) rotate(${(lay.rot + interpolate(sp, [0, 1], [-16, 0])).toFixed(2)}deg) scale(${interpolate(sp, [0, 1], [1.18, 1]).toFixed(3)})`,
              opacity: interpolate(frame - i * 10, [0, 6], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }),
            }}
          >
            <div
              style={{
                position: "absolute",
                top: -16 * s,
                left: "50%",
                width: 120 * s,
                height: 30 * s,
                background: `${p.accentColor}AA`,
                transform: "translateX(-50%) rotate(-3deg)",
                borderRadius: 3,
              }}
            />
            <div style={{ width: "100%", aspectRatio: "4/3", background: "#1E293B", overflow: "hidden", borderRadius: 4 * s }}>
              {c.imageUrl || p.heroImageUrl ? (
                <Img src={c.imageUrl || p.heroImageUrl || ""} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
              ) : (
                <div style={{ width: "100%", height: "100%", background: `linear-gradient(135deg, ${c.bg_color || p.primaryColor}, ${p.accentColor})` }} />
              )}
            </div>
            <div style={{ marginTop: 14 * s, textAlign: "center", color: "#1C1917", fontWeight: 800, fontSize: Math.round(28 * s) }}>
              {c.name}
            </div>
          </div>
        );
      })}

      <div
        style={{
          position: "absolute",
          bottom: 84 * s,
          left: 48 * s,
          right: 48 * s,
          textAlign: "center",
          background: "rgba(15,23,42,0.82)",
          border: `2px solid ${p.accentColor}99`,
          borderRadius: 26 * s,
          padding: `${26 * s}px ${34 * s}px`,
          backdropFilter: "blur(10px)",
        }}
      >
        <AnimatedText
          text={p.headline}
          anim={p.textAnim}
          delay={16}
          accentColor={p.accentColor}
          style={{ color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(62 * s), letterSpacing: "-0.03em", wordBreak: "keep-all" }}
        />
        {p.subheadline ? (
          <div style={{ marginTop: 8 * s, color: "#FFFFFF", opacity: 0.86, fontWeight: 600, fontSize: Math.round(30 * s) }}>
            {p.subheadline}
          </div>
        ) : null}
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

// 11. Kinetic Marquee Wall (NEW)
const KineticMarqueeScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const seedRows = [
    p.beatWords[0] || p.headline || "MOTION",
    p.beatWords[1] || p.brandName || "STUDIO",
    p.beatWords[2] || p.marqueeText || "CREATIVE",
    p.headline || "NEW DROP",
    p.brandName || "FEATURED",
  ];
  const rows = Array.from({ length: 10 }, (_, i) => seedRows[i % seedRows.length]);
  const cardSp = spring({ frame: Math.max(0, frame - 6), fps, config: { damping: 12, stiffness: 160 } });

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, overflow: "hidden", justifyContent: "center" }}>
      <div
        style={{
          position: "absolute",
          inset: "-12%",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          gap: 6 * s,
          transform: "rotate(-6deg)",
          opacity: 0.94,
        }}
      >
        {rows.map((txt, i) => {
          const dir = i % 2 === 0 ? -1 : 1;
          const off = ((frame * (4.5 + (i % 4) * 0.9)) % 520) * dir;
          const outlined = i % 2 === 1;
          return (
            <div
              key={i}
              style={{
                whiteSpace: "nowrap",
                fontSize: Math.round(146 * s),
                fontWeight: 900,
                letterSpacing: "-0.04em",
                lineHeight: 0.96,
                color: outlined ? "transparent" : i % 3 === 0 ? p.accentColor : p.textColor,
                WebkitTextStroke: outlined ? `3px ${p.textColor}AA` : undefined,
                opacity: outlined ? 0.58 : 0.88,
                transform: `translateX(${off.toFixed(1)}px)`,
              }}
            >
              {`${txt}  ✦  `.repeat(7)}
            </div>
          );
        })}
      </div>

      <AbsoluteFill style={{ alignItems: "center", justifyContent: "center" }}>
        <div
          style={{
            background: "rgba(15,23,42,0.88)",
            border: `3px solid ${p.accentColor}`,
            borderRadius: 34 * s,
            padding: `${42 * s}px ${48 * s}px`,
            textAlign: "center",
            width: "86%",
            maxWidth: 820 * s,
            boxShadow: `0 28px 80px rgba(0,0,0,0.58)`,
            transform: `scale(${interpolate(cardSp, [0, 1], [0.78, 1]).toFixed(3)})`,
            backdropFilter: "blur(12px)",
          }}
        >
          {p.eyebrow ? (
            <div style={{ color: p.accentColor, fontWeight: 900, fontSize: Math.round(28 * s), letterSpacing: "0.1em", marginBottom: 14 * s }}>
              {p.eyebrow}
            </div>
          ) : null}
          <AnimatedText
            text={p.headline}
            anim={p.textAnim}
            delay={10}
            accentColor={p.accentColor}
            style={{ color: "#FFFFFF", fontWeight: 900, fontSize: Math.round(78 * s), lineHeight: 1.12, wordBreak: "keep-all" }}
          />
          {p.ctaText ? (
            <div style={{ marginTop: 28 * s, width: "100%", padding: `${18 * s}px ${36 * s}px`, borderRadius: 999, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(32 * s) }}>
              {p.ctaText}
            </div>
          ) : null}
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};

// 12. Spotlight Quote (NEW)
const SpotlightQuoteScene: React.FC<MotionStudioProps> = (p) => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const s = Math.min(width, height) / 1080;
  const spotX = 50 + Math.sin(frame * 0.045) * 18;
  const spotY = 46 + Math.cos(frame * 0.036) * 10;
  const bubbleSp = spring({ frame, fps, config: { damping: 13, stiffness: 130 } });
  const chips = p.beatWords.length > 0 ? p.beatWords.slice(0, 3) : ["★★★★★", "만족도 최고", "재방문 추천"];

  return (
    <AbsoluteFill style={{ fontFamily: KOREAN_FONT_STACK, alignItems: "center", justifyContent: "center", padding: `${56 * s}px ${48 * s}px ${84 * s}px`, overflow: "hidden" }}>
      <BackdropImageWash imageUrl={p.heroImageUrl} secondaryColor={p.secondaryColor} opacity={0.22} />
      <AbsoluteFill
        style={{
          background: `radial-gradient(55% 55% at ${spotX.toFixed(1)}% ${spotY.toFixed(1)}%, ${p.accentColor}44 0%, transparent 72%)`,
          pointerEvents: "none",
        }}
      />
      <div
        style={{
          position: "relative",
          width: "92%",
          minHeight: "76%",
          background: "rgba(15,23,42,0.86)",
          border: `2px solid ${p.accentColor}AA`,
          borderRadius: 38 * s,
          padding: `${56 * s}px ${52 * s}px`,
          boxShadow: "0 36px 90px rgba(0,0,0,0.5)",
          transform: `scale(${interpolate(bubbleSp, [0, 1], [0.85, 1]).toFixed(3)}) translateY(${interpolate(bubbleSp, [0, 1], [36, 0]).toFixed(1)}px)`,
          textAlign: "center",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          gap: 24 * s,
        }}
      >
        <TopEditorialBar brandName={p.brandName} eyebrow={p.eyebrow || "QUOTE"} accentColor={p.accentColor} textColor="#FFFFFF" scaleFactor={s} />

        <div>
          <div style={{ color: p.accentColor, fontSize: Math.round(132 * s), fontWeight: 900, lineHeight: 0.65, marginBottom: 18 * s }}>
            “
          </div>
          <AnimatedText
            text={p.headline}
            anim={p.textAnim || "typewriter"}
            delay={8}
            accentColor={p.accentColor}
            style={{ color: "#FFFFFF", fontWeight: 800, fontSize: Math.round(66 * s), lineHeight: 1.32, letterSpacing: "-0.02em", wordBreak: "keep-all" }}
          />
          {p.subheadline ? (
            <div style={{ marginTop: 26 * s, color: p.accentColor, fontWeight: 800, fontSize: Math.round(34 * s) }}>
              — {p.subheadline}
            </div>
          ) : null}
        </div>

        <div style={{ display: "flex", flexDirection: "column", gap: 22 * s }}>
          <div style={{ display: "flex", justifyContent: "center", flexWrap: "wrap", gap: 12 * s }}>
            {chips.map((ch, i) => {
              const cSp = spring({ frame: Math.max(0, frame - (24 + i * 8)), fps, config: { damping: 12, stiffness: 180 } });
              return (
                <div
                  key={i}
                  style={{
                    padding: `${12 * s}px ${26 * s}px`,
                    borderRadius: 999,
                    background: `${p.accentColor}26`,
                    border: `2px solid ${p.accentColor}99`,
                    color: "#FFFFFF",
                    fontWeight: 800,
                    fontSize: Math.round(28 * s),
                    transform: `scale(${interpolate(cSp, [0, 1], [0.72, 1]).toFixed(3)})`,
                  }}
                >
                  {ch}
                </div>
              );
            })}
          </div>
          {p.ctaText ? (
            <div style={{ width: "100%", padding: `${18 * s}px`, borderRadius: 999, background: p.accentColor, color: "#0F172A", fontWeight: 900, fontSize: Math.round(32 * s) }}>
              {p.ctaText}
            </div>
          ) : null}
        </div>
      </div>
      <FooterMark brandName={p.brandName} disclaimer={p.disclaimer} textColor={p.textColor} scaleFactor={s} />
    </AbsoluteFill>
  );
};

const SceneArchetypeContent: React.FC<MotionStudioProps> = (props) => {
  switch (props.templateId) {
    case "shorts_beat":
      return <ShortsBeatScene {...props} />;
    case "feature_callout":
      return <FeatureCalloutScene {...props} />;
    case "discount_promo":
      return <DiscountPromoScene {...props} />;
    case "product_carousel":
      return <ProductCarouselScene {...props} />;
    case "kinetic_story":
      return <KineticStoryScene {...props} />;
    case "split_showcase":
      return <SplitShowcaseScene {...props} />;
    case "stat_counter":
      return <StatCounterScene {...props} />;
    case "magazine_editorial":
      return <MagazineEditorialScene {...props} />;
    case "polaroid_collage":
      return <PolaroidCollageScene {...props} />;
    case "kinetic_marquee":
      return <KineticMarqueeScene {...props} />;
    case "spotlight_quote":
      return <SpotlightQuoteScene {...props} />;
    case "hero_reveal":
    default:
      return <HeroRevealScene {...props} />;
  }
};

const SingleEffectScene: React.FC<MotionStudioProps & { seedPrefix?: string }> = (props) => {
  const bgFx: MotionBgFx = props.bgFx || "auto";
  const overlayFx: MotionOverlayFx[] = Array.isArray(props.overlayFx) ? props.overlayFx : [];
  return (
    <AbsoluteFill style={{ overflow: "hidden" }}>
      <BackgroundFxLayer
        bgFx={bgFx}
        primaryColor={props.primaryColor}
        secondaryColor={props.secondaryColor}
        accentColor={props.accentColor}
        textColor={props.textColor}
        seedPrefix={props.seedPrefix || props.templateId}
      />
      <CameraMotionWrapper cameraMotion={props.cameraMotion || "none"}>
        <SceneArchetypeContent {...props} />
      </CameraMotionWrapper>
      <OverlayFxStack
        overlayFx={overlayFx}
        accentColor={props.accentColor}
        textColor={props.textColor}
        marqueeText={props.marqueeText}
        bgText={props.brandName || props.eyebrow || props.headline}
        seedPrefix={props.seedPrefix || props.templateId}
      />
    </AbsoluteFill>
  );
};

export const MotionComposition: React.FC<MotionStudioProps> = (props) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames } = useVideoConfig();
  const scenes = Array.isArray(props.scenes) ? props.scenes : [];
  const audioVol = Math.max(0, Math.min(1.5, Number(props.audioVolume ?? 1)));

  if (scenes.length === 0) {
    return (
      <AbsoluteFill style={{ backgroundColor: props.secondaryColor || "#0F172A" }}>
        <SingleEffectScene {...props} seedPrefix="single" />
        {props.audioUrl ? <Audio src={props.audioUrl} volume={audioVol} /> : null}
        <div style={{ position: "absolute", top: 0, left: 0, right: 0, height: 8, background: "rgba(255,255,255,0.16)" }}>
          <div
            style={{
              height: "100%",
              width: `${Math.min(100, (frame / Math.max(1, durationInFrames - 1)) * 100).toFixed(2)}%`,
              background: props.accentColor || "#F59E0B",
            }}
          />
        </div>
      </AbsoluteFill>
    );
  }

  const timeline = computeMotionTimeline(scenes, fps);

  return (
    <AbsoluteFill style={{ backgroundColor: props.secondaryColor || "#0F172A" }}>
      {scenes.map((sc, idx) => {
        const entry = timeline.entries[idx];
        const mergedProps: MotionStudioProps = {
          ...props,
          templateId: sc.effectType || props.templateId || "hero_reveal",
          durationSec: Number(sc.durationSec) || 3,
          bgFx: sc.bgFx || props.bgFx || "auto",
          overlayFx: Array.isArray(sc.overlayFx) ? sc.overlayFx : props.overlayFx || [],
          textAnim: sc.textAnim || props.textAnim || "spring_up",
          cameraMotion: sc.cameraMotion || props.cameraMotion || "none",
          statValue: sc.statValue || props.statValue || "",
          statLabel: sc.statLabel || props.statLabel || "",
          eyebrow: sc.eyebrow ?? props.eyebrow,
          headline: sc.headline || props.headline,
          subheadline: sc.subheadline ?? props.subheadline,
          ctaText: sc.ctaText ?? props.ctaText,
          primaryColor: sc.primaryColor || props.primaryColor,
          secondaryColor: sc.secondaryColor || props.secondaryColor,
          accentColor: sc.accentColor || props.accentColor,
          textColor: sc.textColor || props.textColor,
          heroImageUrl: sc.heroImageUrl || props.heroImageUrl,
          beatWords: Array.isArray(sc.beatWords) && sc.beatWords.length > 0 ? sc.beatWords : props.beatWords,
          callouts: Array.isArray(sc.callouts) && sc.callouts.length > 0 ? sc.callouts : props.callouts,
          originalPrice: sc.originalPrice || props.originalPrice,
          salePrice: sc.salePrice || props.salePrice,
          discountBadge: sc.discountBadge || props.discountBadge,
          marqueeText: sc.marqueeText || props.marqueeText,
          items: Array.isArray(sc.items) && sc.items.length > 0 ? sc.items : props.items,
          scenes: undefined,
        };
        return (
          <React.Fragment key={sc.id || idx}>
            <Sequence from={entry.startFrame} durationInFrames={entry.durationInFrames}>
              <OverlappingSceneWrapper
                enterTransition={entry.enterTransition}
                enterOverlap={entry.enterOverlap}
                exitTransition={entry.exitTransition}
                exitOverlap={entry.exitOverlap}
                durationInFrames={entry.durationInFrames}
              >
                <SingleEffectScene {...mergedProps} seedPrefix={`sc_${idx}`} />
              </OverlappingSceneWrapper>
            </Sequence>
            {entry.enterOverlap > 0 && entry.enterTransition !== "cut" ? (
              <Sequence from={entry.startFrame} durationInFrames={entry.enterOverlap}>
                <InterCutBridgeFx
                  transition={entry.enterTransition}
                  durationInFrames={entry.enterOverlap}
                  accentColor={sc.accentColor || props.accentColor || "#F59E0B"}
                />
              </Sequence>
            ) : null}
          </React.Fragment>
        );
      })}
      {props.audioUrl ? <Audio src={props.audioUrl} volume={audioVol} /> : null}
      <div style={{ position: "absolute", top: 0, left: 0, right: 0, height: 8, background: "rgba(255,255,255,0.16)" }}>
        <div
          style={{
            height: "100%",
            width: `${Math.min(100, (frame / Math.max(1, durationInFrames - 1)) * 100).toFixed(2)}%`,
            background: props.accentColor || "#F59E0B",
          }}
        />
      </div>
    </AbsoluteFill>
  );
};
