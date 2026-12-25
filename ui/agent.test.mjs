import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const pure = require(path.join(__dirname, "agent.js"));

test("agent.js parses cleanly and exports AgentPure helpers", () => {
  const src = fs.readFileSync(path.join(__dirname, "agent.js"), "utf8");
  assert.ok(src.includes("AgentPure"));
  assert.equal(typeof pure.formatToolLabel, "function");
  assert.equal(typeof pure.formatAutonomyLabel, "function");
  assert.equal(typeof pure.formatCountdown, "function");
  assert.equal(typeof pure.countOpenInbox, "function");
  assert.equal(typeof pure.filterInboxItems, "function");
  assert.equal(typeof pure.resolveDefaultAgentDraft, "function");
  assert.equal(typeof pure.summarizeTrackedCheckpoints, "function");
  assert.equal(typeof pure.sortAgentsForSidebar, "function");
});

test("agent UI uses inline Thinking bubble instead of separate progress box", () => {
  const html = fs.readFileSync(path.join(__dirname, "index.html"), "utf8");
  const js = fs.readFileSync(path.join(__dirname, "agent.js"), "utf8");
  assert.ok(!html.includes("agent-progress-card"));
  assert.ok(!js.includes("agent-progress-card"));
  assert.ok(js.includes("agent-thinking-bubble"));
  assert.ok(js.includes("Thinking..."));
});

test("formatToolLabel & formatAutonomyLabel format known keys and fallback gracefully", () => {
  assert.equal(pure.formatToolLabel("create_or_update_business"), "업체정보 등록 · 연결");
  assert.equal(pure.formatToolLabel("generate_cardnews"), "카드뉴스 제작");
  assert.equal(pure.formatToolLabel("generate_images"), "AI 이미지 생성");
  assert.equal(pure.formatToolLabel("manage_posts"), "블로그 글 관리");
  assert.equal(pure.formatToolLabel("manage_cardnews"), "카드뉴스 관리");
  assert.equal(pure.formatToolLabel("manage_scheduler"), "스케줄러 제어");
  assert.equal(pure.formatToolLabel("manage_businesses"), "업체 정보 관리");
  assert.equal(pure.formatToolLabel("manage_presets"), "작성 지침 프리셋");
  assert.equal(pure.formatToolLabel("manage_trends"), "트렌드 보관함 · 연동");
  assert.equal(pure.formatToolLabel("manage_quality"), "품질 진단 · 지침 관리");
  assert.equal(pure.formatToolLabel("manage_app_settings"), "앱 설정 · 로그인 점검");
  assert.equal(pure.formatToolLabel("navigate_app"), "화면 이동");
  assert.equal(pure.formatToolLabel("browse_url"), "웹페이지 확인");
  assert.equal(pure.formatToolLabel("custom_unknown_tool"), "custom_unknown_tool");

  assert.equal(pure.formatAutonomyLabel("approval"), "승인 후 발행");
  assert.equal(pure.formatAutonomyLabel("full_auto", { short: true }), "풀오토");
  assert.equal(pure.formatAutonomyLabel("draft_auto", { short: true }), "임시저장");
});

test("formatCountdown renders relative countdown labels across horizons", () => {
  const base = 1_700_000_000_000;
  assert.equal(pure.formatCountdown(0, base), "미정");
  assert.equal(pure.formatCountdown(base - 5_000, base), "곧 실행");
  assert.equal(pure.formatCountdown(base + 30 * 60_000, base), "30분 후");
  assert.equal(pure.formatCountdown(base + 3 * 3_600_000 + 15 * 60_000, base), "3시간 15분 후");
  assert.equal(pure.formatCountdown(base + 2 * 86_400_000 + 4 * 3_600_000, base), "2일 4시간 후");
});

test("countOpenInbox & filterInboxItems distinguish open vs closed inbox items", () => {
  const agent = {
    inbox: [
      { id: "1", status: "open", kind: "approval_publish", created_at: 10 },
      { id: "2", status: "done", kind: "cardnews_ready", created_at: 20 },
      { id: "3", status: "open", kind: "ask_conversion", created_at: 30 },
      { id: "4", status: "dismissed", kind: "need_views", created_at: 40 },
    ],
  };

  assert.equal(pure.countOpenInbox(agent), 2);
  assert.deepEqual(
    pure.filterInboxItems(agent.inbox).map((x) => x.id),
    ["3", "1"]
  );
  assert.deepEqual(
    pure.filterInboxItems(agent.inbox, { includeClosed: true }).map((x) => x.id),
    ["3", "1", "4", "2"]
  );
});

