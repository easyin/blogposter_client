import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const sg = require("./scheduler-graph.js");

test("getCatalogByCategory returns the 3 Trigger/Serve/Action families with nodes", () => {
  const catalog = sg.getCatalogByCategory();
  assert.deepEqual(
    catalog.map((c) => c.category.id),
    ["trigger", "serve", "action"]
  );
  assert.deepEqual(
    catalog[0].nodes.map((n) => n.type),
    ["trigger_weekday", "trigger_interval"]
  );
  assert.deepEqual(
    catalog[1].nodes.map((n) => n.type),
    [
      "business",
      "prompt_topic",
      "prompt_queue",
      "trend_source",
      "confirmed_source",
      "confirmed_cardnews",
      "confirmed_shorts",
    ]
  );
  assert.deepEqual(
    catalog[2].nodes.map((n) => n.type),
    [
      "gen_blog",
      "gen_cardnews",
      "gen_shorts",
      "upload_sns",
      "upload_shorts",
      "upload_blog",
      "analyze_trend",
      "content_agent",
    ]
  );
});

test("canConnectPorts enforces matching port types and replaces existing input edge", () => {
  const g = {
    nodes: [
      sg.createNode("business", 0, 0, { business_id: "b1" }),
      sg.createNode("business", 0, 100, { business_id: "b2" }),
      sg.createNode("gen_blog", 300, 0),
    ],
    edges: [],
  };
  const [b1, b2, gb] = g.nodes;

  assert.equal(sg.canConnectPorts(g, b1.id, "business", gb.id, "business"), true);
  assert.equal(sg.canConnectPorts(g, b1.id, "business", gb.id, "exec"), false);
  assert.equal(sg.canConnectPorts(g, gb.id, "post", gb.id, "exec"), false);

  sg.addEdge(g, b1.id, "business", gb.id, "business");
  assert.equal(g.edges.length, 1);
  assert.equal(g.edges[0].fromNodeId, b1.id);

  // Connecting a second business node to the same input socket replaces the old edge
  sg.addEdge(g, b2.id, "business", gb.id, "business");
  assert.equal(g.edges.length, 1);
  assert.equal(g.edges[0].fromNodeId, b2.id);
});

test("all 4 workflow templates compile cleanly to expected ScheduleJob actions", () => {
  // 1. blog_auto -> generate_and_upload_blog using prompt_queue
  const g1 = sg.createTemplateGraph("blog_auto", "biz_cafe");
  g1.nodes.find((n) => n.type === "prompt_queue").data.queue = [
    { id: "q1", topic: "오늘의 원두", custom_prompt: "향 강조", completed: false },
  ];
  const r1 = sg.compileGraphToScheduleJob(g1, { name: "카페 자동 포스팅", enabled: true });
  assert.equal(r1.ok, true);
  assert.equal(r1.job.action, "generate_and_upload_blog");
  assert.equal(r1.job.business_id, "biz_cafe");
  assert.equal(r1.job.use_queue, true);
  assert.equal(r1.job.queue.length, 1);
  assert.equal(r1.job.timing.cadence, "weekdays");

  // 2. blog_only -> generate_blog using prompt_topic
  const g2 = sg.createTemplateGraph("blog_only");
  g2.nodes.find((n) => n.type === "prompt_topic").data.topic = "블로그 초안";
  const r2 = sg.compileGraphToScheduleJob(g2, { name: "초안 생성" });
  assert.equal(r2.ok, true);
  assert.equal(r2.job.action, "generate_blog");
  assert.equal(r2.job.use_queue, false);
  assert.equal(r2.job.topic, "블로그 초안");

  // 3. cardnews_auto -> generate_cardnews
  const g3 = sg.createTemplateGraph("cardnews_auto");
  g3.nodes.find((n) => n.type === "prompt_queue").data.queue = [
    { id: "q2", topic: "인스타툰 6컷", custom_prompt: "", completed: false },
  ];
  const r3 = sg.compileGraphToScheduleJob(g3, { name: "카드뉴스 자동" });
  assert.equal(r3.ok, true);
  assert.equal(r3.job.action, "generate_cardnews");

  // 4. confirmed_upload -> upload_confirmed_blog using trigger_interval
  const g4 = sg.createTemplateGraph("confirmed_upload", "biz_cafe");
  const r4 = sg.compileGraphToScheduleJob(g4, { name: "승인 글 업로드" });
  assert.equal(r4.ok, true);
  assert.equal(r4.job.action, "upload_confirmed_blog");
  assert.equal(r4.job.business_id, "biz_cafe");
  assert.equal(r4.job.timing.cadence, "interval_days");
});

