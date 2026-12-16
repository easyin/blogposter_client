import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const tp = require("./trend.js");

test("formatVolume, formatMomentum, and formatSaturation format numbers and nulls cleanly", () => {
  assert.equal(tp.formatVolume(null), "-");
  assert.equal(tp.formatVolume(840), "840");
  assert.equal(tp.formatVolume(14600), "1.5만");
  assert.equal(tp.formatVolume(124000), "12만");

  assert.equal(tp.formatMomentum(undefined), "-");
  assert.equal(tp.formatMomentum(24.36), "+24.4%");
  assert.equal(tp.formatMomentum(-12.2), "-12.2%");

  assert.equal(tp.formatSaturation(null), "-");
  assert.equal(tp.formatSaturation(0.456), "0.46");
});

test("parseManualKeywords trims, deduplicates whitespace variants, and caps at 10", () => {
  const kws = tp.parseManualKeywords(
    "직장인 도시락, 직장인도시락, 저당 간식; 샐러드, 닭가슴살, 오트밀, 그릭요거트, 프로틴, 키토김밥, 포케, 두부면, 여분"
  );
  assert.equal(kws.length, 10);
  assert.deepEqual(kws.slice(0, 5), ["직장인 도시락", "저당 간식", "샐러드", "닭가슴살", "오트밀"]);
});

test("sortKeywordMetrics orders by score, volume, momentum, and low saturation", () => {
  const items = [
    {
      keyword: "A",
      opportunity_score: 60,
      naver_total_volume: 10000,
      naver_momentum_pct: 5,
      saturation_ratio: 2.5,
    },
    {
      keyword: "B",
      opportunity_score: 85,
      naver_total_volume: 3000,
      naver_momentum_pct: 40,
      google_momentum_pct: 60,
      saturation_ratio: 0.3,
    },
    {
      keyword: "C",
      opportunity_score: 70,
      naver_total_volume: null,
      saturation_ratio: null,
    },
  ];

  assert.deepEqual(
    tp.sortKeywordMetrics(items, "score").map((x) => x.keyword),
    ["B", "C", "A"]
  );
  assert.deepEqual(
    tp.sortKeywordMetrics(items, "volume").map((x) => x.keyword),
    ["A", "B", "C"]
  );
  assert.deepEqual(
    tp.sortKeywordMetrics(items, "momentum").map((x) => x.keyword),
    ["B", "A", "C"]
  );
  assert.deepEqual(
    tp.sortKeywordMetrics(items, "saturation").map((x) => x.keyword),
    ["B", "A", "C"]
  );
});

test("buildSvgChartModel builds overlay/naver/google series and respects hiddenKeywords", () => {
  const keywords = [
    {
      keyword: "말차라떼",
      is_primary: true,
      naver_trend: [
        { date: "2026-10-01", value: 30 },
        { date: "2026-10-08", value: 60 },
      ],
      google_trend: [
        { date: "2026-10-01", value: 20 },
        { date: "2026-10-15", value: 90 },
      ],
    },
  ];

  const overlay = tp.buildSvgChartModel(keywords, "overlay");
  assert.deepEqual(overlay.dates, ["2026-10-01", "2026-10-08", "2026-10-15"]);
  assert.equal(overlay.series.length, 2);
  assert.equal(overlay.series[0].source, "naver");
  assert.equal(overlay.series[0].dashed, false);
  assert.equal(overlay.series[1].source, "google");
  assert.equal(overlay.series[1].dashed, true);
  assert.ok(overlay.series[0].pathD.startsWith("M"));

  const naverOnly = tp.buildSvgChartModel(keywords, "naver", {
    hiddenKeywords: new Set(["말차라떼"]),
  });
  assert.equal(naverOnly.series.length, 1);
  assert.equal(naverOnly.series[0].hidden, true);

  // Supports up to 10 keywords in chart model
  const tenKeywords = Array.from({ length: 12 }, (_, i) => ({
    keyword: `키워드${i + 1}`,
    is_primary: i < 5,
    naver_trend: [{ date: "2026-10-01", value: 20 + i }],
  }));
  const tenModel = tp.buildSvgChartModel(tenKeywords, "naver");
  assert.equal(tenModel.series.length, 10);
});
