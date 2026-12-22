export type ShortsPreset =
  | "modern_pill"
  | "impact_bold"
  | "minimal_cinema"
  | "warm_editorial";

export type ShortsInEffect =
  | "spring_pop"
  | "slide_up"
  | "fade"
  | "zoom_in"
  | "none";

export type ShortsOutEffect =
  | "fade"
  | "slide_down"
  | "scale_out"
  | "none";

export type ShortsLineMode = "all" | "sequential";
export type ShortsAlign = "left" | "center" | "right";
export type ShortsPosition = "top" | "center" | "lower" | "custom";
export type ShortsAspectRatio = "9:16" | "16:9" | "1:1";

export type ShortsHookStyle = "pill" | "banner" | "clean" | "accent_bar";

export interface RemotionSubtitleCue {
  startSec: number;
  endSec: number;
  text: string;
}

export interface RemotionEditorConfig {
  preset: ShortsPreset;
  in_effect: ShortsInEffect;
  out_effect: ShortsOutEffect;
  line_mode: ShortsLineMode;
  position: ShortsPosition;
  offset_y: number;
  align: ShortsAlign;
  font_size: number;
  text_color: string;
  accent_color: string;
  bg_opacity: number;
  show_shadow: boolean;
  show_hook_badge: boolean;
  hook_text: string;
  hook_style: ShortsHookStyle;
  hook_font_size: number;
  hook_text_color: string;
  hook_bg_color: string;
  hook_offset_y: number;
  hook_start_sec: number;
  hook_end_sec: number;
  hook_all_scenes: boolean;
  show_progress_bar: boolean;
  show_bottom_gradient: boolean;
  video_fade_in: boolean;
  video_fade_out: boolean;
  video_zoom: boolean;
  video_scale: number;
  video_pos_x: number;
  video_pos_y: number;
  color_brightness: number;
  color_contrast: number;
  color_saturate: number;
  audio_volume: number;
  audio_muted: boolean;
  subtitle_start_sec: number;
  subtitle_end_sec: number;
}

export interface RemotionSceneInput {
  videoUrl: string;
  durationSec: number;
  subtitleText: string;
  hookText?: string;
  trimStartSec?: number;
  trimEndSec?: number;
  subtitleCues?: RemotionSubtitleCue[];
}

export interface RemotionShortsProps {
  aspectRatio: ShortsAspectRatio;
  fps: number;
  scenes: RemotionSceneInput[];
  config: RemotionEditorConfig;
}

export const DEFAULT_REMOTION_CONFIG: RemotionEditorConfig = {
  preset: "modern_pill",
  in_effect: "spring_pop",
  out_effect: "fade",
  line_mode: "sequential",
  position: "lower",
  offset_y: 76,
  align: "center",
  font_size: 54,
  text_color: "#FFFFFF",
  accent_color: "#FFD43B",
  bg_opacity: 0.58,
  show_shadow: true,
  show_hook_badge: true,
  hook_text: "",
  hook_style: "pill",
  hook_font_size: 36,
  hook_text_color: "#11131A",
  hook_bg_color: "#FFD43B",
  hook_offset_y: 8,
  hook_start_sec: 0,
  hook_end_sec: 0,
  hook_all_scenes: false,
  show_progress_bar: true,
  show_bottom_gradient: true,
  video_fade_in: true,
  video_fade_out: true,
  video_zoom: false,
  video_scale: 1,
  video_pos_x: 0,
  video_pos_y: 0,
  color_brightness: 1,
  color_contrast: 1,
  color_saturate: 1,
  audio_volume: 1,
  audio_muted: false,
  subtitle_start_sec: 0.2,
  subtitle_end_sec: 0,
};