test("template graphs leave vertical clearance below business nodes to avoid overlap", () => {
  for (const tpl of ["blog_auto", "blog_only", "cardnews_auto", "trend_blog_auto"]) {
    const g = sg.createTemplateGraph(tpl);
    const biz = g.nodes.find((n) => n.type === "business");
    const below = g.nodes.filter((n) => n.x === biz.x && n.y > biz.y);
    assert.ok(below.length > 0, `${tpl} should have a node stacked below business`);
    for (const n of below) {
      assert.ok(n.y - biz.y >= 320, `${tpl} clearance below business (${n.y - biz.y}) should be >= 320`);
    }
  }
});

test("compileGraphToScheduleJob catches disconnected nodes and reports nodeId", () => {
  const g = {
    nodes: [sg.createNode("trigger_weekday", 0, 0), sg.createNode("upload_blog", 300, 0)],
    edges: [],
  };
  sg.addEdge(g, g.nodes[0].id, "exec", g.nodes[1].id, "exec");

  const res = sg.compileGraphToScheduleJob(g, { name: "미완성" });
  assert.equal(res.ok, false);
  assert.equal(res.nodeId, g.nodes[1].id);

  // Symmetrical trigger -> confirmed_source without upload_blog reports confirmed_source nodeId
  const g2 = {
    nodes: [sg.createNode("trigger_interval", 0, 0), sg.createNode("confirmed_source", 300, 0)],
    edges: [],
  };
  sg.addEdge(g2, g2.nodes[0].id, "exec", g2.nodes[1].id, "exec");
  const res2 = sg.compileGraphToScheduleJob(g2, { name: "미완성2" });
  assert.equal(res2.ok, false);
  assert.equal(res2.nodeId, g2.nodes[1].id);
});

test("buildGraphFromScheduleJob converts legacy jobs and syncs runtime queue completion", () => {
  const legacy = {
    id: "job_legacy",
    name: "구버전",
    enabled: true,
    action: "generate_and_upload_blog",
    business_id: "biz1",
    preset_id: "p1",
    topic: "주제A",
    custom_prompt: "톤",
    use_queue: true,
    queue_loop: true,
    queue: [{ id: "q1", topic: "T1", custom_prompt: "", completed: false }],
    timing: {
      cadence: "interval_days",
      weekdays: [],
      interval_days: 2,
      time_mode: "random_range",
      fixed_time: "09:00",
      range_start: "10:00",
      range_end: "12:00",
    },
  };

  const built = sg.buildGraphFromScheduleJob(legacy);
  assert.ok(built.nodes.some((n) => n.type === "trigger_interval"));
  assert.ok(built.nodes.some((n) => n.type === "prompt_queue"));

  const compiled = sg.compileGraphToScheduleJob(built, { name: "변환됨" }, legacy);
  assert.equal(compiled.ok, true);
  assert.equal(compiled.job.action, "generate_and_upload_blog");
  assert.equal(compiled.job.timing.cadence, "interval_days");
  assert.equal(compiled.job.timing.interval_days, 2);
  assert.equal(compiled.job.timing.time_mode, "random_range");

  // Simulate background completion updating job.queue while job.graph is preserved
  compiled.job.queue[0].completed = true;
  const reloaded = sg.buildGraphFromScheduleJob(compiled.job);
  const pq = reloaded.nodes.find((n) => n.type === "prompt_queue");
  assert.equal(pq.data.queue[0].completed, true);
});

test("compileGraphToScheduleJob resolves defaultModel when node model is empty and keeps explicit model", () => {
  const g1 = sg.createTemplateGraph("blog_only");
  g1.nodes.find((n) => n.type === "prompt_topic").data.topic = "주제";
  const rDefault = sg.compileGraphToScheduleJob(g1, { name: "기본" });
  assert.equal(rDefault.ok, true);
  assert.equal(rDefault.job.blog_config.model, "gemini-helium-low");
  assert.equal(rDefault.job.blog_config.auto_image_dynamic, true);
  assert.equal(rDefault.job.blog_config.auto_image_count, 6);

  const rCustomGlobal = sg.compileGraphToScheduleJob(g1, {
    name: "전역",
    defaultModel: "gemini-4-carbon-low",
  });
  assert.equal(rCustomGlobal.ok, true);
  assert.equal(rCustomGlobal.job.blog_config.model, "gemini-4-carbon-low");

  g1.nodes.find((n) => n.type === "gen_blog").data.model = "gemini-4-neon-low";
  const rExplicit = sg.compileGraphToScheduleJob(g1, {
    name: "명시",
    defaultModel: "gemini-helium-low",
  });
  assert.equal(rExplicit.ok, true);
  assert.equal(rExplicit.job.blog_config.model, "gemini-4-neon-low");
});

