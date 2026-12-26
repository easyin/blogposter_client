import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const pure = require("./motion-studio.js");

test("DEFAULT_MOTION_TEMPLATES contains 12 Remotion templates", () => {
  assert.equal(pure.DEFAULT_MOTION_TEMPLATES.length, 12);
  const ids = pure.DEFAULT_MOTION_TEMPLATES.map((t) => t.id);
  for (const id of [
    "hero_reveal",
    "shorts_beat",
    "feature_callout",
    "discount_promo",
    "product_carousel",
    "kinetic_story",
    "split_showcase",
    "stat_counter",
    "magazine_editorial",
    "polaroid_collage",
    "kinetic_marquee",
    "spotlight_quote",
  ]) {
    assert.ok(ids.includes(id), `missing template ${id}`);
  }
});

test("buildBlankMotionProject and normalizeMotionProject sanitize defaults", () => {
  const draft = pure.buildBlankMotionProject({
    templateId: "discount_promo",
    topic: "주말 오픈 할인",
    aspectRatio: "16:9",
    durationSec: 8,
    brandName: "카페성수",
  });
  assert.equal(draft.template_id, "discount_promo");
  assert.equal(draft.aspect_ratio, "16:9");
  assert.equal(draft.duration_sec, 8);
  assert.equal(draft.brand_name, "카페성수");

  const norm = pure.normalizeMotionProject({ id: "m1", duration_sec: 99 });
  assert.equal(norm.duration_sec, 30);
  assert.ok(norm.beat_words.length > 0);
  assert.ok(norm.callouts.length > 0);
  assert.deepEqual(norm.needed_images, []);
  assert.deepEqual(norm.scenes, []);
});

test("resolveSceneAtTime maps global time to multi-scene local time", () => {
  const proj = {
    duration_sec: 8,
    scenes: [
      { id: "s1", effect_type: "shorts_beat", duration_sec: 3 },
      { id: "s2", effect_type: "hero_reveal", duration_sec: 5 },
    ],
  };
  const r1 = pure.resolveSceneAtTime(proj, 1.2);
  assert.equal(r1.index, 0);
  assert.equal(r1.scene.id, "s1");
  assert.ok(Math.abs(r1.localTime - 1.2) < 1e-6);
  const r2 = pure.resolveSceneAtTime(proj, 4.5);
  assert.equal(r2.index, 1);
  assert.equal(r2.scene.id, "s2");
  assert.ok(Math.abs(r2.localTime - 1.5) < 1e-6);
  assert.equal(r2.totalDuration, 8);
});

test("filterMotionProjects filters by title, topic, headline, and template", () => {
  const items = [
    { id: "1", title: "말차라떼 런칭", topic: "카페", headline: "진한 말차", template_id: "hero_reveal" },
    { id: "2", title: "할인 배지", topic: "세일", headline: "30% OFF", template_id: "discount_promo" },
  ];
  assert.equal(pure.filterMotionProjects(items, "말차").length, 1);
  assert.equal(pure.filterMotionProjects(items, "discount_promo")[0].id, "2");
  assert.equal(pure.filterMotionProjects(items, "").length, 2);
});

test("renderSimpleMarkdownHtml escapes HTML and renders headings, tables, and filters", () => {
  const md = "# 제목\n| ID | 내용 |\n|---|---|\n| #51 | <script>alert(1)</script> 히어로 |\n| #54 | 비트 쇼츠 |";
  const html = pure.renderSimpleMarkdownHtml(md, "");
  assert.match(html, /<h1>제목<\/h1>/);
  assert.ok(!html.includes("<script>"));
  assert.ok(html.includes("&lt;script&gt;"));
  const filtered = pure.renderSimpleMarkdownHtml(md, "#54");
  assert.ok(filtered.includes("#54"));
  assert.ok(!filtered.includes("히어로"));
});

