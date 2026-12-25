import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const pure = require("./shorts.js");

test("hasKieApiKey strictly requires a non-empty Kie.ai key", () => {
  assert.equal(pure.hasKieApiKey(null), false);
  assert.equal(pure.hasKieApiKey({ kie_api_key: "" }), false);
  assert.equal(pure.hasKieApiKey({ kie_api_key: "   " }), false);
  assert.equal(pure.hasKieApiKey({ deapi_api_key: "de_123", kie_api_key: "" }), false);
  assert.equal(pure.hasKieApiKey({ kie_api_key: "kie_live_abc" }), true);
});

test("resolveEffectiveShortsModel handles preset and custom Kie.ai model IDs", () => {
  assert.equal(pure.resolveEffectiveShortsModel("bytedance/seedance-2-fast", ""), "bytedance/seedance-2-fast");
  assert.equal(pure.resolveEffectiveShortsModel("veo-3-1", ""), pure.DEFAULT_SHORTS_MODEL);
  assert.equal(pure.resolveEffectiveShortsModel("veo3_fast", ""), pure.DEFAULT_SHORTS_MODEL);
  assert.equal(
    pure.resolveEffectiveShortsModel(pure.CUSTOM_MODEL_VALUE, " bytedance/seedance-2-5 "),
    "bytedance/seedance-2-5"
  );
  assert.equal(
    pure.resolveEffectiveShortsModel(pure.CUSTOM_MODEL_VALUE, "   "),
    pure.DEFAULT_SHORTS_MODEL
  );
  assert.equal(pure.normalizeShortsModelId("bytedance/seedance-2-0-mini"), "bytedance/seedance-2-mini");
  assert.equal(pure.normalizeShortsModelId("bytedance/seedance-2-0"), "bytedance/seedance-2");
  assert.equal(pure.normalizeShortsModelId("pixverse-v7/text-to-video"), "pixverse-v7/reference-to-video");
  assert.equal(pure.normalizeShortsModelId("wan/2-7-text-to-video"), "wan/2-7-r2v");
  assert.equal(pure.normalizeShortsModelId("ltx/2-5-fast-text-to-video"), "ltx/2-5-fast-audio-to-video");
  assert.equal(pure.normalizeShortsModelId("sora-2/text-to-video"), pure.DEFAULT_SHORTS_MODEL);
});

test("buildQuickShortsProject creates a valid 9:16 single-scene Shorts draft", () => {
  const proj = pure.buildQuickShortsProject({
    prompt: "성수동 말차라떼 클로즈업 붓기",
    model: "kling-3.0/video",
    aspectRatio: "9:16",
    durationSec: 5,
    withAudio: true,
    businessId: "biz_1",
    refImagePath: "/tmp/latte.jpg",
  });
  assert.equal(proj.model, "kling-3.0/video");
  assert.equal(proj.aspect_ratio, "9:16");
  assert.equal(proj.duration_sec, 5);
  assert.equal(proj.scenes.length, 1);
  assert.equal(proj.scenes[0].visual_prompt, "성수동 말차라떼 클로즈업 붓기");
  assert.equal(proj.scenes[0].ref_image_path, "/tmp/latte.jpg");
  assert.equal(pure.countCompletedScenes(proj), 0);

  const museProj = pure.buildQuickShortsProject({
    prompt: "30초 뮤즈 쇼츠",
    model: "muse/video-2-0",
    durationSec: 30,
  });
  assert.equal(museProj.duration_sec, 30);
  assert.equal(museProj.scenes[0].duration_sec, 30);
});

test("getModelDurationOptions and pickNearestDuration match Kie.ai per-model limits", () => {
  assert.ok(pure.getModelDurationOptions("muse/video-2-0").includes(30));
  assert.ok(pure.getModelDurationOptions("bytedance/seedance-2-5").includes(30));
  assert.equal(Math.max(...pure.getModelDurationOptions("bytedance/seedance-2-fast")), 15);
  assert.ok(pure.getModelDurationOptions("happywan/video").includes(45));
  assert.ok(pure.getModelDurationOptions("pixverse-v7/reference-to-video").includes(60));
  assert.ok(pure.getModelDurationOptions("kling-4.0/reference-to-video").includes(30));
  assert.equal(Math.max(...pure.getModelDurationOptions("wan/2-7-r2v")), 10);
  assert.equal(Math.max(...pure.getModelDurationOptions("ltx/2-5-fast-audio-to-video")), 20);
  assert.equal(pure.pickNearestDuration([2, 3, 5, 8, 10], 15, 5), 10);
  assert.equal(pure.pickNearestDuration([4, 5, 8, 10, 15, 20, 25, 30], 30, 5), 30);
});

