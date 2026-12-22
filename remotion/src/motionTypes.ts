export type MotionTemplateId =
  | "hero_reveal"
  | "shorts_beat"
  | "feature_callout"
  | "discount_promo"
  | "product_carousel"
  | "kinetic_story"
  | "split_showcase"
  | "stat_counter"
  | "magazine_editorial"
  | "polaroid_collage"
  | "kinetic_marquee"
  | "spotlight_quote";

export type MotionBgFx =
  | "auto"
  | "aurora_mesh"
  | "starburst"
  | "cyber_grid"
  | "liquid_blobs"
  | "halftone_pop"
  | "speed_lines"
  | "diagonal_stripes"
  | "parallax_waves"
  | "minimal_editorial";

export type MotionOverlayFx =
  | "sparkles"
  | "light_leak"
  | "confetti_burst"
  | "film_grain"
  | "glitch_rgb"
  | "scanlines"
  | "floating_marquee"
  | "neon_frame"
  | "pulse_rings"
  | "kinetic_bg_text"
  | "vignette_cinema"
  | "beat_flash";

export type MotionAspectRatio = "9:16" | "16:9" | "1:1";

export type MotionTransition =
  | "crossfade"
  | "whip_left"
  | "whip_up"
  | "zoom_through"
  | "iris_open"
  | "diagonal_wipe"
  | "shutter_split"
  | "glitch_cut"
  | "flash_burst"
  | "flip_3d"
  | "ribbon_sweep"
  | "cut"
  | "fade"
  | "slide"
  | "zoom";

export type MotionTextAnim =
  | "spring_up"
  | "slam_impact"
  | "mask_reveal"
  | "wave_chars"
  | "typewriter"
  | "blur_focus"
  | "glitch_in"
  | "highlighter";

export type MotionCameraMotion =
  | "none"
  | "push_in"
  | "pull_out"
  | "pan_left"
  | "pan_right"
  | "handheld"
  | "tilt_3d"
  | "beat_zoom";

export interface MotionCallout {
  label: string;
  detail: string;
  x_pct: number;
  y_pct: number;
}

export interface MotionSlideItem {
  name: string;
  tag: string;
  price: string;
  bg_color: string;
  imageUrl?: string;
}

export interface MotionSceneSpec {
  id: string;
  effectType: MotionTemplateId;
  durationSec: number;
  transition: MotionTransition;
  bgFx?: MotionBgFx;
  overlayFx?: MotionOverlayFx[];
  textAnim?: MotionTextAnim;
  cameraMotion?: MotionCameraMotion;
  statValue?: string;
  statLabel?: string;
  eyebrow: string;
  headline: string;
  subheadline: string;
  ctaText: string;
  primaryColor?: string;
  secondaryColor?: string;
  accentColor?: string;
  textColor?: string;
  heroImageUrl?: string;
  beatWords: string[];
  callouts: MotionCallout[];
  originalPrice: string;
  salePrice: string;
  discountBadge: string;
  marqueeText: string;
  items: MotionSlideItem[];
}

export interface MotionStudioProps {
  templateId: MotionTemplateId;
  aspectRatio: MotionAspectRatio;
  durationSec: number;
  fps: number;
  bgFx?: MotionBgFx;
  overlayFx?: MotionOverlayFx[];
  textAnim?: MotionTextAnim;
  cameraMotion?: MotionCameraMotion;
  statValue?: string;
  statLabel?: string;
  headline: string;
  subheadline: string;
  eyebrow: string;
  ctaText: string;
  brandName: string;
  disclaimer: string;
  primaryColor: string;
  secondaryColor: string;
  accentColor: string;
  textColor: string;
  heroImageUrl?: string;
  audioUrl?: string;
  audioVolume?: number;
  beatWords: string[];
  callouts: MotionCallout[];
  originalPrice: string;
  salePrice: string;
  discountBadge: string;
  marqueeText: string;
  items: MotionSlideItem[];
  scenes?: MotionSceneSpec[];
}

export interface MotionTimelineEntry {
  startFrame: number;
  durationInFrames: number;
  enterOverlap: number;
  exitOverlap: number;
  enterTransition: MotionTransition;
  exitTransition: MotionTransition;
}

