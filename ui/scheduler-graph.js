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
        auto_image_count: 2,
        image_provider: "antigravity",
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
      outputs: [],
      defaultData: () => ({
        mode_id: "info_card",
        spec_id: "ig_4_5",
        slide_count: 6,
        generate_images: true,
        image_provider: "antigravity",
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
      const nBiz = createNode("business", 40, 290, bizData);
      const nPrompt = createNode("prompt_topic", 40, 490);
      const nGen = createNode("gen_blog", 390, 170);
      graph.nodes.push(nTrig, nBiz, nPrompt, nGen);
      addEdge(graph, nTrig.id, "exec", nGen.id, "exec");
      addEdge(graph, nBiz.id, "business", nGen.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nGen.id, "prompt_data");
      return graph;
    }

    if (templateId === "cardnews_auto") {
      const nTrig = createNode("trigger_weekday", 40, 40);
      const nBiz = createNode("business", 40, 290, bizData);
      const nPrompt = createNode("prompt_queue", 40, 490);
      const nCn = createNode("gen_cardnews", 390, 170);
      graph.nodes.push(nTrig, nBiz, nPrompt, nCn);
      addEdge(graph, nTrig.id, "exec", nCn.id, "exec");
      addEdge(graph, nBiz.id, "business", nCn.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nCn.id, "prompt_data");
      return graph;
    }

    if (templateId === "confirmed_upload") {
      const nTrig = createNode("trigger_interval", 40, 40, { interval_days: 1 });
      const nBiz = createNode("business", 40, 280, bizData);
      const nSrc = createNode("confirmed_source", 380, 170);
      const nUp = createNode("upload_blog", 720, 170);
      graph.nodes.push(nTrig, nBiz, nSrc, nUp);
      addEdge(graph, nTrig.id, "exec", nSrc.id, "exec");
      addEdge(graph, nBiz.id, "business", nSrc.id, "business");
      addEdge(graph, nBiz.id, "business", nUp.id, "business");
      addEdge(graph, nSrc.id, "post", nUp.id, "post");
      return graph;
    }

    // Default: "blog_auto" (generate + upload)
    const nTrig = createNode("trigger_weekday", 40, 40);
    const nBiz = createNode("business", 40, 290, bizData);
    const nPrompt = createNode("prompt_queue", 40, 490);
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
    return node?.type === "prompt_queue" || node?.type === "prompt_topic";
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
      const pqNode = cloned.nodes.find((n) => n.type === "prompt_queue");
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
    const nBiz = createNode("business", 40, 290, {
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

    const promptType = job.use_queue ? "prompt_queue" : "prompt_topic";
    const nPrompt = createNode(
      promptType,
      40,
      490,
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

    if (job.action === "generate_cardnews") {
      const nCn = createNode("gen_cardnews", 390, 170, {
        mode_id: job.cardnews_config?.mode_id || "info_card",
        spec_id: job.cardnews_config?.spec_id || "ig_4_5",
        slide_count: job.cardnews_config?.slide_count || 6,
        generate_images: job.cardnews_config?.generate_images !== false,
        image_provider: job.cardnews_config?.image_provider || "antigravity",
      });
      graph.nodes.push(nCn);
      addEdge(graph, nTrig.id, "exec", nCn.id, "exec");
      addEdge(graph, nBiz.id, "business", nCn.id, "business");
      addEdge(graph, nPrompt.id, "prompt_data", nCn.id, "prompt_data");
      return graph;
    }

    const nGen = createNode("gen_blog", 380, 160, {
      model: job.blog_config?.model || "",
      auto_image_count: job.blog_config?.auto_image_count ?? 2,
      image_provider: job.blog_config?.image_provider || "antigravity",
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
    let confirmedNode = null;
    let uploadNode = null;

    const directCn = execTargets.find((n) => n.type === "gen_cardnews");
    const directBlog = execTargets.find((n) => n.type === "gen_blog");
    const directConfirmed = execTargets.find((n) => n.type === "confirmed_source");
    const directUpload = execTargets.find((n) => n.type === "upload_blog");

    if (directCn) {
      genCnNode = directCn;
      action = "generate_cardnews";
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
    } else {
      return fail(
        "트리거를 '블로그 글 생성', '카드뉴스 생성', '승인(Confirm) 글', 또는 '블로그 업로드' 노드에 연결해 주세요.",
        triggerNode.id
      );
    }

    let bizNode = null;
    if (uploadNode) bizNode = findInputSourceNode(graph, uploadNode.id, "business");
    if (!bizNode && genBlogNode) bizNode = findInputSourceNode(graph, genBlogNode.id, "business");
    if (!bizNode && genCnNode) bizNode = findInputSourceNode(graph, genCnNode.id, "business");
    if (!bizNode && confirmedNode) bizNode = findInputSourceNode(graph, confirmedNode.id, "business");

    let promptNode = null;
    if (genBlogNode) promptNode = findInputSourceNode(graph, genBlogNode.id, "prompt_data");
    if (!promptNode && genCnNode) promptNode = findInputSourceNode(graph, genCnNode.id, "prompt_data");

    if ((action === "generate_blog" || action === "generate_and_upload_blog") && !promptNode) {
      return fail(
        "'블로그 글 생성'의 '주제·큐' 포트에 Serve Node(단일 주제 또는 순차 데이터쌍 큐)를 연결해 주세요.",
        genBlogNode.id
      );
    }
    if (action === "generate_cardnews" && !promptNode) {
      return fail(
        "'카드뉴스 생성'의 '주제·큐' 포트에 Serve Node(단일 주제 또는 순차 데이터쌍 큐)를 연결해 주세요.",
        genCnNode.id
      );
    }

    const pqData = promptNode?.data || {};
    const useQueue =
      action !== "upload_confirmed_blog" &&
      (promptNode?.type === "prompt_queue" ? true : Boolean(pqData.use_queue));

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
    const singleTopic = String(pqData.topic || "").trim();

    if (action !== "upload_confirmed_blog") {
      if (useQueue && queueItems.length === 0) {
        return fail(
          "순차 데이터쌍 큐가 비어 있습니다. '큐 편집'으로 1개 이상의 주제를 추가해 주세요.",
          promptNode.id
        );
      }
      if (!useQueue && !singleTopic) {
        return fail("단일 주제 노드에서 생성할 주제를 입력해 주세요.", promptNode.id);
      }
    }

    const now = Date.now();
    const gbData = genBlogNode?.data || {};
    const gcData = genCnNode?.data || {};
    const upData = uploadNode?.data || {};
    const fallbackModel = String(meta.defaultModel || "").trim() || "gemini-4-hydrogen-low";

    const job = {
      id: existingJob?.id || nextId("sched"),
      name: name || "워크플로우 스케줄",
      enabled,
      action,
      business_id: bizNode?.data?.business_id || null,
      preset_id: bizNode?.data?.preset_id || null,
      topic: singleTopic,
      custom_prompt: String(pqData.custom_prompt || "").trim(),
      use_queue: useQueue,
      queue_loop: Boolean(pqData.queue_loop),
      queue: queueItems,
      blog_config: {
        model: String(gbData.model || "").trim() || fallbackModel,
        auto_image_count: Math.min(5, Math.max(0, parseInt(gbData.auto_image_count ?? 2, 10) || 0)),
        image_provider: gbData.image_provider || "antigravity",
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
        image_provider: gcData.image_provider || "antigravity",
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
      generate_blog: "블로그 글 생성",
      generate_cardnews: "카드뉴스 생성",
      generate_and_upload_blog: "즉석 생성 + 업로드",
      upload_confirmed_blog: "승인 글 순차 업로드",
    };

    return {
      ok: true,
      job,
      summary: actionNames[action] || action,
    };
  }

  function autoLayoutGraph(graph) {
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
    const colWidth = 340;
    const startX = 40;

    for (const colIdx of colKeys) {
      const colNodes = cols.get(colIdx);
      colNodes.sort((a, b) => (a.y ?? 0) - (b.y ?? 0));
      let curY = 40;
      for (const n of colNodes) {
        n.x = startX + colIdx * colWidth;
        n.y = curY;
        const approxH = n.collapsed
          ? 64
          : isTriggerNode(n) || isPromptNode(n)
            ? 235
            : 210;
        curY += approxH + 34;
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
