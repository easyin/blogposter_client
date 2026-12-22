import React from "react";
import { Composition } from "remotion";
import { ShortsComposition } from "./ShortsComposition";
import { MotionComposition } from "./MotionComposition";
import type { RemotionSceneInput, RemotionShortsProps } from "./types";
import { DEFAULT_REMOTION_CONFIG } from "./types";
import { DEFAULT_MOTION_PROPS, computeMotionTimeline } from "./motionTypes";

export function effectiveSceneDurationSec(scene: RemotionSceneInput): number {
  const rawDur = Math.max(0.5, Number(scene.durationSec) || 5);
  const trimStart = Math.max(0, Math.min(rawDur - 0.5, Number(scene.trimStartSec) || 0));
  const rawEnd = Number(scene.trimEndSec) || 0;
  const trimEnd = rawEnd > trimStart + 0.3 ? Math.min(rawDur, rawEnd) : rawDur;
  return Math.max(0.5, trimEnd - trimStart);
}

const defaultProps: RemotionShortsProps = {
  aspectRatio: "9:16",
  fps: 30,
  scenes: [
    {
      videoUrl: "",
      durationSec: 5,
      subtitleText: "여기에 자막이 표시됩니다\n리모션 쇼츠 에디터",
      hookText: "첫 2초 후킹 배지",
    },
  ],
  config: DEFAULT_REMOTION_CONFIG,
};

function dimensionsForAspect(aspectRatio: string): { width: number; height: number } {
  switch (aspectRatio) {
    case "16:9":
      return { width: 1920, height: 1080 };
    case "1:1":
      return { width: 1080, height: 1080 };
    default:
      return { width: 1080, height: 1920 };
  }
}

export const RemotionRoot: React.FC = () => {
  return (
    <>
      <Composition
        id="ShortsEditor"
        component={ShortsComposition}
        fps={30}
        width={1080}
        height={1920}
        durationInFrames={150}
        defaultProps={defaultProps}
        calculateMetadata={({ props }) => {
          const fps = Number(props.fps) || 30;
          const { width, height } = dimensionsForAspect(String(props.aspectRatio || "9:16"));
          const scenes = Array.isArray(props.scenes) ? props.scenes : [];
          const totalFrames = scenes.reduce(
            (acc, s) => acc + Math.max(15, Math.round(effectiveSceneDurationSec(s) * fps)),
            0
          );
          return {
            fps,
            width,
            height,
            durationInFrames: Math.max(15, totalFrames),
          };
        }}
      />
      <Composition
        id="MotionStudio"
        component={MotionComposition}
        fps={30}
        width={1080}
        height={1920}
        durationInFrames={180}
        defaultProps={DEFAULT_MOTION_PROPS}
        calculateMetadata={({ props }) => {
          const fps = Number(props.fps) || 30;
          const { width, height } = dimensionsForAspect(String(props.aspectRatio || "9:16"));
          const scenes = Array.isArray(props.scenes) ? props.scenes : [];
          const totalFrames =
            scenes.length > 0
              ? computeMotionTimeline(scenes, fps).totalFrames
              : Math.round(Math.max(2, Math.min(30, Number(props.durationSec) || 6)) * fps);
          return {
            fps,
            width,
            height,
            durationInFrames: Math.max(15, totalFrames),
          };
        }}
      />
    </>
  );
};