test("upload_config.profile_id compiles and round-trips through buildGraphFromScheduleJob", () => {
  const g = sg.createTemplateGraph("confirmed_upload", "biz_cafe");
  const upNode = g.nodes.find((n) => n.type === "upload_blog");
  upNode.data.platform = "naver";
  upNode.data.profile_id = "acc_sub1";

  const compiled = sg.compileGraphToScheduleJob(g, { name: "서브계정 업로드" });
  assert.equal(compiled.ok, true);
  assert.equal(compiled.job.upload_config.profile_id, "acc_sub1");

  const rebuilt = sg.buildGraphFromScheduleJob(compiled.job);
  const rebuiltUp = rebuilt.nodes.find((n) => n.type === "upload_blog");
  assert.equal(rebuiltUp.data.profile_id, "acc_sub1");
});

test("trend_source node builds queue from report and compiles in sequential and single modes", () => {
  const sampleReport = {
    id: "trend_100",
    title: "직장인 점심 식단 트렌드",
    business_id: "biz_lunch",
    keywords: [
      {
        keyword: "직장인 도시락",
        naver_total_volume: 12400,
        naver_momentum_pct: 18.5,
        google_momentum_pct: 42.0,
        saturation_ratio: 0.45,
      },
    ],
    recommendations: [
      {
        id: "r1",
        title: "5분 완성 고단백 도시락 루틴",
        main_keyword: "직장인 도시락",
        sub_keywords: ["저당 식단", "다이어트"],
        format: "blog",
        custom_prompt: "2030 직장인 톤으로 작성",
      },
      {
        id: "r2",
        title: "편의점 점심 조합 TOP 5",
        main_keyword: "직장인 도시락",
        sub_keywords: ["편의점 식단"],
        format: "cardnews",
        custom_prompt: "짧고 임팩트 있게",
      },
    ],
  };

  const allQueue = sg.buildTrendQueueFromReport(sampleReport, {
    formatFilter: "all",
    includeTrendContext: true,
  });
  assert.equal(allQueue.length, 2);
  assert.ok(allQueue[0].custom_prompt.includes("2030 직장인 톤으로 작성"));
  assert.ok(allQueue[0].custom_prompt.includes("네이버 월간 검색량: 약 12,400회"));

  const blogOnlyQueue = sg.buildTrendQueueFromReport(sampleReport, {
    formatFilter: "blog",
    includeTrendContext: false,
  });
  assert.equal(blogOnlyQueue.length, 1);
  assert.equal(blogOnlyQueue[0].id, "r1");

  // Missing report_id returns validation error pointing to trend_source node
  const emptyGraph = sg.createTemplateGraph("trend_blog_auto", "biz_lunch");
  const trendNode = emptyGraph.nodes.find((n) => n.type === "trend_source");
  const missingReport = sg.compileGraphToScheduleJob(emptyGraph, { name: "미선택" });
  assert.equal(missingReport.ok, false);
  assert.equal(missingReport.nodeId, trendNode.id);

  // Sequential mode compiles with trend_report_id + queue
  trendNode.data.report_id = sampleReport.id;
  trendNode.data.report_title = sampleReport.title;
  trendNode.data.queue = allQueue;
  const seqRes = sg.compileGraphToScheduleJob(emptyGraph, { name: "트렌드 자동 블로그" });
  assert.equal(seqRes.ok, true);
  assert.equal(seqRes.job.action, "generate_and_upload_blog");
  assert.equal(seqRes.job.trend_report_id, "trend_100");
  assert.equal(seqRes.job.use_queue, true);
  assert.equal(seqRes.job.queue.length, 2);

  // Completion sync via buildGraphFromScheduleJob
  seqRes.job.queue[0].completed = true;
  const syncedGraph = sg.buildGraphFromScheduleJob(seqRes.job);
  const syncedTrend = syncedGraph.nodes.find((n) => n.type === "trend_source");
  assert.equal(syncedTrend.data.queue[0].completed, true);

  // Single mode compiles with use_queue=false and selected recommendation topic
  trendNode.data.serve_mode = "single";
  trendNode.data.selected_rec_id = "r2";
  const singleRes = sg.compileGraphToScheduleJob(emptyGraph, { name: "트렌드 단일 주제" });
  assert.equal(singleRes.ok, true);
  assert.equal(singleRes.job.use_queue, false);
  assert.equal(singleRes.job.topic, "편의점 점심 조합 TOP 5");
  assert.ok(singleRes.job.custom_prompt.includes("짧고 임팩트 있게"));
});

