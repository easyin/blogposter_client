(function (root, factory) {
  const pure = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = pure;
  }
  if (root) {
    root.ShortsPure = pure;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const CUSTOM_MODEL_VALUE = "__custom__";
  const DEFAULT_SHORTS_MODEL = "bytedance/seedance-2-fast";
  const DEFAULT_VIDEO_RESOLUTION = "720p";
  const KIE_USD_PER_CREDIT = 0.005;
  const CUSTOM_MODEL_DURATIONS = [3, 5, 6, 8, 10, 12, 15, 20, 30, 45, 60];
  const RESOLUTION_RANK = ["480p", "720p", "1080p", "1440p", "2k", "4k"];
  const CUSTOM_MODEL_RESOLUTIONS = ["480p", "720p", "1080p", "1440p", "2k", "4k"];
  const MODEL_DURATION_PRESETS = {
    "bytedance/seedance-2-fast": [4, 5, 8, 10, 12, 15],
    "bytedance/seedance-2-mini": [4, 5, 8, 10, 12, 15],
    "bytedance/seedance-2": [4, 5, 8, 10, 12, 15],
    "bytedance/seedance-2-5-flash": [4, 5, 8, 10, 15, 20, 25, 30],
    "bytedance/seedance-2-5": [4, 5, 8, 10, 15, 20, 25, 30],
    "bytedance/seedance-2-6-flash": [4, 5, 8, 10, 15, 20, 25, 30],
    "bytedance/seedance-2-6": [4, 5, 8, 10, 15, 20, 25, 30],
    "muse/video-2-0": [4, 5, 8, 10, 15, 20, 25, 30],
    "happywan/video": [5, 8, 10, 15, 20, 30, 45],
    "happywan/video-prime": [5, 8, 10, 15, 20, 30, 45],
    "pixverse-v7/reference-to-video": [3, 5, 8, 10, 15, 20, 30, 45, 60],
    "kling-4.0/reference-to-video": [3, 5, 8, 10, 15, 20, 25, 30],
    "wan/2-7-r2v": [2, 3, 5, 8, 10],
    "ltx/2-5-fast-audio-to-video": [6, 8, 10, 12, 14, 16, 18, 20],
  };

  const MODEL_RESOLUTION_PRESETS = {
    "bytedance/seedance-2-fast": ["480p", "720p"],
    "bytedance/seedance-2-mini": ["480p", "720p"],
    "bytedance/seedance-2": ["480p", "720p", "1080p", "4k"],
    "bytedance/seedance-2-5-flash": ["480p", "720p"],
    "bytedance/seedance-2-5": ["480p", "720p", "1080p", "4k"],
    "bytedance/seedance-2-6-flash": ["720p", "1080p"],
    "bytedance/seedance-2-6": ["720p", "1080p", "4k"],
    "muse/video-2-0": ["720p"],
    "happywan/video": ["480p", "720p", "1080p"],
    "happywan/video-prime": ["480p", "720p", "1080p", "4k"],
    "pixverse-v7/reference-to-video": ["480p", "720p", "1080p", "2k"],
    "kling-4.0/reference-to-video": ["720p", "1080p", "4k"],
    "wan/2-7-r2v": ["720p", "1080p"],
    "ltx/2-5-fast-audio-to-video": ["720p", "1080p", "1440p"],
  };

  function normalizeResolutionId(raw) {
    return String(raw || "").trim().toLowerCase();
  }

  function getModelResolutionOptions(modelObjOrId) {
    if (
      modelObjOrId &&
      typeof modelObjOrId === "object" &&
      Array.isArray(modelObjOrId.resolutions) &&
      modelObjOrId.resolutions.length
    ) {
      const cleaned = Array.from(
        new Set(modelObjOrId.resolutions.map(normalizeResolutionId).filter(Boolean))
      );
      if (cleaned.length) return cleaned;
    }
    if (typeof modelObjOrId === "string" && modelObjOrId.trim()) {
      const norm = normalizeShortsModelId(modelObjOrId);
      if (Array.isArray(MODEL_RESOLUTION_PRESETS[norm])) {
        return MODEL_RESOLUTION_PRESETS[norm].slice();
      }
    }
    return CUSTOM_MODEL_RESOLUTIONS.slice();
  }

  function pickNearestResolution(options, preferred, fallback = DEFAULT_VIDEO_RESOLUTION) {
    const opts = Array.isArray(options) && options.length ? options : [DEFAULT_VIDEO_RESOLUTION];
    const pref = normalizeResolutionId(preferred);
    const fb = normalizeResolutionId(fallback);
    if (pref && opts.includes(pref)) return pref;
    const prefIdx = RESOLUTION_RANK.indexOf(pref);
    if (prefIdx >= 0) {
      let best = opts.includes(fb) ? fb : opts[0];
      let bestDist = Infinity;
      for (const cand of opts) {
        const idx = RESOLUTION_RANK.indexOf(normalizeResolutionId(cand));
        if (idx >= 0 && Math.abs(idx - prefIdx) < bestDist) {
          bestDist = Math.abs(idx - prefIdx);
          best = cand;
        }
      }
      return best;
    }
    if (fb && opts.includes(fb)) return fb;
    return opts[0];
  }

  function formatResolutionTag(res) {
    const norm = normalizeResolutionId(res) || DEFAULT_VIDEO_RESOLUTION;
    if (norm === "2k") return "2K";
    if (norm === "4k") return "4K";
    return norm;
  }

  function formatResolutionLabel(res, { isDefault = false, isFixed = false } = {}) {
    const tag = formatResolutionTag(res);
    if (isFixed) return `${tag} (고정)`;
    if (isDefault) return `${tag} (기본)`;
    return tag;
  }

  function getModelDurationOptions(modelObjOrId, resolution = null) {
    let base;
    let modelId = "";
    if (modelObjOrId && typeof modelObjOrId === "object") {
      modelId = normalizeShortsModelId(modelObjOrId.id || "");
      if (Array.isArray(modelObjOrId.durations) && modelObjOrId.durations.length) {
        const cleaned = Array.from(
          new Set(
            modelObjOrId.durations
              .map((v) => Math.round(Number(v)))
              .filter((v) => Number.isFinite(v) && v >= 2 && v <= 60)
          )
        ).sort((a, b) => a - b);
        if (cleaned.length) base = cleaned;
      }
    } else if (typeof modelObjOrId === "string" && modelObjOrId.trim()) {
      modelId = normalizeShortsModelId(modelObjOrId);
      if (Array.isArray(MODEL_DURATION_PRESETS[modelId])) {
        base = MODEL_DURATION_PRESETS[modelId].slice();
      }
    }
    if (!base) base = CUSTOM_MODEL_DURATIONS.slice();
    if (modelId.startsWith("ltx/2-5-fast-") && normalizeResolutionId(resolution) === "1440p") {
      const capped = base.filter((d) => d <= 10);
      if (capped.length) return capped;
    }
    return base;
  }

  function pickNearestDuration(options, preferred, fallback) {
    const opts = Array.isArray(options) && options.length ? options : CUSTOM_MODEL_DURATIONS;
    const pref = Number(preferred);
    if (Number.isFinite(pref) && opts.includes(pref)) return pref;
    const fb = Number(fallback);
    if (Number.isFinite(pref) && pref > 0) {
      return opts.reduce((best, cur) =>
        Math.abs(cur - pref) < Math.abs(best - pref) ? cur : best
      , Number.isFinite(fb) && opts.includes(fb) ? fb : opts[0]);
    }
    if (Number.isFinite(fb) && opts.includes(fb)) return fb;
    return opts[0];
  }

  function formatCreditsNum(val) {
    const num = Number(val) || 0;
    return Math.abs(num - Math.round(num)) > 0.05 ? num.toFixed(1) : String(Math.round(num));
  }

  function formatUsdNum(usd) {
    const num = Number(usd) || 0;
    if (Math.abs(num) < 0.01 && num !== 0) return `$${num.toFixed(4)}`;
    if (Math.abs(num * 100 - Math.round(num * 100)) > 0.005) return `$${num.toFixed(3)}`;
    return `$${num.toFixed(2)}`;
  }

  function estimateShortsCost(modelObj, { durationSec, sceneCount = 1, withAudio = true, resolution = null } = {}) {
    if (!modelObj) {
      return { credits: 0, usd: 0, durationSec: 0, display: "Kie.ai 크레딧 과금" };
    }
    const scenes = Math.max(1, Number(sceneCount) || 1);
    const supported = Array.isArray(modelObj.durations) ? modelObj.durations : [];
    const reqDur = Number(durationSec) || Number(modelObj.default_duration) || 8;
    const effectiveDur =
      supported.length > 0
        ? supported.includes(reqDur)
          ? reqDur
          : Number(modelObj.default_duration) || Number(supported[0]) || reqDur
        : Math.max(1, reqDur);
    const normRes = resolution != null && String(resolution).trim()
      ? normalizeResolutionId(resolution)
      : "";

    let perClipCredits = 0;
    let rate = null;
    if (modelObj.billing_mode === "per_video") {
      perClipCredits = Number(modelObj.credits_per_video ?? modelObj.approx_credits ?? 0);
    } else {
      const resMap = modelObj.credits_per_second_by_resolution;
      const resRate = normRes && resMap && typeof resMap === "object" && resMap[normRes] != null
        ? Number(resMap[normRes])
        : null;
      rate =
        !withAudio && modelObj.credits_per_second_muted != null
          ? Number(modelObj.credits_per_second_muted)
          : resRate != null && Number.isFinite(resRate) && resRate > 0
            ? resRate
            : Number(modelObj.credits_per_second ?? 0);
      if (rate > 0) {
        perClipCredits = rate * effectiveDur;
      } else {
        perClipCredits = Number(modelObj.approx_credits ?? 0);
      }
    }

    const totalCredits = perClipCredits * scenes;
    const totalUsd = totalCredits * KIE_USD_PER_CREDIT;
    const crText = formatCreditsNum(totalCredits);
    const usdText = formatUsdNum(totalUsd);
    const durTag = scenes > 1 ? `${effectiveDur}초×${scenes}씬` : `${effectiveDur}초`;
    const resTag = normRes ? `${formatResolutionTag(normRes)} · ` : "";

    const display =
      modelObj.billing_mode === "per_video"
        ? `예상 약 ${crText} credits (~${usdText}) · ${resTag}${durTag}${scenes === 1 ? " 고정" : ""}`
        : rate && rate > 0
          ? `예상 약 ${crText} credits (~${usdText}) · ${resTag}${durTag} (초당 ${formatCreditsNum(rate)}cr)`
          : modelObj.price_display || "Kie.ai 크레딧 과금";

    return {
      credits: totalCredits,
      usd: totalUsd,
      durationSec: effectiveDur,
      resolution: normRes || null,
      ratePerSecond: rate,
      display,
    };
  }

  function hasKieApiKey(imageSettings) {
    return Boolean(String(imageSettings?.kie_api_key || "").trim());
  }

  const LEGACY_MODEL_ALIASES = {
    "bytedance/seedance-2-0": "bytedance/seedance-2",
    "bytedance/seedance-2-0-fast": "bytedance/seedance-2-fast",
    "bytedance/seedance-2-0-mini": "bytedance/seedance-2-mini",
    "bytedance/seedance-2-5-draft": "bytedance/seedance-2-5-flash",
    "seedance-2-6-flash": "bytedance/seedance-2-6-flash",
    "seedance2-6-flash": "bytedance/seedance-2-6-flash",
    "bytedance/seedance-1.5-pro": "bytedance/seedance-2-fast",
    "veo3_fast": DEFAULT_SHORTS_MODEL,
    "veo3_lite": DEFAULT_SHORTS_MODEL,
    "veo-3-1": DEFAULT_SHORTS_MODEL,
    "google/gemini-omni-flash-1-2": DEFAULT_SHORTS_MODEL,
    "gemini-omni-video": DEFAULT_SHORTS_MODEL,
    "bytedance/v1-pro-text-to-video": DEFAULT_SHORTS_MODEL,
    "bytedance/v1-lite-text-to-video": DEFAULT_SHORTS_MODEL,
    "kling-4.5-preview/text-to-video": DEFAULT_SHORTS_MODEL,
    "kling-3.0-omni/text-to-video": DEFAULT_SHORTS_MODEL,
    "kling-3.0/video": DEFAULT_SHORTS_MODEL,
    "kling/v3-turbo-text-to-video": DEFAULT_SHORTS_MODEL,
    "kling-2.6/text-to-video": DEFAULT_SHORTS_MODEL,
    "kling/v2-5-turbo-text-to-video-pro": DEFAULT_SHORTS_MODEL,
    "kling/v2-1-pro": DEFAULT_SHORTS_MODEL,
    "kling/v2-1-standard": DEFAULT_SHORTS_MODEL,
    "wan/3-0-video": DEFAULT_SHORTS_MODEL,
    "wan/3-0-video-prime": DEFAULT_SHORTS_MODEL,
    "wan/2-7-text-to-video": "wan/2-7-r2v",
    "wan/2-6-text-to-video": DEFAULT_SHORTS_MODEL,
    "wan/2-5-text-to-video": DEFAULT_SHORTS_MODEL,
    "wan/2-2-a14b-text-to-video-turbo": DEFAULT_SHORTS_MODEL,
    "ltx/2-5-pro-text-to-video": "ltx/2-5-fast-audio-to-video",
    "ltx/2-5-fast-text-to-video": "ltx/2-5-fast-audio-to-video",
    "minimax-h3/text-to-video": DEFAULT_SHORTS_MODEL,
    "hailuo/02-text-to-video-standard": DEFAULT_SHORTS_MODEL,
    "pixverse-v7/text-to-video": "pixverse-v7/reference-to-video",
    "grok-imagine/text-to-video": DEFAULT_SHORTS_MODEL,
    "sora-2/text-to-video": DEFAULT_SHORTS_MODEL,
  };

  function normalizeShortsModelId(raw) {
    const clean = String(raw || "").trim();
    if (!clean) return DEFAULT_SHORTS_MODEL;
    return LEGACY_MODEL_ALIASES[clean] || clean;
  }

  function resolveEffectiveShortsModel(selectedValue, customModelInput) {
    const sel = String(selectedValue || "").trim();
    if (sel === CUSTOM_MODEL_VALUE) {
      const custom = String(customModelInput || "").trim();
      return custom ? normalizeShortsModelId(custom) : DEFAULT_SHORTS_MODEL;
    }
    return normalizeShortsModelId(sel);
  }

  function parseHashtagsInput(raw) {
    return String(raw || "")
      .split(/[\s,#]+/)
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 20);
  }

  function formatCaptionWithHashtags(caption, hashtags) {
    const body = String(caption || "").trim();
    const tags = (Array.isArray(hashtags) ? hashtags : [])
      .map((h) => String(h || "").trim().replace(/^#+/, ""))
      .filter(Boolean)
      .map((h) => `#${h.replace(/\s+/g, "")}`);
    if (body && tags.length) return `${body}\n\n${tags.join(" ")}`;
    return body || tags.join(" ");
  }

  function buildQuickShortsProject({
    prompt,
    model,
    resolution = DEFAULT_VIDEO_RESOLUTION,
    aspectRatio = "9:16",
    durationSec = 8,
    withAudio = true,
    businessId = null,
    refImagePath = null,
  }) {
    const cleanPrompt = String(prompt || "").trim();
    const now = Date.now();
    return {
      id: `shorts_${now}`,
      title: cleanPrompt.slice(0, 40) || "새 영상 프로젝트",
      topic: cleanPrompt,
      video_format: "short",
      aspect_ratio: aspectRatio || "9:16",
      model: model || DEFAULT_SHORTS_MODEL,
      resolution: normalizeResolutionId(resolution) || DEFAULT_VIDEO_RESOLUTION,
      duration_sec: Math.min(60, Math.max(2, Number(durationSec) || 8)),
      with_audio: Boolean(withAudio),
      business_id: businessId || null,
      hook_line: "",
      caption: cleanPrompt,
      hashtags: ["영상", "릴스"],
      style_direction: "",
      scenes: [
        {
          index: 0,
          role: "hook",
          duration_sec: Math.min(60, Math.max(2, Number(durationSec) || 8)),
          narration: "",
          audio_mode: "auto",
          audio_prompt: "",
          on_screen_text: "",
          camera_motion: "",
          visual_prompt: cleanPrompt,
          ref_image_path: refImagePath || null,
          storyboard_beats: [],
          storyboard_sheet_path: null,
          video_path: null,
          video_url: null,
          model: null,
          task_id: null,
          status: "planned",
          error_message: null,
        },
      ],
      created_at: now,
      updated_at: now,
    };
  }

  function countCompletedScenes(project) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    return scenes.filter((s) => Boolean(s?.video_path)).length;
  }

  function countFirstFrames(project) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    return scenes.filter((s) => Boolean(String(s?.ref_image_path || "").trim())).length;
  }

  function countStoryboardSheets(project) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    return scenes.filter((s) => Boolean(String(s?.storyboard_sheet_path || "").trim())).length;
  }

  function parseStoryboardBeatsInput(raw) {
    return String(raw || "")
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 24);
  }

  function getStoryboardGridInfo(beatCount, durationSec = 8) {
    const rawN = Number(beatCount) || 0;
    const dur = Math.max(2, Number(durationSec) || 8);
    const n = rawN > 0
      ? Math.min(24, Math.max(1, Math.round(rawN)))
      : dur <= 6 ? 4 : dur <= 12 ? 8 : dur <= 20 ? 12 : 16;
    let cols = 4;
    let rows = Math.ceil(n / 4);
    if (n <= 3) {
      cols = n;
      rows = 1;
    } else if (n === 4) {
      cols = 2;
      rows = 2;
    } else if (n <= 6) {
      cols = 3;
      rows = 2;
    } else if (n <= 8) {
      cols = 4;
      rows = 2;
    } else if (n <= 12) {
      cols = 4;
      rows = 3;
    } else if (n <= 16) {
      cols = 4;
      rows = 4;
    }
    return { cols, rows, count: n, label: `${n}컷 (${cols}×${rows})` };
  }

  function computeTotalDurationSec(project) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    const fallback = Math.min(60, Math.max(2, Number(project?.duration_sec) || 5));
    return scenes.reduce((sum, s) => {
      const d = Number(s?.duration_sec) || fallback;
      return sum + Math.min(60, Math.max(2, d));
    }, 0);
  }

  function formatDurationSummary(totalSec) {
    const sec = Math.max(0, Math.round(Number(totalSec) || 0));
    if (sec < 60) return `${sec}초`;
    const m = Math.floor(sec / 60);
    const rem = sec % 60;
    return rem > 0 ? `${m}분 ${rem}초` : `${m}분`;
  }

  function createEmptyStoryboardScene(index, durationSec = 8, role = "body") {
    const dur = Math.min(60, Math.max(2, Number(durationSec) || 8));
    return {
      index: Math.max(0, Number(index) || 0),
      role: String(role || "body").trim() || "body",
      duration_sec: dur,
      narration: "",
      audio_mode: "auto",
      audio_prompt: "",
      on_screen_text: "",
      camera_motion: "",
      image_guidance: "",
      first_frame_prompt: "",
      storyboard_beats: [],
      storyboard_sheet_path: null,
      transition_from_prev: index === 0 ? "cut" : "cut",
      characters: [],
      backgrounds: [],
      character_state: "",
      visual_prompt: "",
      ref_image_path: null,
      audio_path: null,
      audio_url: null,
      raw_video_path: null,
      video_path: null,
      video_url: null,
      model: null,
      task_id: null,
      status: "planned",
      error_message: null,
      trim_start_sec: 0,
      trim_end_sec: 0,
      subtitle_cues: [],
    };
  }

  function summarizeSequelContinuity(project) {
    const anchors = Array.isArray(project?.visual_anchors) ? project.visual_anchors : [];
    const charBibles = Array.isArray(project?.character_bibles) ? project.character_bibles : [];
    const bgBibles = Array.isArray(project?.background_bibles) ? project.background_bibles : [];
    const voiceRefs = Array.isArray(project?.voice_refs) ? project.voice_refs : [];
    const voicesWithAudio = voiceRefs.filter((v) => Boolean(String(v?.audio_path || "").trim())).length;
    const isSequel = Boolean(project?.parent_project_id) || Number(project?.part_number || 1) > 1;
    return {
      isSequel,
      partNumber: Math.max(1, Number(project?.part_number) || 1),
      totalParts: Math.max(1, Number(project?.total_parts) || Number(project?.part_number) || 1),
      anchorCount: anchors.length,
      charBibleCount: charBibles.length,
      bgBibleCount: bgBibles.length,
      voiceCount: voiceRefs.length,
      voicesWithAudio,
      speakers: voiceRefs.map((v) => String(v?.speaker || "").trim()).filter(Boolean),
    };
  }

  function formatShortsModelShort(modelId) {
    const raw = String(modelId || DEFAULT_SHORTS_MODEL).trim();
    if (!raw) return DEFAULT_SHORTS_MODEL;
    const parts = raw.split("/");
    return parts[parts.length - 1] || raw;
  }

  function formatSceneRoleLabel(role) {
    switch (String(role || "").trim().toLowerCase()) {
      case "hook":
        return "후킹";
      case "intro":
        return "도입";
      case "setup":
        return "배경";
      case "body":
        return "전개";
      case "detail":
        return "핵심";
      case "climax":
        return "클라이맥스";
      case "ending":
        return "마무리";
      case "cta":
        return "CTA";
      default:
        return String(role || "").trim() || "장면";
    }
  }

  function filterShortsProjects(projects, query, bizNameById = null) {
    const list = Array.isArray(projects) ? projects : [];
    const q = String(query || "").trim().toLowerCase();
    if (!q) return list;
    return list.filter((p) => {
      const bizName =
        bizNameById && p.business_id
          ? typeof bizNameById === "function"
            ? bizNameById(p.business_id)
            : bizNameById[p.business_id]
          : "";
      const hay = `${p.title || ""} ${p.topic || ""} ${p.model || ""} ${p.hook_line || ""} ${bizName || ""}`.toLowerCase();
      return hay.includes(q);
    });
  }

  const DEFAULT_REMOTION_CONFIG = {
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

  function clampNum(val, min, max, fallback) {
    const n = Number(val);
    if (!Number.isFinite(n)) return fallback;
    return Math.min(max, Math.max(min, n));
  }

  function mergeRemotionConfig(raw) {
    const src = raw && typeof raw === "object" ? raw : {};
    const hookStyleRaw = String(src.hook_style || DEFAULT_REMOTION_CONFIG.hook_style);
    const hook_style = ["pill", "banner", "clean", "accent_bar"].includes(hookStyleRaw)
      ? hookStyleRaw
      : "pill";
    return {
      ...DEFAULT_REMOTION_CONFIG,
      ...src,
      hook_style,
      offset_y: clampNum(src.offset_y, 12, 86, DEFAULT_REMOTION_CONFIG.offset_y),
      font_size: clampNum(src.font_size, 36, 80, DEFAULT_REMOTION_CONFIG.font_size),
      bg_opacity: clampNum(src.bg_opacity, 0, 0.95, DEFAULT_REMOTION_CONFIG.bg_opacity),
      hook_font_size: clampNum(src.hook_font_size, 22, 72, DEFAULT_REMOTION_CONFIG.hook_font_size),
      hook_offset_y: clampNum(src.hook_offset_y, 3, 45, DEFAULT_REMOTION_CONFIG.hook_offset_y),
      hook_start_sec: Math.max(0, Number(src.hook_start_sec ?? 0) || 0),
      hook_end_sec: Math.max(0, Number(src.hook_end_sec ?? 0) || 0),
      video_scale: clampNum(src.video_scale, 1, 1.8, 1),
      video_pos_x: clampNum(src.video_pos_x, -30, 30, 0),
      video_pos_y: clampNum(src.video_pos_y, -30, 30, 0),
      color_brightness: clampNum(src.color_brightness, 0.5, 1.5, 1),
      color_contrast: clampNum(src.color_contrast, 0.5, 1.6, 1),
      color_saturate: clampNum(src.color_saturate, 0, 2, 1),
      audio_volume: clampNum(src.audio_volume, 0, 1.5, 1),
      audio_muted: Boolean(src.audio_muted),
      subtitle_start_sec: Math.max(0, Number(src.subtitle_start_sec ?? DEFAULT_REMOTION_CONFIG.subtitle_start_sec) || 0),
      subtitle_end_sec: Math.max(0, Number(src.subtitle_end_sec ?? DEFAULT_REMOTION_CONFIG.subtitle_end_sec) || 0),
    };
  }

  function formatTimecode(sec, fps = 30) {
    const safeFps = Math.max(1, Math.round(Number(fps) || 30));
    const totalFrames = Math.max(0, Math.round((Number(sec) || 0) * safeFps));
    const f = totalFrames % safeFps;
    const totalSec = Math.floor(totalFrames / safeFps);
    const s = totalSec % 60;
    const totalMin = Math.floor(totalSec / 60);
    const m = totalMin % 60;
    const h = Math.floor(totalMin / 60);
    const pad = (n) => String(n).padStart(2, "0");
    return `${pad(h)}:${pad(m)}:${pad(s)}:${pad(f)}`;
  }

  function splitSubtitleToCues(subtitleText, startSec = 0.2, endSec = 5.0) {
    const lines = String(subtitleText || "")
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);
    if (!lines.length) return [];
    const s0 = Math.max(0, Number(startSec) || 0);
    const e0 = Number(endSec) > s0 + 0.3 ? Number(endSec) : s0 + Math.max(2, lines.length * 1.5);
    const step = (e0 - s0) / lines.length;
    return lines.map((text, idx) => ({
      id: `cue_${Date.now()}_${idx}`,
      start_sec: Number((s0 + idx * step).toFixed(2)),
      end_sec: Number((s0 + (idx + 1) * step).toFixed(2)),
      text,
    }));
  }

  function computePreviewOverlayState(rawCfg, subtitleText, currentTime, durationSec, subtitleCues = []) {
    const cfg = mergeRemotionConfig(rawCfg);
    const dur = Math.max(0.5, Number(durationSec) || 5);
    const t = Math.max(0, Math.min(dur, Number(currentTime) || 0));

    let activeLines = [];
    let opacity = 0;
    let translateY = 0;
    let scale = 1;

    function applySegAnim(localT, segDur) {
      const safeSeg = Math.max(0.1, segDur);
      const inDur = Math.min(0.4, safeSeg * 0.45);
      const outDur = Math.min(0.32, safeSeg * 0.35);
      let inOp = 1;
      if (localT < inDur && cfg.in_effect !== "none") {
        const p = Math.max(0, Math.min(1, localT / inDur));
        inOp = Math.min(1, p * 1.4);
        if (cfg.in_effect === "spring_pop") {
          scale = 0.78 + 0.22 * p;
          translateY = 14 * (1 - p);
        } else if (cfg.in_effect === "slide_up") {
          translateY = 28 * (1 - p);
        } else if (cfg.in_effect === "zoom_in") {
          scale = 1.2 - 0.2 * p;
        }
      }
      let outOp = 1;
      const outStart = safeSeg - outDur;
      if (localT > outStart && cfg.out_effect !== "none" && outDur > 0) {
        const p = Math.max(0, Math.min(1, (localT - outStart) / outDur));
        outOp = 1 - p;
        if (cfg.out_effect === "slide_down") translateY += 22 * p;
        else if (cfg.out_effect === "scale_out") scale *= 1 - 0.18 * p;
      }
      opacity = Math.max(0, Math.min(1, inOp * outOp));
    }

    const validCues = Array.isArray(subtitleCues)
      ? subtitleCues.filter((c) => c && String(c.text || "").trim().length > 0)
      : [];

    if (validCues.length > 0) {
      const matched = validCues.find((c) => {
        const cs = Math.max(0, Number(c.start_sec) || 0);
        const ce = Number(c.end_sec) > cs ? Number(c.end_sec) : dur;
        return t >= cs && t <= ce;
      });
      if (matched) {
        const cs = Math.max(0, Number(matched.start_sec) || 0);
        const ce = Number(matched.end_sec) > cs ? Math.min(dur, Number(matched.end_sec)) : dur;
        activeLines = String(matched.text || "")
          .split(/\r?\n/)
          .map((s) => s.trim())
          .filter(Boolean);
        applySegAnim(t - cs, ce - cs);
      }
    } else {
      const lines = String(subtitleText || "")
        .split(/\r?\n/)
        .map((s) => s.trim())
        .filter(Boolean);
      const start = Math.max(0, cfg.subtitle_start_sec || 0);
      const end = cfg.subtitle_end_sec > start ? Math.min(dur, cfg.subtitle_end_sec) : dur;

      if (lines.length > 0 && t >= start && t <= end) {
        const win = Math.max(0.1, end - start);
        let localT = t - start;
        let segDur = win;
        if (cfg.line_mode === "sequential" && lines.length > 1) {
          segDur = win / lines.length;
          const idx = Math.min(lines.length - 1, Math.floor(localT / segDur));
          activeLines = [lines[idx]];
          localT = localT - idx * segDur;
        } else {
          activeLines = lines;
        }
        applySegAnim(localT, segDur);
      }
    }

    const hookStart = Math.max(0, cfg.hook_start_sec || 0);
    const hookEnd = cfg.hook_end_sec > hookStart ? Math.min(dur, cfg.hook_end_sec) : dur;
    const hookVisible = t >= hookStart && t <= hookEnd;
    let hookOpacity = 0;
    if (hookVisible) {
      const localH = t - hookStart;
      const winH = Math.max(0.1, hookEnd - hookStart);
      const hIn = Math.min(1, localH / 0.2);
      const hOut = localH > winH - 0.25 ? Math.max(0, (winH - localH) / 0.25) : 1;
      hookOpacity = Math.max(0, Math.min(1, hIn * hOut));
    }

    const vidFadeIn = cfg.video_fade_in ? Math.min(1, t / 0.4) : 1;
    const vidFadeOut = cfg.video_fade_out ? Math.min(1, (dur - t) / 0.45) : 1;
    const zoomScale = cfg.video_zoom ? 1 + (t / dur) * 0.08 : 1;
    const totalScale = cfg.video_scale * zoomScale;
    const videoTransform = `translate(${cfg.video_pos_x}%, ${cfg.video_pos_y}%) scale(${totalScale.toFixed(4)})`;
    const videoFilter = `brightness(${cfg.color_brightness.toFixed(2)}) contrast(${cfg.color_contrast.toFixed(2)}) saturate(${cfg.color_saturate.toFixed(2)})`;

    return {
      activeLines,
      opacity,
      translateY,
      scale,
      videoOpacity: Math.max(0, Math.min(1, vidFadeIn * vidFadeOut)),
      videoScale: totalScale,
      videoTransform,
      videoFilter,
      progressPct: Math.max(0, Math.min(100, (t / dur) * 100)),
      hookVisible,
      hookOpacity,
    };
  }

  return {
    CUSTOM_MODEL_VALUE,
    DEFAULT_SHORTS_MODEL,
    DEFAULT_VIDEO_RESOLUTION,
    DEFAULT_REMOTION_CONFIG,
    RESOLUTION_RANK,
    CUSTOM_MODEL_RESOLUTIONS,
    MODEL_RESOLUTION_PRESETS,
    hasKieApiKey,
    normalizeResolutionId,
    getModelResolutionOptions,
    pickNearestResolution,
    formatResolutionTag,
    formatResolutionLabel,
    normalizeShortsModelId,
    resolveEffectiveShortsModel,
    parseHashtagsInput,
    formatCaptionWithHashtags,
    buildQuickShortsProject,
    countCompletedScenes,
    countFirstFrames,
    countStoryboardSheets,
    parseStoryboardBeatsInput,
    getStoryboardGridInfo,
    computeTotalDurationSec,
    formatDurationSummary,
    createEmptyStoryboardScene,
    summarizeSequelContinuity,
    formatShortsModelShort,
    formatSceneRoleLabel,
    MODEL_DURATION_PRESETS,
    CUSTOM_MODEL_DURATIONS,
    getModelDurationOptions,
    pickNearestDuration,
    estimateShortsCost,
    mergeRemotionConfig,
    formatTimecode,
    splitSubtitleToCues,
    computePreviewOverlayState,
    filterShortsProjects,
  };
});

