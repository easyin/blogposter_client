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
