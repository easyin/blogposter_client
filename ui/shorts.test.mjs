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
  assert.equal(pure.resolveEffectiveShortsModel("veo-3-1", ""), "veo-3-1");
  assert.equal(
    pure.resolveEffectiveShortsModel(pure.CUSTOM_MODEL_VALUE, " bytedance/seedance-2.5-pro "),
    "bytedance/seedance-2.5-pro"
  );
  assert.equal(
    pure.resolveEffectiveShortsModel(pure.CUSTOM_MODEL_VALUE, "   "),
    pure.DEFAULT_SHORTS_MODEL
  );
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
});
