(function () {
  "use strict";

  const bridge = window.BlogPosterBridge;
  const sg = window.SchedulerGraph;
  if (!bridge || !sg) return;

  const {
    invoke,
    listen,
    state: sharedState,
    presentParsedError,
    showAlert,
    showToast,
    appendLog,
    getVisiblePresetsForBusiness,
    getExtraProfilesForBusiness,
    getSelectableBrowserProfiles,
    openBrowserProfileManager,
    triggerPlatformLoginForBusiness,
    formatShortTimestamp,
  } = bridge;

  const SVG_NS = "http://www.w3.org/2000/svg";

  const ACTION_LABELS = {
    generate_blog: "블로그 글 생성",
    generate_cardnews: "카드뉴스 생성",
    generate_and_upload_blog: "즉석 생성 + 업로드",
    upload_confirmed_blog: "승인 글 순차 업로드",
    generate_shorts: "쇼츠 영상 생성 (Kie.ai)",
    generate_and_upload_shorts: "쇼츠 생성 + 영상 업로드",
    upload_confirmed_shorts: "승인 쇼츠 영상 업로드",
    generate_and_upload_cardnews: "카드뉴스 + SNS 업로드",
    upload_confirmed_cardnews: "승인 카드뉴스 SNS 업로드",
    analyze_trend: "트렌드 분석 · 저장",
    run_content_agent: "AI 총괄 에이전트",
  };

  const els = {
    navCount: document.getElementById("scheduler-nav-count"),
    nameInput: document.getElementById("sched-name-input"),
    jobEnabled: document.getElementById("sched-job-enabled"),
    graphStatusPill: document.getElementById("sched-graph-status-pill"),
    nextRunPreview: document.getElementById("sched-next-run-preview"),
    globalEnabled: document.getElementById("sched-global-enabled"),
    minimizeTray: document.getElementById("sched-minimize-tray"),
    quitAppBtn: document.getElementById("sched-quit-app-btn"),
    runNowBtn: document.getElementById("sched-run-now-btn"),
    deleteBtn: document.getElementById("sched-delete-btn"),
    saveBtn: document.getElementById("sched-save-btn"),
    runningBanner: document.getElementById("sched-running-banner"),
    runningBannerName: document.getElementById("sched-running-banner-name"),
    runningBannerStage: document.getElementById("sched-running-banner-stage"),
    runningBannerFill: document.getElementById("sched-running-banner-fill"),
    runningBannerPct: document.getElementById("sched-running-banner-pct"),
    runningFocusBtn: document.getElementById("sched-running-focus-btn"),
    tabRunningDot: document.getElementById("sched-tab-running-dot"),

    toggleSidebarBtn: document.getElementById("sched-toggle-sidebar-btn"),
    studioBody: document.getElementById("sched-studio-body"),
    templateSelect: document.getElementById("sched-template-select"),
    newJobBtn: document.getElementById("sched-new-job-btn"),

    tabCatalog: document.getElementById("sched-tab-catalog"),
    tabWorkflows: document.getElementById("sched-tab-workflows"),
    catalogPane: document.getElementById("sched-catalog-pane"),
    workflowsPane: document.getElementById("sched-workflows-pane"),
    nodeSearch: document.getElementById("sched-node-search"),
    nodeCatalog: document.getElementById("sched-node-catalog"),
    jobList: document.getElementById("sched-job-list"),
    logsList: document.getElementById("sched-logs-list"),
    clearLogsBtn: document.getElementById("sched-clear-logs-btn"),

    viewport: document.getElementById("sched-canvas-viewport"),
    world: document.getElementById("sched-canvas-world"),
    edgesSvg: document.getElementById("sched-edges-svg"),
    nodesLayer: document.getElementById("sched-nodes-layer"),
    zoomOutBtn: document.getElementById("sched-zoom-out-btn"),
    zoomInBtn: document.getElementById("sched-zoom-in-btn"),
    zoomLabel: document.getElementById("sched-zoom-label"),
    fitBtn: document.getElementById("sched-fit-btn"),
    autolayoutBtn: document.getElementById("sched-autolayout-btn"),
    contextMenu: document.getElementById("sched-context-menu"),

    // Queue Modal
    queueModal: document.getElementById("sched-queue-modal"),
    queueModalClose: document.getElementById("sched-queue-modal-close"),
    queueModalDone: document.getElementById("sched-queue-modal-done"),
    modalQueueLoop: document.getElementById("sched-modal-queue-loop"),
    modalQueueReset: document.getElementById("sched-modal-queue-reset"),
    modalQueueBulkToggle: document.getElementById("sched-modal-queue-bulk-toggle"),
    modalQueueAdd: document.getElementById("sched-modal-queue-add"),
    modalBulkBox: document.getElementById("sched-modal-bulk-box"),
    modalBulkInput: document.getElementById("sched-modal-bulk-input"),
    modalBulkApply: document.getElementById("sched-modal-bulk-apply"),
    modalBulkCancel: document.getElementById("sched-modal-bulk-cancel"),
    modalQueueList: document.getElementById("sched-modal-queue-list"),

    // Confirmed Posts Modal
    confirmModal: document.getElementById("sched-confirm-modal"),
    confirmModalClose: document.getElementById("sched-confirm-modal-close"),
    confirmModalDone: document.getElementById("sched-confirm-modal-done"),
    confirmModalDesc: document.getElementById("sched-confirm-modal-desc"),
    confirmModalList: document.getElementById("sched-confirm-modal-list"),
  };

  const wfState = {
    initialized: false,
    store: {
      enabled: true,
      minimize_to_tray: true,
      jobs: [],
      logs: [],
    },
    runningJobId: null,
    runningJob: null,
    editingJobId: null,
    graph: sg.createTemplateGraph("blog_auto"),
    cardnewsConfig: { modes: [], specs: [] },
    panX: 28,
    panY: 28,
    zoom: 0.92,
    sidebarTab: "catalog",
    catalogFilter: "",
    collapsedCats: {},
    confirmDeleteId: null,
    confirmDeleteTimer: null,
    busyRunNow: false,
    queueModalNodeId: null,
    dragNode: null,
    panDrag: null,
    wireDrag: null,
    pendingWire: null, // Click-to-connect fallback { nodeId, portId, direction, type }
    ctxWorldPos: { x: 120, y: 120 },
    edgeRaf: 0,
    invalidNodeId: null,
    sidebarHidden: false,
    confirmModalNodeId: null,
    trendReports: [],
  };

  function syncTrendNodeFromReport(d, report, preserveCompleted = true) {
    if (!report) {
      d.report_title = "";
      return;
    }
    d.report_id = report.id;
    d.report_title = report.title || "트렌드 분석 리포트";
    const built = sg.buildTrendQueueFromReport(report, {
      formatFilter: d.format_filter || "all",
      includeTrendContext: d.include_trend_context !== false,
      existingQueue: preserveCompleted ? d.queue || [] : [],
    });
    d.queue = built;
    if (!d.selected_rec_id || !built.some((q) => q.id === d.selected_rec_id)) {
      d.selected_rec_id = built[0]?.id || "";
    }
    const picked = built.find((q) => q.id === d.selected_rec_id) || built[0];
    d.topic = picked?.topic || "";
  }

  async function loadTrendReports() {
    try {
      const list = await invoke("load_trend_reports");
      wfState.trendReports = Array.isArray(list) ? list : [];
    } catch (_) {
      wfState.trendReports = [];
    }
  }

  function formatTimestampFull(ms) {
    if (!ms) return "-";
    const d = new Date(ms);
    if (Number.isNaN(d.getTime())) return "-";
    const mm = String(d.getMonth() + 1).padStart(2, "0");
    const dd = String(d.getDate()).padStart(2, "0");
    const hh = String(d.getHours()).padStart(2, "0");
    const mi = String(d.getMinutes()).padStart(2, "0");
    return `${mm}/${dd} ${hh}:${mi}`;
  }

  function updateNavCount() {
    if (!els.navCount) return;
    const enabledCount = (wfState.store.jobs || []).filter((j) => j.enabled).length;
    els.navCount.textContent = String(enabledCount);
  }

  function applyWorldTransform() {
    if (els.world) {
      els.world.style.transform = `translate(${wfState.panX}px, ${wfState.panY}px) scale(${wfState.zoom})`;
    }
    if (els.viewport) {
      const gridStep = 24 * wfState.zoom;
      els.viewport.style.backgroundSize = `${gridStep}px ${gridStep}px`;
      els.viewport.style.backgroundPosition = `${wfState.panX}px ${wfState.panY}px`;
    }
    if (els.zoomLabel) {
      els.zoomLabel.textContent = `${Math.round(wfState.zoom * 100)}%`;
    }
  }

  function screenToWorld(clientX, clientY) {
    const rect = els.viewport.getBoundingClientRect();
    return {
      x: (clientX - rect.left - wfState.panX) / wfState.zoom,
      y: (clientY - rect.top - wfState.panY) / wfState.zoom,
    };
  }

  function setZoom(nextZoom, anchorClientX = null, anchorClientY = null) {
    const clamped = Math.min(1.45, Math.max(0.45, nextZoom));
    if (anchorClientX !== null && anchorClientY !== null && els.viewport) {
      const rect = els.viewport.getBoundingClientRect();
      const wx = (anchorClientX - rect.left - wfState.panX) / wfState.zoom;
      const wy = (anchorClientY - rect.top - wfState.panY) / wfState.zoom;
      wfState.zoom = clamped;
      wfState.panX = anchorClientX - rect.left - wx * clamped;
      wfState.panY = anchorClientY - rect.top - wy * clamped;
    } else {
      wfState.zoom = clamped;
    }
    applyWorldTransform();
    scheduleRenderEdges();
  }

  function fitCanvasToNodes() {
    const nodes = wfState.graph?.nodes || [];
    if (!els.viewport || nodes.length === 0) {
      wfState.panX = 28;
      wfState.panY = 28;
      wfState.zoom = 0.92;
      applyWorldTransform();
      scheduleRenderEdges();
      return;
    }

    const boxes = getRenderedNodeBoxes();
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const n of nodes) {
      const box = boxes.get(n.id);
      const def = sg.NODE_DEFS[n.type];
      const w = box?.w || def?.width || 260;
      const h = box?.h || (n.collapsed ? 60 : 280);
      minX = Math.min(minX, n.x);
      minY = Math.min(minY, n.y);
      maxX = Math.max(maxX, n.x + w);
      maxY = Math.max(maxY, n.y + h);
    }

    const rect = els.viewport.getBoundingClientRect();
    if (rect.width < 50 || rect.height < 50) return;

    const sidePad = 32;
    const topPad = 58;
    const bottomPad = 78;
    const availW = Math.max(120, rect.width - sidePad * 2);
    const availH = Math.max(120, rect.height - topPad - bottomPad);
    const spanX = Math.max(200, maxX - minX);
    const spanY = Math.max(180, maxY - minY);
    const zoom = Math.min(1.05, Math.max(0.34, Math.min(availW / spanX, availH / spanY)));
    wfState.zoom = zoom;
    wfState.panX = sidePad + (availW - spanX * zoom) / 2 - minX * zoom;
    wfState.panY = topPad + (availH - spanY * zoom) / 2 - minY * zoom;
    applyWorldTransform();
    scheduleRenderEdges();
  }

  function setSidebarTab(tab) {
    wfState.sidebarTab = tab === "workflows" ? "workflows" : "catalog";
    const isCat = wfState.sidebarTab === "catalog";
    els.tabCatalog?.classList.toggle("active", isCat);
    els.tabWorkflows?.classList.toggle("active", !isCat);
    els.tabCatalog?.setAttribute("aria-selected", String(isCat));
    els.tabWorkflows?.setAttribute("aria-selected", String(!isCat));
    els.catalogPane?.classList.toggle("hidden", !isCat);
    els.workflowsPane?.classList.toggle("hidden", isCat);
  }

  function addNodeAt(type, worldX = null, worldY = null) {
    if (sg.NODE_DEFS[type]?.category === "trigger" && wfState.graph.nodes.some(sg.isTriggerNode)) {
      showToast("Trigger Node는 워크플로우당 1개만 둘 수 있습니다.");
      return;
    }
    let x = worldX;
    let y = worldY;
    if (x === null || y === null) {
      const rect = els.viewport?.getBoundingClientRect();
      if (rect && rect.width > 40) {
        const center = screenToWorld(rect.left + rect.width * 0.45, rect.top + rect.height * 0.42);
        const jitter = (wfState.graph.nodes.length % 5) * 24;
        x = center.x - 130 + jitter;
        y = center.y - 90 + jitter;
      } else {
        x = 120 + (wfState.graph.nodes.length % 4) * 32;
        y = 100 + (wfState.graph.nodes.length % 4) * 32;
      }
    }
    const extraData =
      type === "business" ? { business_id: sharedState.selectedBusinessId || "", preset_id: "" } : {};
    const node = sg.createNode(type, x, y, extraData);
    wfState.graph.nodes.push(node);
    renderGraph();
  }

  function renderCatalogAndMenus() {
    const catalog = sg.getCatalogByCategory();

    // 1. Left sidebar categorized Node Library (Trigger / Serve / Action)
    if (els.nodeCatalog) {
      els.nodeCatalog.innerHTML = "";
      const q = wfState.catalogFilter.trim().toLowerCase();

      for (const { category, nodes } of catalog) {
        const filtered = q
          ? nodes.filter(
              (n) =>
                n.title.toLowerCase().includes(q) ||
                n.description.toLowerCase().includes(q) ||
                category.label.toLowerCase().includes(q)
            )
          : nodes;
        if (filtered.length === 0) continue;

        const section = document.createElement("div");
        section.className = "wf-catalog-group";

        const head = document.createElement("button");
        head.type = "button";
        head.className = "wf-catalog-head";
        const isCollapsed = Boolean(wfState.collapsedCats[category.id]) && !q;
        head.innerHTML = `<span class="wf-cat-pill" style="--cat-color:${category.color}">${category.badge}</span><span class="wf-catalog-title">${category.label}</span><span class="wf-catalog-chevron">${isCollapsed ? "▸" : "▾"}</span>`;
        head.onclick = () => {
          wfState.collapsedCats[category.id] = !wfState.collapsedCats[category.id];
          renderCatalogAndMenus();
        };
        section.appendChild(head);

        if (!isCollapsed) {
          const list = document.createElement("div");
          list.className = "wf-catalog-list";
          for (const def of filtered) {
            const item = document.createElement("button");
            item.type = "button";
            item.className = "wf-catalog-item";
            item.draggable = true;
            item.title = "클릭하거나 캔버스로 드래그하여 추가";

            const top = document.createElement("div");
            top.className = "wf-catalog-item-top";
            const dot = document.createElement("span");
            dot.className = "wf-dot";
            dot.style.background = def.color;
            const title = document.createElement("strong");
            title.textContent = `${def.icon} ${def.title}`;
            top.append(dot, title);

            const desc = document.createElement("span");
            desc.className = "wf-catalog-item-desc";
            desc.textContent = def.description;

            item.append(top, desc);
            item.onclick = () => addNodeAt(def.type);
            item.ondragstart = (e) => {
              e.dataTransfer?.setData("application/x-bp-node", def.type);
              e.dataTransfer?.setData("text/plain", def.type);
            };
            list.appendChild(item);
          }
          section.appendChild(list);
        }
        els.nodeCatalog.appendChild(section);
      }
    }

    // 3. Right-click canvas Context Menu grouped by 3 categories
    if (els.contextMenu) {
      els.contextMenu.innerHTML = "";
      for (const { category, nodes } of catalog) {
        const hdr = document.createElement("div");
        hdr.className = "wf-context-title";
        hdr.textContent = `${category.label} (${category.badge})`;
        els.contextMenu.appendChild(hdr);
        for (const def of nodes) {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "wf-context-item";
          btn.textContent = `${def.icon} ${def.title}`;
          btn.onclick = () => {
            els.contextMenu.classList.add("hidden");
            addNodeAt(def.type, wfState.ctxWorldPos.x, wfState.ctxWorldPos.y);
          };
          els.contextMenu.appendChild(btn);
        }
      }
    }
  }

  function getConnectedInputEdge(nodeId, portId) {
    return (wfState.graph.edges || []).find(
      (e) => e.toNodeId === nodeId && e.toPortId === portId
    );
  }

  function hasOutgoingEdge(nodeId, portId) {
    return (wfState.graph.edges || []).some(
      (e) => e.fromNodeId === nodeId && e.fromPortId === portId
    );
  }

  function updateValidationStatus() {
    const existing = wfState.editingJobId
      ? (wfState.store.jobs || []).find((j) => j.id === wfState.editingJobId)
      : null;
    const res = sg.compileGraphToScheduleJob(
      wfState.graph,
      {
        name: els.nameInput?.value.trim() || "워크플로우",
        enabled: Boolean(els.jobEnabled?.checked),
      },
      existing
    );

    wfState.invalidNodeId = res.ok ? null : res.nodeId || null;
    if (els.graphStatusPill) {
      if (res.ok) {
        els.graphStatusPill.className = "pill pill-ok";
        els.graphStatusPill.textContent = `✓ ${res.summary}`;
        els.graphStatusPill.title = "워크플로우 연결 완료 — 저장 및 실행 가능";
      } else {
        els.graphStatusPill.className = "pill pill-warn";
        els.graphStatusPill.textContent = `⚠ 연결 확인`;
        els.graphStatusPill.title = res.error;
      }
    }

    if (els.nodesLayer) {
      els.nodesLayer.querySelectorAll(".wf-node").forEach((el) => {
        const nid = el.dataset.nodeId;
        el.classList.toggle("wf-node-error", Boolean(wfState.invalidNodeId && nid === wfState.invalidNodeId));
      });
    }
    return res;
  }

  function getConfirmedPostsForSourceNode(srcNodeId) {
    const bizNode = sg.findInputSourceNode(wfState.graph, srcNodeId, "business");
    const bizId = (bizNode?.data?.business_id || "").trim();
    const downstreams = sg.findDownstreamNodes(wfState.graph, srcNodeId, "post");
    const uploadNode = downstreams.find((n) => n.type === "upload_blog");
    const platform = uploadNode?.data?.platform || "naver";
    const normUrl = (uploadNode?.data?.blog_url || "")
      .trim()
      .replace(/\/+$/, "")
      .toLowerCase();
    const profId = (uploadNode?.data?.profile_id || "").trim();

    return (sharedState.posts || [])
      .filter((p) => Boolean(p.confirmed))
      .filter((p) => (bizId ? p.business_id === bizId : !p.business_id))
      .filter((p) => {
        const uploads = p.uploads || [];
        return !uploads.some((u) => {
          if ((u.platform || "").toLowerCase() !== platform) return false;
          if ((u.profile_id || "").trim() !== profId) return false;
          if (!normUrl) return true;
          return (u.blog_url || "").trim().replace(/\/+$/, "").toLowerCase() === normUrl;
        });
      })
      .sort((a, b) => (a.created_at || 0) - (b.created_at || 0));
  }

  function stopDragInWidget(el) {
    el.addEventListener("pointerdown", (e) => e.stopPropagation());
  }

  function makeCompactSelect(options, value, onChange) {
    const sel = document.createElement("select");
    sel.className = "wf-input";
    stopDragInWidget(sel);
    const hasGroups = options.some((o) => o.group);
    if (hasGroups) {
      const groups = new Map();
      const ungrouped = [];
      for (const optDef of options) {
        if (optDef.group) {
          if (!groups.has(optDef.group)) groups.set(optDef.group, []);
          groups.get(optDef.group).push(optDef);
        } else {
          ungrouped.push(optDef);
        }
      }
      for (const optDef of ungrouped) {
        const opt = document.createElement("option");
        opt.value = optDef.value;
        opt.textContent = optDef.label;
        sel.appendChild(opt);
      }
      for (const [gName, list] of groups.entries()) {
        const og = document.createElement("optgroup");
        og.label = gName;
        for (const optDef of list) {
          const opt = document.createElement("option");
          opt.value = optDef.value;
          opt.textContent = optDef.label;
          og.appendChild(opt);
        }
        sel.appendChild(og);
      }
    } else {
      for (const optDef of options) {
        const opt = document.createElement("option");
        opt.value = optDef.value;
        opt.textContent = optDef.label;
        sel.appendChild(opt);
      }
    }
    sel.value = value ?? "";
    sel.onchange = () => onChange(sel.value);
    return sel;
  }

  function makeField(labelText, controlEl) {
    const row = document.createElement("div");
    row.className = "wf-field";
    const lbl = document.createElement("label");
    lbl.textContent = labelText;
    row.append(lbl, controlEl);
    return row;
  }

  function renderTriggerTimeControls(body, node, d) {
    const timeModeSel = makeCompactSelect(
      [
        { value: "fixed", label: "고정 시각" },
        { value: "random_range", label: "구간 내 랜덤" },
      ],
      d.time_mode || "fixed",
      (val) => {
        d.time_mode = val;
        renderGraph();
      }
    );
    body.appendChild(makeField("실행 시간", timeModeSel));

    if ((d.time_mode || "fixed") === "fixed") {
      const timeInput = document.createElement("input");
      timeInput.type = "time";
      timeInput.className = "wf-input";
      timeInput.value = d.fixed_time || "09:00";
      stopDragInWidget(timeInput);
      timeInput.oninput = () => {
        d.fixed_time = timeInput.value;
        updateValidationStatus();
      };
      body.appendChild(makeField("지정 시각", timeInput));
    } else {
      const rangeRow = document.createElement("div");
      rangeRow.className = "wf-2col";
      const sIn = document.createElement("input");
      sIn.type = "time";
      sIn.className = "wf-input";
      sIn.value = d.range_start || "09:00";
      stopDragInWidget(sIn);
      sIn.oninput = () => {
        d.range_start = sIn.value;
        updateValidationStatus();
      };
      const eIn = document.createElement("input");
      eIn.type = "time";
      eIn.className = "wf-input";
      eIn.value = d.range_end || "18:00";
      stopDragInWidget(eIn);
      eIn.oninput = () => {
        d.range_end = eIn.value;
        updateValidationStatus();
      };
      rangeRow.append(sIn, eIn);
      body.appendChild(makeField("랜덤 시작 ~ 종료", rangeRow));
    }
  }

  function renderNodeBody(node, body) {
    const d = node.data || (node.data = {});

    if (node.type === "trigger_weekday" || (node.type === "trigger" && d.cadence !== "interval_days")) {
      const daysWrap = document.createElement("div");
      daysWrap.className = "wf-days";
      stopDragInWidget(daysWrap);
      const dayLabels = [
        [1, "월"],
        [2, "화"],
        [3, "수"],
        [4, "목"],
        [5, "금"],
        [6, "토"],
        [7, "일"],
      ];
      const activeSet = new Set(Array.isArray(d.weekdays) ? d.weekdays : [1, 2, 3, 4, 5]);
      for (const [val, lbl] of dayLabels) {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = `wf-day-btn${activeSet.has(val) ? " active" : ""}`;
        chip.textContent = lbl;
        chip.onclick = () => {
          if (activeSet.has(val)) activeSet.delete(val);
          else activeSet.add(val);
          d.weekdays = Array.from(activeSet).sort((a, b) => a - b);
          renderGraph();
        };
        daysWrap.appendChild(chip);
      }
      body.appendChild(makeField("실행 요일", daysWrap));
      renderTriggerTimeControls(body, node, d);
      return;
    }

    if (node.type === "trigger_interval" || (node.type === "trigger" && d.cadence === "interval_days")) {
      const intIn = document.createElement("input");
      intIn.type = "number";
      intIn.min = "1";
      intIn.max = "365";
      intIn.className = "wf-input";
      intIn.value = String(d.interval_days || 1);
      stopDragInWidget(intIn);
      intIn.oninput = () => {
        d.interval_days = Math.max(1, parseInt(intIn.value || "1", 10) || 1);
        updateValidationStatus();
      };
      body.appendChild(makeField("반복 간격 (일)", intIn));
      renderTriggerTimeControls(body, node, d);
      return;
    }

    if (node.type === "business") {
      const bizOpts = [{ value: "", label: "미지정 (기본 프로필)" }];
      for (const b of sharedState.businesses || []) {
        bizOpts.push({ value: b.id, label: b.name });
      }
      const bizSel = makeCompactSelect(bizOpts, d.business_id || "", (val) => {
        d.business_id = val;
        d.preset_id = "";
        for (const n of wfState.graph?.nodes || []) {
          if (n.type === "upload_blog" && n.data?.profile_id) {
            const validIds = (getExtraProfilesForBusiness?.(val || null, n.data.platform || "naver") || []).map(
              (p) => p.id
            );
            if (!validIds.includes(n.data.profile_id)) {
              n.data.profile_id = "";
            }
          }
        }
        renderGraph();
      });
      body.appendChild(makeField("대상 업체 (브라우저 프로필)", bizSel));

      const bizObj = (sharedState.businesses || []).find((b) => b.id === d.business_id);
      const defPreset = bizObj?.default_preset_id
        ? (sharedState.presets || []).find((p) => p.id === bizObj.default_preset_id)
        : null;
      const { businessPresets, sharedPresets } = getVisiblePresetsForBusiness
        ? getVisiblePresetsForBusiness(d.business_id || "")
        : { businessPresets: [], sharedPresets: [] };

      const presetOpts = [
        {
          value: "",
          label: defPreset ? `기본 자동 (${defPreset.name})` : "프리셋 미사용",
        },
        ...businessPresets.map((p) => ({ value: p.id, label: `[전용] ${p.name}` })),
        ...sharedPresets.map((p) => ({ value: p.id, label: p.name })),
      ];
      const presetSel = makeCompactSelect(presetOpts, d.preset_id || "", (val) => {
        d.preset_id = val;
        updateValidationStatus();
      });
      body.appendChild(makeField("프리셋", presetSel));

      const loginRow = document.createElement("div");
      loginRow.className = "wf-inline-actions";
      stopDragInWidget(loginRow);
      const profMgrBtn = document.createElement("button");
      profMgrBtn.type = "button";
      profMgrBtn.className = "btn btn-secondary btn-sm wf-full-btn";
      profMgrBtn.textContent = "🌐 브라우저 프로필 관리 · 로그인 ↗";
      profMgrBtn.onclick = () => openBrowserProfileManager?.(d.business_id || null);
      loginRow.append(profMgrBtn);
      body.appendChild(loginRow);
      return;
    }

    if (node.type === "prompt_topic") {
      const topicIn = document.createElement("input");
      topicIn.type = "text";
      topicIn.className = "wf-input";
      topicIn.placeholder = "생성할 글/카드뉴스 주제 *";
      topicIn.value = d.topic || "";
      stopDragInWidget(topicIn);
      topicIn.oninput = () => {
        d.topic = topicIn.value;
        updateValidationStatus();
      };
      body.appendChild(makeField("주제", topicIn));

      const cp = document.createElement("textarea");
      cp.rows = 2;
      cp.className = "wf-input wf-textarea";
      cp.placeholder = "추가 커스텀 프롬프트 (선택)";
      cp.value = d.custom_prompt || "";
      stopDragInWidget(cp);
      cp.oninput = () => {
        d.custom_prompt = cp.value;
      };
      body.appendChild(makeField("커스텀 프롬프트", cp));
      return;
    }

    if (node.type === "prompt_queue") {
      const q = Array.isArray(d.queue) ? d.queue : [];
      const remaining = q.filter((x) => !x.completed);
      const summary = document.createElement("div");
      summary.className = "wf-summary-box";
      summary.innerHTML = `<strong>대기 ${remaining.length} / 전체 ${q.length}개</strong><span>${
        remaining[0]?.topic ? `다음: ${remaining[0].topic}` : "대기열 항목을 추가해 주세요"
      }</span>`;
      body.appendChild(summary);

      const editBtn = document.createElement("button");
      editBtn.type = "button";
      editBtn.className = "btn btn-secondary btn-sm wf-full-btn";
      editBtn.textContent = "📋 큐 편집 · 일괄 붙여넣기";
      stopDragInWidget(editBtn);
      editBtn.onclick = () => openQueueModal(node.id);
      body.appendChild(editBtn);

      const cp = document.createElement("textarea");
      cp.rows = 2;
      cp.className = "wf-input wf-textarea";
      cp.placeholder = "공통 커스텀 프롬프트 (선택)";
      cp.value = d.custom_prompt || "";
      stopDragInWidget(cp);
      cp.oninput = () => {
        d.custom_prompt = cp.value;
      };
      body.appendChild(makeField("공통 프롬프트", cp));
      return;
    }

    if (node.type === "trend_source") {
      const reports = wfState.trendReports || [];
      const repOpts = [{ value: "", label: reports.length > 0 ? "저장된 트렌드 리포트 선택..." : "저장된 리포트 없음" }];
      for (const rep of reports) {
        const kwCnt = Array.isArray(rep.keywords) ? rep.keywords.length : 0;
        const recCnt = Array.isArray(rep.recommendations) ? rep.recommendations.length : 0;
        repOpts.push({
          value: rep.id,
          label: `${rep.title} (${kwCnt}키워드·${recCnt}주제)`,
        });
      }
      if (d.report_id && !repOpts.some((o) => o.value === d.report_id)) {
        repOpts.push({
          value: d.report_id,
          label: `${d.report_title || d.report_id} (삭제됨)`,
        });
      }

      const repSel = makeCompactSelect(repOpts, d.report_id || "", (val) => {
        d.report_id = val;
        const found = reports.find((r) => r.id === val);
        if (found) {
          syncTrendNodeFromReport(d, found, false);
        } else {
          d.report_title = "";
          d.queue = [];
          d.topic = "";
          d.selected_rec_id = "";
        }
        renderGraph();
      });
      body.appendChild(makeField("트렌드 리포트", repSel));

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          [
            { value: "sequential", label: "추천 순차 공급" },
            { value: "single", label: "단일 주제 고정" },
          ],
          d.serve_mode || "sequential",
          (val) => {
            d.serve_mode = val;
            renderGraph();
          }
        ),
        makeCompactSelect(
          [
            { value: "all", label: "전체 추천" },
            { value: "blog", label: "블로그용만" },
            { value: "cardnews", label: "카드뉴스용만" },
          ],
          d.format_filter || "all",
          (val) => {
            d.format_filter = val;
            const found = reports.find((r) => r.id === d.report_id);
            if (found) syncTrendNodeFromReport(d, found, true);
            renderGraph();
          }
        )
      );
      body.appendChild(makeField("공급 방식 · 필터", twoCol));

      const q = Array.isArray(d.queue) ? d.queue : [];
      if (d.serve_mode === "single" && q.length > 0) {
        const recSel = makeCompactSelect(
          q.map((item, idx) => ({ value: item.id, label: `${idx + 1}. ${item.topic}` })),
          d.selected_rec_id || q[0].id,
          (val) => {
            d.selected_rec_id = val;
            const found = q.find((item) => item.id === val);
            if (found) d.topic = found.topic;
            updateValidationStatus();
          }
        );
        body.appendChild(makeField("사용할 추천 주제", recSel));
      }

      const activeReport = reports.find((r) => r.id === d.report_id);
      const remaining = q.filter((x) => !x.completed);
      const summary = document.createElement("div");
      summary.className = "wf-summary-box";
      const topKws = (activeReport?.primary_keywords || []).slice(0, 3).join(", ");
      const headLine = activeReport
        ? `대기 ${remaining.length} / 전체 ${q.length}개`
        : d.report_id
          ? `연결된 주제 ${q.length}개`
          : "리포트를 선택하세요";
      const subLine =
        d.serve_mode === "single"
          ? d.topic || remaining[0]?.topic || "추천 주제 없음"
          : remaining[0]?.topic
            ? `다음: ${remaining[0].topic}${topKws ? ` (${topKws})` : ""}`
            : topKws || "트렌드 스튜디오에서 먼저 데이터를 추출·저장하세요";
      const strongEl = document.createElement("strong");
      strongEl.textContent = headLine;
      const spanEl = document.createElement("span");
      spanEl.textContent = subLine;
      summary.append(strongEl, spanEl);
      body.appendChild(summary);

      const ctxChk = document.createElement("label");
      ctxChk.className = "check-option check-option-sm";
      stopDragInWidget(ctxChk);
      const ctxCb = document.createElement("input");
      ctxCb.type = "checkbox";
      ctxCb.checked = d.include_trend_context !== false;
      ctxCb.onchange = () => {
        d.include_trend_context = ctxCb.checked;
        if (activeReport) {
          syncTrendNodeFromReport(d, activeReport, true);
          renderGraph();
        }
      };
      ctxChk.append(ctxCb, document.createTextNode("검색량·키워드 근거 프롬프트 자동 포함"));
      body.appendChild(ctxChk);

      const btnRow = document.createElement("div");
      btnRow.className = "wf-inline-actions";
      stopDragInWidget(btnRow);

      const editBtn = document.createElement("button");
      editBtn.type = "button";
      editBtn.className = "btn btn-secondary btn-sm";
      editBtn.style.flex = "1";
      editBtn.textContent = "📋 주제 목록 편집";
      editBtn.onclick = () => openQueueModal(node.id);

      const syncBtn = document.createElement("button");
      syncBtn.type = "button";
      syncBtn.className = "btn btn-ghost btn-sm";
      syncBtn.title = "저장된 트렌드 리포트에서 최신 추천 목록 다시 불러오기";
      syncBtn.textContent = "↻ 동기화";
      syncBtn.onclick = async () => {
        await loadTrendReports();
        const found = (wfState.trendReports || []).find((r) => r.id === d.report_id);
        if (found) {
          syncTrendNodeFromReport(d, found, true);
          renderGraph();
          showToast("트렌드 리포트 주제를 동기화했습니다.");
        } else {
          renderGraph();
          showToast("동기화할 리포트를 찾지 못했습니다.");
        }
      };
      btnRow.append(editBtn, syncBtn);
      body.appendChild(btnRow);

      if (reports.length === 0) {
        const goTrendBtn = document.createElement("button");
        goTrendBtn.type = "button";
        goTrendBtn.className = "btn btn-ghost btn-sm wf-full-btn";
        goTrendBtn.textContent = "📈 트렌드 분석 스튜디오에서 추출하기 →";
        stopDragInWidget(goTrendBtn);
        goTrendBtn.onclick = () => bridge.setStageTab?.("trend");
        body.appendChild(goTrendBtn);
      }

      const cp = document.createElement("textarea");
      cp.rows = 2;
      cp.className = "wf-input wf-textarea";
      cp.placeholder = "추가 공통 지시사항 (선택)";
      cp.value = d.custom_prompt || "";
      stopDragInWidget(cp);
      cp.oninput = () => {
        d.custom_prompt = cp.value;
      };
      body.appendChild(makeField("공통 추가 프롬프트", cp));
      return;
    }

    if (node.type === "confirmed_source") {
      const eligible = getConfirmedPostsForSourceNode(node.id);
      const box = document.createElement("div");
      box.className = "wf-summary-box";
      const previewList = eligible
        .slice(0, 3)
        .map((p, i) => `${i + 1}. ${p.title || p.topic}`)
        .join("\n");
      box.innerHTML = `<strong>승인됨·미업로드 ${eligible.length}건</strong><span>${
        eligible.length > 0
          ? previewList.replace(/</g, "&lt;").replace(/\n/g, "<br>")
          : "승인된 미업로드 글이 없습니다. 아래 버튼으로 승인 글을 지정하세요."
      }</span>`;
      body.appendChild(box);

      const manageBtn = document.createElement("button");
      manageBtn.type = "button";
      manageBtn.className = "btn btn-secondary btn-sm wf-full-btn";
      manageBtn.textContent = "✅ 승인 글 관리 · 선택";
      stopDragInWidget(manageBtn);
      manageBtn.onclick = () => openConfirmModal(node.id);
      body.appendChild(manageBtn);
      return;
    }

    if (node.type === "gen_blog") {
      body.appendChild(
        makeField(
          "AI 모델",
          makeCompactSelect(
            [
              { value: "", label: "전역 설정 따름" },
              ...(Array.isArray(bridge.getModelPresets?.()) ? bridge.getModelPresets() : []),
            ],
            d.model || "",
            (val) => {
              d.model = val;
            }
          )
        )
      );

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          [
            { value: "auto", label: "자동 (글 길이 5~8장)" },
            { value: "0", label: "이미지 0장" },
            { value: "1", label: "이미지 1장" },
            { value: "2", label: "이미지 2장" },
            { value: "3", label: "이미지 3장" },
            { value: "4", label: "이미지 4장" },
            { value: "5", label: "이미지 5장" },
            { value: "6", label: "이미지 6장" },
            { value: "7", label: "이미지 7장" },
            { value: "8", label: "이미지 8장" },
            { value: "10", label: "이미지 10장" },
          ],
          d.auto_image_dynamic || d.auto_image_count === "auto"
            ? "auto"
            : String(d.auto_image_count ?? "auto"),
          (val) => {
            if (val === "auto") {
              d.auto_image_dynamic = true;
              d.auto_image_count = "auto";
            } else {
              d.auto_image_dynamic = false;
              d.auto_image_count = parseInt(val, 10) || 0;
            }
          }
        ),
        makeCompactSelect(
          [
            { value: "deapi", label: "deAPI" },
            { value: "kie", label: "Kie.ai" },
            { value: "web", label: "웹 검색" },
          ],
          d.image_provider === "antigravity" || !d.image_provider ? "deapi" : d.image_provider,
          (val) => {
            d.image_provider = val;
          }
        )
      );
      body.appendChild(makeField("이미지 장수 · 엔진", twoCol));

      body.appendChild(
        makeField(
          "업체 사진 참조",
          makeCompactSelect(
            [
              { value: "auto", label: "자동 판단" },
              { value: "always_img2img", label: "항상 img2img" },
              { value: "txt2img_only", label: "텍스트만 참고" },
            ],
            d.image_ref_mode || "auto",
            (val) => {
              d.image_ref_mode = val;
            }
          )
        )
      );

      const chkLbl = document.createElement("label");
      chkLbl.className = "check-option check-option-sm";
      stopDragInWidget(chkLbl);
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = Boolean(d.auto_confirm);
      cb.onchange = () => {
        d.auto_confirm = cb.checked;
      };
      chkLbl.append(cb, document.createTextNode("생성 후 자동 '발행 승인'"));
      body.appendChild(chkLbl);
      return;
    }

    if (node.type === "gen_cardnews") {
      const modes =
        wfState.cardnewsConfig?.modes?.length > 0
          ? wfState.cardnewsConfig.modes
          : [
              { id: "info_card", name: "정보형 카드뉴스" },
              { id: "swipe_comic", name: "넘겨보는 만화 · 인스타툰" },
              { id: "magazine_photo", name: "감성 매거진 · 업체 홍보" },
              { id: "checklist_tips", name: "체크리스트 · 비교/꿀팁" },
            ];
      const specs =
        wfState.cardnewsConfig?.specs?.length > 0
          ? wfState.cardnewsConfig.specs
          : [
              { id: "ig_4_5", name: "4:5 피드" },
              { id: "ig_1_1", name: "1:1 정사각" },
              { id: "ig_9_16", name: "9:16 릴스" },
            ];

      body.appendChild(
        makeField(
          "모드",
          makeCompactSelect(
            modes.map((m) => ({ value: m.id, label: m.name })),
            d.mode_id || modes[0].id,
            (val) => {
              d.mode_id = val;
            }
          )
        )
      );

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          specs.map((s) => ({ value: s.id, label: s.name })),
          d.spec_id || specs[0].id,
          (val) => {
            d.spec_id = val;
          }
        ),
        makeCompactSelect(
          [3, 4, 5, 6, 7, 8, 9, 10].map((n) => ({ value: String(n), label: `${n}장` })),
          String(d.slide_count || 6),
          (val) => {
            d.slide_count = parseInt(val, 10) || 6;
          }
        )
      );
      body.appendChild(makeField("규격 · 장수", twoCol));

      body.appendChild(
        makeField(
          "이미지 엔진",
          makeCompactSelect(
            [
              { value: "deapi", label: "deAPI" },
              { value: "kie", label: "Kie.ai" },
            ],
            d.image_provider === "antigravity" || !d.image_provider ? "deapi" : d.image_provider,
            (val) => {
              d.image_provider = val;
            }
          )
        )
      );

      const chkLbl = document.createElement("label");
      chkLbl.className = "check-option check-option-sm";
      stopDragInWidget(chkLbl);
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = d.generate_images !== false;
      cb.onchange = () => {
        d.generate_images = cb.checked;
      };
      chkLbl.append(cb, document.createTextNode("슬라이드 이미지까지 생성"));
      body.appendChild(chkLbl);
      return;
    }

    if (node.type === "confirmed_cardnews") {
      const decks = window.CardNewsStudio?.getDecks?.() || [];
      const confirmedCount = decks.filter((dk) => dk && dk.confirmed).length;
      const hint = document.createElement("div");
      hint.className = "wf-hint";
      hint.textContent = `승인(Confirm)된 카드뉴스 ${confirmedCount}건 대기 중 (카드뉴스 스튜디오 미리보기에서 '발행 승인' 체크)`;
      body.appendChild(hint);
      return;
    }

    if (node.type === "confirmed_shorts") {
      const projs = window.ShortsStudio?.getProjects?.() || [];
      const confirmedCount = projs.filter((pr) => pr && pr.confirmed).length;
      const hint = document.createElement("div");
      hint.className = "wf-hint";
      hint.textContent = `승인(Confirm)된 쇼츠 영상 ${confirmedCount}건 대기 중 (쇼츠 스튜디오에서 '발행 승인' 체크)`;
      body.appendChild(hint);
      return;
    }

    if (node.type === "gen_shorts") {
      const hasKie = Boolean(String(bridge.getImageSettings?.()?.kie_api_key || "").trim());
      if (!hasKie) {
        const warn = document.createElement("div");
        warn.className = "wf-kie-warn";
        const span = document.createElement("span");
        span.textContent = "Kie.ai API 키 미설정 (영상 전용)";
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn btn-primary btn-sm";
        btn.textContent = "키 입력";
        stopDragInWidget(btn);
        btn.onclick = () => bridge.openSettingsModal?.({ focusKie: true });
        warn.append(span, btn);
        body.appendChild(warn);
      }

      const liveModels = window.ShortsStudio?.getModels?.() || [];
      const presetModels =
        liveModels.length > 0
          ? liveModels.map((m) => ({
              value: m.id,
              label: m.name,
              group: m.group || "",
            }))
          : [
              { value: "bytedance/seedance-2-fast", label: "Seedance 2.0 Fast (추천)", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2-mini", label: "Seedance 2.0 Mini (가성비)", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2", label: "Seedance 2.0", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2-5-flash", label: "Seedance 2.5 Flash", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2-5", label: "Seedance 2.5", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2-6-flash", label: "Seedance 2.6 Flash", group: "Seedance 2.x" },
              { value: "bytedance/seedance-2-6", label: "Seedance 2.6", group: "Seedance 2.x" },
              { value: "muse/video-2-0", label: "Muse Video 2.0 (Meta)", group: "레퍼런스 지원" },
              { value: "happywan/video", label: "HappyWan Video", group: "레퍼런스 지원" },
              { value: "happywan/video-prime", label: "HappyWan Video Prime", group: "레퍼런스 지원" },
              { value: "pixverse-v7/reference-to-video", label: "PixVerse V7 R2V", group: "레퍼런스 지원" },
              { value: "kling-4.0/reference-to-video", label: "Kling 4.0 R2V", group: "레퍼런스 지원" },
              { value: "wan/2-7-r2v", label: "Alibaba Wan 2.7 R2V", group: "레퍼런스 지원" },
              { value: "ltx/2-5-fast-audio-to-video", label: "LTX 2.5 Fast Audio-to-Video", group: "레퍼런스 지원" },
            ];
      if (d.model && !presetModels.some((m) => m.value === d.model)) {
        presetModels.push({ value: d.model, label: d.model, group: "커스텀" });
      }
      const getResOpts = (modelId) => {
        const liveFull = liveModels.find((m) => m.id === modelId);
        const raw = window.ShortsPure?.getModelResolutionOptions?.(liveFull || modelId) || ["480p", "720p", "1080p", "4k"];
        const isFixed = raw.length <= 1;
        const defaultRes = liveFull?.default_resolution || (raw.includes("720p") ? "720p" : raw[0]);
        return raw.map((r) => ({
          value: r,
          label:
            window.ShortsPure?.formatResolutionLabel?.(r, { isDefault: r === defaultRes, isFixed }) ||
            r,
        }));
      };
      const getDurOpts = (modelId, resolution = null) => {
        const liveFull = liveModels.find((m) => m.id === modelId);
        const raw = window.ShortsPure?.getModelDurationOptions?.(liveFull || modelId, resolution) || [5, 6, 8, 10, 12, 15, 20, 30];
        return raw.map((n) => ({ value: String(n), label: `${n}초` }));
      };
      const initModelId = d.model || "bytedance/seedance-2-fast";
      const initResOpts = getResOpts(initModelId);
      const initResVal =
        window.ShortsPure?.pickNearestResolution?.(
          initResOpts.map((o) => o.value),
          d.resolution || "720p",
          "720p"
        ) ?? (d.resolution || "720p");
      d.resolution = initResVal;
      const syncDurSelectFor = (modelId, resolution) => {
        const nextOpts = getDurOpts(modelId, resolution);
        const nextNums = nextOpts.map((o) => Number(o.value));
        const nextVal =
          window.ShortsPure?.pickNearestDuration?.(nextNums, d.duration_sec || 8, nextNums[0]) ??
          nextNums[0];
        durSelect.innerHTML = "";
        for (const o of nextOpts) {
          const opt = document.createElement("option");
          opt.value = o.value;
          opt.textContent = o.label;
          durSelect.appendChild(opt);
        }
        durSelect.value = String(nextVal);
        d.duration_sec = nextVal;
      };
      const resSelect = makeCompactSelect(initResOpts, initResVal, (val) => {
        d.resolution = val;
        syncDurSelectFor(d.model || "bytedance/seedance-2-fast", val);
      });
      resSelect.disabled = initResOpts.length <= 1;
      const initDurOpts = getDurOpts(initModelId, initResVal);
      const durSelect = makeCompactSelect(
        initDurOpts,
        String(
          window.ShortsPure?.pickNearestDuration?.(
            initDurOpts.map((o) => Number(o.value)),
            d.duration_sec || 8,
            8
          ) ?? (d.duration_sec || 8)
        ),
        (val) => {
          d.duration_sec = parseInt(val, 10) || 8;
        }
      );
      body.appendChild(
        makeField(
          "Kie.ai 모델",
          makeCompactSelect(presetModels, initModelId, (val) => {
            d.model = val;
            const nextResOpts = getResOpts(val);
            const nextResVals = nextResOpts.map((o) => o.value);
            const nextRes =
              window.ShortsPure?.pickNearestResolution?.(nextResVals, d.resolution || "720p", "720p") ??
              nextResVals[0];
            resSelect.innerHTML = "";
            for (const o of nextResOpts) {
              const opt = document.createElement("option");
              opt.value = o.value;
              opt.textContent = o.label;
              resSelect.appendChild(opt);
            }
            resSelect.value = nextRes;
            resSelect.disabled = nextResOpts.length <= 1;
            d.resolution = nextRes;
            syncDurSelectFor(val, nextRes);
          })
        )
      );

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          [
            { value: "9:16", label: "9:16 세로" },
            { value: "16:9", label: "16:9 가로" },
            { value: "1:1", label: "1:1 정사각" },
          ],
          d.aspect_ratio || "9:16",
          (val) => {
            d.aspect_ratio = val;
          }
        ),
        durSelect
      );
      body.appendChild(makeField("비율 · 길이", twoCol));

      const resSceneCol = document.createElement("div");
      resSceneCol.className = "wf-2col";
      resSceneCol.append(
        resSelect,
        makeCompactSelect(
          [1, 2, 3, 4].map((n) => ({ value: String(n), label: `${n}씬` })),
          String(d.scene_count || 1),
          (val) => {
            d.scene_count = parseInt(val, 10) || 1;
          }
        )
      );
      body.appendChild(makeField("해상도 · 씬 개수", resSceneCol));

      const audioLbl = document.createElement("label");
      audioLbl.className = "check-option check-option-sm";
      stopDragInWidget(audioLbl);
      const audioCb = document.createElement("input");
      audioCb.type = "checkbox";
      audioCb.checked = d.with_audio !== false;
      audioCb.onchange = () => {
        d.with_audio = audioCb.checked;
      };
      audioLbl.append(audioCb, document.createTextNode("오디오 포함 (지원 모델)"));
      body.appendChild(audioLbl);
      return;
    }

    const buildProfileOptions = (activeBizId, platform, currentProfileId) => {
      const list =
        getSelectableBrowserProfiles?.(activeBizId, platform) || [
          { id: "", label: "기본 브라우저 프로필" },
          ...(getExtraProfilesForBusiness?.(activeBizId, platform) || []).map((p) => ({
            id: p.id,
            label: p.account ? `${p.label} (${p.account})` : p.label,
          })),
        ];
      const opts = list.map((p) => ({ value: p.id || "", label: p.label }));
      if (currentProfileId && !opts.some((o) => o.value === currentProfileId)) {
        opts.push({ value: currentProfileId, label: `알 수 없는 프로필 (${currentProfileId})` });
      }
      return opts;
    };

    const renderWorkflowTargetRows = ({
      targets,
      platformOptions,
      activeBizId,
      showFbUrl = false,
      showYtVis = false,
      onSync,
    }) => {
      const listWrap = document.createElement("div");
      listWrap.className = "wf-target-list";
      stopDragInWidget(listWrap);

      targets.forEach((t, idx) => {
        const row = document.createElement("div");
        row.className = "wf-target-row";

        const top = document.createElement("div");
        top.className = "wf-inline-actions";
        const platSel = makeCompactSelect(platformOptions, t.platform || platformOptions[0].value, (val) => {
          t.platform = val;
          if (val === "youtube" && !t.visibility) t.visibility = "public";
          onSync();
          renderGraph();
        });
        platSel.style.flex = "1";

        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "btn btn-ghost btn-sm";
        rmBtn.textContent = "×";
        rmBtn.title = "업로드 대상 제거";
        rmBtn.disabled = targets.length <= 1;
        stopDragInWidget(rmBtn);
        rmBtn.onclick = () => {
          if (targets.length <= 1) return;
          targets.splice(idx, 1);
          onSync();
          renderGraph();
        };
        top.append(platSel, rmBtn);
        row.appendChild(top);

        const profRow = document.createElement("div");
        profRow.className = "wf-inline-actions";
        const profSel = makeCompactSelect(
          buildProfileOptions(activeBizId, t.platform, t.profile_id || ""),
          t.profile_id || "",
          (val) => {
            t.profile_id = val;
            onSync();
            updateValidationStatus();
          }
        );
        profSel.style.flex = "1";
        profSel.title = "이 업로드에 사용할 Chrome 브라우저 프로필";

        const loginBtn = document.createElement("button");
        loginBtn.type = "button";
        loginBtn.className = "btn btn-ghost btn-sm";
        loginBtn.textContent = "로그인";
        loginBtn.title = "선택한 브라우저 프로필로 로그인 창 열기";
        stopDragInWidget(loginBtn);
        loginBtn.onclick = () =>
          void triggerPlatformLoginForBusiness?.(t.platform, activeBizId, t.profile_id || null);

        profRow.append(profSel, loginBtn);
        row.appendChild(profRow);

        if (showFbUrl && t.platform === "facebook") {
          const fbIn = document.createElement("input");
          fbIn.type = "text";
          fbIn.className = "wf-input";
          fbIn.placeholder = "페이스북 페이지 URL (비우면 개인 피드)";
          fbIn.value = t.target_url || "";
          stopDragInWidget(fbIn);
          fbIn.oninput = () => {
            t.target_url = fbIn.value;
            onSync();
          };
          row.appendChild(fbIn);
        }

        if (showYtVis && t.platform === "youtube") {
          const visSel = makeCompactSelect(
            [
              { value: "public", label: "유튜브 공개" },
              { value: "unlisted", label: "일부 공개" },
              { value: "private", label: "비공개" },
            ],
            t.visibility || "public",
            (val) => {
              t.visibility = val;
              onSync();
            }
          );
          row.appendChild(visSel);
        }

        listWrap.appendChild(row);
      });

      body.appendChild(makeField("업로드 대상 · 브라우저 프로필", listWrap));

      const footerRow = document.createElement("div");
      footerRow.className = "wf-inline-actions";
      stopDragInWidget(footerRow);

      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "btn btn-secondary btn-sm";
      addBtn.style.flex = "1";
      addBtn.textContent = "+ 대상 추가 (멀티 프로필)";
      addBtn.onclick = () => {
        const nextPlat =
          platformOptions.find((o) => !targets.some((t) => t.platform === o.value))?.value ||
          platformOptions[0].value;
        targets.push({
          platform: nextPlat,
          profile_id: "",
          target_url: "",
          visibility: nextPlat === "youtube" ? "public" : "",
        });
        onSync();
        renderGraph();
      };

      const mgrBtn = document.createElement("button");
      mgrBtn.type = "button";
      mgrBtn.className = "btn btn-ghost btn-sm";
      mgrBtn.textContent = "프로필 관리 ↗";
      mgrBtn.onclick = () => openBrowserProfileManager?.(activeBizId);

      footerRow.append(addBtn, mgrBtn);
      body.appendChild(footerRow);
    };

    if (node.type === "upload_sns") {
      if (!Array.isArray(d.targets) || d.targets.length === 0) {
        const legacyPlats =
          Array.isArray(d.platforms) && d.platforms.length > 0 ? d.platforms : ["instagram"];
        d.targets = legacyPlats.map((p) => ({
          platform: p,
          profile_id: d.profile_id || "",
          target_url: p === "facebook" ? d.facebook_page_url || "" : "",
          visibility: "",
        }));
      }
      const syncSnsLegacy = () => {
        d.platforms = Array.from(new Set(d.targets.map((t) => t.platform).filter(Boolean)));
        const fbTarget = d.targets.find((t) => t.platform === "facebook" && t.target_url);
        d.facebook_page_url = fbTarget ? fbTarget.target_url : "";
      };
      const bizNode =
        sg.findInputSourceNode(wfState.graph, node.id, "business") ||
        (wfState.graph?.nodes || []).find((n) => n.type === "business");
      const activeBizId = (bizNode?.data?.business_id || "").trim() || null;

      renderWorkflowTargetRows({
        targets: d.targets,
        platformOptions: [
          { value: "instagram", label: "인스타그램" },
          { value: "facebook", label: "페이스북" },
          { value: "threads", label: "쓰레드" },
        ],
        activeBizId,
        showFbUrl: true,
        showYtVis: false,
        onSync: syncSnsLegacy,
      });
      return;
    }

    if (node.type === "upload_shorts") {
      if (!Array.isArray(d.targets) || d.targets.length === 0) {
        d.targets = [{ platform: "youtube", profile_id: "", target_url: "", visibility: "public" }];
      }
      const bizNode =
        sg.findInputSourceNode(wfState.graph, node.id, "business") ||
        (wfState.graph?.nodes || []).find((n) => n.type === "business");
      const activeBizId = (bizNode?.data?.business_id || "").trim() || null;

      renderWorkflowTargetRows({
        targets: d.targets,
        platformOptions: [
          { value: "youtube", label: "유튜브 쇼츠" },
          { value: "tiktok", label: "틱톡" },
          { value: "instagram", label: "인스타그램 릴스" },
          { value: "threads", label: "쓰레드" },
          { value: "naver_tv", label: "네이버TV" },
        ],
        activeBizId,
        showFbUrl: false,
        showYtVis: true,
        onSync: () => updateValidationStatus(),
      });
      return;
    }

    if (node.type === "upload_blog") {
      const platform = d.platform || "naver";
      const bizNode =
        sg.findInputSourceNode(wfState.graph, node.id, "business") ||
        (wfState.graph?.nodes || []).find((n) => n.type === "business");
      const activeBizId = (bizNode?.data?.business_id || "").trim() || null;

      body.appendChild(
        makeField(
          "플랫폼",
          makeCompactSelect(
            [
              { value: "naver", label: "네이버 블로그" },
              { value: "tistory", label: "티스토리" },
            ],
            platform,
            (val) => {
              d.platform = val;
              renderGraph();
            }
          )
        )
      );

      // Always explicitly show browser profile selector (never hidden)
      const profOpts = buildProfileOptions(activeBizId, platform, d.profile_id || "");
      const profRow = document.createElement("div");
      profRow.className = "wf-inline-actions";
      const profSel = makeCompactSelect(profOpts, d.profile_id || "", (val) => {
        d.profile_id = val;
        refreshConfirmedSourceNodes();
      });
      profSel.style.flex = "1";
      const loginBtn = document.createElement("button");
      loginBtn.type = "button";
      loginBtn.className = "btn btn-ghost btn-sm";
      loginBtn.textContent = "로그인";
      loginBtn.title = "선택한 브라우저 프로필의 Chrome 로그인 창 열기";
      stopDragInWidget(loginBtn);
      loginBtn.onclick = () =>
        void triggerPlatformLoginForBusiness?.(platform, activeBizId, d.profile_id || null);
      const mgrBtn = document.createElement("button");
      mgrBtn.type = "button";
      mgrBtn.className = "btn btn-ghost btn-sm";
      mgrBtn.textContent = "관리";
      mgrBtn.title = "업체 브라우저 프로필 관리로 이동";
      stopDragInWidget(mgrBtn);
      mgrBtn.onclick = () => openBrowserProfileManager?.(activeBizId);
      profRow.append(profSel, loginBtn, mgrBtn);
      body.appendChild(makeField("브라우저 프로필", profRow));

      if (platform === "tistory") {
        const urlIn = document.createElement("input");
        urlIn.type = "text";
        urlIn.className = "wf-input";
        urlIn.placeholder = "https://myblog.tistory.com (선택)";
        urlIn.value = d.blog_url || "";
        stopDragInWidget(urlIn);
        urlIn.oninput = () => {
          d.blog_url = urlIn.value;
          refreshConfirmedSourceNodes();
        };
        body.appendChild(makeField("티스토리 주소", urlIn));
      }

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          [
            { value: "draft", label: "임시저장" },
            { value: "publish", label: "바로 발행" },
          ],
          d.mode || "draft",
          (val) => {
            d.mode = val;
          }
        ),
        makeCompactSelect(
          [
            { value: "public", label: "전체 공개" },
            { value: "buddy", label: "이웃" },
            { value: "mutual_buddy", label: "서로이웃" },
            { value: "private", label: "비공개" },
          ],
          d.visibility || "public",
          (val) => {
            d.visibility = val;
          }
        )
      );
      body.appendChild(makeField("발행 · 공개", twoCol));

      const catIn = document.createElement("input");
      catIn.type = "text";
      catIn.className = "wf-input";
      catIn.placeholder = "카테고리 (선택)";
      catIn.value = d.category || "";
      stopDragInWidget(catIn);
      catIn.oninput = () => {
        d.category = catIn.value;
      };
      body.appendChild(makeField("카테고리", catIn));
      return;
    }

    if (node.type === "analyze_trend") {
      const trendCfg = bridge.getTrendSettings?.() || {};
      const hasNaverOa = Boolean(
        trendCfg.naver_client_id?.trim() && trendCfg.naver_client_secret?.trim()
      );
      const hasNaverAd = Boolean(
        trendCfg.naver_ad_api_key?.trim() &&
          trendCfg.naver_ad_secret_key?.trim() &&
          trendCfg.naver_ad_customer_id?.trim()
      );
      if (!hasNaverOa || !hasNaverAd) {
        const warnRow = document.createElement("div");
        warnRow.className = "wf-summary-box wf-trend-warn-box";
        stopDragInWidget(warnRow);
        const wStrong = document.createElement("strong");
        wStrong.textContent = "⚠️ 네이버 API 일부/전체 미연동";
        const wBtn = document.createElement("button");
        wBtn.type = "button";
        wBtn.className = "btn btn-secondary btn-sm";
        wBtn.textContent = "API 설정";
        wBtn.onclick = () => bridge.openSettingsModal?.({ focusNaverTrend: true });
        warnRow.append(wStrong, wBtn);
        body.appendChild(warnRow);
      }

      const extPromptSrc = sg.findInputSourceNode(wfState.graph, node.id, "prompt_data");
      if (extPromptSrc) {
        const linkedHint = document.createElement("div");
        linkedHint.className = "wf-summary-box";
        const ls = document.createElement("strong");
        ls.textContent = "외부 주제/큐 연결됨";
        const lsp = document.createElement("span");
        lsp.textContent = "연결된 Serve Node 주제를 분석 프롬프트로 사용합니다 (아래 칸 입력 시 우선 적용).";
        linkedHint.append(ls, lsp);
        body.appendChild(linkedHint);
      }

      const promptIn = document.createElement("textarea");
      promptIn.rows = 2;
      promptIn.className = "wf-input wf-textarea";
      promptIn.placeholder = extPromptSrc
        ? "추가/덮어쓸 분석 프롬프트 (선택)"
        : "분석 프롬프트 (예: 우리 매장 업종 블루오션 키워드 추천) *";
      promptIn.value = d.prompt || "";
      stopDragInWidget(promptIn);
      promptIn.oninput = () => {
        d.prompt = promptIn.value;
        updateValidationStatus();
      };
      body.appendChild(makeField("트렌드 분석 프롬프트", promptIn));

      const kwIn = document.createElement("input");
      kwIn.type = "text";
      kwIn.className = "wf-input";
      kwIn.placeholder = "비교 키워드 (쉼표 구분, 선택)";
      kwIn.value = d.manual_keywords || "";
      stopDragInWidget(kwIn);
      kwIn.oninput = () => {
        d.manual_keywords = kwIn.value;
        updateValidationStatus();
      };
      body.appendChild(makeField("직접 비교 키워드", kwIn));

      const twoCol = document.createElement("div");
      twoCol.className = "wf-2col";
      twoCol.append(
        makeCompactSelect(
          [
            { value: "1m", label: "최근 1개월" },
            { value: "3m", label: "최근 3개월" },
            { value: "1y", label: "최근 1년" },
          ],
          d.range || "3m",
          (val) => {
            d.range = val;
          }
        ),
        makeCompactSelect(
          [
            { value: "KR", label: "한국 (KR)" },
            { value: "US", label: "글로벌 (US)" },
          ],
          d.geo || "KR",
          (val) => {
            d.geo = val;
          }
        )
      );
      body.appendChild(makeField("기간 · 지역", twoCol));

      const downstream = sg.findDownstreamNodes(wfState.graph, node.id, "prompt_data");
      if (downstream.length > 0) {
        body.appendChild(
          makeField(
            "공급 포맷 우선순위",
            makeCompactSelect(
              [
                { value: "all", label: "다운스트림 자동 맞춤" },
                { value: "blog", label: "블로그 추천 우선" },
                { value: "cardnews", label: "카드뉴스 추천 우선" },
              ],
              d.format_filter || "all",
              (val) => {
                d.format_filter = val;
              }
            )
          )
        );
        const chkLbl = document.createElement("label");
        chkLbl.className = "check-option check-option-sm";
        stopDragInWidget(chkLbl);
        const cb = document.createElement("input");
        cb.type = "checkbox";
        cb.checked = d.include_trend_context !== false;
        cb.onchange = () => {
          d.include_trend_context = cb.checked;
        };
        chkLbl.append(cb, document.createTextNode("분석된 검색량·키워드 근거 프롬프트 포함"));
        body.appendChild(chkLbl);
      }
    }

    if (node.type === "content_agent") {
      const box = document.createElement("div");
      box.className = "wf-summary-box";
      stopDragInWidget(box);
      const st = document.createElement("strong");
      st.textContent = "AI 총괄 에이전트 자동 연동";
      const sp = document.createElement("span");
      sp.textContent = d.agent_id
        ? `에이전트 ID: ${d.agent_id} · 실행 주기·전략은 AI 에이전트 탭에서 자동 최적화됩니다.`
        : "AI 에이전트 탭에서 생성된 에이전트가 자동으로 동기화됩니다.";
      box.append(st, sp);
      body.appendChild(box);

      const openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "btn btn-secondary btn-sm";
      openBtn.textContent = "AI 에이전트 탭에서 열기";
      stopDragInWidget(openBtn);
      openBtn.onclick = () => {
        bridge.setStageTab?.("agent");
      };
      body.appendChild(openBtn);
    }
  }

  function refreshConfirmedSourceNodes() {
    for (const n of wfState.graph.nodes) {
      if (n.type === "confirmed_source") {
        const nodeEl = els.nodesLayer?.querySelector(`[data-node-id="${n.id}"] .wf-node-body`);
        if (nodeEl) {
          nodeEl.innerHTML = "";
          renderNodeBody(n, nodeEl);
        }
      }
    }
  }

  function handlePortPointerDown(e, node, port, direction) {
    e.stopPropagation();
    e.preventDefault();

    // Support click-to-connect if a pending port is already selected
    if (wfState.pendingWire && wfState.pendingWire.nodeId !== node.id) {
      const p = wfState.pendingWire;
      if (p.direction !== direction) {
        const from = direction === "out" ? { nodeId: node.id, portId: port.id } : p;
        const to = direction === "in" ? { nodeId: node.id, portId: port.id } : p;
        const res = sg.addEdge(wfState.graph, from.nodeId, from.portId, to.nodeId, to.portId);
        wfState.pendingWire = null;
        if (res.added) {
          renderGraph();
          return;
        }
      }
    }

    const startWorld = getPortWorldCenter(node.id, port.id, direction);
    wfState.wireDrag = {
      nodeId: node.id,
      portId: port.id,
      direction,
      type: port.type,
      startX: startWorld.x,
      startY: startWorld.y,
      curX: startWorld.x,
      curY: startWorld.y,
      moved: false,
    };
    highlightCompatiblePorts(node.id, direction, port.type);
  }

  function highlightCompatiblePorts(srcNodeId, srcDirection, srcType) {
    if (!els.nodesLayer) return;
    els.nodesLayer.querySelectorAll(".wf-port-dot").forEach((dot) => {
      const nid = dot.dataset.nodeId;
      const dir = dot.dataset.direction;
      const ptype = dot.dataset.portType;
      const compatible = nid !== srcNodeId && dir !== srcDirection && ptype === srcType;
      dot.classList.toggle("is-compatible", compatible);
    });
  }

  function clearCompatiblePorts() {
    els.nodesLayer?.querySelectorAll(".wf-port-dot").forEach((dot) => {
      dot.classList.remove("is-compatible", "is-pending");
    });
  }

  function renderNodes() {
    if (!els.nodesLayer) return;
    els.nodesLayer.innerHTML = "";

    const isJobRunning = Boolean(
      wfState.runningJobId && wfState.runningJobId === wfState.editingJobId
    );

    for (const node of wfState.graph.nodes || []) {
      const def = sg.NODE_DEFS[node.type];
      if (!def) continue;
      const catMeta = sg.NODE_CATEGORIES.find((c) => c.id === def.category);

      const card = document.createElement("div");
      card.className = "wf-node";
      if (node.collapsed) card.classList.add("is-collapsed");
      if (isJobRunning) card.classList.add("wf-node-running");
      card.dataset.nodeId = node.id;
      card.style.left = `${node.x}px`;
      card.style.top = `${node.y}px`;
      card.style.width = `${def.width || 260}px`;
      card.style.setProperty("--node-color", def.color);

      // Header (drag handle)
      const head = document.createElement("div");
      head.className = "wf-node-head";
      const titleWrap = document.createElement("div");
      titleWrap.className = "wf-node-title";

      const badge = document.createElement("span");
      badge.className = "wf-node-cat-badge";
      badge.textContent = catMeta ? catMeta.badge : def.category.toUpperCase();

      const titleTxt = document.createElement("span");
      titleTxt.textContent = `${def.icon} ${def.title}`;
      titleWrap.append(badge, titleTxt);

      const headBtns = document.createElement("div");
      headBtns.className = "wf-node-head-btns";
      stopDragInWidget(headBtns);

      const collapseBtn = document.createElement("button");
      collapseBtn.type = "button";
      collapseBtn.className = "wf-head-btn";
      collapseBtn.title = node.collapsed ? "펼치기" : "접기";
      collapseBtn.textContent = node.collapsed ? "▾" : "▴";
      collapseBtn.onclick = () => {
        node.collapsed = !node.collapsed;
        renderGraph();
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "wf-head-btn";
      delBtn.title = "노드 삭제";
      delBtn.textContent = "×";
      delBtn.onclick = () => {
        sg.removeNode(wfState.graph, node.id);
        renderGraph();
      };

      headBtns.append(collapseBtn, delBtn);
      head.append(titleWrap, headBtns);

      head.addEventListener("pointerdown", (e) => {
        if (e.button !== 0) return;
        e.stopPropagation();
        const worldPt = screenToWorld(e.clientX, e.clientY);
        wfState.dragNode = {
          nodeId: node.id,
          offsetX: worldPt.x - node.x,
          offsetY: worldPt.y - node.y,
          el: card,
        };
      });

      card.appendChild(head);

      // Ports row (inputs left, outputs right)
      const portsWrap = document.createElement("div");
      portsWrap.className = "wf-ports-wrap";

      const inCol = document.createElement("div");
      inCol.className = "wf-ports-col is-in";
      for (const port of def.inputs) {
        const pMeta = sg.PORT_TYPES[port.type] || { color: "#888" };
        const row = document.createElement("div");
        row.className = "wf-port-row";
        const dot = document.createElement("span");
        dot.className = "wf-port-dot";
        if (getConnectedInputEdge(node.id, port.id)) dot.classList.add("is-connected");
        dot.style.setProperty("--port-color", pMeta.color);
        dot.dataset.nodeId = node.id;
        dot.dataset.portId = port.id;
        dot.dataset.direction = "in";
        dot.dataset.portType = port.type;
        dot.title = `${port.label} (${pMeta.label}) — 클릭하거나 드래그해서 연결`;
        dot.addEventListener("pointerdown", (e) => handlePortPointerDown(e, node, port, "in"));

        const lbl = document.createElement("span");
        lbl.className = "wf-port-label";
        lbl.textContent = port.label;
        row.append(dot, lbl);
        inCol.appendChild(row);
      }

      const outCol = document.createElement("div");
      outCol.className = "wf-ports-col is-out";
      for (const port of def.outputs) {
        const pMeta = sg.PORT_TYPES[port.type] || { color: "#888" };
        const row = document.createElement("div");
        row.className = "wf-port-row is-out";
        const lbl = document.createElement("span");
        lbl.className = "wf-port-label";
        lbl.textContent = port.label;
        const dot = document.createElement("span");
        dot.className = "wf-port-dot";
        if (hasOutgoingEdge(node.id, port.id)) dot.classList.add("is-connected");
        dot.style.setProperty("--port-color", pMeta.color);
        dot.dataset.nodeId = node.id;
        dot.dataset.portId = port.id;
        dot.dataset.direction = "out";
        dot.dataset.portType = port.type;
        dot.title = `${port.label} (${pMeta.label}) — 드래그하여 연결`;
        dot.addEventListener("pointerdown", (e) => handlePortPointerDown(e, node, port, "out"));

        row.append(lbl, dot);
        outCol.appendChild(row);
      }

      portsWrap.append(inCol, outCol);
      card.appendChild(portsWrap);

      if (!node.collapsed) {
        const body = document.createElement("div");
        body.className = "wf-node-body";
        renderNodeBody(node, body);
        card.appendChild(body);
      }

      els.nodesLayer.appendChild(card);
    }
  }

  function getPortWorldCenter(nodeId, portId, direction) {
    const dot = els.nodesLayer?.querySelector(
      `.wf-port-dot[data-node-id="${nodeId}"][data-port-id="${portId}"][data-direction="${direction}"]`
    );
    if (dot && els.viewport) {
      const dotRect = dot.getBoundingClientRect();
      const vpRect = els.viewport.getBoundingClientRect();
      return {
        x: (dotRect.left + dotRect.width / 2 - vpRect.left - wfState.panX) / wfState.zoom,
        y: (dotRect.top + dotRect.height / 2 - vpRect.top - wfState.panY) / wfState.zoom,
      };
    }
    const node = wfState.graph.nodes.find((n) => n.id === nodeId);
    const def = sg.NODE_DEFS[node?.type];
    return {
      x: (node?.x || 0) + (direction === "out" ? def?.width || 260 : 0),
      y: (node?.y || 0) + 52,
    };
  }

  function buildBezierPath(x1, y1, x2, y2) {
    const dx = Math.max(48, Math.abs(x2 - x1) * 0.48);
    return `M ${x1} ${y1} C ${x1 + dx} ${y1}, ${x2 - dx} ${y2}, ${x2} ${y2}`;
  }

  function getRenderedNodeBoxes() {
    const boxes = new Map();
    if (!els.nodesLayer) return boxes;
    for (const el of els.nodesLayer.querySelectorAll(".wf-node")) {
      const id = el.dataset.nodeId;
      if (!id) continue;
      boxes.set(id, {
        x: parseFloat(el.style.left) || 0,
        y: parseFloat(el.style.top) || 0,
        w: el.offsetWidth || 260,
        h: el.offsetHeight || 220,
      });
    }
    return boxes;
  }

  function buildRoutedEdgeGeometry(p1, p2, edge, nodeBoxes) {
    const minX = Math.min(p1.x, p2.x);
    const maxX = Math.max(p1.x, p2.x);
    const minY = Math.min(p1.y, p2.y);
    const maxY = Math.max(p1.y, p2.y);
    const obstacles = [];

    if (p2.x - p1.x > 120) {
      for (const [nodeId, box] of nodeBoxes.entries()) {
        if (nodeId === edge.fromNodeId || nodeId === edge.toNodeId) continue;
        const pad = 16;
        const xOverlaps = box.x + box.w > minX + 12 && box.x < maxX - 12;
        const yOverlaps = box.y + box.h + pad > minY && box.y - pad < maxY;
        if (xOverlaps && yOverlaps) {
          obstacles.push(box);
        }
      }
    }

    if (obstacles.length > 0) {
      const obsMinX = Math.min(...obstacles.map((b) => b.x));
      const obsMaxX = Math.max(...obstacles.map((b) => b.x + b.w));
      const obsMinY = Math.min(...obstacles.map((b) => b.y));
      const obsMaxY = Math.max(...obstacles.map((b) => b.y + b.h));
      const avgY = (p1.y + p2.y) / 2;
      const aboveY = obsMinY - 26;
      const belowY = obsMaxY + 26;
      const detourY =
        Math.abs(aboveY - avgY) <= Math.abs(belowY - avgY) && aboveY > 12 ? aboveY : belowY;

      const laneInX = Math.max(p1.x + 14, Math.min(obsMinX - 22, (p1.x + obsMinX) / 2));
      const laneOutX = Math.min(p2.x - 14, Math.max(obsMaxX + 22, (obsMaxX + p2.x) / 2));
      const midX = (laneInX + laneOutX) / 2;
      const d =
        `M ${p1.x} ${p1.y} ` +
        `C ${laneInX} ${p1.y}, ${laneInX} ${detourY}, ${laneInX + 14} ${detourY} ` +
        `L ${laneOutX - 14} ${detourY} ` +
        `C ${laneOutX} ${detourY}, ${laneOutX} ${p2.y}, ${p2.x} ${p2.y}`;
      return { d, midX, midY: detourY };
    }

    return {
      d: buildBezierPath(p1.x, p1.y, p2.x, p2.y),
      midX: (p1.x + p2.x) / 2,
      midY: (p1.y + p2.y) / 2,
    };
  }

  function scheduleRenderEdges() {
    if (wfState.edgeRaf) return;
    wfState.edgeRaf = requestAnimationFrame(() => {
      wfState.edgeRaf = 0;
      renderEdges();
    });
  }

  function renderEdges() {
    if (!els.edgesSvg) return;
    els.edgesSvg.innerHTML = "";
    const isRunning = Boolean(
      wfState.runningJobId && wfState.runningJobId === wfState.editingJobId
    );
    const nodeBoxes = getRenderedNodeBoxes();

    for (const edge of wfState.graph.edges || []) {
      const fromNode = wfState.graph.nodes.find((n) => n.id === edge.fromNodeId);
      const toNode = wfState.graph.nodes.find((n) => n.id === edge.toNodeId);
      if (!fromNode || !toNode) continue;

      const outDef = sg.NODE_DEFS[fromNode.type]?.outputs?.find((p) => p.id === edge.fromPortId);
      const color = sg.PORT_TYPES[outDef?.type]?.color || "#6366f1";

      const p1 = getPortWorldCenter(edge.fromNodeId, edge.fromPortId, "out");
      const p2 = getPortWorldCenter(edge.toNodeId, edge.toPortId, "in");
      const { d, midX, midY } = buildRoutedEdgeGeometry(p1, p2, edge, nodeBoxes);

      const g = document.createElementNS(SVG_NS, "g");
      g.classList.add("wf-edge-group");
      if (isRunning) g.classList.add("is-running");

      const hit = document.createElementNS(SVG_NS, "path");
      hit.setAttribute("d", d);
      hit.setAttribute("class", "wf-edge-hit");
      hit.onclick = () => {
        sg.removeEdge(wfState.graph, edge.id);
        renderGraph();
      };

      const path = document.createElementNS(SVG_NS, "path");
      path.setAttribute("d", d);
      path.setAttribute("stroke", color);
      path.setAttribute("class", "wf-edge-path");

      // Midpoint delete pill
      const delGrp = document.createElementNS(SVG_NS, "g");
      delGrp.setAttribute("class", "wf-edge-del");
      delGrp.setAttribute("transform", `translate(${midX}, ${midY})`);
      delGrp.onclick = (e) => {
        e.stopPropagation();
        sg.removeEdge(wfState.graph, edge.id);
        renderGraph();
      };
      const circle = document.createElementNS(SVG_NS, "circle");
      circle.setAttribute("r", "9");
      circle.setAttribute("fill", color);
      const txt = document.createElementNS(SVG_NS, "text");
      txt.setAttribute("text-anchor", "middle");
      txt.setAttribute("dominant-baseline", "central");
      txt.textContent = "×";
      delGrp.append(circle, txt);

      g.append(hit, path, delGrp);
      els.edgesSvg.appendChild(g);
    }

    if (wfState.wireDrag) {
      const wd = wfState.wireDrag;
      const color = sg.PORT_TYPES[wd.type]?.color || "#6366f1";
      const x1 = wd.direction === "out" ? wd.startX : wd.curX;
      const y1 = wd.direction === "out" ? wd.startY : wd.curY;
      const x2 = wd.direction === "out" ? wd.curX : wd.startX;
      const y2 = wd.direction === "out" ? wd.curY : wd.startY;
      const preview = document.createElementNS(SVG_NS, "path");
      preview.setAttribute("d", buildBezierPath(x1, y1, x2, y2));
      preview.setAttribute("stroke", color);
      preview.setAttribute("class", "wf-edge-preview");
      els.edgesSvg.appendChild(preview);
    }
  }

  function renderGraph() {
    applyWorldTransform();
    renderNodes();
    updateValidationStatus();
    scheduleRenderEdges();
  }

  function loadJobIntoWorkspace(job) {
    wfState.editingJobId = job ? job.id : null;
    clearDeleteConfirm();
    wfState.graph = job
      ? sg.buildGraphFromScheduleJob(job)
      : sg.createTemplateGraph("blog_auto", sharedState.selectedBusinessId || "");

    if (els.nameInput) els.nameInput.value = job?.name || "";
    if (els.jobEnabled) els.jobEnabled.checked = job ? job.enabled !== false : true;
    if (els.runNowBtn) els.runNowBtn.classList.toggle("hidden", !job);
    if (els.deleteBtn) els.deleteBtn.classList.toggle("hidden", !job);

    if (els.nextRunPreview) {
      if (job && job.enabled && job.next_run_at) {
        els.nextRunPreview.textContent = `다음 실행: ${formatTimestampFull(job.next_run_at)}`;
      } else if (job && !job.enabled) {
        els.nextRunPreview.textContent = "비활성화됨";
      } else {
        els.nextRunPreview.textContent = "";
      }
    }

    renderGraph();
    renderRunningIndicator();
    renderJobList();
    requestAnimationFrame(() => fitCanvasToNodes());
  }

  function renderRunningIndicator() {
    const info = wfState.runningJob;
    const isRunning = Boolean(info && info.job_id);
    els.runningBanner?.classList.toggle("hidden", !isRunning);
    els.tabRunningDot?.classList.toggle("hidden", !isRunning);

    if (isRunning) {
      const pct = Math.max(0, Math.min(100, Math.round(Number(info.pct) || 0)));
      if (els.runningBannerName) {
        els.runningBannerName.textContent = info.job_name || "워크플로우";
      }
      if (els.runningBannerStage) {
        els.runningBannerStage.textContent = info.stage || "실행 중...";
      }
      if (els.runningBannerFill) {
        els.runningBannerFill.style.width = `${pct}%`;
      }
      if (els.runningBannerPct) {
        els.runningBannerPct.textContent = `${pct}%`;
      }
      if (els.runningFocusBtn) {
        els.runningFocusBtn.classList.toggle(
          "hidden",
          wfState.editingJobId === info.job_id
        );
      }
    }

    bridge.syncSchedulerRunningGlobal?.(isRunning ? info : null);
  }

  function renderJobList() {
    if (!els.jobList) return;
    els.jobList.innerHTML = "";
    const jobs = wfState.store.jobs || [];
    if (jobs.length === 0) {
      const empty = document.createElement("div");
      empty.className = "muted";
      empty.textContent = "저장된 워크플로우가 없습니다. 오른쪽 캔버스에서 구성 후 저장하세요.";
      els.jobList.appendChild(empty);
      return;
    }

    for (const job of jobs) {
      const isRunning = wfState.runningJobId === job.id;
      const card = document.createElement("div");
      card.className = `business-card sched-job-card${
        job.id === wfState.editingJobId ? " active" : ""
      }${isRunning ? " is-running" : ""}`;
      card.dataset.jobId = job.id;
      card.onclick = () => loadJobIntoWorkspace(job);

      const top = document.createElement("div");
      top.className = "sched-job-top";

      const nameWrap = document.createElement("div");
      nameWrap.className = "sched-job-name-wrap";

      if (isRunning) {
        const dot = document.createElement("span");
        dot.className = "sched-live-dot";
        nameWrap.appendChild(dot);
      }

      const name = document.createElement("span");
      name.className = "business-card-name";
      name.textContent = job.name || "워크플로우";
      nameWrap.appendChild(name);

      if (isRunning) {
        const pill = document.createElement("span");
        pill.className = "pill pill-ok";
        pill.textContent = "실행 중";
        nameWrap.appendChild(pill);
      }

      const toggle = document.createElement("input");
      toggle.type = "checkbox";
      toggle.checked = Boolean(job.enabled);
      toggle.title = "워크플로우 켜기/끄기";
      toggle.onclick = (e) => e.stopPropagation();
      toggle.onchange = async () => {
        try {
          const snap = await invoke("toggle_scheduler_job", {
            id: job.id,
            enabled: toggle.checked,
          });
          applySnapshot(snap);
        } catch (err) {
          toggle.checked = !toggle.checked;
          presentParsedError(err, "워크플로우 상태 변경 실패");
        }
      };
      top.append(nameWrap, toggle);

      const bizName = job.business_id
        ? (sharedState.businesses || []).find((b) => b.id === job.business_id)?.name || "업체"
        : "기본 프로필";
      const actionTxt = ACTION_LABELS[job.action] || job.action;
      const nextTxt = isRunning
        ? wfState.runningJob?.stage || "실행 중..."
        : job.enabled && job.next_run_at
          ? `다음: ${formatTimestampFull(job.next_run_at)}`
          : "꺼짐";

      const meta = document.createElement("span");
      meta.className = "business-card-meta";
      meta.textContent = `${actionTxt} · ${bizName} · ${nextTxt}`;

      card.append(top, meta);
      if (isRunning && bridge.createSidebarProgressBar) {
        card.appendChild(
          bridge.createSidebarProgressBar(
            {
              pct: wfState.runningJob?.pct ?? 10,
              shortText: wfState.runningJob?.stage || "워크플로우 실행 중...",
            },
            "is-compact"
          )
        );
      }
      els.jobList.appendChild(card);
    }
  }

  function renderLogsList() {
    if (!els.logsList) return;
    els.logsList.innerHTML = "";
    const logs = wfState.store.logs || [];
    if (logs.length === 0) {
      const empty = document.createElement("div");
      empty.className = "muted";
      empty.textContent = "아직 실행 기록이 없습니다.";
      els.logsList.appendChild(empty);
      return;
    }

    for (const log of logs.slice(0, 25)) {
      const item = document.createElement("div");
      item.className = "sched-log-item";
      const head = document.createElement("div");
      head.className = "sched-log-head";
      const badge = document.createElement("span");
      badge.className = `pill ${
        log.status === "success"
          ? "pill-ok"
          : log.status === "skipped"
            ? "pill-neutral"
            : "pill-err"
      }`;
      badge.textContent =
        log.status === "success" ? "성공" : log.status === "skipped" ? "건너뜀" : "오류";
      const title = document.createElement("strong");
      title.textContent = log.job_name;
      const time = document.createElement("span");
      time.className = "hint";
      time.textContent = formatShortTimestamp
        ? formatShortTimestamp(log.finished_at)
        : formatTimestampFull(log.finished_at);
      head.append(badge, title, time);

      const msg = document.createElement("div");
      msg.className = "sched-log-msg";
      msg.textContent = log.message;
      item.append(head, msg);
      els.logsList.appendChild(item);
    }
  }

  function applySnapshot(snapshot) {
    if (!snapshot?.store) return;
    wfState.store = snapshot.store;
    wfState.runningJob = snapshot.running_job || null;
    wfState.runningJobId = snapshot.running_job_id || snapshot.running_job?.job_id || null;

    if (els.globalEnabled) els.globalEnabled.checked = Boolean(wfState.store.enabled);
    if (els.minimizeTray) {
      els.minimizeTray.checked = Boolean(wfState.store.minimize_to_tray);
    }

    updateNavCount();
    renderRunningIndicator();
    renderJobList();
    renderLogsList();

    if (wfState.editingJobId) {
      const updated = (wfState.store.jobs || []).find((j) => j.id === wfState.editingJobId);
      if (updated) {
        // Sync queue completion state from background runs without discarding unsaved node edits
        const pqNode = wfState.graph.nodes.find(
          (n) => n.type === "prompt_queue" || n.type === "trend_source"
        );
        if (pqNode && Array.isArray(updated.queue) && !wfState.queueModalNodeId) {
          pqNode.data.queue = JSON.parse(JSON.stringify(updated.queue));
        }
        if (els.nextRunPreview) {
          els.nextRunPreview.textContent =
            updated.enabled && updated.next_run_at
              ? `다음 실행: ${formatTimestampFull(updated.next_run_at)}`
              : "비활성화됨";
        }
        renderNodes();
        scheduleRenderEdges();
      }
    }
  }

  async function loadSchedulerState({ selectFirst = false } = {}) {
    try {
      const [snap, cnCfg, trendList] = await Promise.all([
        invoke("load_scheduler_state"),
        invoke("load_cardnews_config").catch(() => null),
        invoke("load_trend_reports").catch(() => []),
      ]);
      if (cnCfg) wfState.cardnewsConfig = cnCfg;
      if (Array.isArray(trendList)) wfState.trendReports = trendList;
      applySnapshot(snap);
      if (selectFirst && !wfState.editingJobId) {
        if ((wfState.store.jobs || []).length > 0) {
          loadJobIntoWorkspace(wfState.store.jobs[0]);
        } else {
          loadJobIntoWorkspace(null);
        }
      }
    } catch (err) {
      appendLog(`스케줄러 상태 불러오기 실패: ${err}`);
    }
  }

  function clearDeleteConfirm() {
    clearTimeout(wfState.confirmDeleteTimer);
    wfState.confirmDeleteId = null;
    if (els.deleteBtn) els.deleteBtn.textContent = "삭제";
  }

  async function saveCurrentWorkflow() {
    const name = els.nameInput?.value.trim() || "";
    if (!name) {
      showAlert({
        level: "warn",
        title: "워크플로우 이름을 입력해 주세요",
        message: "상단 이름 입력칸에 이 스케줄 워크플로우의 이름을 적어 주세요.",
      });
      els.nameInput?.focus();
      return;
    }

    const existing = wfState.editingJobId
      ? (wfState.store.jobs || []).find((j) => j.id === wfState.editingJobId)
      : null;

    const compiled = sg.compileGraphToScheduleJob(
      wfState.graph,
      {
        name,
        enabled: Boolean(els.jobEnabled?.checked),
        defaultModel: bridge.getTextModel?.() || "gemini-helium-low",
      },
      existing
    );

    if (!compiled.ok) {
      wfState.invalidNodeId = compiled.nodeId || null;
      updateValidationStatus();
      showAlert({
        level: "warn",
        title: "워크플로우 노드 연결을 확인해 주세요",
        message: compiled.error,
      });
      return;
    }

    try {
      if (els.saveBtn) els.saveBtn.disabled = true;
      const snap = await invoke("upsert_scheduler_job", { job: compiled.job });
      wfState.editingJobId = compiled.job.id;
      applySnapshot(snap);
      const saved = (snap.store.jobs || []).find((j) => j.id === compiled.job.id);
      if (saved) loadJobIntoWorkspace(saved);
      showToast(`워크플로우 '${compiled.job.name}' 저장 완료 (${compiled.summary})`);
    } catch (err) {
      presentParsedError(err, "워크플로우 저장 실패");
    } finally {
      if (els.saveBtn) els.saveBtn.disabled = false;
    }
  }

  // ---------- Queue Editor Modal ----------

  function getQueueNode() {
    if (!wfState.queueModalNodeId) return null;
    return wfState.graph.nodes.find((n) => n.id === wfState.queueModalNodeId) || null;
  }

  function renderModalQueueList() {
    const node = getQueueNode();
    if (!node || !els.modalQueueList) return;
    const d = node.data || (node.data = {});
    const queue = Array.isArray(d.queue) ? d.queue : (d.queue = []);
    if (els.modalQueueLoop) els.modalQueueLoop.checked = Boolean(d.queue_loop);

    els.modalQueueList.innerHTML = "";
    if (queue.length === 0) {
      const empty = document.createElement("div");
      empty.className = "hint";
      empty.textContent = "등록된 대기열 항목이 없습니다. '+ 항목 추가' 또는 '여러 줄 일괄 추가'를 눌러 등록하세요.";
      els.modalQueueList.appendChild(empty);
      return;
    }

    const bizNode = sg.findDownstreamNodes(wfState.graph, node.id, "prompt_data")
      .map((act) => sg.findInputSourceNode(wfState.graph, act.id, "business"))
      .find(Boolean);
    const activeBizId = bizNode?.data?.business_id || "";
    const { businessPresets, sharedPresets } = getVisiblePresetsForBusiness
      ? getVisiblePresetsForBusiness(activeBizId)
      : { businessPresets: [], sharedPresets: [] };
    const visiblePresets = [...businessPresets, ...sharedPresets];

    queue.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = `sched-queue-row${item.completed ? " completed" : ""}`;

      const badge = document.createElement("span");
      badge.className = `pill ${item.completed ? "pill-ok" : "pill-neutral"}`;
      badge.textContent = item.completed ? `✓ #${idx + 1}` : `#${idx + 1}`;

      const fields = document.createElement("div");
      fields.className = "sched-queue-fields";

      const topicInput = document.createElement("input");
      topicInput.type = "text";
      topicInput.placeholder = "주제 *";
      topicInput.value = item.topic || "";
      topicInput.oninput = () => {
        item.topic = topicInput.value;
      };

      const promptInput = document.createElement("input");
      promptInput.type = "text";
      promptInput.placeholder = "개별 커스텀 프롬프트 (선택)";
      promptInput.value = item.custom_prompt || "";
      promptInput.oninput = () => {
        item.custom_prompt = promptInput.value;
      };

      const presetSel = document.createElement("select");
      presetSel.title = "항목별 프리셋 재정의 (선택)";
      const inheritOpt = document.createElement("option");
      inheritOpt.value = "";
      inheritOpt.textContent = "연결된 프리셋 따름";
      presetSel.appendChild(inheritOpt);
      for (const p of visiblePresets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.business_id ? `[업체] ${p.name}` : p.name;
        presetSel.appendChild(opt);
      }
      presetSel.value = visiblePresets.some((p) => p.id === item.preset_id) ? item.preset_id : "";
      presetSel.onchange = () => {
        item.preset_id = presetSel.value || null;
      };

      fields.append(topicInput, promptInput, presetSel);

      const toggleDoneBtn = document.createElement("button");
      toggleDoneBtn.type = "button";
      toggleDoneBtn.className = "btn btn-ghost btn-sm";
      toggleDoneBtn.textContent = item.completed ? "대기로" : "완료처리";
      toggleDoneBtn.onclick = () => {
        item.completed = !item.completed;
        renderModalQueueList();
      };

      const rmBtn = document.createElement("button");
      rmBtn.type = "button";
      rmBtn.className = "btn btn-ghost btn-sm";
      rmBtn.textContent = "×";
      rmBtn.onclick = () => {
        queue.splice(idx, 1);
        renderModalQueueList();
      };

      row.append(badge, fields, toggleDoneBtn, rmBtn);
      els.modalQueueList.appendChild(row);
    });
  }

  function openQueueModal(nodeId) {
    wfState.queueModalNodeId = nodeId;
    els.modalBulkBox?.classList.add("hidden");
    renderModalQueueList();
    els.queueModal?.classList.remove("hidden");
  }

  function closeQueueModal() {
    wfState.queueModalNodeId = null;
    els.queueModal?.classList.add("hidden");
    renderGraph();
  }

  // ---------- Confirmed Posts Manager Modal ----------

  function renderConfirmModalList() {
    const nodeId = wfState.confirmModalNodeId;
    if (!nodeId || !els.confirmModalList) return;
    const bizNode = sg.findInputSourceNode(wfState.graph, nodeId, "business");
    const bizId = (bizNode?.data?.business_id || "").trim();
    const bizObj = bizId ? (sharedState.businesses || []).find((b) => b.id === bizId) : null;
    if (els.confirmModalDesc) {
      els.confirmModalDesc.textContent = bizObj
        ? `'${bizObj.name}' 업체 글 중 승인 체크한 미업로드 글이 작성일 순(FIFO)으로 업로드됩니다.`
        : "업체 미지정(기본) 글 중 승인 체크한 미업로드 글이 작성일 순(FIFO)으로 업로드됩니다.";
    }

    const candidates = (sharedState.posts || [])
      .filter((p) => (bizId ? p.business_id === bizId : !p.business_id))
      .sort((a, b) => (a.created_at || 0) - (b.created_at || 0));

    els.confirmModalList.innerHTML = "";
    if (candidates.length === 0) {
      const empty = document.createElement("div");
      empty.className = "hint";
      empty.textContent = "해당 업체 조건에 저장된 블로그 글이 없습니다.";
      els.confirmModalList.appendChild(empty);
      return;
    }

    for (const post of candidates) {
      const row = document.createElement("label");
      row.className = "sched-queue-row";
      row.style.cursor = "pointer";

      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = Boolean(post.confirmed);
      cb.onchange = async () => {
        try {
          const updated = await invoke("set_post_confirmed", {
            postId: post.id,
            confirmed: cb.checked,
          });
          post.confirmed = updated.confirmed;
          await bridge.loadSavedPosts?.();
          refreshConfirmedSourceNodes();
        } catch (err) {
          cb.checked = !cb.checked;
          presentParsedError(err, "글 승인 상태 변경 실패");
        }
      };

      const info = document.createElement("div");
      info.style.flex = "1";
      info.style.minWidth = "0";
      const title = document.createElement("strong");
      title.style.display = "block";
      title.style.fontSize = "12.5px";
      title.textContent = post.title || post.topic || "제목 없는 글";
      const meta = document.createElement("span");
      meta.className = "hint";
      const uploadsCnt = (post.uploads || []).length;
      meta.textContent = `${formatShortTimestamp ? formatShortTimestamp(post.created_at) : ""} · 업로드 이력 ${uploadsCnt}건`;
      info.append(title, meta);

      row.append(cb, info);
      els.confirmModalList.appendChild(row);
    }
  }

  function openConfirmModal(nodeId) {
    wfState.confirmModalNodeId = nodeId;
    renderConfirmModalList();
    els.confirmModal?.classList.remove("hidden");
  }

  function closeConfirmModal() {
    wfState.confirmModalNodeId = null;
    els.confirmModal?.classList.add("hidden");
    refreshConfirmedSourceNodes();
  }

  // ---------- Pointer Interactions on Canvas ----------

  window.addEventListener("pointermove", (e) => {
    if (wfState.dragNode) {
      const pt = screenToWorld(e.clientX, e.clientY);
      const node = wfState.graph.nodes.find((n) => n.id === wfState.dragNode.nodeId);
      if (node) {
        node.x = Math.round(pt.x - wfState.dragNode.offsetX);
        node.y = Math.round(pt.y - wfState.dragNode.offsetY);
        wfState.dragNode.el.style.left = `${node.x}px`;
        wfState.dragNode.el.style.top = `${node.y}px`;
        scheduleRenderEdges();
      }
    } else if (wfState.panDrag) {
      wfState.panX = wfState.panDrag.startPanX + (e.clientX - wfState.panDrag.startX);
      wfState.panY = wfState.panDrag.startPanY + (e.clientY - wfState.panDrag.startY);
      applyWorldTransform();
    } else if (wfState.wireDrag) {
      const pt = screenToWorld(e.clientX, e.clientY);
      if (
        Math.hypot(pt.x - wfState.wireDrag.startX, pt.y - wfState.wireDrag.startY) > 6
      ) {
        wfState.wireDrag.moved = true;
      }
      wfState.wireDrag.curX = pt.x;
      wfState.wireDrag.curY = pt.y;
      scheduleRenderEdges();
    }
  });

  window.addEventListener("pointerup", (e) => {
    if (wfState.dragNode) {
      wfState.dragNode = null;
      scheduleRenderEdges();
    }
    if (wfState.panDrag) {
      wfState.panDrag = null;
      els.viewport?.classList.remove("is-panning");
    }
    if (wfState.wireDrag) {
      const wd = wfState.wireDrag;
      wfState.wireDrag = null;
      clearCompatiblePorts();

      const targetDot = document
        .elementFromPoint(e.clientX, e.clientY)
        ?.closest?.(".wf-port-dot");

      if (targetDot && targetDot.dataset.nodeId && targetDot.dataset.nodeId !== wd.nodeId) {
        const tNodeId = targetDot.dataset.nodeId;
        const tPortId = targetDot.dataset.portId;
        const tDir = targetDot.dataset.direction;
        if (tDir !== wd.direction) {
          const from = wd.direction === "out" ? wd : { nodeId: tNodeId, portId: tPortId };
          const to = wd.direction === "in" ? wd : { nodeId: tNodeId, portId: tPortId };
          const added = sg.addEdge(wfState.graph, from.nodeId, from.portId, to.nodeId, to.portId);
          if (added.added) {
            wfState.pendingWire = null;
            renderGraph();
            return;
          }
        }
      } else if (!wd.moved) {
        // Treat stationary click on a port as click-to-connect start
        wfState.pendingWire = {
          nodeId: wd.nodeId,
          portId: wd.portId,
          direction: wd.direction,
          type: wd.type,
        };
        highlightCompatiblePorts(wd.nodeId, wd.direction, wd.type);
        const dot = els.nodesLayer?.querySelector(
          `.wf-port-dot[data-node-id="${wd.nodeId}"][data-port-id="${wd.portId}"][data-direction="${wd.direction}"]`
        );
        dot?.classList.add("is-pending");
      } else {
        wfState.pendingWire = null;
      }
      scheduleRenderEdges();
    }
  });

  els.viewport?.addEventListener("pointerdown", (e) => {
    els.contextMenu?.classList.add("hidden");
    if (e.target.closest(".wf-node, .wf-canvas-hud, .wf-context-menu, .wf-edge-del")) {
      return;
    }
    if (wfState.pendingWire) {
      wfState.pendingWire = null;
      clearCompatiblePorts();
    }
    if (e.button === 0 || e.button === 1) {
      wfState.panDrag = {
        startX: e.clientX,
        startY: e.clientY,
        startPanX: wfState.panX,
        startPanY: wfState.panY,
      };
      els.viewport.classList.add("is-panning");
    }
  });

  els.viewport?.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      const delta = e.deltaY < 0 ? 0.08 : -0.08;
      setZoom(wfState.zoom + delta, e.clientX, e.clientY);
    },
    { passive: false }
  );

  els.viewport?.addEventListener("contextmenu", (e) => {
    if (e.target.closest(".wf-node")) return;
    e.preventDefault();
    wfState.ctxWorldPos = screenToWorld(e.clientX, e.clientY);
    const vpRect = els.viewport.getBoundingClientRect();
    const x = Math.min(vpRect.width - 210, Math.max(8, e.clientX - vpRect.left));
    const y = Math.min(vpRect.height - 290, Math.max(8, e.clientY - vpRect.top));
    if (els.contextMenu) {
      els.contextMenu.style.left = `${x}px`;
      els.contextMenu.style.top = `${y}px`;
      els.contextMenu.classList.remove("hidden");
    }
  });

  els.viewport?.addEventListener("dragover", (e) => {
    e.preventDefault();
  });

  els.viewport?.addEventListener("drop", (e) => {
    e.preventDefault();
    const type =
      e.dataTransfer?.getData("application/x-bp-node") ||
      e.dataTransfer?.getData("text/plain");
    if (type && sg.NODE_DEFS[type]) {
      const pt = screenToWorld(e.clientX, e.clientY);
      addNodeAt(type, pt.x - 120, pt.y - 24);
    }
  });

  // ---------- Topbar, Sidebar, HUD, Modal Event Bindings ----------

  els.toggleSidebarBtn?.addEventListener("click", () => {
    wfState.sidebarHidden = !wfState.sidebarHidden;
    els.studioBody?.classList.toggle("sidebar-hidden", wfState.sidebarHidden);
    requestAnimationFrame(() => scheduleRenderEdges());
  });

  els.tabCatalog?.addEventListener("click", () => setSidebarTab("catalog"));
  els.tabWorkflows?.addEventListener("click", () => setSidebarTab("workflows"));
  els.nodeSearch?.addEventListener("input", () => {
    wfState.catalogFilter = els.nodeSearch.value || "";
    renderCatalogAndMenus();
  });

  els.zoomInBtn?.addEventListener("click", () => setZoom(wfState.zoom + 0.12));
  els.zoomOutBtn?.addEventListener("click", () => setZoom(wfState.zoom - 0.12));
  els.fitBtn?.addEventListener("click", fitCanvasToNodes);
  els.autolayoutBtn?.addEventListener("click", () => {
    const heightMap = new Map();
    for (const [id, box] of getRenderedNodeBoxes().entries()) {
      heightMap.set(id, box.h);
    }
    sg.autoLayoutGraph(wfState.graph, heightMap);
    renderGraph();
    fitCanvasToNodes();
  });

  els.templateSelect?.addEventListener("change", () => {
    const tpl = els.templateSelect.value;
    if (!tpl) return;
    wfState.graph = sg.createTemplateGraph(tpl, sharedState.selectedBusinessId || "");
    els.templateSelect.value = "";
    renderGraph();
    fitCanvasToNodes();
  });

  els.newJobBtn?.addEventListener("click", () => loadJobIntoWorkspace(null));
  els.saveBtn?.addEventListener("click", saveCurrentWorkflow);
  els.nameInput?.addEventListener("input", updateValidationStatus);
  els.jobEnabled?.addEventListener("change", updateValidationStatus);

  els.deleteBtn?.addEventListener("click", async () => {
    const id = wfState.editingJobId;
    if (!id) return;
    if (wfState.confirmDeleteId !== id) {
      wfState.confirmDeleteId = id;
      els.deleteBtn.textContent = "삭제 확인";
      wfState.confirmDeleteTimer = setTimeout(clearDeleteConfirm, 3000);
      return;
    }
    clearDeleteConfirm();
    try {
      const snap = await invoke("delete_scheduler_job", { id });
      wfState.editingJobId = null;
      applySnapshot(snap);
      loadJobIntoWorkspace((snap.store.jobs || [])[0] || null);
      showToast("워크플로우를 삭제했습니다.");
    } catch (err) {
      presentParsedError(err, "워크플로우 삭제 실패");
    }
  });

  els.runNowBtn?.addEventListener("click", async () => {
    const id = wfState.editingJobId;
    if (!id || wfState.busyRunNow) return;
    wfState.busyRunNow = true;
    els.runNowBtn.disabled = true;
    els.runNowBtn.textContent = "실행 중...";
    showToast("워크플로우를 백그라운드에서 실행 중입니다...");
    try {
      const log = await invoke("run_scheduler_job_now", { id });
      await loadSchedulerState();
      const updated = (wfState.store.jobs || []).find((j) => j.id === id);
      if (updated) loadJobIntoWorkspace(updated);
      showToast(log?.message || "워크플로우 실행 완료");
    } catch (err) {
      presentParsedError(err, "워크플로우 실행 실패");
    } finally {
      wfState.busyRunNow = false;
      if (els.runNowBtn) {
        els.runNowBtn.disabled = false;
        els.runNowBtn.textContent = "▶ 실행";
      }
    }
  });

  const persistGlobalSettings = async () => {
    try {
      const snap = await invoke("update_scheduler_settings", {
        enabled: Boolean(els.globalEnabled?.checked),
        minimizeToTray: Boolean(els.minimizeTray?.checked),
      });
      applySnapshot(snap);
      showToast("스케줄러 동작 설정을 저장했습니다.");
    } catch (err) {
      presentParsedError(err, "스케줄러 설정 저장 실패");
    }
  };

  els.globalEnabled?.addEventListener("change", persistGlobalSettings);
  els.minimizeTray?.addEventListener("change", persistGlobalSettings);
  els.quitAppBtn?.addEventListener("click", () => invoke("quit_app"));
  els.clearLogsBtn?.addEventListener("click", async () => {
    try {
      const snap = await invoke("clear_scheduler_logs");
      applySnapshot(snap);
    } catch (err) {
      presentParsedError(err, "실행 기록 삭제 실패");
    }
  });

  // Queue & Confirm modal listeners
  els.queueModalClose?.addEventListener("click", closeQueueModal);
  els.queueModalDone?.addEventListener("click", closeQueueModal);
  els.confirmModalClose?.addEventListener("click", closeConfirmModal);
  els.confirmModalDone?.addEventListener("click", closeConfirmModal);
  els.modalQueueLoop?.addEventListener("change", () => {
    const node = getQueueNode();
    if (node) node.data.queue_loop = Boolean(els.modalQueueLoop.checked);
  });
  els.modalQueueAdd?.addEventListener("click", () => {
    const node = getQueueNode();
    if (!node) return;
    node.data.queue = Array.isArray(node.data.queue) ? node.data.queue : [];
    node.data.queue.push({
      id: `q_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
      topic: "",
      custom_prompt: "",
      business_id: null,
      preset_id: null,
      completed: false,
    });
    renderModalQueueList();
  });
  els.modalQueueReset?.addEventListener("click", () => {
    const node = getQueueNode();
    if (!node || !Array.isArray(node.data.queue)) return;
    for (const item of node.data.queue) {
      item.completed = false;
      item.completed_at = null;
    }
    renderModalQueueList();
    showToast("대기열 완료 상태를 초기화했습니다.");
  });
  els.modalQueueBulkToggle?.addEventListener("click", () => {
    els.modalBulkBox?.classList.toggle("hidden");
  });
  els.modalBulkCancel?.addEventListener("click", () => {
    els.modalBulkBox?.classList.add("hidden");
  });
  els.modalBulkApply?.addEventListener("click", () => {
    const node = getQueueNode();
    if (!node) return;
    const raw = els.modalBulkInput?.value || "";
    const lines = raw
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    node.data.queue = Array.isArray(node.data.queue) ? node.data.queue : [];
    let added = 0;
    for (const line of lines) {
      const pipeIdx = line.indexOf("|");
      const topic = pipeIdx >= 0 ? line.slice(0, pipeIdx).trim() : line;
      const customPrompt = pipeIdx >= 0 ? line.slice(pipeIdx + 1).trim() : "";
      if (!topic) continue;
      node.data.queue.push({
        id: `q_${Date.now()}_${added}_${Math.random().toString(36).slice(2, 5)}`,
        topic,
        custom_prompt: customPrompt,
        business_id: null,
        preset_id: null,
        completed: false,
      });
      added += 1;
    }
    if (els.modalBulkInput) els.modalBulkInput.value = "";
    els.modalBulkBox?.classList.add("hidden");
    renderModalQueueList();
    if (added > 0) showToast(`대기열에 ${added}개 항목을 추가했습니다.`);
  });

  els.runningFocusBtn?.addEventListener("click", () => {
    const id = wfState.runningJob?.job_id || wfState.runningJobId;
    if (!id) return;
    const found = (wfState.store.jobs || []).find((j) => j.id === id);
    if (found) loadJobIntoWorkspace(found);
  });

  listen("scheduler-state-changed", () => {
    void loadSchedulerState();
  });

  listen("trend-reports-updated", async () => {
    await loadTrendReports();
    if (wfState.graph?.nodes?.some((n) => n.type === "trend_source")) {
      renderNodes();
      scheduleRenderEdges();
    }
  });

  listen("scheduler-progress", (event) => {
    const p = event.payload || {};
    const prevId = wfState.runningJobId;
    wfState.runningJob = p.finished ? null : p;
    wfState.runningJobId = p.finished ? null : p.job_id || null;
    renderRunningIndicator();

    if (p.finished || prevId !== wfState.runningJobId) {
      renderJobList();
      return;
    }

    const card = els.jobList?.querySelector(
      `.sched-job-card[data-job-id="${CSS.escape(p.job_id)}"]`
    );
    const bar = card?.querySelector(".sidebar-task-progress");
    if (bar && bridge.applySidebarProgressBar) {
      bridge.applySidebarProgressBar(bar, {
        pct: p.pct,
        shortText: p.stage,
      });
    } else {
      renderJobList();
    }
  });

  // Boot
  renderCatalogAndMenus();
  setSidebarTab("catalog");
  void loadSchedulerState({ selectFirst: true });

  window.SchedulerStudio = {
    async onActivate() {
      wfState.initialized = true;
      renderCatalogAndMenus();
      await loadSchedulerState({ selectFirst: !wfState.editingJobId });
      renderGraph();
      requestAnimationFrame(() => fitCanvasToNodes());
    },
    onSharedStateChanged() {
      renderNodes();
      scheduleRenderEdges();
      renderJobList();
    },
    focusJob(jobId) {
      if (!jobId) return;
      const found = (wfState.store.jobs || []).find((j) => j.id === jobId);
      if (found) loadJobIntoWorkspace(found);
    },
    async createWorkflowFromTrendReport(reportId, targetAction = "blog_auto") {
      await loadTrendReports();
      const report = (wfState.trendReports || []).find((r) => r.id === reportId);
      wfState.editingJobId = null;
      clearDeleteConfirm();

      const bizId = report?.business_id || sharedState.selectedBusinessId || "";
      let graph;
      if (targetAction === "cardnews_auto") {
        graph = sg.createTemplateGraph("cardnews_auto", bizId);
        const oldPq = graph.nodes.find((n) => n.type === "prompt_queue");
        if (oldPq) {
          const idx = graph.nodes.indexOf(oldPq);
          const trendNode = sg.createNode("trend_source", oldPq.x, oldPq.y, {
            format_filter: "cardnews",
          });
          graph.nodes[idx] = trendNode;
          for (const e of graph.edges) {
            if (e.fromNodeId === oldPq.id) e.fromNodeId = trendNode.id;
          }
        }
      } else {
        graph = sg.createTemplateGraph("trend_blog_auto", bizId);
      }

      const trendNode = graph.nodes.find((n) => n.type === "trend_source");
      if (trendNode && report) {
        syncTrendNodeFromReport(trendNode.data, report, false);
      }

      wfState.graph = graph;
      if (els.nameInput) {
        els.nameInput.value = report
          ? `[트렌드] ${report.title}`
          : "트렌드 기반 자동 워크플로우";
      }
      if (els.jobEnabled) els.jobEnabled.checked = true;
      if (els.runNowBtn) els.runNowBtn.classList.add("hidden");
      if (els.deleteBtn) els.deleteBtn.classList.add("hidden");
      if (els.nextRunPreview) els.nextRunPreview.textContent = "저장 전 초안";

      renderGraph();
      renderJobList();
      requestAnimationFrame(() => fitCanvasToNodes());
      showToast("트렌드 데이터 서브노드를 연결한 새 워크플로우를 준비했습니다. 확인 후 저장하세요.");
    },
  };
})();