test("buildMotionSidebarItemData formats single-template and multi-scene items", () => {
  const single = pure.buildMotionSidebarItemData(
    {
      title: "말차라떼 런칭",
      template_id: "hero_reveal",
      aspect_ratio: "9:16",
      duration_sec: 6,
      audio_path: null,
      rendered_video_path: null,
      scenes: [],
    },
    { businessName: "카페성수" }
  );
  assert.equal(single.title, "말차라떼 런칭");
  assert.deepEqual(
    single.tags.map((t) => [t.text, t.variant]),
    [
      ["편집 중", "mode"],
      ["히어로 등장", "mode"],
      ["카페성수", "biz"],
    ]
  );
  assert.equal(single.meta, "9:16 · 6초");

  const multiUnrendered = pure.buildMotionSidebarItemData({
    title: "멀티씬 티저",
    template_id: "hero_reveal",
    aspect_ratio: "16:9",
    duration_sec: 10,
    audio_path: "/tmp/bgm.mp3",
    rendered_video_path: null,
    scenes: [
      { effect_type: "shorts_beat", duration_sec: 2.5 },
      { effect_type: "hero_reveal", duration_sec: 3 },
    ],
  });
  assert.deepEqual(
    multiUnrendered.tags.map((t) => [t.text, t.variant]),
    [["조합 2씬", "mode"]]
  );
  assert.equal(multiUnrendered.meta, "16:9 · 5.5초 · 오디오");

  const multiRendered = pure.buildMotionSidebarItemData(
    {
      title: "완성 티저",
      template_id: "discount_promo",
      aspect_ratio: "9:16",
      rendered_video_path: "/tmp/out.mp4",
      scenes: [
        { effect_type: "hero_reveal", duration_sec: 4 },
        { effect_type: "discount_promo", duration_sec: 4 },
      ],
    },
    { businessName: "성수빵집" }
  );
  assert.deepEqual(
    multiRendered.tags.map((t) => [t.text, t.variant]),
    [
      ["MP4 완료", "ok"],
      ["조합 2씬", "mode"],
      ["성수빵집", "biz"],
    ]
  );
  assert.equal(multiRendered.meta, "9:16 · 8초");
});

test("filterMotionProjects matches Korean template names, scene effects, and business names", () => {
  const names = { hero_reveal: "히어로 등장", discount_promo: "가격·할인 배지" };
  const biz = { b1: "카페성수", b2: "홍대베이커리" };
  const items = [
    {
      id: "1",
      title: "신메뉴",
      template_id: "hero_reveal",
      business_id: "b1",
      scenes: [{ effect_type: "discount_promo" }],
    },
    {
      id: "2",
      title: "오픈",
      template_id: "hero_reveal",
      business_id: "b2",
      scenes: [],
    },
  ];
  const opts = {
    getTemplateName: (id) => names[id] || id,
    getBusinessName: (id) => biz[id] || "",
  };
  assert.equal(pure.filterMotionProjects(items, "히어로", opts).length, 2);
  assert.equal(pure.filterMotionProjects(items, "할인 배지", opts)[0].id, "1");
  assert.equal(pure.filterMotionProjects(items, "베이커리", opts)[0].id, "2");
});

test("normalizeMotionProject sanitizes multi-layer FX and transition aliases", () => {
  const norm = pure.normalizeMotionProject({
    id: "m_fx",
    bg_fx: "aurora_mesh",
    overlay_fx: ["sparkles", "light_leak", "sparkles", "film_grain", "scanlines", "bad_fx"],
    text_anim: "mask_reveal",
    camera_motion: "tilt_3d",
    scenes: [
      { id: "s1", effect_type: "split_showcase", duration_sec: 3, transition: "fade" },
      { id: "s2", effect_type: "stat_counter", duration_sec: 4, transition: "zoom", overlay_fx: ["neon_frame", "bad"] },
    ],
  });
  assert.equal(norm.bg_fx, "aurora_mesh");
  assert.deepEqual(norm.overlay_fx, ["sparkles", "light_leak", "film_grain"]);
  assert.equal(norm.text_anim, "mask_reveal");
  assert.equal(norm.camera_motion, "tilt_3d");
  assert.equal(norm.scenes[0].transition, "crossfade");
  assert.equal(norm.scenes[1].transition, "zoom_through");
  assert.deepEqual(norm.scenes[1].overlay_fx, ["neon_frame"]);
});

