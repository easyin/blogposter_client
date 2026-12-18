import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const QualityPure = require("./quality.js");

test("formatMetricCount and computeEngagementRate handle valid, zero, and missing inputs", () => {
  assert.equal(QualityPure.formatMetricCount(null), "-");
  assert.equal(QualityPure.formatMetricCount(undefined), "-");
  assert.equal(QualityPure.formatMetricCount(12500), "12,500");

  assert.equal(QualityPure.computeEngagementRate(null), null);
  assert.equal(QualityPure.computeEngagementRate({ views: 0, likes: 10 }), null);
  assert.equal(
    QualityPure.computeEngagementRate({ views: 500, likes: 20, comments: 5, saves: 10, shares: 2 }),
    7.4
  );
});

test("formatElapsedDays, verdictMeta, and categoryLabel return expected Korean labels", () => {
  const now = 1_700_000_000_000;
  assert.equal(QualityPure.formatElapsedDays(null, now), "미상");
  assert.equal(QualityPure.formatElapsedDays(now - 3_600_000, now), "오늘");
  assert.equal(QualityPure.formatElapsedDays(now - 4 * 86_400_000, now), "4일 경과");

  assert.equal(QualityPure.verdictMeta("ask_conversion").pillClass, "pill-info");
  assert.equal(QualityPure.verdictMeta("unknown").label, "성과 수치 부족");
  assert.equal(QualityPure.categoryLabel("conversion_cta"), "문의전환·CTA");
  assert.equal(QualityPure.categoryLabel("weird"), "맞춤 지침");
});

test("filterAudits filters by channel, pending conversion, business, and query", () => {
  const audits = [
    {
      id: "1",
      channel: "blog",
      platform: "naver",
      business_id: "biz_1",
      title: "연남동 카페 후기",
      url: "https://blog.naver.com/a/1",
      conversion_feedback: { status: "unasked" },
      diagnosis: { verdict_code: "low_views", verdict_label: "노출·클릭 개선 필요" },
    },
    {
      id: "2",
      channel: "sns",
      platform: "instagram",
      business_id: "biz_2",
      title: "가을 신메뉴 릴스",
      url: "https://www.instagram.com/p/xyz/",
      conversion_feedback: { status: "pending" },
      diagnosis: { verdict_code: "ask_conversion", verdict_label: "문의전환 확인 필요" },
    },
  ];

  assert.equal(QualityPure.filterAudits(audits, { filter: "blog" }).length, 1);
  assert.equal(QualityPure.filterAudits(audits, { filter: "pending" })[0].id, "2");
  assert.equal(QualityPure.filterAudits(audits, { businessId: "biz_1" })[0].id, "1");
  assert.equal(QualityPure.filterAudits(audits, { query: "릴스" })[0].id, "2");
});

test("buildDirectivePromptLines scopes by business x channel, deduplicates, and caps at 8", () => {
  const directives = [
    { id: "d1", business_id: "biz_a", channel: "blog", category: "title_thumbnail", rule_text: "제목에 숫자 포함", active: true, updated_at: 10 },
    { id: "d2", business_id: "biz_a", channel: "blog", category: "title_thumbnail", rule_text: "제목에  숫자  포함", active: true, updated_at: 20 },
    { id: "d3", business_id: "biz_a", channel: "blog", category: "conversion_cta", rule_text: "비활성 지침", active: false, updated_at: 30 },
    { id: "d4", business_id: "biz_a", channel: "sns", category: "event_promo", rule_text: "SNS 전용 이벤트", active: true, updated_at: 40 },
    { id: "d5", business_id: null, channel: "blog", category: "custom", rule_text: "공통 지침", active: true, updated_at: 50 },
  ];
  for (let i = 0; i < 10; i++) {
    directives.push({
      id: `extra_${i}`,
      business_id: "biz_a",
      channel: "blog",
      category: "content_quality",
      rule_text: `품질 규칙 ${i}`,
      active: true,
      updated_at: 100 + i,
    });
  }

  const blogA = QualityPure.buildDirectivePromptLines(directives, "biz_a", "blog");
  assert.equal(blogA.length, 8);
  assert.equal(blogA[0], "[본문 품질] 품질 규칙 9");

  const snsA = QualityPure.buildDirectivePromptLines(directives, "biz_a", "sns");
  assert.deepEqual(snsA, ["[이벤트 기획] SNS 전용 이벤트"]);

  const commonBlog = QualityPure.buildDirectivePromptLines(directives, "", "blog");
  assert.deepEqual(commonBlog, ["[맞춤 지침] 공통 지침"]);
});

test("extractPublishedBlogCandidates ignores drafts and sorts newest uploads first", () => {
  const posts = [
    {
      id: "p1",
      title: "오래된 글",
      business_id: "b1",
      html: "<p>본문1</p>",
      uploads: [
        { platform: "naver", blog_name: "블로그1", post_url: "https://blog.naver.com/id/1", mode: "publish", uploaded_at: 100 },
        { platform: "tistory", blog_name: "티스1", post_url: "https://a.tistory.com/2", mode: "draft", uploaded_at: 999 },
      ],
    },
    {
      id: "p2",
      title: "최신 글",
      business_id: "b1",
      html: "<p>본문2</p>",
      uploads: [
        { platform: "tistory", blog_name: "티스1", post_url: "https://a.tistory.com/3", mode: "publish", uploaded_at: 500 },
      ],
    },
  ];

  const list = QualityPure.extractPublishedBlogCandidates(posts);
  assert.equal(list.length, 2);
  assert.equal(list[0].postId, "p2");
  assert.equal(list[1].postId, "p1");
});
