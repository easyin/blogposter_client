(function (root, factory) {
  const exportsObj = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = exportsObj;
  }
  if (root) {
    root.AgentPure = exportsObj;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const AUTONOMY_META = {
    approval: { label: "승인 후 발행", short: "승인형", pillClass: "pill-info" },
    draft_auto: { label: "자동 임시저장", short: "임시저장", pillClass: "pill-warn" },
    full_auto: { label: "완전 자동", short: "풀오토", pillClass: "pill-ok" },
  };

  const INBOX_KIND_META = {
    approval_publish: { label: "발행 승인", pillClass: "pill-info" },
    cardnews_publish_approval: { label: "SNS 발행 승인", pillClass: "pill-info" },
    shorts_publish_approval: { label: "쇼츠 발행 승인", pillClass: "pill-info" },
    cardnews_ready: { label: "카드뉴스 완료", pillClass: "pill-ok" },
    kie_api_key_needed: { label: "Kie.ai 키 필요", pillClass: "pill-warn" },
    ask_conversion: { label: "문의전환 확인", pillClass: "pill-warn" },
    need_views: { label: "조회수 입력", pillClass: "pill-neutral" },
  };

  const TOOL_LABELS = {
    create_or_update_business: "업체정보 등록 · 연결",
    update_agent_config: "운영 설정 변경",
    analyze_trend: "트렌드 분석",
    generate_blog_post: "블로그 글 생성",
    generate_cardnews: "카드뉴스 제작",
    publish_blog_post: "블로그 업로드",
    publish_cardnews: "카드뉴스 SNS 업로드",
    generate_shorts: "쇼츠 영상 생성 (Kie.ai)",
    publish_shorts: "쇼츠 영상 업로드",
    manage_shorts: "쇼츠 보관함 관리",
    audit_performance: "성과 수집 · 진단",
    record_feedback: "피드백 반영 재진단",
    register_tracked_url: "URL 성과 추적 등록",
    add_quality_directive: "개선 지침 추가",
    schedule_next_run: "다음 스케줄 예약",
    run_full_cycle: "자율 풀사이클 실행",
    generate_images: "AI 이미지 생성",
    manage_posts: "블로그 글 관리",
    manage_cardnews: "카드뉴스 관리",
    manage_scheduler: "스케줄러 제어",
    manage_businesses: "업체 정보 관리",
    manage_presets: "작성 지침 프리셋",
    manage_trends: "트렌드 보관함 · 연동",
    manage_quality: "품질 진단 · 지침 관리",
    manage_app_settings: "앱 설정 · 로그인 점검",
    navigate_app: "화면 이동",
    browse_url: "웹페이지 확인",
  };

  function formatToolLabel(tool) {
    const key = String(tool || "").trim().toLowerCase();
    return TOOL_LABELS[key] || key || "실행 결과";
  }

  function formatAutonomyLabel(mode, { short = false } = {}) {
    const key = String(mode || "").trim().toLowerCase();
    const meta = AUTONOMY_META[key] || AUTONOMY_META.approval;
    return short ? meta.short : meta.label;
  }

  function formatCountdown(targetMs, nowMs = Date.now()) {
    if (typeof targetMs !== "number" || !Number.isFinite(targetMs) || targetMs <= 0) {
      return "미정";
    }
    const diffMs = targetMs - nowMs;
    if (diffMs <= 60_000) return "곧 실행";
    const mins = Math.round(diffMs / 60_000);
    if (mins < 60) return `${mins}분 후`;
    const hours = Math.floor(mins / 60);
    const remMins = mins % 60;
    if (hours < 24) {
      return remMins > 0 ? `${hours}시간 ${remMins}분 후` : `${hours}시간 후`;
    }
    const days = Math.floor(hours / 24);
    const remHours = hours % 24;
    return remHours > 0 ? `${days}일 ${remHours}시간 후` : `${days}일 후`;
  }

  function countOpenInbox(agent) {
    if (!agent || !Array.isArray(agent.inbox)) return 0;
    return agent.inbox.filter((item) => item && item.status === "open").length;
  }

  function filterInboxItems(inbox, { includeClosed = false } = {}) {
    const list = Array.isArray(inbox) ? inbox.filter(Boolean) : [];
    const filtered = includeClosed ? list : list.filter((item) => item.status === "open");
    return [...filtered].sort((a, b) => {
      const aOpen = a.status === "open" ? 1 : 0;
      const bOpen = b.status === "open" ? 1 : 0;
      if (aOpen !== bOpen) return bOpen - aOpen;
      return (b.created_at || 0) - (a.created_at || 0);
    });
  }

  function resolveDefaultAgentDraft(biz, opts = {}) {
    const now = typeof opts.nowMs === "number" ? opts.nowMs : Date.now();
    const bizId = String(biz?.id || opts.businessId || "").trim();
    const bizName = String(biz?.name || opts.businessName || "").trim();
    const defaultName = bizName ? `${bizName} 총괄 에이전트` : "새 콘텐츠 에이전트";
    const agentName = String(opts.name || defaultName).trim();
    return {
      id: opts.id || `ag_${now}`,
      business_id: bizId,
      name: agentName,
      enabled: opts.enabled !== false,
      config: {
        autonomy_mode: opts.autonomyMode || "approval",
        enable_blog: opts.enableBlog !== false,
        enable_cardnews: opts.enableCardnews !== false,
        enable_shorts: Boolean(opts.enableShorts),
        shorts_model: opts.shortsModel || "bytedance/seedance-2-fast",
        shorts_resolution: opts.shortsResolution || "720p",
        shorts_aspect_ratio: opts.shortsAspectRatio || "9:16",
        shorts_duration_sec: Number.isFinite(opts.shortsDurationSec) ? opts.shortsDurationSec : 8,
        shorts_scene_count: Number.isFinite(opts.shortsSceneCount) ? opts.shortsSceneCount : 1,
        shorts_with_audio: opts.shortsWithAudio !== false,
        cardnews_publish_platforms: Array.isArray(opts.cardnewsPublishPlatforms)
          ? [...opts.cardnewsPublishPlatforms]
          : [],
        cardnews_sns_profile_id: opts.cardnewsSnsProfileId || null,
        facebook_page_url: opts.facebookPageUrl || null,
        cardnews_publish_targets: Array.isArray(opts.cardnewsPublishTargets)
          ? [...opts.cardnewsPublishTargets]
          : [],
        shorts_publish_targets: Array.isArray(opts.shortsPublishTargets)
          ? [...opts.shortsPublishTargets]
          : [],
        blog_platform: opts.blogPlatform === "tistory" ? "tistory" : "naver",
        blog_profile_id: opts.blogProfileId || null,
        blog_url: opts.blogUrl || null,
        blog_name: opts.blogName || null,
        blog_visibility: opts.blogVisibility || "public",
        blog_category: opts.blogCategory || null,
        blog_image_count: Number.isFinite(opts.blogImageCount) ? opts.blogImageCount : 6,
        blog_image_dynamic: opts.blogImageDynamic !== false,
        image_provider: opts.imageProvider && opts.imageProvider !== "antigravity" ? opts.imageProvider : "deapi",
        image_model: opts.imageModel || null,
        image_ref_mode: opts.imageRefMode || "auto",
        cardnews_mode_id: opts.cardnewsModeId || "auto",
        cardnews_spec_id: opts.cardnewsSpecId || "ig_4_5",
        cardnews_slide_count: Number.isFinite(opts.cardnewsSlideCount)
          ? opts.cardnewsSlideCount
          : 6,
        cardnews_generate_images: opts.cardnewsGenerateImages !== false,
        cardnews_run_consistency_qc: opts.cardnewsRunConsistencyQc !== false,
        trend_refresh_days: 7,
        audit_checkpoints_days: [3, 7],
        min_interval_hours: 24,
        max_interval_hours: 168,
        preferred_time: "10:00",
        active_weekdays: [1, 2, 3, 4, 5],
        goal: String(opts.goal || "").trim(),
        brand_voice: String(opts.brandVoice || "").trim(),
        text_model: opts.textModel || null,
      },
      strategy_summary: "",
      strategy_focus: "",
      pending_requests: [],
      last_trend_report_id: null,
      last_trend_at: null,
      last_run_at: null,
      next_run_at: null,
      next_focus_preview: "",
      next_schedule_reason: "",
      tracked_posts: [],
      inbox: [],
      messages: [],
      runs: [],
      created_at: now,
      updated_at: now,
    };
  }

  function summarizeTrackedCheckpoints(item, nowMs = Date.now()) {
    const cps =
      Array.isArray(item?.checkpoints_days) && item.checkpoints_days.length > 0
        ? item.checkpoints_days
        : [3, 7];
    const audited = new Set(Array.isArray(item?.audited_checkpoints) ? item.audited_checkpoints : []);
    const pubAt = Number(item?.published_at) || 0;
    const elapsedDays =
      pubAt > 0 && nowMs >= pubAt ? Math.floor((nowMs - pubAt) / 86_400_000) : 0;
    return cps.map((day) => {
      const done = audited.has(day);
      const due = !done && pubAt > 0 && elapsedDays >= day;
      return {
        day,
        label: `D+${day}`,
        status: done ? "done" : due ? "due" : "pending",
      };
    });
  }

  function sortAgentsForSidebar(agents, runningAgentId = null) {
    return [...(Array.isArray(agents) ? agents.filter(Boolean) : [])].sort((a, b) => {
      const aRun = runningAgentId && a.id === runningAgentId ? 1 : 0;
      const bRun = runningAgentId && b.id === runningAgentId ? 1 : 0;
      if (aRun !== bRun) return bRun - aRun;
      const aInbox = countOpenInbox(a);
      const bInbox = countOpenInbox(b);
      if (aInbox !== bInbox) return bInbox - aInbox;
      return (b.updated_at || 0) - (a.updated_at || 0);
    });
  }

  return {
    AUTONOMY_META,
    INBOX_KIND_META,
    TOOL_LABELS,
    formatToolLabel,
    formatAutonomyLabel,
    formatCountdown,
    countOpenInbox,
    filterInboxItems,
    resolveDefaultAgentDraft,
    summarizeTrackedCheckpoints,
    sortAgentsForSidebar,
  };
});