test("analyze_trend action node compiles standalone, chained to gen_blog, and with prompt_queue input", () => {
  // 1. Standalone template fails when prompt & manual_keywords are empty
  const gOnly = sg.createTemplateGraph("trend_analyze_only", "biz1");
  const atNode = gOnly.nodes.find((n) => n.type === "analyze_trend");
  const emptyErr = sg.compileGraphToScheduleJob(gOnly, { name: "빈 트렌드" });
  assert.equal(emptyErr.ok, false);
  assert.equal(emptyErr.nodeId, atNode.id);

  // Valid standalone analyze_trend
  atNode.data.prompt = "연남동 카페 신메뉴 트렌드 분석";
  atNode.data.manual_keywords = "연남동 카페, 말차라떼";
  atNode.data.range = "1m";
  const okOnly = sg.compileGraphToScheduleJob(gOnly, { name: "주간 트렌드 분석" });
  assert.equal(okOnly.ok, true);
  assert.equal(okOnly.job.action, "analyze_trend");
  assert.equal(okOnly.job.trend_config.enabled_before_gen, false);
  assert.equal(okOnly.job.trend_config.prompt, "연남동 카페 신메뉴 트렌드 분석");
  assert.deepEqual(okOnly.job.trend_config.manual_keywords, ["연남동 카페", "말차라떼"]);
  assert.equal(okOnly.job.trend_config.range, "1m");

  // Legacy/fallback rebuild for analyze_trend job
  const rebuilt = sg.buildGraphFromScheduleJob({ ...okOnly.job, graph: null });
  const rebuiltAt = rebuilt.nodes.find((n) => n.type === "analyze_trend");
  assert.ok(rebuiltAt);
  assert.equal(rebuiltAt.data.prompt, "연남동 카페 신메뉴 트렌드 분석");

  // 2. Chained trend_live_auto: Trigger -> analyze_trend -> gen_blog -> upload_blog
  const gLive = sg.createTemplateGraph("trend_live_auto", "biz1");
  const liveAt = gLive.nodes.find((n) => n.type === "analyze_trend");
  liveAt.data.prompt = "2030 직장인 식단 트렌드";
  const okLive = sg.compileGraphToScheduleJob(gLive, { name: "실시간 트렌드 자동발행" });
  assert.equal(okLive.ok, true);
  assert.equal(okLive.job.action, "generate_and_upload_blog");
  assert.equal(okLive.job.trend_config.enabled_before_gen, true);
  assert.equal(okLive.job.trend_config.prompt, "2030 직장인 식단 트렌드");

  // 3. External prompt_queue feeding analyze_trend without internal prompt
  const pq = sg.createNode("prompt_queue", 40, 500, {
    queue: [{ id: "pq1", topic: "강남 피부과 리프팅", custom_prompt: "", completed: false }],
  });
  liveAt.data.prompt = "";
  gLive.nodes.push(pq);
  sg.addEdge(gLive, pq.id, "prompt_data", liveAt.id, "prompt_data");
  const okExt = sg.compileGraphToScheduleJob(gLive, { name: "큐 기반 트렌드 발행" });
  assert.equal(okExt.ok, true);
  assert.equal(okExt.job.use_queue, true);
  assert.equal(okExt.job.queue.length, 1);
  assert.equal(okExt.job.trend_config.enabled_before_gen, true);
});

test("run_content_agent round-trips between schedule job and graph", () => {
  const job = {
    id: "job_agent_ag_123",
    name: "온담한의원 콘텐츠 총괄",
    enabled: true,
    action: "run_content_agent",
    agent_id: "ag_123",
    business_id: "biz_1",
    topic: "목디스크 관리",
    trigger_kind: "interval",
    interval_hours: 48,
    cron_expr: "0 10 * * *",
    weekdays: [1, 4],
    time_of_day: "10:00",
    headless: false,
    platform: "naver",
    visibility: "public",
    graph: null,
  };

  const graph = sg.buildGraphFromScheduleJob(job);
  const agentNode = graph.nodes.find((n) => n.type === "content_agent");
  assert.ok(agentNode);
  assert.equal(agentNode.data.agent_id, "ag_123");

  const compiled = sg.compileGraphToScheduleJob(graph, job);
  assert.equal(compiled.ok, true);
  assert.equal(compiled.job.action, "run_content_agent");
  assert.equal(compiled.job.agent_id, "ag_123");
  assert.equal(compiled.job.business_id, "biz_1");
});


