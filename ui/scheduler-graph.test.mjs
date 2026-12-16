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
    ["business", "prompt_topic", "prompt_queue", "confirmed_source"]
  );
  assert.deepEqual(
    catalog[2].nodes.map((n) => n.type),
    ["gen_blog", "gen_cardnews", "upload_blog"]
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
  assert.equal(rDefault.job.blog_config.model, "gemini-4-hydrogen-low");

  const rCustomGlobal = sg.compileGraphToScheduleJob(g1, {
    name: "전역",
    defaultModel: "gemini-4-carbon-low",
  });
  assert.equal(rCustomGlobal.ok, true);
  assert.equal(rCustomGlobal.job.blog_config.model, "gemini-4-carbon-low");

  g1.nodes.find((n) => n.type === "gen_blog").data.model = "gemini-4-neon-low";
  const rExplicit = sg.compileGraphToScheduleJob(g1, {
    name: "명시",
    defaultModel: "gemini-4-hydrogen-low",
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