(function initAgentStudioBrowser() {
  if (typeof window === "undefined" || typeof document === "undefined") return;
  const bridge = window.BlogPosterBridge;
  const pure = window.AgentPure;
  if (!bridge || !pure) return;

  const {
    invoke,
    listen,
    state,
    showToast,
    presentParsedError,
    getExtraProfilesForBusiness,
    getSelectableBrowserProfiles,
    openBrowserProfileManager,
    triggerPlatformLoginForBusiness,
    getCardNewsConfig,
    formatShortTimestamp,
    openExternalSafe,
    setStageTab,
  } = bridge;

  const agState = {
    initialized: false,
    agents: [],
    runningAgentId: null,
    activeAgentId: null,
    draftThread: null, // Unsaved conversational thread when starting fresh
    attachedImages: [],
    thumbCache: new Map(),
    drawerOpen: false,
    drawerTab: "settings",
    inboxCollapsed: false,
    progress: null,
    chatBusy: false,
    confirmDeleteId: null,
    drawerTargetsAgentId: null,
    draftCnTargets: [],
    draftShortsTargets: [],
  };

  const els = {
    countBadge: document.getElementById("agent-count-badge"),
    newBtn: document.getElementById("agent-new-btn"),
    list: document.getElementById("agent-list"),

    // Topbar
    hdrName: document.getElementById("agent-hdr-name"),
    topBizSelect: document.getElementById("agent-top-biz-select"),
    topAutonomy: document.getElementById("agent-top-autonomy"),
    hdrEnabled: document.getElementById("agent-hdr-enabled"),
    nextRunChip: document.getElementById("agent-next-run-chip"),
    runNowBtn: document.getElementById("agent-run-now-btn"),
    drawerToggleBtn: document.getElementById("agent-drawer-toggle-btn"),
    drawerBadge: document.getElementById("agent-drawer-badge"),

    // Inbox Strip
    inboxStrip: document.getElementById("agent-inbox-strip"),
    inboxStripTitle: document.getElementById("agent-inbox-strip-title"),
    inboxStripToggle: document.getElementById("agent-inbox-strip-toggle"),
    inboxList: document.getElementById("agent-inbox-list"),

    // Chat Feed
    chatFeed: document.getElementById("agent-chat-feed"),
    chatWelcome: document.getElementById("agent-chat-welcome"),
    starterCards: Array.from(document.querySelectorAll(".agent-starter-card")),
    chatMessages: document.getElementById("agent-chat-messages"),

    // Composer
    attachList: document.getElementById("agent-attach-list"),
    chatInput: document.getElementById("agent-chat-input"),
    attachImgBtn: document.getElementById("agent-attach-img-btn"),
    auditNowBtn: document.getElementById("agent-audit-now-btn"),
    chatSendBtn: document.getElementById("agent-chat-send-btn"),

    // Drawer
    drawer: document.getElementById("agent-drawer"),
    drawerCloseBtn: document.getElementById("agent-drawer-close-btn"),
    subtabBtns: Array.from(document.querySelectorAll("[data-agent-subtab]")),
    paneSettings: document.getElementById("agent-pane-settings"),
    paneTracking: document.getElementById("agent-pane-tracking"),
    paneTimeline: document.getElementById("agent-pane-timeline"),

    // Drawer: Settings
    deleteBtn: document.getElementById("agent-delete-btn"),
    cfgName: document.getElementById("agent-cfg-name"),
    cfgAutonomy: document.getElementById("agent-cfg-autonomy"),
    cfgEnableBlog: document.getElementById("agent-cfg-enable-blog"),
    cfgEnableCardnews: document.getElementById("agent-cfg-enable-cardnews"),
    cfgEnableShorts: document.getElementById("agent-cfg-enable-shorts"),
    cfgManageProfilesBtn: document.getElementById("agent-cfg-manage-profiles-btn"),
    cfgCnAddTargetBtn: document.getElementById("agent-cfg-cn-add-target-btn"),
    cfgCnTargetsList: document.getElementById("agent-cfg-cn-targets-list"),
    cfgShortsAddTargetBtn: document.getElementById("agent-cfg-shorts-add-target-btn"),
    cfgShortsTargetsList: document.getElementById("agent-cfg-shorts-targets-list"),
    cfgShortsModel: document.getElementById("agent-cfg-shorts-model"),
    cfgShortsResolution: document.getElementById("agent-cfg-shorts-resolution"),
    cfgShortsDuration: document.getElementById("agent-cfg-shorts-duration"),
    cfgTextModel: document.getElementById("agent-cfg-text-model"),
    cfgBlogPlatform: document.getElementById("agent-cfg-blog-platform"),
    cfgBlogProfile: document.getElementById("agent-cfg-blog-profile"),
    cfgBlogVisibility: document.getElementById("agent-cfg-blog-visibility"),
    cfgBlogImgCount: document.getElementById("agent-cfg-blog-img-count"),
    cfgBlogUrlLabel: document.getElementById("agent-cfg-blog-url-label"),
    cfgBlogUrl: document.getElementById("agent-cfg-blog-url"),
    cfgBlogCategory: document.getElementById("agent-cfg-blog-category"),
    cfgImgProvider: document.getElementById("agent-cfg-img-provider"),
    cfgImgRefMode: document.getElementById("agent-cfg-img-ref-mode"),
    cfgCnMode: document.getElementById("agent-cfg-cn-mode"),
    cfgCnSpec: document.getElementById("agent-cfg-cn-spec"),
    cfgCnSlides: document.getElementById("agent-cfg-cn-slides"),
    cfgCnGenImgs: document.getElementById("agent-cfg-cn-gen-imgs"),
    cfgCnQc: document.getElementById("agent-cfg-cn-qc"),
    cfgMinHours: document.getElementById("agent-cfg-min-hours"),
    cfgMaxHours: document.getElementById("agent-cfg-max-hours"),
    cfgPrefTime: document.getElementById("agent-cfg-pref-time"),
    cfgTrendDays: document.getElementById("agent-cfg-trend-days"),
    cfgWeekdaysWrap: document.getElementById("agent-cfg-weekdays"),
    cfgCheckpoints: document.getElementById("agent-cfg-checkpoints"),
    cfgGoal: document.getElementById("agent-cfg-goal"),
    cfgVoice: document.getElementById("agent-cfg-voice"),
    cfgSaveBtn: document.getElementById("agent-cfg-save-btn"),

    // Drawer: Tracking & Timeline
    trackUrlInput: document.getElementById("agent-track-url-input"),
    trackTitleInput: document.getElementById("agent-track-title-input"),
    trackAddBtn: document.getElementById("agent-track-add-btn"),
    drawerAuditBtn: document.getElementById("agent-drawer-audit-btn"),
    trackedList: document.getElementById("agent-tracked-list"),
    openBlogDirBtn: document.getElementById("agent-open-blog-dir-btn"),
    openSnsDirBtn: document.getElementById("agent-open-sns-dir-btn"),
    directivesPreview: document.getElementById("agent-directives-preview"),
    runsList: document.getElementById("agent-runs-list"),
  };

  function getBusinesses() {
    return Array.isArray(state.businesses) ? state.businesses : [];
  }

  function findBusiness(bizId) {
    if (!bizId) return null;
    return getBusinesses().find((b) => b.id === bizId) || null;
  }

  function ensureDraftThread() {
    if (!agState.draftThread) {
      const selectedBiz = findBusiness(state.selectedBusinessId || "");
      agState.draftThread = pure.resolveDefaultAgentDraft(selectedBiz, {
        businessId: selectedBiz?.id || "",
        businessName: selectedBiz?.name || "",
      });
    }
    return agState.draftThread;
  }

  function getActiveAgent() {
    if (agState.activeAgentId) {
      const found = agState.agents.find((a) => a.id === agState.activeAgentId);
      if (found) return found;
    }
    return ensureDraftThread();
  }

  function isPersistedAgent(agent) {
    return Boolean(agent && agState.agents.some((a) => a.id === agent.id));
  }

  function isBusy(agentId = null) {
    return Boolean(
      agState.chatBusy ||
        (agState.runningAgentId && (!agentId || agState.runningAgentId === agentId))
    );
  }

  async function ensurePersistedAgent(agent) {
    if (isPersistedAgent(agent)) return agent;
    const saved = await invoke("upsert_content_agent", { agentItem: agent });
    agState.draftThread = null;
    agState.activeAgentId = saved.id;
    const rest = agState.agents.filter((a) => a.id !== saved.id);
    agState.agents = [saved, ...rest];
    return saved;
  }

  function populateProfileSelect(selectEl, businessId, platform, currentVal = "") {
    if (!selectEl) return;
    const prev = currentVal ?? selectEl.value ?? "";
    selectEl.innerHTML = "";
    const selectable =
      getSelectableBrowserProfiles?.(businessId || null, platform || "naver") || [
        { id: "", label: "기본 프로필" },
        ...(getExtraProfilesForBusiness?.(businessId || null, platform || "naver") || []).map((p) => ({
          id: p.id,
          label: p.account ? `${p.label} (${p.account})` : p.label,
        })),
      ];
    for (const p of selectable) {
      const opt = document.createElement("option");
      opt.value = p.id || "";
      opt.textContent = p.label;
      selectEl.appendChild(opt);
    }
    if (prev && !selectable.some((p) => (p.id || "") === prev)) {
      const opt = document.createElement("option");
      opt.value = prev;
      opt.textContent = `알 수 없는 프로필 (${prev})`;
      selectEl.appendChild(opt);
    }
    selectEl.value = prev || "";
  }

  function hydrateAgentTargetsFromConfig(c) {
    const rawCn = Array.isArray(c?.cardnews_publish_targets) ? c.cardnews_publish_targets : [];
    const cnTargets =
      rawCn.length > 0
        ? rawCn.map((t) => ({
            platform: String(t.platform || "instagram").toLowerCase(),
            profile_id: String(t.profile_id || "").trim(),
            target_url: String(t.target_url || "").trim(),
            visibility: "",
          }))
        : (Array.isArray(c?.cardnews_publish_platforms) ? c.cardnews_publish_platforms : []).map((p) => ({
            platform: String(p || "instagram").toLowerCase(),
            profile_id: String(c?.cardnews_sns_profile_id || "").trim(),
            target_url: String(p || "").toLowerCase() === "facebook" ? String(c?.facebook_page_url || "").trim() : "",
            visibility: "",
          }));

    const rawSh = Array.isArray(c?.shorts_publish_targets) ? c.shorts_publish_targets : [];
    const shortsTargets = rawSh.map((t) => ({
      platform: String(t.platform || "youtube").toLowerCase(),
      profile_id: String(t.profile_id || "").trim(),
      target_url: String(t.target_url || "").trim(),
      visibility: String(t.visibility || (t.platform === "youtube" ? "public" : "")).trim(),
    }));
    return { cnTargets, shortsTargets };
  }

  function renderAgentTargetsList(container, targets, businessId, platformOptions, { showFbUrl = false, showYtVis = false } = {}) {
    if (!container) return;
    container.innerHTML = "";
    if (!Array.isArray(targets) || targets.length === 0) {
      const empty = document.createElement("div");
      empty.className = "agent-empty-box";
      empty.textContent = "자동 업로드 대상 미설정 (추가 버튼으로 플랫폼과 브라우저 프로필을 지정하세요)";
      container.appendChild(empty);
      return;
    }

    targets.forEach((t, idx) => {
      const row = document.createElement("div");
      row.className = "upload-target-row";

      const platSel = document.createElement("select");
      platSel.className = "upload-target-plat-select";
      for (const optDef of platformOptions) {
        const opt = document.createElement("option");
        opt.value = optDef.value;
        opt.textContent = optDef.label;
        platSel.appendChild(opt);
      }
      platSel.value = t.platform || platformOptions[0].value;
      platSel.onchange = () => {
        t.platform = platSel.value;
        if (t.platform === "youtube" && !t.visibility) t.visibility = "public";
        renderAgentTargetsList(container, targets, businessId, platformOptions, { showFbUrl, showYtVis });
      };

      const profSel = document.createElement("select");
      profSel.className = "upload-target-profile-select";
      profSel.title = "업로드에 사용할 전용 Chrome 브라우저 프로필";
      populateProfileSelect(profSel, businessId, t.platform, t.profile_id || "");
      profSel.onchange = () => {
        t.profile_id = profSel.value;
      };

      row.append(platSel, profSel);

      if (showYtVis && t.platform === "youtube") {
        const visSel = document.createElement("select");
        visSel.className = "upload-target-vis-select";
        for (const [v, l] of [
          ["public", "공개"],
          ["unlisted", "일부 공개"],
          ["private", "비공개"],
        ]) {
          const o = document.createElement("option");
          o.value = v;
          o.textContent = l;
          visSel.appendChild(o);
        }
        visSel.value = t.visibility || "public";
        visSel.onchange = () => {
          t.visibility = visSel.value;
        };
        row.appendChild(visSel);
      }

      if (showFbUrl && t.platform === "facebook") {
        const fbIn = document.createElement("input");
        fbIn.type = "url";
        fbIn.className = "upload-target-extra-input";
        fbIn.placeholder = "페이스북 페이지 URL (선택)";
        fbIn.value = t.target_url || "";
        fbIn.oninput = () => {
          t.target_url = fbIn.value;
        };
        row.appendChild(fbIn);
      }

      const loginBtn = document.createElement("button");
      loginBtn.type = "button";
      loginBtn.className = "btn btn-ghost btn-sm";
      loginBtn.textContent = "로그인";
      loginBtn.onclick = () =>
        void triggerPlatformLoginForBusiness?.(t.platform, businessId || null, t.profile_id || null);

      const rmBtn = document.createElement("button");
      rmBtn.type = "button";
      rmBtn.className = "btn btn-ghost btn-sm";
      rmBtn.textContent = "×";
      rmBtn.title = "대상 삭제";
      rmBtn.onclick = () => {
        targets.splice(idx, 1);
        renderAgentTargetsList(container, targets, businessId, platformOptions, { showFbUrl, showYtVis });
      };

      row.append(loginBtn, rmBtn);
      container.appendChild(row);
    });
  }

  function populateCardNewsModeOptions() {
    if (!els.cfgCnMode) return;
    const prev = els.cfgCnMode.value || "auto";
    els.cfgCnMode.innerHTML = "";
    const autoOpt = document.createElement("option");
    autoOpt.value = "auto";
    autoOpt.textContent = "AI 자동 선택 (추천)";
    els.cfgCnMode.appendChild(autoOpt);

    const cfg = getCardNewsConfig?.();
    const modes =
      Array.isArray(cfg?.modes) && cfg.modes.length > 0
        ? cfg.modes
        : [
            { id: "info_card", name: "정보형 카드뉴스" },
            { id: "swipe_comic", name: "넘겨보는 만화 · 인스타툰" },
            { id: "magazine_photo", name: "감성 매거진 · 업체 홍보" },
            { id: "checklist_tips", name: "체크리스트 · 비교/꿀팁" },
          ];
    for (const m of modes) {
      const opt = document.createElement("option");
      opt.value = m.id;
      opt.textContent = m.name || m.id;
      els.cfgCnMode.appendChild(opt);
    }
    els.cfgCnMode.value = prev;
  }

  function renderSidebar() {
    if (els.countBadge) els.countBadge.textContent = String(agState.agents.length);
    if (!els.list) return;
    els.list.innerHTML = "";

    const sorted = pure.sortAgentsForSidebar(agState.agents, agState.runningAgentId);
    if (sorted.length === 0) {
      const empty = document.createElement("div");
      empty.className = "agent-sidebar-empty";
      empty.textContent = "오른쪽 대화창에 첫 프롬프트를 입력하면 새 에이전트 대화가 시작됩니다.";
      els.list.appendChild(empty);
      return;
    }

    for (const ag of sorted) {
      const biz = findBusiness(ag.business_id);
      const isActive = agState.activeAgentId === ag.id;
      const isRunning = agState.runningAgentId === ag.id;
      const openCnt = pure.countOpenInbox(ag);

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "agent-list-item";
      if (isActive) btn.classList.add("active");
      if (isRunning) btn.classList.add("is-running");
      btn.onclick = () => {
        agState.draftThread = null;
        agState.activeAgentId = ag.id;
        agState.confirmDeleteId = null;
        renderView();
      };

      const top = document.createElement("div");
      top.className = "agent-list-top";
      const title = document.createElement("strong");
      title.textContent = ag.name;
      top.appendChild(title);
      if (openCnt > 0) {
        const badge = document.createElement("span");
        badge.className = "pill pill-warn";
        badge.textContent = `${openCnt}`;
        top.appendChild(badge);
      }

      const sub = document.createElement("div");
      sub.className = "agent-list-sub";
      const bizLabel = biz?.name || "업체 미연결";
      const autoLabel = pure.formatAutonomyLabel(ag.config?.autonomy_mode, { short: true });
      const stateText = isRunning
        ? "실행 중..."
        : !ag.enabled
          ? "수동 모드"
          : ag.next_run_at
            ? pure.formatCountdown(ag.next_run_at)
            : "대기";
      sub.textContent = `${bizLabel} · ${autoLabel} · ${stateText}`;

      btn.append(top, sub);
      els.list.appendChild(btn);
    }
  }

  function renderTopbar(agent) {
    if (els.hdrName) els.hdrName.textContent = agent.name || "새 콘텐츠 에이전트";

    if (els.topBizSelect) {
      els.topBizSelect.innerHTML = "";
      const emptyOpt = document.createElement("option");
      emptyOpt.value = "";
      emptyOpt.textContent = "업체 미연결 (대화로 알려주세요)";
      els.topBizSelect.appendChild(emptyOpt);
      for (const b of getBusinesses()) {
        const opt = document.createElement("option");
        opt.value = b.id;
        opt.textContent = b.category ? `${b.name} · ${b.category}` : b.name;
        els.topBizSelect.appendChild(opt);
      }
      els.topBizSelect.value = agent.business_id || "";
    }

    if (els.topAutonomy) {
      els.topAutonomy.value = agent.config?.autonomy_mode || "approval";
    }
    if (els.hdrEnabled) {
      els.hdrEnabled.checked = Boolean(agent.enabled);
    }

    if (els.nextRunChip) {
      els.nextRunChip.textContent = !agent.business_id
        ? ""
        : agent.enabled && agent.next_run_at
          ? `다음: ${pure.formatCountdown(agent.next_run_at)}`
          : agent.enabled
            ? "일정 대기"
            : "일시정지";
    }

    const busy = isBusy();
    if (els.runNowBtn) els.runNowBtn.disabled = busy || !agent.business_id;
    if (els.auditNowBtn) els.auditNowBtn.disabled = busy || !agent.business_id;
    if (els.chatSendBtn) els.chatSendBtn.disabled = busy;

    const trackedCount = (agent.tracked_posts || []).length;
    if (els.drawerBadge) {
      els.drawerBadge.textContent = String(trackedCount);
      els.drawerBadge.classList.toggle("hidden", trackedCount === 0);
    }
  }

  function renderInboxStrip(agent) {
    if (!els.inboxStrip || !els.inboxList) return;
    const openItems = pure.filterInboxItems(agent.inbox, { includeClosed: false });
    els.inboxStrip.classList.toggle("hidden", openItems.length === 0);
    if (openItems.length === 0) return;

    if (els.inboxStripTitle) {
      els.inboxStripTitle.textContent = `확인 대기 ${openItems.length}건`;
    }
    if (els.inboxStripToggle) {
      els.inboxStripToggle.textContent = agState.inboxCollapsed ? "펼치기" : "접기";
    }
    els.inboxList.classList.toggle("hidden", agState.inboxCollapsed);
    if (agState.inboxCollapsed) return;

    els.inboxList.innerHTML = "";
    for (const item of openItems) {
      const card = document.createElement("div");
      card.className = "agent-inbox-item";

      const head = document.createElement("div");
      head.className = "agent-inbox-head";
      const kMeta = pure.INBOX_KIND_META[item.kind] || {
        label: item.kind,
        pillClass: "pill-neutral",
      };
      const pill = document.createElement("span");
      pill.className = `pill ${kMeta.pillClass}`;
      pill.textContent = kMeta.label;
      const title = document.createElement("strong");
      title.textContent = item.title || kMeta.label;
      head.append(pill, title);
      card.appendChild(head);

      if (item.summary) {
        const sum = document.createElement("p");
        sum.className = "agent-inbox-summary";
        sum.textContent = item.summary;
        card.appendChild(sum);
      }

      const actions = document.createElement("div");
      actions.className = "agent-inbox-actions";

      if (item.kind === "approval_publish" && item.post_id) {
        const pubBtn = document.createElement("button");
        pubBtn.type = "button";
        pubBtn.className = "btn btn-primary btn-sm";
        pubBtn.textContent = "바로 발행";
        pubBtn.onclick = () => void handleApprovePublish(agent.id, item.id, "publish", pubBtn);

        const draftBtn = document.createElement("button");
        draftBtn.type = "button";
        draftBtn.className = "btn btn-secondary btn-sm";
        draftBtn.textContent = "임시저장";
        draftBtn.onclick = () => void handleApprovePublish(agent.id, item.id, "draft", draftBtn);

        const openBtn = document.createElement("button");
        openBtn.type = "button";
        openBtn.className = "btn btn-ghost btn-sm";
        openBtn.textContent = "에디터 보기";
        openBtn.onclick = () => bridge.openSavedPost?.(item.post_id);

        actions.append(pubBtn, draftBtn, openBtn);
      } else if (item.kind === "cardnews_publish_approval" && item.deck_id) {
        const pubSnsBtn = document.createElement("button");
        pubSnsBtn.type = "button";
        pubSnsBtn.className = "btn btn-primary btn-sm";
        pubSnsBtn.textContent = "SNS 업로드 승인";
        pubSnsBtn.onclick = () => void handleApprovePublish(agent.id, item.id, "publish", pubSnsBtn);

        const openCnBtn = document.createElement("button");
        openCnBtn.type = "button";
        openCnBtn.className = "btn btn-secondary btn-sm";
        openCnBtn.textContent = "카드뉴스 보기";
        openCnBtn.onclick = () => bridge.openCardNewsDeck?.(item.deck_id);

        actions.append(pubSnsBtn, openCnBtn);
      } else if (item.kind === "shorts_publish_approval" && item.deck_id) {
        const pubShBtn = document.createElement("button");
        pubShBtn.type = "button";
        pubShBtn.className = "btn btn-primary btn-sm";
        pubShBtn.textContent = "쇼츠 업로드 승인";
        pubShBtn.onclick = () => void handleApprovePublish(agent.id, item.id, "publish", pubShBtn);

        const openShBtn = document.createElement("button");
        openShBtn.type = "button";
        openShBtn.className = "btn btn-secondary btn-sm";
        openShBtn.textContent = "쇼츠 보기";
        openShBtn.onclick = () => {
          setStageTab?.("shorts");
          window.ShortsStudio?.openProject?.(item.deck_id);
        };

        actions.append(pubShBtn, openShBtn);
      } else if (item.kind === "kie_api_key_needed") {
        const keyBtn = document.createElement("button");
        keyBtn.type = "button";
        keyBtn.className = "btn btn-primary btn-sm";
        keyBtn.textContent = "Kie.ai API 키 입력";
        keyBtn.onclick = () => bridge.openSettingsModal?.({ focusKie: true });
        actions.append(keyBtn);
      } else if (item.kind === "cardnews_ready" && item.deck_id) {
        const openCnBtn = document.createElement("button");
        openCnBtn.type = "button";
        openCnBtn.className = "btn btn-secondary btn-sm";
        openCnBtn.textContent = "카드뉴스 열기";
        openCnBtn.onclick = () => bridge.openCardNewsDeck?.(item.deck_id);

        const urlIn = document.createElement("input");
        urlIn.type = "url";
        urlIn.className = "agent-inline-input";
        urlIn.placeholder = "업로드한 SNS URL 입력...";

        const regBtn = document.createElement("button");
        regBtn.type = "button";
        regBtn.className = "btn btn-primary btn-sm";
        regBtn.textContent = "URL 추적 등록";
        regBtn.onclick = () =>
          void handleRegisterTrackedUrl(
            agent.id,
            urlIn.value,
            "sns",
            item.deck_id,
            item.title,
            item.id,
            regBtn
          );

        actions.append(openCnBtn, urlIn, regBtn);
      } else if (item.kind === "ask_conversion") {
        const noteIn = document.createElement("input");
        noteIn.type = "text";
        noteIn.className = "agent-inline-input";
        noteIn.placeholder = "메모 (예: 카톡 문의 3건)";

        const yesBtn = document.createElement("button");
        yesBtn.type = "button";
        yesBtn.className = "btn btn-success btn-sm";
        yesBtn.textContent = "예, 잘 돼요";
        yesBtn.onclick = () =>
          void handleInboxResponse(agent.id, item.id, "conversion", "yes", noteIn.value, null, yesBtn);

        const noBtn = document.createElement("button");
        noBtn.type = "button";
        noBtn.className = "btn btn-primary btn-sm";
        noBtn.textContent = "아니요, 부족해요";
        noBtn.onclick = () =>
          void handleInboxResponse(agent.id, item.id, "conversion", "no", noteIn.value, null, noBtn);

        actions.append(noteIn, yesBtn, noBtn);
      } else if (item.kind === "need_views") {
        const viewsIn = document.createElement("input");
        viewsIn.type = "number";
        viewsIn.min = "0";
        viewsIn.className = "agent-inline-input";
        viewsIn.placeholder = "조회수 입력";

        const submitBtn = document.createElement("button");
        submitBtn.type = "button";
        submitBtn.className = "btn btn-primary btn-sm";
        submitBtn.textContent = "반영";
        submitBtn.onclick = () => {
          const v = parseInt(viewsIn.value, 10);
          if (!Number.isFinite(v) || v < 0) {
            showToast("0 이상의 조회수 숫자를 입력해 주세요.");
            viewsIn.focus();
            return;
          }
          void handleInboxResponse(agent.id, item.id, "views", null, null, v, submitBtn);
        };
        actions.append(viewsIn, submitBtn);
      }

      const dismissBtn = document.createElement("button");
      dismissBtn.type = "button";
      dismissBtn.className = "btn btn-ghost btn-sm";
      dismissBtn.textContent = "무시";
      dismissBtn.onclick = () =>
        void handleInboxResponse(agent.id, item.id, "dismiss", null, null, null, dismissBtn);
      actions.appendChild(dismissBtn);

      card.appendChild(actions);
      els.inboxList.appendChild(card);
    }
  }

  function renderToolCard(agent, tr) {
    const card = document.createElement("div");
    card.className = "agent-tool-card";
    if (tr.status === "error") card.classList.add("is-error");
    if (tr.status === "warn") card.classList.add("is-warn");

    const head = document.createElement("div");
    head.className = "agent-tool-card-head";
    const badge = document.createElement("span");
    badge.className = `pill ${
      tr.status === "ok" ? "pill-ok" : tr.status === "warn" ? "pill-warn" : "pill-err"
    }`;
    badge.textContent = pure.formatToolLabel(tr.tool);
    const title = document.createElement("strong");
    title.textContent = tr.title || pure.formatToolLabel(tr.tool);
    head.append(badge, title);
    card.appendChild(head);

    if (tr.detail) {
      const det = document.createElement("p");
      det.className = "agent-tool-card-detail";
      det.textContent = tr.detail;
      card.appendChild(det);
    }

    if (Array.isArray(tr.image_paths) && tr.image_paths.length > 0) {
      const thumbsWrap = document.createElement("div");
      thumbsWrap.className = "agent-tool-thumbs";
      tr.image_paths.slice(0, 4).forEach((imgPath) => {
        const item = document.createElement("div");
        item.className = "agent-tool-thumb-item";

        const imgEl = document.createElement("img");
        imgEl.className = "agent-tool-thumb-img";
        imgEl.alt = "생성 이미지";
        const cached = agState.thumbCache.get(imgPath);
        if (cached) {
          imgEl.src = cached;
        } else {
          invoke("read_image_thumbnail", { path: imgPath })
            .then((url) => {
              if (url) {
                agState.thumbCache.set(imgPath, url);
                imgEl.src = url;
              }
            })
            .catch(() => {});
        }

        const btnRow = document.createElement("div");
        btnRow.className = "agent-tool-thumb-actions";

        const blogBtn = document.createElement("button");
        blogBtn.type = "button";
        blogBtn.className = "btn btn-ghost btn-sm";
        blogBtn.textContent = "블로그 첨부";
        blogBtn.onclick = () => {
          bridge.attachImageToBlog?.(imgPath, {
            thumb: agState.thumbCache.get(imgPath) || "",
          });
          setStageTab?.("blog");
        };

        const cnRefBtn = document.createElement("button");
        cnRefBtn.type = "button";
        cnRefBtn.className = "btn btn-ghost btn-sm";
        cnRefBtn.textContent = "카드뉴스 참고";
        cnRefBtn.onclick = () => {
          const added = bridge.attachImageToCardNews?.(imgPath, "");
          setStageTab?.("cardnews");
          if (added) showToast?.("카드뉴스 참고 이미지에 추가했습니다.");
        };

        btnRow.append(blogBtn, cnRefBtn);
        item.append(imgEl, btnRow);
        thumbsWrap.appendChild(item);
      });
      card.appendChild(thumbsWrap);
    }

    const actions = document.createElement("div");
    actions.className = "agent-tool-card-actions";

    if (tr.post_id) {
      const editBtn = document.createElement("button");
      editBtn.type = "button";
      editBtn.className = "btn btn-secondary btn-sm";
      editBtn.textContent = "블로그 에디터 열기";
      editBtn.onclick = () => bridge.openSavedPost?.(tr.post_id);
      actions.appendChild(editBtn);

      if (!tr.url && tr.inbox_id) {
        const pubBtn = document.createElement("button");
        pubBtn.type = "button";
        pubBtn.className = "btn btn-primary btn-sm";
        pubBtn.textContent = "바로 발행";
        pubBtn.onclick = () => void handleApprovePublish(agent.id, tr.inbox_id, "publish", pubBtn);

        const draftBtn = document.createElement("button");
        draftBtn.type = "button";
        draftBtn.className = "btn btn-ghost btn-sm";
        draftBtn.textContent = "임시저장";
        draftBtn.onclick = () => void handleApprovePublish(agent.id, tr.inbox_id, "draft", draftBtn);
        actions.append(pubBtn, draftBtn);
      }
    }

    if (tr.deck_id) {
      const isShortsTool =
        tr.tool === "generate_shorts" || tr.tool === "publish_shorts" || tr.tool === "manage_shorts";
      const cnBtn = document.createElement("button");
      cnBtn.type = "button";
      cnBtn.className = "btn btn-secondary btn-sm";
      cnBtn.textContent = isShortsTool ? "쇼츠 스튜디오 열기" : "카드뉴스 스튜디오 열기";
      cnBtn.onclick = () => {
        if (isShortsTool) {
          setStageTab?.("shorts");
          window.ShortsStudio?.openProject?.(tr.deck_id);
        } else {
          bridge.openCardNewsDeck?.(tr.deck_id);
        }
      };
      actions.appendChild(cnBtn);
    }

    if (tr.trend_report_id) {
      const trBtn = document.createElement("button");
      trBtn.type = "button";
      trBtn.className = "btn btn-secondary btn-sm";
      trBtn.textContent = "트렌드 리포트 열기";
      trBtn.onclick = () => bridge.openTrendReport?.(tr.trend_report_id);
      actions.appendChild(trBtn);
    }

    if (tr.audit_id) {
      const audBtn = document.createElement("button");
      audBtn.type = "button";
      audBtn.className = "btn btn-secondary btn-sm";
      audBtn.textContent = "품질 진단 상세";
      audBtn.onclick = () => bridge.openQualityAudit?.(tr.audit_id);
      actions.appendChild(audBtn);
    }

    if (tr.job_id) {
      const jobBtn = document.createElement("button");
      jobBtn.type = "button";
      jobBtn.className = "btn btn-secondary btn-sm";
      jobBtn.textContent = "스케줄러에서 보기";
      jobBtn.onclick = () => {
        setStageTab?.("scheduler");
        window.SchedulerStudio?.focusJob?.(tr.job_id);
      };
      actions.appendChild(jobBtn);
    }

    if (tr.next_run_at) {
      const schedBtn = document.createElement("button");
      schedBtn.type = "button";
      schedBtn.className = "btn btn-ghost btn-sm";
      schedBtn.textContent = `스케줄 (${formatShortTimestamp(tr.next_run_at)})`;
      schedBtn.onclick = () => setStageTab?.("scheduler");
      actions.appendChild(schedBtn);
    }

    if (tr.url) {
      const linkBtn = document.createElement("button");
      linkBtn.type = "button";
      linkBtn.className = "btn btn-ghost btn-sm";
      linkBtn.textContent = tr.tool === "browse_url" ? "페이지 열기 ↗" : "발행 링크 ↗";
      linkBtn.onclick = () => openExternalSafe?.(tr.url);
      actions.appendChild(linkBtn);
    }

    if (actions.childElementCount > 0) {
      card.appendChild(actions);
    }
    return card;
  }

  function renderChatFeed(agent) {
    const msgs = Array.isArray(agent.messages) ? agent.messages : [];
    els.chatWelcome?.classList.toggle("hidden", msgs.length > 0);
    if (!els.chatMessages) return;
    els.chatMessages.innerHTML = "";

    for (let i = 0; i < msgs.length; i++) {
      const m = msgs[i];
      const isLast = i === msgs.length - 1;
      const bubble = document.createElement("div");
      bubble.className = `agent-chat-bubble ${m.role === "user" ? "is-user" : "is-agent"}`;

      if (m.role !== "user") {
        const who = document.createElement("div");
        who.className = "agent-bubble-role";
        who.textContent = "✦ AI 총괄 에이전트";
        bubble.appendChild(who);
      }

      const txt = document.createElement("div");
      txt.className = "agent-chat-text";
      txt.textContent = m.text || "";
      bubble.appendChild(txt);

      if (Array.isArray(m.attached_images) && m.attached_images.length > 0) {
        const attWrap = document.createElement("div");
        attWrap.className = "agent-chat-actions";
        for (const imgName of m.attached_images) {
          const p = document.createElement("span");
          p.className = "pill pill-neutral";
          p.textContent = `📎 ${imgName}`;
          attWrap.appendChild(p);
        }
        bubble.appendChild(attWrap);
      }

      if (Array.isArray(m.tool_results) && m.tool_results.length > 0) {
        const toolsWrap = document.createElement("div");
        toolsWrap.className = "agent-tool-cards";
        for (const tr of m.tool_results) {
          toolsWrap.appendChild(renderToolCard(agent, tr));
        }
        bubble.appendChild(toolsWrap);
      }

      if (Array.isArray(m.actions_summary) && m.actions_summary.length > 0 && (!m.tool_results || m.tool_results.length === 0)) {
        const actWrap = document.createElement("div");
        actWrap.className = "agent-chat-actions";
        for (const a of m.actions_summary) {
          const p = document.createElement("span");
          p.className = "pill pill-ok";
          p.textContent = a;
          actWrap.appendChild(p);
        }
        bubble.appendChild(actWrap);
      }

      if (isLast && m.role !== "user" && Array.isArray(m.suggested_followups) && m.suggested_followups.length > 0) {
        const fuWrap = document.createElement("div");
        fuWrap.className = "agent-followup-chips";
        for (const promptText of m.suggested_followups) {
          const chip = document.createElement("button");
          chip.type = "button";
          chip.className = "chip-pill";
          chip.textContent = promptText;
          chip.onclick = () => void handleSendChat(promptText);
          fuWrap.appendChild(chip);
        }
        bubble.appendChild(fuWrap);
      }

      els.chatMessages.appendChild(bubble);
    }

    renderThinkingBubble(agent);

    if (els.chatFeed) {
      els.chatFeed.scrollTop = els.chatFeed.scrollHeight;
    }
  }

  function renderThinkingBubble(agent) {
    if (!els.chatMessages) return;
    const existing = els.chatMessages.querySelector("#agent-thinking-bubble");
    if (!agent) {
      existing?.remove();
      return;
    }
    const p = agState.progress;
    const show =
      Boolean(p && p.running && p.agent_id === agent.id) ||
      agState.runningAgentId === agent.id ||
      agState.chatBusy;
    if (!show) {
      existing?.remove();
      return;
    }

    const phaseSuffixMap = {
      browse: "웹페이지 확인 중",
      observe: "성과 점검 중",
      trend: "트렌드 분석 중",
      strategize: "전략 기획 중",
      produce_blog: "블로그 글 생성 중",
      produce_cardnews: "카드뉴스 제작 중",
      publish: "발행 · 업로드 중",
      schedule: "스케줄 예약 중",
      images: "이미지 생성 중",
      scheduler: "스케줄러 작업 중",
      tool: "작업 실행 중",
    };
    const activePhase = p && p.agent_id === agent.id ? p.phase : "";
    const suffix = phaseSuffixMap[activePhase] || "";
    const labelText = suffix ? `Thinking... · ${suffix}` : "Thinking...";

    let bubble = existing;
    if (!bubble) {
      bubble = document.createElement("div");
      bubble.id = "agent-thinking-bubble";
      bubble.className = "agent-chat-bubble is-agent is-thinking";

      const who = document.createElement("div");
      who.className = "agent-bubble-role";
      who.textContent = "✦ AI 총괄 에이전트";

      const row = document.createElement("div");
      row.className = "agent-thinking-row";

      const dot = document.createElement("span");
      dot.className = "agent-thinking-dot";
      dot.setAttribute("aria-hidden", "true");

      const text = document.createElement("span");
      text.className = "agent-thinking-text";

      const stopBtn = document.createElement("button");
      stopBtn.type = "button";
      stopBtn.className = "agent-thinking-stop";
      stopBtn.textContent = "중단";
      stopBtn.onclick = () => {
        void invoke("cancel_active_task");
        showToast("에이전트 작업 중단을 요청했습니다.");
      };

      row.append(dot, text, stopBtn);
      bubble.append(who, row);
      els.chatMessages.appendChild(bubble);
    }

    const textEl = bubble.querySelector(".agent-thinking-text");
    if (textEl) textEl.textContent = labelText;
    if (els.chatFeed) els.chatFeed.scrollTop = els.chatFeed.scrollHeight;
  }

  function renderAttachments() {
    if (!els.attachList) return;
    els.attachList.classList.toggle("hidden", agState.attachedImages.length === 0);
    els.attachList.innerHTML = "";
    agState.attachedImages.forEach((path, idx) => {
      const chip = document.createElement("span");
      chip.className = "pill pill-neutral";
      const fileName = path.split(/[\\/]/).pop() || `사진 ${idx + 1}`;
      chip.textContent = `📎 ${fileName}`;
      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "btn btn-ghost btn-sm";
      rm.textContent = "×";
      rm.onclick = () => {
        agState.attachedImages.splice(idx, 1);
        renderAttachments();
      };
      chip.appendChild(rm);
      els.attachList.appendChild(chip);
    });
  }

  function setDrawerTab(tab) {
    agState.drawerTab = ["settings", "tracking", "timeline"].includes(tab) ? tab : "settings";
    for (const btn of els.subtabBtns) {
      btn.classList.toggle("active", btn.dataset.agentSubtab === agState.drawerTab);
    }
    els.paneSettings?.classList.toggle("hidden", agState.drawerTab !== "settings");
    els.paneTracking?.classList.toggle("hidden", agState.drawerTab !== "tracking");
    els.paneTimeline?.classList.toggle("hidden", agState.drawerTab !== "timeline");
  }

  function syncBlogUrlLabel(platform) {
    const isTistory = platform === "tistory";
    if (els.cfgBlogUrlLabel) {
      els.cfgBlogUrlLabel.textContent = isTistory ? "티스토리 블로그 URL" : "네이버 블로그 URL";
    }
    if (els.cfgBlogUrl) {
      els.cfgBlogUrl.placeholder = isTistory
        ? "https://example.tistory.com"
        : "https://blog.naver.com/myblog";
    }
  }

  function renderDrawer(agent) {
    els.drawer?.classList.toggle("hidden", !agState.drawerOpen);
    if (!agState.drawerOpen) return;
    setDrawerTab(agState.drawerTab);

    // Settings
    const c = agent.config || {};
    populateCardNewsModeOptions();
    if (els.cfgName) els.cfgName.value = agent.name || "";
    if (els.cfgAutonomy) els.cfgAutonomy.value = c.autonomy_mode || "approval";
    if (els.cfgEnableBlog) els.cfgEnableBlog.checked = c.enable_blog !== false;
    if (els.cfgEnableCardnews) els.cfgEnableCardnews.checked = c.enable_cardnews !== false;
    if (els.cfgEnableShorts) els.cfgEnableShorts.checked = Boolean(c.enable_shorts);
    if (agState.drawerTargetsAgentId !== `${agent.id}:${agent.updated_at || 0}`) {
      const hydrated = hydrateAgentTargetsFromConfig(c);
      agState.draftCnTargets = hydrated.cnTargets;
      agState.draftShortsTargets = hydrated.shortsTargets;
      agState.drawerTargetsAgentId = `${agent.id}:${agent.updated_at || 0}`;
    }
    renderAgentTargetsList(
      els.cfgCnTargetsList,
      agState.draftCnTargets,
      agent.business_id,
      [
        { value: "instagram", label: "인스타그램" },
        { value: "facebook", label: "페이스북" },
        { value: "threads", label: "쓰레드" },
      ],
      { showFbUrl: true }
    );
    renderAgentTargetsList(
      els.cfgShortsTargetsList,
      agState.draftShortsTargets,
      agent.business_id,
      [
        { value: "youtube", label: "유튜브 쇼츠" },
        { value: "tiktok", label: "틱톡" },
        { value: "instagram", label: "인스타그램 릴스" },
        { value: "threads", label: "쓰레드" },
        { value: "naver_tv", label: "네이버TV" },
      ],
      { showYtVis: true }
    );
    if (els.cfgShortsModel) {
      const targetModel = c.shorts_model || "bytedance/seedance-2-fast";
      if (targetModel && !Array.from(els.cfgShortsModel.options).some((o) => o.value === targetModel)) {
        const opt = document.createElement("option");
        opt.value = targetModel;
        opt.textContent = targetModel;
        els.cfgShortsModel.appendChild(opt);
      }
      els.cfgShortsModel.value = targetModel;
    }
    syncAgentShortsResolutionOptions(c.shorts_resolution || "720p");
    syncAgentShortsDurationOptions(c.shorts_duration_sec ?? 8);
    if (els.cfgTextModel) els.cfgTextModel.value = c.text_model || "";
    const plat = c.blog_platform || "naver";
    if (els.cfgBlogPlatform) els.cfgBlogPlatform.value = plat;
    syncBlogUrlLabel(plat);
    populateProfileSelect(
      els.cfgBlogProfile,
      agent.business_id,
      c.blog_platform || "naver",
      c.blog_profile_id || ""
    );
    if (els.cfgBlogVisibility) els.cfgBlogVisibility.value = c.blog_visibility || "public";
    if (els.cfgBlogUrl) els.cfgBlogUrl.value = c.blog_url || "";
    if (els.cfgBlogCategory) els.cfgBlogCategory.value = c.blog_category || "";
    if (els.cfgBlogImgCount) {
      els.cfgBlogImgCount.value = c.blog_image_dynamic ? "auto" : String(c.blog_image_count ?? 6);
    }
    if (els.cfgImgProvider) els.cfgImgProvider.value = c.image_provider && c.image_provider !== "antigravity" ? c.image_provider : "deapi";
    if (els.cfgImgRefMode) els.cfgImgRefMode.value = c.image_ref_mode || "auto";
    if (els.cfgCnMode) els.cfgCnMode.value = c.cardnews_mode_id || "auto";
    if (els.cfgCnSpec) els.cfgCnSpec.value = c.cardnews_spec_id || "ig_4_5";
    if (els.cfgCnSlides) els.cfgCnSlides.value = String(c.cardnews_slide_count ?? 6);
    if (els.cfgCnGenImgs) els.cfgCnGenImgs.checked = c.cardnews_generate_images !== false;
    if (els.cfgCnQc) els.cfgCnQc.checked = c.cardnews_run_consistency_qc !== false;
    if (els.cfgMinHours) els.cfgMinHours.value = String(c.min_interval_hours ?? 24);
    if (els.cfgMaxHours) els.cfgMaxHours.value = String(c.max_interval_hours ?? 168);
    if (els.cfgPrefTime) els.cfgPrefTime.value = c.preferred_time || "10:00";
    if (els.cfgTrendDays) els.cfgTrendDays.value = String(c.trend_refresh_days ?? 7);
    if (els.cfgCheckpoints) {
      els.cfgCheckpoints.value = Array.isArray(c.audit_checkpoints_days)
        ? c.audit_checkpoints_days.join(", ")
        : "3, 7";
    }
    if (els.cfgGoal) els.cfgGoal.value = c.goal || "";
    if (els.cfgVoice) els.cfgVoice.value = c.brand_voice || "";

    const wds = new Set(Array.isArray(c.active_weekdays) ? c.active_weekdays : [1, 2, 3, 4, 5]);
    els.cfgWeekdaysWrap?.querySelectorAll('input[type="checkbox"]').forEach((cb) => {
      cb.checked = wds.has(parseInt(cb.value, 10));
    });
    if (els.deleteBtn) {
      els.deleteBtn.classList.toggle("hidden", !isPersistedAgent(agent));
      els.deleteBtn.textContent =
        agState.confirmDeleteId === agent.id ? "정말 삭제하시겠습니까?" : "에이전트 삭제";
    }

    // Tracking
    if (els.trackedList) {
      els.trackedList.innerHTML = "";
      const items = Array.isArray(agent.tracked_posts) ? agent.tracked_posts : [];
      if (items.length === 0) {
        const empty = document.createElement("div");
        empty.className = "agent-empty-box";
        empty.textContent = "아직 추적 중인 발행 URL이 없습니다.";
        els.trackedList.appendChild(empty);
      } else {
        for (const item of items) {
          const row = document.createElement("div");
          row.className = "agent-tracked-item";
          const top = document.createElement("div");
          top.className = "agent-tracked-top";
          const left = document.createElement("div");
          left.className = "row-actions";
          const platPill = document.createElement("span");
          platPill.className = "pill pill-neutral";
          platPill.textContent = item.platform || item.channel;
          const title = document.createElement("strong");
          title.textContent = item.title || item.url;
          left.append(platPill, title);

          const cpWrap = document.createElement("div");
          cpWrap.className = "row-actions";
          for (const cp of pure.summarizeTrackedCheckpoints(item)) {
            const cPill = document.createElement("span");
            cPill.className = `pill ${
              cp.status === "done" ? "pill-ok" : cp.status === "due" ? "pill-warn" : "pill-neutral"
            }`;
            cPill.textContent = `${cp.label}${cp.status === "done" ? " ✓" : ""}`;
            cpWrap.appendChild(cPill);
          }
          if (typeof item.last_score === "number") {
            const scPill = document.createElement("span");
            scPill.className = "pill pill-info";
            scPill.textContent = `${item.last_score}점`;
            cpWrap.appendChild(scPill);
          }
          top.append(left, cpWrap);
          row.appendChild(top);

          const meta = document.createElement("div");
          meta.className = "agent-tracked-meta";
          const span = document.createElement("span");
          span.className = "hint";
          span.textContent = `조회 ${item.last_views ?? "-"} · 좋아요 ${item.last_likes ?? "-"} · 댓글 ${item.last_comments ?? "-"}`;
          const btns = document.createElement("div");
          btns.className = "row-actions";
          if (item.last_audit_id) {
            const audBtn = document.createElement("button");
            audBtn.type = "button";
            audBtn.className = "btn btn-ghost btn-sm";
            audBtn.textContent = "진단 보기";
            audBtn.onclick = () => bridge.openQualityAudit?.(item.last_audit_id);
            btns.appendChild(audBtn);
          }
          if (item.url) {
            const linkBtn = document.createElement("button");
            linkBtn.type = "button";
            linkBtn.className = "btn btn-ghost btn-sm";
            linkBtn.textContent = "열기 ↗";
            linkBtn.onclick = () => openExternalSafe?.(item.url);
            btns.appendChild(linkBtn);
          }
          meta.append(span, btns);
          row.appendChild(meta);
          els.trackedList.appendChild(row);
        }
      }
    }

    if (els.directivesPreview) {
      els.directivesPreview.innerHTML = "";
      const dirs = (Array.isArray(state.qualityDirectives) ? state.qualityDirectives : []).filter(
        (d) => d.active && d.business_id === agent.business_id
      );
      if (dirs.length === 0) {
        const empty = document.createElement("div");
        empty.className = "agent-empty-box";
        empty.textContent = "활성화된 개선 지침이 없습니다.";
        els.directivesPreview.appendChild(empty);
      } else {
        for (const d of dirs.slice(0, 10)) {
          const row = document.createElement("div");
          row.className = "agent-directive-row";
          const chPill = document.createElement("span");
          chPill.className = `pill ${d.channel === "sns" ? "pill-info" : "pill-neutral"}`;
          chPill.textContent = d.channel === "sns" ? "SNS" : "블로그";
          const txt = document.createElement("span");
          txt.textContent = d.rule_text;
          row.append(chPill, txt);
          els.directivesPreview.appendChild(row);
        }
      }
    }

    // Timeline
    if (els.runsList) {
      els.runsList.innerHTML = "";
      const runs = Array.isArray(agent.runs) ? agent.runs : [];
      if (runs.length === 0) {
        const empty = document.createElement("div");
        empty.className = "agent-empty-box";
        empty.textContent = "실행된 자율 사이클 이력이 없습니다.";
        els.runsList.appendChild(empty);
      } else {
        for (const run of runs) {
          const card = document.createElement("div");
          card.className = "agent-run-card";
          const head = document.createElement("div");
          head.className = "agent-run-head";
          const stPill = document.createElement("span");
          stPill.className = `pill ${
            run.status === "success" ? "pill-ok" : run.status === "partial" ? "pill-warn" : "pill-err"
          }`;
          stPill.textContent = run.status === "success" ? "완료" : run.status === "partial" ? "경고" : "오류";
          const title = document.createElement("strong");
          title.textContent = run.summary || "사이클";
          const time = document.createElement("span");
          time.className = "hint";
          time.textContent = formatShortTimestamp(run.finished_at || run.started_at);
          head.append(stPill, title, time);
          card.appendChild(head);

          if (Array.isArray(run.steps) && run.steps.length > 0) {
            const stepsWrap = document.createElement("div");
            stepsWrap.className = "agent-steps-list";
            for (const s of run.steps) {
              const row = document.createElement("div");
              row.className = "agent-step-row";
              const sp = document.createElement("span");
              sp.className = `pill ${
                s.status === "ok"
                  ? "pill-ok"
                  : s.status === "warn"
                    ? "pill-warn"
                    : s.status === "error"
                      ? "pill-err"
                      : "pill-neutral"
              }`;
              sp.textContent = s.label || s.phase;
              const det = document.createElement("span");
              det.className = "agent-step-detail";
              det.textContent = s.detail;
              row.append(sp, det);
              stepsWrap.appendChild(row);
            }
            card.appendChild(stepsWrap);
          }

          const jumpRow = document.createElement("div");
          jumpRow.className = "row-actions";
          if (run.created_post_id) {
            const b = document.createElement("button");
            b.type = "button";
            b.className = "btn btn-secondary btn-sm";
            b.textContent = "글 열기";
            b.onclick = () => bridge.openSavedPost?.(run.created_post_id);
            jumpRow.appendChild(b);
          }
          if (run.created_deck_id) {
            const b = document.createElement("button");
            b.type = "button";
            b.className = "btn btn-secondary btn-sm";
            b.textContent = "카드뉴스 열기";
            b.onclick = () => bridge.openCardNewsDeck?.(run.created_deck_id);
            jumpRow.appendChild(b);
          }
          if (run.trend_report_id) {
            const b = document.createElement("button");
            b.type = "button";
            b.className = "btn btn-ghost btn-sm";
            b.textContent = "트렌드";
            b.onclick = () => bridge.openTrendReport?.(run.trend_report_id);
            jumpRow.appendChild(b);
          }
          if (jumpRow.childElementCount > 0) card.appendChild(jumpRow);
          els.runsList.appendChild(card);
        }
      }
    }
  }

  function renderView() {
    const active = getActiveAgent();
    renderSidebar();
    renderTopbar(active);
    renderInboxStrip(active);
    renderChatFeed(active);
    renderAttachments();
    renderDrawer(active);
  }

  async function loadAgentStore({ selectFirstIfNone = false } = {}) {
    try {
      const snap = await invoke("load_agent_store");
      agState.agents = Array.isArray(snap?.store?.agents) ? snap.store.agents : [];
      agState.runningAgentId = snap?.running_agent_id || null;
      if (selectFirstIfNone && !agState.activeAgentId && !agState.draftThread && agState.agents.length > 0) {
        agState.activeAgentId = agState.agents[0].id;
      } else if (
        agState.activeAgentId &&
        !agState.agents.some((a) => a.id === agState.activeAgentId)
      ) {
        agState.activeAgentId = agState.agents[0]?.id || null;
      }
      renderView();
    } catch (err) {
      presentParsedError(err, "AI 에이전트 목록 불러오기 실패");
    }
  }

  async function handleSendChat(overrideText = null) {
    if (isBusy()) return;
    const msg = String(overrideText ?? els.chatInput?.value ?? "").trim();
    if (!msg) return;

    let agent = getActiveAgent();
    const attached = [...agState.attachedImages];
    agState.chatBusy = true;
    if (overrideText === null && els.chatInput) els.chatInput.value = "";
    agState.attachedImages = [];
    renderAttachments();

    try {
      agent = await ensurePersistedAgent(agent);
      // Optimistic user bubble
      const optimMsg = {
        id: `optim_${Date.now()}`,
        role: "user",
        text: msg,
        attached_images: attached.map((p) => p.split(/[\\/]/).pop() || "사진"),
        tool_results: [],
        suggested_followups: [],
        created_at: Date.now(),
      };
      agent = { ...agent, messages: [...(agent.messages || []), optimMsg] };
      const idx0 = agState.agents.findIndex((a) => a.id === agent.id);
      if (idx0 >= 0) agState.agents[idx0] = agent;
      renderView();

      const [updated] = await invoke("chat_with_content_agent", {
        agentId: agent.id,
        message: msg,
        attachedImagePaths: attached,
      });
      const idx = agState.agents.findIndex((a) => a.id === updated.id);
      if (idx >= 0) agState.agents[idx] = updated;
      else agState.agents.unshift(updated);
      agState.activeAgentId = updated.id;
    } catch (err) {
      presentParsedError(err, "에이전트 대화 처리 실패");
      await loadAgentStore();
    } finally {
      agState.chatBusy = false;
      agState.progress = null;
      renderView();
    }
  }

  async function handleRunNow(agentId) {
    if (!agentId || isBusy()) return;
    agState.runningAgentId = agentId;
    renderView();
    try {
      const run = await invoke("run_content_agent_now", { agentId });
      await loadAgentStore();
      showToast(run?.summary ? `1사이클 완료: ${run.summary}` : "에이전트 1사이클을 완료했습니다.");
    } catch (err) {
      presentParsedError(err, "에이전트 실행 실패");
      await loadAgentStore();
    }
  }

  async function handleAuditNow(agentId) {
    if (!agentId || isBusy()) return;
    if (els.auditNowBtn) els.auditNowBtn.disabled = true;
    try {
      const sum = await invoke("run_content_agent_audit_now", { agentId, forceAll: true });
      await loadAgentStore();
      showToast(
        sum?.audited_count > 0
          ? `성과 점검 완료: ${sum.audited_count}건 진단 · 개선 지침 ${sum.applied_directives_count}건 반영`
          : "점검 가능한 추적 게시물이 없습니다."
      );
    } catch (err) {
      presentParsedError(err, "성과 점검 실패");
    } finally {
      if (els.auditNowBtn) els.auditNowBtn.disabled = false;
    }
  }

  async function handleApprovePublish(agentId, inboxId, mode, btn) {
    if (btn) btn.disabled = true;
    try {
      await invoke("approve_agent_inbox_publish", { agentId, inboxId, mode });
      await loadAgentStore();
      showToast(
        mode === "draft"
          ? "임시저장 업로드를 완료했습니다."
          : "발행 승인을 완료했습니다."
      );
    } catch (err) {
      presentParsedError(err, "발행 승인 처리 실패");
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  async function handleInboxResponse(agentId, inboxId, action, conversionStatus, note, views, btn) {
    if (btn) btn.disabled = true;
    try {
      await invoke("respond_agent_inbox_item", {
        agentId,
        inboxId,
        action,
        conversionStatus: conversionStatus || null,
        note: note || null,
        views: typeof views === "number" ? views : null,
      });
      await loadAgentStore();
      showToast(
        action === "dismiss" ? "인박스 항목을 닫았습니다." : "피드백을 반영해 지침을 업데이트했습니다."
      );
    } catch (err) {
      presentParsedError(err, "인박스 응답 처리 실패");
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  async function handleRegisterTrackedUrl(agentId, rawUrl, channel, sourceId, title, inboxId, btn) {
    const url = String(rawUrl || "").trim();
    if (!url) {
      showToast("등록할 게시물 URL을 입력해 주세요.");
      return;
    }
    if (btn) btn.disabled = true;
    try {
      const saved = await ensurePersistedAgent(getActiveAgent());
      await invoke("register_agent_tracked_url", {
        agentId: agentId || saved.id,
        url,
        channel: channel || null,
        platform: null,
        sourceId: sourceId || null,
        title: title || null,
        inboxId: inboxId || null,
      });
      if (els.trackUrlInput) els.trackUrlInput.value = "";
      if (els.trackTitleInput) els.trackTitleInput.value = "";
      await loadAgentStore();
      showToast("URL을 성과 추적 목록에 등록했습니다.");
    } catch (err) {
      presentParsedError(err, "URL 추적 등록 실패");
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  async function handleSaveSettings() {
    let agent = getActiveAgent();
    const enableBlog = Boolean(els.cfgEnableBlog?.checked);
    const enableCardnews = Boolean(els.cfgEnableCardnews?.checked);
    const enableShorts = Boolean(els.cfgEnableShorts?.checked);
    if (!enableBlog && !enableCardnews && !enableShorts) {
      showToast("블로그·카드뉴스·쇼츠 중 최소 1개 채널을 켜 두세요.");
      return;
    }
    const normalizeTargetsForSave = (list, allowed) => {
      const out = [];
      const seen = new Set();
      for (const t of Array.isArray(list) ? list : []) {
        const plat = String(t?.platform || "").trim().toLowerCase();
        if (!allowed.includes(plat)) continue;
        const prof = String(t?.profile_id || "").trim() || null;
        const url = String(t?.target_url || "").trim() || null;
        const vis = String(t?.visibility || "").trim() || null;
        const key = `${plat}::${prof || ""}::${(url || "").toLowerCase()}`;
        if (seen.has(key)) continue;
        seen.add(key);
        out.push({ platform: plat, profile_id: prof, target_url: url, visibility: vis });
      }
      return out;
    };
    const cnTargets = normalizeTargetsForSave(agState.draftCnTargets, ["instagram", "facebook", "threads"]);
    const shortsTargets = normalizeTargetsForSave(agState.draftShortsTargets, [
      "youtube",
      "tiktok",
      "instagram",
      "threads",
      "naver_tv",
    ]);
    const snsPlatforms = Array.from(new Set(cnTargets.map((t) => t.platform)));
    const firstFbUrl = cnTargets.find((t) => t.platform === "facebook" && t.target_url)?.target_url || null;
    const weekdays = [];
    els.cfgWeekdaysWrap?.querySelectorAll('input[type="checkbox"]:checked').forEach((cb) => {
      const n = parseInt(cb.value, 10);
      if (n >= 1 && n <= 7) weekdays.push(n);
    });
    const checkpoints = String(els.cfgCheckpoints?.value || "3, 7")
      .split(/[,;\s]+/)
      .map((s) => parseInt(s, 10))
      .filter((n) => n >= 1 && n <= 90);

    const updated = {
      ...agent,
      name: els.cfgName?.value.trim() || agent.name,
      config: {
        ...agent.config,
        autonomy_mode: els.cfgAutonomy?.value || "approval",
        enable_blog: enableBlog,
        enable_cardnews: enableCardnews,
        enable_shorts: enableShorts,
        shorts_model: els.cfgShortsModel?.value || "bytedance/seedance-2-fast",
        shorts_resolution: els.cfgShortsResolution?.value || "720p",
        shorts_duration_sec: Math.min(60, Math.max(2, parseInt(els.cfgShortsDuration?.value ?? "8", 10) || 8)),
        cardnews_publish_platforms: snsPlatforms,
        facebook_page_url: firstFbUrl,
        cardnews_publish_targets: cnTargets,
        shorts_publish_targets: shortsTargets,
        text_model: els.cfgTextModel?.value.trim() || null,
        blog_platform: els.cfgBlogPlatform?.value === "tistory" ? "tistory" : "naver",
        blog_profile_id: els.cfgBlogProfile?.value || null,
        blog_visibility: els.cfgBlogVisibility?.value || "public",
        blog_url: els.cfgBlogUrl?.value.trim() || null,
        blog_category: els.cfgBlogCategory?.value.trim() || null,
        blog_image_dynamic: (els.cfgBlogImgCount?.value ?? "auto") === "auto",
        blog_image_count:
          (els.cfgBlogImgCount?.value ?? "auto") === "auto"
            ? 6
            : Math.min(12, Math.max(0, parseInt(els.cfgBlogImgCount?.value ?? "6", 10) || 0)),
        image_provider: els.cfgImgProvider?.value || "deapi",
        image_ref_mode: els.cfgImgRefMode?.value || "auto",
        cardnews_mode_id: els.cfgCnMode?.value || "auto",
        cardnews_spec_id: els.cfgCnSpec?.value || "ig_4_5",
        cardnews_slide_count: Math.min(10, Math.max(3, parseInt(els.cfgCnSlides?.value ?? "6", 10) || 6)),
        cardnews_generate_images: Boolean(els.cfgCnGenImgs?.checked),
        cardnews_run_consistency_qc: Boolean(els.cfgCnQc?.checked),
        min_interval_hours: Math.max(6, parseInt(els.cfgMinHours?.value ?? "24", 10) || 24),
        max_interval_hours: Math.max(6, parseInt(els.cfgMaxHours?.value ?? "168", 10) || 168),
        preferred_time: els.cfgPrefTime?.value || "10:00",
        trend_refresh_days: Math.min(30, Math.max(1, parseInt(els.cfgTrendDays?.value ?? "7", 10) || 7)),
        active_weekdays: weekdays.length > 0 ? weekdays : [1, 2, 3, 4, 5],
        audit_checkpoints_days: checkpoints.length > 0 ? checkpoints : [3, 7],
        goal: els.cfgGoal?.value.trim() || "",
        brand_voice: els.cfgVoice?.value.trim() || "",
      },
      updated_at: Date.now(),
    };

    if (els.cfgSaveBtn) els.cfgSaveBtn.disabled = true;
    try {
      const saved = await invoke("upsert_content_agent", { agentItem: updated });
      agState.draftThread = null;
      agState.activeAgentId = saved.id;
      await loadAgentStore();
      showToast("운영 설정을 저장했습니다.");
    } catch (err) {
      presentParsedError(err, "운영 설정 저장 실패");
    } finally {
      if (els.cfgSaveBtn) els.cfgSaveBtn.disabled = false;
    }
  }

  // Event wiring
  els.newBtn?.addEventListener("click", () => {
    agState.activeAgentId = null;
    agState.draftThread = pure.resolveDefaultAgentDraft(null, {
      nowMs: Date.now(),
    });
    agState.attachedImages = [];
    agState.confirmDeleteId = null;
    renderView();
    els.chatInput?.focus();
  });

  els.topBizSelect?.addEventListener("change", async () => {
    const bizId = els.topBizSelect.value || "";
    const biz = findBusiness(bizId);
    const agent = getActiveAgent();
    const nextName =
      biz && (agent.name === "새 콘텐츠 에이전트" || agent.name === "콘텐츠 총괄 에이전트")
        ? `${biz.name} 총괄 에이전트`
        : agent.name;
    const updated = {
      ...agent,
      business_id: bizId,
      name: nextName,
      updated_at: Date.now(),
    };
    if (isPersistedAgent(agent)) {
      try {
        await invoke("upsert_content_agent", { agentItem: updated });
        await loadAgentStore();
      } catch (err) {
        presentParsedError(err, "업체 연결 변경 실패");
      }
    } else {
      agState.draftThread = updated;
      renderView();
    }
  });

  els.topAutonomy?.addEventListener("change", async () => {
    const agent = getActiveAgent();
    const mode = els.topAutonomy.value || "approval";
    const updated = {
      ...agent,
      config: { ...agent.config, autonomy_mode: mode },
      updated_at: Date.now(),
    };
    if (isPersistedAgent(agent)) {
      try {
        await invoke("upsert_content_agent", { agentItem: updated });
        await loadAgentStore();
      } catch (err) {
        presentParsedError(err, "자율성 모드 변경 실패");
      }
    } else {
      agState.draftThread = updated;
      renderView();
    }
  });

  els.hdrEnabled?.addEventListener("change", async () => {
    const agent = getActiveAgent();
    const en = Boolean(els.hdrEnabled.checked);
    if (isPersistedAgent(agent)) {
      try {
        await invoke("toggle_content_agent", { id: agent.id, enabled: en });
        await loadAgentStore();
      } catch (err) {
        presentParsedError(err, "자동 스케줄 상태 변경 실패");
      }
    } else {
      agent.enabled = en;
    }
  });

  els.runNowBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    if (isPersistedAgent(active)) void handleRunNow(active.id);
  });

  els.auditNowBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    if (isPersistedAgent(active)) void handleAuditNow(active.id);
  });

  els.drawerAuditBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    if (isPersistedAgent(active)) void handleAuditNow(active.id);
  });

  els.inboxStripToggle?.addEventListener("click", () => {
    agState.inboxCollapsed = !agState.inboxCollapsed;
    renderInboxStrip(getActiveAgent());
  });

  els.drawerToggleBtn?.addEventListener("click", () => {
    agState.drawerOpen = !agState.drawerOpen;
    renderDrawer(getActiveAgent());
  });
  els.drawerCloseBtn?.addEventListener("click", () => {
    agState.drawerOpen = false;
    renderDrawer(getActiveAgent());
  });
  for (const btn of els.subtabBtns) {
    btn.addEventListener("click", () => {
      agState.drawerTab = btn.dataset.agentSubtab || "settings";
      renderDrawer(getActiveAgent());
    });
  }

  for (const card of els.starterCards) {
    card.addEventListener("click", () => {
      const prompt = card.dataset.prompt || "";
      if (!prompt) return;
      if (card.dataset.fillOnly === "true") {
        if (els.chatInput) {
          els.chatInput.value = `${prompt}\n업체명: \n업종: \n특징/메뉴/타깃: `;
          els.chatInput.focus();
        }
        return;
      }
      void handleSendChat(prompt);
    });
  }

  els.attachImgBtn?.addEventListener("click", async () => {
    try {
      const picked = await invoke("pick_images");
      if (Array.isArray(picked) && picked.length > 0) {
        agState.attachedImages = [...agState.attachedImages, ...picked];
        renderAttachments();
      }
    } catch (err) {
      presentParsedError(err, "사진 선택 실패");
    }
  });

  els.chatSendBtn?.addEventListener("click", () => void handleSendChat());
  els.chatInput?.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void handleSendChat();
    }
  });

  els.trackAddBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    void handleRegisterTrackedUrl(
      active.id,
      els.trackUrlInput?.value,
      null,
      null,
      els.trackTitleInput?.value,
      null,
      els.trackAddBtn
    );
  });

  els.openBlogDirBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    bridge.openQualityDirectives?.(active.business_id || "", "blog");
  });
  els.openSnsDirBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    bridge.openQualityDirectives?.(active.business_id || "", "sns");
  });

  els.cfgBlogPlatform?.addEventListener("change", () => {
    const active = getActiveAgent();
    syncBlogUrlLabel(els.cfgBlogPlatform.value);
    populateProfileSelect(els.cfgBlogProfile, active.business_id, els.cfgBlogPlatform.value);
  });
  els.cfgManageProfilesBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    openBrowserProfileManager?.(active.business_id || null);
  });
  els.cfgCnAddTargetBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    const opts = ["instagram", "facebook", "threads"];
    const nextPlat = opts.find((p) => !agState.draftCnTargets.some((t) => t.platform === p)) || "instagram";
    agState.draftCnTargets.push({ platform: nextPlat, profile_id: "", target_url: "", visibility: "" });
    renderAgentTargetsList(
      els.cfgCnTargetsList,
      agState.draftCnTargets,
      active.business_id,
      [
        { value: "instagram", label: "인스타그램" },
        { value: "facebook", label: "페이스북" },
        { value: "threads", label: "쓰레드" },
      ],
      { showFbUrl: true }
    );
  });
  function syncAgentShortsResolutionOptions(preferredRes = null) {
    const sel = els.cfgShortsResolution;
    if (!sel) return;
    const modelId = els.cfgShortsModel?.value || "bytedance/seedance-2-fast";
    const liveModels = window.ShortsStudio?.getModels?.() || [];
    const modelObj = liveModels.find((m) => m.id === modelId) || modelId;
    const opts = window.ShortsPure?.getModelResolutionOptions?.(modelObj) || ["480p", "720p", "1080p", "4k"];
    const defaultRes = (typeof modelObj === "object" && modelObj?.default_resolution) || (opts.includes("720p") ? "720p" : opts[0]);
    const prev = preferredRes !== null ? String(preferredRes) : sel.value;
    const isFixed = opts.length <= 1;
    sel.innerHTML = "";
    for (const r of opts) {
      const opt = document.createElement("option");
      opt.value = r;
      opt.textContent = window.ShortsPure?.formatResolutionLabel?.(r, { isDefault: r === defaultRes, isFixed }) || r;
      sel.appendChild(opt);
    }
    const next = window.ShortsPure?.pickNearestResolution?.(opts, prev, defaultRes) ?? (opts.includes(prev) ? prev : defaultRes);
    sel.value = next;
    sel.disabled = isFixed;
  }

  function syncAgentShortsDurationOptions(preferredDur = null) {
    const sel = els.cfgShortsDuration;
    if (!sel) return;
    const modelId = els.cfgShortsModel?.value || "bytedance/seedance-2-fast";
    const resolution = els.cfgShortsResolution?.value || null;
    const liveModels = window.ShortsStudio?.getModels?.() || [];
    const modelObj = liveModels.find((m) => m.id === modelId) || modelId;
    const opts = window.ShortsPure?.getModelDurationOptions?.(modelObj, resolution) || [5, 6, 8, 10, 12, 15, 20, 30];
    const defaultDur = (typeof modelObj === "object" && modelObj?.default_duration) || (opts.includes(8) ? 8 : opts[0]);
    const prev = preferredDur !== null ? Number(preferredDur) : Number(sel.value);
    sel.innerHTML = "";
    for (const d of opts) {
      const opt = document.createElement("option");
      opt.value = String(d);
      opt.textContent = d === defaultDur ? `${d}초 (기본)` : `${d}초`;
      sel.appendChild(opt);
    }
    const next = window.ShortsPure?.pickNearestDuration?.(opts, prev, defaultDur) ?? (opts.includes(prev) ? prev : defaultDur);
    sel.value = String(next);
  }

  els.cfgShortsModel?.addEventListener("change", () => {
    syncAgentShortsResolutionOptions();
    syncAgentShortsDurationOptions();
  });
  els.cfgShortsResolution?.addEventListener("change", () => syncAgentShortsDurationOptions());
  els.cfgShortsAddTargetBtn?.addEventListener("click", () => {
    const active = getActiveAgent();
    const opts = ["youtube", "tiktok", "instagram", "threads", "naver_tv"];
    const nextPlat = opts.find((p) => !agState.draftShortsTargets.some((t) => t.platform === p)) || "youtube";
    agState.draftShortsTargets.push({
      platform: nextPlat,
      profile_id: "",
      target_url: "",
      visibility: nextPlat === "youtube" ? "public" : "",
    });
    renderAgentTargetsList(
      els.cfgShortsTargetsList,
      agState.draftShortsTargets,
      active.business_id,
      [
        { value: "youtube", label: "유튜브 쇼츠" },
        { value: "tiktok", label: "틱톡" },
        { value: "instagram", label: "인스타그램 릴스" },
        { value: "threads", label: "쓰레드" },
        { value: "naver_tv", label: "네이버TV" },
      ],
      { showYtVis: true }
    );
  });
  els.cfgSaveBtn?.addEventListener("click", () => void handleSaveSettings());
  els.deleteBtn?.addEventListener("click", async () => {
    const active = getActiveAgent();
    if (!isPersistedAgent(active)) return;
    if (agState.confirmDeleteId !== active.id) {
      agState.confirmDeleteId = active.id;
      renderDrawer(active);
      return;
    }
    try {
      await invoke("delete_content_agent", { id: active.id });
      agState.confirmDeleteId = null;
      agState.activeAgentId = null;
      agState.drawerOpen = false;
      await loadAgentStore({ selectFirstIfNone: true });
      showToast("에이전트를 삭제했습니다.");
    } catch (err) {
      presentParsedError(err, "에이전트 삭제 실패");
    }
  });

  listen("agent-store-updated", () => {
    if (agState.initialized) void loadAgentStore();
  });

  listen("agent-progress", (event) => {
    const p = event.payload || {};
    agState.progress = p.running ? p : null;
    agState.runningAgentId = p.running ? p.agent_id || null : null;
    if (agState.initialized) {
      renderSidebar();
      renderThinkingBubble(getActiveAgent());
    }
  });

  window.AgentStudio = {
    async onActivate() {
      agState.initialized = true;
      await loadAgentStore({ selectFirstIfNone: true });
    },
    onSharedStateChanged() {
      if (!agState.initialized) return;
      renderView();
    },
    openAgent(agentId) {
      agState.draftThread = null;
      agState.activeAgentId = agentId;
      setStageTab?.("agent");
      renderView();
    },
  };
})();