test("resolveSceneAtTime activates overlapping transitionState only for non-cut transitions", () => {
  const proj = {
    duration_sec: 6,
    scenes: [
      { id: "s1", effect_type: "split_showcase", duration_sec: 3, transition: "cut" },
      { id: "s2", effect_type: "polaroid_collage", duration_sec: 3, transition: "iris_open" },
    ],
  };
  const rMid = pure.resolveSceneAtTime(proj, 2.7);
  assert.equal(rMid.index, 1);
  assert.equal(rMid.transitionState?.active, true);
  assert.equal(rMid.transitionState?.type, "iris_open");
  assert.equal(rMid.transitionState?.prevScene.id, "s1");
  assert.ok(rMid.totalDuration < 6);

  const rCut = pure.resolveSceneAtTime(
    {
      duration_sec: 6,
      scenes: [
        { id: "s1", effect_type: "hero_reveal", duration_sec: 3, transition: "cut" },
        { id: "s2", effect_type: "kinetic_marquee", duration_sec: 3, transition: "cut" },
      ],
    },
    3.1
  );
  assert.equal(rCut.transitionState, null);
  assert.equal(rCut.totalDuration, 6);
});

test("motion-studio.js calls createSidebarTaskItem with the unified bridge contract", () => {
  const src = fs.readFileSync(new URL("./motion-studio.js", import.meta.url), "utf8");
  const idx = src.indexOf("function renderSidebar()");
  assert.ok(idx >= 0);
  const block = src.slice(idx, idx + 3200);
  assert.match(block, /onSelect:/);
  assert.match(block, /deleteConfig:/);
  assert.match(block, /tags[,:]/);
  assert.match(block, /bottomRight:/);
  assert.doesNotMatch(block, /\bonClick:/);
  assert.doesNotMatch(block, /\bonDelete:/);
  assert.doesNotMatch(block, /\bbadges:/);
});

test("DEFAULT_MOTION_ARCHETYPES contains auto plus 8 Prompt Motion styles", () => {
  assert.equal(pure.DEFAULT_MOTION_ARCHETYPES.length, 9);
  const ids = pure.DEFAULT_MOTION_ARCHETYPES.map((a) => a.id);
  for (const id of [
    "auto",
    "single_take_morph",
    "keynote_product",
    "kinetic_poster",
    "editorial_explainer",
    "glass_showcase",
    "realtime_3d",
    "brand_showreel",
    "social_promo",
  ]) {
    assert.ok(ids.includes(id), `missing archetype ${id}`);
  }
});

test("buildStarterMotionHtml produces deterministic HTML with seek(t), IMG_1, and renderAudioWav", () => {
  const html = pure.buildStarterMotionHtml({
    title: "테스트 모션",
    headline: "한 줄 런칭",
    brandName: "BRAND",
    aspectRatio: "9:16",
    durationSec: 6,
    bpm: 120,
    accentColor: "#FF5A1F",
  });
  assert.ok(html.includes("<!DOCTYPE html>"));
  assert.ok(html.includes("window.seek = function"));
  assert.ok(html.includes("window.renderAudioWav = async function"));
  assert.ok(html.includes("{{IMG_1}}"));
  assert.ok(html.includes("1080px"));
  assert.ok(html.includes("1920px"));
  assert.ok(!html.includes("Math.random"));
});

test("injectHtmlAssets replaces assigned slots and uses neutral SVG fallback for missing ones", () => {
  const out = pure.injectHtmlAssets('<img src="{{IMG_1}}"/><img src="{{IMG_2}}"/>', {
    IMG_1: "data:image/png;base64,AAA",
  });
  assert.ok(out.includes('src="data:image/png;base64,AAA"'));
  assert.ok(out.includes("data:image/svg+xml;charset=utf-8,"));
  assert.ok(!out.includes("{{IMG_"));
});

test("parseBeatStartSec extracts start timestamp from beat time ranges", () => {
  assert.equal(pure.parseBeatStartSec("0.0-1.5s"), 0);
  assert.equal(pure.parseBeatStartSec("3.2 - 5.0s"), 3.2);
  assert.equal(pure.parseBeatStartSec("12s"), 12);
  assert.equal(pure.parseBeatStartSec(""), 0);
});

test("normalizeMotionProject and sidebar data distinguish HTML engine vs legacy Remotion", () => {
  const htmlProj = pure.buildBlankMotionProject({
    engine: "html",
    styleArchetype: "kinetic_poster",
    topic: "스트리트 포스터",
    durationSec: 10,
    bpm: 124,
  });
  assert.equal(htmlProj.engine, "html");
  assert.ok(htmlProj.html_code.includes("window.seek"));
  assert.equal(htmlProj.beat_storyboard.length, 3);
  const side = pure.buildMotionSidebarItemData(htmlProj);
  assert.deepEqual(
    side.tags.map((t) => [t.text, t.variant]),
    [
      ["HTML 편집", "mode"],
      ["키네틱 스트리트 포스터", "mode"],
    ]
  );

  const legacyNorm = pure.normalizeMotionProject({ id: "old_1", duration_sec: 6 });
  assert.equal(legacyNorm.engine, "remotion");
  assert.equal(legacyNorm.bpm, 120);
});