test("parseHashtagsInput, formatCaptionWithHashtags, and filterShortsProjects work cleanly", () => {
  const tags = pure.parseHashtagsInput("#쇼츠, 릴스 #성수카페   #말차");
  assert.deepEqual(tags, ["쇼츠", "릴스", "성수카페", "말차"]);
  assert.equal(
    pure.formatCaptionWithHashtags("오늘의 신메뉴!", tags),
    "오늘의 신메뉴!\n\n#쇼츠 #릴스 #성수카페 #말차"
  );

  const list = [
    { id: "s1", title: "말차라떼 쇼츠", topic: "카페", model: "veo3_fast" },
    { id: "s2", title: "운동 루틴", topic: "헬스", model: "kling-3.0/video" },
  ];
  assert.equal(pure.filterShortsProjects(list, "kling").length, 1);
  assert.equal(pure.filterShortsProjects(list, "말차")[0].id, "s1");
  assert.equal(pure.formatShortsModelShort("bytedance/seedance-2-5-flash"), "seedance-2-5-flash");
  assert.equal(pure.formatShortsModelShort("veo3_fast"), "veo3_fast");
  assert.equal(pure.formatSceneRoleLabel("hook"), "후킹");
  assert.equal(pure.formatSceneRoleLabel("cta"), "CTA");
  assert.equal(
    pure.filterShortsProjects(
      [{ id: "s3", title: "업체 소개 영상", topic: "", model: "veo3_fast", business_id: "biz_9" }],
      "성수브루잉",
      (id) => (id === "biz_9" ? "성수브루잉 카페" : "")
    ).length,
    1
  );
});

test("estimateShortsCost scales with duration, scene count, and audio mode", () => {
  const mini = {
    id: "bytedance/seedance-2-mini",
    billing_mode: "per_second",
    credits_per_second: 8.2,
    default_duration: 5,
    durations: [5, 8, 10, 15],
  };
  const mini15 = pure.estimateShortsCost(mini, { durationSec: 15, sceneCount: 1, withAudio: true });
  assert.ok(Math.abs(mini15.credits - 123.0) < 1e-6);
  assert.match(mini15.display, /123 credits/);
  assert.match(mini15.display, /15초/);
  assert.match(mini15.display, /초당 8\.2cr/);

  const mini2scenes = pure.estimateShortsCost(mini, { durationSec: 10, sceneCount: 2, withAudio: true });
  assert.ok(Math.abs(mini2scenes.credits - 164.0) < 1e-6);
  assert.match(mini2scenes.display, /10초×2씬/);

  const kling3 = {
    id: "kling-3.0/video",
    billing_mode: "per_second",
    credits_per_second: 22.7,
    credits_per_second_muted: 15.1,
    default_duration: 5,
    durations: [5, 8, 10, 15],
  };
  const muted = pure.estimateShortsCost(kling3, { durationSec: 10, sceneCount: 1, withAudio: false });
  assert.ok(Math.abs(muted.credits - 151.0) < 1e-6);
  const withSound = pure.estimateShortsCost(kling3, { durationSec: 10, sceneCount: 1, withAudio: true });
  assert.ok(Math.abs(withSound.credits - 227.0) < 1e-6);

  const veo = {
    id: "veo3_fast",
    billing_mode: "per_video",
    credits_per_video: 80,
    default_duration: 8,
    durations: [8],
  };
  const veoEst = pure.estimateShortsCost(veo, { durationSec: 15, sceneCount: 1, withAudio: true });
  assert.equal(veoEst.credits, 80);
  assert.equal(veoEst.durationSec, 8);
  assert.match(veoEst.display, /80 credits/);
  assert.match(veoEst.display, /8초 고정/);
});

test("mergeRemotionConfig and computePreviewOverlayState drive sequential lines and fades", () => {
  const cfg = pure.mergeRemotionConfig({ offset_y: 99, font_size: 20, line_mode: "sequential" });
  assert.equal(cfg.offset_y, 86);
  assert.equal(cfg.font_size, 36);

  const mid1 = pure.computePreviewOverlayState(cfg, "첫 줄 자막\n둘째 줄 자막", 1.2, 6.0);
  assert.deepEqual(mid1.activeLines, ["첫 줄 자막"]);
  assert.equal(mid1.opacity, 1);

  const mid2 = pure.computePreviewOverlayState(cfg, "첫 줄 자막\n둘째 줄 자막", 4.5, 6.0);
  assert.deepEqual(mid2.activeLines, ["둘째 줄 자막"]);
  assert.ok(mid2.opacity > 0.9);

  const before = pure.computePreviewOverlayState(cfg, "첫 줄 자막", 0.05, 6.0);
  assert.equal(before.activeLines.length, 0);
  assert.equal(before.opacity, 0);
});