(function () {
  "use strict";
  if (typeof window === "undefined" || !window.BlogPosterBridge) return;

  const bridge = window.BlogPosterBridge;
  const pure = window.ShortsPure;
  const {
    invoke,
    listen,
    openSettingsModal,
    openExternalSafe,
    presentParsedError,
    showAlert,
    showToast,
    getTextModel,
    getBusinesses,
    getImageSettings,
    saveKieApiKeyQuick,
    createSidebarTaskItem,
    renderSidebarEmptyState,
    formatShortTimestamp,
  } = bridge;

  const els = {
    // Sidebar
    projectsCount: document.getElementById("shorts-projects-count"),
    newProjectBtn: document.getElementById("shorts-new-project-btn"),
    searchInput: document.getElementById("shorts-search-input"),
    projectsList: document.getElementById("shorts-projects-list"),

    // Kie.ai Key Gate
    noKeyBanner: document.getElementById("shorts-no-key-banner"),
    kieDocsBtn: document.getElementById("shorts-kie-docs-btn"),
    openSettingsBtn: document.getElementById("shorts-open-settings-btn"),
    inlineKeyInput: document.getElementById("shorts-inline-kie-key"),
    inlineKeySaveBtn: document.getElementById("shorts-inline-kie-save-btn"),
    kieStatusPill: document.getElementById("shorts-kie-status-pill"),
    manageKeyBtn: document.getElementById("shorts-manage-key-btn"),

    // Step Nav & Shared Status Strip
    stepNav: document.getElementById("shorts-step-nav"),
    stepTabSetup: document.getElementById("shorts-step-tab-setup"),
    stepTabStoryboard: document.getElementById("shorts-step-tab-storyboard"),
    stepTabEditor: document.getElementById("shorts-step-tab-editor"),
    stepTabPublish: document.getElementById("shorts-step-tab-publish"),
    stepStoryboardBadge: document.getElementById("shorts-step-storyboard-badge"),
    stepEditorBadge: document.getElementById("shorts-step-editor-badge"),
    stepPublishBadge: document.getElementById("shorts-step-publish-badge"),
    statusStrip: document.getElementById("shorts-action-status-strip"),
    stepSetup: document.getElementById("shorts-step-setup"),
    stepEditor: document.getElementById("shorts-step-editor"),
    stepPublish: document.getElementById("shorts-step-publish"),
    goEditorBtn: document.getElementById("shorts-go-editor-btn"),
    goPublishBtn: document.getElementById("shorts-ed-go-publish-btn"),

    // Remotion Editor
    workspaceBody: document.getElementById("workspace-body"),
    edModeSimpleBtn: document.getElementById("shorts-ed-mode-simple"),
    edModeProBtn: document.getElementById("shorts-ed-mode-pro"),
    edProTc: document.getElementById("shorts-ed-pro-tc"),
    edWideBtn: document.getElementById("shorts-ed-wide-btn"),
    edResetBtn: document.getElementById("shorts-ed-reset-btn"),
    edRenderSceneBtn: document.getElementById("shorts-ed-render-scene-btn"),
    edRenderAllBtn: document.getElementById("shorts-ed-render-all-btn"),
    edScenePills: document.getElementById("shorts-ed-scene-pills"),
    edModeLive: document.getElementById("shorts-ed-mode-live"),
    edModeRendered: document.getElementById("shorts-ed-mode-rendered"),
    edSafeGuideChk: document.getElementById("shorts-ed-safe-guide-chk"),
    edSafeGuide: document.getElementById("shorts-ed-safe-guide"),
    edZoomSelect: document.getElementById("shorts-ed-zoom-select"),
    edCanvas: document.getElementById("shorts-ed-canvas"),
    edVideo: document.getElementById("shorts-ed-video"),
    edEmpty: document.getElementById("shorts-ed-empty"),
    edGradient: document.getElementById("shorts-ed-gradient"),
    edProgressTrack: document.getElementById("shorts-ed-progress-track"),
    edProgressBar: document.getElementById("shorts-ed-progress-bar"),
    edHookWrap: document.getElementById("shorts-ed-hook-wrap"),
    edHookBadge: document.getElementById("shorts-ed-hook-badge"),
    edSubtitleLayer: document.getElementById("shorts-ed-subtitle-layer"),
    edSubtitleBox: document.getElementById("shorts-ed-subtitle-box"),
    edStartBtn: document.getElementById("shorts-ed-start-btn"),
    edPrevFrameBtn: document.getElementById("shorts-ed-prev-frame-btn"),
    edPlayBtn: document.getElementById("shorts-ed-play-btn"),
    edNextFrameBtn: document.getElementById("shorts-ed-next-frame-btn"),
    edEndBtn: document.getElementById("shorts-ed-end-btn"),
    edScrubber: document.getElementById("shorts-ed-scrubber"),
    edTimeLabel: document.getElementById("shorts-ed-time-label"),
    edMuteQuickBtn: document.getElementById("shorts-ed-mute-quick-btn"),
    edOpenFolderBtn: document.getElementById("shorts-ed-open-folder-btn"),
    edFontSize: document.getElementById("shorts-ed-font-size"),
    edFontSizeVal: document.getElementById("shorts-ed-font-size-val"),
    edBgOpacity: document.getElementById("shorts-ed-bg-opacity"),
    edBgOpacityVal: document.getElementById("shorts-ed-bg-opacity-val"),
    edTextColor: document.getElementById("shorts-ed-text-color"),
    edAccentColor: document.getElementById("shorts-ed-accent-color"),
    edShadowChk: document.getElementById("shorts-ed-shadow-chk"),
    edGradientChk: document.getElementById("shorts-ed-gradient-chk"),
    edProgressChk: document.getElementById("shorts-ed-progress-chk"),
    edInEffect: document.getElementById("shorts-ed-in-effect"),
    edOutEffect: document.getElementById("shorts-ed-out-effect"),
    edVidFadeInChk: document.getElementById("shorts-ed-vid-fadein-chk"),
    edVidFadeOutChk: document.getElementById("shorts-ed-vid-fadeout-chk"),
    edVidZoomChk: document.getElementById("shorts-ed-vid-zoom-chk"),
    edPreviewFxBtn: document.getElementById("shorts-ed-preview-fx-btn"),
    edSubText: document.getElementById("shorts-ed-sub-text"),
    edLineMode: document.getElementById("shorts-ed-line-mode"),
    edSubStart: document.getElementById("shorts-ed-sub-start"),
    edSubEnd: document.getElementById("shorts-ed-sub-end"),
    edHookChk: document.getElementById("shorts-ed-hook-chk"),
    edHookAllChk: document.getElementById("shorts-ed-hook-all-chk"),
    edHookText: document.getElementById("shorts-ed-hook-text"),
    edHookClearBtn: document.getElementById("shorts-ed-hook-clear-btn"),
    edHookStyle: document.getElementById("shorts-ed-hook-style"),
    edHookSize: document.getElementById("shorts-ed-hook-size"),
    edHookSizeVal: document.getElementById("shorts-ed-hook-size-val"),
    edHookY: document.getElementById("shorts-ed-hook-y"),
    edHookYVal: document.getElementById("shorts-ed-hook-y-val"),
    edHookTextColor: document.getElementById("shorts-ed-hook-text-color"),
    edHookBgColor: document.getElementById("shorts-ed-hook-bg-color"),
    edHookStart: document.getElementById("shorts-ed-hook-start"),
    edHookEnd: document.getElementById("shorts-ed-hook-end"),
    edOffsetY: document.getElementById("shorts-ed-offset-y"),
    edOffsetYVal: document.getElementById("shorts-ed-offset-y-val"),
    edVidScale: document.getElementById("shorts-ed-vid-scale"),
    edVidScaleVal: document.getElementById("shorts-ed-vid-scale-val"),
    edVidPosX: document.getElementById("shorts-ed-vid-pos-x"),
    edVidPosXVal: document.getElementById("shorts-ed-vid-pos-x-val"),
    edVidPosY: document.getElementById("shorts-ed-vid-pos-y"),
    edVidPosYVal: document.getElementById("shorts-ed-vid-pos-y-val"),
    edColorBright: document.getElementById("shorts-ed-color-bright"),
    edColorContrast: document.getElementById("shorts-ed-color-contrast"),
    edColorSat: document.getElementById("shorts-ed-color-sat"),
    edAudioVol: document.getElementById("shorts-ed-audio-vol"),
    edAudioVolVal: document.getElementById("shorts-ed-audio-vol-val"),
    edAudioMute: document.getElementById("shorts-ed-audio-mute"),
    edTrimStart: document.getElementById("shorts-ed-trim-start"),
    edTrimEnd: document.getElementById("shorts-ed-trim-end"),
    // Pro Bin & Multi-Track Timeline
    proScenesList: document.getElementById("shorts-pro-scenes-list"),
    proBinScenes: document.getElementById("shorts-pro-bin-scenes"),
    proBinEffects: document.getElementById("shorts-pro-bin-effects"),
    proBinAddCue: document.getElementById("shorts-pro-bin-add-cue"),
    proBinResetTrim: document.getElementById("shorts-pro-bin-reset-trim"),
    tlMarkInBtn: document.getElementById("shorts-tl-mark-in-btn"),
    tlMarkOutBtn: document.getElementById("shorts-tl-mark-out-btn"),
    tlResetTrimBtn: document.getElementById("shorts-tl-reset-trim-btn"),
    tlAddCueBtn: document.getElementById("shorts-tl-add-cue-btn"),
    tlSplitCuesBtn: document.getElementById("shorts-tl-split-cues-btn"),
    tlDelCueBtn: document.getElementById("shorts-tl-del-cue-btn"),
    tlSelInfo: document.getElementById("shorts-tl-sel-info"),
    tlZoom: document.getElementById("shorts-tl-zoom"),
    tlCueBar: document.getElementById("shorts-tl-cue-bar"),
    tlCueText: document.getElementById("shorts-tl-cue-text"),
    tlCueStart: document.getElementById("shorts-tl-cue-start"),
    tlCueEnd: document.getElementById("shorts-tl-cue-end"),
    tlCueClearAllBtn: document.getElementById("shorts-tl-cue-clear-all-btn"),
    tlEyeTitle: document.getElementById("shorts-tl-eye-title"),
    tlSubBadge: document.getElementById("shorts-tl-sub-badge"),
    tlMuteAudio: document.getElementById("shorts-tl-mute-audio"),
    tlCanvas: document.getElementById("shorts-tl-canvas"),
    tlRuler: document.getElementById("shorts-tl-ruler"),
    tlTrackTitle: document.getElementById("shorts-tl-track-title"),
    tlTrackSub: document.getElementById("shorts-tl-track-sub"),
    tlTrackVideo: document.getElementById("shorts-tl-track-video"),
    tlTrackAudio: document.getElementById("shorts-tl-track-audio"),
    tlPlayhead: document.getElementById("shorts-tl-playhead"),
    bizSummary: document.getElementById("shorts-biz-summary"),
    bizSummaryText: document.getElementById("shorts-biz-summary-text"),
    useBizRefBtn: document.getElementById("shorts-use-biz-ref-btn"),

    // Controls
    modelSelect: document.getElementById("shorts-model-select"),
    imgProviderSelect: document.getElementById("shorts-img-provider-select"),
    imgModelSelect: document.getElementById("shorts-img-model-select"),
    customModelWrap: document.getElementById("shorts-custom-model-wrap"),
    customModelInput: document.getElementById("shorts-custom-model-input"),
    resolutionSelect: document.getElementById("shorts-resolution-select"),
    priceBadge: document.getElementById("shorts-price-badge"),
    aspectSelect: document.getElementById("shorts-aspect-select"),
    durationSelect: document.getElementById("shorts-duration-select"),
    scenesSelect: document.getElementById("shorts-scenes-select"),
    formatShortBtn: document.getElementById("shorts-format-short"),
    formatLongBtn: document.getElementById("shorts-format-long"),
    totalDurationHint: document.getElementById("shorts-total-duration-hint"),
    sequelBanner: document.getElementById("shorts-sequel-banner"),
    sequelBannerTitle: document.getElementById("shorts-sequel-banner-title"),
    sequelBannerDesc: document.getElementById("shorts-sequel-banner-desc"),
    sequelThumbs: document.getElementById("shorts-sequel-thumbs"),
    syncSequelBtn: document.getElementById("shorts-sync-sequel-btn"),
    clearSequelBtn: document.getElementById("shorts-clear-sequel-btn"),
    businessSelect: document.getElementById("shorts-business-select"),
    audioChk: document.getElementById("shorts-audio-chk"),
    pickRefBtn: document.getElementById("shorts-pick-ref-btn"),
    refPreview: document.getElementById("shorts-ref-preview"),
    refThumb: document.getElementById("shorts-ref-thumb"),
    refName: document.getElementById("shorts-ref-name"),
    clearRefBtn: document.getElementById("shorts-clear-ref-btn"),
    topicInput: document.getElementById("shorts-topic-input"),
    instructionsInput: document.getElementById("shorts-instructions-input"),
    planBtn: document.getElementById("shorts-plan-btn"),
    quickGenBtn: document.getElementById("shorts-quick-gen-btn"),
    cancelBtn: document.getElementById("shorts-cancel-btn"),
    statusText: document.getElementById("shorts-status-text"),
    progressWrap: document.getElementById("shorts-progress-wrap"),
    progressFill: document.getElementById("shorts-progress-fill"),
    progressStage: document.getElementById("shorts-progress-stage"),

    // Project / Storyboard / Video Preview
    projectSection: document.getElementById("shorts-project-section"),
    projectHeading: document.getElementById("shorts-project-heading"),
    projectMeta: document.getElementById("shorts-project-meta"),
    confirmToggleBtn: document.getElementById("shorts-confirm-toggle-btn"),
    sequelBtn: document.getElementById("shorts-sequel-btn"),
    addSceneBtn: document.getElementById("shorts-add-scene-btn"),
    genAllBiblesBtn: document.getElementById("shorts-gen-all-bibles-btn"),
    addCharBibleBtn: document.getElementById("shorts-add-char-bible-btn"),
    addBgBibleBtn: document.getElementById("shorts-add-bg-bible-btn"),
    charBiblesList: document.getElementById("shorts-char-bibles-list"),
    bgBiblesList: document.getElementById("shorts-bg-bibles-list"),
    genAllBtn: document.getElementById("shorts-gen-all-btn"),
    stitchAllBtn: document.getElementById("shorts-stitch-all-btn"),
    exportBtn: document.getElementById("shorts-export-btn"),
    finalRenderBar: document.getElementById("shorts-final-render-bar"),
    finalRenderMeta: document.getElementById("shorts-final-render-meta"),
    finalVideoEl: document.getElementById("shorts-final-video-el"),
    finalOpenFolderBtn: document.getElementById("shorts-final-open-folder-btn"),
    finalGoPublishBtn: document.getElementById("shorts-final-go-publish-btn"),
    titleInput: document.getElementById("shorts-title-input"),
    hookInput: document.getElementById("shorts-hook-input"),
    scenesList: document.getElementById("shorts-scenes-list"),
    captionInput: document.getElementById("shorts-caption-input"),
    hashtagsInput: document.getElementById("shorts-hashtags-input"),
    copyCaptionBtn: document.getElementById("shorts-copy-caption-btn"),
    videoPublishBox: document.getElementById("shorts-video-publish-box"),
    manageProfilesBtn: document.getElementById("shorts-manage-profiles-btn"),
    publishBtn: document.getElementById("shorts-publish-btn"),
    selectedBadge: document.getElementById("shorts-selected-badge"),
    activeProfilePill: document.getElementById("shorts-active-profile-pill"),
    checkAllLoginBtn: document.getElementById("shorts-check-all-login-btn"),
    uploadHistory: document.getElementById("shorts-upload-history"),
    uploadTargetsList: document.getElementById("shorts-upload-targets-list"),
    uploadProgressRow: document.getElementById("shorts-upload-progress-row"),
    uploadStatusText: document.getElementById("shorts-upload-status-text"),
    uploadResultsList: document.getElementById("shorts-upload-results-list"),
  };

  const sState = {
    initialized: false,
    activeStep: "setup", // "setup" | "storyboard" | "editor" | "publish"
    videoFormat: "short", // "short" | "long"
    edSceneIdx: 0,
    edPreviewMode: "live", // "live" | "rendered"
    edRafId: null,
    edActiveTab: "style",
    edMode: (() => {
      try {
        return localStorage.getItem("shorts_editor_mode") === "pro" ? "pro" : "simple";
      } catch (_) {
        return "simple";
      }
    })(),
    edWide: false,
    edSelectedLayer: "subtitle",
    edSelectedCueId: null,
    edTlZoom: 100,
    edBinTab: "scenes",
    confirmDeleteId: null,
    confirmDeleteTimer: null,
    models: [],
    projects: [],
    activeProject: null,
    refImagePath: null,
    busy: false,
    publishBusy: false,
    videoUrlCache: new Map(),
    saveTimer: null,
    lastAppliedBizProfKey: "",
    uploadTargets: [
      { id: "sh_t_1", enabled: true, platform: "youtube", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_2", enabled: false, platform: "tiktok", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_3", enabled: false, platform: "instagram", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_4", enabled: false, platform: "threads", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_5", enabled: false, platform: "naver_tv", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
    ],
  };

  const VIDEO_PLATFORMS = [
    { id: "youtube", label: "유튜브 (Shorts)" },
    { id: "tiktok", label: "틱톡" },
    { id: "instagram", label: "인스타그램 (릴스)" },
    { id: "threads", label: "쓰레드" },
    { id: "naver_tv", label: "네이버TV" },
  ];

  const videoPublishBoard = bridge.createBlogStylePublishBoard
    ? bridge.createBlogStylePublishBoard({
        containerEl: els.uploadTargetsList,
        profilePillEl: els.activeProfilePill,
        checkAllBtnEl: els.checkAllLoginBtn,
        countBadgeEl: els.selectedBadge,
        platforms: VIDEO_PLATFORMS,
        channel: "shorts",
        getBusinessId: () => sState.activeProject?.business_id || els.businessSelect?.value || null,
        defaultPrimaryPlatform: "youtube",
      })
    : null;

  function renderVideoPublishUi() {
    const proj = sState.activeProject;
    if (!proj) return;
    if (els.confirmToggleBtn) {
      const isConf = Boolean(proj.confirmed);
      els.confirmToggleBtn.textContent = isConf ? "✓ 발행 승인됨" : "발행 승인";
      els.confirmToggleBtn.className = `btn ${isConf ? "btn-success" : "btn-secondary"} btn-sm`;
    }

    videoPublishBoard?.render();

    if (els.uploadHistory) {
      const uploads = Array.isArray(proj.uploads) ? proj.uploads : [];
      if (!uploads.length) {
        els.uploadHistory.classList.add("hidden");
        els.uploadHistory.innerHTML = "";
      } else {
        els.uploadHistory.classList.remove("hidden");
        els.uploadHistory.innerHTML = "";
        for (const u of uploads.slice(-8).reverse()) {
          const meta = VIDEO_PLATFORMS.find((x) => x.id === u.platform);
          const profTag = u.profile_id ? ` · ${u.profile_id}` : "";
          const chip = document.createElement("span");
          chip.className = "pill pill-ok";
          chip.textContent = `${meta?.label || u.platform}${profTag} 업로드됨 (${formatShortTimestamp ? formatShortTimestamp(u.uploaded_at) : ""})`;
          els.uploadHistory.appendChild(chip);
        }
      }
    }
  }

  async function publishActiveShortsToTargets() {
    if (sState.publishBusy || !sState.activeProject) return;
    const targets = videoPublishBoard?.getSelectedTargets() || [];
    if (!targets.length) {
      showToast("업로드할 영상 플랫폼(유튜브·틱톡·인스타·쓰레드·네이버TV)을 1개 이상 체크해 주세요.");
      return;
    }
    if (pure.countCompletedScenes(sState.activeProject) === 0) {
      showToast("생성 완료된 MP4 영상이 없습니다. 먼저 Kie.ai로 영상을 생성해 주세요.");
      return;
    }

    sState.publishBusy = true;
    if (els.publishBtn) els.publishBtn.disabled = true;
    els.uploadProgressRow?.classList.remove("hidden");
    if (els.uploadStatusText) els.uploadStatusText.textContent = "영상 업로드 준비 중...";
    els.uploadResultsList?.classList.add("hidden");

    try {
      const saved = await invoke("upsert_shorts_project", { project: sState.activeProject });
      upsertLocalProject(saved);

      const resp = await invoke("publish_shorts_video", {
        projectId: saved.id,
        targets,
        businessId: saved.business_id || els.businessSelect?.value || null,
        sceneIndex: null,
        titleOverride: null,
        captionOverride: null,
      });

      if (resp?.project) {
        upsertLocalProject(resp.project);
        renderVideoPublishUi();
      }
      if (els.uploadResultsList && Array.isArray(resp?.outcomes)) {
        els.uploadResultsList.innerHTML = "";
        for (const o of resp.outcomes) {
          const row = document.createElement("div");
          row.className = `cn-sns-result-item ${o.ok ? "is-ok" : "is-err"}`;
          const profTag = o.profile_id ? ` [${o.profile_id}]` : " [기본]";
          row.innerHTML = `
            <span class="pill ${o.ok ? "pill-ok" : "pill-err"}">${o.display_name}${profTag}</span>
            <span class="cn-sns-result-msg"></span>
            ${o.url ? `<button type="button" class="btn btn-ghost btn-sm cn-sns-open-url">열기 ↗</button>` : ""}
          `;
          row.querySelector(".cn-sns-result-msg").textContent = o.message || "";
          row.querySelector(".cn-sns-open-url")?.addEventListener("click", () => {
            openExternalSafe?.(o.url);
          });
          els.uploadResultsList.appendChild(row);
        }
        els.uploadResultsList.classList.remove("hidden");
      }
      if (resp?.success_count > 0) {
        showToast(`영상 플랫폼 ${resp.success_count}곳에 업로드를 완료했습니다!`);
      } else {
        showToast("영상 업로드에 실패했습니다. 선택한 브라우저 프로필의 로그인 상태를 확인해 주세요.");
      }
    } catch (err) {
      presentParsedError(err, "영상 업로드 실패");
    } finally {
      sState.publishBusy = false;
      if (els.publishBtn) els.publishBtn.disabled = false;
      els.uploadProgressRow?.classList.add("hidden");
    }
  }

  function hasKieKey() {
    return pure.hasKieApiKey(getImageSettings?.());
  }

  function promptKieApiKey(reason = "영상 생성은 Kie.ai 전용입니다. Kie.ai API 키를 입력해 주세요.") {
    syncKieKeyGate();
    if (els.noKeyBanner) {
      els.noKeyBanner.classList.remove("hidden");
      els.noKeyBanner.scrollIntoView({ behavior: "smooth", block: "center" });
      els.noKeyBanner.classList.add("is-highlighted");
      setTimeout(() => els.noKeyBanner?.classList.remove("is-highlighted"), 1800);
    }
    if (els.inlineKeyInput) {
      els.inlineKeyInput.focus();
    }
    showAlert({
      level: "warn",
      title: "Kie.ai API 키 입력이 필요합니다",
      message: reason,
      actionLabel: "API 설정에서 입력",
      onAction: () => openSettingsModal({ focusKie: true }),
    });
  }

  function syncKieKeyGate() {
    const ok = hasKieKey();
    els.noKeyBanner?.classList.toggle("hidden", ok);
    if (els.kieStatusPill) {
      els.kieStatusPill.textContent = ok ? "Kie.ai 연동됨" : "Kie.ai 키 미설정";
      els.kieStatusPill.className = `pill ${ok ? "pill-ok" : "pill-warn"}`;
    }
  }

  function syncModelUi(preferredDur = null, preferredRes = null) {
    if (!els.modelSelect) return;
    const preferredNum =
      typeof preferredDur === "number" && Number.isFinite(preferredDur) && preferredDur > 0
        ? Math.round(preferredDur)
        : null;
    const preferredResStr =
      typeof preferredRes === "string" && preferredRes.trim() ? preferredRes.trim() : null;
    const sel = els.modelSelect.value;
    const isCustom = sel === pure.CUSTOM_MODEL_VALUE;
    els.customModelWrap?.classList.toggle("hidden", !isCustom);
    const modelObj = sState.models.find((m) => m.id === sel);

    let nextRes = pure.DEFAULT_VIDEO_RESOLUTION;
    if (els.resolutionSelect) {
      const resOpts = pure.getModelResolutionOptions(isCustom ? null : (modelObj || sel));
      const defaultRes =
        modelObj?.default_resolution && resOpts.includes(pure.normalizeResolutionId(modelObj.default_resolution))
          ? pure.normalizeResolutionId(modelObj.default_resolution)
          : resOpts.includes(pure.DEFAULT_VIDEO_RESOLUTION)
            ? pure.DEFAULT_VIDEO_RESOLUTION
            : resOpts[0];
      const curRes = els.resolutionSelect.value;
      const isFixed = resOpts.length <= 1;
      const targetResKey = `${resOpts.join(",")}|${defaultRes}`;
      if (els.resolutionSelect.dataset.optionsKey !== targetResKey) {
        els.resolutionSelect.innerHTML = "";
        for (const r of resOpts) {
          const opt = document.createElement("option");
          opt.value = r;
          opt.textContent = pure.formatResolutionLabel(r, { isDefault: r === defaultRes, isFixed });
          els.resolutionSelect.appendChild(opt);
        }
        els.resolutionSelect.dataset.optionsKey = targetResKey;
      }
      nextRes = pure.pickNearestResolution(resOpts, preferredResStr || curRes, defaultRes);
      els.resolutionSelect.value = nextRes;
      els.resolutionSelect.disabled = isFixed;
    } else {
      nextRes = preferredResStr || pure.DEFAULT_VIDEO_RESOLUTION;
    }

    if (els.durationSelect) {
      const baseOpts = pure.getModelDurationOptions(isCustom ? null : (modelObj || sel), nextRes);
      const defaultDur =
        modelObj?.default_duration && baseOpts.includes(modelObj.default_duration)
          ? modelObj.default_duration
          : baseOpts.includes(5)
            ? 5
            : baseOpts[0];
      const opts =
        preferredNum !== null && preferredNum >= 2 && preferredNum <= 60 && !baseOpts.includes(preferredNum)
          ? [...baseOpts, preferredNum].sort((a, b) => a - b)
          : baseOpts;
      const curDur = Number(els.durationSelect.value);
      const targetKey = `${opts.join(",")}|${defaultDur}`;
      if (els.durationSelect.dataset.optionsKey !== targetKey) {
        els.durationSelect.innerHTML = "";
        for (const d of opts) {
          const opt = document.createElement("option");
          opt.value = String(d);
          opt.textContent = d === defaultDur ? `${d}초 (기본)` : `${d}초`;
          els.durationSelect.appendChild(opt);
        }
        els.durationSelect.dataset.optionsKey = targetKey;
      }
      const nextDur =
        preferredNum !== null
          ? opts.includes(preferredNum)
            ? preferredNum
            : pure.pickNearestDuration(opts, preferredNum, defaultDur)
          : pure.pickNearestDuration(opts, curDur, defaultDur);
      els.durationSelect.value = String(nextDur);
    }
    if (els.priceBadge) {
      if (isCustom) {
        els.priceBadge.textContent = `커스텀 모델 · ${pure.formatResolutionTag(nextRes)}`;
        els.priceBadge.title = "직접 입력한 Kie.ai 모델 ID는 공식 단가를 확인해 주세요.";
      } else {
        const est = pure.estimateShortsCost(modelObj, {
          durationSec: Number(els.durationSelect?.value) || modelObj?.default_duration || 8,
          sceneCount: Number(els.scenesSelect?.value) || 1,
          withAudio: Boolean(els.audioChk?.checked),
          resolution: nextRes,
        });
        els.priceBadge.textContent = est.display;
        els.priceBadge.title = "1 credit = $0.005 기준 예상 비용 (실패 시 과금 없음 · 모델/해상도 변경 시 달라질 수 있음)";
      }
    }
    syncVideoFormatUi();
  }

  function currentVideoFormat() {
    const sc = Number(els.scenesSelect?.value) || 1;
    return sState.videoFormat === "long" || sc >= 5 ? "long" : "short";
  }

  function syncVideoFormatUi() {
    const sc = Number(els.scenesSelect?.value) || 1;
    const dur = Number(els.durationSelect?.value) || 5;
    const fmt = sState.videoFormat === "long" || sc >= 5 ? "long" : "short";
    els.formatShortBtn?.classList.toggle("active", fmt === "short");
    els.formatLongBtn?.classList.toggle("active", fmt === "long");
    if (els.totalDurationHint) {
      els.totalDurationHint.textContent = `총 예상 길이 약 ${pure.formatDurationSummary(sc * dur)} · ${sc}씬 × ${dur}초`;
    }
  }

  function applyVideoFormatPreset(fmt, { updateAspect = true, updateScenes = true } = {}) {
    const next = fmt === "long" ? "long" : "short";
    sState.videoFormat = next;
    if (updateAspect && els.aspectSelect) {
      els.aspectSelect.value = next === "long" ? "16:9" : "9:16";
    }
    if (updateScenes && els.scenesSelect) {
      const cur = Number(els.scenesSelect.value) || 1;
      if (next === "long" && cur < 5) {
        els.scenesSelect.value = "6";
      } else if (next === "short" && cur >= 5) {
        els.scenesSelect.value = "3";
      }
    }
    syncModelUi();
  }

  function renderModelsSelect() {
    if (!els.modelSelect) return;
    const prev = els.modelSelect.value;
    els.modelSelect.innerHTML = "";
    const groups = new Map();
    const ungrouped = [];
    for (const m of sState.models) {
      const gName = String(m.group || "").trim();
      if (gName) {
        if (!groups.has(gName)) groups.set(gName, []);
        groups.get(gName).push(m);
      } else {
        ungrouped.push(m);
      }
    }
    for (const m of ungrouped) {
      const opt = document.createElement("option");
      opt.value = m.id;
      opt.textContent = m.name;
      els.modelSelect.appendChild(opt);
    }
    for (const [gName, items] of groups.entries()) {
      const og = document.createElement("optgroup");
      og.label = gName;
      for (const m of items) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.name;
        og.appendChild(opt);
      }
      els.modelSelect.appendChild(og);
    }
    const customOpt = document.createElement("option");
    customOpt.value = pure.CUSTOM_MODEL_VALUE;
    customOpt.textContent = "직접 모델 ID 입력...";
    els.modelSelect.appendChild(customOpt);

    if (prev && Array.from(els.modelSelect.options).some((o) => o.value === prev)) {
      els.modelSelect.value = prev;
    } else if (sState.models.length) {
      els.modelSelect.value = sState.models[0].id;
    }
    syncModelUi();
  }

  function getBusinessName(bizId) {
    if (!bizId) return "";
    return (getBusinesses?.() || []).find((b) => b.id === bizId)?.name || "";
  }

  function syncStepNav() {
    const proj = sState.activeProject;
    const hasProj = Boolean(proj);
    const totalCnt = (proj?.scenes || []).length;
    const doneCnt = pure.countCompletedScenes(proj);

    if (!hasProj && sState.activeStep !== "setup") {
      sState.activeStep = "setup";
    }

    if (els.stepTabSetup) {
      els.stepTabSetup.classList.toggle("active", sState.activeStep === "setup");
      els.stepTabSetup.setAttribute("aria-selected", String(sState.activeStep === "setup"));
    }
    if (els.stepTabStoryboard) {
      els.stepTabStoryboard.disabled = !hasProj;
      els.stepTabStoryboard.classList.toggle("active", sState.activeStep === "storyboard");
      els.stepTabStoryboard.setAttribute("aria-selected", String(sState.activeStep === "storyboard"));
    }
    if (els.stepTabEditor) {
      els.stepTabEditor.disabled = !hasProj;
      els.stepTabEditor.classList.toggle("active", sState.activeStep === "editor");
      els.stepTabEditor.setAttribute("aria-selected", String(sState.activeStep === "editor"));
    }
    if (els.stepTabPublish) {
      els.stepTabPublish.disabled = !hasProj;
      els.stepTabPublish.classList.toggle("active", sState.activeStep === "publish");
      els.stepTabPublish.setAttribute("aria-selected", String(sState.activeStep === "publish"));
    }

    if (els.stepStoryboardBadge) {
      els.stepStoryboardBadge.textContent = `${totalCnt}씬`;
      els.stepStoryboardBadge.classList.toggle("hidden", !hasProj);
    }
    if (els.stepEditorBadge) {
      els.stepEditorBadge.textContent = proj?.rendered_video_path ? "렌더됨" : "편집";
      els.stepEditorBadge.classList.toggle("hidden", !hasProj);
    }
    if (els.stepPublishBadge) {
      els.stepPublishBadge.textContent = `MP4 ${doneCnt}/${totalCnt}`;
      els.stepPublishBadge.classList.toggle("hidden", !hasProj);
    }

    els.stepSetup?.classList.toggle("hidden", sState.activeStep !== "setup");
    els.projectSection?.classList.toggle("hidden", !hasProj || sState.activeStep !== "storyboard");
    els.stepEditor?.classList.toggle("hidden", !hasProj || sState.activeStep !== "editor");
    els.stepPublish?.classList.toggle("hidden", !hasProj || sState.activeStep !== "publish");
  }

  function setShortsStep(step) {
    const hasProj = Boolean(sState.activeProject);
    const normalized =
      step === "publish" && hasProj
        ? "publish"
        : step === "editor" && hasProj
          ? "editor"
          : step === "storyboard" && hasProj
            ? "storyboard"
            : "setup";
    sState.activeStep = normalized;
    syncStepNav();
    if (normalized === "editor") {
      setEditorMode(sState.edMode, { skipSave: true });
      syncEditorUi();
    } else {
      els.workspaceBody?.classList.remove("shorts-pro-expanded");
      if (els.edVideo && !els.edVideo.paused) {
        els.edVideo.pause();
      }
    }
  }

  function setEditorMode(mode, { skipSave = false } = {}) {
    const next = mode === "pro" ? "pro" : "simple";
    sState.edMode = next;
    if (!skipSave) {
      try {
        localStorage.setItem("shorts_editor_mode", next);
      } catch (_) {}
    }
    const isPro = next === "pro";
    els.stepEditor?.classList.toggle("is-pro-mode", isPro);
    els.edModeSimpleBtn?.classList.toggle("active", !isPro);
    els.edModeProBtn?.classList.toggle("active", isPro);
    if (els.edWideBtn) {
      els.edWideBtn.textContent = sState.edWide ? "⤡ 기본 폭" : "⤢ 넓은 화면";
    }
    const shouldExpand = isPro && sState.activeStep === "editor" && (sState.edWide || window.innerWidth < 1380);
    els.workspaceBody?.classList.toggle("shorts-pro-expanded", shouldExpand);
    if (isPro) {
      renderProBin();
      renderProTimeline();
    }
  }

  function switchSimpleEdTab(target) {
    sState.edActiveTab = target;
    document.querySelectorAll(".shorts-ed-tab").forEach((t) => {
      const active = t.dataset.edTab === target;
      t.classList.toggle("active", active);
      t.setAttribute("aria-selected", String(active));
    });
    document.querySelectorAll(".shorts-ed-pane").forEach((p) => {
      if (p.dataset.edPane === "video") return;
      p.classList.toggle("hidden", p.dataset.edPane !== target);
    });
  }

  function activeSceneDurationSec() {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    const vd = Number(els.edVideo?.duration);
    if (Number.isFinite(vd) && vd > 0.3) return vd;
    return Math.max(0.5, Number(sc?.duration_sec) || 5);
  }

  function getActiveHookText(proj, cfg) {
    if (cfg && typeof cfg.hook_text === "string") {
      return cfg.hook_text.trim();
    }
    return String(proj?.hook_line || "").trim();
  }

  function ensureCueArrayForEdit(sc, dur) {
    if (!sc) return [];
    if (!Array.isArray(sc.subtitle_cues)) sc.subtitle_cues = [];
    if (sc.subtitle_cues.length === 0 && String(sc.on_screen_text || "").trim()) {
      const cfg = ensureRemotionConfig();
      const s0 = Math.max(0, Number(cfg.subtitle_start_sec) || 0);
      const e0 = Number(cfg.subtitle_end_sec) > s0 ? Math.min(dur, Number(cfg.subtitle_end_sec)) : dur;
      sc.subtitle_cues = pure.splitSubtitleToCues(sc.on_screen_text, s0, e0);
    }
    return sc.subtitle_cues;
  }

  function ensureRemotionConfig() {
    if (!sState.activeProject) return pure.mergeRemotionConfig(null);
    sState.activeProject.remotion_config = pure.mergeRemotionConfig(sState.activeProject.remotion_config);
    return sState.activeProject.remotion_config;
  }

  function hexToRgbaCss(hex, alpha) {
    const clean = String(hex || "#000000").replace("#", "").trim();
    const full = clean.length === 3 ? clean.split("").map((c) => c + c).join("") : clean.padEnd(6, "0").slice(0, 6);
    const r = parseInt(full.slice(0, 2), 16) || 0;
    const g = parseInt(full.slice(2, 4), 16) || 0;
    const b = parseInt(full.slice(4, 6), 16) || 0;
    return `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
  }

  function renderEditorOverlayFrame() {
    const proj = sState.activeProject;
    if (!proj || !els.edSubtitleBox) return;
    const cfg = ensureRemotionConfig();
    const sc = proj.scenes?.[sState.edSceneIdx] || proj.scenes?.[0];
    const isRenderedMode = sState.edPreviewMode === "rendered";

    const dur = activeSceneDurationSec();
    const trimStart = Math.max(0, Math.min(dur - 0.3, Number(sc?.trim_start_sec) || 0));
    const rawTrimEnd = Number(sc?.trim_end_sec) || 0;
    const trimEnd = rawTrimEnd > trimStart + 0.3 ? Math.min(dur, rawTrimEnd) : dur;
    let cur = Number(els.edVideo?.currentTime) || 0;

    if (!isRenderedMode && els.edVideo && !els.edVideo.paused && trimEnd - trimStart > 0.3) {
      if (cur < trimStart - 0.05 || cur >= trimEnd) {
        els.edVideo.currentTime = trimStart;
        cur = trimStart;
      }
    }

    if (els.edScrubber && Number.isFinite(dur) && dur > 0) {
      els.edScrubber.value = String(Math.min(100, (cur / dur) * 100));
    }
    if (els.edTimeLabel) {
      els.edTimeLabel.textContent = `${cur.toFixed(1)} / ${dur.toFixed(1)}s`;
    }
    if (els.edProTc) {
      els.edProTc.textContent = pure.formatTimecode(cur, 30);
    }
    if (els.tlPlayhead && dur > 0) {
      els.tlPlayhead.style.left = `${Math.max(0, Math.min(100, (cur / dur) * 100)).toFixed(3)}%`;
    }

    if (isRenderedMode) {
      els.edGradient?.classList.add("hidden");
      els.edProgressTrack?.classList.add("hidden");
      els.edHookWrap?.classList.add("hidden");
      els.edSubtitleLayer?.classList.add("hidden");
      if (els.edVideo) {
        els.edVideo.style.opacity = "1";
        els.edVideo.style.transform = "none";
        els.edVideo.style.filter = "none";
      }
      return;
    }

    const st = pure.computePreviewOverlayState(cfg, sc?.on_screen_text || "", cur, dur, sc?.subtitle_cues || []);
    if (els.edVideo) {
      els.edVideo.style.opacity = st.videoOpacity.toFixed(3);
      els.edVideo.style.transform = st.videoTransform;
      els.edVideo.style.filter = st.videoFilter;
      els.edVideo.muted = Boolean(cfg.audio_muted);
      els.edVideo.volume = Math.max(0, Math.min(1, Number(cfg.audio_volume ?? 1)));
    }
    els.edGradient?.classList.toggle("hidden", !cfg.show_bottom_gradient);
    els.edProgressTrack?.classList.toggle("hidden", !cfg.show_progress_bar);
    if (els.edProgressBar) {
      els.edProgressBar.style.width = `${st.progressPct.toFixed(2)}%`;
      els.edProgressBar.style.backgroundColor = cfg.accent_color;
    }

    const canvasW = els.edCanvas?.clientWidth || 300;
    const scale = canvasW / 1080;

    // Top title (hook badge) rendering
    const hookText = getActiveHookText(proj, cfg);
    const hookAllowed = Boolean(cfg.show_hook_badge && (cfg.hook_all_scenes || sState.edSceneIdx === 0) && hookText);
    const showHook = hookAllowed && st.hookVisible;
    els.edHookWrap?.classList.toggle("hidden", !showHook);
    els.edHookWrap?.classList.toggle("is-banner", cfg.hook_style === "banner");
    if (els.edHookWrap) {
      els.edHookWrap.style.top = `${cfg.hook_offset_y}%`;
    }
    if (els.edHookBadge) {
      els.edHookBadge.classList.toggle("is-selected-layer", sState.edSelectedLayer === "title");
      if (showHook) {
        const bg = cfg.hook_bg_color || cfg.accent_color || "#FFD43B";
        const fg = cfg.hook_text_color || "#11131A";
        const hSize = Math.max(10, Math.round(cfg.hook_font_size * scale));
        els.edHookBadge.textContent = hookText;
        els.edHookBadge.style.fontSize = `${hSize}px`;
        els.edHookBadge.style.opacity = st.hookOpacity.toFixed(3);
        els.edHookBadge.style.border = "none";
        els.edHookBadge.style.borderLeft = "none";
        els.edHookBadge.style.textShadow = "none";
        els.edHookBadge.style.boxShadow = "none";
        els.edHookBadge.style.backdropFilter = "none";
        if (cfg.hook_style === "banner") {
          els.edHookBadge.style.background = bg;
          els.edHookBadge.style.color = fg;
          els.edHookBadge.style.borderRadius = "0";
          els.edHookBadge.style.padding = "7px 14px";
          els.edHookBadge.style.width = "100%";
          els.edHookBadge.style.maxWidth = "100%";
          els.edHookBadge.style.boxShadow = "0 4px 14px rgba(0,0,0,0.34)";
        } else if (cfg.hook_style === "clean") {
          els.edHookBadge.style.background = "transparent";
          els.edHookBadge.style.color = cfg.hook_text_color || "#FFFFFF";
          els.edHookBadge.style.borderRadius = "6px";
          els.edHookBadge.style.padding = "3px 10px";
          els.edHookBadge.style.width = "auto";
          els.edHookBadge.style.maxWidth = "92%";
          els.edHookBadge.style.textShadow = "0 2px 10px rgba(0,0,0,0.9)";
        } else if (cfg.hook_style === "accent_bar") {
          els.edHookBadge.style.background = "rgba(12, 16, 26, 0.78)";
          els.edHookBadge.style.color = cfg.hook_text_color || "#FFFFFF";
          els.edHookBadge.style.borderLeft = `4px solid ${bg}`;
          els.edHookBadge.style.borderRadius = "3px 8px 8px 3px";
          els.edHookBadge.style.padding = "5px 12px";
          els.edHookBadge.style.width = "auto";
          els.edHookBadge.style.maxWidth = "90%";
          els.edHookBadge.style.backdropFilter = "blur(6px)";
        } else {
          els.edHookBadge.style.background = bg;
          els.edHookBadge.style.color = fg;
          els.edHookBadge.style.borderRadius = "999px";
          els.edHookBadge.style.padding = "4px 12px";
          els.edHookBadge.style.width = "auto";
          els.edHookBadge.style.maxWidth = "90%";
          els.edHookBadge.style.boxShadow = "0 4px 14px rgba(0,0,0,0.34)";
        }
      }
    }

    els.edSubtitleLayer?.classList.remove("hidden");
    if (els.edSubtitleLayer) {
      els.edSubtitleLayer.style.top = `${cfg.offset_y}%`;
      els.edSubtitleLayer.style.justifyContent =
        cfg.align === "left" ? "flex-start" : cfg.align === "right" ? "flex-end" : "center";
    }

    const fontPx = Math.max(11, Math.round(cfg.font_size * scale));
    const shadow = cfg.show_shadow ? "0 2px 8px rgba(0,0,0,0.85)" : "none";
    const bg = cfg.bg_opacity;

    const box = els.edSubtitleBox;
    box.classList.toggle("is-selected-layer", sState.edSelectedLayer === "subtitle");
    box.style.textAlign = cfg.align;
    box.style.fontSize = `${fontPx}px`;
    box.style.color = cfg.text_color;
    box.style.textShadow = shadow;
    box.style.opacity = st.activeLines.length ? st.opacity.toFixed(3) : "0";
    box.style.transform = `translateY(${st.translateY.toFixed(1)}px) scale(${st.scale.toFixed(3)})`;
    box.style.border = "none";
    box.style.borderLeft = "none";
    box.style.backdropFilter = "none";
    box.style.boxShadow = "none";

    if (cfg.preset === "impact_bold") {
      box.style.background = bg > 0 ? hexToRgbaCss("#0A0D14", bg * 0.72) : "transparent";
      box.style.border = bg > 0.15 ? `2px solid ${cfg.accent_color}` : "none";
      box.style.borderRadius = "10px";
      box.style.padding = "7px 12px";
      box.style.fontWeight = "900";
    } else if (cfg.preset === "minimal_cinema") {
      box.style.background = bg > 0.05 ? hexToRgbaCss("#000000", bg * 0.35) : "transparent";
      box.style.borderRadius = "6px";
      box.style.padding = "5px 10px";
      box.style.fontWeight = "600";
    } else if (cfg.preset === "warm_editorial") {
      box.style.background = hexToRgbaCss("#1F1812", Math.max(0.18, bg));
      box.style.borderLeft = `3px solid ${cfg.accent_color}`;
      box.style.borderRadius = "3px 10px 10px 3px";
      box.style.padding = "7px 11px";
      box.style.fontWeight = "700";
    } else {
      box.style.background = hexToRgbaCss("#0F131E", bg);
      box.style.border = `1px solid ${hexToRgbaCss("#FFFFFF", Math.min(0.28, bg * 0.35))}`;
      box.style.borderRadius = "12px";
      box.style.padding = "7px 13px";
      box.style.fontWeight = "800";
    }
    box.innerHTML = st.activeLines.map(() => `<div></div>`).join("");
    const divs = box.querySelectorAll("div");
    st.activeLines.forEach((l, i) => {
      if (divs[i]) divs[i].textContent = l;
    });
  }

  async function syncEditorVideoSource() {
    const proj = sState.activeProject;
    if (!proj || !els.edVideo) return;
    const sc = proj.scenes?.[sState.edSceneIdx] || proj.scenes?.[0];
    const targetPath =
      sState.edPreviewMode === "rendered"
        ? (proj.scenes?.length > 1 && proj.rendered_video_path) || sc?.video_path || sc?.raw_video_path
        : sc?.raw_video_path || sc?.video_path;

    els.edEmpty?.classList.toggle("hidden", Boolean(targetPath));
    els.edVideo.classList.toggle("hidden", !targetPath);
    if (!targetPath) {
      els.edVideo.removeAttribute("src");
      renderEditorOverlayFrame();
      return;
    }
    if (els.edVideo.dataset.loadedPath === targetPath && els.edVideo.src) {
      renderEditorOverlayFrame();
      return;
    }
    els.edVideo.dataset.loadedPath = targetPath;
    await hydrateVideoElement(els.edVideo, targetPath);
    renderEditorOverlayFrame();
  }

  function syncEditorUi() {
    const proj = sState.activeProject;
    if (!proj) return;
    if (sState.edSceneIdx >= (proj.scenes || []).length) sState.edSceneIdx = 0;
    const cfg = ensureRemotionConfig();
    const sc = proj.scenes?.[sState.edSceneIdx] || proj.scenes?.[0];

    if (els.edCanvas) els.edCanvas.dataset.aspect = proj.aspect_ratio || "9:16";
    els.edModeLive?.classList.toggle("active", sState.edPreviewMode === "live");
    els.edModeRendered?.classList.toggle("active", sState.edPreviewMode === "rendered");

    const readyScenes = (proj.scenes || []).filter((s) => Boolean(s?.raw_video_path || s?.video_path)).length;
    els.edRenderAllBtn?.classList.toggle("hidden", readyScenes < 2);
    if (els.edRenderSceneBtn) els.edRenderSceneBtn.disabled = sState.busy || !sc || (!sc.raw_video_path && !sc.video_path);
    if (els.edRenderAllBtn) els.edRenderAllBtn.disabled = sState.busy || readyScenes < 2;

    if (els.edScenePills) {
      const scenes = proj.scenes || [];
      els.edScenePills.classList.toggle("hidden", scenes.length <= 1);
      els.edScenePills.innerHTML = "";
      scenes.forEach((s, i) => {
        const b = document.createElement("button");
        b.type = "button";
        b.className = `btn btn-sm ${i === sState.edSceneIdx ? "btn-primary" : "btn-secondary"}`;
        b.textContent = `씬 ${i + 1} (${pure.formatSceneRoleLabel(s.role)})`;
        b.onclick = () => {
          sState.edSceneIdx = i;
          syncEditorUi();
        };
        els.edScenePills.appendChild(b);
      });
    }

    document.querySelectorAll(".shorts-ed-preset-card").forEach((card) => {
      card.classList.toggle("active", card.dataset.preset === cfg.preset);
    });
    if (els.edFontSize) els.edFontSize.value = String(cfg.font_size);
    if (els.edFontSizeVal) els.edFontSizeVal.textContent = String(cfg.font_size);
    if (els.edBgOpacity) els.edBgOpacity.value = String(Math.round(cfg.bg_opacity * 100));
    if (els.edBgOpacityVal) els.edBgOpacityVal.textContent = String(Math.round(cfg.bg_opacity * 100));
    if (els.edTextColor) els.edTextColor.value = cfg.text_color;
    if (els.edAccentColor) els.edAccentColor.value = cfg.accent_color;
    if (els.edShadowChk) els.edShadowChk.checked = Boolean(cfg.show_shadow);
    if (els.edGradientChk) els.edGradientChk.checked = Boolean(cfg.show_bottom_gradient);
    if (els.edProgressChk) els.edProgressChk.checked = Boolean(cfg.show_progress_bar);
    if (els.edInEffect) els.edInEffect.value = cfg.in_effect;
    if (els.edOutEffect) els.edOutEffect.value = cfg.out_effect;
    if (els.edVidFadeInChk) els.edVidFadeInChk.checked = Boolean(cfg.video_fade_in);
    if (els.edVidFadeOutChk) els.edVidFadeOutChk.checked = Boolean(cfg.video_fade_out);
    if (els.edVidZoomChk) els.edVidZoomChk.checked = Boolean(cfg.video_zoom);
    if (els.edSubText) els.edSubText.value = sc?.on_screen_text || "";
    if (els.edLineMode) els.edLineMode.value = cfg.line_mode;
    if (els.edSubStart) els.edSubStart.value = String(cfg.subtitle_start_sec);
    if (els.edSubEnd) els.edSubEnd.value = String(cfg.subtitle_end_sec);
    if (els.edHookChk) els.edHookChk.checked = Boolean(cfg.show_hook_badge);
    if (els.edHookAllChk) els.edHookAllChk.checked = Boolean(cfg.hook_all_scenes);
    if (els.edHookText) els.edHookText.value = cfg.hook_text !== undefined && cfg.hook_text !== null && cfg.hook_text !== "" ? cfg.hook_text : (proj.hook_line || "");
    if (els.edHookStyle) els.edHookStyle.value = cfg.hook_style || "pill";
    if (els.edHookSize) els.edHookSize.value = String(cfg.hook_font_size);
    if (els.edHookSizeVal) els.edHookSizeVal.textContent = String(cfg.hook_font_size);
    if (els.edHookY) els.edHookY.value = String(cfg.hook_offset_y);
    if (els.edHookYVal) els.edHookYVal.textContent = String(cfg.hook_offset_y);
    if (els.edHookTextColor) els.edHookTextColor.value = cfg.hook_text_color || "#11131A";
    if (els.edHookBgColor) els.edHookBgColor.value = cfg.hook_bg_color || cfg.accent_color || "#FFD43B";
    if (els.edHookStart) els.edHookStart.value = String(cfg.hook_start_sec || 0);
    if (els.edHookEnd) els.edHookEnd.value = String(cfg.hook_end_sec || 0);
    if (els.edOffsetY) els.edOffsetY.value = String(cfg.offset_y);
    if (els.edOffsetYVal) els.edOffsetYVal.textContent = String(cfg.offset_y);
    if (els.edVidScale) els.edVidScale.value = String(Math.round(cfg.video_scale * 100));
    if (els.edVidScaleVal) els.edVidScaleVal.textContent = String(Math.round(cfg.video_scale * 100));
    if (els.edVidPosX) els.edVidPosX.value = String(cfg.video_pos_x);
    if (els.edVidPosXVal) els.edVidPosXVal.textContent = String(cfg.video_pos_x);
    if (els.edVidPosY) els.edVidPosY.value = String(cfg.video_pos_y);
    if (els.edVidPosYVal) els.edVidPosYVal.textContent = String(cfg.video_pos_y);
    if (els.edColorBright) els.edColorBright.value = String(Math.round(cfg.color_brightness * 100));
    if (els.edColorContrast) els.edColorContrast.value = String(Math.round(cfg.color_contrast * 100));
    if (els.edColorSat) els.edColorSat.value = String(Math.round(cfg.color_saturate * 100));
    if (els.edAudioVol) els.edAudioVol.value = String(Math.round(cfg.audio_volume * 100));
    if (els.edAudioVolVal) els.edAudioVolVal.textContent = String(Math.round(cfg.audio_volume * 100));
    if (els.edAudioMute) els.edAudioMute.checked = Boolean(cfg.audio_muted);
    if (els.edMuteQuickBtn) els.edMuteQuickBtn.textContent = cfg.audio_muted ? "🔇" : "🔊";
    if (els.tlMuteAudio) els.tlMuteAudio.textContent = cfg.audio_muted ? "🔇" : "🔊";
    if (els.tlEyeTitle) els.tlEyeTitle.style.opacity = cfg.show_hook_badge ? "1" : "0.4";
    if (els.edTrimStart) els.edTrimStart.value = String(Number(sc?.trim_start_sec) || 0);
    if (els.edTrimEnd) els.edTrimEnd.value = String(Number(sc?.trim_end_sec) || 0);

    document.querySelectorAll(".shorts-ed-pos-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.pos === cfg.position);
    });
    document.querySelectorAll(".shorts-ed-align-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.align === cfg.align);
    });

    if (sState.edMode === "pro") {
      renderProBin();
      renderProTimeline();
    }

    void syncEditorVideoSource();
  }

  function renderProBin() {
    const proj = sState.activeProject;
    if (!proj || !els.proScenesList) return;
    const scenes = proj.scenes || [];
    els.proScenesList.innerHTML = "";
    scenes.forEach((sc, i) => {
      const item = document.createElement("div");
      item.className = `shorts-pro-scene-item${i === sState.edSceneIdx ? " active" : ""}`;
      const meta = document.createElement("div");
      meta.className = "shorts-pro-scene-item-meta";
      const title = document.createElement("strong");
      title.textContent = `씬 ${i + 1} · ${pure.formatSceneRoleLabel(sc.role)}`;
      const sub = document.createElement("span");
      const ready = sc.raw_video_path || sc.video_path ? "MP4" : "대기";
      sub.textContent = `${sc.duration_sec || 5}s · ${ready}`;
      meta.append(title, sub);
      item.appendChild(meta);

      if (scenes.length > 1) {
        const order = document.createElement("div");
        order.className = "shorts-pro-scene-order";
        const up = document.createElement("button");
        up.type = "button";
        up.textContent = "↑";
        up.title = "위로 이동";
        up.disabled = i === 0;
        up.onclick = (e) => {
          e.stopPropagation();
          if (i === 0) return;
          const tmp = scenes[i - 1];
          scenes[i - 1] = scenes[i];
          scenes[i] = tmp;
          scenes.forEach((s, idx) => { s.index = idx; });
          sState.edSceneIdx = i - 1;
          scheduleProjectAutoSave();
          syncEditorUi();
        };
        const dn = document.createElement("button");
        dn.type = "button";
        dn.textContent = "↓";
        dn.title = "아래로 이동";
        dn.disabled = i === scenes.length - 1;
        dn.onclick = (e) => {
          e.stopPropagation();
          if (i >= scenes.length - 1) return;
          const tmp = scenes[i + 1];
          scenes[i + 1] = scenes[i];
          scenes[i] = tmp;
          scenes.forEach((s, idx) => { s.index = idx; });
          sState.edSceneIdx = i + 1;
          scheduleProjectAutoSave();
          syncEditorUi();
        };
        order.append(up, dn);
        item.appendChild(order);
      }

      item.onclick = () => {
        sState.edSceneIdx = i;
        sState.edSelectedCueId = null;
        syncEditorUi();
      };
      els.proScenesList.appendChild(item);
    });
  }

  function startClipDrag(e, { mode, startSec, endSec, dur, onUpdate, onDone }) {
    e.stopPropagation();
    e.preventDefault();
    const lane = e.currentTarget.parentElement;
    if (!lane) return;
    const laneW = Math.max(1, lane.getBoundingClientRect().width);
    const originX = e.clientX;
    const initStart = startSec;
    const initEnd = endSec;
    const minLen = 0.2;

    const onMove = (ev) => {
      const dt = ((ev.clientX - originX) / laneW) * dur;
      let nextStart = initStart;
      let nextEnd = initEnd;
      if (mode === "move") {
        const len = Math.max(minLen, initEnd - initStart);
        nextStart = Math.max(0, Math.min(dur - len, initStart + dt));
        nextEnd = nextStart + len;
      } else if (mode === "left") {
        nextStart = Math.max(0, Math.min(initEnd - minLen, initStart + dt));
      } else if (mode === "right") {
        nextEnd = Math.max(initStart + minLen, Math.min(dur, initEnd + dt));
      }
      onUpdate(Number(nextStart.toFixed(2)), Number(nextEnd.toFixed(2)));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      if (onDone) onDone();
      scheduleProjectAutoSave();
      renderEditorOverlayFrame();
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  }

  function makeClipEl({ cls, label, leftPct, widthPct, selected, onClick, onMove, onLeft, onRight, dur, startSec, endSec }) {
    const el = document.createElement("div");
    el.className = `shorts-tl-clip ${cls}${selected ? " is-selected" : ""}`;
    el.style.left = `${leftPct.toFixed(2)}%`;
    el.style.width = `${Math.max(1.5, widthPct).toFixed(2)}%`;
    el.textContent = label;
    el.title = label;

    const hL = document.createElement("div");
    hL.className = "tl-handle-l";
    hL.addEventListener("pointerdown", (e) => {
      startClipDrag(e, { mode: "left", startSec, endSec, dur, onUpdate: onLeft });
    });
    const hR = document.createElement("div");
    hR.className = "tl-handle-r";
    hR.addEventListener("pointerdown", (e) => {
      startClipDrag(e, { mode: "right", startSec, endSec, dur, onUpdate: onRight });
    });
    el.append(hL, hR);

    el.addEventListener("pointerdown", (e) => {
      if (e.target === hL || e.target === hR) return;
      if (onClick) onClick();
      if (onMove) {
        startClipDrag(e, { mode: "move", startSec, endSec, dur, onUpdate: onMove });
      }
    });
    return el;
  }

  function renderProTimeline() {
    const proj = sState.activeProject;
    if (!proj || !els.tlCanvas) return;
    const cfg = ensureRemotionConfig();
    const sc = proj.scenes?.[sState.edSceneIdx] || proj.scenes?.[0];
    const dur = activeSceneDurationSec();

    els.tlCanvas.style.width = `${sState.edTlZoom}%`;

    // Ruler ticks
    if (els.tlRuler) {
      els.tlRuler.innerHTML = "";
      const step = dur > 12 ? 2 : 1;
      for (let t = 0; t <= dur + 0.01; t += step) {
        const tick = document.createElement("div");
        tick.className = "shorts-tl-tick";
        tick.style.left = `${Math.min(100, (t / dur) * 100).toFixed(2)}%`;
        tick.textContent = `${t}s`;
        els.tlRuler.appendChild(tick);
      }
    }

    // T1: Top Title Track
    if (els.tlTrackTitle) {
      els.tlTrackTitle.innerHTML = "";
      const hText = getActiveHookText(proj, cfg);
      if (cfg.show_hook_badge && hText) {
        const hStart = Math.max(0, Math.min(dur - 0.2, Number(cfg.hook_start_sec) || 0));
        const hEnd = Number(cfg.hook_end_sec) > hStart ? Math.min(dur, Number(cfg.hook_end_sec)) : dur;
        const clip = makeClipEl({
          cls: "shorts-tl-clip-title",
          label: `T1: ${hText}`,
          leftPct: (hStart / dur) * 100,
          widthPct: ((hEnd - hStart) / dur) * 100,
          selected: sState.edSelectedLayer === "title",
          dur,
          startSec: hStart,
          endSec: hEnd,
          onClick: () => {
            sState.edSelectedLayer = "title";
            sState.edSelectedCueId = null;
            if (els.tlSelInfo) els.tlSelInfo.textContent = "선택됨: T1 상단 제목";
            els.tlCueBar?.classList.add("hidden");
            els.tlDelCueBtn?.classList.add("hidden");
            renderEditorOverlayFrame();
            renderProTimeline();
          },
          onMove: (s, e) => {
            cfg.hook_start_sec = s;
            cfg.hook_end_sec = e >= dur - 0.05 ? 0 : e;
            if (els.edHookStart) els.edHookStart.value = String(s);
            if (els.edHookEnd) els.edHookEnd.value = String(cfg.hook_end_sec);
            renderProTimeline();
          },
          onLeft: (s) => {
            cfg.hook_start_sec = s;
            if (els.edHookStart) els.edHookStart.value = String(s);
            renderProTimeline();
          },
          onRight: (_s, e) => {
            cfg.hook_end_sec = e >= dur - 0.05 ? 0 : e;
            if (els.edHookEnd) els.edHookEnd.value = String(cfg.hook_end_sec);
            renderProTimeline();
          },
        });
        els.tlTrackTitle.appendChild(clip);
      }
    }

    // S1: Subtitle Track (multi-cue or single-block)
    const cues = Array.isArray(sc?.subtitle_cues) ? sc.subtitle_cues : [];
    if (els.tlSubBadge) els.tlSubBadge.textContent = String(Math.max(1, cues.length));
    if (els.tlTrackSub) {
      els.tlTrackSub.innerHTML = "";
      if (cues.length > 0) {
        cues.forEach((cue) => {
          const cs = Math.max(0, Math.min(dur - 0.2, Number(cue.start_sec) || 0));
          const ce = Number(cue.end_sec) > cs ? Math.min(dur, Number(cue.end_sec)) : dur;
          const isSel = sState.edSelectedLayer === "subtitle" && sState.edSelectedCueId === cue.id;
          const clip = makeClipEl({
            cls: "shorts-tl-clip-sub",
            label: cue.text || "(빈 자막)",
            leftPct: (cs / dur) * 100,
            widthPct: ((ce - cs) / dur) * 100,
            selected: isSel,
            dur,
            startSec: cs,
            endSec: ce,
            onClick: () => {
              sState.edSelectedLayer = "subtitle";
              sState.edSelectedCueId = cue.id;
              if (els.tlSelInfo) els.tlSelInfo.textContent = `선택됨: S1 자막 (${cs.toFixed(1)}–${ce.toFixed(1)}s)`;
              syncCueBar();
              renderEditorOverlayFrame();
              renderProTimeline();
            },
            onMove: (s, e) => {
              cue.start_sec = s;
              cue.end_sec = e;
              syncCueBar();
              renderProTimeline();
            },
            onLeft: (s) => {
              cue.start_sec = s;
              syncCueBar();
              renderProTimeline();
            },
            onRight: (_s, e) => {
              cue.end_sec = e;
              syncCueBar();
              renderProTimeline();
            },
          });
          els.tlTrackSub.appendChild(clip);
        });
      } else {
        const ss = Math.max(0, Math.min(dur - 0.2, Number(cfg.subtitle_start_sec) || 0));
        const se = Number(cfg.subtitle_end_sec) > ss ? Math.min(dur, Number(cfg.subtitle_end_sec)) : dur;
        const label = String(sc?.on_screen_text || "자막").replace(/\s+/g, " ").trim();
        const clip = makeClipEl({
          cls: "shorts-tl-clip-sub",
          label: `S1: ${label || "자막"}`,
          leftPct: (ss / dur) * 100,
          widthPct: ((se - ss) / dur) * 100,
          selected: sState.edSelectedLayer === "subtitle",
          dur,
          startSec: ss,
          endSec: se,
          onClick: () => {
            sState.edSelectedLayer = "subtitle";
            sState.edSelectedCueId = null;
            if (els.tlSelInfo) els.tlSelInfo.textContent = "선택됨: S1 단일 자막";
            syncCueBar();
            renderEditorOverlayFrame();
            renderProTimeline();
          },
          onMove: (s, e) => {
            cfg.subtitle_start_sec = s;
            cfg.subtitle_end_sec = e >= dur - 0.05 ? 0 : e;
            if (els.edSubStart) els.edSubStart.value = String(s);
            if (els.edSubEnd) els.edSubEnd.value = String(cfg.subtitle_end_sec);
            renderProTimeline();
          },
          onLeft: (s) => {
            cfg.subtitle_start_sec = s;
            if (els.edSubStart) els.edSubStart.value = String(s);
            renderProTimeline();
          },
          onRight: (_s, e) => {
            cfg.subtitle_end_sec = e >= dur - 0.05 ? 0 : e;
            if (els.edSubEnd) els.edSubEnd.value = String(cfg.subtitle_end_sec);
            renderProTimeline();
          },
        });
        els.tlTrackSub.appendChild(clip);
      }
    }

    // V1: Video Trim Track
    const tStart = Math.max(0, Math.min(dur - 0.3, Number(sc?.trim_start_sec) || 0));
    const tEnd = Number(sc?.trim_end_sec) > tStart + 0.3 ? Math.min(dur, Number(sc.trim_end_sec)) : dur;
    if (els.tlTrackVideo) {
      els.tlTrackVideo.innerHTML = "";
      if (tStart > 0.05) {
        const gL = document.createElement("div");
        gL.className = "shorts-tl-trim-ghost";
        gL.style.left = "0%";
        gL.style.width = `${(tStart / dur) * 100}%`;
        els.tlTrackVideo.appendChild(gL);
      }
      if (tEnd < dur - 0.05) {
        const gR = document.createElement("div");
        gR.className = "shorts-tl-trim-ghost";
        gR.style.left = `${(tEnd / dur) * 100}%`;
        gR.style.width = `${((dur - tEnd) / dur) * 100}%`;
        els.tlTrackVideo.appendChild(gR);
      }
      const vClip = makeClipEl({
        cls: "shorts-tl-clip-video",
        label: `씬 ${sState.edSceneIdx + 1} (${(tEnd - tStart).toFixed(1)}s)`,
        leftPct: (tStart / dur) * 100,
        widthPct: ((tEnd - tStart) / dur) * 100,
        selected: sState.edSelectedLayer === "video",
        dur,
        startSec: tStart,
        endSec: tEnd,
        onClick: () => {
          sState.edSelectedLayer = "video";
          sState.edSelectedCueId = null;
          if (els.tlSelInfo) els.tlSelInfo.textContent = `선택됨: V1 비디오 (${tStart.toFixed(1)}–${tEnd.toFixed(1)}s)`;
          syncCueBar();
          renderProTimeline();
        },
        onLeft: (s) => {
          if (!sc) return;
          sc.trim_start_sec = s;
          if (els.edTrimStart) els.edTrimStart.value = String(s);
          renderProTimeline();
        },
        onRight: (_s, e) => {
          if (!sc) return;
          sc.trim_end_sec = e >= dur - 0.05 ? 0 : e;
          if (els.edTrimEnd) els.edTrimEnd.value = String(sc.trim_end_sec);
          renderProTimeline();
        },
      });
      els.tlTrackVideo.appendChild(vClip);
    }

    // A1: Audio Mirror Track
    if (els.tlTrackAudio) {
      els.tlTrackAudio.innerHTML = "";
      const aClip = document.createElement("div");
      aClip.className = `shorts-tl-clip shorts-tl-clip-audio${cfg.audio_muted ? " is-muted" : ""}`;
      aClip.style.left = `${(tStart / dur) * 100}%`;
      aClip.style.width = `${Math.max(1.5, ((tEnd - tStart) / dur) * 100)}%`;
      aClip.textContent = cfg.audio_muted ? "음소거됨" : `오디오 ${Math.round(cfg.audio_volume * 100)}%`;
      els.tlTrackAudio.appendChild(aClip);
    }

    syncCueBar();
    if (els.tlPlayhead && dur > 0) {
      const cur = Number(els.edVideo?.currentTime) || 0;
      els.tlPlayhead.style.left = `${Math.max(0, Math.min(100, (cur / dur) * 100)).toFixed(3)}%`;
    }
  }

  function syncCueBar() {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    const cues = Array.isArray(sc?.subtitle_cues) ? sc.subtitle_cues : [];
    const active = cues.find((c) => c.id === sState.edSelectedCueId);
    const show = Boolean(active);
    els.tlCueBar?.classList.toggle("hidden", !show);
    els.tlDelCueBtn?.classList.toggle("hidden", !show);
    if (active) {
      if (els.tlCueText) els.tlCueText.value = active.text || "";
      if (els.tlCueStart) els.tlCueStart.value = String(active.start_sec ?? 0);
      if (els.tlCueEnd) els.tlCueEnd.value = String(active.end_sec ?? 0);
    }
  }

  async function runRenderRemotion(sceneIndex) {
    if (sState.busy || !sState.activeProject) return;
    setBusy(true, "리모션(Remotion) 렌더러를 시작하는 중...", 8);
    try {
      const updated = await invoke("render_shorts_remotion", {
        project: sState.activeProject,
        sceneIndex,
      });
      upsertLocalProject(updated);
      sState.edPreviewMode = "rendered";
      if (els.edVideo) els.edVideo.dataset.loadedPath = "";
      renderActiveProject();
      syncEditorUi();
      showToast("리모션 MP4 렌더링이 완료되었습니다!");
    } catch (err) {
      presentParsedError(err, "리모션 렌더링 실패");
    } finally {
      setBusy(false);
    }
  }

  function syncSelectedBusinessSummary() {
    if (!els.bizSummary) return;
    const bizId = els.businessSelect?.value || "";
    const biz = (getBusinesses?.() || []).find((b) => b.id === bizId) || null;
    if (!biz) {
      els.bizSummary.classList.add("hidden");
      return;
    }
    const imgCnt = Array.isArray(biz.images) ? biz.images.length : 0;
    const cat = biz.category ? ` (${biz.category})` : "";
    const descHint = biz.description?.trim() ? "소개 반영됨" : "소개 미입력";
    if (els.bizSummaryText) {
      els.bizSummaryText.textContent = `연동 업체: ${biz.name}${cat} · ${descHint} · 등록 사진 ${imgCnt}장`;
    }
    els.useBizRefBtn?.classList.toggle("hidden", imgCnt === 0);
    els.bizSummary.classList.remove("hidden");
  }

  function syncBusinessSelector() {
    if (!els.businessSelect) return;
    const prev = els.businessSelect.value;
    const list = getBusinesses?.() || [];
    els.businessSelect.innerHTML = `<option value="">업체 미선택 (일반 주제)</option>`;
    for (const biz of list) {
      const opt = document.createElement("option");
      opt.value = biz.id;
      opt.textContent = biz.category ? `${biz.name} (${biz.category})` : biz.name;
      els.businessSelect.appendChild(opt);
    }
    if (prev && list.some((b) => b.id === prev)) {
      els.businessSelect.value = prev;
    }
    syncSelectedBusinessSummary();
  }

  function setBusy(busy, stageText = "", pct = 0) {
    sState.busy = busy;
    if (els.planBtn) els.planBtn.disabled = busy;
    if (els.quickGenBtn) els.quickGenBtn.disabled = busy;
    if (els.sequelBtn) els.sequelBtn.disabled = busy;
    if (els.syncSequelBtn) els.syncSequelBtn.disabled = busy;
    if (els.addSceneBtn) els.addSceneBtn.disabled = busy;
    if (els.genAllFramesBtn) els.genAllFramesBtn.disabled = busy;
    if (els.genAllBiblesBtn) els.genAllBiblesBtn.disabled = busy;
    if (els.genAllBtn) els.genAllBtn.disabled = busy;
    if (els.stitchAllBtn) els.stitchAllBtn.disabled = busy;
    if (els.edRenderSceneBtn) els.edRenderSceneBtn.disabled = busy;
    if (els.edRenderAllBtn) els.edRenderAllBtn.disabled = busy;
    els.cancelBtn?.classList.toggle("hidden", !busy);
    els.progressWrap?.classList.toggle("hidden", !busy);
    els.statusStrip?.classList.toggle("is-empty", !busy);
    if (els.progressFill) els.progressFill.style.width = `${Math.min(100, Math.max(0, pct))}%`;
    if (els.progressStage) els.progressStage.textContent = stageText;
    if (els.statusText) els.statusText.textContent = busy ? stageText : "";
  }

  function renderSidebar() {
    if (!els.projectsList) return;
    const query = els.searchInput?.value || "";
    const filtered = pure.filterShortsProjects(sState.projects, query, getBusinessName);
    if (els.projectsCount) els.projectsCount.textContent = String(sState.projects.length);
    els.projectsList.innerHTML = "";

    if (!filtered.length) {
      renderSidebarEmptyState?.(
        els.projectsList,
        sState.projects.length
          ? "검색어와 일치하는 영상 프로젝트가 없습니다."
          : "아직 생성한 영상이 없습니다.\n주제를 입력해 숏폼·장편 스토리보드 영상을 만들어 보세요."
      );
      return;
    }

    for (const proj of filtered) {
      const doneCnt = pure.countCompletedScenes(proj);
      const totalCnt = (proj.scenes || []).length;
      const totalDur = pure.computeTotalDurationSec(proj);
      const isLong = proj.video_format === "long" || totalCnt >= 5;
      const bizName = getBusinessName(proj.business_id);
      const tags = [
        {
          text: doneCnt > 0 ? `MP4 ${doneCnt}/${totalCnt}` : `기획 ${totalCnt}씬`,
          variant: doneCnt > 0 ? "ok" : "mode",
        },
      ];
      if (isLong) {
        tags.push({ text: "장편", variant: "biz" });
      }
      if (proj.series_id) {
        tags.push({ text: `${Math.max(1, Number(proj.part_number) || 1)}화`, variant: "mode" });
      }
      if (bizName) {
        tags.push({ text: bizName, variant: "biz", title: `업체: ${bizName}` });
      }
      if (proj.confirmed) {
        tags.push({ text: "발행 승인", variant: "ok" });
      }
      const meta = `${pure.formatShortsModelShort(proj.model)} · ${proj.aspect_ratio || "9:16"} · ${pure.formatDurationSummary(totalDur)}`;

      const sequelExtraBtn = document.createElement("button");
      sequelExtraBtn.type = "button";
      sequelExtraBtn.className = "shorts-sidebar-sequel-btn";
      sequelExtraBtn.textContent = "+후속";
      sequelExtraBtn.title = "캐릭터 외모·음성을 계승해 다음 화 후속편 생성";
      sequelExtraBtn.onclick = (e) => {
        e.stopPropagation();
        if (!sState.busy) void createSequelFromProject(proj.id);
      };

      if (typeof createSidebarTaskItem === "function") {
        els.projectsList.appendChild(
          createSidebarTaskItem({
            title: proj.title || "제목 없는 영상",
            active: sState.activeProject?.id === proj.id,
            dataset: { shortsId: proj.id },
            tags,
            meta,
            extraActions: [sequelExtraBtn],
            bottomRight: proj.updated_at ? formatShortTimestamp?.(proj.updated_at) || "" : "",
            onSelect: () => selectProject(proj.id),
            deleteConfig: {
              isConfirming: sState.confirmDeleteId === proj.id,
              disabled: sState.busy,
              title: "영상 프로젝트 삭제",
              ariaLabel: `${proj.title || "영상"} 삭제`,
              onRequestConfirm: () => {
                sState.confirmDeleteId = proj.id;
                clearTimeout(sState.confirmDeleteTimer);
                sState.confirmDeleteTimer = setTimeout(() => {
                  sState.confirmDeleteId = null;
                  renderSidebar();
                }, 3000);
                renderSidebar();
              },
              onConfirmDelete: async () => {
                clearTimeout(sState.confirmDeleteTimer);
                sState.confirmDeleteId = null;
                try {
                  const next = await invoke("delete_shorts_project", { id: proj.id });
                  sState.projects = Array.isArray(next) ? next : [];
                  if (sState.activeProject?.id === proj.id) {
                    sState.activeProject = sState.projects[0] || null;
                  }
                  renderSidebar();
                  renderActiveProject();
                  showToast("영상 프로젝트를 삭제했습니다.");
                } catch (err) {
                  presentParsedError(err, "영상 프로젝트 삭제 실패");
                }
              },
            },
          })
        );
      }
    }
  }

  function scheduleProjectAutoSave() {
    if (!sState.activeProject) return;
    clearTimeout(sState.saveTimer);
    sState.saveTimer = setTimeout(async () => {
      if (!sState.activeProject) return;
      try {
        const saved = await invoke("upsert_shorts_project", { project: sState.activeProject });
        upsertLocalProject(saved);
      } catch (_) {}
    }, 600);
  }

  function upsertLocalProject(saved) {
    if (!saved?.id) return;
    const idx = sState.projects.findIndex((p) => p.id === saved.id);
    if (idx >= 0) {
      sState.projects[idx] = saved;
    } else {
      sState.projects.unshift(saved);
    }
    sState.projects.sort((a, b) => (b.updated_at || 0) - (a.updated_at || 0));
    sState.activeProject = saved;
    renderSidebar();
  }

  function selectProject(id) {
    const found = sState.projects.find((p) => p.id === id);
    if (!found) return;
    sState.activeProject = JSON.parse(JSON.stringify(found));
    if (els.topicInput) els.topicInput.value = found.topic || "";
    if (els.aspectSelect && found.aspect_ratio) els.aspectSelect.value = found.aspect_ratio;
    const scLen = Array.isArray(found.scenes) ? found.scenes.length : 1;
    sState.videoFormat = found.video_format === "long" || scLen >= 5 ? "long" : "short";
    if (els.scenesSelect && scLen >= 1) {
      const valStr = String(scLen);
      if (!Array.from(els.scenesSelect.options).some((o) => o.value === valStr)) {
        const opt = document.createElement("option");
        opt.value = valStr;
        opt.textContent = `${scLen}씬 (${sState.videoFormat === "long" ? "장편 스토리보드" : "커스텀"})`;
        els.scenesSelect.appendChild(opt);
      }
      els.scenesSelect.value = valStr;
    }
    if (els.audioChk) els.audioChk.checked = found.with_audio !== false;
    if (els.businessSelect) els.businessSelect.value = found.business_id || "";
    syncSelectedBusinessSummary();
    if (els.modelSelect && found.model) {
      const normModel = pure.normalizeShortsModelId(found.model);
      const hasPreset = Array.from(els.modelSelect.options).some((o) => o.value === normModel);
      if (hasPreset) {
        els.modelSelect.value = normModel;
      } else {
        els.modelSelect.value = pure.CUSTOM_MODEL_VALUE;
        if (els.customModelInput) els.customModelInput.value = normModel;
      }
    }
    syncModelUi(found.duration_sec ? Number(found.duration_sec) : null, found.resolution || null);
    sState.activeStep = scLen > 0 ? "storyboard" : "setup";
    renderSidebar();
    renderSequelBanner();
    renderActiveProject();
  }

  function renderSequelBanner() {
    if (!els.sequelBanner) return;
    const proj = sState.activeProject;
    const summary = pure.summarizeSequelContinuity(proj);
    els.sequelBanner.classList.toggle("hidden", !summary.isSequel);
    if (!summary.isSequel) return;

    if (els.sequelBannerTitle) {
      const seriesName = proj.series_title ? `${proj.series_title} · ` : "";
      els.sequelBannerTitle.textContent = `후속편 이어쓰기 모드 (${seriesName}${summary.partNumber}화)`;
    }
    if (els.sequelBannerDesc) {
      const missingAudioHint =
        summary.voiceCount > summary.voicesWithAudio
          ? " · 이전 화 영상(음성) 생성 후 '갱신'을 누르면 목소리까지 복제됩니다"
          : "";
      els.sequelBannerDesc.textContent = `계승 캐릭터 바이블 ${summary.charBibleCount}명 · 배경 바이블 ${summary.bgBibleCount}장 · 앵커 ${summary.anchorCount}컷 · 음성 ${summary.voicesWithAudio}/${summary.voiceCount}명${missingAudioHint}`;
    }
    if (els.sequelThumbs) {
      els.sequelThumbs.innerHTML = "";
      [...(proj.character_bibles || []), ...(proj.background_bibles || [])]
        .filter((b) => b && b.path)
        .forEach((b) => {
          const img = document.createElement("img");
          img.className = "shorts-sequel-thumb";
          img.alt = b.name || "비주얼 바이블";
          img.title = b.name || "비주얼 바이블";
          els.sequelThumbs.appendChild(img);
          void invoke("read_image_thumbnail", { path: b.path })
            .then((u) => {
              if (u) img.src = u;
            })
            .catch(() => {});
        });
      (proj.visual_anchors || []).forEach((a) => {
        const img = document.createElement("img");
        img.className = "shorts-sequel-thumb";
        img.alt = a.label || "기준 캐릭터 앵커";
        img.title = a.label || "기준 캐릭터 앵커";
        els.sequelThumbs.appendChild(img);
        if (a.path) {
          void invoke("read_image_thumbnail", { path: a.path })
            .then((u) => {
              if (u) img.src = u;
            })
            .catch(() => {});
        }
      });
      if ((proj.voice_refs || []).length) {
        const vWrap = document.createElement("div");
        vWrap.className = "shorts-sequel-voices";
        (proj.voice_refs || []).forEach((vr) => {
          const hasAud = Boolean(String(vr.audio_path || "").trim());
          const pill = document.createElement("span");
          pill.className = `pill ${hasAud ? "pill-ok" : "pill-neutral"}`;
          pill.textContent = `${hasAud ? "🎙" : "📝"} ${vr.speaker}`;
          pill.title = vr.description || (hasAud ? "음성 레퍼런스 계승됨" : "보이스 텍스트 묘사 계승");
          vWrap.appendChild(pill);
        });
        els.sequelThumbs.appendChild(vWrap);
      }
    }
  }

  async function createSequelFromProject(sourceProjectId) {
    if (sState.busy || !sourceProjectId) return;
    setBusy(true, "이전 화 캐릭터 외모·의상·음성 레퍼런스를 계승해 후속편을 준비하는 중...", 30);
    try {
      const sequel = await invoke("prepare_shorts_sequel", { sourceProjectId });
      const list = await invoke("load_shorts_projects");
      sState.projects = Array.isArray(list) ? list : sState.projects;
      upsertLocalProject(sequel);
      if (els.topicInput) els.topicInput.value = "";
      if (els.instructionsInput) els.instructionsInput.value = "";
      if (els.aspectSelect && sequel.aspect_ratio) els.aspectSelect.value = sequel.aspect_ratio;
      if (els.businessSelect) els.businessSelect.value = sequel.business_id || "";
      if (els.audioChk) els.audioChk.checked = sequel.with_audio !== false;
      sState.videoFormat = sequel.video_format === "long" ? "long" : "short";
      syncSelectedBusinessSummary();
      syncModelUi(sequel.duration_sec ? Number(sequel.duration_sec) : null);
      setShortsStep("setup");
      renderSequelBanner();
      renderActiveProject();
      els.topicInput?.focus();
      const s = pure.summarizeSequelContinuity(sequel);
      showToast(`${s.partNumber}화 후속편 준비 완료! (외모 ${s.anchorCount}컷 · 음성 ${s.voicesWithAudio}/${s.voiceCount}명 계승)`);
    } catch (err) {
      presentParsedError(err, "후속편 생성 준비 실패");
    } finally {
      setBusy(false);
    }
  }

  async function hydrateVideoElement(videoEl, videoPath) {
    if (!videoEl || !videoPath) return;
    if (sState.videoUrlCache.has(videoPath)) {
      videoEl.src = sState.videoUrlCache.get(videoPath);
      return;
    }
    try {
      const dataUrl = await invoke("read_video_data_url", { path: videoPath });
      sState.videoUrlCache.set(videoPath, dataUrl);
      videoEl.src = dataUrl;
    } catch (err) {
      const note = videoEl.parentElement?.querySelector(".shorts-video-err");
      if (note) {
        note.textContent = String(err);
        note.classList.remove("hidden");
      }
    }
  }

  function renderVisualBibles(proj) {
    const renderList = (container, listKey, kind, emptyMsg) => {
      if (!container) return;
      container.innerHTML = "";
      const items = Array.isArray(proj[listKey]) ? proj[listKey] : [];
      if (!items.length) {
        const em = document.createElement("p");
        em.className = "shorts-bible-empty";
        em.textContent = emptyMsg;
        container.appendChild(em);
        return;
      }
      items.forEach((item, idx) => {
        const card = document.createElement("div");
        card.className = "shorts-bible-card";
        const hasPath = Boolean(String(item.path || "").trim());
        const hasSourceRef = kind === "character" && Boolean(String(item.source_ref_path || "").trim());
        const charOptsHtml = kind === "character"
          ? `<label class="shorts-bible-opt" title="뒤통수·특수 헤어/모자 디테일이 중요할 때만 전신 턴어라운드에 머리를 포함합니다.">
               <input type="checkbox" class="shorts-bible-keep-head" />
               <span>전신에 머리 포함 <small>(뒤통수·특수 헤어 강조 시)</small></span>
             </label>
             <div class="shorts-bible-ref-row">
               <button type="button" class="btn btn-ghost btn-sm shorts-bible-ref-btn" title="얼굴·의상 참고 사진을 첨부한 뒤 '✦ 생성'을 누르면 중립 회색 4패널 캐릭터 시트로 변환됩니다.">참고사진</button>
               ${hasSourceRef ? `<span class="shorts-bible-ref-chip"><span class="shorts-bible-ref-name"></span><button type="button" class="shorts-bible-ref-clear" aria-label="참고 사진 제거">×</button></span>` : ""}
             </div>`
          : "";
        card.innerHTML = `
          <div class="shorts-bible-thumb-box">
            <img class="shorts-bible-thumb hidden" alt="바이블 시트 미리보기" />
            <span class="shorts-bible-placeholder">${hasPath ? "불러오는 중..." : "미생성"}</span>
          </div>
          <input type="text" class="shorts-bible-name" placeholder="${kind === "character" ? "인물 이름 (예: 민수)" : "배경 이름 (예: 폐교_본관)"}" />
          <textarea rows="2" class="shorts-bible-prompt" placeholder="${kind === "character" ? "얼굴(이목구비·피부·점)·헤어(앞/뒤)·성격 표정(치아 디테일 시 입 살짝 벌림)·의상(앞/옆/뒤·신발) 영문 묘사" : "빈 공간·건축·조명·색감 영문 묘사"}"></textarea>
          ${charOptsHtml}
          <div class="row-actions">
            <button type="button" class="btn btn-secondary btn-sm shorts-bible-upload-btn">업로드</button>
            <button type="button" class="btn btn-secondary btn-sm shorts-bible-gen-btn">✦ ${hasPath ? "재생성" : "생성"}</button>
            <button type="button" class="btn btn-danger-soft btn-sm shorts-bible-del-btn">삭제</button>
          </div>
        `;
        const nameEl = card.querySelector(".shorts-bible-name");
        const promptEl = card.querySelector(".shorts-bible-prompt");
        const imgEl = card.querySelector(".shorts-bible-thumb");
        const phEl = card.querySelector(".shorts-bible-placeholder");
        const keepHeadEl = card.querySelector(".shorts-bible-keep-head");
        const refNameEl = card.querySelector(".shorts-bible-ref-name");
        if (nameEl) nameEl.value = item.name || "";
        if (promptEl) promptEl.value = item.prompt || "";
        if (keepHeadEl) {
          keepHeadEl.checked = Boolean(item.keep_head_in_turnaround);
          keepHeadEl.addEventListener("change", () => {
            item.keep_head_in_turnaround = Boolean(keepHeadEl.checked);
            scheduleProjectAutoSave();
          });
        }
        if (refNameEl && hasSourceRef) {
          const baseName = String(item.source_ref_path || "").split(/[/\\]/).pop() || "참고사진";
          refNameEl.textContent = baseName;
          refNameEl.title = String(item.source_ref_path || "");
        }
        card.querySelector(".shorts-bible-ref-btn")?.addEventListener("click", async () => {
          try {
            const paths = await invoke("pick_images");
            if (Array.isArray(paths) && paths.length) {
              item.source_ref_path = paths[0];
              scheduleProjectAutoSave();
              renderActiveProject();
            }
          } catch (err) {
            presentParsedError(err, "참고 사진 선택 실패");
          }
        });
        card.querySelector(".shorts-bible-ref-clear")?.addEventListener("click", () => {
          item.source_ref_path = null;
          scheduleProjectAutoSave();
          renderActiveProject();
        });
        if (hasPath) {
          void invoke("read_image_thumbnail", { path: item.path })
            .then((u) => {
              if (u && imgEl) {
                imgEl.src = u;
                imgEl.classList.remove("hidden");
                phEl?.classList.add("hidden");
              }
            })
            .catch(() => {
              if (phEl) phEl.textContent = "이미지 없음";
            });
        }
        nameEl?.addEventListener("input", () => {
          item.name = nameEl.value;
          scheduleProjectAutoSave();
        });
        promptEl?.addEventListener("input", () => {
          item.prompt = promptEl.value;
          scheduleProjectAutoSave();
        });
        card.querySelector(".shorts-bible-upload-btn")?.addEventListener("click", async () => {
          try {
            const paths = await invoke("pick_images");
            if (Array.isArray(paths) && paths.length) {
              item.path = paths[0];
              scheduleProjectAutoSave();
              renderActiveProject();
            }
          } catch (err) {
            presentParsedError(err, "바이블 이미지 업로드 실패");
          }
        });
        card.querySelector(".shorts-bible-gen-btn")?.addEventListener("click", async () => {
          if (sState.busy) return;
          const prov = els.imgProviderSelect?.value || proj.image_provider || "kie";
          const mdl = els.imgModelSelect?.value || proj.image_model || null;
          setBusy(true, `${kind === "character" ? "캐릭터" : "배경"} 바이블 시트 생성 중 (${prov})...`, 28);
          try {
            const updated = await invoke("generate_shorts_visual_bibles", {
              project: sState.activeProject,
              targetKind: kind,
              targetIndex: idx,
              imageProvider: prov,
              imageModel: mdl,
            });
            upsertLocalProject(updated);
            renderActiveProject();
            showToast(`${item.name || "바이블"} 시트가 생성되었습니다!`);
          } catch (err) {
            presentParsedError(err, "바이블 시트 생성 실패");
          } finally {
            setBusy(false);
          }
        });
        card.querySelector(".shorts-bible-del-btn")?.addEventListener("click", () => {
          proj[listKey].splice(idx, 1);
          scheduleProjectAutoSave();
          renderActiveProject();
        });
        container.appendChild(card);
      });
    };
    renderList(
      els.charBiblesList,
      "character_bibles",
      "character",
      "등록된 캐릭터 시트가 없습니다. '+ 인물 추가' 또는 AI 기획을 실행하세요."
    );
    renderList(
      els.bgBiblesList,
      "background_bibles",
      "background",
      "등록된 배경 시트가 없습니다. '+ 배경 추가' 또는 AI 기획을 실행하세요."
    );
  }

  function renderActiveProject() {
    const proj = sState.activeProject;
    if (!proj) {
      syncStepNav();
      return;
    }

    const doneCnt = pure.countCompletedScenes(proj);
    const frameCnt = pure.countFirstFrames(proj);
    const totalCnt = (proj.scenes || []).length;
    const totalDur = pure.computeTotalDurationSec(proj);
    const isLong = proj.video_format === "long" || totalCnt >= 5;
    const bizName = getBusinessName(proj.business_id);
    renderSequelBanner();
    if (els.projectHeading) els.projectHeading.textContent = proj.title || "영상 스토리보드";
    if (els.projectMeta) {
      const bizPart = bizName ? `업체: ${bizName} · ` : "";
      const fmtLabel = isLong ? "장편" : "숏폼";
      const seqSum = pure.summarizeSequelContinuity(proj);
      const seqPart = seqSum.isSequel
        ? `${seqSum.partNumber}화 · 계승 외모 ${seqSum.anchorCount}컷 · 음성 ${seqSum.voicesWithAudio}/${seqSum.voiceCount} · `
        : "";
      els.projectMeta.textContent = `${fmtLabel} · ${seqPart}${bizPart}총 ${totalCnt}씬 (${pure.formatDurationSummary(totalDur)}) · 영상 완료: ${doneCnt}/${totalCnt} · ${proj.aspect_ratio} · ${pure.formatResolutionTag(proj.resolution)} · ${pure.formatShortsModelShort(proj.model)}`;
    }
    if (els.titleInput) els.titleInput.value = proj.title || "";
    if (els.hookInput) els.hookInput.value = proj.hook_line || "";
    if (els.captionInput) els.captionInput.value = proj.caption || "";
    if (els.hashtagsInput) els.hashtagsInput.value = (proj.hashtags || []).join(", ");
    if (els.exportBtn) els.exportBtn.disabled = doneCnt === 0;
    if (els.stitchAllBtn) els.stitchAllBtn.disabled = sState.busy || doneCnt === 0;
    if (els.finalRenderBar) {
      const hasFinal = Boolean(String(proj.rendered_video_path || "").trim());
      els.finalRenderBar.classList.toggle("hidden", !hasFinal);
      if (hasFinal) {
        if (els.finalRenderMeta) {
          els.finalRenderMeta.textContent = `전체 ${totalCnt}씬 · 약 ${pure.formatDurationSummary(totalDur)} · ${proj.aspect_ratio}`;
        }
        if (els.finalVideoEl && els.finalVideoEl.dataset.loadedPath !== proj.rendered_video_path) {
          els.finalVideoEl.dataset.loadedPath = proj.rendered_video_path;
          void hydrateVideoElement(els.finalVideoEl, proj.rendered_video_path);
        }
      }
    }
    renderVideoPublishUi();
    renderVisualBibles(proj);
    syncStepNav();

    if (!els.scenesList) return;
    els.scenesList.innerHTML = "";

    const durationChoices = pure.getModelDurationOptions(proj.model);
    const frameAspectClass =
      proj.aspect_ratio === "16:9"
        ? "is-landscape"
        : proj.aspect_ratio === "1:1"
          ? "is-square"
          : "";

    const roleOptions = [
      ["hook", "후킹"],
      ["intro", "도입"],
      ["setup", "배경"],
      ["body", "전개"],
      ["detail", "핵심"],
      ["climax", "클라이맥스"],
      ["ending", "마무리"],
      ["cta", "CTA"],
    ];

    (proj.scenes || []).forEach((sc, idx) => {
      const card = document.createElement("div");
      card.className = "shorts-scene-card";
      const hasFrame = Boolean(String(sc.ref_image_path || "").trim());
      const hasSheet = Boolean(String(sc.storyboard_sheet_path || "").trim());
      const sceneDur = Number(sc.duration_sec) || Number(proj.duration_sec) || 5;
      const gridInfo = pure.getStoryboardGridInfo(
        Array.isArray(sc.storyboard_beats) ? sc.storyboard_beats.length : 0,
        sceneDur
      );
      const transVal = sc.transition_from_prev === "continuous" ? "continuous" : "cut";
      const framePill = hasFrame
        ? `<span class="pill pill-ok">${transVal === "continuous" ? "직전 끝 프레임 연결됨" : "시작 이미지 첨부됨"}</span>`
        : transVal === "continuous"
          ? `<span class="pill pill-neutral">직전 영상 끝 프레임 자동 연결</span>`
          : `<span class="pill pill-neutral">시작 프레임 없음</span>`;
      const sheetPill = hasSheet ? `<span class="pill pill-ok">콘티 완료 (${gridInfo.count}컷)</span>` : "";
      const statusPill =
        sc.video_path
          ? `<span class="pill pill-ok">MP4 생성 완료</span>`
          : sc.status === "error"
            ? `<span class="pill pill-err">오류</span>`
            : `<span class="pill pill-neutral">대기 중</span>`;
      const mergedDurOpts = Array.from(new Set([...durationChoices, sceneDur])).sort((a, b) => a - b);
      const roleVal = String(sc.role || (idx === 0 ? "hook" : "body")).toLowerCase();
      const hasCustomRole = !roleOptions.some(([v]) => v === roleVal);

      card.innerHTML = `
        <div class="shorts-scene-head">
          <div class="row-actions">
            <strong>씬 ${idx + 1}</strong>
            <select class="shorts-sc-role" aria-label="씬 역할">
              ${roleOptions.map(([v, lbl]) => `<option value="${v}" ${v === roleVal ? "selected" : ""}>${lbl}</option>`).join("")}
              ${hasCustomRole ? `<option value="${roleVal}" selected>${pure.formatSceneRoleLabel(roleVal)}</option>` : ""}
            </select>
            <select class="shorts-sc-duration" aria-label="씬 길이">
              ${mergedDurOpts.map((d) => `<option value="${d}" ${d === sceneDur ? "selected" : ""}>${d}초</option>`).join("")}
            </select>
            ${idx > 0 || pure.summarizeSequelContinuity(proj).isSequel ? `
            <select class="shorts-sc-transition" aria-label="전환 방식">
              <option value="cut" ${transVal === "cut" ? "selected" : ""}>화면 전환 · 바이블로 새 컷</option>
              <option value="continuous" ${transVal === "continuous" ? "selected" : ""}>직전 씬 이어짐 · 이전 끝 프레임</option>
            </select>` : ""}
            ${framePill}
            ${sheetPill}
            ${statusPill}
          </div>
          <div class="row-actions">
            <button type="button" class="btn btn-ghost btn-sm shorts-scene-up-btn" title="위로 이동" aria-label="씬 위로 이동" ${idx === 0 ? "disabled" : ""}>↑</button>
            <button type="button" class="btn btn-ghost btn-sm shorts-scene-down-btn" title="아래로 이동" aria-label="씬 아래로 이동" ${idx === totalCnt - 1 ? "disabled" : ""}>↓</button>
            <button type="button" class="btn btn-danger-soft btn-sm shorts-scene-del-btn" title="씬 삭제" aria-label="씬 삭제" ${totalCnt <= 1 ? "disabled" : ""}>삭제</button>
            <button type="button" class="btn btn-secondary btn-sm shorts-scene-ref-btn">📁 업로드</button>
            ${hasFrame ? `<button type="button" class="btn btn-ghost btn-sm shorts-scene-ref-clear-btn" title="시작 프레임 제거">× 프레임 제거</button>` : ""}
            <button type="button" class="btn btn-primary btn-sm shorts-scene-gen-btn">▶ 이 씬 생성</button>
          </div>
        </div>
        <div class="shorts-scene-body">
          <div class="shorts-scene-frame-col">
            <div class="shorts-first-frame-box ${frameAspectClass}">
              <img class="shorts-first-frame-img hidden" alt="시작 프레임 미리보기" />
              <div class="shorts-first-frame-empty">${transVal === "continuous" ? "직전 영상 끝 프레임 자동 연결" : "시작 프레임 없음\n(바이블·콘티로 생성)"}</div>
            </div>
            <p class="shorts-image-guidance hint ${sc.image_guidance ? "" : "hidden"}"></p>
            <div class="shorts-storyboard-sheet-box">
              <img class="shorts-storyboard-sheet-img hidden" alt="스토리보드 연출 콘티 미리보기" />
              <div class="shorts-storyboard-sheet-empty">${gridInfo.label} 연출 콘티
영상 생성 시 자동 생성</div>
            </div>
            <div class="shorts-sheet-actions">
              <button type="button" class="btn btn-secondary btn-sm shorts-scene-sheet-gen-btn" style="flex:1;">✦ 콘티 ${hasSheet ? "재생성" : "생성"} (${gridInfo.cols}×${gridInfo.rows})</button>
              <button type="button" class="btn btn-ghost btn-sm shorts-scene-sheet-ref-btn" title="연출 콘티 이미지 직접 업로드" aria-label="연출 콘티 이미지 업로드">📁</button>
            </div>
            <div class="shorts-scene-audio-wrap ${sc.audio_path ? "" : "hidden"}">
              <span class="hint">🎙 Seed Audio 1.5 음성</span>
              <audio class="shorts-scene-audio-el" controls preload="metadata"></audio>
            </div>
          </div>
          <div class="shorts-scene-fields">
            <div class="shorts-scene-meta-row">
              <div class="field">
                <label>화면 자막</label>
                <textarea rows="2" class="shorts-sc-text" placeholder="영상에 함께 나오도록 유도할 짧은 한글 자막 (비워두면 자막 없음)"></textarea>
              </div>
              <div class="field">
                <div class="label-row">
                  <label>대사 / 내레이션</label>
                  <select class="shorts-sc-audio-mode" aria-label="오디오 모드">
                    <option value="auto">자동 판단</option>
                    <option value="narration">내레이션 (성우)</option>
                    <option value="dialogue">대사 · 대화 (인물)</option>
                    <option value="sfx_only">음성 없음 (효과음·배경음)</option>
                    <option value="silent">무음</option>
                  </select>
                </div>
                <textarea rows="2" class="shorts-sc-narr" placeholder="내레이션 또는 '화자: 대사' 줄바꿈 입력 (비워두면 효과음·배경음 전용)"></textarea>
              </div>
            </div>
            <div class="field">
              <label>음성·사운드 연출 (영문 권장 · 비워두면 영상 분위기 자동 반영)</label>
              <textarea rows="2" class="shorts-sc-audio-prompt" placeholder="Voice: ... / Speakers: A=... | B=... / Soundscape: ...; Background: ..."></textarea>
            </div>
            <div class="shorts-scene-ref-meta">
              <div class="field">
                <label>등장 캐릭터 (쉼표 구분)</label>
                <input type="text" class="shorts-sc-characters" placeholder="예: 민수, 지영" />
              </div>
              <div class="field">
                <label>배경 시트 (쉼표 구분)</label>
                <input type="text" class="shorts-sc-backgrounds" placeholder="예: 폐교_본관" />
              </div>
            </div>
            <div class="field">
              <label>캐릭터 상태 변화·소품·표정 (영문 권장 · 바이블 재사용 + 텍스트 제어)</label>
              <textarea rows="2" class="shorts-sc-char-state" placeholder="Wet jacket, dirt on sleeves, holding flashlight off, tense expression..."></textarea>
            </div>
            <div class="field">
              <label class="shorts-sc-beats-label">연출 콘티 비트 (${gridInfo.label} · 구도·동작 중심 · 컷 수 제한 없음)</label>
              <textarea rows="3" class="shorts-sc-beats" placeholder="시간순으로 한 줄에 한 컷씩 입력 (구도·자세·동작 중심, 바이블 미주입 흑백 콘티 · 최대 24컷 · 2×2 / 4×2 / 4×3 / 4×4 자동 배치)"></textarea>
            </div>
            <div class="field">
              <label>영상 모션 프롬프트 (영문 권장)</label>
              <textarea rows="3" class="shorts-sc-prompt" placeholder="Cinematic video motion prompt..."></textarea>
            </div>
            <div class="shorts-scene-ref-note hint ${sc.ref_image_path ? "" : "hidden"}"></div>
            <div class="shorts-scene-err-note hint ${sc.error_message ? "" : "hidden"}"></div>
          </div>
          <div class="shorts-scene-player ${sc.video_path ? "" : "hidden"}">
            <video class="shorts-video-el" controls playsinline preload="metadata"></video>
            <p class="shorts-video-err hint hidden"></p>
            <button type="button" class="btn btn-ghost btn-sm shorts-open-file-folder">폴더 열기</button>
          </div>
        </div>
      `;

      const roleEl = card.querySelector(".shorts-sc-role");
      const durEl = card.querySelector(".shorts-sc-duration");
      const transEl = card.querySelector(".shorts-sc-transition");
      const charsEl = card.querySelector(".shorts-sc-characters");
      const bgsEl = card.querySelector(".shorts-sc-backgrounds");
      const charStateEl = card.querySelector(".shorts-sc-char-state");
      const textEl = card.querySelector(".shorts-sc-text");
      const audioModeEl = card.querySelector(".shorts-sc-audio-mode");
      const narrEl = card.querySelector(".shorts-sc-narr");
      const audioPromptEl = card.querySelector(".shorts-sc-audio-prompt");
      const beatsEl = card.querySelector(".shorts-sc-beats");
      const promptEl = card.querySelector(".shorts-sc-prompt");
      const refNote = card.querySelector(".shorts-scene-ref-note");
      const errNote = card.querySelector(".shorts-scene-err-note");
      const guidanceEl = card.querySelector(".shorts-image-guidance");
      const frameImg = card.querySelector(".shorts-first-frame-img");
      const frameEmpty = card.querySelector(".shorts-first-frame-empty");
      const sheetImg = card.querySelector(".shorts-storyboard-sheet-img");
      const sheetEmpty = card.querySelector(".shorts-storyboard-sheet-empty");

      textEl.value = sc.on_screen_text || "";
      if (charsEl) charsEl.value = Array.isArray(sc.characters) ? sc.characters.join(", ") : "";
      if (bgsEl) bgsEl.value = Array.isArray(sc.backgrounds) ? sc.backgrounds.join(", ") : "";
      if (charStateEl) charStateEl.value = sc.character_state || "";
      if (audioModeEl) audioModeEl.value = sc.audio_mode || "auto";
      narrEl.value = sc.narration || "";
      if (audioPromptEl) audioPromptEl.value = sc.audio_prompt || "";
      if (beatsEl) beatsEl.value = Array.isArray(sc.storyboard_beats) ? sc.storyboard_beats.join("\n") : "";
      const syncAudioModeUi = () => {
        const m = audioModeEl?.value || "auto";
        const noSpeech = m === "sfx_only" || m === "silent";
        narrEl.disabled = noSpeech;
        if (m === "dialogue") {
          narrEl.placeholder = "예:\n민수: 저기 소리 들렸어?\n지영: 잠깐, 문이 닫혔어.";
        } else if (m === "sfx_only") {
          narrEl.placeholder = "음성 없음 — 효과음·배경음만 생성합니다.";
        } else if (m === "silent") {
          narrEl.placeholder = "무음으로 생성합니다.";
        } else {
          narrEl.placeholder = "내레이션 또는 '화자: 대사' 줄바꿈 입력 (비워두면 효과음·배경음 전용)";
        }
      };
      syncAudioModeUi();
      promptEl.value = sc.visual_prompt || "";
      if (sc.image_guidance && guidanceEl) {
        guidanceEl.textContent = `필요한 이미지: ${sc.image_guidance}`;
      }
      if (sc.ref_image_path && refNote) {
        const fname = sc.ref_image_path.split(/[/\\]/).pop();
        refNote.textContent = `레퍼런스 이미지: ${fname}`;
        void invoke("read_image_thumbnail", { path: sc.ref_image_path })
          .then((u) => {
            if (u && frameImg) {
              frameImg.src = u;
              frameImg.classList.remove("hidden");
              frameEmpty?.classList.add("hidden");
            }
          })
          .catch(() => {});
      }
      if (sc.storyboard_sheet_path) {
        void invoke("read_image_thumbnail", { path: sc.storyboard_sheet_path })
          .then((u) => {
            if (u && sheetImg) {
              sheetImg.src = u;
              sheetImg.classList.remove("hidden");
              sheetEmpty?.classList.add("hidden");
            }
          })
          .catch(() => {});
      }
      if (sc.audio_path) {
        const audioEl = card.querySelector(".shorts-scene-audio-el");
        if (audioEl) {
          void invoke("read_video_data_url", { path: sc.audio_path })
            .then((u) => {
              if (u) audioEl.src = u;
            })
            .catch(() => {});
        }
      }
      if (sc.error_message && errNote) {
        errNote.textContent = sc.error_message;
      }

      roleEl?.addEventListener("change", () => {
        sc.role = roleEl.value || "body";
        scheduleProjectAutoSave();
      });
      transEl?.addEventListener("change", () => {
        sc.transition_from_prev = transEl.value === "continuous" ? "continuous" : "cut";
        if (sc.transition_from_prev === "cut" && String(sc.ref_image_path || "").endsWith("_prev_last.jpg")) {
          sc.ref_image_path = null;
        }
        scheduleProjectAutoSave();
        renderActiveProject();
      });
      charsEl?.addEventListener("input", () => {
        sc.characters = charsEl.value.split(",").map((s) => s.trim()).filter(Boolean);
        scheduleProjectAutoSave();
      });
      bgsEl?.addEventListener("input", () => {
        sc.backgrounds = bgsEl.value.split(",").map((s) => s.trim()).filter(Boolean);
        scheduleProjectAutoSave();
      });
      charStateEl?.addEventListener("input", () => {
        sc.character_state = charStateEl.value;
        scheduleProjectAutoSave();
      });
      durEl?.addEventListener("change", () => {
        sc.duration_sec = Math.min(60, Math.max(2, Number(durEl.value) || 5));
        scheduleProjectAutoSave();
        if (els.projectMeta) {
          const totalDurNow = pure.computeTotalDurationSec(proj);
          const bizPart = bizName ? `업체: ${bizName} · ` : "";
          const fmtLabel = proj.video_format === "long" || totalCnt >= 5 ? "장편" : "숏폼";
          els.projectMeta.textContent = `${fmtLabel} · ${bizPart}총 ${totalCnt}씬 (${pure.formatDurationSummary(totalDurNow)}) · 영상 완료: ${doneCnt}/${totalCnt} · ${proj.aspect_ratio} · ${pure.formatResolutionTag(proj.resolution)} · ${pure.formatShortsModelShort(proj.model)}`;
        }
      });
      textEl.addEventListener("input", () => {
        sc.on_screen_text = textEl.value;
        scheduleProjectAutoSave();
      });
      audioModeEl?.addEventListener("change", () => {
        sc.audio_mode = audioModeEl.value || "auto";
        syncAudioModeUi();
        scheduleProjectAutoSave();
      });
      narrEl.addEventListener("input", () => {
        sc.narration = narrEl.value;
        scheduleProjectAutoSave();
      });
      audioPromptEl?.addEventListener("input", () => {
        sc.audio_prompt = audioPromptEl.value;
        scheduleProjectAutoSave();
      });
      beatsEl?.addEventListener("input", () => {
        sc.storyboard_beats = pure.parseStoryboardBeatsInput(beatsEl.value);
        const gi = pure.getStoryboardGridInfo(sc.storyboard_beats.length, sc.duration_sec || proj.duration_sec || 8);
        const beatsLbl = card.querySelector(".shorts-sc-beats-label");
        if (beatsLbl) beatsLbl.textContent = `연출 콘티 비트 (${gi.label} · 구도·동작 중심 · 컷 수 제한 없음)`;
        const sheetGenBtn = card.querySelector(".shorts-scene-sheet-gen-btn");
        if (sheetGenBtn) {
          const curHas = Boolean(String(sc.storyboard_sheet_path || "").trim());
          sheetGenBtn.textContent = `✦ 콘티 ${curHas ? "재생성" : "생성"} (${gi.cols}×${gi.rows})`;
        }
        scheduleProjectAutoSave();
      });
      promptEl.addEventListener("input", () => {
        sc.visual_prompt = promptEl.value;
        scheduleProjectAutoSave();
      });

      card.querySelector(".shorts-scene-up-btn")?.addEventListener("click", () => {
        if (idx <= 0) return;
        const arr = proj.scenes;
        [arr[idx - 1], arr[idx]] = [arr[idx], arr[idx - 1]];
        arr.forEach((s, i) => { s.index = i; });
        scheduleProjectAutoSave();
        renderActiveProject();
      });
      card.querySelector(".shorts-scene-down-btn")?.addEventListener("click", () => {
        if (idx >= proj.scenes.length - 1) return;
        const arr = proj.scenes;
        [arr[idx], arr[idx + 1]] = [arr[idx + 1], arr[idx]];
        arr.forEach((s, i) => { s.index = i; });
        scheduleProjectAutoSave();
        renderActiveProject();
      });
      card.querySelector(".shorts-scene-del-btn")?.addEventListener("click", () => {
        if (proj.scenes.length <= 1) return;
        proj.scenes.splice(idx, 1);
        proj.scenes.forEach((s, i) => { s.index = i; });
        proj.video_format = proj.scenes.length >= 5 ? "long" : proj.video_format === "long" ? "long" : "short";
        scheduleProjectAutoSave();
        renderActiveProject();
        showToast(`씬 ${idx + 1}을 삭제했습니다.`);
      });

      card.querySelector(".shorts-scene-ref-btn")?.addEventListener("click", async () => {
        try {
          const paths = await invoke("pick_images");
          if (Array.isArray(paths) && paths.length) {
            sc.ref_image_path = paths[0];
            scheduleProjectAutoSave();
            renderActiveProject();
          }
        } catch (err) {
          presentParsedError(err, "시작 이미지 선택 실패");
        }
      });

      card.querySelector(".shorts-scene-ref-clear-btn")?.addEventListener("click", () => {
        sc.ref_image_path = null;
        scheduleProjectAutoSave();
        renderActiveProject();
      });

      card.querySelector(".shorts-scene-sheet-ref-btn")?.addEventListener("click", async () => {
        try {
          const paths = await invoke("pick_images");
          if (Array.isArray(paths) && paths.length) {
            sc.storyboard_sheet_path = paths[0];
            scheduleProjectAutoSave();
            renderActiveProject();
          }
        } catch (err) {
          presentParsedError(err, "8컷 지시 이미지 선택 실패");
        }
      });

      card.querySelector(".shorts-scene-sheet-gen-btn")?.addEventListener("click", async () => {
        if (sState.busy) return;
        const prov = els.imgProviderSelect?.value || proj.image_provider || "kie";
        const mdl = els.imgModelSelect?.value || proj.image_model || null;
        setBusy(true, `씬 ${idx + 1} 8컷(4×2) 스토리보드 지시 이미지 생성 중 (${prov})...`, 28);
        try {
          const updated = await invoke("generate_shorts_storyboard_sheet", {
            project: sState.activeProject,
            sceneIndex: idx,
            imageProvider: prov,
            imageModel: mdl,
          });
          upsertLocalProject(updated);
          renderActiveProject();
          showToast(`씬 ${idx + 1} 8컷(4×2) 스토리보드 지시 이미지가 생성되었습니다!`);
        } catch (err) {
          presentParsedError(err, "8컷 지시 이미지 생성 실패");
        } finally {
          setBusy(false);
        }
      });

      card.querySelector(".shorts-scene-gen-btn")?.addEventListener("click", () => {
        void runGenerateVideos([idx]);
      });

      if (sc.video_path) {
        const videoEl = card.querySelector(".shorts-video-el");
        void hydrateVideoElement(videoEl, sc.video_path);
        card.querySelector(".shorts-open-file-folder")?.addEventListener("click", () => {
          const dir = sc.video_path.replace(/[/\\][^/\\]+$/, "");
          if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
        });
      }

      els.scenesList.appendChild(card);
    });
  }

  function currentModelId() {
    return pure.resolveEffectiveShortsModel(
      els.modelSelect?.value,
      els.customModelInput?.value
    );
  }

  async function runPlanShorts() {
    if (sState.busy) return;
    const topic = String(els.topicInput?.value || "").trim();
    if (!topic) {
      showToast("영상 주제를 입력해 주세요.");
      els.topicInput?.focus();
      return;
    }

    const fmt = currentVideoFormat();
    setBusy(
      true,
      fmt === "long"
        ? "AI가 장편 스토리보드와 비주얼 바이블을 기획하고 있습니다..."
        : "AI가 영상 스토리보드와 비주얼 바이블을 기획하고 있습니다...",
      28
    );
    try {
      const bizId = els.businessSelect?.value || null;
      const biz = (getBusinesses?.() || []).find((b) => b.id === bizId) || null;
      const req = {
        topic,
        instructions: String(els.instructionsInput?.value || "").trim() || null,
        video_format: fmt,
        aspect_ratio: els.aspectSelect?.value || (fmt === "long" ? "16:9" : "9:16"),
        model: currentModelId(),
        resolution: els.resolutionSelect?.value || pure.DEFAULT_VIDEO_RESOLUTION,
        duration_sec: Number(els.durationSelect?.value) || 8,
        scene_count: Number(els.scenesSelect?.value) || 1,
        with_audio: Boolean(els.audioChk?.checked),
        business_id: bizId,
        business_context: biz
          ? {
              name: biz.name,
              category: biz.category || "",
              description: biz.description || "",
              ref_images: (biz.images || []).map((img, i) => ({
                index: i,
                label: img.label || `업체 사진 ${i + 1}`,
              })),
              image_ref_mode: "auto",
            }
          : null,
        quality_directives:
          typeof window.QualityPure?.buildDirectivePromptLines === "function"
            ? window.QualityPure.buildDirectivePromptLines(
                bridge.getQualityDirectives?.() || [],
                bizId,
                "sns"
              )
            : [],
        ref_image_path: sState.refImagePath || null,
        image_provider: els.imgProviderSelect?.value || "kie",
        image_model: els.imgModelSelect?.value || null,
        generate_first_frames: false,
        text_model: getTextModel?.() || null,
      };
      const curProj = sState.activeProject;
      if (
        curProj &&
        (!Array.isArray(curProj.scenes) || curProj.scenes.length === 0) &&
        (curProj.parent_project_id || Number(curProj.part_number || 1) > 1)
      ) {
        req.project_id = curProj.id;
        req.series_id = curProj.series_id || null;
        req.series_title = curProj.series_title || null;
        req.part_number = Number(curProj.part_number) || 2;
        req.total_parts = Number(curProj.total_parts) || req.part_number;
        req.parent_project_id = curProj.parent_project_id || null;
        req.sequel_recap = curProj.sequel_recap || null;
        req.inherited_style_direction = curProj.style_direction || null;
        req.visual_anchors = Array.isArray(curProj.visual_anchors) ? curProj.visual_anchors : [];
        req.character_bibles = Array.isArray(curProj.character_bibles) ? curProj.character_bibles : [];
        req.background_bibles = Array.isArray(curProj.background_bibles) ? curProj.background_bibles : [];
        req.voice_refs = Array.isArray(curProj.voice_refs) ? curProj.voice_refs : [];
      }
      const planned = await invoke("plan_shorts_project", { req });
      upsertLocalProject(planned);
      setShortsStep("storyboard");
      renderActiveProject();
      showToast("스토리보드 기획이 완료되었습니다! 비주얼 바이블과 연출 콘티를 확인하고 영상을 생성하세요.");
      if (!hasKieKey()) {
        syncKieKeyGate();
      }
    } catch (err) {
      presentParsedError(err, "영상 기획 실패");
    } finally {
      setBusy(false);
    }
  }

  async function runGenerateVideos(sceneIndices = null) {
    if (sState.busy) return;
    if (!hasKieKey()) {
      promptKieApiKey("영상 생성은 Kie.ai 전용입니다. 먼저 Kie.ai API 키를 입력해 주세요.");
      return;
    }
    if (!sState.activeProject) return;

    sState.activeProject.model = currentModelId();
    sState.activeProject.resolution =
      els.resolutionSelect?.value || sState.activeProject.resolution || pure.DEFAULT_VIDEO_RESOLUTION;
    sState.activeProject.aspect_ratio = els.aspectSelect?.value || "9:16";
    sState.activeProject.duration_sec = Number(els.durationSelect?.value) || 8;
    sState.activeProject.with_audio = Boolean(els.audioChk?.checked);

    setBusy(true, `Kie.ai(${sState.activeProject.model}) 영상 생성 요청 중...`, 20);
    try {
      const updated = await invoke("generate_shorts_videos", {
        project: sState.activeProject,
        sceneIndices: sceneIndices,
      });
      upsertLocalProject(updated);
      renderActiveProject();
      showToast("영상 MP4 생성이 완료되었습니다!");
    } catch (err) {
      presentParsedError(err, "영상 생성 실패");
    } finally {
      setBusy(false);
    }
  }

  async function runQuickGenerate() {
    if (sState.busy) return;
    if (!hasKieKey()) {
      promptKieApiKey("영상 생성은 Kie.ai 전용입니다. 먼저 Kie.ai API 키를 입력해 주세요.");
      return;
    }
    const prompt = String(els.topicInput?.value || "").trim();
    if (!prompt) {
      showToast("영상 프롬프트 또는 주제를 입력해 주세요.");
      els.topicInput?.focus();
      return;
    }
    const proj = pure.buildQuickShortsProject({
      prompt,
      model: currentModelId(),
      resolution: els.resolutionSelect?.value || pure.DEFAULT_VIDEO_RESOLUTION,
      aspectRatio: els.aspectSelect?.value || "9:16",
      durationSec: Number(els.durationSelect?.value) || 8,
      withAudio: Boolean(els.audioChk?.checked),
      businessId: els.businessSelect?.value || null,
      refImagePath: sState.refImagePath || null,
    });
    sState.activeProject = proj;
    setShortsStep("storyboard");
    renderActiveProject();
    await runGenerateVideos([0]);
  }

  async function loadProjects() {
    try {
      const list = await invoke("load_shorts_projects");
      sState.projects = Array.isArray(list) ? list : [];
      if (!sState.activeProject && sState.projects.length) {
        sState.activeProject = JSON.parse(JSON.stringify(sState.projects[0]));
      }
      renderSidebar();
      renderActiveProject();
    } catch (_) {}
  }

  async function loadShortsImageModels(provider, preferredModel = null) {
    const sel = els.imgModelSelect;
    if (!sel) return;
    sel.innerHTML = '<option value="">불러오는 중...</option>';
    try {
      const models = await invoke("list_image_models", { provider: provider || "kie" });
      sel.innerHTML = "";
      for (const m of Array.isArray(models) ? models : []) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.price_display ? `${m.name} (${m.price_display})` : m.name;
        sel.appendChild(opt);
      }
      if (preferredModel && [...sel.options].some((o) => o.value === preferredModel)) {
        sel.value = preferredModel;
      }
    } catch (_) {
      sel.innerHTML = '<option value="">기본 모델</option>';
    }
  }

  async function initIfNeeded() {
    if (sState.initialized) return;
    sState.initialized = true;
    try {
      const models = await invoke("list_shorts_video_models");
      sState.models = Array.isArray(models) ? models : [];
    } catch (_) {
      sState.models = [];
    }
    renderModelsSelect();
    await loadShortsImageModels(els.imgProviderSelect?.value || "kie");
    syncBusinessSelector();
    syncKieKeyGate();
    await loadProjects();
  }

  // Event bindings
  els.imgProviderSelect?.addEventListener("change", () => {
    void loadShortsImageModels(els.imgProviderSelect.value);
  });
  els.stepTabSetup?.addEventListener("click", () => setShortsStep("setup"));
  els.stepTabStoryboard?.addEventListener("click", () => setShortsStep("storyboard"));
  els.stepTabEditor?.addEventListener("click", () => setShortsStep("editor"));
  els.stepTabPublish?.addEventListener("click", () => setShortsStep("publish"));
  els.goEditorBtn?.addEventListener("click", () => setShortsStep("editor"));
  els.goPublishBtn?.addEventListener("click", () => setShortsStep("publish"));

  // Remotion Editor bindings
  document.querySelectorAll(".shorts-ed-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      switchSimpleEdTab(tab.dataset.edTab || "style");
    });
  });

  // Simple / Pro mode toggle
  els.edModeSimpleBtn?.addEventListener("click", () => setEditorMode("simple"));
  els.edModeProBtn?.addEventListener("click", () => setEditorMode("pro"));
  els.edWideBtn?.addEventListener("click", () => {
    sState.edWide = !sState.edWide;
    setEditorMode(sState.edMode, { skipSave: true });
  });
  els.edResetBtn?.addEventListener("click", () => {
    if (!sState.activeProject) return;
    sState.activeProject.remotion_config = pure.mergeRemotionConfig(null);
    const sc = sState.activeProject.scenes?.[sState.edSceneIdx];
    if (sc) {
      sc.trim_start_sec = 0;
      sc.trim_end_sec = 0;
      sc.subtitle_cues = [];
    }
    sState.edSelectedCueId = null;
    scheduleProjectAutoSave();
    syncEditorUi();
    showToast("편집 설정을 기본값으로 초기화했습니다.");
  });

  // Collapsible Pro Inspector sections
  document.querySelectorAll(".shorts-ed-pane-title").forEach((hdr) => {
    hdr.addEventListener("click", () => {
      hdr.closest(".shorts-ed-pane")?.classList.toggle("is-collapsed");
    });
  });

  // Pro Bin tabs & Effects Library chips
  document.querySelectorAll(".shorts-pro-bin-tab").forEach((tab) => {
    tab.addEventListener("click", () => {
      const target = tab.dataset.binTab || "scenes";
      sState.edBinTab = target;
      document.querySelectorAll(".shorts-pro-bin-tab").forEach((t) => {
        const active = t.dataset.binTab === target;
        t.classList.toggle("active", active);
        t.setAttribute("aria-selected", String(active));
      });
      els.proBinScenes?.classList.toggle("hidden", target !== "scenes");
      els.proBinEffects?.classList.toggle("hidden", target !== "effects");
    });
  });

  document.querySelectorAll(".shorts-fx-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      const t = chip.dataset.fxType;
      const v = chip.dataset.fxVal;
      if (!t || !v || !sState.activeProject) return;
      if (t === "preset") {
        updateEditorCfg({ preset: v });
      } else if (t === "hook_style") {
        updateEditorCfg({ hook_style: v, show_hook_badge: true });
      } else if (t === "in_effect") {
        updateEditorCfg({ in_effect: v });
      } else if (t === "color_look") {
        const looks = {
          normal: { color_brightness: 1, color_contrast: 1, color_saturate: 1 },
          cinema: { color_brightness: 0.96, color_contrast: 1.18, color_saturate: 0.88 },
          vivid: { color_brightness: 1.04, color_contrast: 1.14, color_saturate: 1.35 },
          bright: { color_brightness: 1.14, color_contrast: 1.06, color_saturate: 1.08 },
          mono: { color_brightness: 1.02, color_contrast: 1.24, color_saturate: 0 },
        };
        if (looks[v]) updateEditorCfg(looks[v]);
      }
      syncEditorUi();
    });
  });

  // Monitor zoom select
  els.edZoomSelect?.addEventListener("change", () => {
    if (els.edCanvas) els.edCanvas.dataset.zoom = els.edZoomSelect.value || "fit";
  });

  // Direct canvas drag & click on Top Title and Subtitle
  function bindOverlayVerticalDrag(el, { layerName, getPct, setPct, focusEl }) {
    if (!el) return;
    el.addEventListener("pointerdown", (e) => {
      if (sState.edPreviewMode === "rendered") return;
      e.stopPropagation();
      sState.edSelectedLayer = layerName;
      if (sState.edMode === "simple") {
        switchSimpleEdTab(layerName === "title" ? "title" : "layout");
      }
      const canvasRect = els.edCanvas?.getBoundingClientRect();
      if (!canvasRect || canvasRect.height <= 0) return;
      const startY = e.clientY;
      const initPct = getPct();
      const onMove = (ev) => {
        const dp = ((ev.clientY - startY) / canvasRect.height) * 100;
        setPct(Math.round(initPct + dp));
      };
      const onUp = () => {
        window.removeEventListener("pointermove", onMove);
        window.removeEventListener("pointerup", onUp);
        if (sState.edMode === "pro") renderProTimeline();
      };
      window.addEventListener("pointermove", onMove);
      window.addEventListener("pointerup", onUp);
      renderEditorOverlayFrame();
    });
    el.addEventListener("dblclick", (e) => {
      e.stopPropagation();
      if (sState.edMode === "simple") {
        switchSimpleEdTab(layerName === "title" ? "title" : "subtitle");
      }
      focusEl?.focus();
    });
  }
  bindOverlayVerticalDrag(els.edHookBadge, {
    layerName: "title",
    getPct: () => ensureRemotionConfig().hook_offset_y,
    setPct: (val) => {
      const clamped = Math.min(45, Math.max(3, val));
      if (els.edHookY) els.edHookY.value = String(clamped);
      if (els.edHookYVal) els.edHookYVal.textContent = String(clamped);
      updateEditorCfg({ hook_offset_y: clamped });
    },
    focusEl: els.edHookText,
  });
  bindOverlayVerticalDrag(els.edSubtitleBox, {
    layerName: "subtitle",
    getPct: () => ensureRemotionConfig().offset_y,
    setPct: (val) => {
      const clamped = Math.min(86, Math.max(12, val));
      if (els.edOffsetY) els.edOffsetY.value = String(clamped);
      if (els.edOffsetYVal) els.edOffsetYVal.textContent = String(clamped);
      updateEditorCfg({ position: "custom", offset_y: clamped });
    },
    focusEl: els.edSubText,
  });

  function updateEditorCfg(patch) {
    if (!sState.activeProject) return;
    const cfg = ensureRemotionConfig();
    Object.assign(cfg, patch);
    scheduleProjectAutoSave();
    renderEditorOverlayFrame();
  }

  document.querySelectorAll(".shorts-ed-preset-card").forEach((card) => {
    card.addEventListener("click", () => {
      const preset = card.dataset.preset || "modern_pill";
      document.querySelectorAll(".shorts-ed-preset-card").forEach((c) => {
        c.classList.toggle("active", c.dataset.preset === preset);
      });
      updateEditorCfg({ preset });
    });
  });
  els.edFontSize?.addEventListener("input", () => {
    const v = Number(els.edFontSize.value) || 54;
    if (els.edFontSizeVal) els.edFontSizeVal.textContent = String(v);
    updateEditorCfg({ font_size: v });
  });
  els.edBgOpacity?.addEventListener("input", () => {
    const pct = Number(els.edBgOpacity.value) || 0;
    if (els.edBgOpacityVal) els.edBgOpacityVal.textContent = String(pct);
    updateEditorCfg({ bg_opacity: pct / 100 });
  });
  els.edTextColor?.addEventListener("input", () => updateEditorCfg({ text_color: els.edTextColor.value }));
  els.edAccentColor?.addEventListener("input", () => updateEditorCfg({ accent_color: els.edAccentColor.value }));
  els.edShadowChk?.addEventListener("change", () => updateEditorCfg({ show_shadow: els.edShadowChk.checked }));
  els.edGradientChk?.addEventListener("change", () => updateEditorCfg({ show_bottom_gradient: els.edGradientChk.checked }));
  els.edProgressChk?.addEventListener("change", () => updateEditorCfg({ show_progress_bar: els.edProgressChk.checked }));
  els.edInEffect?.addEventListener("change", () => updateEditorCfg({ in_effect: els.edInEffect.value }));
  els.edOutEffect?.addEventListener("change", () => updateEditorCfg({ out_effect: els.edOutEffect.value }));
  els.edVidFadeInChk?.addEventListener("change", () => updateEditorCfg({ video_fade_in: els.edVidFadeInChk.checked }));
  els.edVidFadeOutChk?.addEventListener("change", () => updateEditorCfg({ video_fade_out: els.edVidFadeOutChk.checked }));
  els.edVidZoomChk?.addEventListener("change", () => updateEditorCfg({ video_zoom: els.edVidZoomChk.checked }));
  els.edLineMode?.addEventListener("change", () => updateEditorCfg({ line_mode: els.edLineMode.value }));
  els.edSubStart?.addEventListener("input", () => updateEditorCfg({ subtitle_start_sec: Number(els.edSubStart.value) || 0 }));
  els.edSubEnd?.addEventListener("input", () => updateEditorCfg({ subtitle_end_sec: Number(els.edSubEnd.value) || 0 }));
  els.edHookChk?.addEventListener("change", () => {
    updateEditorCfg({ show_hook_badge: els.edHookChk.checked });
    if (sState.edMode === "pro") renderProTimeline();
  });
  els.edHookAllChk?.addEventListener("change", () => updateEditorCfg({ hook_all_scenes: els.edHookAllChk.checked }));
  els.edHookText?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hook_line = els.edHookText.value;
    if (els.hookInput) els.hookInput.value = els.edHookText.value;
    updateEditorCfg({ hook_text: els.edHookText.value });
    if (sState.edMode === "pro") renderProTimeline();
  });
  els.edHookClearBtn?.addEventListener("click", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hook_line = "";
    if (els.hookInput) els.hookInput.value = "";
    if (els.edHookText) els.edHookText.value = "";
    updateEditorCfg({ hook_text: "" });
    if (sState.edMode === "pro") renderProTimeline();
  });
  els.edHookStyle?.addEventListener("change", () => updateEditorCfg({ hook_style: els.edHookStyle.value }));
  els.edHookSize?.addEventListener("input", () => {
    const v = Number(els.edHookSize.value) || 36;
    if (els.edHookSizeVal) els.edHookSizeVal.textContent = String(v);
    updateEditorCfg({ hook_font_size: v });
  });
  els.edHookY?.addEventListener("input", () => {
    const v = Number(els.edHookY.value) || 8;
    if (els.edHookYVal) els.edHookYVal.textContent = String(v);
    updateEditorCfg({ hook_offset_y: v });
  });
  els.edHookTextColor?.addEventListener("input", () => updateEditorCfg({ hook_text_color: els.edHookTextColor.value }));
  els.edHookBgColor?.addEventListener("input", () => updateEditorCfg({ hook_bg_color: els.edHookBgColor.value }));
  els.edHookStart?.addEventListener("input", () => {
    updateEditorCfg({ hook_start_sec: Number(els.edHookStart.value) || 0 });
    if (sState.edMode === "pro") renderProTimeline();
  });
  els.edHookEnd?.addEventListener("input", () => {
    updateEditorCfg({ hook_end_sec: Number(els.edHookEnd.value) || 0 });
    if (sState.edMode === "pro") renderProTimeline();
  });
  els.edVidScale?.addEventListener("input", () => {
    const pct = Number(els.edVidScale.value) || 100;
    if (els.edVidScaleVal) els.edVidScaleVal.textContent = String(pct);
    updateEditorCfg({ video_scale: pct / 100 });
  });
  els.edVidPosX?.addEventListener("input", () => {
    const v = Number(els.edVidPosX.value) || 0;
    if (els.edVidPosXVal) els.edVidPosXVal.textContent = String(v);
    updateEditorCfg({ video_pos_x: v });
  });
  els.edVidPosY?.addEventListener("input", () => {
    const v = Number(els.edVidPosY.value) || 0;
    if (els.edVidPosYVal) els.edVidPosYVal.textContent = String(v);
    updateEditorCfg({ video_pos_y: v });
  });
  els.edColorBright?.addEventListener("input", () => updateEditorCfg({ color_brightness: (Number(els.edColorBright.value) || 100) / 100 }));
  els.edColorContrast?.addEventListener("input", () => updateEditorCfg({ color_contrast: (Number(els.edColorContrast.value) || 100) / 100 }));
  els.edColorSat?.addEventListener("input", () => updateEditorCfg({ color_saturate: (Number(els.edColorSat.value) || 100) / 100 }));
  els.edAudioVol?.addEventListener("input", () => {
    const pct = Number(els.edAudioVol.value) || 0;
    if (els.edAudioVolVal) els.edAudioVolVal.textContent = String(pct);
    updateEditorCfg({ audio_volume: pct / 100 });
    if (sState.edMode === "pro") renderProTimeline();
  });
  const toggleMute = (val) => {
    const muted = typeof val === "boolean" ? val : !ensureRemotionConfig().audio_muted;
    if (els.edAudioMute) els.edAudioMute.checked = muted;
    if (els.edMuteQuickBtn) els.edMuteQuickBtn.textContent = muted ? "🔇" : "🔊";
    if (els.tlMuteAudio) els.tlMuteAudio.textContent = muted ? "🔇" : "🔊";
    updateEditorCfg({ audio_muted: muted });
    if (sState.edMode === "pro") renderProTimeline();
  };
  els.edAudioMute?.addEventListener("change", () => toggleMute(els.edAudioMute.checked));
  els.edMuteQuickBtn?.addEventListener("click", () => toggleMute());
  els.tlMuteAudio?.addEventListener("click", () => toggleMute());
  els.tlEyeTitle?.addEventListener("click", () => {
    const next = !ensureRemotionConfig().show_hook_badge;
    if (els.edHookChk) els.edHookChk.checked = next;
    els.tlEyeTitle.style.opacity = next ? "1" : "0.4";
    updateEditorCfg({ show_hook_badge: next });
    renderProTimeline();
  });
  els.edTrimStart?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    sc.trim_start_sec = Math.max(0, Number(els.edTrimStart.value) || 0);
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.edTrimEnd?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    sc.trim_end_sec = Math.max(0, Number(els.edTrimEnd.value) || 0);
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });

  // Pro Transport frame-stepping buttons
  els.edStartBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    els.edVideo.currentTime = 0;
    renderEditorOverlayFrame();
  });
  els.edEndBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    els.edVideo.currentTime = activeSceneDurationSec();
    renderEditorOverlayFrame();
  });
  els.edPrevFrameBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    els.edVideo.currentTime = Math.max(0, (els.edVideo.currentTime || 0) - 1 / 30);
    renderEditorOverlayFrame();
  });
  els.edNextFrameBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    els.edVideo.currentTime = Math.min(activeSceneDurationSec(), (els.edVideo.currentTime || 0) + 1 / 30);
    renderEditorOverlayFrame();
  });

  // Pro Timeline Toolbar & Inline Cue Bar bindings
  const setTrimAtPlayhead = (which) => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc || !els.edVideo) return;
    const t = Number((els.edVideo.currentTime || 0).toFixed(2));
    if (which === "in") {
      sc.trim_start_sec = t;
      if (els.edTrimStart) els.edTrimStart.value = String(t);
    } else {
      sc.trim_end_sec = t;
      if (els.edTrimEnd) els.edTrimEnd.value = String(t);
    }
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  };
  const resetActiveTrim = () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    sc.trim_start_sec = 0;
    sc.trim_end_sec = 0;
    if (els.edTrimStart) els.edTrimStart.value = "0";
    if (els.edTrimEnd) els.edTrimEnd.value = "0";
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  };
  const addCueAtPlayhead = () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    const dur = activeSceneDurationSec();
    const cues = ensureCueArrayForEdit(sc, dur);
    const start = Number(Math.max(0, Math.min(dur - 0.5, Number(els.edVideo?.currentTime) || 0)).toFixed(2));
    const end = Number(Math.min(dur, start + 2).toFixed(2));
    const newCue = { id: `cue_${Date.now()}`, start_sec: start, end_sec: end, text: "새 자막 구간" };
    cues.push(newCue);
    sState.edSelectedLayer = "subtitle";
    sState.edSelectedCueId = newCue.id;
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  };
  els.tlMarkInBtn?.addEventListener("click", () => setTrimAtPlayhead("in"));
  els.tlMarkOutBtn?.addEventListener("click", () => setTrimAtPlayhead("out"));
  els.tlResetTrimBtn?.addEventListener("click", resetActiveTrim);
  els.proBinResetTrim?.addEventListener("click", resetActiveTrim);
  els.tlAddCueBtn?.addEventListener("click", addCueAtPlayhead);
  els.proBinAddCue?.addEventListener("click", addCueAtPlayhead);
  els.tlSplitCuesBtn?.addEventListener("click", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    const dur = activeSceneDurationSec();
    const cfg = ensureRemotionConfig();
    const s0 = Math.max(0, Number(cfg.subtitle_start_sec) || 0);
    const e0 = Number(cfg.subtitle_end_sec) > s0 ? Math.min(dur, Number(cfg.subtitle_end_sec)) : dur;
    const split = pure.splitSubtitleToCues(sc.on_screen_text || "새 자막", s0, e0);
    if (!split.length) return;
    sc.subtitle_cues = split;
    sState.edSelectedLayer = "subtitle";
    sState.edSelectedCueId = split[0].id;
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlDelCueBtn?.addEventListener("click", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc || !Array.isArray(sc.subtitle_cues) || !sState.edSelectedCueId) return;
    sc.subtitle_cues = sc.subtitle_cues.filter((c) => c.id !== sState.edSelectedCueId);
    sState.edSelectedCueId = sc.subtitle_cues[0]?.id || null;
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlCueClearAllBtn?.addEventListener("click", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    sc.subtitle_cues = [];
    sState.edSelectedCueId = null;
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlCueText?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    const cue = sc?.subtitle_cues?.find((c) => c.id === sState.edSelectedCueId);
    if (!cue) return;
    cue.text = els.tlCueText.value;
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlCueStart?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    const cue = sc?.subtitle_cues?.find((c) => c.id === sState.edSelectedCueId);
    if (!cue) return;
    cue.start_sec = Math.max(0, Number(els.tlCueStart.value) || 0);
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlCueEnd?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    const cue = sc?.subtitle_cues?.find((c) => c.id === sState.edSelectedCueId);
    if (!cue) return;
    cue.end_sec = Math.max(cue.start_sec + 0.2, Number(els.tlCueEnd.value) || 0.5);
    scheduleProjectAutoSave();
    renderProTimeline();
    renderEditorOverlayFrame();
  });
  els.tlZoom?.addEventListener("input", () => {
    sState.edTlZoom = Number(els.tlZoom.value) || 100;
    if (els.tlCanvas) els.tlCanvas.style.width = `${sState.edTlZoom}%`;
  });
  els.tlRuler?.addEventListener("pointerdown", (e) => {
    if (!els.edVideo || !els.tlRuler) return;
    const seek = (clientX) => {
      const rect = els.tlRuler.getBoundingClientRect();
      const pct = Math.max(0, Math.min(1, (clientX - rect.left) / Math.max(1, rect.width)));
      els.edVideo.currentTime = pct * activeSceneDurationSec();
      renderEditorOverlayFrame();
    };
    seek(e.clientX);
    const onMove = (ev) => seek(ev.clientX);
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  });

  // Pro Mode Keyboard Shortcuts (Space, ArrowLeft/Right, J/K/L, I/O)
  window.addEventListener("keydown", (e) => {
    if (sState.activeStep !== "editor" || sState.edMode !== "pro" || !els.edVideo) return;
    const tag = (e.target?.tagName || "").toUpperCase();
    if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || e.target?.isContentEditable) return;
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const dur = activeSceneDurationSec();
    if (e.code === "Space") {
      e.preventDefault();
      if (els.edVideo.paused) void els.edVideo.play().catch(() => {});
      else els.edVideo.pause();
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      els.edVideo.currentTime = Math.max(0, (els.edVideo.currentTime || 0) - (e.shiftKey ? 1 : 1 / 30));
      renderEditorOverlayFrame();
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      els.edVideo.currentTime = Math.min(dur, (els.edVideo.currentTime || 0) + (e.shiftKey ? 1 : 1 / 30));
      renderEditorOverlayFrame();
    } else if (e.key.toLowerCase() === "j") {
      els.edVideo.currentTime = Math.max(0, (els.edVideo.currentTime || 0) - 1);
      renderEditorOverlayFrame();
    } else if (e.key.toLowerCase() === "k") {
      els.edVideo.pause();
    } else if (e.key.toLowerCase() === "l") {
      void els.edVideo.play().catch(() => {});
    } else if (e.key.toLowerCase() === "i") {
      setTrimAtPlayhead("in");
    } else if (e.key.toLowerCase() === "o") {
      setTrimAtPlayhead("out");
    }
  });
  els.edSubText?.addEventListener("input", () => {
    const sc = sState.activeProject?.scenes?.[sState.edSceneIdx];
    if (!sc) return;
    sc.on_screen_text = els.edSubText.value;
    scheduleProjectAutoSave();
    renderEditorOverlayFrame();
  });
  document.querySelectorAll(".shorts-ed-pos-btn").forEach((b) => {
    b.addEventListener("click", () => {
      const pos = b.dataset.pos || "lower";
      const y = Number(b.dataset.y) || 76;
      if (els.edOffsetY) els.edOffsetY.value = String(y);
      if (els.edOffsetYVal) els.edOffsetYVal.textContent = String(y);
      document.querySelectorAll(".shorts-ed-pos-btn").forEach((x) => x.classList.toggle("active", x === b));
      updateEditorCfg({ position: pos, offset_y: y });
    });
  });
  els.edOffsetY?.addEventListener("input", () => {
    const y = Number(els.edOffsetY.value) || 76;
    if (els.edOffsetYVal) els.edOffsetYVal.textContent = String(y);
    document.querySelectorAll(".shorts-ed-pos-btn").forEach((x) => x.classList.remove("active"));
    updateEditorCfg({ position: "custom", offset_y: y });
  });
  document.querySelectorAll(".shorts-ed-align-btn").forEach((b) => {
    b.addEventListener("click", () => {
      const align = b.dataset.align || "center";
      document.querySelectorAll(".shorts-ed-align-btn").forEach((x) => x.classList.toggle("active", x === b));
      updateEditorCfg({ align });
    });
  });
  els.edModeLive?.addEventListener("click", () => {
    sState.edPreviewMode = "live";
    els.edModeLive.classList.add("active");
    els.edModeRendered?.classList.remove("active");
    void syncEditorVideoSource();
  });
  els.edModeRendered?.addEventListener("click", () => {
    sState.edPreviewMode = "rendered";
    els.edModeRendered.classList.add("active");
    els.edModeLive?.classList.remove("active");
    void syncEditorVideoSource();
  });
  els.edSafeGuideChk?.addEventListener("change", () => {
    els.edSafeGuide?.classList.toggle("hidden", !els.edSafeGuideChk.checked);
  });
  els.edPlayBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    if (els.edVideo.paused) void els.edVideo.play().catch(() => {});
    else els.edVideo.pause();
  });
  els.edPreviewFxBtn?.addEventListener("click", () => {
    if (!els.edVideo) return;
    const cfg = ensureRemotionConfig();
    sState.edPreviewMode = "live";
    els.edModeLive?.classList.add("active");
    els.edModeRendered?.classList.remove("active");
    els.edVideo.currentTime = Math.max(0, Number(cfg.subtitle_start_sec) || 0);
    void syncEditorVideoSource().then(() => void els.edVideo.play().catch(() => {}));
  });
  els.edScrubber?.addEventListener("input", () => {
    if (!els.edVideo || !Number.isFinite(els.edVideo.duration)) return;
    els.edVideo.currentTime = (Number(els.edScrubber.value) / 100) * els.edVideo.duration;
    renderEditorOverlayFrame();
  });
  els.edOpenFolderBtn?.addEventListener("click", () => {
    const proj = sState.activeProject;
    const sc = proj?.scenes?.[sState.edSceneIdx];
    const p = proj?.rendered_video_path || sc?.video_path || sc?.raw_video_path;
    if (p) {
      const dir = p.replace(/[/\\][^/\\]+$/, "");
      if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
    }
  });
  function stopEdRaf() {
    if (sState.edRafId != null) {
      cancelAnimationFrame(sState.edRafId);
      sState.edRafId = null;
    }
  }
  function startEdRaf() {
    stopEdRaf();
    const tick = () => {
      renderEditorOverlayFrame();
      if (els.edVideo && !els.edVideo.paused) {
        sState.edRafId = requestAnimationFrame(tick);
      }
    };
    sState.edRafId = requestAnimationFrame(tick);
  }
  els.edVideo?.addEventListener("play", () => {
    if (els.edPlayBtn) els.edPlayBtn.textContent = "⏸ 일시정지";
    startEdRaf();
  });
  els.edVideo?.addEventListener("pause", () => {
    if (els.edPlayBtn) els.edPlayBtn.textContent = "▶ 재생";
    stopEdRaf();
    renderEditorOverlayFrame();
  });
  els.edVideo?.addEventListener("loadedmetadata", renderEditorOverlayFrame);
  els.edVideo?.addEventListener("timeupdate", renderEditorOverlayFrame);
  els.edRenderSceneBtn?.addEventListener("click", () => void runRenderRemotion(sState.edSceneIdx));
  els.edRenderAllBtn?.addEventListener("click", () => void runRenderRemotion(null));
  document.querySelectorAll(".shorts-quick-topic-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      const t = chip.dataset.topic || "";
      if (chip.dataset.format === "long") {
        applyVideoFormatPreset("long");
      }
      if (els.topicInput && t) {
        els.topicInput.value = t;
        els.topicInput.focus();
      }
    });
  });
  els.formatShortBtn?.addEventListener("click", () => applyVideoFormatPreset("short"));
  els.formatLongBtn?.addEventListener("click", () => applyVideoFormatPreset("long"));
  els.useBizRefBtn?.addEventListener("click", async () => {
    const bizId = els.businessSelect?.value || "";
    const biz = (getBusinesses?.() || []).find((b) => b.id === bizId);
    const firstImg = biz?.images?.[0];
    if (!firstImg?.path) {
      showToast("선택된 업체에 등록된 사진이 없습니다.");
      return;
    }
    sState.refImagePath = firstImg.path;
    if (els.refName) els.refName.textContent = firstImg.label || firstImg.path.split(/[/\\]/).pop() || "업체 사진";
    try {
      const thumb = await invoke("read_image_thumbnail", { path: firstImg.path });
      if (els.refThumb && thumb) els.refThumb.src = thumb;
    } catch (_) {}
    els.refPreview?.classList.remove("hidden");
    showToast("업체 대표사진을 시작 이미지로 적용했습니다.");
  });
  els.modelSelect?.addEventListener("change", () => syncModelUi());
  els.resolutionSelect?.addEventListener("change", () => syncModelUi());
  els.durationSelect?.addEventListener("change", () => syncModelUi());
  els.scenesSelect?.addEventListener("change", () => {
    const cnt = Number(els.scenesSelect?.value) || 1;
    sState.videoFormat = cnt >= 5 ? "long" : "short";
    syncModelUi();
  });
  els.audioChk?.addEventListener("change", syncModelUi);
  els.searchInput?.addEventListener("input", renderSidebar);
  els.newProjectBtn?.addEventListener("click", () => {
    sState.activeProject = null;
    setShortsStep("setup");
    if (els.topicInput) els.topicInput.value = "";
    if (els.instructionsInput) els.instructionsInput.value = "";
    renderSequelBanner();
    renderSidebar();
    renderActiveProject();
    els.topicInput?.focus();
  });
  els.sequelBtn?.addEventListener("click", () => {
    if (sState.activeProject?.id) void createSequelFromProject(sState.activeProject.id);
  });
  els.syncSequelBtn?.addEventListener("click", async () => {
    if (sState.busy || !sState.activeProject?.id) return;
    setBusy(true, "이전 화의 최신 캐릭터 이미지·음성 레퍼런스를 갱신하는 중...", 35);
    try {
      const updated = await invoke("sync_shorts_sequel_continuity", {
        projectId: sState.activeProject.id,
      });
      upsertLocalProject(updated);
      renderSequelBanner();
      renderActiveProject();
      const s = pure.summarizeSequelContinuity(updated);
      showToast(`이전 화 외모·음성 갱신 완료 (앵커 ${s.anchorCount}컷 · 음성 ${s.voicesWithAudio}/${s.voiceCount}명)`);
    } catch (err) {
      presentParsedError(err, "이전 화 외모·음성 갱신 실패");
    } finally {
      setBusy(false);
    }
  });
  els.clearSequelBtn?.addEventListener("click", () => {
    if (!sState.activeProject) return;
    sState.activeProject.series_id = null;
    sState.activeProject.series_title = null;
    sState.activeProject.parent_project_id = null;
    sState.activeProject.part_number = 1;
    sState.activeProject.total_parts = 1;
    sState.activeProject.sequel_recap = "";
    sState.activeProject.visual_anchors = [];
    sState.activeProject.voice_refs = [];
    scheduleProjectAutoSave();
    renderSequelBanner();
    renderSidebar();
    renderActiveProject();
    showToast("후속편 연결을 해제했습니다.");
  });

  els.kieDocsBtn?.addEventListener("click", () => openExternalSafe("https://kie.ai/api-key"));
  els.openSettingsBtn?.addEventListener("click", () => openSettingsModal({ focusKie: true }));
  els.manageKeyBtn?.addEventListener("click", () => openSettingsModal({ focusKie: true }));
  els.inlineKeySaveBtn?.addEventListener("click", async () => {
    const raw = String(els.inlineKeyInput?.value || "").trim();
    if (!raw) {
      showToast("Kie.ai API 키를 입력해 주세요.");
      els.inlineKeyInput?.focus();
      return;
    }
    els.inlineKeySaveBtn.disabled = true;
    try {
      await saveKieApiKeyQuick(raw);
      if (els.inlineKeyInput) els.inlineKeyInput.value = "";
      syncKieKeyGate();
    } catch (err) {
      presentParsedError(err, "Kie.ai API 키 저장 실패");
    } finally {
      els.inlineKeySaveBtn.disabled = false;
    }
  });

  els.pickRefBtn?.addEventListener("click", async () => {
    try {
      const paths = await invoke("pick_images");
      if (Array.isArray(paths) && paths.length) {
        sState.refImagePath = paths[0];
        if (els.refName) els.refName.textContent = paths[0].split(/[/\\]/).pop() || "이미지";
        try {
          const thumb = await invoke("read_image_thumbnail", { path: paths[0] });
          if (els.refThumb && thumb) els.refThumb.src = thumb;
        } catch (_) {}
        els.refPreview?.classList.remove("hidden");
      }
    } catch (err) {
      presentParsedError(err, "시작 이미지 선택 실패");
    }
  });

  els.clearRefBtn?.addEventListener("click", () => {
    sState.refImagePath = null;
    els.refPreview?.classList.add("hidden");
    if (els.refThumb) els.refThumb.removeAttribute("src");
  });

  els.planBtn?.addEventListener("click", runPlanShorts);
  els.quickGenBtn?.addEventListener("click", runQuickGenerate);
  els.addSceneBtn?.addEventListener("click", () => {
    if (!sState.activeProject || sState.busy) return;
    if (!Array.isArray(sState.activeProject.scenes)) sState.activeProject.scenes = [];
    const nextIdx = sState.activeProject.scenes.length;
    const dur = Number(sState.activeProject.duration_sec) || Number(els.durationSelect?.value) || 8;
    const newScene = pure.createEmptyStoryboardScene(nextIdx, dur, nextIdx === 0 ? "hook" : "body");
    sState.activeProject.scenes.push(newScene);
    if (sState.activeProject.scenes.length >= 5) {
      sState.activeProject.video_format = "long";
    }
    scheduleProjectAutoSave();
    renderActiveProject();
    showToast(`씬 ${nextIdx + 1}이 추가되었습니다. 연출 콘티와 영상 프롬프트를 입력해 영상을 생성하세요.`);
  });
  els.addCharBibleBtn?.addEventListener("click", () => {
    if (!sState.activeProject || sState.busy) return;
    if (!Array.isArray(sState.activeProject.character_bibles)) sState.activeProject.character_bibles = [];
    sState.activeProject.character_bibles.push({
      name: `인물${sState.activeProject.character_bibles.length + 1}`,
      prompt: "",
      path: null,
      keep_head_in_turnaround: false,
      source_ref_path: null,
    });
    scheduleProjectAutoSave();
    renderActiveProject();
  });
  els.addBgBibleBtn?.addEventListener("click", () => {
    if (!sState.activeProject || sState.busy) return;
    if (!Array.isArray(sState.activeProject.background_bibles)) sState.activeProject.background_bibles = [];
    sState.activeProject.background_bibles.push({
      name: `배경${sState.activeProject.background_bibles.length + 1}`,
      prompt: "",
      path: null,
    });
    scheduleProjectAutoSave();
    renderActiveProject();
  });
  els.genAllBiblesBtn?.addEventListener("click", async () => {
    if (sState.busy || !sState.activeProject) return;
    const prov = els.imgProviderSelect?.value || sState.activeProject.image_provider || "kie";
    const mdl = els.imgModelSelect?.value || sState.activeProject.image_model || null;
    setBusy(true, `미생성 비주얼 바이블 시트 일괄 생성 중 (${prov})...`, 22);
    try {
      const updated = await invoke("generate_shorts_visual_bibles", {
        project: sState.activeProject,
        targetKind: null,
        targetIndex: null,
        imageProvider: prov,
        imageModel: mdl,
      });
      upsertLocalProject(updated);
      renderActiveProject();
      showToast("비주얼 바이블 시트 생성이 완료되었습니다!");
    } catch (err) {
      presentParsedError(err, "비주얼 바이블 일괄 생성 실패");
    } finally {
      setBusy(false);
    }
  });
  els.genAllBtn?.addEventListener("click", () => void runGenerateVideos(null));
  els.stitchAllBtn?.addEventListener("click", () => void runRenderRemotion(null));
  els.finalOpenFolderBtn?.addEventListener("click", () => {
    const p = sState.activeProject?.rendered_video_path || "";
    const dir = p.replace(/[/\\][^/\\]+$/, "");
    if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
  });
  els.finalGoPublishBtn?.addEventListener("click", () => setShortsStep("publish"));
  els.cancelBtn?.addEventListener("click", () => void invoke("cancel_active_task").catch(() => {}));
  els.confirmToggleBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    try {
      const updated = await invoke("set_shorts_confirmed", {
        projectId: sState.activeProject.id,
        confirmed: !sState.activeProject.confirmed,
      });
      upsertLocalProject(updated);
      renderVideoPublishUi();
      showToast(updated.confirmed ? "영상 프로젝트를 스케줄러 발행 승인 목록에 추가했습니다." : "영상 발행 승인을 해제했습니다.");
    } catch (err) {
      presentParsedError(err, "영상 승인 상태 변경 실패");
    }
  });
  els.manageProfilesBtn?.addEventListener("click", () => {
    const bizId = sState.activeProject?.business_id || els.businessSelect?.value || null;
    bridge.openBrowserProfileManager?.(bizId);
  });
  els.publishBtn?.addEventListener("click", () => void publishActiveShortsToTargets());
  els.businessSelect?.addEventListener("change", () => {
    if (sState.activeProject) {
      sState.activeProject.business_id = els.businessSelect.value || null;
      scheduleProjectAutoSave();
    }
    syncSelectedBusinessSummary();
    renderVideoPublishUi();
  });

  els.titleInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.title = els.titleInput.value;
    scheduleProjectAutoSave();
  });
  els.hookInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hook_line = els.hookInput.value;
    if (sState.activeProject.remotion_config) {
      sState.activeProject.remotion_config.hook_text = els.hookInput.value;
    }
    if (els.edHookText) els.edHookText.value = els.hookInput.value;
    scheduleProjectAutoSave();
  });
  els.captionInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.caption = els.captionInput.value;
    scheduleProjectAutoSave();
  });
  els.hashtagsInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hashtags = pure.parseHashtagsInput(els.hashtagsInput.value);
    scheduleProjectAutoSave();
  });
  els.copyCaptionBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    const text = pure.formatCaptionWithHashtags(
      sState.activeProject.caption,
      sState.activeProject.hashtags
    );
    try {
      await navigator.clipboard.writeText(text);
      showToast("영상 캡션과 해시태그를 복사했습니다.");
    } catch (_) {}
  });

  els.exportBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    try {
      const folder = await invoke("pick_export_folder");
      if (!folder) return;
      const res = await invoke("export_shorts_project", {
        project: sState.activeProject,
        exportDir: folder,
      });
      showToast(`MP4 영상 ${res.video_count}개와 대본 파일을 내보냈습니다.`);
      void invoke("open_folder_path", { path: res.export_dir }).catch(() => {});
    } catch (err) {
      presentParsedError(err, "영상 MP4 내보내기 실패");
    }
  });

  listen("shorts-progress", (event) => {
    const msg = String(event.payload || "");
    if (!msg || !sState.busy) return;
    const curW = parseFloat(els.progressFill?.style.width || "20") || 20;
    const nextPct = Math.min(92, curW + 6);
    if (els.progressFill) els.progressFill.style.width = `${nextPct}%`;
    if (els.progressStage) els.progressStage.textContent = msg;
    if (els.statusText) els.statusText.textContent = msg;
  });

  listen("video-upload-progress", (event) => {
    const msg = String(event.payload || "");
    if (msg && els.uploadStatusText) {
      els.uploadProgressRow?.classList.remove("hidden");
      els.uploadStatusText.textContent = msg;
    }
  });

  window.ShortsStudio = {
    async onActivate() {
      await initIfNeeded();
      syncKieKeyGate();
      syncBusinessSelector();
      renderSidebar();
      renderVideoPublishUi();
    },
    onSharedStateChanged() {
      if (!sState.initialized) return;
      syncKieKeyGate();
      syncBusinessSelector();
      renderVideoPublishUi();
      void loadProjects();
    },
    getModels: () => sState.models,
    getProjects: () => sState.projects,
    async openProject(id) {
      await initIfNeeded();
      await loadProjects();
      if (id) selectProject(id);
    },
  };
})();