test("groupKieChatCompanies groups all 19 frontier models across 6 companies", () => {
  const groups = pure.groupKieChatCompanies(pure.DEFAULT_KIE_CHAT_MODELS);
  assert.equal(groups.length, 6);
  const ids = groups.map((g) => g.id);
  for (const cid of ["anthropic", "openai", "google", "xai", "deepseek", "moonshot"]) {
    assert.ok(ids.includes(cid), `missing company ${cid}`);
  }
  const total = groups.reduce((acc, g) => acc + g.models.length, 0);
  assert.equal(total, 19);
});

test("pickRecommendedCliMotionModel prefers strong motion models over gemini-helium-low", () => {
  const agyPresets = [
    { value: "gemini-helium-low" },
    { value: "gemini-4-carbon-low" },
    { value: "gemini-4-neon-medium" },
    { value: "gemini-4-neon-high" },
  ];
  assert.equal(pure.pickRecommendedCliMotionModel("antigravity", agyPresets), "gemini-4-neon-medium");
  assert.equal(
    pure.pickRecommendedCliMotionModel("claude", [{ value: "haiku" }, { value: "sonnet" }, { value: "opus" }]),
    "opus"
  );
  assert.equal(
    pure.pickRecommendedCliMotionModel("gemini", [{ value: "gemini-2.5-flash" }, { value: "gemini-2.5-pro" }]),
    "gemini-2.5-pro"
  );
});

test("estimateMotionLlmCost returns free for CLI and credit/USD estimates for Kie.ai", () => {
  const cliEst = pure.estimateMotionLlmCost({ provider: "cli", mode: "generate", topic: "테스트" });
  assert.equal(cliEst.credits, 0);
  assert.equal(cliEst.usd, 0);
  assert.match(cliEst.display, /무료/);

  const opus = pure.DEFAULT_KIE_CHAT_MODELS.find((m) => m.id === "claude-opus-5-6");
  const genEst = pure.estimateMotionLlmCost({
    provider: "kie",
    modelObj: opus,
    mode: "generate",
    topic: "성수동 말차라떼 신메뉴 런칭",
    durationSec: 12,
    styleArchetype: "single_take_morph",
  });
  assert.ok(genEst.credits > 10 && genEst.credits < 15, `unexpected credits ${genEst.credits}`);
  assert.ok(Math.abs(genEst.usd - genEst.credits * 0.005) < 1e-9);
  assert.match(genEst.display, /생성 예상 약/);

  const refEst = pure.estimateMotionLlmCost({
    provider: "kie",
    modelObj: opus,
    mode: "refine",
    htmlLength: 10000,
    feedback: "타이포 더 크게",
  });
  assert.ok(refEst.credits > 5 && refEst.credits < 10, `unexpected refine credits ${refEst.credits}`);
  assert.match(refEst.display, /수정 예상 약/);
});

test("DEFAULT_KIE_CHAT_MODELS define reasoning_efforts and cost scales with effort", () => {
  for (const m of pure.DEFAULT_KIE_CHAT_MODELS) {
    assert.ok(Array.isArray(m.reasoning_efforts) && m.reasoning_efforts.length >= 2, `missing efforts for ${m.id}`);
  }
  const opus = pure.DEFAULT_KIE_CHAT_MODELS.find((m) => m.id === "claude-opus-5-6");
  const cLow = pure.estimateMotionLlmCost({ provider: "kie", modelObj: opus, mode: "generate", reasoningEffort: "low" }).credits;
  const cMed = pure.estimateMotionLlmCost({ provider: "kie", modelObj: opus, mode: "generate", reasoningEffort: "medium" }).credits;
  const cHigh = pure.estimateMotionLlmCost({ provider: "kie", modelObj: opus, mode: "generate", reasoningEffort: "high" }).credits;
  const cMax = pure.estimateMotionLlmCost({ provider: "kie", modelObj: opus, mode: "generate", reasoningEffort: "max" }).credits;
  assert.ok(cLow < cMed && cMed < cHigh && cHigh < cMax, `${cLow} < ${cMed} < ${cHigh} < ${cMax}`);
});