test("formatTimecode, splitSubtitleToCues, Pro config clamping, and cue/hook windows", () => {
  assert.equal(pure.formatTimecode(0, 30), "00:00:00:00");
  assert.equal(pure.formatTimecode(2.5, 30), "00:00:02:15");
  assert.equal(pure.formatTimecode(65.0, 30), "00:01:05:00");

  const cues = pure.splitSubtitleToCues("첫 줄\n둘째 줄", 0.2, 4.2);
  assert.equal(cues.length, 2);
  assert.equal(cues[0].text, "첫 줄");
  assert.equal(cues[0].start_sec, 0.2);
  assert.equal(cues[0].end_sec, 2.2);
  assert.equal(cues[1].text, "둘째 줄");
  assert.equal(cues[1].start_sec, 2.2);
  assert.equal(cues[1].end_sec, 4.2);

  const cfg = pure.mergeRemotionConfig({
    hook_style: "banner",
    hook_offset_y: 80,
    hook_font_size: 10,
    hook_start_sec: 1.0,
    hook_end_sec: 3.0,
    video_scale: 2.5,
    color_brightness: 0.2,
    color_contrast: 1.2,
    color_saturate: 1.3,
    audio_volume: 3.0,
  });
  assert.equal(cfg.hook_style, "banner");
  assert.equal(cfg.hook_offset_y, 45);
  assert.equal(cfg.hook_font_size, 22);
  assert.equal(cfg.video_scale, 1.8);
  assert.equal(cfg.color_brightness, 0.5);
  assert.equal(cfg.audio_volume, 1.5);

  const cueState = pure.computePreviewOverlayState(cfg, "기본", 2.5, 5.0, cues);
  assert.deepEqual(cueState.activeLines, ["둘째 줄"]);
  assert.equal(cueState.hookVisible, true);
  assert.match(cueState.videoFilter, /contrast\(1\.20\)/);
  assert.match(cueState.videoFilter, /saturate\(1\.30\)/);
  assert.match(cueState.videoTransform, /scale\(1\.8000\)/);

  const afterHook = pure.computePreviewOverlayState(cfg, "기본", 3.5, 5.0, cues);
  assert.equal(afterHook.hookVisible, false);
});

test("long-form storyboard helpers calculate frames, duration, empty scenes, and roles", () => {
  const s0 = pure.createEmptyStoryboardScene(0, 8, "hook");
  const s1 = pure.createEmptyStoryboardScene(1, 10, "setup");
  const s2 = pure.createEmptyStoryboardScene(2, 12, "climax");
  const s3 = pure.createEmptyStoryboardScene(3, 6, "ending");
  s0.ref_image_path = "/tmp/frame0.png";
  s2.ref_image_path = "/tmp/frame2.png";
  const proj = { duration_sec: 8, scenes: [s0, s1, s2, s3] };

  assert.equal(pure.countFirstFrames(proj), 2);
  assert.equal(pure.computeTotalDurationSec(proj), 36);
  assert.equal(pure.formatDurationSummary(36), "36초");
  assert.equal(pure.formatDurationSummary(72), "1분 12초");
  assert.equal(pure.formatDurationSummary(60), "1분");
  assert.equal(pure.formatSceneRoleLabel("intro"), "도입");
  assert.equal(pure.formatSceneRoleLabel("setup"), "배경");
  assert.equal(pure.formatSceneRoleLabel("climax"), "클라이맥스");
  assert.equal(pure.formatSceneRoleLabel("ending"), "마무리");

  const seq = pure.summarizeSequelContinuity({
    part_number: 2,
    total_parts: 3,
    parent_project_id: "shorts_ep1",
    visual_anchors: [{ label: "1화 앵커", path: "/tmp/a1.png" }],
    character_bibles: [{ name: "민수", prompt: "male", path: "/tmp/c1.jpg" }],
    background_bibles: [{ name: "폐교", prompt: "school", path: "/tmp/b1.jpg" }],
    voice_refs: [
      { speaker: "민수", description: "male", audio_path: "/tmp/v1.mp3" },
      { speaker: "지영", description: "female", audio_path: "" },
    ],
  });
  assert.equal(seq.isSequel, true);
  assert.equal(seq.partNumber, 2);
  assert.equal(seq.anchorCount, 1);
  assert.equal(seq.charBibleCount, 1);
  assert.equal(seq.bgBibleCount, 1);
  assert.equal(seq.voiceCount, 2);
  assert.equal(seq.voicesWithAudio, 1);
  assert.equal(s0.transition_from_prev, "cut");
  assert.deepEqual(s0.characters, []);
  assert.deepEqual(s0.backgrounds, []);
  assert.equal(s0.character_state, "");
});