test("resolveDefaultAgentDraft builds both unbound and business-linked drafts", () => {
  const unbound = pure.resolveDefaultAgentDraft(null, { nowMs: 1_700_000_000_000 });
  assert.equal(unbound.business_id, "");
  assert.equal(unbound.name, "새 콘텐츠 에이전트");
  assert.equal(unbound.config.autonomy_mode, "approval");

  const linked = pure.resolveDefaultAgentDraft(
    { id: "biz_9", name: "온담한의원" },
    { brandVoice: "담백한 설명형", nowMs: 1_700_000_000_000 }
  );
  assert.equal(linked.business_id, "biz_9");
  assert.equal(linked.name, "온담한의원 총괄 에이전트");
  assert.equal(linked.config.brand_voice, "담백한 설명형");
  assert.equal(linked.config.cardnews_mode_id, "auto");
  assert.equal(linked.config.blog_image_dynamic, true);
  assert.equal(linked.config.blog_image_count, 6);
  assert.deepEqual(linked.config.audit_checkpoints_days, [3, 7]);
});

test("summarizeTrackedCheckpoints reports done vs due vs pending checkpoints", () => {
  const nowMs = 1_700_000_000_000;
  const summary = pure.summarizeTrackedCheckpoints(
    {
      published_at: nowMs - 4 * 86_400_000, // D+4
      checkpoints_days: [3, 7],
      audited_checkpoints: [3],
    },
    nowMs
  );
  assert.equal(summary.length, 2);
  assert.equal(summary[0].day, 3);
  assert.equal(summary[0].label, "D+3");
  assert.equal(summary[0].status, "done");
  assert.equal(summary[1].day, 7);
  assert.equal(summary[1].status, "pending");

  const dueSummary = pure.summarizeTrackedCheckpoints(
    {
      published_at: nowMs - 8 * 86_400_000, // D+8
      checkpoints_days: [3, 7],
      audited_checkpoints: [3],
    },
    nowMs
  );
  assert.equal(dueSummary[1].status, "due");
});

test("sortAgentsForSidebar prioritizes running, then open inbox, then updated_at", () => {
  const sorted = pure.sortAgentsForSidebar(
    [
      { id: "a", updated_at: 100, inbox: [] },
      { id: "b", updated_at: 50, inbox: [{ id: "i1", status: "open" }] },
      { id: "c", updated_at: 10, inbox: [] },
    ],
    "c"
  );
  assert.deepEqual(
    sorted.map((x) => x.id),
    ["c", "b", "a"]
  );
});


test("AgentPure supports Shorts and Card News SNS publishing tools and config defaults", () => {
  assert.equal(pure.formatToolLabel("generate_shorts"), "쇼츠 영상 생성 (Kie.ai)");
  assert.equal(pure.formatToolLabel("publish_shorts"), "쇼츠 영상 업로드");
  assert.equal(pure.formatToolLabel("manage_shorts"), "쇼츠 보관함 관리");
  assert.equal(pure.formatToolLabel("publish_cardnews"), "카드뉴스 SNS 업로드");
  assert.equal(pure.INBOX_KIND_META.shorts_publish_approval.label, "쇼츠 발행 승인");

  const draft = pure.resolveDefaultAgentDraft(
    { id: "biz_s", name: "성수카페" },
    {
      enableShorts: true,
      shortsModel: "veo-3-1",
      cardnewsPublishPlatforms: ["instagram", "facebook", "threads"],
      cardnewsPublishTargets: [
        { platform: "instagram", profile_id: null, target_url: null, visibility: null },
        { platform: "instagram", profile_id: "prof_sub", target_url: null, visibility: null },
      ],
      shortsPublishTargets: [
        { platform: "youtube", profile_id: null, target_url: null, visibility: "public" },
        { platform: "naver_tv", profile_id: "prof_ntv", target_url: null, visibility: null },
      ],
    }
  );
  assert.equal(draft.config.enable_shorts, true);
  assert.equal(draft.config.shorts_model, "veo-3-1");
  assert.equal(draft.config.shorts_resolution, "720p");
  assert.deepEqual(draft.config.cardnews_publish_platforms, ["instagram", "facebook", "threads"]);
  assert.equal(draft.config.cardnews_publish_targets.length, 2);
  assert.equal(draft.config.shorts_publish_targets.length, 2);
  assert.equal(draft.config.shorts_publish_targets[1].platform, "naver_tv");

  const draft1080 = pure.resolveDefaultAgentDraft(
    { id: "biz_s", name: "성수카페" },
    { shortsModel: "bytedance/seedance-2-6-flash", shortsResolution: "1080p" }
  );
  assert.equal(draft1080.config.shorts_resolution, "1080p");
});
