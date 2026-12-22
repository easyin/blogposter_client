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
