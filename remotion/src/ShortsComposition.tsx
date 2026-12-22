import React from "react";
import {
  AbsoluteFill,
  OffthreadVideo,
  Series,
  interpolate,
  spring,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import type {
  RemotionEditorConfig,
  RemotionSceneInput,
  RemotionShortsProps,
} from "./types";

const KOREAN_FONT_STACK =
  '"Apple SD Gothic Neo", "Pretendard", "Malgun Gothic", "Noto Sans KR", "Noto Sans CJK KR", sans-serif';

function hexToRgba(hex: string, alpha: number): string {
  const clean = (hex || "#000000").replace("#", "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.padEnd(6, "0").slice(0, 6);
  const r = parseInt(full.slice(0, 2), 16) || 0;
  const g = parseInt(full.slice(2, 4), 16) || 0;
  const b = parseInt(full.slice(4, 6), 16) || 0;
  const a = Math.max(0, Math.min(1, alpha));
  return `rgba(${r}, ${g}, ${b}, ${a.toFixed(3)})`;
}

function splitSubtitleLines(raw: string): string[] {
  return String(raw || "")
    .split(/\r?\n/)
    .map((s) => s.trim())
    .filter(Boolean);
}

function computeInOutStyle(
  localFrame: number,
  windowFrames: number,
  fps: number,
  config: RemotionEditorConfig
): { opacity: number; transform: string } {
  const inFrames = Math.max(1, Math.min(Math.round(fps * 0.45), Math.floor(windowFrames * 0.45)));
  const outFrames = Math.max(1, Math.min(Math.round(fps * 0.35), Math.floor(windowFrames * 0.35)));

  let inOpacity = 1;
  let inTranslateY = 0;
  let inScale = 1;

  if (config.in_effect === "spring_pop") {
    const sp = spring({
      frame: localFrame,
      fps,
      config: { damping: 14, stiffness: 180, mass: 0.7 },
    });
    inOpacity = interpolate(localFrame, [0, Math.max(1, Math.round(fps * 0.16))], [0, 1], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    inScale = interpolate(sp, [0, 1], [0.76, 1]);
    inTranslateY = interpolate(sp, [0, 1], [18, 0]);
  } else if (config.in_effect === "slide_up") {
    const sp = spring({
      frame: localFrame,
      fps,
      config: { damping: 18, stiffness: 140 },
    });
    inOpacity = interpolate(localFrame, [0, inFrames], [0, 1], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    inTranslateY = interpolate(sp, [0, 1], [54, 0]);
  } else if (config.in_effect === "fade") {
    inOpacity = interpolate(localFrame, [0, inFrames], [0, 1], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
  } else if (config.in_effect === "zoom_in") {
    const sp = spring({
      frame: localFrame,
      fps,
      config: { damping: 16, stiffness: 120 },
    });
    inOpacity = interpolate(localFrame, [0, inFrames], [0, 1], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    inScale = interpolate(sp, [0, 1], [1.22, 1]);
  }

  let outOpacity = 1;
  let outTranslateY = 0;
  let outScale = 1;
  const outStart = Math.max(0, windowFrames - outFrames);
  if (localFrame >= outStart && windowFrames > outFrames + 1) {
    const t = interpolate(localFrame, [outStart, windowFrames], [0, 1], {
      extrapolateLeft: "clamp",
      extrapolateRight: "clamp",
    });
    if (config.out_effect === "fade") {
      outOpacity = 1 - t;
    } else if (config.out_effect === "slide_down") {
      outOpacity = 1 - t;
      outTranslateY = t * 42;
    } else if (config.out_effect === "scale_out") {
      outOpacity = 1 - t;
      outScale = 1 - t * 0.2;
    }
  }

  return {
    opacity: Math.max(0, Math.min(1, inOpacity * outOpacity)),
    transform: `translateY(${(inTranslateY + outTranslateY).toFixed(1)}px) scale(${(
      inScale * outScale
    ).toFixed(3)})`,
  };
}

function getPresetBoxStyle(
  config: RemotionEditorConfig,
  scaleFactor: number
): { container: React.CSSProperties; text: React.CSSProperties } {
  const fontSize = Math.round(config.font_size * scaleFactor);
  const bg = Math.max(0, Math.min(0.95, config.bg_opacity));
  const shadow = config.show_shadow
    ? "0 4px 16px rgba(0, 0, 0, 0.72), 0 1px 3px rgba(0, 0, 0, 0.9)"
    : "none";

  switch (config.preset) {
    case "impact_bold":
      return {
        container: {
          background: bg > 0 ? hexToRgba("#0A0D14", bg * 0.72) : "transparent",
          border: bg > 0.15 ? `3px solid ${config.accent_color}` : "none",
          borderRadius: 18 * scaleFactor,
          padding: `${16 * scaleFactor}px ${28 * scaleFactor}px`,
          boxShadow: config.show_shadow ? "0 12px 32px rgba(0,0,0,0.45)" : "none",
        },
        text: {
          fontSize: Math.round(fontSize * 1.08),
          fontWeight: 900,
          color: config.text_color,
          letterSpacing: "-0.03em",
          lineHeight: 1.24,
          textShadow: shadow,
          WebkitTextStroke: config.show_shadow ? `${1.5 * scaleFactor}px rgba(0,0,0,0.75)` : "none",
        },
      };
    case "minimal_cinema":
      return {
        container: {
          background: bg > 0.05 ? hexToRgba("#000000", bg * 0.35) : "transparent",
          borderRadius: 10 * scaleFactor,
          padding: `${10 * scaleFactor}px ${22 * scaleFactor}px`,
        },
        text: {
          fontSize: Math.round(fontSize * 0.92),
          fontWeight: 600,
          color: config.text_color,
          letterSpacing: "0.02em",
          lineHeight: 1.38,
          textShadow: shadow,
        },
      };
    case "warm_editorial":
      return {
        container: {
          background: hexToRgba("#1F1812", Math.max(0.18, bg)),
          borderLeft: `${6 * scaleFactor}px solid ${config.accent_color}`,
          borderRadius: `6px ${16 * scaleFactor}px ${16 * scaleFactor}px 6px`,
          padding: `${16 * scaleFactor}px ${26 * scaleFactor}px`,
          boxShadow: config.show_shadow ? "0 14px 36px rgba(0,0,0,0.42)" : "none",
          backdropFilter: "blur(8px)",
        },
        text: {
          fontSize,
          fontWeight: 700,
          color: config.text_color,
          letterSpacing: "-0.015em",
          lineHeight: 1.34,
          textShadow: config.show_shadow ? "0 2px 8px rgba(0,0,0,0.5)" : "none",
        },
      };
    case "modern_pill":
    default:
      return {
        container: {
          background: hexToRgba("#0F131E", bg),
          borderRadius: 24 * scaleFactor,
          padding: `${16 * scaleFactor}px ${30 * scaleFactor}px`,
          border: `1.5px solid ${hexToRgba("#FFFFFF", Math.min(0.28, bg * 0.35))}`,
          boxShadow: config.show_shadow ? "0 14px 36px rgba(0,0,0,0.38)" : "none",
          backdropFilter: "blur(10px)",
        },
        text: {
          fontSize,
          fontWeight: 800,
          color: config.text_color,
          letterSpacing: "-0.02em",
          lineHeight: 1.3,
          textShadow: shadow,
        },
      };
  }
}

function effectiveTrimBounds(scene: RemotionSceneInput): {
  rawDur: number;
  trimStart: number;
  trimEnd: number;
  effDur: number;
} {
  const rawDur = Math.max(0.5, Number(scene.durationSec) || 5);
  const trimStart = Math.max(0, Math.min(rawDur - 0.5, Number(scene.trimStartSec) || 0));
  const rawEnd = Number(scene.trimEndSec) || 0;
  const trimEnd = rawEnd > trimStart + 0.3 ? Math.min(rawDur, rawEnd) : rawDur;
  return { rawDur, trimStart, trimEnd, effDur: Math.max(0.5, trimEnd - trimStart) };
}

function getHookStyle(config: RemotionEditorConfig, scaleFactor: number): React.CSSProperties {
  const bg = config.hook_bg_color || config.accent_color || "#FFD43B";
  const fg = config.hook_text_color || "#11131A";
  const size = Math.round((Number(config.hook_font_size) || 36) * scaleFactor);
  const base: React.CSSProperties = {
    fontWeight: 900,
    fontSize: size,
    letterSpacing: "-0.02em",
    textAlign: "center",
    lineHeight: 1.28,
    wordBreak: "keep-all",
    overflowWrap: "break-word",
  };
  switch (config.hook_style) {
    case "banner":
      return {
        ...base,
        background: bg,
        color: fg,
        width: "100%",
        padding: `${16 * scaleFactor}px ${36 * scaleFactor}px`,
        boxShadow: "0 10px 28px rgba(0,0,0,0.34)",
      };
    case "clean":
      return {
        ...base,
        background: "transparent",
        color: config.hook_text_color || "#FFFFFF",
        padding: `${6 * scaleFactor}px ${18 * scaleFactor}px`,
        textShadow: "0 4px 18px rgba(0,0,0,0.85), 0 1px 4px rgba(0,0,0,0.95)",
        maxWidth: "92%",
      };
    case "accent_bar":
      return {
        ...base,
        background: "rgba(12, 16, 26, 0.78)",
        color: config.hook_text_color || "#FFFFFF",
        borderLeft: `${8 * scaleFactor}px solid ${bg}`,
        borderRadius: `${6 * scaleFactor}px ${14 * scaleFactor}px ${14 * scaleFactor}px ${6 * scaleFactor}px`,
        padding: `${12 * scaleFactor}px ${26 * scaleFactor}px`,
        boxShadow: "0 10px 26px rgba(0,0,0,0.38)",
        maxWidth: "90%",
        backdropFilter: "blur(8px)",
      };
    case "pill":
    default:
      return {
        ...base,
        background: bg,
        color: fg,
        padding: `${10 * scaleFactor}px ${26 * scaleFactor}px`,
        borderRadius: 999,
        boxShadow: "0 8px 24px rgba(0,0,0,0.34)",
        maxWidth: "90%",
      };
  }
}

const SceneView: React.FC<{
  scene: RemotionSceneInput;
  sceneIndex: number;
  aspectRatio: string;
  config: RemotionEditorConfig;
  sceneDurationFrames: number;
}> = ({ scene, sceneIndex, aspectRatio, config, sceneDurationFrames }) => {
  const frame = useCurrentFrame();
  const { fps, width } = useVideoConfig();
  const scaleFactor = width / 1080;
  const currentSec = frame / fps;
  const { rawDur, trimStart, trimEnd, effDur } = effectiveTrimBounds(scene);

  const fadeInFrames = config.video_fade_in ? Math.round(fps * 0.4) : 0;
  const fadeOutFrames = config.video_fade_out ? Math.round(fps * 0.45) : 0;
  const vidFadeIn =
    fadeInFrames > 0
      ? interpolate(frame, [0, fadeInFrames], [0, 1], {
          extrapolateLeft: "clamp",
          extrapolateRight: "clamp",
        })
      : 1;
  const vidFadeOut =
    fadeOutFrames > 0
      ? interpolate(
          frame,
          [Math.max(0, sceneDurationFrames - fadeOutFrames), sceneDurationFrames],
          [1, 0],
          { extrapolateLeft: "clamp", extrapolateRight: "clamp" }
        )
      : 1;
  const videoOpacity = vidFadeIn * vidFadeOut;

  const baseScale = Math.max(1, Math.min(1.8, Number(config.video_scale) || 1));
  const posX = Math.max(-30, Math.min(30, Number(config.video_pos_x) || 0));
  const posY = Math.max(-30, Math.min(30, Number(config.video_pos_y) || 0));
  const zoomScale = config.video_zoom
    ? interpolate(frame, [0, Math.max(1, sceneDurationFrames)], [1.0, 1.08], {
        extrapolateLeft: "clamp",
        extrapolateRight: "clamp",
      })
    : 1;
  const brightness = Math.max(0.5, Math.min(1.5, Number(config.color_brightness ?? 1)));
  const contrast = Math.max(0.5, Math.min(1.6, Number(config.color_contrast ?? 1)));
  const saturate = Math.max(0, Math.min(2, Number(config.color_saturate ?? 1)));
  const videoFilter = `brightness(${brightness.toFixed(2)}) contrast(${contrast.toFixed(
    2
  )}) saturate(${saturate.toFixed(2)})`;
  const audioMuted = Boolean(config.audio_muted);
  const audioVolume = audioMuted ? 0 : Math.max(0, Math.min(2, Number(config.audio_volume ?? 1)));

  // Subtitle timing (multi-cue overrides single-text mode when present)
  const cues = Array.isArray(scene.subtitleCues)
    ? scene.subtitleCues.filter((c) => String(c.text || "").trim().length > 0)
    : [];

  let activeLines: string[] = [];
  let animStyle: { opacity: number; transform: string } = { opacity: 0, transform: "none" };

  if (cues.length > 0) {
    const matched = cues.find((c) => {
      const cs = Math.max(0, Number(c.startSec) || 0);
      const ce = Number(c.endSec) > cs ? Number(c.endSec) : effDur;
      return currentSec >= cs && currentSec <= ce;
    });
    if (matched) {
      const cs = Math.max(0, Number(matched.startSec) || 0);
      const ce = Number(matched.endSec) > cs ? Math.min(effDur, Number(matched.endSec)) : effDur;
      const cueStartFrame = Math.round(cs * fps);
      const cueDurFrames = Math.max(6, Math.round((ce - cs) * fps));
      activeLines = splitSubtitleLines(matched.text);
      animStyle = computeInOutStyle(frame - cueStartFrame, cueDurFrames, fps, config);
    }
  } else {
    const startFrame = Math.max(0, Math.round((config.subtitle_start_sec || 0) * fps));
    const rawEndSec =
      config.subtitle_end_sec && config.subtitle_end_sec > (config.subtitle_start_sec || 0)
        ? config.subtitle_end_sec
        : effDur;
    const endFrame = Math.min(
      sceneDurationFrames,
      Math.max(startFrame + 6, Math.round(rawEndSec * fps))
    );
    const lines = splitSubtitleLines(scene.subtitleText);

    if (lines.length > 0 && frame >= startFrame && frame <= endFrame) {
      const windowFrames = Math.max(1, endFrame - startFrame);
      if (config.line_mode === "sequential" && lines.length > 1) {
        const perLine = windowFrames / lines.length;
        const lineIdx = Math.min(lines.length - 1, Math.floor((frame - startFrame) / perLine));
        const lineStart = startFrame + Math.floor(lineIdx * perLine);
        const lineLen = Math.max(1, Math.ceil(perLine));
        activeLines = [lines[lineIdx]];
        animStyle = computeInOutStyle(frame - lineStart, lineLen, fps, config);
      } else {
        activeLines = lines;
        animStyle = computeInOutStyle(frame - startFrame, windowFrames, fps, config);
      }
    }
  }

  const presetStyle = getPresetBoxStyle(config, scaleFactor);
  const justifyContent =
    config.align === "left" ? "flex-start" : config.align === "right" ? "flex-end" : "center";
  const textAlign = config.align || "center";
  const topPct = Math.max(12, Math.min(86, Number(config.offset_y) || 76));

  // Top title (hook badge) window & styles
  const hookText = (config.hook_text || scene.hookText || "").trim();
  const hookStart = Math.max(0, Number(config.hook_start_sec) || 0);
  const hookEnd =
    Number(config.hook_end_sec) > hookStart ? Math.min(effDur, Number(config.hook_end_sec)) : effDur;
  const hookAllowed = config.show_hook_badge && (config.hook_all_scenes || sceneIndex === 0) && hookText.length > 0;
  const showHook = hookAllowed && currentSec >= hookStart && currentSec <= hookEnd;
  const hookLocalFrame = Math.max(0, frame - Math.round(hookStart * fps));
  const hookWindowFrames = Math.max(6, Math.round((hookEnd - hookStart) * fps));
  const hookSp = spring({
    frame: hookLocalFrame,
    fps,
    config: { damping: 14, stiffness: 180 },
  });
  const hookInOp = interpolate(hookLocalFrame, [0, Math.max(1, Math.round(fps * 0.2))], [0, 1], {
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
  const hookOutFrames = Math.max(1, Math.min(Math.round(fps * 0.28), Math.floor(hookWindowFrames * 0.3)));
  const hookOutOp =
    hookLocalFrame >= hookWindowFrames - hookOutFrames
      ? interpolate(hookLocalFrame, [hookWindowFrames - hookOutFrames, hookWindowFrames], [1, 0], {
          extrapolateLeft: "clamp",
          extrapolateRight: "clamp",
        })
      : 1;
  const hookOpacity = hookInOp * hookOutOp;
  const hookTopPct = Math.max(3, Math.min(45, Number(config.hook_offset_y) || 8));
  const isBanner = config.hook_style === "banner";
  const hookBadgeStyle = getHookStyle(config, scaleFactor);

  return (
    <AbsoluteFill style={{ backgroundColor: "#0B0D14", fontFamily: KOREAN_FONT_STACK }}>
      <AbsoluteFill style={{ opacity: videoOpacity, overflow: "hidden" }}>
        {scene.videoUrl ? (
          <OffthreadVideo
            src={scene.videoUrl}
            startFrom={trimStart > 0 ? Math.round(trimStart * fps) : undefined}
            endAt={trimEnd < rawDur ? Math.round(trimEnd * fps) : undefined}
            volume={audioVolume}
            muted={audioMuted}
            style={{
              width: "100%",
              height: "100%",
              objectFit: "cover",
              transform: `translate(${posX}%, ${posY}%) scale(${(baseScale * zoomScale).toFixed(4)})`,
              filter: videoFilter,
            }}
          />
        ) : null}
      </AbsoluteFill>

      {config.show_bottom_gradient ? (
        <AbsoluteFill
          style={{
            background:
              "linear-gradient(180deg, rgba(0,0,0,0.22) 0%, rgba(0,0,0,0) 24%, rgba(0,0,0,0) 56%, rgba(0,0,0,0.62) 100%)",
            pointerEvents: "none",
          }}
        />
      ) : null}

      {showHook ? (
        <div
          style={{
            position: "absolute",
            top: `${hookTopPct}%`,
            left: 0,
            right: 0,
            display: "flex",
            justifyContent: "center",
            padding: isBanner ? 0 : `0 ${60 * scaleFactor}px`,
            opacity: hookOpacity,
            transform: `translateY(${interpolate(hookSp, [0, 1], [-18, 0]).toFixed(
              1
            )}px) scale(${interpolate(hookSp, [0, 1], [0.92, 1]).toFixed(3)})`,
          }}
        >
          <div style={hookBadgeStyle}>{hookText}</div>
        </div>
      ) : null}

      {activeLines.length > 0 ? (
        <div
          style={{
            position: "absolute",
            top: `${topPct}%`,
            left: 0,
            right: 0,
            transform: "translateY(-50%)",
            display: "flex",
            justifyContent,
            padding: `0 ${aspectRatio === "16:9" ? 110 * scaleFactor : 72 * scaleFactor}px`,
            pointerEvents: "none",
          }}
        >
          <div
            style={{
              ...presetStyle.container,
              maxWidth: aspectRatio === "16:9" ? "82%" : "94%",
              opacity: animStyle.opacity,
              transform: animStyle.transform,
              transformOrigin:
                config.align === "left"
                  ? "left center"
                  : config.align === "right"
                    ? "right center"
                    : "center center",
              textAlign,
              wordBreak: "keep-all",
              overflowWrap: "break-word",
            }}
          >
            {activeLines.map((line, i) => (
              <div key={i} style={presetStyle.text}>
                {line}
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </AbsoluteFill>
  );
};

export const ShortsComposition: React.FC<RemotionShortsProps> = ({
  aspectRatio,
  scenes,
  config,
}) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames } = useVideoConfig();
  const safeScenes = Array.isArray(scenes) ? scenes : [];
  const progressPct =
    durationInFrames > 1 ? Math.min(100, Math.max(0, (frame / (durationInFrames - 1)) * 100)) : 0;

  return (
    <AbsoluteFill style={{ backgroundColor: "#0B0D14" }}>
      <Series>
        {safeScenes.map((scene, idx) => {
          const { effDur } = effectiveTrimBounds(scene);
          const durFrames = Math.max(15, Math.round(effDur * fps));
          return (
            <Series.Sequence key={idx} durationInFrames={durFrames}>
              <SceneView
                scene={scene}
                sceneIndex={idx}
                aspectRatio={aspectRatio}
                config={config}
                sceneDurationFrames={durFrames}
              />
            </Series.Sequence>
          );
        })}
      </Series>

      {config.show_progress_bar ? (
        <div
          style={{
            position: "absolute",
            top: 0,
            left: 0,
            right: 0,
            height: 8,
            backgroundColor: "rgba(255,255,255,0.22)",
          }}
        >
          <div
            style={{
              width: `${progressPct.toFixed(2)}%`,
              height: "100%",
              backgroundColor: config.accent_color,
            }}
          />
        </div>
      ) : null}
    </AbsoluteFill>
  );
};