export function normalizeTransition(tr?: string): MotionTransition {
  const key = String(tr || "").trim();
  if (key === "fade" || key === "crossfade") return "crossfade";
  if (key === "slide" || key === "whip_left") return "whip_left";
  if (key === "zoom" || key === "zoom_through") return "zoom_through";
  if (
    key === "whip_up" ||
    key === "iris_open" ||
    key === "diagonal_wipe" ||
    key === "shutter_split" ||
    key === "glitch_cut" ||
    key === "flash_burst" ||
    key === "flip_3d" ||
    key === "ribbon_sweep" ||
    key === "cut"
  ) {
    return key;
  }
  return "crossfade";
}

export function computeMotionTimeline(
  scenes: MotionSceneSpec[],
  fps: number
): { entries: MotionTimelineEntry[]; totalFrames: number } {
  if (!Array.isArray(scenes) || scenes.length === 0) {
    return { entries: [], totalFrames: Math.max(15, Math.round(6 * fps)) };
  }
  const entries: MotionTimelineEntry[] = [];
  for (let i = 0; i < scenes.length; i++) {
    const dur = Math.max(15, Math.round((Number(scenes[i].durationSec) || 3) * fps));
    const rawTr = String(scenes[i].transition || "").trim();
    const enterTransition = rawTr ? normalizeTransition(rawTr) : "cut";
    if (i === 0) {
      entries.push({
        startFrame: 0,
        durationInFrames: dur,
        enterOverlap: 0,
        exitOverlap: 0,
        enterTransition: "cut",
        exitTransition: "cut",
      });
      continue;
    }
    const prev = entries[i - 1];
    const enterOverlap =
      enterTransition === "cut"
        ? 0
        : Math.min(14, Math.floor(Math.min(prev.durationInFrames, dur) * 0.35));
    prev.exitOverlap = enterOverlap;
    prev.exitTransition = enterTransition;
    const startFrame = prev.startFrame + prev.durationInFrames - enterOverlap;
    entries.push({
      startFrame,
      durationInFrames: dur,
      enterOverlap,
      exitOverlap: 0,
      enterTransition,
      exitTransition: "cut",
    });
  }
  const last = entries[entries.length - 1];
  return { entries, totalFrames: Math.max(15, last.startFrame + last.durationInFrames) };
}

export const DEFAULT_MOTION_PROPS: MotionStudioProps = {
  templateId: "hero_reveal",
  aspectRatio: "9:16",
  durationSec: 6,
  fps: 30,
  bgFx: "aurora_mesh",
  overlayFx: ["sparkles", "light_leak"],
  textAnim: "spring_up",
  cameraMotion: "push_in",
  statValue: "98%",
  statLabel: "고객 만족도",
  headline: "신메뉴 런칭",
  subheadline: "코드로 만드는 선명한 모션그래픽",
  eyebrow: "NEW RELEASE",
  ctaText: "지금 바로 만나보세요",
  brandName: "MY BRAND",
  disclaimer: "",
  primaryColor: "#1E293B",
  secondaryColor: "#0F172A",
  accentColor: "#F59E0B",
  textColor: "#FFFFFF",
  heroImageUrl: "",
  beatWords: ["오늘", "기분", "리프레시"],
  callouts: [
    { label: "핵심 포인트 1", detail: "첫 번째 장점 설명", x_pct: 32, y_pct: 36 },
    { label: "핵심 포인트 2", detail: "두 번째 장점 설명", x_pct: 68, y_pct: 50 },
    { label: "핵심 포인트 3", detail: "세 번째 장점 설명", x_pct: 40, y_pct: 68 },
  ],
  originalPrice: "29,000원",
  salePrice: "19,900원",
  discountBadge: "30% OFF",
  marqueeText: "SPECIAL PROMOTION · LIMITED TIME OFFER",
  items: [
    { name: "시그니처 A", tag: "BEST", price: "12,000원", bg_color: "#1E293B" },
    { name: "시그니처 B", tag: "NEW", price: "15,000원", bg_color: "#312E81" },
    { name: "시그니처 C", tag: "HOT", price: "18,000원", bg_color: "#14532D" },
  ],
};
