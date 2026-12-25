import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const singleImage = require("./single-image.js");

test("clampImageCount clamps values into 1..8 with default 1", () => {
  assert.equal(singleImage.clampImageCount(undefined), 1);
  assert.equal(singleImage.clampImageCount(""), 1);
  assert.equal(singleImage.clampImageCount(0), 1);
  assert.equal(singleImage.clampImageCount(-3), 1);
  assert.equal(singleImage.clampImageCount("4"), 4);
  assert.equal(singleImage.clampImageCount(12), 8);
});

test("buildSingleImagePrompts builds indexed ImagePromptInput objects and skips blank prompts", () => {
  assert.deepEqual(singleImage.buildSingleImagePrompts("   ", 3), []);

  const prompts = singleImage.buildSingleImagePrompts("  neon cyberpunk cat  ", 3);
  assert.equal(prompts.length, 3);
  assert.deepEqual(prompts[0], {
    index: 0,
    prompt: "neon cyberpunk cat",
    caption: "생성 이미지 1",
    ref_image_path: null,
    extra_ref_paths: [],
    aspect_ratio: null,
    width: null,
    height: null,
  });
  assert.equal(prompts[2].index, 2);
  assert.equal(prompts[2].caption, "생성 이미지 3");
});

test("resolveAspectPreset and buildSingleImagePrompts apply aspectRatio and refImagePath", () => {
  assert.deepEqual(singleImage.resolveAspectPreset("auto"), {
    aspect_ratio: null,
    width: null,
    height: null,
  });
  assert.deepEqual(singleImage.resolveAspectPreset("4:5"), {
    aspect_ratio: "4:5",
    width: 1024,
    height: 1280,
  });
  assert.deepEqual(singleImage.resolveAspectPreset("unknown"), {
    aspect_ratio: null,
    width: null,
    height: null,
  });

  const prompts = singleImage.buildSingleImagePrompts("latte art photo", 2, {
    aspectRatio: "16:9",
    refImagePath: "  /tmp/ref.png  ",
  });
  assert.equal(prompts.length, 2);
  assert.deepEqual(prompts[0], {
    index: 0,
    prompt: "latte art photo",
    caption: "생성 이미지 1",
    ref_image_path: "/tmp/ref.png",
    extra_ref_paths: [],
    aspect_ratio: "16:9",
    width: 1280,
    height: 720,
  });
  assert.equal(prompts[1].ref_image_path, "/tmp/ref.png");
  assert.equal(prompts[1].aspect_ratio, "16:9");
});

test("parseImageProgressPct parses done/total monotonically", () => {
  assert.equal(singleImage.parseImageProgressPct("[kie] 시작 중...", 12), 12);
  assert.equal(singleImage.parseImageProgressPct("[kie] 이미지 생성 완료 (1/4)", 12), 35);
  assert.equal(singleImage.parseImageProgressPct("[kie] 이미지 생성 완료 (2/4)", 35), 55);
  assert.equal(singleImage.parseImageProgressPct("[kie] 이미지 생성 완료 (1/4)", 55), 55);
  assert.equal(singleImage.parseImageProgressPct("[kie] 이미지 생성 완료 (4/4)", 55), 95);
});

test("formatSingleImagePrice formats unconfigured, kie credits, and deapi USD", () => {
  assert.equal(
    singleImage.formatSingleImagePrice({ provider: "unknown", count: 4 }),
    "API 키 설정 필요"
  );
  assert.equal(
    singleImage.formatSingleImagePrice({
      provider: "kie",
      count: 3,
      modelMeta: { approx_credits: 4, approx_price_usd: 0.02 },
    }),
    "3장 약 12cr ($0.060)"
  );
  assert.equal(
    singleImage.formatSingleImagePrice({
      provider: "deapi",
      count: 2,
      livePrice: { unit_price_usd: 0.0025 },
    }),
    "2장 약 $0.0050"
  );
});

test("parentDirOfPath and makeExportFilename handle paths and numbering", () => {
  assert.equal(
    singleImage.parentDirOfPath("/Users/test/Library/Application Support/generated-images/a.jpg"),
    "/Users/test/Library/Application Support/generated-images"
  );
  assert.equal(
    singleImage.parentDirOfPath("C:\\Users\\test\\generated-images\\a.jpg"),
    "C:\\Users\\test\\generated-images"
  );
  assert.equal(singleImage.makeExportFilename("1700000", 0), "single_1700000_01.jpg");
  assert.equal(singleImage.makeExportFilename("1700000", 9), "single_1700000_10.jpg");
});