test("Seedance 2.6 Flash and per-model resolution helpers work accurately", () => {
  assert.equal(pure.normalizeShortsModelId("seedance-2-6-flash"), "bytedance/seedance-2-6-flash");
  assert.equal(Math.max(...pure.getModelDurationOptions("bytedance/seedance-2-6-flash")), 30);
  assert.deepEqual(pure.getModelResolutionOptions("bytedance/seedance-2-6-flash"), ["720p", "1080p"]);
  assert.deepEqual(pure.getModelResolutionOptions("bytedance/seedance-2-6"), ["720p", "1080p", "4k"]);
  assert.deepEqual(pure.getModelResolutionOptions("muse/video-2-0"), ["720p"]);
  assert.deepEqual(pure.getModelResolutionOptions("pixverse-v7/reference-to-video"), ["480p", "720p", "1080p", "2k"]);
  assert.deepEqual(pure.getModelResolutionOptions("ltx/2-5-fast-audio-to-video"), ["720p", "1080p", "1440p"]);

  assert.equal(pure.pickNearestResolution(["720p", "1080p"], "4k"), "1080p");
  assert.equal(pure.pickNearestResolution(["480p", "720p"], "1080p"), "720p");
  assert.equal(pure.pickNearestResolution(["720p"], "4k"), "720p");
  assert.equal(pure.formatResolutionLabel("720p", { isFixed: true }), "720p (고정)");
  assert.equal(pure.formatResolutionLabel("4k"), "4K");

  assert.equal(Math.max(...pure.getModelDurationOptions("ltx/2-5-fast-audio-to-video", "1440p")), 10);
  assert.equal(Math.max(...pure.getModelDurationOptions("ltx/2-5-fast-audio-to-video", "1080p")), 20);

  const sd26f = {
    id: "bytedance/seedance-2-6-flash",
    billing_mode: "per_second",
    credits_per_second: 27.5,
    credits_per_second_by_resolution: { "720p": 27.5, "1080p": 56.5 },
    default_duration: 5,
    durations: [4, 5, 8, 10, 15, 20, 25, 30],
    resolutions: ["720p", "1080p"],
  };
  const est1080 = pure.estimateShortsCost(sd26f, {
    durationSec: 5,
    sceneCount: 1,
    withAudio: true,
    resolution: "1080p",
  });
  assert.ok(Math.abs(est1080.credits - 282.5) < 1e-6);
  assert.match(est1080.display, /1080p/);
  assert.match(est1080.display, /초당 56\.5cr/);

  const qProj = pure.buildQuickShortsProject({
    prompt: "Seedance 2.6 Flash 테스트",
    model: "bytedance/seedance-2-6-flash",
    resolution: "1080p",
    durationSec: 5,
  });
  assert.equal(qProj.resolution, "1080p");
  assert.deepEqual(qProj.scenes[0].storyboard_beats, []);
  assert.equal(qProj.scenes[0].storyboard_sheet_path, null);
});

test("dynamic storyboard sheet helpers allow >8 beats and pick grid dimensions", () => {
  const emptyScene = pure.createEmptyStoryboardScene(0, 8, "hook");
  assert.deepEqual(emptyScene.storyboard_beats, []);
  assert.equal(emptyScene.storyboard_sheet_path, null);

  const beats = pure.parseStoryboardBeatsInput(
    Array.from({ length: 12 }, (_, i) => `Beat ${i + 1}`).join("\n") + "\n   \n"
  );
  assert.equal(beats.length, 12);
  assert.equal(beats[0], "Beat 1");
  assert.equal(beats[11], "Beat 12");

  assert.deepEqual(pure.getStoryboardGridInfo(4, 8), { cols: 2, rows: 2, count: 4, label: "4컷 (2×2)" });
  assert.deepEqual(pure.getStoryboardGridInfo(8, 8), { cols: 4, rows: 2, count: 8, label: "8컷 (4×2)" });
  assert.deepEqual(pure.getStoryboardGridInfo(12, 8), { cols: 4, rows: 3, count: 12, label: "12컷 (4×3)" });
  assert.deepEqual(pure.getStoryboardGridInfo(16, 8), { cols: 4, rows: 4, count: 16, label: "16컷 (4×4)" });
  assert.equal(pure.getStoryboardGridInfo(0, 5).count, 4);
  assert.equal(pure.getStoryboardGridInfo(0, 10).count, 8);
  assert.equal(pure.getStoryboardGridInfo(0, 18).count, 12);

  const proj = {
    scenes: [
      { storyboard_sheet_path: "/tmp/s1_sheet.jpg" },
      { storyboard_sheet_path: null },
      { storyboard_sheet_path: "  /tmp/s3_sheet.jpg  " },
    ],
  };
  assert.equal(pure.countStoryboardSheets(proj), 2);
});