test("shorts_auto, cardnews_sns_auto, and confirmed_cardnews_upload compile and round-trip cleanly", () => {
  // 1. Shorts auto workflow (Kie.ai exclusive)
  const gShorts = sg.createTemplateGraph("shorts_auto", "biz_s");
  const pqS = gShorts.nodes.find((n) => n.type === "prompt_queue");
  pqS.data.queue = [{ id: "qs1", topic: "말차라떼 쇼츠", custom_prompt: "", completed: false }];
  const shNode = gShorts.nodes.find((n) => n.type === "gen_shorts");
  shNode.data.model = "kling-3.0/video";
  shNode.data.resolution = "1080p";
  shNode.data.duration_sec = 5;
  shNode.data.scene_count = 2;

  const resShorts = sg.compileGraphToScheduleJob(gShorts, { name: "주간 쇼츠 생성" });
  assert.equal(resShorts.ok, true);
  assert.equal(resShorts.job.action, "generate_shorts");
  assert.equal(resShorts.job.shorts_config.model, "kling-3.0/video");
  assert.equal(resShorts.job.shorts_config.resolution, "1080p");
  assert.equal(resShorts.job.shorts_config.duration_sec, 5);
  assert.equal(resShorts.job.shorts_config.scene_count, 2);

  const rebuiltShorts = sg.buildGraphFromScheduleJob({ ...resShorts.job, graph: null });
  const rebuiltShNode = rebuiltShorts.nodes.find((n) => n.type === "gen_shorts");
  assert.ok(rebuiltShNode);
  assert.equal(rebuiltShNode.data.model, "kling-3.0/video");
  assert.equal(rebuiltShNode.data.resolution, "1080p");

  // 2. Card News + SNS Upload workflow with explicit multi-profile same-platform targets
  const gCnSns = sg.createTemplateGraph("cardnews_sns_auto", "biz_c");
  const pqC = gCnSns.nodes.find((n) => n.type === "prompt_queue");
  pqC.data.queue = [{ id: "qc1", topic: "성수동 카페 추천 5곳", custom_prompt: "", completed: false }];
  const snsNode = gCnSns.nodes.find((n) => n.type === "upload_sns");
  snsNode.data.targets = [
    { platform: "instagram", profile_id: "", target_url: "", visibility: "" },
    { platform: "instagram", profile_id: "prof_sub_ig", target_url: "", visibility: "" },
    { platform: "facebook", profile_id: "prof_fb", target_url: "https://www.facebook.com/mycafe", visibility: "" },
    { platform: "threads", profile_id: "", target_url: "", visibility: "" },
  ];

  const resCnSns = sg.compileGraphToScheduleJob(gCnSns, { name: "카드뉴스 멀티프로필 자동업로드" });
  assert.equal(resCnSns.ok, true);
  assert.equal(resCnSns.job.action, "generate_and_upload_cardnews");
  assert.deepEqual(resCnSns.job.sns_upload_config.platforms, ["instagram", "facebook", "threads"]);
  assert.equal(resCnSns.job.sns_upload_config.targets.length, 4);
  assert.equal(resCnSns.job.sns_upload_config.targets[1].profile_id, "prof_sub_ig");
  assert.equal(resCnSns.job.sns_upload_config.facebook_page_url, "https://www.facebook.com/mycafe");

  // Empty SNS target/platform list fails validation pointing to upload_sns node
  snsNode.data.targets = [];
  snsNode.data.platforms = [];
  const errEmptySns = sg.compileGraphToScheduleJob(gCnSns, { name: "플랫폼 미선택" });
  assert.equal(errEmptySns.ok, false);
  assert.equal(errEmptySns.nodeId, snsNode.id);

  // 3. Confirmed Card News -> SNS Upload workflow
  const gConfCn = sg.createTemplateGraph("confirmed_cardnews_upload", "biz_c");
  const confSns = gConfCn.nodes.find((n) => n.type === "upload_sns");
  confSns.data.targets = [
    { platform: "instagram", profile_id: "", target_url: "", visibility: "" },
    { platform: "threads", profile_id: "prof_th", target_url: "", visibility: "" },
  ];
  const resConfCn = sg.compileGraphToScheduleJob(gConfCn, { name: "승인 카드뉴스 순차발행" });
  assert.equal(resConfCn.ok, true);
  assert.equal(resConfCn.job.action, "upload_confirmed_cardnews");
  assert.deepEqual(resConfCn.job.sns_upload_config.platforms, ["instagram", "threads"]);
  assert.equal(resConfCn.job.sns_upload_config.targets[1].profile_id, "prof_th");

  const rebuiltConf = sg.buildGraphFromScheduleJob({ ...resConfCn.job, graph: null });
  assert.ok(rebuiltConf.nodes.some((n) => n.type === "confirmed_cardnews"));
  const rebuiltSns = rebuiltConf.nodes.find((n) => n.type === "upload_sns");
  assert.ok(rebuiltSns);
  assert.equal(rebuiltSns.data.targets.length, 2);
  assert.equal(rebuiltSns.data.targets[1].profile_id, "prof_th");
});

