(function (root, factory) {
  const api = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = api;
  }
  if (root) {
    root.SchedulerGraph = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const PORT_TYPES = {
    exec: { label: "실행", color: "#6366f1" },
    business: { label: "업체·프리셋", color: "#10b981" },
    prompt_data: { label: "주제·큐", color: "#f59e0b" },
    post: { label: "블로그 글", color: "#3b82f6" },
    cardnews: { label: "카드뉴스", color: "#a855f7" },
    shorts: { label: "쇼츠 영상", color: "#ec4899" },
  };

  const NODE_CATEGORIES = [
    {
      id: "trigger",
      label: "Trigger Node",
      badge: "TRIGGER",
      description: "언제 워크플로우를 실행할지 결정",
      color: "#6366f1",
    },
    {
      id: "serve",
      label: "Serve Node",
      badge: "SERVE",
      description: "업체·프로필·주제·큐·승인 글 등 데이터 공급",
      color: "#10b981",
    },
    {
      id: "action",
      label: "Action Node",
      badge: "ACTION",
      description: "AI 생성 및 블로그 업로드 실행",
      color: "#3b82f6",
    },
  ];

  const NODE_DEFS = {
    // ---- Trigger Nodes ----
    trigger_weekday: {
      type: "trigger_weekday",
      category: "trigger",
      title: "요일 반복 트리거",
      shortLabel: "요일 트리거",
      description: "월~일 특정 요일 + 고정/랜덤 시각",
      icon: "📅",
      color: "#6366f1",
      width: 260,
      inputs: [],
      outputs: [{ id: "exec", label: "실행 신호", type: "exec" }],
      defaultData: () => ({
        cadence: "weekdays",
        weekdays: [1, 2, 3, 4, 5],
        time_mode: "fixed",
        fixed_time: "09:00",
        range_start: "09:00",
        range_end: "18:00",
      }),
    },
    trigger_interval: {
      type: "trigger_interval",
      category: "trigger",
      title: "N일 간격 트리거",
      shortLabel: "N일 간격",
      description: "며칠 간격 반복 + 고정/랜덤 시각",
      icon: "⏱️",
      color: "#6366f1",
      width: 256,
      inputs: [],
      outputs: [{ id: "exec", label: "실행 신호", type: "exec" }],
      defaultData: () => ({
        cadence: "interval_days",
        interval_days: 2,
        time_mode: "fixed",
        fixed_time: "09:00",
        range_start: "09:00",
        range_end: "18:00",
      }),
    },
    // Legacy alias kept hidden from catalog for backward compatibility
    trigger: {
      type: "trigger",
      category: "trigger",
      catalogHidden: true,
      title: "스케줄 트리거",
      shortLabel: "트리거",
      description: "요일 또는 N일 간격 트리거",
      icon: "⏰",
      color: "#6366f1",
      width: 256,
      inputs: [],
      outputs: [{ id: "exec", label: "실행 신호", type: "exec" }],
      defaultData: () => ({
        cadence: "weekdays",
        weekdays: [1, 2, 3, 4, 5],
        interval_days: 1,
        time_mode: "fixed",
        fixed_time: "09:00",
        range_start: "09:00",
        range_end: "18:00",
      }),
    },

    // ---- Serve Nodes ----
    business: {
      type: "business",
      category: "serve",
      title: "업체 · 브라우저 프로필",
      shortLabel: "업체·프로필",
      description: "업체 기초자료, 전용 Chrome 프로필 및 프리셋 공급",
      icon: "🏪",
      color: "#10b981",
      width: 252,
      inputs: [],
      outputs: [{ id: "business", label: "업체·프로필", type: "business" }],
      defaultData: () => ({
        business_id: "",
        preset_id: "",
      }),
    },
    prompt_topic: {
      type: "prompt_topic",
      category: "serve",
      title: "단일 주제 · 프롬프트",
      shortLabel: "단일 주제",
      description: "고정 주제와 커스텀 프롬프트 공급",
      icon: "📝",
      color: "#f59e0b",
      width: 266,
      inputs: [],
      outputs: [{ id: "prompt_data", label: "주제·프롬프트", type: "prompt_data" }],
      defaultData: () => ({
        use_queue: false,
        topic: "",
        custom_prompt: "",
      }),
    },
    prompt_queue: {
      type: "prompt_queue",
      category: "serve",
      title: "순차 데이터쌍 큐",
      shortLabel: "데이터쌍 큐",
      description: "회차마다 미완료 [주제|프롬프트] 1개씩 순차 공급",
      icon: "📋",
      color: "#f59e0b",
      width: 272,
      inputs: [],
      outputs: [{ id: "prompt_data", label: "순차 주제·큐", type: "prompt_data" }],
      defaultData: () => ({
        use_queue: true,
        queue_loop: false,
        topic: "",
        custom_prompt: "",
        queue: [],
      }),
    },
    trend_source: {
      type: "trend_source",
      category: "serve",
      title: "트렌드 분석 데이터",
      shortLabel: "트렌드 주제",
      description: "저장된 트렌드 분석 리포트의 추천 주제·수치 근거 공급",
      icon: "📈",
      color: "#0ea5e9",
      width: 284,
      inputs: [],
      outputs: [{ id: "prompt_data", label: "트렌드 주제·데이터", type: "prompt_data" }],
      defaultData: () => ({
        report_id: "",
        report_title: "",
        serve_mode: "sequential",
        format_filter: "all",
        selected_rec_id: "",
        include_trend_context: true,
        queue_loop: false,
        topic: "",
        custom_prompt: "",
        queue: [],
      }),
    },
    confirmed_source: {
      type: "confirmed_source",
      category: "serve",
      title: "승인(Confirm) 글 대기열",
      shortLabel: "승인 글",
      description: "보관함의 승인됨·미업로드 글 순차 공급(FIFO)",
      icon: "✅",
      color: "#14b8a6",
      width: 256,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체 필터", type: "business" },
      ],
      outputs: [{ id: "post", label: "승인 글(FIFO)", type: "post" }],
      defaultData: () => ({}),
    },
    confirmed_cardnews: {
      type: "confirmed_cardnews",
      category: "serve",
      title: "승인(Confirm) 카드뉴스 대기열",
      shortLabel: "승인 카드뉴스",
      description: "보관함의 승인됨·미업로드 카드뉴스 순차 공급(FIFO)",
      icon: "🎴",
      color: "#a855f7",
      width: 266,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체 필터", type: "business" },
      ],
      outputs: [{ id: "cardnews", label: "승인 카드뉴스(FIFO)", type: "cardnews" }],
      defaultData: () => ({}),
    },
    confirmed_shorts: {
      type: "confirmed_shorts",
      category: "serve",
      title: "승인(Confirm) 쇼츠 대기열",
      shortLabel: "승인 쇼츠",
      description: "보관함의 승인됨·미업로드 쇼츠 영상 순차 공급(FIFO)",
      icon: "🎞️",
      color: "#ec4899",
      width: 266,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체 필터", type: "business" },
      ],
      outputs: [{ id: "shorts", label: "승인 쇼츠(FIFO)", type: "shorts" }],
      defaultData: () => ({}),
    },

    // ---- Action Nodes ----
    gen_blog: {
      type: "gen_blog",
      category: "action",
      title: "블로그 글 생성",
      shortLabel: "블로그 생성",
      description: "AI 본문·이미지 생성 후 보관함 저장",
      icon: "✍️",
      color: "#3b82f6",
      width: 266,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체·프리셋", type: "business" },
        { id: "prompt_data", label: "주제·큐", type: "prompt_data" },
      ],
      outputs: [{ id: "post", label: "생성된 글", type: "post" }],
      defaultData: () => ({
        model: "",
        auto_image_count: "auto",
        auto_image_dynamic: true,
        image_provider: "deapi",
        image_ref_mode: "auto",
        auto_confirm: false,
      }),
    },
    gen_cardnews: {
      type: "gen_cardnews",
      category: "action",
      title: "카드뉴스 생성",
      shortLabel: "카드뉴스",
      description: "카드뉴스 스토리보드·슬라이드 이미지 생성",
      icon: "🎨",
      color: "#a855f7",
      width: 266,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체·프리셋", type: "business" },
        { id: "prompt_data", label: "주제·큐", type: "prompt_data" },
      ],
      outputs: [{ id: "cardnews", label: "생성된 카드뉴스", type: "cardnews" }],
      defaultData: () => ({
        mode_id: "info_card",
        spec_id: "ig_4_5",
        slide_count: 6,
        generate_images: true,
        image_provider: "deapi",
      }),
    },
    gen_shorts: {
      type: "gen_shorts",
      category: "action",
      title: "쇼츠 영상 생성 (Kie.ai)",
      shortLabel: "쇼츠 영상",
      description: "AI 쇼츠 기획 + Kie.ai 전용 9:16 영상 생성·보관",
      icon: "🎬",
      color: "#ec4899",
      width: 274,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체·프리셋", type: "business" },
        { id: "prompt_data", label: "주제·큐", type: "prompt_data" },
      ],
      outputs: [{ id: "shorts", label: "생성된 쇼츠", type: "shorts" }],
      defaultData: () => ({
        model: "bytedance/seedance-2-fast",
        resolution: "720p",
        aspect_ratio: "9:16",
        duration_sec: 8,
        scene_count: 1,
        with_audio: true,
      }),
    },
    upload_sns: {
      type: "upload_sns",
      category: "action",
      title: "SNS 카드뉴스 업로드",
      shortLabel: "SNS 업로드",
      description: "명시적 브라우저 프로필로 인스타그램·페이스북·쓰레드 멀티 계정 업로드",
      icon: "📱",
      color: "#f97316",
      width: 312,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체(프로필 기준)", type: "business" },
        { id: "cardnews", label: "업로드할 카드뉴스", type: "cardnews" },
      ],
      outputs: [],
      defaultData: () => ({
        platforms: ["instagram"],
        profile_id: "",
        facebook_page_url: "",
        targets: [{ platform: "instagram", profile_id: "", target_url: "", visibility: "" }],
      }),
    },
    upload_shorts: {
      type: "upload_shorts",
      category: "action",
      title: "쇼츠 영상 업로드 (5개 플랫폼)",
      shortLabel: "쇼츠 업로드",
      description: "명시적 브라우저 프로필로 유튜브·틱톡·인스타·쓰레드·네이버TV 업로드",
      icon: "📺",
      color: "#db2777",
      width: 316,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체(프로필 기준)", type: "business" },
        { id: "shorts", label: "업로드할 쇼츠", type: "shorts" },
      ],
      outputs: [],
      defaultData: () => ({
        targets: [{ platform: "youtube", profile_id: "", target_url: "", visibility: "public" }],
      }),
    },
    upload_blog: {
      type: "upload_blog",
      category: "action",
      title: "블로그 업로드",
      shortLabel: "업로드",
      description: "업체 전용 프로필로 네이버·티스토리 발행",
      icon: "🚀",
      color: "#f43f5e",
      width: 264,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "프로필(선택)", type: "business" },
        { id: "post", label: "업로드할 글", type: "post" },
      ],
      outputs: [],
      defaultData: () => ({
        platform: "naver",
        profile_id: "",
        blog_url: "",
        mode: "draft",
        visibility: "public",
        category: "",
      }),
    },
    analyze_trend: {
      type: "analyze_trend",
      category: "action",
      title: "트렌드 분석 실행",
      shortLabel: "트렌드 분석",
      description: "실시간 구글·네이버 트렌드 분석·저장 및 다운스트림 주제 공급",
      icon: "🔍",
      color: "#0ea5e9",
      width: 280,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체·프리셋", type: "business" },
        { id: "prompt_data", label: "분석 주제(선택)", type: "prompt_data" },
      ],
      outputs: [{ id: "prompt_data", label: "분석된 트렌드 주제", type: "prompt_data" }],
      defaultData: () => ({
        prompt: "",
        manual_keywords: "",
        range: "3m",
        geo: "KR",
        format_filter: "all",
        include_trend_context: true,
        model: "",
      }),
    },
    content_agent: {
      type: "content_agent",
      category: "action",
      title: "AI 총괄 에이전트",
      shortLabel: "AI 에이전트",
      description: "성과 점검·트렌드·블로그/카드뉴스·다음 스케줄까지 AI 에이전트가 총괄 실행",
      icon: "✦",
      color: "#8b5cf6",
      width: 280,
      inputs: [
        { id: "exec", label: "실행", type: "exec" },
        { id: "business", label: "업체(자동)", type: "business" },
      ],
      outputs: [],
      defaultData: () => ({
        agent_id: "",
        autonomy_mode: "approval",
        note: "",
      }),
    },
  };

  function getCatalogByCategory() {
    const allDefs = Object.values(NODE_DEFS).filter((d) => !d.catalogHidden);
    return NODE_CATEGORIES.map((category) => ({
      category,
      nodes: allDefs.filter((d) => d.category === category.id),
    }));
  }

  let uidCounter = 1;
  function nextId(prefix) {
    uidCounter = (uidCounter + 1) % 100000;
    return `${prefix}_${Date.now()}_${uidCounter}`;
  }

  function deepClone(val) {
    return JSON.parse(JSON.stringify(val));
  }

  function createNode(type, x = 80, y = 80, dataOverride = {}) {
    const def = NODE_DEFS[type];
    if (!def) throw new Error(`Unknown node type: ${type}`);
    return {
      id: nextId(`n_${type}`),
      type,
      x: Math.round(x),
      y: Math.round(y),
      collapsed: false,
      data: { ...def.defaultData(), ...(dataOverride || {}) },
    };
  }

  function findPortDef(node, portId, direction) {
    const def = NODE_DEFS[node?.type];
    if (!def) return null;
    const list = direction === "out" ? def.outputs : def.inputs;
    return list.find((p) => p.id === portId) || null;
  }

  function canConnectPorts(graph, fromNodeId, fromPortId, toNodeId, toPortId) {
    if (!graph || !Array.isArray(graph.nodes)) return false;
    if (!fromNodeId || !toNodeId || fromNodeId === toNodeId) return false;
    const fromNode = graph.nodes.find((n) => n.id === fromNodeId);
    const toNode = graph.nodes.find((n) => n.id === toNodeId);
    if (!fromNode || !toNode) return false;
    const outPort = findPortDef(fromNode, fromPortId, "out");
    const inPort = findPortDef(toNode, toPortId, "in");
    if (!outPort || !inPort) return false;
    return outPort.type === inPort.type;
  }

  function addEdge(graph, fromNodeId, fromPortId, toNodeId, toPortId) {
    if (!canConnectPorts(graph, fromNodeId, fromPortId, toNodeId, toPortId)) {
      return { added: false, edges: graph?.edges || [] };
    }
    const existing = graph.edges || [];
    const exactSame = existing.some(
      (e) =>
        e.fromNodeId === fromNodeId &&
        e.fromPortId === fromPortId &&
        e.toNodeId === toNodeId &&
        e.toPortId === toPortId
    );
    if (exactSame) {
      return { added: false, edges: existing };
    }
    // Single input wire per input socket (ComfyUI convention)
    const filtered = existing.filter(
      (e) => !(e.toNodeId === toNodeId && e.toPortId === toPortId)
    );
    filtered.push({
      id: nextId("e"),
      fromNodeId,
      fromPortId,
      toNodeId,
      toPortId,
    });
    graph.edges = filtered;
    return { added: true, edges: filtered };
  }

  function removeEdge(graph, edgeId) {
    if (!graph) return;
    graph.edges = (graph.edges || []).filter((e) => e.id !== edgeId);
  }

  function removeNode(graph, nodeId) {
    if (!graph) return;
    graph.nodes = (graph.nodes || []).filter((n) => n.id !== nodeId);
    graph.edges = (graph.edges || []).filter(
      (e) => e.fromNodeId !== nodeId && e.toNodeId !== nodeId
    );
  }

  function createTemplateGraph(templateId, defaultBusinessId = "") {
    const bizData = { business_id: defaultBusinessId || "", preset_id: "" };
    const graph = { nodes: [], edges: [] };

    if (templateId === "blog_only") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nPrompt = createNode("prompt_topic", 40, 670);
      const nGen = createNode("gen_blog", 390, 170);
      graph.nodes.push(nTrig, nBiz, nPrompt, nGen);
      addEdge(graph, nTrig.id, "exec", nGen.id, "exec");
      addEdge(graph, nBiz.id, "business", nGen.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nGen.id, "prompt_data");
      return graph;
    }

    if (templateId === "cardnews_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nPrompt = createNode("prompt_queue", 40, 670);
      const nCn = createNode("gen_cardnews", 390, 170);
      graph.nodes.push(nTrig, nBiz, nPrompt, nCn);
      addEdge(graph, nTrig.id, "exec", nCn.id, "exec");
      addEdge(graph, nBiz.id, "business", nCn.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nCn.id, "prompt_data");
      return graph;
    }

    if (templateId === "cardnews_sns_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nPrompt = createNode("prompt_queue", 40, 670);
      const nCn = createNode("gen_cardnews", 380, 160);
      const nSns = createNode("upload_sns", 720, 180);
      graph.nodes.push(nTrig, nBiz, nPrompt, nCn, nSns);
      addEdge(graph, nTrig.id, "exec", nCn.id, "exec");
      addEdge(graph, nBiz.id, "business", nCn.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nCn.id, "prompt_data");
      addEdge(graph, nCn.id, "cardnews", nSns.id, "cardnews");
      addEdge(graph, nBiz.id, "business", nSns.id, "business");
      return graph;
    }

    if (templateId === "confirmed_cardnews_upload") {
      const nTrig = createNode("trigger_interval", 40, 40, { interval_days: 1 });
      const nBiz = createNode("business", 40, 330, bizData);
      const nSrc = createNode("confirmed_cardnews", 380, 170);
      const nSns = createNode("upload_sns", 720, 170);
      graph.nodes.push(nTrig, nBiz, nSrc, nSns);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nSns.id, "business");
      addEdge(graph, nSrc.id, "cardnews", nSns.id, "cardnews");
      return graph;
    }

    if (templateId === "shorts_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nPrompt = createNode("prompt_queue", 40, 670);
      const nSh = createNode("gen_shorts", 390, 170);
      graph.nodes.push(nTrig, nBiz, nPrompt, nSh);
      addEdge(graph, nTrig.id, "exec", nSh.id, "exec");
      addEdge(graph, nBiz.id, "business", nSh.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nSh.id, "prompt_data");
      return graph;
    }

    if (templateId === "shorts_upload_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nPrompt = createNode("prompt_queue", 40, 670);
      const nSh = createNode("gen_shorts", 380, 160);
      const nUp = createNode("upload_shorts", 720, 180);
      graph.nodes.push(nTrig, nBiz, nPrompt, nSh, nUp);
      addEdge(graph, nTrig.id, "exec", nSh.id, "exec");
      addEdge(graph, nBiz.id, "business", nSh.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nSh.id, "prompt_data");
      addEdge(graph, nSh.id, "shorts", nUp.id, "shorts");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      return graph;
    }

    if (templateId === "confirmed_shorts_upload") {
      const nTrig = createNode("trigger_interval", 40, 40, { interval_days: 1 });
      const nBiz = createNode("business", 40, 330, bizData);
      const nSrc = createNode("confirmed_shorts", 380, 170);
      const nUp = createNode("upload_shorts", 720, 170);
      graph.nodes.push(nTrig, nBiz, nSrc, nUp);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      addEdge(graph, nSrc.id, "shorts", nUp.id, "shorts");
      return graph;
    }

    if (templateId === "confirmed_upload") {
      const nTrig = createNode("trigger_interval", 40, 40, { interval_days: 1 });
      const nBiz = createNode("business", 40, 330, bizData);
      const nSrc = createNode("confirmed_source", 380, 170);
      const nUp = createNode("upload_blog", 720, 170);
      graph.nodes.push(nTrig, nBiz, nSrc, nUp);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      addEdge(graph, nSrc.id, "post", nUp.id, "post");
      return graph;
    }

    if (templateId === "trend_blog_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nTrend = createNode("trend_source", 40, 670);
      const nGen = createNode("gen_blog", 380, 160);
      const nUp = createNode("upload_blog", 720, 180);
      graph.nodes.push(nTrig, nBiz, nTrend, nGen, nUp);
      addEdge(graph, nTrig.id, "exec", nGen.id, "exec");
      addEdge(graph, nBiz.id, "business", nGen.id, "business");
      addEdge(graph, nTrend.id, "prompt_data", nGen.id, "prompt_data");
      addEdge(graph, nGen.id, "post", nUp.id, "post");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      return graph;
    }

    if (templateId === "trend_analyze_only") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nAnalyze = createNode("analyze_trend", 390, 140);
      graph.nodes.push(nTrig, nBiz, nAnalyze);
      addEdge(graph, nTrig.id, "exec", nAnalyze.id, "exec");
      addEdge(graph, nBiz.id, "business", nAnalyze.id, "business");
      return graph;
    }

    if (templateId === "trend_live_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 330, bizData);
      const nAnalyze = createNode("analyze_trend", 360, 140);
      const nGen = createNode("gen_blog", 710, 160);
      const nUp = createNode("upload_blog", 1040, 180);
      graph.nodes.push(nTrig, nBiz, nAnalyze, nGen, nUp);
      addEdge(graph, nTrig.id, "exec", nAnalyze.id, "exec");
      addEdge(graph, nBiz.id, "business", nAnalyze.id, "business");
      addEdge(graph, nAnalyze.id, "prompt_data", nGen.id, "prompt_data");
      addEdge(graph, nBiz.id, "business", nGen.id, "business");
      addEdge(graph, nGen.id, "post", nUp.id, "post");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      return graph;
    }

    // Default: "blog_auto" (generate + upload)
    const nTrig = createNode("trigger_weekday", 40, 40);
    const nBiz = createNode("business", 40, 330, bizData);
    const nPrompt = createNode("prompt_queue", 40, 670);
    const nGen = createNode("gen_blog", 380, 160);
    const nUp = createNode("upload_blog", 720, 180);
    graph.nodes.push(nTrig, nBiz, nPrompt, nGen, nUp);
    addEdge(graph, nTrig.id, "exec", nGen.id, "exec");
    addEdge(graph, nBiz.id, "business", nGen.id, "business");
    addEdge(graph, nPrompt.id, "prompt_data", nGen.id, "prompt_data");
    addEdge(graph, nGen.id, "post", nUp.id, "post");
    addEdge(graph, nBiz.id, "business", nUp.id, "business");
    return graph;
  }

  function isTriggerNode(node) {
    return NODE_DEFS[node?.type]?.category === "trigger";
  }

  function isPromptNode(node) {
    return (
      node?.type === "prompt_queue" ||
      node?.type === "prompt_topic" ||
      node?.type === "trend_source"
    );
  }

  function buildTrendQueueFromReport(
    report,
    { formatFilter = "all", includeTrendContext = true, existingQueue = [] } = {}
  ) {
    if (!report || !Array.isArray(report.recommendations)) return [];
    const filter = String(formatFilter || "all").trim().toLowerCase();
    const prevById = new Map();
    for (const prev of existingQueue || []) {
      if (prev && prev.id) prevById.set(prev.id, prev);
    }

    const kwLookup = new Map();
    for (const k of report.keywords || []) {
      if (k && k.keyword) kwLookup.set(String(k.keyword).trim().toLowerCase(), k);
    }

    return report.recommendations
      .filter((rec) => {
        if (!rec || !String(rec.title || "").trim()) return false;
        if (filter === "blog") return rec.format === "blog" || rec.format === "both";
        if (filter === "cardnews") return rec.format === "cardnews" || rec.format === "both";
        return true;
      })
      .map((rec, idx) => {
        const id = rec.id || `trend_item_${idx + 1}`;
        const prev = prevById.get(id);
        const parts = [];
        const base = String(rec.custom_prompt || "").trim();
        if (base) {
          parts.push(base);
        } else {
          if (rec.angle) parts.push(`콘텐츠 공략 각도: ${String(rec.angle).trim()}`);
          if (Array.isArray(rec.outline) && rec.outline.length > 0) {
            parts.push(`핵심 목차: ${rec.outline.join(" / ")}`);
          }
        }
        if (includeTrendContext) {
          const ctx = [`메인 키워드: ${rec.main_keyword || rec.title}`];
          if (Array.isArray(rec.sub_keywords) && rec.sub_keywords.length > 0) {
            ctx.push(`서브 키워드: ${rec.sub_keywords.join(", ")}`);
          }
          const metric = kwLookup.get(String(rec.main_keyword || "").trim().toLowerCase());
          if (metric) {
            if (typeof metric.naver_total_volume === "number") {
              ctx.push(`네이버 월간 검색량: 약 ${metric.naver_total_volume.toLocaleString()}회`);
            }
            if (typeof metric.google_momentum_pct === "number") {
              const sign = metric.google_momentum_pct >= 0 ? "+" : "";
              ctx.push(`구글 추세 변화: ${sign}${metric.google_momentum_pct}%`);
            }
            if (typeof metric.naver_momentum_pct === "number") {
              const sign = metric.naver_momentum_pct >= 0 ? "+" : "";
              ctx.push(`네이버 추세 변화: ${sign}${metric.naver_momentum_pct}%`);
            }
            if (typeof metric.saturation_ratio === "number") {
              ctx.push(`블로그 포화도: ${metric.saturation_ratio.toFixed(2)}`);
            }
          } else if (Array.isArray(rec.data_badges) && rec.data_badges.length > 0) {
            ctx.push(`근거 지표: ${rec.data_badges.join(" · ")}`);
          }
          parts.push(`[트렌드 분석 근거]\n${ctx.join("\n")}`);
        }
        return {
          id,
          topic: String(rec.title || "").trim(),
          custom_prompt: parts.join("\n\n"),
          business_id: report.business_id || null,
          preset_id: null,
          completed: Boolean(prev?.completed),
          completed_at: prev?.completed_at || null,
          last_result: prev?.last_result || null,
        };
      });
  }

  const CARDNEWS_SNS_PLATFORMS = new Set(["instagram", "facebook", "threads"]);
  const VIDEO_SNS_PLATFORMS = new Set(["youtube", "tiktok", "instagram", "threads", "naver_tv"]);

  function normalizeUploadTargets(rawTargets, allowedSet, { forJob = false } = {}) {
    const out = [];
    const seen = new Set();
    for (const item of Array.isArray(rawTargets) ? rawTargets : []) {
      if (!item || typeof item !== "object") continue;
      const plat = String(item.platform || "").trim().toLowerCase();
      if (!allowedSet.has(plat)) continue;
      const prof = String(item.profile_id || "").trim();
      const targetUrl = String(item.target_url || "").trim();
      const vis = String(item.visibility || "").trim();
      const key = `${plat}::${prof}::${targetUrl.toLowerCase()}`;
      if (seen.has(key)) continue;
      seen.add(key);
      if (forJob) {
        out.push({
          platform: plat,
          profile_id: prof || null,
          target_url: targetUrl || null,
          visibility: vis || null,
        });
      } else {
        out.push({
          platform: plat,
          profile_id: prof,
          target_url: targetUrl,
          visibility: vis,
        });
      }
    }
    return out;
  }

  function hydrateSnsUploadNodeData(cfg) {
    const rawTargets = Array.isArray(cfg?.targets) ? cfg.targets : [];
    const normTargets = normalizeUploadTargets(rawTargets, CARDNEWS_SNS_PLATFORMS);
    const platforms =
      Array.isArray(cfg?.platforms) && cfg.platforms.length
        ? [...cfg.platforms]
        : normTargets.length > 0
          ? Array.from(new Set(normTargets.map((t) => t.platform)))
          : ["instagram"];
    const fallbackTargets =
      normTargets.length > 0
        ? normTargets
        : platforms
            .filter((p) => CARDNEWS_SNS_PLATFORMS.has(String(p || "").toLowerCase()))
            .map((p) => ({
              platform: String(p).toLowerCase(),
              profile_id: String(cfg?.profile_ids?.[p] || cfg?.profile_id || "").trim(),
              target_url: String(p).toLowerCase() === "facebook" ? String(cfg?.facebook_page_url || "").trim() : "",
              visibility: "",
            }));
    return {
      platforms,
      profile_id: cfg?.profile_id || "",
      facebook_page_url: cfg?.facebook_page_url || "",
      targets:
        fallbackTargets.length > 0
          ? fallbackTargets
          : [{ platform: "instagram", profile_id: "", target_url: "", visibility: "" }],
    };
  }

  function hydrateVideoUploadNodeData(cfg) {
    const normTargets = normalizeUploadTargets(cfg?.targets, VIDEO_SNS_PLATFORMS);
    return {
      targets:
        normTargets.length > 0
          ? normTargets
          : [{ platform: "youtube", profile_id: "", target_url: "", visibility: "public" }],
    };
  }

  function buildGraphFromScheduleJob(job) {
    if (!job) return createTemplateGraph("blog_auto");

    if (
      job.graph &&
      typeof job.graph === "object" &&
      Array.isArray(job.graph.nodes) &&
      Array.isArray(job.graph.edges) &&
      job.graph.nodes.length > 0
    ) {
      const cloned = deepClone(job.graph);
      const pqNode = cloned.nodes.find(
        (n) => n.type === "prompt_queue" || n.type === "trend_source"
      );
      if (pqNode && Array.isArray(job.queue)) {
        pqNode.data = pqNode.data || {};
        pqNode.data.queue = deepClone(job.queue);
      }
      return cloned;
    }

    const graph = { nodes: [], edges: [] };
    const trigType =
      job.timing?.cadence === "interval_days" ? "trigger_interval" : "trigger_weekday";
    const trigData =
      trigType === "trigger_interval"
        ? {
            cadence: "interval_days",
            interval_days: job.timing?.interval_days || 1,
            time_mode: job.timing?.time_mode || "fixed",
            fixed_time: job.timing?.fixed_time || "09:00",
            range_start: job.timing?.range_start || "09:00",
            range_end: job.timing?.range_end || "18:00",
          }
        : {
            cadence: "weekdays",
            weekdays: Array.isArray(job.timing?.weekdays)
              ? [...job.timing.weekdays]
              : [1, 2, 3, 4, 5],
            time_mode: job.timing?.time_mode || "fixed",
            fixed_time: job.timing?.fixed_time || "09:00",
            range_start: job.timing?.range_start || "09:00",
            range_end: job.timing?.range_end || "18:00",
          };

    const nTrig = createNode(trigType, 40, 40, trigData);
    const nBiz = createNode("business", 40, 330, {
      business_id: job.business_id || "",
      preset_id: job.preset_id || "",
    });
    graph.nodes.push(nTrig, nBiz);

    if (job.action === "upload_confirmed_blog") {
      const nSrc = createNode("confirmed_source", 380, 170);
      const nUp = createNode("upload_blog", 720, 170, {
        platform: job.upload_config?.platform || "naver",
        profile_id: job.upload_config?.profile_id || "",
        blog_url: job.upload_config?.blog_url || "",
        mode: job.upload_config?.mode || "draft",
        visibility: job.upload_config?.visibility || "public",
        category: job.upload_config?.category || "",
      });
      graph.nodes.push(nSrc, nUp);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      addEdge(graph, nSrc.id, "post", nUp.id, "post");
      return graph;
    }

    if (job.action === "upload_confirmed_cardnews") {
      const nSrc = createNode("confirmed_cardnews", 380, 170);
      const nSns = createNode("upload_sns", 720, 170, hydrateSnsUploadNodeData(job.sns_upload_config));
      graph.nodes.push(nSrc, nSns);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nSns.id, "business");
      addEdge(graph, nSrc.id, "cardnews", nSns.id, "cardnews");
      return graph;
    }

    if (job.action === "upload_confirmed_shorts") {
      const nSrc = createNode("confirmed_shorts", 380, 170);
      const nUp = createNode("upload_shorts", 720, 170, hydrateVideoUploadNodeData(job.video_upload_config));
      graph.nodes.push(nSrc, nUp);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      addEdge(graph, nSrc.id, "shorts", nUp.id, "shorts");
      return graph;
    }

    if (job.action === "run_content_agent") {
      const nAgent = createNode("content_agent", 380, 140, {
        agent_id: job.agent_id || (job.id?.startsWith("sched_agent_") ? job.id.slice("sched_agent_".length) : ""),
        autonomy_mode: "approval",
        note: job.last_message || "",
      });
      graph.nodes.push(nAgent);
      addEdge(graph, nTrig.id, "exec", nAgent.id, "exec");
      addEdge(graph, nBiz.id, "business", nAgent.id, "business");
      return graph;
    }

    if (job.action === "analyze_trend") {
      const nAnalyze = createNode("analyze_trend", 380, 140, {
        prompt: job.trend_config?.prompt || job.topic || "",
        manual_keywords: Array.isArray(job.trend_config?.manual_keywords)
          ? job.trend_config.manual_keywords.join(", ")
          : "",
        range: job.trend_config?.range || "3m",
        geo: job.trend_config?.geo || "KR",
        format_filter: job.trend_config?.format_filter || "all",
        include_trend_context: job.trend_config?.include_trend_context !== false,
        model: job.trend_config?.model || "",
      });
      graph.nodes.push(nAnalyze);
      addEdge(graph, nTrig.id, "exec", nAnalyze.id, "exec");
      addEdge(graph, nBiz.id, "business", nAnalyze.id, "business");
      return graph;
    }

    const promptType = job.use_queue ? "prompt_queue" : "prompt_topic";
    const nPrompt = createNode(
      promptType,
      40,
      670,
      job.use_queue
        ? {
            use_queue: true,
            queue_loop: Boolean(job.queue_loop),
            topic: job.topic || "",
            custom_prompt: job.custom_prompt || "",
            queue: Array.isArray(job.queue) ? deepClone(job.queue) : [],
          }
        : {
            use_queue: false,
            topic: job.topic || "",
            custom_prompt: job.custom_prompt || "",
          }
    );
    graph.nodes.push(nPrompt);

    if (job.action === "generate_cardnews" || job.action === "generate_and_upload_cardnews") {
      const nCn = createNode("gen_cardnews", 380, 170, {
        mode_id: job.cardnews_config?.mode_id || "info_card",
        spec_id: job.cardnews_config?.spec_id || "ig_4_5",
        slide_count: job.cardnews_config?.slide_count || 6,
        generate_images: job.cardnews_config?.generate_images !== false,
        image_provider: job.cardnews_config?.image_provider && job.cardnews_config.image_provider !== "antigravity" ? job.cardnews_config.image_provider : "deapi",
      });
      graph.nodes.push(nCn);
      addEdge(graph, nTrig.id, "exec", nCn.id, "exec");
      addEdge(graph, nBiz.id, "business", nCn.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nCn.id, "prompt_data");
      if (job.action === "generate_and_upload_cardnews") {
        const nSns = createNode("upload_sns", 720, 180, hydrateSnsUploadNodeData(job.sns_upload_config));
        graph.nodes.push(nSns);
        addEdge(graph, nCn.id, "cardnews", nSns.id, "cardnews");
        addEdge(graph, nBiz.id, "business", nSns.id, "business");
      }
      return graph;
    }

    if (job.action === "generate_shorts" || job.action === "generate_and_upload_shorts") {
      const nSh = createNode("gen_shorts", 390, 170, {
        model: job.shorts_config?.model || "bytedance/seedance-2-fast",
        resolution: job.shorts_config?.resolution || "720p",
        aspect_ratio: job.shorts_config?.aspect_ratio || "9:16",
        duration_sec: job.shorts_config?.duration_sec || 8,
        scene_count: job.shorts_config?.scene_count || 1,
        with_audio: job.shorts_config?.with_audio !== false,
      });
      graph.nodes.push(nSh);
      addEdge(graph, nTrig.id, "exec", nSh.id, "exec");
      addEdge(graph, nBiz.id, "business", nSh.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nSh.id, "prompt_data");
      if (job.action === "generate_and_upload_shorts") {
        const nUp = createNode("upload_shorts", 720, 180, hydrateVideoUploadNodeData(job.video_upload_config));
        graph.nodes.push(nUp);
        addEdge(graph, nSh.id, "shorts", nUp.id, "shorts");
        addEdge(graph, nBiz.id, "business", nUp.id, "business");
      }
      return graph;
    }

    const nGen = createNode("gen_blog", 380, 160, {
      model: job.blog_config?.model || "",
      auto_image_count: job.blog_config?.auto_image_dynamic
        ? "auto"
        : (job.blog_config?.auto_image_count ?? 6),
      auto_image_dynamic: Boolean(job.blog_config?.auto_image_dynamic),
      image_provider: job.blog_config?.image_provider && job.blog_config.image_provider !== "antigravity" ? job.blog_config.image_provider : "deapi",
      image_ref_mode: job.blog_config?.image_ref_mode || "auto",
      auto_confirm: Boolean(job.blog_config?.auto_confirm),
    });
    graph.nodes.push(nGen);
    addEdge(graph, nTrig.id, "exec", nGen.id, "exec");
    addEdge(graph, nBiz.id, "business", nGen.id, "business");
    addEdge(graph, nPrompt.id, "prompt_data", nGen.id, "prompt_data");

    if (job.action === "generate_and_upload_blog") {
      const nUp = createNode("upload_blog", 720, 180, {
        platform: job.upload_config?.platform || "naver",
        profile_id: job.upload_config?.profile_id || "",
        blog_url: job.upload_config?.blog_url || "",
        mode: job.upload_config?.mode || "draft",
        visibility: job.upload_config?.visibility || "public",
        category: job.upload_config?.category || "",
      });
      graph.nodes.push(nUp);
      addEdge(graph, nGen.id, "post", nUp.id, "post");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
    }

    return graph;
  }

  function findInputSourceNode(graph, toNodeId, toPortId) {
    const edge = (graph.edges || []).find(
      (e) => e.toNodeId === toNodeId && e.toPortId === toPortId
    );
    if (!edge) return null;
    return (graph.nodes || []).find((n) => n.id === edge.fromNodeId) || null;
  }

  function findDownstreamNodes(graph, fromNodeId, fromPortId) {
    const edges = (graph.edges || []).filter(
      (e) => e.fromNodeId === fromNodeId && (!fromPortId || e.fromPortId === fromPortId)
    );
    return edges
      .map((e) => (graph.nodes || []).find((n) => n.id === e.toNodeId))
      .filter(Boolean);
  }

  function compileGraphToScheduleJob(graph, meta = {}, existingJob = null) {
    const nodes = graph?.nodes || [];
    const edges = graph?.edges || [];
    const name = String(meta.name || "").trim();
    const enabled = meta.enabled !== false;

    const fail = (error, nodeId = null) => ({ ok: false, error, nodeId });

    const triggers = nodes.filter(isTriggerNode);
    if (triggers.length === 0) {
      return fail("Trigger Node(요일 또는 N일 간격 트리거)를 1개 추가해 주세요.");
    }
    if (triggers.length > 1) {
      return fail("Trigger Node는 워크플로우당 1개만 둘 수 있습니다.", triggers[1].id);
    }
    const triggerNode = triggers[0];
    const trigData = triggerNode.data || {};
    const cadence =
      triggerNode.type === "trigger_interval"
        ? "interval_days"
        : triggerNode.type === "trigger_weekday"
          ? "weekdays"
          : trigData.cadence === "interval_days"
            ? "interval_days"
            : "weekdays";

    const weekdays = Array.isArray(trigData.weekdays)
      ? trigData.weekdays.map((n) => parseInt(n, 10)).filter((n) => n >= 1 && n <= 7)
      : [];
    if (cadence === "weekdays" && weekdays.length === 0) {
      return fail("요일 반복 트리거에서 실행 요일을 1개 이상 선택해 주세요.", triggerNode.id);
    }

    const execTargets = findDownstreamNodes(graph, triggerNode.id, "exec");
    if (execTargets.length === 0) {
      return fail(
        "트리거의 '실행 신호'를 Action Node의 '실행' 포트에 연결해 주세요.",
        triggerNode.id
      );
    }

    let action = null;
    let genBlogNode = null;
    let genCnNode = null;
    let genShortsNode = null;
    let confirmedNode = null;
    let confirmedCnNode = null;
    let confirmedShortsNode = null;
    let uploadNode = null;
    let uploadSnsNode = null;
    let uploadShortsNode = null;
    let analyzeTrendNode = null;
    let contentAgentNode = null;
    let trendBeforeGen = false;

    const directAgent = execTargets.find((n) => n.type === "content_agent");
    const directTrend = execTargets.find((n) => n.type === "analyze_trend");
    const directCn = execTargets.find((n) => n.type === "gen_cardnews");
    const directShorts = execTargets.find((n) => n.type === "gen_shorts");
    const directBlog = execTargets.find((n) => n.type === "gen_blog");
    const directConfirmed = execTargets.find((n) => n.type === "confirmed_source");
    const directConfirmedCn = execTargets.find((n) => n.type === "confirmed_cardnews");
    const directConfirmedShorts = execTargets.find((n) => n.type === "confirmed_shorts");
    const directUpload = execTargets.find((n) => n.type === "upload_blog");
    const directUploadSns = execTargets.find((n) => n.type === "upload_sns");
    const directUploadShorts = execTargets.find((n) => n.type === "upload_shorts");

    if (directAgent) {
      contentAgentNode = directAgent;
      action = "run_content_agent";
    } else if (directTrend) {
      analyzeTrendNode = directTrend;
      const trendOutTargets = findDownstreamNodes(graph, analyzeTrendNode.id, "prompt_data");
      const linkedBlog = trendOutTargets.find((n) => n.type === "gen_blog");
      const linkedCn = trendOutTargets.find((n) => n.type === "gen_cardnews");
      const linkedShorts = trendOutTargets.find((n) => n.type === "gen_shorts");
      if (linkedBlog) {
        genBlogNode = linkedBlog;
        trendBeforeGen = true;
        const postOutTargets = findDownstreamNodes(graph, genBlogNode.id, "post");
        const linkedUpload = postOutTargets.find((n) => n.type === "upload_blog");
        if (linkedUpload) {
          uploadNode = linkedUpload;
          action = "generate_and_upload_blog";
        } else {
          action = "generate_blog";
        }
      } else if (linkedCn) {
        genCnNode = linkedCn;
        trendBeforeGen = true;
        const cnOutTargets = findDownstreamNodes(graph, genCnNode.id, "cardnews");
        const linkedSns = cnOutTargets.find((n) => n.type === "upload_sns");
        if (linkedSns) {
          uploadSnsNode = linkedSns;
          action = "generate_and_upload_cardnews";
        } else {
          action = "generate_cardnews";
        }
      } else if (linkedShorts) {
        genShortsNode = linkedShorts;
        trendBeforeGen = true;
        const shortsOutTargets = findDownstreamNodes(graph, genShortsNode.id, "shorts");
        const linkedUpShorts = shortsOutTargets.find((n) => n.type === "upload_shorts");
        if (linkedUpShorts) {
          uploadShortsNode = linkedUpShorts;
          action = "generate_and_upload_shorts";
        } else {
          action = "generate_shorts";
        }
      } else {
        action = "analyze_trend";
      }
    } else if (directShorts) {
      genShortsNode = directShorts;
      const shortsOutTargets = findDownstreamNodes(graph, genShortsNode.id, "shorts");
      const linkedUpShorts = shortsOutTargets.find((n) => n.type === "upload_shorts");
      if (linkedUpShorts) {
        uploadShortsNode = linkedUpShorts;
        action = "generate_and_upload_shorts";
      } else {
        action = "generate_shorts";
      }
    } else if (directCn) {
      genCnNode = directCn;
      const cnOutTargets = findDownstreamNodes(graph, genCnNode.id, "cardnews");
      const linkedSns = cnOutTargets.find((n) => n.type === "upload_sns");
      if (linkedSns) {
        uploadSnsNode = linkedSns;
        action = "generate_and_upload_cardnews";
      } else {
        action = "generate_cardnews";
      }
    } else if (directBlog) {
      genBlogNode = directBlog;
      const postOutTargets = findDownstreamNodes(graph, genBlogNode.id, "post");
      const linkedUpload = postOutTargets.find((n) => n.type === "upload_blog");
      if (linkedUpload) {
        uploadNode = linkedUpload;
        action = "generate_and_upload_blog";
      } else {
        action = "generate_blog";
      }
    } else if (directConfirmed) {
      confirmedNode = directConfirmed;
      const postOutTargets = findDownstreamNodes(graph, confirmedNode.id, "post");
      const linkedUpload = postOutTargets.find((n) => n.type === "upload_blog");
      if (!linkedUpload) {
        return fail(
          "승인(Confirm) 글 노드의 '승인 글(FIFO)' 포트를 '블로그 업로드' 노드에 연결해 주세요.",
          confirmedNode.id
        );
      }
      uploadNode = linkedUpload;
      action = "upload_confirmed_blog";
    } else if (directConfirmedCn) {
      confirmedCnNode = directConfirmedCn;
      const cnOutTargets = findDownstreamNodes(graph, confirmedCnNode.id, "cardnews");
      const linkedSns = cnOutTargets.find((n) => n.type === "upload_sns");
      if (!linkedSns) {
        return fail(
          "승인(Confirm) 카드뉴스 노드의 '승인 카드뉴스(FIFO)' 포트를 'SNS 카드뉴스 업로드' 노드에 연결해 주세요.",
          confirmedCnNode.id
        );
      }
      uploadSnsNode = linkedSns;
      action = "upload_confirmed_cardnews";
    } else if (directConfirmedShorts) {
      confirmedShortsNode = directConfirmedShorts;
      const shOutTargets = findDownstreamNodes(graph, confirmedShortsNode.id, "shorts");
      const linkedUpShorts = shOutTargets.find((n) => n.type === "upload_shorts");
      if (!linkedUpShorts) {
        return fail(
          "승인(Confirm) 쇼츠 노드의 '승인 쇼츠(FIFO)' 포트를 '쇼츠 영상 업로드' 노드에 연결해 주세요.",
          confirmedShortsNode.id
        );
      }
      uploadShortsNode = linkedUpShorts;
      action = "upload_confirmed_shorts";
    } else if (directUpload) {
      uploadNode = directUpload;
      const postSrc = findInputSourceNode(graph, uploadNode.id, "post");
      if (!postSrc) {
        return fail(
          "블로그 업로드 노드의 '업로드할 글'에 '블로그 글 생성' 또는 '승인(Confirm) 글' 노드를 연결해 주세요.",
          uploadNode.id
        );
      }
      if (postSrc.type === "gen_blog") {
        genBlogNode = postSrc;
        action = "generate_and_upload_blog";
      } else if (postSrc.type === "confirmed_source") {
        confirmedNode = postSrc;
        action = "upload_confirmed_blog";
      } else {
        return fail("업로드할 글 소스가 올바르지 않습니다.", uploadNode.id);
      }
    } else if (directUploadSns) {
      uploadSnsNode = directUploadSns;
      const cnSrc = findInputSourceNode(graph, uploadSnsNode.id, "cardnews");
      if (!cnSrc) {
        return fail(
          "SNS 카드뉴스 업로드 노드의 '업로드할 카드뉴스'에 '카드뉴스 생성' 또는 '승인 카드뉴스' 노드를 연결해 주세요.",
          uploadSnsNode.id
        );
      }
      if (cnSrc.type === "gen_cardnews") {
        genCnNode = cnSrc;
        action = "generate_and_upload_cardnews";
      } else if (cnSrc.type === "confirmed_cardnews") {
        confirmedCnNode = cnSrc;
        action = "upload_confirmed_cardnews";
      } else {
        return fail("업로드할 카드뉴스 소스가 올바르지 않습니다.", uploadSnsNode.id);
      }
    } else if (directUploadShorts) {
      uploadShortsNode = directUploadShorts;
      const shSrc = findInputSourceNode(graph, uploadShortsNode.id, "shorts");
      if (!shSrc) {
        return fail(
          "쇼츠 영상 업로드 노드의 '업로드할 쇼츠'에 '쇼츠 영상 생성' 또는 '승인 쇼츠' 노드를 연결해 주세요.",
          uploadShortsNode.id
        );
      }
      if (shSrc.type === "gen_shorts") {
        genShortsNode = shSrc;
        action = "generate_and_upload_shorts";
      } else if (shSrc.type === "confirmed_shorts") {
        confirmedShortsNode = shSrc;
        action = "upload_confirmed_shorts";
      } else {
        return fail("업로드할 쇼츠 소스가 올바르지 않습니다.", uploadShortsNode.id);
      }
    } else {
      return fail(
        "트리거를 '트렌드 분석 실행', '블로그 글 생성', '카드뉴스 생성', '쇼츠 영상 생성', '승인 대기열', 또는 업로드 노드에 연결해 주세요.",
        triggerNode.id
      );
    }

    let bizNode = null;
    if (uploadNode) bizNode = findInputSourceNode(graph, uploadNode.id, "business");
    if (!bizNode && uploadSnsNode) bizNode = findInputSourceNode(graph, uploadSnsNode.id, "business");
    if (!bizNode && uploadShortsNode) bizNode = findInputSourceNode(graph, uploadShortsNode.id, "business");
    if (!bizNode && genBlogNode) bizNode = findInputSourceNode(graph, genBlogNode.id, "business");
    if (!bizNode && genCnNode) bizNode = findInputSourceNode(graph, genCnNode.id, "business");
    if (!bizNode && genShortsNode) bizNode = findInputSourceNode(graph, genShortsNode.id, "business");
    if (!bizNode && confirmedNode) bizNode = findInputSourceNode(graph, confirmedNode.id, "business");
    if (!bizNode && confirmedCnNode) bizNode = findInputSourceNode(graph, confirmedCnNode.id, "business");
    if (!bizNode && confirmedShortsNode) bizNode = findInputSourceNode(graph, confirmedShortsNode.id, "business");
    if (!bizNode && analyzeTrendNode) {
      bizNode = findInputSourceNode(graph, analyzeTrendNode.id, "business");
    }
    if (!bizNode && contentAgentNode) {
      bizNode = findInputSourceNode(graph, contentAgentNode.id, "business");
    }

    let promptNode = null;
    if (!analyzeTrendNode) {
      let rawPromptSrc = null;
      if (genBlogNode) rawPromptSrc = findInputSourceNode(graph, genBlogNode.id, "prompt_data");
      if (!rawPromptSrc && genCnNode) {
        rawPromptSrc = findInputSourceNode(graph, genCnNode.id, "prompt_data");
      }
      if (!rawPromptSrc && genShortsNode) {
        rawPromptSrc = findInputSourceNode(graph, genShortsNode.id, "prompt_data");
      }
      if (rawPromptSrc?.type === "analyze_trend") {
        analyzeTrendNode = rawPromptSrc;
        trendBeforeGen = true;
      } else {
        promptNode = rawPromptSrc;
      }
    }
    if (analyzeTrendNode) {
      promptNode = findInputSourceNode(graph, analyzeTrendNode.id, "prompt_data");
    }

    if (
      (action === "generate_blog" || action === "generate_and_upload_blog") &&
      !promptNode &&
      !analyzeTrendNode
    ) {
      return fail(
        "'블로그 글 생성'의 '주제·큐' 포트에 Serve Node 또는 '트렌드 분석 실행' 노드를 연결해 주세요.",
        genBlogNode.id
      );
    }
    if (
      (action === "generate_cardnews" || action === "generate_and_upload_cardnews") &&
      !promptNode &&
      !analyzeTrendNode
    ) {
      return fail(
        "'카드뉴스 생성'의 '주제·큐' 포트에 Serve Node 또는 '트렌드 분석 실행' 노드를 연결해 주세요.",
        genCnNode.id
      );
    }
    if (
      (action === "generate_shorts" || action === "generate_and_upload_shorts") &&
      !promptNode &&
      !analyzeTrendNode
    ) {
      return fail(
        "'쇼츠 영상 생성 (Kie.ai)'의 '주제·큐' 포트에 Serve Node 또는 '트렌드 분석 실행' 노드를 연결해 주세요.",
        genShortsNode.id
      );
    }

    const compiledSnsTargets = (() => {
      if (!uploadSnsNode) return [];
      const fromTargets = normalizeUploadTargets(uploadSnsNode.data?.targets, CARDNEWS_SNS_PLATFORMS, {
        forJob: true,
      });
      if (fromTargets.length > 0) return fromTargets;
      const legacyPlats = Array.isArray(uploadSnsNode.data?.platforms)
        ? uploadSnsNode.data.platforms.filter((p) => CARDNEWS_SNS_PLATFORMS.has(String(p || "").toLowerCase()))
        : [];
      return legacyPlats.map((p) => ({
        platform: String(p).toLowerCase(),
        profile_id: String(uploadSnsNode.data?.profile_id || "").trim() || null,
        target_url:
          String(p).toLowerCase() === "facebook"
            ? String(uploadSnsNode.data?.facebook_page_url || "").trim() || null
            : null,
        visibility: null,
      }));
    })();

    if (uploadSnsNode && compiledSnsTargets.length === 0) {
      return fail(
        "'SNS 카드뉴스 업로드' 노드에서 인스타그램·페이스북·쓰레드 업로드 대상을 1개 이상 추가해 주세요.",
        uploadSnsNode.id
      );
    }

    const compiledVideoTargets = uploadShortsNode
      ? normalizeUploadTargets(uploadShortsNode.data?.targets, VIDEO_SNS_PLATFORMS, { forJob: true })
      : [];

    if (uploadShortsNode && compiledVideoTargets.length === 0) {
      return fail(
        "'쇼츠 영상 업로드' 노드에서 유튜브·틱톡·인스타그램·쓰레드·네이버TV 중 1개 이상 업로드 대상을 추가해 주세요.",
        uploadShortsNode.id
      );
    }

    const pqData = promptNode?.data || {};
    const isTrendSource = promptNode?.type === "trend_source";
    const useQueue =
      action !== "upload_confirmed_blog" &&
      action !== "upload_confirmed_cardnews" &&
      action !== "upload_confirmed_shorts" &&
      (isTrendSource
        ? pqData.serve_mode !== "single"
        : promptNode?.type === "prompt_queue"
          ? true
          : Boolean(pqData.use_queue));

    const queueItems = Array.isArray(pqData.queue)
      ? pqData.queue
          .map((q) => ({
            id: q.id || nextId("q"),
            topic: String(q.topic || "").trim(),
            custom_prompt: String(q.custom_prompt || "").trim(),
            business_id: q.business_id || null,
            preset_id: q.preset_id || null,
            completed: Boolean(q.completed),
            completed_at: q.completed_at || null,
            last_result: q.last_result || null,
          }))
          .filter((q) => q.topic.length > 0)
      : [];

    let singleTopic = String(pqData.topic || "").trim();
    let effectiveCustomPrompt = String(pqData.custom_prompt || "").trim();

    if (isTrendSource) {
      if (!String(pqData.report_id || "").trim()) {
        return fail(
          "트렌드 분석 데이터 노드에서 저장된 트렌드 리포트를 선택해 주세요.",
          promptNode.id
        );
      }
      if (!useQueue) {
        const picked =
          queueItems.find((q) => q.id === pqData.selected_rec_id) || queueItems[0] || null;
        if (picked) {
          singleTopic = picked.topic;
          effectiveCustomPrompt = [picked.custom_prompt, effectiveCustomPrompt]
            .filter(Boolean)
            .join("\n\n");
        }
      }
    }

    const atData = analyzeTrendNode?.data || {};
    const atPrompt = String(atData.prompt || "").trim();
    const atManualKws = String(atData.manual_keywords || "")
      .split(/[,;\n]+/)
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 10);

    if (analyzeTrendNode) {
      if (promptNode) {
        if (useQueue && queueItems.length === 0) {
          return fail(
            "트렌드 분석에 연결된 순차 큐가 비어 있습니다. 1개 이상의 주제를 추가해 주세요.",
            promptNode.id
          );
        }
        if (!useQueue && !singleTopic && !atPrompt && atManualKws.length === 0) {
          return fail(
            "트렌드 분석에 연결된 주제 노드 또는 트렌드 프롬프트를 입력해 주세요.",
            analyzeTrendNode.id
          );
        }
      } else if (!atPrompt && atManualKws.length === 0) {
        return fail(
          "'트렌드 분석 실행' 노드에서 분석할 프롬프트 또는 비교 키워드를 입력해 주세요.",
          analyzeTrendNode.id
        );
      }
    } else if (
      action !== "upload_confirmed_blog" &&
      action !== "upload_confirmed_cardnews" &&
      action !== "upload_confirmed_shorts" &&
      action !== "run_content_agent"
    ) {
      if (useQueue && queueItems.length === 0) {
        return fail(
          isTrendSource
            ? "선택한 트렌드 리포트에서 조건에 맞는 추천 주제가 없습니다. 포맷 필터를 확인하거나 주제를 추가해 주세요."
            : "순차 데이터쌍 큐가 비어 있습니다. '큐 편집'으로 1개 이상의 주제를 추가해 주세요.",
          promptNode.id
        );
      }
      if (!useQueue && !singleTopic) {
        return fail(
          isTrendSource
            ? "트렌드 분석 데이터 노드에서 사용할 추천 주제를 선택해 주세요."
            : "단일 주제 노드에서 생성할 주제를 입력해 주세요.",
          promptNode.id
        );
      }
    }

    const now = Date.now();
    const gbData = genBlogNode?.data || {};
    const gcData = genCnNode?.data || {};
    const gsData = genShortsNode?.data || {};
    const upData = uploadNode?.data || {};
    const snsData = uploadSnsNode?.data || {};
    const fallbackModel = String(meta.defaultModel || "").trim() || "gemini-helium-low";

    const job = {
      id: existingJob?.id || nextId("sched"),
      name: name || "워크플로우 스케줄",
      enabled,
      action,
      business_id: bizNode?.data?.business_id || null,
      preset_id: bizNode?.data?.preset_id || null,
      topic: singleTopic,
      custom_prompt: effectiveCustomPrompt,
      use_queue: useQueue,
      queue_loop: Boolean(pqData.queue_loop),
      queue: queueItems,
      trend_report_id: isTrendSource ? String(pqData.report_id || "").trim() || null : null,
      agent_id:
        action === "run_content_agent"
          ? String(contentAgentNode?.data?.agent_id || existingJob?.agent_id || "").trim() || null
          : existingJob?.agent_id || null,
      blog_config: {
        model: String(gbData.model || "").trim() || fallbackModel,
        auto_image_dynamic:
          gbData.auto_image_count === "auto" || Boolean(gbData.auto_image_dynamic),
        auto_image_count:
          gbData.auto_image_count === "auto" || Boolean(gbData.auto_image_dynamic)
            ? 6
            : Math.min(12, Math.max(0, parseInt(gbData.auto_image_count ?? 6, 10) || 0)),
        image_provider: gbData.image_provider && gbData.image_provider !== "antigravity" ? gbData.image_provider : "deapi",
        image_model: null,
        image_ref_mode: gbData.image_ref_mode || "auto",
        auto_confirm: Boolean(gbData.auto_confirm),
      },
      cardnews_config: {
        mode_id: gcData.mode_id || "info_card",
        spec_id: gcData.spec_id || "ig_4_5",
        slide_count: Math.min(10, Math.max(3, parseInt(gcData.slide_count ?? 6, 10) || 6)),
        layout_mode: "single",
        enrich_story: true,
        generate_images: gcData.generate_images !== false,
        image_provider: gcData.image_provider && gcData.image_provider !== "antigravity" ? gcData.image_provider : "deapi",
        image_model: null,
        model: fallbackModel,
      },
      upload_config: {
        platform: upData.platform || "naver",
        profile_id: String(upData.profile_id || "").trim() || null,
        blog_url: String(upData.blog_url || "").trim() || null,
        blog_name: null,
        mode: upData.mode || "draft",
        visibility: upData.visibility || "public",
        category: String(upData.category || "").trim() || null,
      },
      trend_config: {
        enabled_before_gen: Boolean(analyzeTrendNode && trendBeforeGen),
        prompt: atPrompt,
        manual_keywords: atManualKws,
        range: atData.range || "3m",
        geo: atData.geo || "KR",
        format_filter: atData.format_filter || "all",
        include_trend_context: atData.include_trend_context !== false,
        model: String(atData.model || "").trim() || fallbackModel,
      },
      shorts_config: {
        model: String(gsData.model || "").trim() || "bytedance/seedance-2-fast",
        resolution: String(gsData.resolution || "720p").trim() || "720p",
        aspect_ratio: gsData.aspect_ratio || "9:16",
        duration_sec: Math.min(60, Math.max(2, parseInt(gsData.duration_sec ?? 8, 10) || 8)),
        scene_count: Math.min(4, Math.max(1, parseInt(gsData.scene_count ?? 1, 10) || 1)),
        with_audio: gsData.with_audio !== false,
        text_model: fallbackModel,
      },
      sns_upload_config: {
        platforms:
          compiledSnsTargets.length > 0
            ? Array.from(new Set(compiledSnsTargets.map((t) => t.platform)))
            : Array.isArray(snsData.platforms) && snsData.platforms.length > 0
              ? [...snsData.platforms]
              : ["instagram"],
        profile_id: String(snsData.profile_id || "").trim() || null,
        profile_ids: {},
        facebook_page_url:
          compiledSnsTargets.find((t) => t.platform === "facebook" && t.target_url)?.target_url ||
          String(snsData.facebook_page_url || "").trim() ||
          null,
        targets: compiledSnsTargets,
      },
      video_upload_config: {
        targets: compiledVideoTargets,
      },
      timing: {
        cadence,
        weekdays: cadence === "weekdays" ? weekdays : [1, 2, 3, 4, 5],
        interval_days: Math.max(1, parseInt(trigData.interval_days ?? 1, 10) || 1),
        time_mode: trigData.time_mode === "random_range" ? "random_range" : "fixed",
        fixed_time: trigData.fixed_time || "09:00",
        range_start: trigData.range_start || "09:00",
        range_end: trigData.range_end || "18:00",
      },
      graph: deepClone({ nodes, edges }),
      next_run_at: existingJob?.next_run_at || null,
      last_run_at: existingJob?.last_run_at || null,
      last_status: existingJob?.last_status || null,
      last_message: existingJob?.last_message || null,
      created_at: existingJob?.created_at || now,
      updated_at: now,
    };

    const actionNames = {
      generate_blog: trendBeforeGen ? "트렌드 분석 → 블로그 생성" : "블로그 글 생성",
      generate_cardnews: trendBeforeGen ? "트렌드 분석 → 카드뉴스" : "카드뉴스 생성",
      generate_and_upload_blog: trendBeforeGen
        ? "트렌드 분석 → 생성 + 업로드"
        : "즉석 생성 + 업로드",
      upload_confirmed_blog: "승인 글 순차 업로드",
      generate_shorts: trendBeforeGen ? "트렌드 분석 → 쇼츠 생성(Kie.ai)" : "쇼츠 영상 생성(Kie.ai)",
      generate_and_upload_shorts: trendBeforeGen
        ? "트렌드 분석 → 쇼츠 생성 + 영상 업로드"
        : "쇼츠 생성 + 영상 업로드",
      upload_confirmed_shorts: "승인 쇼츠 영상 순차 업로드",
      generate_and_upload_cardnews: trendBeforeGen
        ? "트렌드 분석 → 카드뉴스 + SNS 업로드"
        : "카드뉴스 생성 + SNS 업로드",
      upload_confirmed_cardnews: "승인 카드뉴스 SNS 순차 업로드",
      analyze_trend: "트렌드 분석 · 저장",
      run_content_agent: "AI 총괄 에이전트 자동 사이클",
    };

    return {
      ok: true,
      job,
      summary: actionNames[action] || action,
    };
  }

  function autoLayoutGraph(graph, heightMap = null) {
    const nodes = graph?.nodes || [];
    const edges = graph?.edges || [];
    if (nodes.length === 0) return graph;

    const depth = new Map();
    for (const n of nodes) depth.set(n.id, 0);

    for (let iter = 0; iter < nodes.length; iter++) {
      let changed = false;
      for (const e of edges) {
        const dFrom = depth.get(e.fromNodeId) ?? 0;
        const dTo = depth.get(e.toNodeId) ?? 0;
        if (dFrom + 1 > dTo) {
          depth.set(e.toNodeId, dFrom + 1);
          changed = true;
        }
      }
      if (!changed) break;
    }

    const cols = new Map();
    for (const n of nodes) {
      const col = depth.get(n.id) ?? 0;
      if (!cols.has(col)) cols.set(col, []);
      cols.get(col).push(n);
    }

    const colKeys = Array.from(cols.keys()).sort((a, b) => a - b);
    const colWidth = 350;
    const startX = 40;

    for (const colIdx of colKeys) {
      const colNodes = cols.get(colIdx);
      colNodes.sort((a, b) => (a.y ?? 0) - (b.y ?? 0));
      let curY = 40;
      for (const n of colNodes) {
        n.x = startX + colIdx * colWidth;
        n.y = curY;
        const measured = heightMap instanceof Map ? heightMap.get(n.id) : heightMap?.[n.id];
        const approxH =
          typeof measured === "number" && measured > 0
            ? measured
            : n.collapsed
              ? 64
              : n.type === "business"
                ? 300
                : isTriggerNode(n) || isPromptNode(n)
                  ? 265
                  : 245;
        curY += approxH + 40;
      }
    }

    return graph;
  }

  return {
    PORT_TYPES,
    NODE_CATEGORIES,
    NODE_DEFS,
    getCatalogByCategory,
    isTriggerNode,
    isPromptNode,
    buildTrendQueueFromReport,
    createNode,
    canConnectPorts,
    addEdge,
    removeEdge,
    removeNode,
    createTemplateGraph,
    buildGraphFromScheduleJob,
    compileGraphToScheduleJob,
    autoLayoutGraph,
    findInputSourceNode,
    findDownstreamNodes,
  };
});