test("shorts_upload_auto and confirmed_shorts_upload compile 5-platform multi-profile targets and round-trip", () => {
  // 1. Shorts generate + 5-platform video upload with multi-profile YouTube
  const gShUp = sg.createTemplateGraph("shorts_upload_auto", "biz_v");
  const pqV = gShUp.nodes.find((n) => n.type === "prompt_queue");
  pqV.data.queue = [{ id: "qv1", topic: "성수동 말차라떼 9:16 쇼츠", custom_prompt: "", completed: false }];
  const upNode = gShUp.nodes.find((n) => n.type === "upload_shorts");
  upNode.data.targets = [
    { platform: "youtube", profile_id: "", target_url: "", visibility: "public" },
    { platform: "youtube", profile_id: "prof_yt_sub", target_url: "", visibility: "unlisted" },
    { platform: "tiktok", profile_id: "prof_tt", target_url: "", visibility: "" },
    { platform: "instagram", profile_id: "", target_url: "", visibility: "" },
    { platform: "threads", profile_id: "", target_url: "", visibility: "" },
    { platform: "naver_tv", profile_id: "prof_ntv", target_url: "", visibility: "" },
  ];

  const resShUp = sg.compileGraphToScheduleJob(gShUp, { name: "쇼츠 5개 플랫폼 자동발행" });
  assert.equal(resShUp.ok, true);
  assert.equal(resShUp.job.action, "generate_and_upload_shorts");
  assert.equal(resShUp.job.video_upload_config.targets.length, 6);
  assert.equal(resShUp.job.video_upload_config.targets[1].profile_id, "prof_yt_sub");
  assert.equal(resShUp.job.video_upload_config.targets[1].visibility, "unlisted");
  assert.equal(resShUp.job.video_upload_config.targets[5].platform, "naver_tv");

  const rebuiltShUp = sg.buildGraphFromScheduleJob({ ...resShUp.job, graph: null });
  const rebuiltUpNode = rebuiltShUp.nodes.find((n) => n.type === "upload_shorts");
  assert.ok(rebuiltUpNode);
  assert.equal(rebuiltUpNode.data.targets.length, 6);
  assert.equal(rebuiltUpNode.data.targets[1].profile_id, "prof_yt_sub");

  // Empty video targets fails validation pointing to upload_shorts node
  upNode.data.targets = [];
  const errEmptyVid = sg.compileGraphToScheduleJob(gShUp, { name: "영상 대상 없음" });
  assert.equal(errEmptyVid.ok, false);
  assert.equal(errEmptyVid.nodeId, upNode.id);

  // 2. Confirmed Shorts -> Video Upload workflow
  const gConfSh = sg.createTemplateGraph("confirmed_shorts_upload", "biz_v");
  const resConfSh = sg.compileGraphToScheduleJob(gConfSh, { name: "승인 쇼츠 순차 업로드" });
  assert.equal(resConfSh.ok, true);
  assert.equal(resConfSh.job.action, "upload_confirmed_shorts");
  assert.equal(resConfSh.job.use_queue, false);
  assert.equal(resConfSh.job.video_upload_config.targets[0].platform, "youtube");

  const rebuiltConfSh = sg.buildGraphFromScheduleJob({ ...resConfSh.job, graph: null });
  assert.ok(rebuiltConfSh.nodes.some((n) => n.type === "confirmed_shorts"));
  assert.ok(rebuiltConfSh.nodes.some((n) => n.type === "upload_shorts"));
});
