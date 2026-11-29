const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const PLATFORMS = [
  { id: "naver", label: "네이버 블로그", multiBlog: false, badge: "N" },
  { id: "tistory", label: "티스토리", multiBlog: true, badge: "T" },
];

const STORAGE_KEYS = {
  theme: "blogposter.theme",
  sidebarCollapsed: "blogposter.sidebarCollapsed",
  platformTab: "blogposter.platformTab",
  manualTistoryBlogs: "blogposter.manualTistoryBlogs",
  legacyTistoryUrl: "blogposter.tistoryBlogUrl",
  targetPrefs: "blogposter.targetPrefs",
  autoImageEnabled: "blogposter.autoImageEnabled",
  autoImageCount: "blogposter.autoImageCount",
};

const SVG_NS = "http://www.w3.org/2000/svg";

function createSvgIcon(kind) {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "2.2");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");

  if (kind === "loading") {
    svg.classList.add("spin");
    const path = document.createElementNS(SVG_NS, "path");
    path.setAttribute("d", "M21 12a9 9 0 1 1-6.219-8.56");
    svg.appendChild(path);
  } else if (kind === "ok") {
    const poly = document.createElementNS(SVG_NS, "polyline");
    poly.setAttribute("points", "20 6 9 17 4 12");
    svg.appendChild(poly);
  } else if (kind === "warn") {
    const l1 = document.createElementNS(SVG_NS, "line");
    l1.setAttribute("x1", "12");
    l1.setAttribute("y1", "8");
    l1.setAttribute("x2", "12");
    l1.setAttribute("y2", "13");
    const l2 = document.createElementNS(SVG_NS, "line");
    l2.setAttribute("x1", "12");
    l2.setAttribute("y1", "17");
    l2.setAttribute("x2", "12.01");
    l2.setAttribute("y2", "17");
    svg.append(l1, l2);
  } else if (kind === "err") {
    const l1 = document.createElementNS(SVG_NS, "line");
    l1.setAttribute("x1", "18");
    l1.setAttribute("y1", "6");
    l1.setAttribute("x2", "6");
    l1.setAttribute("y2", "18");
    const l2 = document.createElementNS(SVG_NS, "line");
    l2.setAttribute("x1", "6");
    l2.setAttribute("y1", "6");
    l2.setAttribute("x2", "18");
    l2.setAttribute("y2", "18");
    svg.append(l1, l2);
  } else if (kind === "trash") {
    const p1 = document.createElementNS(SVG_NS, "polyline");
    p1.setAttribute("points", "3 6 5 6 21 6");
    const p2 = document.createElementNS(SVG_NS, "path");
    p2.setAttribute("d", "M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6");
    const p3 = document.createElementNS(SVG_NS, "path");
    p3.setAttribute("d", "M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2");
    svg.append(p1, p2, p3);
  }
  return svg;
}

function loadJsonStorage(key, fallback) {
  try {
    const raw = localStorage.getItem(key);
    return raw ? JSON.parse(raw) : fallback;
  } catch {
    return fallback;
  }
}

function normalizeTistoryInput(raw) {
  const trimmed = String(raw || "").trim();
  if (!trimmed) return null;
  let candidate = trimmed;
  if (!trimmed.includes("://")) {
    if (trimmed.includes(".")) {
      candidate = `https://${trimmed.replace(/^\/+/, "")}`;
    } else {
      const sub = trimmed.replace(/^\/+|\/+$/g, "");
      if (!sub || /\s/.test(sub)) return null;
      candidate = `https://${sub}.tistory.com`;
    }
  }
  try {
    const u = new URL(candidate);
    if (!["http:", "https:"].includes(u.protocol) || !u.hostname) return null;
    const url = u.origin;
    const host = u.hostname.toLowerCase();
    const name = host.endsWith(".tistory.com") ? host.slice(0, -".tistory.com".length) : host;
    return { name, url };
  } catch {
    return null;
  }
}

function loadInitialManualTistoryBlogs() {
  const saved = loadJsonStorage(STORAGE_KEYS.manualTistoryBlogs, null);
  if (Array.isArray(saved)) {
    return saved.filter((b) => b && typeof b.url === "string" && b.url.trim());
  }
  const legacy = localStorage.getItem(STORAGE_KEYS.legacyTistoryUrl);
  const parsed = normalizeTistoryInput(legacy);
  return parsed ? [parsed] : [];
}

const state = {
  env: null,
  aiAuthOk: false,
  theme: localStorage.getItem(STORAGE_KEYS.theme) === "dark" ? "dark" : "light",
  sidebarCollapsed: localStorage.getItem(STORAGE_KEYS.sidebarCollapsed) === "true",
  platformTab: localStorage.getItem(STORAGE_KEYS.platformTab) || "all",
  editorExpanded: false,
  logVisible: false,
  auth: {
    naver: { status: "neutral", account: null, blogs: [] },
    tistory: { status: "neutral", account: null, blogs: [] },
  },
  manualTistoryBlogs: loadInitialManualTistoryBlogs(),
  targetPrefs: loadJsonStorage(STORAGE_KEYS.targetPrefs, {}),
  perBlogGenerate: false,
  sharedDraft: { title: "", html: "", tags: "", topic: "" },
  draftsByTarget: {},
  activeDraftKey: "",
  activePostId: null,
  postIdsByTarget: {},
  posts: [],
  postSearchQuery: "",
  confirmDeleteId: null,
  confirmDeleteTimer: null,
  editorDirty: false,
  autoSaveTimer: null,
  activePublishPrefix: "",
  progressRange: { base: 0, span: 0 },
  images: [],
  imagesByTarget: {},
  imageMeta: {},
  autoImageEnabled: localStorage.getItem(STORAGE_KEYS.autoImageEnabled) === "true",
  autoImageCount: Math.min(5, Math.max(1, parseInt(localStorage.getItem(STORAGE_KEYS.autoImageCount) || "2", 10) || 2)),
  busyImageFetch: false,
  presets: [],
  selectedPresetId: "",
  busyLoginCheck: false,
  busyExecution: false,
  cancelRequested: false,
  activeStep: 0,
  maxUnlockedStep: 0,
  stepValidationSeq: 0,
  progressPct: 0,
  onboardingProgressPct: 0,
};

const els = {
  // Onboarding
  onboardingView: document.getElementById("onboarding-view"),
  onboardingSubtitle: document.getElementById("onboarding-subtitle"),
  onboardingOsBadge: document.getElementById("onboarding-os-badge"),
  onboardingProgressText: document.getElementById("onboarding-progress-text"),
  onboardingProgressFill: document.getElementById("onboarding-progress-fill"),
  checkStepChrome: document.getElementById("check-step-chrome"),
  checkStepCli: document.getElementById("check-step-cli"),
  checkStepAuth: document.getElementById("check-step-auth"),
  envArrowAb: document.getElementById("env-arrow-ab"),
  envArrowBc: document.getElementById("env-arrow-bc"),
  onboardingGuideDrawer: document.getElementById("onboarding-guide-drawer"),
  onboardingRecheckBtn: document.getElementById("onboarding-recheck-btn"),
  onboardingEnterBtn: document.getElementById("onboarding-enter-btn"),
  onboardingSkipBtn: document.getElementById("onboarding-skip-btn"),

  // Workspace chrome
  workspaceView: document.getElementById("workspace-view"),
  workspaceBody: document.getElementById("workspace-body"),
  sidebarToggleBtn: document.getElementById("sidebar-toggle-btn"),
  envStatusBtn: document.getElementById("env-status-btn"),
  themeToggleBtn: document.getElementById("theme-toggle-btn"),
  themeIconSun: document.getElementById("theme-icon-sun"),
  themeIconMoon: document.getElementById("theme-icon-moon"),
  topbarModelLabel: document.getElementById("topbar-model-label"),

  // Funnel
  funnelStack: document.getElementById("funnel-stack"),
  funnelSteps: [
    document.getElementById("funnel-step-topic"),
    document.getElementById("funnel-step-targets"),
    document.getElementById("funnel-step-options"),
    document.getElementById("funnel-step-execute"),
  ],
  summaryTopicValue: document.getElementById("summary-topic-value"),
  summaryTargetsValue: document.getElementById("summary-targets-value"),
  summaryOptionsValue: document.getElementById("summary-options-value"),
  errorStepTopic: document.getElementById("error-step-topic"),
  errorStepTargets: document.getElementById("error-step-targets"),
  errorStepOptions: document.getElementById("error-step-options"),
  nextStepTopicBtn: document.getElementById("next-step-topic-btn"),
  nextStepTargetsBtn: document.getElementById("next-step-targets-btn"),
  nextStepOptionsBtn: document.getElementById("next-step-options-btn"),
  skipToManualBtn: document.getElementById("skip-to-manual-btn"),
  composerDock: document.getElementById("composer-dock"),

  // Sidebar
  postsSidebar: document.getElementById("posts-sidebar"),
  postsCount: document.getElementById("posts-count"),
  newPostBtn: document.getElementById("new-post-btn"),
  postSearchInput: document.getElementById("post-search-input"),
  postsList: document.getElementById("posts-list"),

  // Alerts
  alertBanner: document.getElementById("alert-banner"),
  alertTitle: document.getElementById("alert-title"),
  alertBody: document.getElementById("alert-body"),
  alertActions: document.getElementById("alert-actions"),
  alertDetails: document.getElementById("alert-details"),
  alertDetailText: document.getElementById("alert-detail-text"),
  alertCloseBtn: document.getElementById("alert-close-btn"),

  // Platform & targets
  platformTabs: document.getElementById("platform-tabs"),
  checkAllLoginBtn: document.getElementById("check-all-login-btn"),
  platformAccountsList: document.getElementById("platform-accounts-list"),
  profileDirText: document.getElementById("profile-dir-text"),

  // Options & execution
  publishPlatformBadge: document.getElementById("publish-platform-badge"),
  topicInput: document.getElementById("topic-input"),
  modelInput: document.getElementById("model-input"),
  publishExtra: document.getElementById("publish-extra"),
  tistoryVisHint: document.getElementById("tistory-vis-hint"),
  presetSelect: document.getElementById("preset-select"),
  savePresetBtn: document.getElementById("save-preset-btn"),
  deletePresetBtn: document.getElementById("delete-preset-btn"),
  presetSaveRow: document.getElementById("preset-save-row"),
  presetNameInput: document.getElementById("preset-name-input"),
  confirmSavePresetBtn: document.getElementById("confirm-save-preset-btn"),
  cancelSavePresetBtn: document.getElementById("cancel-save-preset-btn"),
  instructionsInput: document.getElementById("instructions-input"),
  autoImageToggle: document.getElementById("auto-image-toggle"),
  autoImageCount: document.getElementById("auto-image-count"),
  autoFetchImagesBtn: document.getElementById("auto-fetch-images-btn"),
  pickImagesBtn: document.getElementById("pick-images-btn"),
  imageList: document.getElementById("image-list"),
  startBtn: document.getElementById("start-btn"),
  startBtnLabel: document.getElementById("start-btn-label"),
  generateOnlyBtn: document.getElementById("generate-only-btn"),
  cancelBtn: document.getElementById("cancel-btn"),
  cancelBtnLabel: document.getElementById("cancel-btn-label"),
  publishStatus: document.getElementById("publish-status"),

  // Always-visible progress
  progressPanel: document.getElementById("progress-panel"),
  progressStage: document.getElementById("progress-stage"),
  progressPct: document.getElementById("progress-pct"),
  progressFill: document.getElementById("progress-fill"),
  toggleLogBtn: document.getElementById("toggle-log-btn"),
  resultBanner: document.getElementById("result-banner"),
  resultList: document.getElementById("result-list"),
  progressLog: document.getElementById("progress-log"),

  // Collapsible WYSIWYG Editor
  editorCard: document.getElementById("editor-card"),
  editorSummaryTitle: document.getElementById("editor-summary-title"),
  editorSummaryMeta: document.getElementById("editor-summary-meta"),
  editorSummaryUploads: document.getElementById("editor-summary-uploads"),
  savePostBtn: document.getElementById("save-post-btn"),
  toggleEditorBtn: document.getElementById("toggle-editor-btn"),
  toggleEditorLabel: document.getElementById("toggle-editor-label"),
  editorCollapsible: document.getElementById("editor-collapsible"),
  draftTabsBar: document.getElementById("draft-tabs-bar"),
  draftTabs: document.getElementById("draft-tabs"),
  regenActiveDraftBtn: document.getElementById("regen-active-draft-btn"),
  postTitle: document.getElementById("post-title"),
  editorToolbar: document.getElementById("editor-toolbar"),
  postEditor: document.getElementById("post-editor"),
  postTags: document.getElementById("post-tags"),

  // Start choice modal
  startChoiceModal: document.getElementById("start-choice-modal"),
  startChoiceDesc: document.getElementById("start-choice-desc"),
  startChoiceCloseBtn: document.getElementById("start-choice-close-btn"),
  choiceNewPostBtn: document.getElementById("choice-new-post-btn"),
  choicePublishExistingBtn: document.getElementById("choice-publish-existing-btn"),
  choiceEditExistingBtn: document.getElementById("choice-edit-existing-btn"),
  genScopeModal: document.getElementById("gen-scope-modal"),
  genScopeDesc: document.getElementById("gen-scope-desc"),
  genScopeCloseBtn: document.getElementById("gen-scope-close-btn"),
  scopePerBlogBtn: document.getElementById("scope-per-blog-btn"),
  scopeSharedBtn: document.getElementById("scope-shared-btn"),
  badgeTooltip: document.getElementById("badge-tooltip"),
};

// ---------- Theme, Sidebar & View Switching ----------

function applyTheme(theme) {
  state.theme = theme === "dark" ? "dark" : "light";
  document.documentElement.dataset.theme = state.theme;
  localStorage.setItem(STORAGE_KEYS.theme, state.theme);
  const isDark = state.theme === "dark";
  els.themeIconSun.classList.toggle("hidden", !isDark);
  els.themeIconMoon.classList.toggle("hidden", isDark);
}

function getMotion() {
  return window.TossMotion || {
    flipGroup: (_getEls, mutate) => mutate(),
    springAnimate: () => null,
    animateExit: (_el, onDone) => onDone && onDone(),
    springShake: () => {},
    springScaleX: (el, _from, to) => {
      if (el) el.style.transform = `scaleX(${to})`;
    },
    scrollAndFocus: (container, focusEl) => {
      focusEl?.focus({ preventScroll: true });
      container?.scrollIntoView({ behavior: "smooth", block: "center" });
    },
  };
}

function getFunnelFlipElements() {
  return [...els.funnelSteps, els.editorCard].filter(Boolean);
}

function applySidebarState({ animate = false } = {}) {
  const mutate = () => {
    els.workspaceBody.classList.toggle("sidebar-collapsed", state.sidebarCollapsed);
    els.sidebarToggleBtn.setAttribute("aria-expanded", String(!state.sidebarCollapsed));
    localStorage.setItem(STORAGE_KEYS.sidebarCollapsed, String(state.sidebarCollapsed));
  };
  if (animate) {
    getMotion().flipGroup(() => [els.postsSidebar, els.funnelStack, els.editorCard], mutate, {
      preset: "snappy",
      enterOffsetY: 0,
    });
  } else {
    mutate();
  }
}

function setEditorExpanded(expanded, { animate = true } = {}) {
  const next = Boolean(expanded);
  if (state.editorExpanded === next && els.editorCollapsible.classList.contains("hidden") === !next) {
    return;
  }
  const mutate = () => {
    state.editorExpanded = next;
    els.editorCollapsible.classList.toggle("hidden", !state.editorExpanded);
    els.toggleEditorBtn.setAttribute("aria-expanded", String(state.editorExpanded));
    els.toggleEditorLabel.textContent = state.editorExpanded ? "접기" : "더보기";
  };
  if (animate) {
    getMotion().flipGroup(() => [...getFunnelFlipElements(), els.editorCollapsible], mutate, {
      preset: "smooth",
      enterOffsetY: 12,
    });
  } else {
    mutate();
  }
}

function showWorkspaceView() {
  els.onboardingView.classList.add("hidden");
  els.workspaceView.classList.remove("hidden");
  getMotion().springAnimate(els.workspaceView, {
    fromTransform: "translate3d(0px, 14px, 0px) scale(0.99)",
    toTransform: "translate3d(0px, 0px, 0px) scale(1)",
    fromOpacity: 0,
    toOpacity: 1,
    preset: "smooth",
  });
  updateFunnelSummaries();
  renderFunnel({ animate: false, focus: true });
}

function showOnboardingView() {
  els.workspaceView.classList.add("hidden");
  els.onboardingView.classList.remove("hidden");
  getMotion().springAnimate(els.onboardingView, {
    fromTransform: "translate3d(0px, 12px, 0px)",
    toTransform: "translate3d(0px, 0px, 0px)",
    fromOpacity: 0,
    toOpacity: 1,
    preset: "smooth",
  });
}

// ---------- Progressive Disclosure Funnel State Machine ----------

function syncTopbarModelLabel() {
  if (!els.topbarModelLabel) return;
  const val = els.modelInput.value.trim();
  els.topbarModelLabel.textContent = val || "기본 모델";
}

function updateFunnelSummaries() {
  const topic = els.topicInput.value.trim();
  if (els.summaryTopicValue) {
    els.summaryTopicValue.textContent = topic || (els.postTitle.value.trim() ? `직접 작성 · ${els.postTitle.value.trim()}` : "미입력");
  }

  const checked = getCheckedTargets();
  if (els.summaryTargetsValue) {
    if (checked.length === 0) {
      els.summaryTargetsValue.textContent = "선택 필요";
    } else if (checked.length === 1) {
      els.summaryTargetsValue.textContent = `${checked[0].platformLabel} · ${checked[0].name}`;
    } else {
      els.summaryTargetsValue.textContent = `${checked[0].name} 외 ${checked.length - 1}곳`;
    }
  }

  const mode = document.querySelector('input[name="pub-mode"]:checked')?.value || "draft";
  const visMap = { public: "전체공개", buddy: "이웃공개", mutual_buddy: "서로이웃", private: "비공개" };
  const vis = document.querySelector('input[name="visibility"]:checked')?.value || "public";
  const modeLabel = mode === "publish" ? `바로 발행 (${visMap[vis] || "전체"})` : "임시저장";
  const imgCount = getActiveImages().length;
  const imgLabel = imgCount > 0
    ? `이미지 ${imgCount}장`
    : state.autoImageEnabled
      ? `자동 이미지 ${state.autoImageCount}장`
      : "이미지 없음";
  if (els.summaryOptionsValue) {
    els.summaryOptionsValue.textContent = `${modeLabel} · ${imgLabel}`;
  }
  syncTopbarModelLabel();
}

function setStepError(stepIdx, message = "") {
  const errEls = [els.errorStepTopic, els.errorStepTargets, els.errorStepOptions];
  const el = errEls[stepIdx];
  if (!el) return;
  if (message) {
    el.textContent = message;
    el.classList.remove("hidden");
  } else {
    el.textContent = "";
    el.classList.add("hidden");
  }
}

function getStepFocusTarget(stepIdx) {
  if (stepIdx === 0) return els.topicInput;
  if (stepIdx === 1) {
    return els.platformAccountsList.querySelector('input[type="checkbox"]') || els.nextStepTargetsBtn;
  }
  if (stepIdx === 2) {
    return document.querySelector('input[name="pub-mode"]:checked') || els.nextStepOptionsBtn;
  }
  return els.startBtn;
}

function renderFunnel({ animate = true, focus = true } = {}) {
  updateFunnelSummaries();
  const applyStates = () => {
    els.funnelSteps.forEach((stepEl, idx) => {
      if (!stepEl) return;
      if (idx === state.activeStep) {
        stepEl.dataset.state = "active";
      } else if (idx <= state.maxUnlockedStep && idx < state.activeStep) {
        stepEl.dataset.state = "collapsed";
      } else if (idx <= state.maxUnlockedStep) {
        stepEl.dataset.state = "collapsed";
      } else {
        stepEl.dataset.state = "unmounted";
      }
    });
  };

  if (animate) {
    getMotion().flipGroup(getFunnelFlipElements, applyStates, { preset: "smooth", enterOffsetY: 22 });
  } else {
    applyStates();
  }

  if (focus) {
    const activeEl = els.funnelSteps[state.activeStep];
    const focusEl = getStepFocusTarget(state.activeStep);
    getMotion().scrollAndFocus(activeEl, focusEl);
  }
}

function openFunnelStep(idx) {
  if (idx < 0 || idx >= els.funnelSteps.length) return;
  if (idx > state.maxUnlockedStep) return;
  setStepError(state.activeStep, "");
  state.activeStep = idx;
  renderFunnel({ animate: true, focus: true });
}

function getShakeTargetForStep(stepIdx) {
  if (stepIdx === 0) return els.composerDock || els.topicInput;
  if (stepIdx === 1) return els.platformAccountsList;
  if (stepIdx === 2) return els.modelInput;
  return els.funnelSteps[stepIdx];
}

async function advanceFunnelStep(fromIdx) {
  const prevActive = state.activeStep;
  const prevUnlocked = state.maxUnlockedStep;
  const nextIdx = Math.min(3, fromIdx + 1);
  setStepError(fromIdx, "");

  // Optimistic UI: immediately collapse current step and spring-reveal next step.
  state.activeStep = nextIdx;
  state.maxUnlockedStep = Math.max(state.maxUnlockedStep, nextIdx);
  renderFunnel({ animate: true, focus: true });

  const seq = ++state.stepValidationSeq;
  const checked = getCheckedTargets();
  const stepName = fromIdx === 0 ? "topic" : fromIdx === 1 ? "targets" : "options";
  const req = {
    step: stepName,
    topic: els.topicInput.value,
    target_count: checked.length,
    blog_urls: checked.map((t) => t.blogUrl || "").filter(Boolean),
    model: els.modelInput.value || null,
    manual_blog_input: null,
  };

  try {
    const res = await invoke("validate_funnel_step", { req });
    if (seq !== state.stepValidationSeq) return;
    if (!res?.valid) {
      // Roll back Optimistic UI state & trigger damped spring shake.
      state.activeStep = prevActive;
      state.maxUnlockedStep = prevUnlocked;
      renderFunnel({ animate: true, focus: true });
      setStepError(fromIdx, res?.message || "입력값을 다시 확인해 주세요.");
      getMotion().springShake(getShakeTargetForStep(fromIdx));
      return;
    }
    if (fromIdx === 0 && res.normalized && els.topicInput.value !== res.normalized) {
      els.topicInput.value = res.normalized;
      updateFunnelSummaries();
    }
    if (fromIdx === 2 && res.normalized && els.modelInput.value !== res.normalized) {
      els.modelInput.value = res.normalized;
      updateFunnelSummaries();
    }
  } catch (err) {
    if (seq !== state.stepValidationSeq) return;
    state.activeStep = prevActive;
    state.maxUnlockedStep = prevUnlocked;
    renderFunnel({ animate: true, focus: true });
    setStepError(fromIdx, String(err));
    getMotion().springShake(getShakeTargetForStep(fromIdx));
  }
}

// ---------- Logging, Progress & Alerts ----------

function appendLog(msg) {
  const time = new Date().toLocaleTimeString("ko-KR", { hour12: false });
  if (els.progressLog.textContent === "진행 상태가 여기에 표시됩니다.") {
    els.progressLog.textContent = "";
  }
  els.progressLog.textContent += `[${time}] ${msg}\n`;
  els.progressLog.scrollTop = els.progressLog.scrollHeight;
}

function setProgress(pct, stageText, stateKind = "idle") {
  const prevPct = state.progressPct || 0;
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  state.progressPct = clamped;
  els.progressPanel.dataset.state = stateKind;
  getMotion().springScaleX(els.progressFill, prevPct / 100, clamped / 100, "gentle");
  els.progressPct.textContent = `${clamped}%`;
  const track = els.progressFill.parentElement;
  if (track) track.setAttribute("aria-valuenow", String(clamped));
  if (typeof stageText === "string") {
    els.progressStage.textContent = stageText;
  }
}

function setPillState(el, kind, label) {
  if (!el) return;
  el.classList.remove("pill-ok", "pill-warn", "pill-err", "pill-loading", "pill-neutral");
  el.classList.add("pill", `pill-${kind}`);
  el.textContent = label;
}

function setInlineStatus(el, text, isError = false) {
  el.textContent = text;
  el.classList.toggle("is-error", isError);
}

function clearAlert() {
  if (els.alertBanner.classList.contains("hidden")) return;
  getMotion().animateExit(els.alertBanner, () => {
    getMotion().flipGroup(getFunnelFlipElements, () => {
      els.alertBanner.classList.add("hidden");
      els.alertActions.innerHTML = "";
      els.alertActions.classList.add("hidden");
      els.alertDetails.classList.add("hidden");
      els.alertDetailText.textContent = "";
    }, { preset: "snappy" });
  });
}

function showAlert({ level = "err", title, message, detail = "", actionLabel = "", onAction = null }) {
  const wasHidden = els.alertBanner.classList.contains("hidden");
  const apply = () => {
    els.alertBanner.classList.remove("hidden", "alert-warn", "alert-info");
    if (level === "warn") {
      els.alertBanner.classList.add("alert-warn");
    } else if (level === "info") {
      els.alertBanner.classList.add("alert-info");
    }

    els.alertTitle.textContent = title;
    els.alertBody.textContent = message;

    els.alertActions.innerHTML = "";
    if (actionLabel && typeof onAction === "function") {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-primary btn-sm";
      btn.textContent = actionLabel;
      btn.onclick = onAction;
      els.alertActions.appendChild(btn);
      els.alertActions.classList.remove("hidden");
    } else {
      els.alertActions.classList.add("hidden");
    }

    if (detail && detail.trim()) {
      els.alertDetailText.textContent = detail.trim();
      els.alertDetails.open = false;
      els.alertDetails.classList.remove("hidden");
    } else {
      els.alertDetails.classList.add("hidden");
    }
  };

  if (wasHidden) {
    getMotion().flipGroup(() => [els.alertBanner, ...getFunnelFlipElements()], apply, {
      preset: "smooth",
      enterOffsetY: -10,
    });
  } else {
    apply();
  }
}

function parseAppError(err) {
  const raw = String(err || "알 수 없는 오류가 발생했습니다.");
  const parts = raw.split("|");
  const knownCodes = new Set([
    "AI_AUTH_REQUIRED",
    "AI_NOT_FOUND",
    "CHROME_NOT_FOUND",
    "NAVER_LOGIN_REQUIRED",
    "PLATFORM_LOGIN_REQUIRED",
    "TIMEOUT",
    "QUOTA_EXCEEDED",
    "NETWORK_ERROR",
    "AI_ERROR",
    "PARSE_ERROR",
    "INVALID_INPUT",
    "IMAGE_FETCH_EMPTY",
    "CANCELLED",
  ]);
  if (parts.length >= 2 && knownCodes.has(parts[0])) {
    return {
      code: parts[0],
      friendly: parts[1],
      detail: parts.slice(2).join("|"),
    };
  }
  return { code: "GENERIC", friendly: raw, detail: "" };
}

function getPlatformMeta(platformId) {
  return (
    PLATFORMS.find((p) => p.id === platformId) || {
      id: platformId,
      label: platformId,
      multiBlog: false,
      badge: platformId.slice(0, 1).toUpperCase(),
    }
  );
}

async function openExternalSafe(url) {
  try {
    await invoke("open_external_url", { url });
  } catch (err) {
    showAlert({
      level: "warn",
      title: "브라우저 링크를 열지 못했습니다",
      message: String(err),
    });
  }
}

function isEditorOrAdminUrl(rawUrl) {
  const lower = String(rawUrl || "").toLowerCase();
  return (
    lower.includes("/manage") ||
    lower.includes("postwrite") ||
    lower.includes("goblogwrite") ||
    lower.includes("/auth/login") ||
    lower.includes("nidlogin")
  );
}

async function openPostUrlSmart(url, mode = "publish") {
  if (!url) return;
  if (mode === "draft" || isEditorOrAdminUrl(url)) {
    try {
      await invoke("open_in_dedicated_chrome", { url });
      return;
    } catch (_) {
      // Fall back to default browser if dedicated Chrome fails.
    }
  }
  await openExternalSafe(url);
}

function presentParsedError(err, fallbackTitle, platformHint = null) {
  const parsed = parseAppError(err);

  if (parsed.code === "AI_AUTH_REQUIRED") {
    state.aiAuthOk = false;
    updateEnvStatusButton();
    syncActionButtonsState();
    showAlert({
      level: "warn",
      title: "Antigravity CLI 로그인이 필요합니다",
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: "환경 점검 및 로그인 열기",
      onAction: () => {
        showOnboardingView();
        runEnvironmentCheck({ autoEnter: false });
      },
    });
    return parsed;
  }

  if (parsed.code === "NAVER_LOGIN_REQUIRED" || parsed.code === "PLATFORM_LOGIN_REQUIRED") {
    const guessedId = platformHint || (parsed.code === "NAVER_LOGIN_REQUIRED" ? "naver" : "tistory");
    const plat = getPlatformMeta(guessedId);
    state.auth[plat.id].status = "warn";
    renderPlatformList();
    showAlert({
      level: "warn",
      title: `${plat.label} 로그인이 필요합니다`,
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: `${plat.label} 로그인 창 열기`,
      onAction: () => triggerPlatformLogin(plat.id),
    });
    return parsed;
  }

  if (parsed.code === "AI_NOT_FOUND" || parsed.code === "CHROME_NOT_FOUND") {
    showAlert({
      level: "err",
      title:
        parsed.code === "CHROME_NOT_FOUND"
          ? "Google Chrome이 필요합니다"
          : "Antigravity CLI (agy)가 필요합니다",
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: "설치 가이드 보기",
      onAction: () => {
        showOnboardingView();
        runEnvironmentCheck({ autoEnter: false });
      },
    });
    return parsed;
  }

  const titles = {
    TIMEOUT: "응답 시간이 초과되었습니다",
    QUOTA_EXCEEDED: "AI 사용량 한도에 도달했습니다",
    NETWORK_ERROR: "네트워크 연결을 확인해 주세요",
    PARSE_ERROR: "응답 형식을 읽지 못했습니다",
    INVALID_INPUT: "입력을 확인해 주세요",
    AI_ERROR: "Antigravity CLI 실행 오류",
  };

  showAlert({
    level: parsed.code === "INVALID_INPUT" ? "warn" : "err",
    title: titles[parsed.code] || fallbackTitle,
    message: parsed.friendly,
    detail: parsed.detail,
  });
  return parsed;
}

// ---------- Startup Environment Check & Onboarding ----------

function renderStepGuide(guideEl, guide, extraAction = null) {
  guideEl.innerHTML = "";
  if (!guide) {
    guideEl.classList.add("hidden");
    return;
  }

  const summary = document.createElement("p");
  summary.className = "guide-summary";
  summary.textContent = guide.summary;
  guideEl.appendChild(summary);

  for (const cmd of guide.commands || []) {
    const row = document.createElement("div");
    row.className = "cmd-row";
    const code = document.createElement("code");
    code.textContent = cmd;
    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.className = "btn btn-secondary btn-sm";
    copyBtn.textContent = "복사";
    copyBtn.onclick = () => {
      navigator.clipboard.writeText(cmd);
      copyBtn.textContent = "복사됨";
      setTimeout(() => (copyBtn.textContent = "복사"), 1200);
    };
    row.append(code, copyBtn);
    guideEl.appendChild(row);
  }

  if (Array.isArray(guide.steps) && guide.steps.length > 0) {
    const ol = document.createElement("ol");
    ol.className = "guide-steps";
    for (const s of guide.steps) {
      const li = document.createElement("li");
      li.textContent = s;
      ol.appendChild(li);
    }
    guideEl.appendChild(ol);
  }

  const actions = document.createElement("div");
  actions.className = "guide-actions";
  if (extraAction) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-primary btn-sm";
    btn.textContent = extraAction.label;
    btn.onclick = extraAction.onClick;
    actions.appendChild(btn);
  }
  if (guide.download_url) {
    const dlBtn = document.createElement("button");
    dlBtn.type = "button";
    dlBtn.className = "btn btn-secondary btn-sm";
    dlBtn.textContent = "공식 페이지 열기";
    dlBtn.onclick = () => openExternalSafe(guide.download_url);
    actions.appendChild(dlBtn);
  }
  if (actions.children.length > 0) {
    guideEl.appendChild(actions);
  }

  guideEl.classList.remove("hidden");
}

const onboardingGuides = new Map();

function syncOnboardingConnectorsAndGuides() {
  const chromeOk = els.checkStepChrome?.dataset.status === "ok";
  const cliOk = els.checkStepCli?.dataset.status === "ok";
  els.envArrowAb?.classList.toggle("is-active", chromeOk);
  els.envArrowBc?.classList.toggle("is-active", cliOk);

  const drawer = els.onboardingGuideDrawer;
  if (!drawer) return;

  const activeEntry = Array.from(onboardingGuides.values()).find((entry) => entry && entry.guide);
  const applyDrawer = () => {
    if (!activeEntry) {
      drawer.innerHTML = "";
      drawer.classList.add("hidden");
      return;
    }
    renderStepGuide(drawer, activeEntry.guide, activeEntry.extraAction);
  };

  getMotion().flipGroup(() => [els.onboardingChecklist, drawer], applyDrawer, {
    preset: "smooth",
    enterOffsetY: 10,
  });
}

function updateCheckStep(stepEl, { status, badgeText, detailText, guide = null, extraAction = null }) {
  if (!stepEl) return;
  const prevStatus = stepEl.dataset.status;
  stepEl.dataset.status = status;
  stepEl.title = detailText || "";

  const iconWrap = stepEl.querySelector(".check-icon");
  if (iconWrap) {
    iconWrap.innerHTML = "";
    iconWrap.appendChild(createSvgIcon(status));
  }

  const badge = stepEl.querySelector(".check-step-badge");
  setPillState(badge, status, badgeText);

  if (status === "ok" && prevStatus !== "ok") {
    const tile = stepEl.querySelector(".env-icon-tile");
    if (tile) {
      getMotion().springAnimate(tile, {
        fromTransform: "translate3d(0px, 0px, 0px) scale(0.86)",
        toTransform: "translate3d(0px, 0px, 0px) scale(1)",
        preset: "pop",
      });
    }
  }

  if (guide) {
    onboardingGuides.set(stepEl.id, { guide, extraAction });
  } else {
    onboardingGuides.delete(stepEl.id);
  }
  syncOnboardingConnectorsAndGuides();
}

function updateOnboardingProgress(passedCount) {
  const prevPct = state.onboardingProgressPct || 0;
  const pct = Math.round((passedCount / 3) * 100);
  state.onboardingProgressPct = pct;
  els.onboardingProgressText.textContent = `${passedCount} / 3`;
  getMotion().springScaleX(els.onboardingProgressFill, prevPct / 100, pct / 100, "gentle");
  els.onboardingProgressFill.parentElement?.setAttribute("aria-valuenow", String(pct));
  els.onboardingProgressFill.closest(".onboarding-progress-block")?.classList.toggle("is-done", passedCount === 3);
}

function updateEnvStatusButton() {
  const chromeOk = Boolean(state.env?.chrome?.installed);
  const cliOk = Boolean(state.env?.ai_cli?.installed);
  if (chromeOk && cliOk && state.aiAuthOk) {
    els.envStatusBtn.className = "pill pill-btn pill-ok";
    els.envStatusBtn.textContent = "환경 정상";
  } else if (!chromeOk && !cliOk) {
    els.envStatusBtn.className = "pill pill-btn pill-err";
    els.envStatusBtn.textContent = "설치 필요";
  } else {
    els.envStatusBtn.className = "pill pill-btn pill-warn";
    els.envStatusBtn.textContent = "설정 필요";
  }
}

function syncActionButtonsState() {
  const chromeOk = Boolean(state.env?.chrome?.installed);
  const aiReady = Boolean(state.env?.ai_cli?.installed && state.aiAuthOk);
  const busy = state.busyExecution;

  els.generateOnlyBtn.disabled = busy || !aiReady;
  els.regenActiveDraftBtn.disabled = busy || !aiReady;

  const topic = els.topicInput.value.trim();
  const checked = getCheckedTargets();
  const currentReady = state.perBlogGenerate
    ? checked.length > 0 &&
      checked.every((t) => isDraftCurrentForTopic(state.draftsByTarget[t.key], topic))
    : isDraftCurrentForTopic(state.sharedDraft, topic);
  if (busy) {
    els.startBtn.disabled = true;
  } else if (!chromeOk) {
    els.startBtn.disabled = true;
  } else if (!currentReady && !aiReady) {
    // Allow starting if user already typed/loaded a ready draft even without AI CLI login.
    els.startBtn.disabled = true;
  } else {
    els.startBtn.disabled = false;
  }
  updateStartButtonLabel();
}

async function runEnvironmentCheck({ autoEnter = false } = {}) {
  els.onboardingRecheckBtn.disabled = true;
  els.onboardingEnterBtn.classList.add("hidden");
  els.onboardingSkipBtn.classList.remove("hidden");
  els.onboardingSubtitle.textContent = "필수 프로그램과 로그인 상태를 확인하고 있습니다...";
  updateOnboardingProgress(0);

  updateCheckStep(els.checkStepChrome, {
    status: "loading",
    badgeText: "확인 중",
    detailText: "Google Chrome 설치 경로를 탐색 중입니다...",
  });
  updateCheckStep(els.checkStepCli, {
    status: "loading",
    badgeText: "확인 중",
    detailText: "Antigravity CLI (agy) 바이너리를 찾는 중입니다...",
  });
  updateCheckStep(els.checkStepAuth, {
    status: "loading",
    badgeText: "대기 중",
    detailText: "Antigravity CLI 설치 확인 후 Google 로그인 상태를 점검합니다...",
  });

  try {
    const env = await invoke("check_environment");
    state.env = env;

    const osLabel = env.os === "macos" ? "macOS" : env.os === "windows" ? "Windows" : env.os;
    els.onboardingOsBadge.textContent = osLabel;
    els.profileDirText.textContent = env.profile_dir;

    let passed = 0;

    if (env.chrome.installed) {
      passed += 1;
      updateCheckStep(els.checkStepChrome, {
        status: "ok",
        badgeText: "완료",
        detailText: `${env.chrome.version || "Google Chrome"} · ${env.chrome.path || ""}`,
      });
    } else {
      updateCheckStep(els.checkStepChrome, {
        status: "err",
        badgeText: "미설치",
        detailText: "Google Chrome을 찾을 수 없습니다.",
        guide: env.chrome.install_guide,
      });
    }

    updateOnboardingProgress(passed);
    if (env.chrome.installed && env.ai_cli.installed) {
      await new Promise((r) => setTimeout(r, 160));
    }

    if (env.ai_cli.installed) {
      passed += 1;
      updateCheckStep(els.checkStepCli, {
        status: "ok",
        badgeText: "완료",
        detailText: `${env.ai_cli.version || "agy"} · ${env.ai_cli.path || ""}`,
      });
    } else {
      state.aiAuthOk = false;
      updateCheckStep(els.checkStepCli, {
        status: "err",
        badgeText: "미설치",
        detailText: "Antigravity CLI (agy)가 설치되어 있지 않습니다.",
        guide: env.ai_cli.install_guide,
      });
      updateCheckStep(els.checkStepAuth, {
        status: "warn",
        badgeText: "대기",
        detailText: "먼저 Antigravity CLI를 설치해 주세요.",
      });
    }

    updateOnboardingProgress(passed);

    if (env.ai_cli.installed) {
      updateCheckStep(els.checkStepAuth, {
        status: "loading",
        badgeText: "확인 중",
        detailText: "Antigravity CLI Google 계정 로그인 세션을 확인하고 있습니다...",
      });

      const auth = await invoke("verify_ai_auth");
      if (auth.authenticated) {
        state.aiAuthOk = true;
        passed += 1;
        updateCheckStep(els.checkStepAuth, {
          status: "ok",
          badgeText: "완료",
          detailText: auth.message || "Google 계정 인증이 확인되었습니다.",
        });
      } else {
        state.aiAuthOk = false;
        updateCheckStep(els.checkStepAuth, {
          status: "warn",
          badgeText: "로그인 필요",
          detailText: auth.message || "Google 계정 로그인을 완료해 주세요.",
          guide: env.agy_login_guide,
          extraAction: {
            label: "터미널에서 로그인 열기",
            onClick: triggerAiLoginFromOnboarding,
          },
        });
      }
      updateOnboardingProgress(passed);
    }

    updateEnvStatusButton();
    renderPlatformList();
    syncActionButtonsState();

    if (passed === 3) {
      els.onboardingSubtitle.textContent = "모든 준비가 완료되었습니다! 잠시 후 작업 화면으로 이동합니다.";
      els.onboardingEnterBtn.classList.remove("hidden");
      els.onboardingSkipBtn.classList.add("hidden");
      appendLog("환경 점검 완료 — Chrome 및 Antigravity CLI 준비됨");
      if (autoEnter) {
        setTimeout(() => {
          if (!els.onboardingView.classList.contains("hidden")) {
            showWorkspaceView();
          }
        }, 550);
      }
    } else {
      els.onboardingSubtitle.textContent = `확인이 필요한 항목이 있습니다 (${passed}/3 완료). 아래 가이드를 따라 완료한 뒤 '다시 확인'을 눌러주세요.`;
      els.onboardingSkipBtn.classList.remove("hidden");
    }
  } catch (err) {
    els.onboardingSubtitle.textContent = `환경 점검 중 오류가 발생했습니다: ${err}`;
    appendLog(`환경 점검 오류: ${err}`);
  } finally {
    els.onboardingRecheckBtn.disabled = false;
  }
}

async function triggerAiLoginFromOnboarding() {
  try {
    const msg = await invoke("open_ai_login");
    els.onboardingSubtitle.textContent = msg;
    appendLog(msg);
  } catch (err) {
    const parsed = parseAppError(err);
    els.onboardingSubtitle.textContent = parsed.friendly;
    appendLog(`Antigravity CLI 로그인 열기 실패: ${err}`);
  }
}

// ---------- Platform & Targets ----------

function persistTargetPrefs() {
  localStorage.setItem(STORAGE_KEYS.targetPrefs, JSON.stringify(state.targetPrefs));
}

function persistManualTistoryBlogs() {
  localStorage.setItem(STORAGE_KEYS.manualTistoryBlogs, JSON.stringify(state.manualTistoryBlogs));
}

function getTargetPref(key) {
  const existing = state.targetPrefs[key];
  if (existing && typeof existing === "object") {
    return {
      checked: Boolean(existing.checked),
      category: typeof existing.category === "string" ? existing.category : "",
      presetId: typeof existing.presetId === "string" ? existing.presetId : "",
    };
  }
  return {
    checked: key === "naver:default",
    category: "",
    presetId: "",
  };
}

function updateTargetPref(key, patch) {
  const next = { ...getTargetPref(key), ...patch };
  state.targetPrefs[key] = next;
  persistTargetPrefs();
  return next;
}

function targetsForPlatform(platformId) {
  const meta = getPlatformMeta(platformId);
  const auth = state.auth[platformId] || { blogs: [] };

  if (platformId === "naver") {
    const discovered = auth.blogs && auth.blogs.length > 0 ? auth.blogs[0] : null;
    const rawHost = discovered?.url ? discovered.url.replace(/^https?:\/\//, "") : "blog.naver.com";
    return [
      {
        key: "naver:default",
        platform: "naver",
        platformLabel: meta.label,
        name:
          discovered?.name && discovered.name !== "내 네이버 블로그"
            ? `내 블로그 (${discovered.name})`
            : "내 네이버 블로그",
        shortUrl: rawHost,
        blogUrl: null,
        isManual: false,
      },
    ];
  }

  if (platformId === "tistory") {
    const list = [];
    const seenUrls = new Set();
    for (const b of auth.blogs || []) {
      if (!b?.url || seenUrls.has(b.url)) continue;
      seenUrls.add(b.url);
      list.push({
        key: `tistory:${b.url}`,
        platform: "tistory",
        platformLabel: meta.label,
        name: b.name || b.url.replace(/^https?:\/\//, ""),
        shortUrl: b.url.replace(/^https?:\/\//, ""),
        blogUrl: b.url,
        isManual: false,
      });
    }
    for (const b of state.manualTistoryBlogs) {
      if (!b?.url || seenUrls.has(b.url)) continue;
      seenUrls.add(b.url);
      list.push({
        key: `tistory:${b.url}`,
        platform: "tistory",
        platformLabel: meta.label,
        name: b.name || b.url.replace(/^https?:\/\//, ""),
        shortUrl: `${b.url.replace(/^https?:\/\//, "")} (직접추가)`,
        blogUrl: b.url,
        isManual: true,
      });
    }
    if (list.length === 0) {
      list.push({
        key: "tistory:auto",
        platform: "tistory",
        platformLabel: meta.label,
        name: "기본 티스토리 블로그",
        shortUrl: "확인 시 자동 감지",
        blogUrl: null,
        isManual: false,
      });
    }
    return list;
  }

  return [];
}

function getAllTargets() {
  return PLATFORMS.flatMap((p) => targetsForPlatform(p.id));
}

function getCheckedTargets() {
  return getAllTargets().filter((t) => getTargetPref(t.key).checked);
}

function formatAuthBadge(auth) {
  if (auth.status === "loading") return ["loading", "확인 중..."];
  if (auth.status === "ok") {
    return ["ok", auth.account ? `로그인됨 · ${auth.account}` : "로그인됨"];
  }
  if (auth.status === "warn") return ["warn", "로그인 필요"];
  if (auth.status === "err") return ["err", "확인 실패"];
  return ["neutral", "미확인"];
}

function renderPlatformTabs() {
  els.platformTabs.querySelectorAll(".tab-pill").forEach((btn) => {
    const active = btn.dataset.platformTab === state.platformTab;
    btn.classList.toggle("active", active);
    btn.setAttribute("aria-selected", String(active));
  });
}

function renderPlatformList() {
  renderPlatformTabs();
  els.platformAccountsList.innerHTML = "";
  const chromeReady = Boolean(state.env?.chrome?.installed);

  const visiblePlatforms =
    state.platformTab === "all"
      ? PLATFORMS
      : PLATFORMS.filter((p) => p.id === state.platformTab);

  for (const plat of visiblePlatforms) {
    const auth = state.auth[plat.id] || { status: "neutral", account: null, blogs: [] };
    const card = document.createElement("div");
    card.className = "platform-card";

    const head = document.createElement("div");
    head.className = "platform-head";

    const titleWrap = document.createElement("div");
    titleWrap.className = "platform-title";

    const mark = document.createElement("span");
    mark.className = `platform-mark platform-mark-${plat.id}`;
    mark.textContent = plat.badge;
    mark.setAttribute("aria-hidden", "true");

    const nameSpan = document.createElement("span");
    nameSpan.textContent = plat.label;

    const badge = document.createElement("span");
    const [kind, label] = formatAuthBadge(auth);
    setPillState(badge, kind, label);
    titleWrap.append(mark, nameSpan, badge);

    const actions = document.createElement("div");
    actions.className = "platform-actions";

    const loginBtn = document.createElement("button");
    loginBtn.type = "button";
    loginBtn.className = "btn btn-primary btn-sm";
    loginBtn.textContent = "로그인 창";
    loginBtn.disabled = !chromeReady || state.busyLoginCheck;
    loginBtn.onclick = () => triggerPlatformLogin(plat.id);

    const checkBtn = document.createElement("button");
    checkBtn.type = "button";
    checkBtn.className = "btn btn-secondary btn-sm";
    checkBtn.textContent = "확인";
    checkBtn.disabled = !chromeReady || state.busyLoginCheck;
    checkBtn.onclick = () => checkPlatformLoginState(plat.id);

    actions.append(loginBtn, checkBtn);
    head.append(titleWrap, actions);
    card.appendChild(head);

    const blogList = document.createElement("div");
    blogList.className = "blog-target-list";

    for (const target of targetsForPlatform(plat.id)) {
      const pref = getTargetPref(target.key);
      const row = document.createElement("div");
      row.className = "blog-target-row";

      const checkLabel = document.createElement("label");
      checkLabel.className = "blog-check";
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = pref.checked;
      cb.onchange = () => {
        saveCurrentEditorToDraft();
        updateTargetPref(target.key, { checked: cb.checked });
        syncSelectionUi();
      };
      const blogName = document.createElement("span");
      blogName.className = "blog-name";
      blogName.textContent = target.name;
      const blogUrl = document.createElement("span");
      blogUrl.className = "blog-url";
      blogUrl.textContent = `(${target.shortUrl})`;
      checkLabel.append(cb, blogName, blogUrl);

      const meta = document.createElement("div");
      meta.className = "blog-meta";

      const catInput = document.createElement("input");
      catInput.type = "text";
      catInput.className = "blog-cat-input";
      catInput.placeholder = "카테고리 (선택)";
      catInput.value = pref.category;
      catInput.title = `${target.name} 카테고리`;
      catInput.oninput = () => {
        updateTargetPref(target.key, { category: catInput.value.trim() });
      };

      const presetSel = document.createElement("select");
      presetSel.className = "blog-preset-select";
      presetSel.title = `${target.name} 지시사항 프리셋`;
      const defaultOpt = document.createElement("option");
      defaultOpt.value = "";
      defaultOpt.textContent = "공통 지시사항";
      presetSel.appendChild(defaultOpt);
      for (const p of state.presets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.name;
        presetSel.appendChild(opt);
      }
      const presetExists = state.presets.some((p) => p.id === pref.presetId);
      presetSel.value = presetExists ? pref.presetId : "";
      if (pref.presetId && !presetExists) {
        updateTargetPref(target.key, { presetId: "" });
      }
      presetSel.onchange = () => {
        updateTargetPref(target.key, { presetId: presetSel.value });
      };

      meta.append(catInput, presetSel);

      if (target.isManual) {
        const rmBtn = document.createElement("button");
        rmBtn.type = "button";
        rmBtn.className = "btn btn-secondary btn-sm";
        rmBtn.textContent = "×";
        rmBtn.title = "직접 추가한 주소 삭제";
        rmBtn.onclick = () => {
          state.manualTistoryBlogs = state.manualTistoryBlogs.filter((b) => b.url !== target.blogUrl);
          persistManualTistoryBlogs();
          delete state.targetPrefs[target.key];
          persistTargetPrefs();
          renderPlatformList();
          syncSelectionUi();
        };
        meta.appendChild(rmBtn);
      }

      row.append(checkLabel, meta);
      blogList.appendChild(row);
    }

    card.appendChild(blogList);

    if (plat.multiBlog) {
      const manualRow = document.createElement("div");
      manualRow.className = "manual-blog-row";
      const input = document.createElement("input");
      input.type = "text";
      input.placeholder = "목록에 없는 티스토리 주소 추가 (예: myblog 또는 https://myblog.tistory.com)";
      const addBtn = document.createElement("button");
      addBtn.type = "button";
      addBtn.className = "btn btn-secondary btn-sm";
      addBtn.textContent = "추가";

      const handleAdd = async () => {
        const rawInput = input.value;
        const parsed = normalizeTistoryInput(rawInput);
        if (!parsed) {
          setStepError(1, "예: myblog 또는 https://myblog.tistory.com 형식으로 입력해 주세요.");
          getMotion().springShake(input);
          input.focus();
          return;
        }
        clearAlert();
        setStepError(1, "");
        const prevManual = [...state.manualTistoryBlogs];
        const prevPrefs = { ...state.targetPrefs };
        const key = `tistory:${parsed.url}`;
        const alreadyKnown = targetsForPlatform("tistory").some((t) => t.blogUrl === parsed.url);

        // Optimistic UI: add & check immediately with FLIP
        if (!alreadyKnown) {
          state.manualTistoryBlogs.push(parsed);
          persistManualTistoryBlogs();
        }
        updateTargetPref(key, { checked: true });
        input.value = "";
        getMotion().flipGroup(getFunnelFlipElements, () => {
          renderPlatformList();
          syncSelectionUi();
        }, { preset: "snappy", enterOffsetY: 10 });

        // Non-blocking Rust validation with rollback + shake on failure
        try {
          const check = await invoke("validate_funnel_step", {
            req: { step: "manual_tistory", manual_blog_input: rawInput },
          });
          if (!check?.valid) {
            state.manualTistoryBlogs = prevManual;
            state.targetPrefs = prevPrefs;
            persistManualTistoryBlogs();
            persistTargetPrefs();
            getMotion().flipGroup(getFunnelFlipElements, () => {
              renderPlatformList();
              syncSelectionUi();
            }, { preset: "snappy" });
            setStepError(1, check?.message || "올바른 티스토리 주소를 입력해 주세요.");
            const restoredInput = els.platformAccountsList.querySelector(".manual-blog-row input");
            if (restoredInput) {
              restoredInput.value = rawInput;
              restoredInput.focus();
              getMotion().springShake(restoredInput);
            }
          }
        } catch (err) {
          state.manualTistoryBlogs = prevManual;
          state.targetPrefs = prevPrefs;
          persistManualTistoryBlogs();
          persistTargetPrefs();
          renderPlatformList();
          syncSelectionUi();
          setStepError(1, String(err));
        }
      };

      addBtn.onclick = handleAdd;
      input.onkeydown = (e) => {
        if (e.isComposing || e.keyCode === 229) return;
        if (e.key === "Enter") {
          e.preventDefault();
          e.stopPropagation();
          handleAdd();
        }
      };
      manualRow.append(input, addBtn);
      card.appendChild(manualRow);
    }

    els.platformAccountsList.appendChild(card);
  }

  els.checkAllLoginBtn.disabled = !chromeReady || state.busyLoginCheck;
}

async function triggerPlatformLogin(platformId) {
  const meta = getPlatformMeta(platformId);
  try {
    const msg = await invoke("open_login_browser", { platform: platformId });
    showAlert({
      level: "info",
      title: `전용 Chrome에서 ${meta.label} 로그인을 진행해 주세요`,
      message: msg,
      actionLabel: `${meta.label} 로그인 상태 확인`,
      onAction: () => checkPlatformLoginState(platformId),
    });
    appendLog(msg);
  } catch (err) {
    presentParsedError(err, `${meta.label} 로그인 창 열기 실패`, platformId);
    appendLog(`${meta.label} 로그인 창 열기 실패: ${err}`);
  }
}

function migrateAutoTistoryPrefIfNeeded(blogs) {
  if (!Array.isArray(blogs) || blogs.length === 0) return;
  const autoPref = state.targetPrefs["tistory:auto"];
  const firstKey = `tistory:${blogs[0].url}`;
  if (autoPref && autoPref.checked && !state.targetPrefs[firstKey]) {
    state.targetPrefs[firstKey] = { ...autoPref };
    state.targetPrefs["tistory:auto"] = { ...autoPref, checked: false };
    persistTargetPrefs();
  }
  if (state.draftsByTarget["tistory:auto"] && !state.draftsByTarget[firstKey]) {
    state.draftsByTarget[firstKey] = state.draftsByTarget["tistory:auto"];
    delete state.draftsByTarget["tistory:auto"];
  }
}

async function checkSinglePlatformLogin(platformId, showPromptAlert = true) {
  const meta = getPlatformMeta(platformId);
  state.auth[platformId] = { ...state.auth[platformId], status: "loading" };
  renderPlatformList();

  try {
    const res = await invoke("check_platform_login", { platform: platformId });
    const loggedIn = Boolean(res?.logged_in);
    const account = res?.account || null;
    const blogs = Array.isArray(res?.blogs) ? res.blogs : [];
    state.auth[platformId] = {
      status: loggedIn ? "ok" : "warn",
      account,
      blogs,
    };
    if (platformId === "tistory") {
      migrateAutoTistoryPrefIfNeeded(blogs);
    }

    if (loggedIn) {
      const blogSummary = blogs.length > 0 ? ` · 블로그 ${blogs.length}개` : "";
      appendLog(`${meta.label} 로그인 확인됨 (${account || "계정 확인"}${blogSummary})`);
      if (showPromptAlert) clearAlert();
    } else {
      appendLog(`${meta.label} 로그인이 필요합니다.`);
      if (showPromptAlert) {
        showAlert({
          level: "warn",
          title: `${meta.label} 로그인이 필요합니다`,
          message: `전용 Chrome 프로필에 ${meta.label} 로그인 세션이 없습니다. '로그인 창'으로 1회 로그인해 주세요.`,
          actionLabel: `${meta.label} 로그인 창 열기`,
          onAction: () => triggerPlatformLogin(platformId),
        });
      }
    }
    return loggedIn;
  } catch (err) {
    state.auth[platformId] = { ...state.auth[platformId], status: "err" };
    if (showPromptAlert) {
      presentParsedError(err, `${meta.label} 로그인 상태 확인 실패`, platformId);
    }
    appendLog(`${meta.label} 로그인 상태 확인 실패: ${err}`);
    return false;
  } finally {
    renderPlatformList();
    syncSelectionUi();
  }
}

async function checkPlatformLoginState(platformId) {
  if (state.busyLoginCheck) return;
  state.busyLoginCheck = true;
  renderPlatformList();
  try {
    await checkSinglePlatformLogin(platformId, true);
  } finally {
    state.busyLoginCheck = false;
    renderPlatformList();
    syncSelectionUi();
  }
}

async function checkAllPlatformLogins() {
  if (state.busyLoginCheck) return;
  state.busyLoginCheck = true;
  clearAlert();
  renderPlatformList();
  try {
    const missing = [];
    for (const plat of PLATFORMS) {
      const ok = await checkSinglePlatformLogin(plat.id, false);
      if (!ok) missing.push(plat);
    }
    if (missing.length > 0) {
      showAlert({
        level: "warn",
        title: `${missing.map((m) => m.label).join(", ")} 로그인이 필요합니다`,
        message: "로그인 창 열기로 세션을 저장한 뒤 다시 확인을 눌러주세요.",
        actionLabel: `${missing[0].label} 로그인 창 열기`,
        onAction: () => triggerPlatformLogin(missing[0].id),
      });
    } else {
      clearAlert();
    }
  } finally {
    state.busyLoginCheck = false;
    renderPlatformList();
    syncSelectionUi();
  }
}

// ---------- Drafts & Collapsible Editor Summary ----------

function getEmptyDraft() {
  return { title: "", html: "", tags: "", topic: "" };
}

function readCurrentEditorDraft(existingTopic = "") {
  return {
    title: els.postTitle.value.trim(),
    html: getEditorHtml(),
    tags: els.postTags.value.trim(),
    topic: existingTopic,
  };
}

function loadDraftIntoEditor(draft) {
  const safe = draft || getEmptyDraft();
  els.postTitle.value = safe.title || "";
  setEditorHtml(safe.html || "");
  els.postTags.value = safe.tags || "";
  renderEditorSummary();
  updateStartButtonLabel();
}

function saveCurrentEditorToDraft({ syncTopic = false } = {}) {
  if (state.perBlogGenerate) {
    if (state.activeDraftKey) {
      const prevTopic = state.draftsByTarget[state.activeDraftKey]?.topic || "";
      const nextTopic = syncTopic ? els.topicInput.value.trim() : prevTopic;
      state.draftsByTarget[state.activeDraftKey] = readCurrentEditorDraft(nextTopic);
    }
  } else {
    const prevTopic = state.sharedDraft?.topic || "";
    const nextTopic = syncTopic ? els.topicInput.value.trim() : prevTopic;
    state.sharedDraft = readCurrentEditorDraft(nextTopic);
  }
  renderEditorSummary();
  updateStartButtonLabel();
}

function isDraftReady(draft) {
  return Boolean(draft && draft.title && draft.title.trim() && draft.html && draft.html.trim());
}

function isDraftCurrentForTopic(draft, topic) {
  if (!isDraftReady(draft)) return false;
  const t = String(topic || "").trim();
  if (!t) return true;
  return (draft.topic || "").trim() === t;
}

function stripHtmlPlainText(html) {
  if (!html) return "";
  const tmp = document.createElement("div");
  tmp.innerHTML = html;
  return (tmp.textContent || "").replace(/\s+/g, " ").trim();
}

function parseTagsString(raw) {
  return String(raw || "")
    .split(",")
    .map((t) => t.trim().replace(/^#/, ""))
    .filter(Boolean);
}

function getCurrentActivePostRecord() {
  const postId = state.perBlogGenerate
    ? state.postIdsByTarget[state.activeDraftKey]
    : state.activePostId;
  return postId ? state.posts.find((p) => p.id === postId) || null : null;
}

function renderEditorSummary() {
  const draft = state.perBlogGenerate
    ? state.draftsByTarget[state.activeDraftKey] || getEmptyDraft()
    : state.sharedDraft;

  const plain = stripHtmlPlainText(draft.html);
  const charCount = plain.length;
  const tagList = parseTagsString(draft.tags);

  if (draft.title && draft.title.trim()) {
    els.editorSummaryTitle.textContent = draft.title.trim();
  } else if (charCount > 0) {
    els.editorSummaryTitle.textContent = "제목 없는 글";
  } else {
    els.editorSummaryTitle.textContent = "작성된 글 없음";
  }

  const parts = [`본문 ${charCount.toLocaleString()}자`];
  if (tagList.length > 0) {
    parts.push(`태그 ${tagList.length}개`);
  }
  if (state.perBlogGenerate) {
    const checked = getCheckedTargets();
    const readyCount = checked.filter((t) => isDraftReady(state.draftsByTarget[t.key])).length;
    parts.push(`블로그별 초안 ${readyCount}/${checked.length}`);
  }
  if (state.editorDirty) {
    parts.push("저장 대기");
  } else if (getCurrentActivePostRecord()) {
    parts.push("보관함 저장됨");
  }
  parts.push(state.editorExpanded ? "접기를 눌러 닫기" : "더보기를 눌러 확인/수정");
  els.editorSummaryMeta.textContent = parts.join(" · ");

  const activePost = getCurrentActivePostRecord();
  renderUploadBadges(activePost?.uploads || [], els.editorSummaryUploads);
}

function updateStartButtonLabel() {
  const topic = els.topicInput.value.trim();
  if (state.perBlogGenerate) {
    const checked = getCheckedTargets();
    const allReady =
      checked.length > 0 &&
      checked.every((t) => isDraftCurrentForTopic(state.draftsByTarget[t.key], topic));
    els.startBtnLabel.textContent = allReady ? "시작하기 (포스팅)" : "시작하기 (생성 · 포스팅)";
  } else {
    els.startBtnLabel.textContent = isDraftCurrentForTopic(state.sharedDraft, topic)
      ? "시작하기 (포스팅)"
      : "시작하기 (생성 · 포스팅)";
  }
}

function renderDraftTabs() {
  const checked = getCheckedTargets();
  const shouldShow = state.perBlogGenerate && checked.length > 0;
  els.draftTabsBar.classList.toggle("hidden", !shouldShow);
  if (!shouldShow) return;

  if (!checked.some((t) => t.key === state.activeDraftKey)) {
    state.activeDraftKey = checked[0].key;
    loadDraftIntoEditor(state.draftsByTarget[state.activeDraftKey]);
  }

  els.draftTabs.innerHTML = "";
  for (const target of checked) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `draft-tab${target.key === state.activeDraftKey ? " active" : ""}`;
    const dot = document.createElement("span");
    dot.className = `draft-tab-dot${isDraftReady(state.draftsByTarget[target.key]) ? " ready" : ""}`;
    const label = document.createElement("span");
    label.textContent = `${target.platformLabel} · ${target.name}`;
    btn.append(dot, label);
    btn.onclick = () => {
      if (state.activeDraftKey === target.key) return;
      saveCurrentEditorToDraft();
      state.activeDraftKey = target.key;
      loadDraftIntoEditor(state.draftsByTarget[target.key]);
      renderImages();
      renderDraftTabs();
    };
    els.draftTabs.appendChild(btn);
  }
}

function syncSelectionUi() {
  const checked = getCheckedTargets();
  if (checked.length === 0) {
    setPillState(els.publishPlatformBadge, "warn", "선택 0개");
  } else if (checked.length === 1) {
    setPillState(els.publishPlatformBadge, "neutral", `${checked[0].platformLabel} · ${checked[0].name}`);
  } else {
    setPillState(els.publishPlatformBadge, "ok", `선택 ${checked.length}개 블로그`);
  }

  const hasNaver = checked.some((t) => t.platform === "naver");
  const hasTistory = checked.some((t) => t.platform === "tistory");
  document.querySelectorAll(".naver-only-vis").forEach((el) => {
    el.classList.toggle("hidden", !hasNaver);
  });
  if (!hasNaver) {
    const selectedVis = document.querySelector('input[name="visibility"]:checked');
    if (selectedVis && (selectedVis.value === "buddy" || selectedVis.value === "mutual_buddy")) {
      const pubRadio = document.querySelector('input[name="visibility"][value="public"]');
      if (pubRadio) pubRadio.checked = true;
    }
  }

  const mode = document.querySelector('input[name="pub-mode"]:checked')?.value || "draft";
  const vis = document.querySelector('input[name="visibility"]:checked')?.value || "public";
  els.tistoryVisHint.classList.toggle(
    "hidden",
    !(mode === "publish" && hasNaver && hasTistory && (vis === "buddy" || vis === "mutual_buddy"))
  );

  renderDraftTabs();
  renderEditorSummary();
  updateStartButtonLabel();
  updateFunnelSummaries();
}

// ---------- Saved Posts Archive CRUD & Upload Badges ----------

function createPostId() {
  return `post_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
}

function formatShortTimestamp(ms) {
  if (!ms) return "";
  try {
    return new Date(ms).toLocaleString("ko-KR", {
      month: "numeric",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
  } catch {
    return "";
  }
}

function extractNaverIdFromUrl(rawUrl) {
  if (!rawUrl) return "";
  try {
    const u = new URL(rawUrl);
    if (!u.hostname.toLowerCase().includes("naver.com")) return "";
    const qId = u.searchParams.get("blogId");
    if (qId && qId.trim()) return qId.trim();
    const seg = u.pathname.split("/").filter(Boolean)[0] || "";
    const reserved = new Set(["postview.naver", "postlist.naver", "goblogwrite.naver", "postwrite.naver"]);
    if (seg && !reserved.has(seg.toLowerCase()) && !seg.includes(".")) {
      return seg;
    }
  } catch {
    // ignore invalid URL
  }
  return "";
}

function extractTistoryBlogIdFromUrl(rawUrl) {
  if (!rawUrl) return "";
  try {
    const u = new URL(rawUrl);
    const host = u.hostname.toLowerCase();
    if (host.endsWith(".tistory.com")) {
      return host.slice(0, -".tistory.com".length);
    }
    return host;
  } catch {
    return "";
  }
}

function extractPlatformId(platform, info = {}) {
  const account = String(info.account || "").trim();
  const blogUrl = String(info.blog_url || info.blogUrl || "").trim();
  const postUrl = String(info.post_url || info.postUrl || "").trim();
  const blogName = String(info.blog_name || info.blogName || "").trim();

  if (platform === "naver") {
    const urlId = extractNaverIdFromUrl(postUrl) || extractNaverIdFromUrl(blogUrl);
    const naverId = account || urlId;
    return {
      rawId: naverId,
      idText: naverId || blogName || "네이버 블로그",
      subText: "",
    };
  }

  if (platform === "tistory") {
    const urlBlogId = extractTistoryBlogIdFromUrl(postUrl) || extractTistoryBlogIdFromUrl(blogUrl);
    const primary = urlBlogId || blogName || account || "티스토리";
    const subText = account && account !== primary ? account : "";
    return {
      rawId: primary,
      idText: primary,
      subText,
    };
  }

  return {
    rawId: account,
    idText: account || blogName || platform,
    subText: "",
  };
}

function isHttpUrl(raw) {
  if (!raw) return false;
  try {
    const u = new URL(raw);
    return u.protocol === "http:" || u.protocol === "https:";
  } catch {
    return false;
  }
}

function resolveUploadOpenUrl(upload, extractedId = "") {
  if (isHttpUrl(upload?.post_url)) return upload.post_url;
  if (isHttpUrl(upload?.blog_url)) return upload.blog_url;
  if (upload?.platform === "naver" && extractedId && !extractedId.includes(" ")) {
    return `https://blog.naver.com/${encodeURIComponent(extractedId)}`;
  }
  return null;
}

function hideBadgeTooltip() {
  if (!els.badgeTooltip) return;
  els.badgeTooltip.classList.add("hidden");
  els.badgeTooltip.innerHTML = "";
}

function showBadgeTooltip(anchorEl, upload) {
  if (!els.badgeTooltip || !anchorEl) return;
  const meta = getPlatformMeta(upload.platform);
  const extracted = extractPlatformId(upload.platform, {
    ...upload,
    account: upload.account || state.auth[upload.platform]?.account || "",
  });
  const openUrl = resolveUploadOpenUrl(upload, extracted.rawId);
  const modeLabel = upload.mode === "draft" ? "임시저장" : "발행됨";
  const when = formatShortTimestamp(upload.uploaded_at);

  const tip = els.badgeTooltip;
  tip.innerHTML = "";

  const head = document.createElement("div");
  head.className = "badge-tooltip-head";
  const dot = document.createElement("span");
  dot.className = `badge-tooltip-dot ${upload.platform}`;
  const headText = document.createElement("span");
  headText.textContent = `${meta.label} · ${extracted.idText}`;
  head.append(dot, headText);

  const metaLine = document.createElement("div");
  metaLine.className = "badge-tooltip-meta";
  metaLine.textContent = [extracted.subText, modeLabel, when].filter(Boolean).join(" · ");

  tip.append(head, metaLine);

  if (openUrl) {
    const cta = document.createElement("div");
    cta.className = "badge-tooltip-cta";
    const needsDedicated = upload.mode === "draft" || isEditorOrAdminUrl(openUrl);
    cta.textContent = needsDedicated
      ? "클릭하여 전용 Chrome에서 열기 ↗"
      : isHttpUrl(upload.post_url)
        ? "클릭하여 글 바로가기 ↗"
        : "클릭하여 블로그 열기 ↗";
    tip.appendChild(cta);
  }

  tip.style.left = "0px";
  tip.style.top = "0px";
  tip.classList.remove("hidden");

  const rect = anchorEl.getBoundingClientRect();
  const tipRect = tip.getBoundingClientRect();
  const left = Math.max(
    8,
    Math.min(window.innerWidth - tipRect.width - 8, rect.left + rect.width / 2 - tipRect.width / 2)
  );
  const placeBelow = rect.top < tipRect.height + 14;
  const top = placeBelow ? rect.bottom + 8 : rect.top - tipRect.height - 8;
  tip.style.left = `${Math.round(left)}px`;
  tip.style.top = `${Math.round(top)}px`;
}

function renderUploadBadges(uploads, container) {
  container.innerHTML = "";
  if (!Array.isArray(uploads) || uploads.length === 0) return;

  // Keep latest upload record per (platform, blog_name) so repeated publishes don't clutter the row.
  const latestByTarget = new Map();
  for (const u of uploads) {
    const key = `${u.platform}:${u.blog_name || ""}`;
    const prev = latestByTarget.get(key);
    if (!prev || (u.uploaded_at || 0) >= (prev.uploaded_at || 0)) {
      latestByTarget.set(key, u);
    }
  }

  for (const u of latestByTarget.values()) {
    const meta = getPlatformMeta(u.platform);
    const extracted = extractPlatformId(u.platform, {
      ...u,
      account: u.account || state.auth[u.platform]?.account || "",
    });
    const openUrl = resolveUploadOpenUrl(u, extracted.rawId);
    const badge = document.createElement("button");
    badge.type = "button";
    const isDraft = u.mode === "draft";
    badge.className = `upload-badge upload-badge-${u.platform}${isDraft ? " upload-badge-draft" : ""}`;
    badge.textContent = meta.badge;
    const modeLabel = isDraft ? "임시저장" : "발행됨";
    const when = formatShortTimestamp(u.uploaded_at);
    const ariaParts = [`${meta.label} (${extracted.idText})`, modeLabel, when].filter(Boolean);
    badge.setAttribute("aria-label", openUrl ? `${ariaParts.join(" · ")} — 클릭하여 바로가기` : ariaParts.join(" · "));

    badge.addEventListener("mouseenter", () => showBadgeTooltip(badge, u));
    badge.addEventListener("focus", () => showBadgeTooltip(badge, u));
    badge.addEventListener("mouseleave", hideBadgeTooltip);
    badge.addEventListener("blur", hideBadgeTooltip);

    badge.onclick = (e) => {
      e.stopPropagation();
      hideBadgeTooltip();
      if (openUrl) {
        openPostUrlSmart(openUrl, u.mode);
      } else {
        showAlert({
          level: "info",
          title: `${meta.label} 업로드 내역`,
          message: `'${extracted.idText}'에 ${modeLabel} 상태로 저장되었습니다 (${when}). 이동할 수 있는 게시물 URL이 없습니다.`,
        });
      }
    };
    container.appendChild(badge);
  }
}

function renderPostsSidebar() {
  const query = state.postSearchQuery.trim().toLowerCase();
  const filtered = query
    ? state.posts.filter(
        (p) =>
          (p.title || "").toLowerCase().includes(query) ||
          (p.topic || "").toLowerCase().includes(query)
      )
    : state.posts;

  els.postsCount.textContent = String(state.posts.length);
  els.postsList.innerHTML = "";

  if (filtered.length === 0) {
    const empty = document.createElement("div");
    empty.className = "posts-empty";
    empty.textContent =
      state.posts.length === 0
        ? "아직 저장된 글이 없습니다.\n글을 생성하거나 작성하면 여기에 자동으로 보관됩니다."
        : "검색어와 일치하는 글이 없습니다.";
    els.postsList.appendChild(empty);
    return;
  }

  for (const post of filtered) {
    const item = document.createElement("div");
    const isActive =
      post.id === state.activePostId ||
      (state.perBlogGenerate && post.id === state.postIdsByTarget[state.activeDraftKey]);
    item.className = `post-item${isActive ? " active" : ""}`;
    item.tabIndex = 0;
    item.setAttribute("role", "button");
    item.onclick = () => selectSavedPost(post.id);
    item.onkeydown = (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        selectSavedPost(post.id);
      }
    };

    const top = document.createElement("div");
    top.className = "post-item-top";

    const title = document.createElement("div");
    title.className = "post-item-title";
    title.textContent = post.title || post.topic || "제목 없는 글";

    const actions = document.createElement("div");
    actions.className = "post-item-actions";

    if (state.confirmDeleteId === post.id) {
      const confirmBtn = document.createElement("button");
      confirmBtn.type = "button";
      confirmBtn.className = "post-delete-confirm";
      confirmBtn.textContent = "삭제 확인";
      confirmBtn.onclick = (e) => {
        e.stopPropagation();
        deleteSavedPost(post.id);
      };
      actions.appendChild(confirmBtn);
    } else {
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "post-delete-btn";
      delBtn.title = "이 글 삭제";
      delBtn.setAttribute("aria-label", `${post.title || "글"} 삭제`);
      delBtn.appendChild(createSvgIcon("trash"));
      delBtn.onclick = (e) => {
        e.stopPropagation();
        state.confirmDeleteId = post.id;
        clearTimeout(state.confirmDeleteTimer);
        state.confirmDeleteTimer = setTimeout(() => {
          state.confirmDeleteId = null;
          renderPostsSidebar();
        }, 3000);
        renderPostsSidebar();
      };
      actions.appendChild(delBtn);
    }

    top.append(title, actions);

    const bottom = document.createElement("div");
    bottom.className = "post-item-bottom";

    const date = document.createElement("span");
    date.className = "post-item-date";
    date.textContent = formatShortTimestamp(post.updated_at);

    const badges = document.createElement("div");
    badges.className = "upload-badges";
    renderUploadBadges(post.uploads || [], badges);

    bottom.append(date, badges);
    item.append(top, bottom);
    els.postsList.appendChild(item);
  }
}

async function loadSavedPosts() {
  try {
    const list = await invoke("load_posts");
    state.posts = Array.isArray(list) ? list : [];
    renderPostsSidebar();
    renderEditorSummary();
  } catch (err) {
    appendLog(`저장된 글 목록 불러오기 실패: ${err}`);
  }
}

function mergeUpdatedPostIntoState(savedPost) {
  const idx = state.posts.findIndex((p) => p.id === savedPost.id);
  if (idx >= 0) {
    state.posts[idx] = savedPost;
  } else {
    state.posts.unshift(savedPost);
  }
  state.posts.sort((a, b) => (b.updated_at || 0) - (a.updated_at || 0));
  renderPostsSidebar();
  renderEditorSummary();
}

async function persistDraftAsPost({ id, topic, draft, images }) {
  const now = Date.now();
  const postId = id || createPostId();
  const existing = state.posts.find((p) => p.id === postId);
  const payload = {
    id: postId,
    topic: String(topic || "").trim(),
    title: String(draft.title || "").trim() || String(topic || "").trim() || "제목 없는 글",
    html: String(draft.html || ""),
    tags: parseTagsString(draft.tags),
    images: Array.isArray(images) ? [...images] : [],
    created_at: existing ? existing.created_at : now,
    updated_at: now,
    uploads: existing ? existing.uploads || [] : [],
  };
  const saved = await invoke("upsert_post", { post: payload });
  mergeUpdatedPostIntoState(saved);
  return saved;
}

async function saveActiveEditorPost({ explicit = false } = {}) {
  saveCurrentEditorToDraft();
  const draft = state.perBlogGenerate
    ? state.draftsByTarget[state.activeDraftKey]
    : state.sharedDraft;

  if (!draft || (!draft.title.trim() && !draft.html.trim())) {
    if (explicit) {
      getMotion().springShake(els.savePostBtn);
      showAlert({
        level: "warn",
        title: "저장할 글 내용이 없습니다",
        message: "제목이나 본문을 작성하거나 AI로 글을 생성한 뒤 저장해 주세요.",
      });
    }
    return null;
  }

  const targetKey = state.perBlogGenerate ? state.activeDraftKey : null;
  const existingId = targetKey ? state.postIdsByTarget[targetKey] : state.activePostId;
  const prevDirty = state.editorDirty;

  // Optimistic UI: reflect saved state immediately
  state.editorDirty = false;
  renderEditorSummary();
  if (explicit) {
    setInlineStatus(els.publishStatus, "보관함에 저장 중...");
  }

  try {
    const saved = await persistDraftAsPost({
      id: existingId,
      topic: els.topicInput.value.trim(),
      draft,
      images: getImagesForTarget(targetKey),
    });

    if (targetKey) {
      state.postIdsByTarget[targetKey] = saved.id;
    } else {
      state.activePostId = saved.id;
    }
    renderPostsSidebar();
    renderEditorSummary();
    if (explicit) {
      setInlineStatus(els.publishStatus, `보관함에 저장되었습니다: '${saved.title}'`);
      appendLog(`글 보관함 저장: "${saved.title}"`);
    }
    return saved;
  } catch (err) {
    state.editorDirty = prevDirty;
    renderEditorSummary();
    if (explicit) {
      getMotion().springShake(els.savePostBtn);
    }
    throw err;
  }
}

function scheduleAutoSave() {
  clearTimeout(state.autoSaveTimer);
  state.autoSaveTimer = setTimeout(async () => {
    const draft = state.perBlogGenerate
      ? state.draftsByTarget[state.activeDraftKey]
      : state.sharedDraft;
    const hasId = state.perBlogGenerate
      ? Boolean(state.postIdsByTarget[state.activeDraftKey])
      : Boolean(state.activePostId);
    if (hasId || isDraftReady(draft)) {
      try {
        await saveActiveEditorPost({ explicit: false });
      } catch (_) {
        // Silent background autosave failure; explicit save or publish will surface errors.
      }
    }
  }, 1200);
}

function selectSavedPost(postId) {
  const post = state.posts.find((p) => p.id === postId);
  if (!post) return;

  clearTimeout(state.autoSaveTimer);
  state.editorDirty = false;
  state.confirmDeleteId = null;
  state.perBlogGenerate = false;

  state.activePostId = post.id;
  els.topicInput.value = post.topic || "";
  state.images = Array.isArray(post.images) ? [...post.images] : [];
  renderImages();
  void ensureImageThumbnails(state.images);

  state.sharedDraft = {
    title: post.title || "",
    html: post.html || "",
    tags: Array.isArray(post.tags) ? post.tags.join(", ") : "",
    topic: (post.topic || "").trim(),
  };
  loadDraftIntoEditor(state.sharedDraft);
  renderDraftTabs();
  syncSelectionUi();
  syncActionButtonsState();
  renderPostsSidebar();

  // Progressive Disclosure: unlock all 4 steps, collapse 0..2, focus Execute step
  state.maxUnlockedStep = 3;
  state.activeStep = 3;
  setStepError(0, "");
  setStepError(1, "");
  setStepError(2, "");
  renderFunnel({ animate: true, focus: true });
  setInlineStatus(els.publishStatus, `저장된 글을 불러왔습니다: '${post.title}'`);
}

function resetForNewPost() {
  clearTimeout(state.autoSaveTimer);
  state.editorDirty = false;
  state.confirmDeleteId = null;
  state.activePostId = null;
  state.postIdsByTarget = {};
  state.perBlogGenerate = false;
  state.sharedDraft = getEmptyDraft();
  state.draftsByTarget = {};
  state.images = [];
  state.imagesByTarget = {};
  state.imageMeta = {};
  els.topicInput.value = "";
  loadDraftIntoEditor(getEmptyDraft());
  setEditorExpanded(false, { animate: false });
  renderDraftTabs();
  renderImages();
  els.resultBanner.classList.add("hidden");
  setProgress(0, "대기 중 — 주제를 입력하고 시작하기를 누르세요.", "idle");
  setInlineStatus(els.publishStatus, "");
  syncSelectionUi();
  syncActionButtonsState();
  renderPostsSidebar();

  // Reset funnel back to Step 0 ("One Thing")
  state.activeStep = 0;
  state.maxUnlockedStep = 0;
  setStepError(0, "");
  setStepError(1, "");
  setStepError(2, "");
  renderFunnel({ animate: true, focus: true });
}

async function deleteSavedPost(postId) {
  clearTimeout(state.confirmDeleteTimer);
  state.confirmDeleteId = null;

  const prevPosts = [...state.posts];
  const prevActiveId = state.activePostId;
  const prevPostIdsByTarget = { ...state.postIdsByTarget };

  // Optimistic UI: remove immediately with FLIP glide
  const applyRemoval = () => {
    state.posts = state.posts.filter((p) => p.id !== postId);
    if (state.activePostId === postId) {
      state.activePostId = null;
    }
    for (const key of Object.keys(state.postIdsByTarget)) {
      if (state.postIdsByTarget[key] === postId) {
        delete state.postIdsByTarget[key];
      }
    }
    renderPostsSidebar();
    renderEditorSummary();
  };

  getMotion().flipGroup(() => Array.from(els.postsList.children), applyRemoval, {
    preset: "snappy",
    enterOffsetY: 0,
  });
  setInlineStatus(els.publishStatus, "보관함에서 글을 삭제했습니다.");

  try {
    const remaining = await invoke("delete_post", { id: postId });
    if (Array.isArray(remaining)) {
      state.posts = remaining;
      renderPostsSidebar();
    }
  } catch (err) {
    // Rollback + shake on backend failure
    state.posts = prevPosts;
    state.activePostId = prevActiveId;
    state.postIdsByTarget = prevPostIdsByTarget;
    getMotion().flipGroup(() => Array.from(els.postsList.children), () => {
      renderPostsSidebar();
      renderEditorSummary();
    }, { preset: "snappy", enterOffsetY: 8 });
    getMotion().springShake(els.postsSidebar);
    presentParsedError(err, "글 삭제 중 오류가 발생했습니다");
  }
}

async function recordUploadForPost(postId, target, mode, result) {
  if (!postId) return;
  let account = state.auth[target.platform]?.account || null;
  if (!account && target.platform === "naver") {
    const fromUrl = extractNaverIdFromUrl(result?.url || "");
    if (fromUrl) account = fromUrl;
  }
  try {
    const updated = await invoke("record_post_upload", {
      postId,
      record: {
        platform: target.platform,
        blog_name: target.name,
        account,
        blog_url: target.blogUrl,
        post_url: result?.url || null,
        mode,
        uploaded_at: Date.now(),
      },
    });
    mergeUpdatedPostIntoState(updated);
  } catch (err) {
    appendLog(`업로드 이력 저장 실패: ${err}`);
  }
}

// ---------- Images ----------

function getImagesForTarget(targetKey) {
  return targetKey ? state.imagesByTarget[targetKey] || [] : state.images;
}

function getActiveImages() {
  return state.perBlogGenerate && state.activeDraftKey
    ? getImagesForTarget(state.activeDraftKey)
    : state.images;
}

function setActiveImages(list) {
  if (state.perBlogGenerate && state.activeDraftKey) {
    state.imagesByTarget[state.activeDraftKey] = list;
  } else {
    state.images = list;
  }
}

function isImagePathUsedAnywhere(path) {
  if (state.images.includes(path)) return true;
  return Object.values(state.imagesByTarget).some((arr) => Array.isArray(arr) && arr.includes(path));
}

function shuffleCopy(arr) {
  const out = [...arr];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

function renderImages() {
  const imgs = getActiveImages();
  getMotion().flipGroup(() => [...getFunnelFlipElements(), ...Array.from(els.imageList.children)], () => {
    els.imageList.innerHTML = "";
    if (imgs.length === 0) {
      const span = document.createElement("span");
      span.className = "muted";
      span.textContent =
        "첨부된 이미지가 없습니다. 추가하면 본문의 [[IMG:0]] 자리에 정식 이미지 블록으로 업로드됩니다.";
      els.imageList.appendChild(span);
      refreshEditorImageBlocks();
      updateFunnelSummaries();
      return;
    }

    imgs.forEach((path, idx) => {
      const chip = document.createElement("div");
      chip.className = "img-chip";

      const left = document.createElement("div");
      left.className = "img-chip-left";
      const meta = state.imageMeta[path];
      if (meta?.thumb) {
        const thumb = document.createElement("img");
        thumb.className = "img-thumb";
        thumb.src = meta.thumb;
        thumb.alt = meta.title || "";
        left.appendChild(thumb);
      }
      const tag = document.createElement("span");
      tag.className = "img-tag";
      tag.textContent = `[[IMG:${idx}]]`;
      const name = document.createElement("span");
      name.className = "img-name";
      name.title = meta?.title ? `${meta.title} (${path})` : path;
      name.textContent = meta?.title || path.split(/[\\/]/).pop() || path;
      left.append(tag, name);

      const actions = document.createElement("div");
      actions.className = "img-actions";

      if (meta?.sourceUrl) {
        const srcBtn = document.createElement("button");
        srcBtn.type = "button";
        srcBtn.className = "btn btn-ghost btn-sm";
        srcBtn.textContent = "출처";
        srcBtn.title = meta.sourceUrl;
        srcBtn.onclick = () => openExternalSafe(meta.sourceUrl);
        actions.appendChild(srcBtn);
      }

      const insertBtn = document.createElement("button");
      insertBtn.type = "button";
      insertBtn.className = "btn btn-secondary btn-sm";
      insertBtn.textContent = "본문 삽입";
      insertBtn.onclick = () => insertImageToken(idx);

      const up = document.createElement("button");
      up.type = "button";
      up.className = "btn btn-secondary btn-sm";
      up.textContent = "↑";
      up.disabled = idx === 0;
      up.onclick = () => {
        const next = [...getActiveImages()];
        [next[idx - 1], next[idx]] = [next[idx], next[idx - 1]];
        setActiveImages(next);
        renderImages();
        scheduleAutoSave();
      };

      const down = document.createElement("button");
      down.type = "button";
      down.className = "btn btn-secondary btn-sm";
      down.textContent = "↓";
      down.disabled = idx === imgs.length - 1;
      down.onclick = () => {
        const next = [...getActiveImages()];
        [next[idx + 1], next[idx]] = [next[idx], next[idx + 1]];
        setActiveImages(next);
        renderImages();
        scheduleAutoSave();
      };

      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "btn btn-secondary btn-sm";
      rm.textContent = "삭제";
      rm.onclick = () => {
        const next = [...getActiveImages()];
        next.splice(idx, 1);
        setActiveImages(next);
        if (!isImagePathUsedAnywhere(path)) {
          delete state.imageMeta[path];
        }
        renderImages();
        scheduleAutoSave();
      };

      actions.append(insertBtn, up, down, rm);
      chip.append(left, actions);
      els.imageList.appendChild(chip);
    });
    refreshEditorImageBlocks();
    updateFunnelSummaries();
  }, { preset: "snappy", enterOffsetY: 10 });
}

function clearAutoFetchedImages(targetKey = null) {
  const filterNonAuto = (list) => list.filter((p) => !state.imageMeta[p]?.auto);
  let changed = false;

  if (targetKey === "*") {
    const nextShared = filterNonAuto(state.images);
    if (nextShared.length !== state.images.length) {
      state.images = nextShared;
      changed = true;
    }
    for (const key of Object.keys(state.imagesByTarget)) {
      const prev = state.imagesByTarget[key] || [];
      const next = filterNonAuto(prev);
      if (next.length !== prev.length) {
        state.imagesByTarget[key] = next;
        changed = true;
      }
    }
  } else if (targetKey) {
    const prev = getImagesForTarget(targetKey);
    const next = filterNonAuto(prev);
    if (next.length !== prev.length) {
      state.imagesByTarget[targetKey] = next;
      changed = true;
    }
  } else {
    const next = filterNonAuto(state.images);
    if (next.length !== state.images.length) {
      state.images = next;
      changed = true;
    }
  }

  for (const p of Object.keys(state.imageMeta)) {
    if (state.imageMeta[p]?.auto && !isImagePathUsedAnywhere(p)) {
      delete state.imageMeta[p];
    }
  }
  if (changed) {
    renderImages();
  }
}

function saveFetchedImageMeta(items) {
  const paths = [];
  for (const item of items || []) {
    if (!item?.path) continue;
    paths.push(item.path);
    state.imageMeta[item.path] = {
      thumb: item.thumb_data_url || "",
      title: item.title || "",
      sourceUrl: item.source_url || null,
      auto: true,
    };
  }
  return paths;
}

async function fetchRelevantImagesForTopic(query, count, { silentOnEmpty = false } = {}) {
  try {
    const items = await invoke("fetch_web_images", { query, count });
    const paths = saveFetchedImageMeta(items);
    const next = [...getActiveImages()];
    let added = 0;
    for (const p of paths) {
      if (!next.includes(p)) {
        next.push(p);
        added += 1;
      }
    }
    setActiveImages(next);
    renderImages();
    return added;
  } catch (err) {
    const parsed = parseAppError(err);
    if (parsed.code === "CANCELLED" || state.cancelRequested) {
      throw err;
    }
    if (silentOnEmpty) {
      appendLog(`자동 이미지 수집 건너뜀: ${parsed.friendly}`);
      return 0;
    }
    presentParsedError(err, "이미지 자동 찾기 실패");
    return 0;
  }
}

async function fetchImagePoolForTargets(query, targets, perTargetCount, { silentOnEmpty = true } = {}) {
  const needTargets = (targets || []).filter((t) => getImagesForTarget(t.key).length === 0);
  if (needTargets.length === 0) return 0;

  const poolSize = Math.min(20, Math.max(1, needTargets.length * perTargetCount));
  try {
    const items = await invoke("fetch_web_images", { query, count: poolSize });
    const pool = shuffleCopy(saveFetchedImageMeta(items));
    if (pool.length === 0) return 0;

    for (let i = 0; i < needTargets.length; i++) {
      const target = needTargets[i];
      let slice;
      if (pool.length >= needTargets.length * perTargetCount) {
        const start = i * perTargetCount;
        slice = pool.slice(start, start + perTargetCount);
      } else {
        slice = [];
        const take = Math.min(perTargetCount, pool.length);
        for (let k = 0; k < take; k++) {
          slice.push(pool[(i * perTargetCount + k) % pool.length]);
        }
      }
      state.imagesByTarget[target.key] = slice;
    }
    renderImages();
    return pool.length;
  } catch (err) {
    const parsed = parseAppError(err);
    if (parsed.code === "CANCELLED" || state.cancelRequested) {
      throw err;
    }
    if (silentOnEmpty) {
      appendLog(`이미지 풀 자동 수집 건너뜀: ${parsed.friendly}`);
      return 0;
    }
    presentParsedError(err, "이미지 풀 수집 실패");
    return 0;
  }
}

// ---------- AI Generation & One-Click Execution ----------

function buildTargetInstructions(target, idx, total, prevTitles) {
  const pref = target ? getTargetPref(target.key) : null;
  const matchedPreset = pref?.presetId ? state.presets.find((p) => p.id === pref.presetId) : null;
  const base = matchedPreset ? matchedPreset.text.trim() : els.instructionsInput.value.trim();

  if (!target || !state.perBlogGenerate) {
    return base || null;
  }

  const lines = [];
  if (base) lines.push(base);
  lines.push(`[대상 블로그: ${target.platformLabel} - ${target.name}]`);
  if (total > 1) {
    let uniqueNote = `총 ${total}개 블로그 중 ${idx + 1}번째 글입니다. 검색 중복문서 방지를 위해 다른 블로그와 제목, 도입부, 소제목 구성, 문장 표현을 완전히 새롭게 작성해 주세요.`;
    if (prevTitles.length > 0) {
      uniqueNote += ` 이미 작성된 제목(${prevTitles.map((t) => `"${t}"`).join(", ")})과 겹치지 않는 새로운 제목으로 작성하세요.`;
    }
    lines.push(uniqueNote);
  }
  return lines.join("\n\n");
}

async function generateForTarget(target, topic, model, idx, total, prevTitles) {
  const instructions = buildTargetInstructions(target, idx, total, prevTitles);
  const targetImages = target ? getImagesForTarget(target.key) : state.images;
  const res = await invoke("generate_post", {
    req: {
      topic,
      instructions,
      image_paths: targetImages,
      model: model || null,
    },
  });
  const draft = {
    title: res.title,
    html: res.html,
    tags: (res.tags || []).join(", "),
    topic: topic.trim(),
  };

  if (target) {
    const prevDraft = state.draftsByTarget[target.key];
    const isSameTopic = prevDraft && (prevDraft.topic || "").trim() === topic.trim();
    state.draftsByTarget[target.key] = draft;
    const saved = await persistDraftAsPost({
      id: isSameTopic ? state.postIdsByTarget[target.key] || null : null,
      topic,
      draft,
      images: targetImages,
    });
    state.postIdsByTarget[target.key] = saved.id;
    if (target.key === state.activeDraftKey) {
      loadDraftIntoEditor(draft);
      renderImages();
    }
    renderDraftTabs();
  } else {
    state.sharedDraft = draft;
    const saved = await persistDraftAsPost({
      id: null, // Generating a brand new single post creates a new archive entry
      topic,
      draft,
      images: targetImages,
    });
    state.activePostId = saved.id;
    state.editorDirty = false;
    loadDraftIntoEditor(draft);
  }

  return draft;
}

function setExecutionBusy(busy) {
  state.busyExecution = busy;
  els.cancelBtn.classList.toggle("hidden", !busy);
  if (busy) {
    els.cancelBtn.disabled = false;
    els.cancelBtnLabel.textContent = "중단";
  }
  els.autoFetchImagesBtn.disabled = busy || state.busyImageFetch;
  syncActionButtonsState();
}

async function requestCancelExecution() {
  if (!state.busyExecution || state.cancelRequested) return;
  state.cancelRequested = true;
  els.cancelBtn.disabled = true;
  els.cancelBtnLabel.textContent = "중단 중...";
  els.progressStage.textContent = "작업 중단 요청 중...";
  setInlineStatus(els.publishStatus, "작업을 중단하고 있습니다...");
  appendLog("사용자 요청으로 작업 중단 중...");
  try {
    await invoke("cancel_active_task");
  } catch (_) {
    // Ignore errors; local cancelRequested flag also halts subsequent steps.
  }
}

function handleCancelledUi(results = []) {
  if (results.length > 0) {
    const mode = document.querySelector('input[name="pub-mode"]:checked')?.value || "publish";
    renderPublishResults(results, mode);
  }
  const currentPct = state.progressPct || 0;
  setProgress(currentPct, "작업이 중단되었습니다.", "idle");
  setInlineStatus(els.publishStatus, "작업이 중단되었습니다.");
  appendLog("작업이 중단되었습니다.");
}

async function runGenerateOnly() {
  const topic = els.topicInput.value.trim();
  if (!topic) {
    setInlineStatus(els.publishStatus, "글 주제를 먼저 입력해 주세요.", true);
    showAlert({
      level: "warn",
      title: "글 주제를 입력해 주세요",
      message: "생성할 블로그 글의 주제를 입력한 뒤 다시 시도해 주세요.",
    });
    els.topicInput.focus();
    return;
  }

  saveCurrentEditorToDraft();
  const checked = getCheckedTargets();
  if (checked.length >= 2) {
    const scope = await askGenerationScope(checked.length, "생성");
    if (scope === "cancel") {
      els.generateOnlyBtn.focus();
      return;
    }
    state.perBlogGenerate = scope === "per_blog";
    if (state.perBlogGenerate && !checked.some((t) => t.key === state.activeDraftKey)) {
      state.activeDraftKey = checked[0]?.key || "";
    }
  } else {
    state.perBlogGenerate = false;
  }
  renderDraftTabs();

  clearAlert();
  state.cancelRequested = false;
  const model = els.modelInput.value.trim() || null;
  let elapsed = 0;
  let stageLabel = "Antigravity CLI로 글 생성 중";
  setProgress(12, `${stageLabel}... (0초)`, "running");
  setInlineStatus(els.publishStatus, "글 생성 중...");

  const timer = setInterval(() => {
    elapsed += 1;
    if (!state.cancelRequested) {
      els.progressStage.textContent = `${stageLabel}... (${elapsed}초)`;
    }
  }, 1000);

  try {
    setExecutionBusy(true);
    clearAutoFetchedImages("*");
    if (state.autoImageEnabled) {
      if (state.perBlogGenerate) {
        stageLabel = "관련 외부 이미지 풀 검색 중";
        setProgress(6, `${stageLabel}...`, "running");
        appendLog(`외부 이미지 풀 자동 검색 시작: "${topic}" (블로그 ${checked.length}개 × ${state.autoImageCount}장)`);
        const poolCount = await fetchImagePoolForTargets(topic, checked, state.autoImageCount, { silentOnEmpty: true });
        if (state.cancelRequested) {
          handleCancelledUi();
          return;
        }
        if (poolCount > 0) {
          appendLog(`관련 외부 이미지 ${poolCount}장 풀 수집 및 블로그별 랜덤 분배 완료`);
        }
      } else if (state.images.length === 0) {
        stageLabel = "관련 외부 이미지 검색 중";
        setProgress(6, `${stageLabel}...`, "running");
        appendLog(`외부 이미지 자동 검색 시작: "${topic}" (${state.autoImageCount}장)`);
        const added = await fetchRelevantImagesForTopic(topic, state.autoImageCount, { silentOnEmpty: true });
        if (state.cancelRequested) {
          handleCancelledUi();
          return;
        }
        if (added > 0) {
          appendLog(`관련 외부 이미지 ${added}장 자동 첨부 완료`);
        }
      }
    }
    if (!state.perBlogGenerate) {
      appendLog(`Antigravity CLI 글 생성 시작: "${topic}"`);
      const draft = await generateForTarget(null, topic, model, 0, 1, []);
      if (state.cancelRequested) {
        handleCancelledUi();
        return;
      }
      setProgress(100, `글 생성 및 저장 완료: "${draft.title}"`, "done");
      setInlineStatus(els.publishStatus, "글 생성 완료! '더보기'로 확인하거나 '시작하기'로 포스팅하세요.");
      appendLog(`글 생성 완료: "${draft.title}"`);
    } else {
      const prevTitles = [];
      for (let i = 0; i < checked.length; i++) {
        if (state.cancelRequested) {
          handleCancelledUi();
          return;
        }
        const target = checked[i];
        stageLabel = `(${i + 1}/${checked.length}) '${target.name}' 글 생성 중`;
        const pct = Math.round(10 + (i / checked.length) * 85);
        setProgress(pct, `${stageLabel}... (${elapsed}초)`, "running");
        appendLog(`[${i + 1}/${checked.length}] [${target.platformLabel} · ${target.name}] 새 글 생성 시작`);
        const draft = await generateForTarget(target, topic, model, i, checked.length, prevTitles);
        prevTitles.push(draft.title);
        appendLog(`[${target.platformLabel} · ${target.name}] 생성 완료: "${draft.title}"`);
      }
      if (!checked.some((t) => t.key === state.activeDraftKey)) {
        state.activeDraftKey = checked[0].key;
      }
      loadDraftIntoEditor(state.draftsByTarget[state.activeDraftKey]);
      renderImages();
      renderDraftTabs();
      setProgress(100, `총 ${checked.length}개 블로그별 새 글 생성 및 저장 완료`, "done");
      setInlineStatus(els.publishStatus, `총 ${checked.length}개 글 생성 완료! '시작하기'를 눌러 포스팅하세요.`);
    }
  } catch (err) {
    const parsed = parseAppError(err);
    if (parsed.code === "CANCELLED" || state.cancelRequested) {
      handleCancelledUi();
    } else {
      presentParsedError(err, "글 생성 중 오류가 발생했습니다");
      setProgress(0, `생성 실패: ${parsed.friendly}`, "error");
      setInlineStatus(els.publishStatus, parsed.friendly, true);
      appendLog(`글 생성 실패: ${parsed.friendly}${parsed.detail ? ` (${parsed.detail})` : ""}`);
    }
  } finally {
    clearInterval(timer);
    state.cancelRequested = false;
    setExecutionBusy(false);
  }
}

function renderPublishResults(results, mode = "publish") {
  els.resultList.innerHTML = "";
  const hasErr = results.some((r) => !r.ok);
  els.resultBanner.classList.toggle("has-err", hasErr);

  for (const item of results) {
    const row = document.createElement("div");
    row.className = `result-item${item.ok ? "" : " is-err"}`;

    const msg = document.createElement("span");
    const targetName = `[${item.target.platformLabel} · ${item.target.name}]`;
    if (item.ok) {
      msg.textContent = `${targetName} ${item.result.message} (이미지 ${item.result.images_uploaded}장)`;
      row.appendChild(msg);
      if (item.result.url) {
        const urlRow = document.createElement("div");
        urlRow.className = "result-url-row";
        const code = document.createElement("code");
        code.textContent = item.result.url;
        const urlActions = document.createElement("div");
        urlActions.className = "result-url-actions";

        const openBtn = document.createElement("button");
        openBtn.type = "button";
        openBtn.className = "btn btn-primary btn-sm";
        openBtn.textContent = mode === "draft" || isEditorOrAdminUrl(item.result.url) ? "전용 Chrome에서 열기" : "글 열기";
        openBtn.onclick = () => openPostUrlSmart(item.result.url, mode);

        const copyBtn = document.createElement("button");
        copyBtn.type = "button";
        copyBtn.className = "btn btn-secondary btn-sm";
        copyBtn.textContent = "URL 복사";
        copyBtn.onclick = () => {
          navigator.clipboard.writeText(item.result.url);
          copyBtn.textContent = "복사됨";
          setTimeout(() => (copyBtn.textContent = "URL 복사"), 1200);
        };
        urlActions.append(openBtn, copyBtn);
        urlRow.append(code, urlActions);
        row.appendChild(urlRow);
      }
    } else {
      msg.textContent = `${targetName} 실패 — ${item.parsed.friendly}`;
      row.appendChild(msg);
    }
    els.resultList.appendChild(row);
  }
  els.resultBanner.classList.remove("hidden");
}

function askStartChoice({ currentTitle, topic, topicChanged }) {
  return new Promise((resolve) => {
    const safeTitle = currentTitle || "제목 없는 글";
    if (topicChanged) {
      els.startChoiceDesc.textContent =
        `현재 에디터 글: "${safeTitle}"\n새로 입력한 주제: "${topic}"\n\n새 주제로 글을 새로 생성할지, 기존 글을 수정하거나 그대로 포스팅할지 선택해 주세요.`;
    } else {
      els.startChoiceDesc.textContent =
        `현재 에디터 글: "${safeTitle}"\n\n이 글을 수정하거나 그대로 포스팅할지, 아니면 새 글을 새로 생성할지 선택해 주세요.`;
    }

    els.choiceNewPostBtn.className = `btn ${topicChanged ? "btn-primary" : "btn-secondary"}`;
    els.choicePublishExistingBtn.className = `btn ${topicChanged ? "btn-secondary" : "btn-primary"}`;

    els.startChoiceModal.classList.remove("hidden");
    const card = els.startChoiceModal.querySelector(".modal-card");
    getMotion().springAnimate(card, {
      fromTransform: "translate3d(0px, 16px, 0px) scale(0.95)",
      toTransform: "translate3d(0px, 0px, 0px) scale(1)",
      fromOpacity: 0,
      toOpacity: 1,
      preset: "pop",
    });
    (topicChanged ? els.choiceNewPostBtn : els.choicePublishExistingBtn).focus();

    const finish = (choice) => {
      els.choiceNewPostBtn.removeEventListener("click", onNew);
      els.choicePublishExistingBtn.removeEventListener("click", onPublish);
      els.choiceEditExistingBtn.removeEventListener("click", onEdit);
      els.startChoiceCloseBtn.removeEventListener("click", onCancel);
      els.startChoiceModal.removeEventListener("click", onBackdrop);
      document.removeEventListener("keydown", onKeyDown);
      getMotion().animateExit(card, () => {
        els.startChoiceModal.classList.add("hidden");
        resolve(choice);
      }, { offsetY: 10 });
    };

    const onNew = () => finish("new");
    const onPublish = () => finish("publish");
    const onEdit = () => finish("edit");
    const onCancel = () => finish("cancel");
    const onBackdrop = (e) => {
      if (e.target === els.startChoiceModal) finish("cancel");
    };
    const onKeyDown = (e) => {
      if (e.key === "Escape") finish("cancel");
    };

    els.choiceNewPostBtn.addEventListener("click", onNew);
    els.choicePublishExistingBtn.addEventListener("click", onPublish);
    els.choiceEditExistingBtn.addEventListener("click", onEdit);
    els.startChoiceCloseBtn.addEventListener("click", onCancel);
    els.startChoiceModal.addEventListener("click", onBackdrop);
    document.addEventListener("keydown", onKeyDown);
  });
}

function askGenerationScope(checkedCount, actionLabel = "포스팅") {
  return new Promise((resolve) => {
    els.genScopeDesc.textContent =
      `체크된 블로그가 ${checkedCount}개입니다.\n블로그마다 중복되지 않는 새 글과 랜덤 이미지를 각각 생성할지, 같은 글 1개로 모두 진행할지 선택해 주세요.`;
    els.scopeSharedBtn.textContent =
      actionLabel === "생성" ? "공통 글 1개만 생성" : "같은 글 1개로 모두 포스팅";

    els.genScopeModal.classList.remove("hidden");
    const card = els.genScopeModal.querySelector(".modal-card");
    getMotion().springAnimate(card, {
      fromTransform: "translate3d(0px, 16px, 0px) scale(0.95)",
      toTransform: "translate3d(0px, 0px, 0px) scale(1)",
      fromOpacity: 0,
      toOpacity: 1,
      preset: "pop",
    });
    els.scopePerBlogBtn.focus();

    const finish = (choice) => {
      els.scopePerBlogBtn.removeEventListener("click", onPerBlog);
      els.scopeSharedBtn.removeEventListener("click", onShared);
      els.genScopeCloseBtn.removeEventListener("click", onCancel);
      els.genScopeModal.removeEventListener("click", onBackdrop);
      document.removeEventListener("keydown", onKeyDown);
      getMotion().animateExit(card, () => {
        els.genScopeModal.classList.add("hidden");
        resolve(choice);
      }, { offsetY: 10 });
    };

    const onPerBlog = () => finish("per_blog");
    const onShared = () => finish("shared");
    const onCancel = () => finish("cancel");
    const onBackdrop = (e) => {
      if (e.target === els.genScopeModal) finish("cancel");
    };
    const onKeyDown = (e) => {
      if (e.key === "Escape") finish("cancel");
    };

    els.scopePerBlogBtn.addEventListener("click", onPerBlog);
    els.scopeSharedBtn.addEventListener("click", onShared);
    els.genScopeCloseBtn.addEventListener("click", onCancel);
    els.genScopeModal.addEventListener("click", onBackdrop);
    document.addEventListener("keydown", onKeyDown);
  });
}

async function runStartPipeline() {
  saveCurrentEditorToDraft();
  const checked = getCheckedTargets();
  if (checked.length === 0) {
    setInlineStatus(els.publishStatus, "2단계(발행 블로그)에서 포스팅할 블로그를 1개 이상 선택해 주세요.", true);
    openFunnelStep(1);
    setStepError(1, "포스팅할 블로그를 1개 이상 선택해 주세요.");
    getMotion().springShake(els.platformAccountsList);
    return;
  }

  clearAlert();
  state.cancelRequested = false;
  const topic = els.topicInput.value.trim();
  const model = els.modelInput.value.trim() || null;
  const aiReady = Boolean(state.aiAuthOk && state.env?.ai_cli?.installed);

  const hasExistingDraft = state.perBlogGenerate
    ? checked.some((t) => isDraftReady(state.draftsByTarget[t.key]))
    : isDraftReady(state.sharedDraft);

  let forceNew = false;
  if (hasExistingDraft) {
    const firstReadyDraft = state.perBlogGenerate
      ? checked.map((t) => state.draftsByTarget[t.key]).find((d) => isDraftReady(d))
      : state.sharedDraft;
    const currentTitle = firstReadyDraft?.title || "";
    const topicChanged = Boolean(
      topic &&
        (!state.perBlogGenerate
          ? !isDraftCurrentForTopic(state.sharedDraft, topic)
          : checked.some((t) => !isDraftCurrentForTopic(state.draftsByTarget[t.key], topic)))
    );

    const choice = await askStartChoice({ currentTitle, topic, topicChanged });
    if (choice === "cancel") {
      els.startBtn.focus();
      return;
    }
    if (choice === "edit") {
      setEditorExpanded(true);
      els.editorCard.scrollIntoView({ behavior: "smooth", block: "start" });
      els.postTitle.focus();
      return;
    }
    forceNew = choice === "new";
  }

  if (!hasExistingDraft || forceNew) {
    if (checked.length >= 2) {
      const scope = await askGenerationScope(checked.length, "포스팅");
      if (scope === "cancel") {
        els.startBtn.focus();
        return;
      }
      state.perBlogGenerate = scope === "per_blog";
      if (state.perBlogGenerate && !checked.some((t) => t.key === state.activeDraftKey)) {
        state.activeDraftKey = checked[0]?.key || "";
      }
    } else {
      state.perBlogGenerate = false;
    }
    renderDraftTabs();
  }

  const singleNeedsGen = !state.perBlogGenerate && (forceNew || !isDraftReady(state.sharedDraft));
  const missingTargets = state.perBlogGenerate
    ? forceNew
      ? [...checked]
      : checked.filter((t) => !isDraftReady(state.draftsByTarget[t.key]))
    : [];

  if (!state.perBlogGenerate) {
    if (singleNeedsGen) {
      if (!topic) {
        setInlineStatus(els.publishStatus, "글 주제를 입력하거나 '더보기'에서 직접 글을 작성해 주세요.", true);
        showAlert({
          level: "warn",
          title: "글 주제가 필요합니다",
          message: "주제를 입력하면 AI가 글을 생성해 바로 포스팅합니다. 직접 작성하려면 아래 '더보기'를 펼쳐 주세요.",
        });
        els.topicInput.focus();
        return;
      }
      if (!aiReady) {
        presentParsedError("AI_AUTH_REQUIRED|Antigravity CLI 로그인이 필요합니다.", "글 생성 불가");
        return;
      }
    }
  } else if (missingTargets.length > 0 && (!topic || !aiReady)) {
    setInlineStatus(els.publishStatus, "주제를 입력하거나 Antigravity CLI 로그인을 확인해 주세요.", true);
    showAlert({
      level: "warn",
      title: "블로그별 글 생성을 위해 주제와 AI 로그인이 필요합니다",
      message: "글 주제를 입력하면 체크된 블로그마다 중복 없는 글을 자동 생성한 뒤 순차 포스팅합니다.",
    });
    return;
  }

  const mode = document.querySelector('input[name="pub-mode"]:checked').value;
  const visibility = document.querySelector('input[name="visibility"]:checked').value;

  els.resultBanner.classList.add("hidden");
  setExecutionBusy(true);
  const results = [];
  let genTimer = null;

  try {
    const topicChangedForRun = Boolean(
      topic &&
        (!state.perBlogGenerate
          ? !isDraftCurrentForTopic(state.sharedDraft, topic)
          : checked.some((t) => !isDraftCurrentForTopic(state.draftsByTarget[t.key], topic)))
    );
    if ((singleNeedsGen || missingTargets.length > 0) && (forceNew || topicChangedForRun)) {
      clearAutoFetchedImages("*");
    }
    if ((singleNeedsGen || missingTargets.length > 0) && state.autoImageEnabled && topic) {
      if (state.perBlogGenerate && missingTargets.some((t) => getImagesForTarget(t.key).length === 0)) {
        setProgress(6, "관련 외부 이미지 풀 검색 및 다운로드 중...", "running");
        setInlineStatus(els.publishStatus, "관련 이미지 풀 찾는 중...");
        appendLog(`외부 이미지 풀 자동 검색 시작: "${topic}" (블로그 ${missingTargets.length}개 × ${state.autoImageCount}장)`);
        const poolCount = await fetchImagePoolForTargets(topic, missingTargets, state.autoImageCount, { silentOnEmpty: true });
        if (state.cancelRequested) {
          handleCancelledUi(results);
          return;
        }
        if (poolCount > 0) {
          appendLog(`관련 외부 이미지 ${poolCount}장 풀 수집 및 블로그별 랜덤 분배 완료`);
        }
      } else if (!state.perBlogGenerate && state.images.length === 0) {
        setProgress(6, "관련 외부 이미지 검색 및 다운로드 중...", "running");
        setInlineStatus(els.publishStatus, "관련 이미지 찾는 중...");
        appendLog(`외부 이미지 자동 검색 시작: "${topic}" (${state.autoImageCount}장)`);
        const added = await fetchRelevantImagesForTopic(topic, state.autoImageCount, { silentOnEmpty: true });
        if (state.cancelRequested) {
          handleCancelledUi(results);
          return;
        }
        if (added > 0) {
          appendLog(`관련 외부 이미지 ${added}장 자동 첨부 완료`);
        }
      }
    }

    // Stage 1: Generate new or missing drafts
    if (singleNeedsGen) {
      let elapsed = 0;
      setProgress(12, "1단계: Antigravity CLI로 글 생성 중... (0초)", "running");
      setInlineStatus(els.publishStatus, "AI 글 생성 중...");
      genTimer = setInterval(() => {
        elapsed += 1;
        if (!state.cancelRequested) {
          els.progressStage.textContent = `1단계: Antigravity CLI로 글 생성 중... (${elapsed}초)`;
        }
      }, 1000);
      appendLog(`Antigravity CLI 글 생성 시작: "${topic}"`);
      const draft = await generateForTarget(null, topic, model, 0, 1, []);
      clearInterval(genTimer);
      genTimer = null;
      if (state.cancelRequested) {
        handleCancelledUi(results);
        return;
      }
      appendLog(`글 생성 및 보관함 저장 완료: "${draft.title}"`);
      setProgress(45, `1단계 완료 ("${draft.title}") — 포스팅 준비 중...`, "running");
    } else if (!state.perBlogGenerate) {
      // Ensure manual or edited post is saved so upload history attaches to it
      await saveActiveEditorPost({ explicit: false });
      setProgress(15, "보관함 저장 확인 — 포스팅 준비 중...", "running");
    } else {
      const missingSet = new Set(missingTargets.map((t) => t.key));
      if (forceNew) {
        for (const t of missingTargets) {
          state.postIdsByTarget[t.key] = null;
        }
      }
      const existingTitles = checked
        .filter((t) => !missingSet.has(t.key))
        .map((t) => state.draftsByTarget[t.key]?.title)
        .filter(Boolean);
      if (missingTargets.length > 0) {
        let elapsed = 0;
        let stepTxt = "";
        genTimer = setInterval(() => {
          elapsed += 1;
          if (stepTxt && !state.cancelRequested) {
            els.progressStage.textContent = `${stepTxt} (${elapsed}초)`;
          }
        }, 1000);
        for (let i = 0; i < missingTargets.length; i++) {
          if (state.cancelRequested) {
            clearInterval(genTimer);
            genTimer = null;
            handleCancelledUi(results);
            return;
          }
          const target = missingTargets[i];
          const idxInAll = checked.indexOf(target);
          stepTxt = `1단계 (${i + 1}/${missingTargets.length}): '${target.name}' 새 글 생성 중...`;
          const pct = Math.round(10 + (i / missingTargets.length) * 35);
          setProgress(pct, `${stepTxt} (${elapsed}초)`, "running");
          appendLog(`[${target.platformLabel} · ${target.name}] 새 글 생성 시작: "${topic}"`);
          const draft = await generateForTarget(target, topic, model, idxInAll, checked.length, existingTitles);
          existingTitles.push(draft.title);
          appendLog(`[${target.platformLabel} · ${target.name}] 생성 완료: "${draft.title}"`);
        }
        clearInterval(genTimer);
        genTimer = null;
      }
      // Save any dirty per-blog edits before publishing
      for (const target of checked) {
        if (!state.postIdsByTarget[target.key] && isDraftReady(state.draftsByTarget[target.key])) {
          const saved = await persistDraftAsPost({
            id: null,
            topic,
            draft: state.draftsByTarget[target.key],
            images: getImagesForTarget(target.key),
          });
          state.postIdsByTarget[target.key] = saved.id;
        }
      }
    }

    if (state.cancelRequested) {
      handleCancelledUi(results);
      return;
    }

    // Stage 2: Publish sequentially across checked targets
    const publishStartPct = 50;
    const publishSpan = 48;
    appendLog(`총 ${checked.length}개 블로그 순차 포스팅 시작 (${mode === "draft" ? "임시저장" : "바로 발행"})`);

    for (let i = 0; i < checked.length; i++) {
      if (state.cancelRequested) {
        handleCancelledUi(results);
        return;
      }
      const target = checked[i];
      const pref = getTargetPref(target.key);
      const draft = state.perBlogGenerate ? state.draftsByTarget[target.key] : state.sharedDraft;
      const tags = parseTagsString(draft.tags);

      const basePct = publishStartPct + (i / checked.length) * publishSpan;
      const itemSpan = publishSpan / checked.length;
      state.progressRange = { base: basePct, span: itemSpan };

      state.activePublishPrefix = `[${target.platformLabel} · ${target.name}] `;
      setProgress(basePct, `(${i + 1}/${checked.length}) '${target.name}' 포스팅 진행 중...`, "running");
      setInlineStatus(els.publishStatus, `(${i + 1}/${checked.length}) '${target.name}' 포스팅 진행 중...`);
      appendLog(`${state.activePublishPrefix}포스팅 시작`);

      try {
        const result = await invoke("publish_post", {
          platform: target.platform,
          post: {
            title: draft.title,
            html: draft.html,
            images: state.perBlogGenerate ? getImagesForTarget(target.key) : state.images,
            tags,
          },
          options: {
            mode,
            category: pref.category || null,
            visibility,
            blog_url: target.blogUrl,
          },
        });
        results.push({ target, ok: true, result });
        appendLog(`${state.activePublishPrefix}완료: ${result.message}`);

        const postIdForUpload = state.perBlogGenerate
          ? state.postIdsByTarget[target.key]
          : state.activePostId;
        await recordUploadForPost(postIdForUpload, target, mode, result);
      } catch (err) {
        const parsed = parseAppError(err);
        if (parsed.code === "CANCELLED" || state.cancelRequested) {
          handleCancelledUi(results);
          return;
        }
        if (parsed.code === "NAVER_LOGIN_REQUIRED" || parsed.code === "PLATFORM_LOGIN_REQUIRED") {
          state.auth[target.platform].status = "warn";
          renderPlatformList();
        }
        results.push({ target, ok: false, rawErr: err, parsed });
        appendLog(`${state.activePublishPrefix}실패: ${parsed.friendly}${parsed.detail ? ` (${parsed.detail})` : ""}`);
      }
    }

    renderPublishResults(results, mode);
    const okCount = results.filter((r) => r.ok).length;
    const firstFail = results.find((r) => !r.ok);
    if (!firstFail) {
      setProgress(100, `모든 작업 완료! (${okCount}/${results.length}개 블로그 성공)`, "done");
      setInlineStatus(els.publishStatus, `완료! (${okCount}/${results.length} 성공)`);
    } else {
      setProgress(100, `작업 종료: 성공 ${okCount}건 / 실패 ${results.length - okCount}건`, "error");
      setInlineStatus(els.publishStatus, `성공 ${okCount}건 / 실패 ${results.length - okCount}건`, true);
      presentParsedError(
        firstFail.rawErr,
        `[${firstFail.target.platformLabel} · ${firstFail.target.name}] 포스팅 오류`,
        firstFail.target.platform
      );
    }
  } catch (err) {
    const parsed = parseAppError(err);
    if (parsed.code === "CANCELLED" || state.cancelRequested) {
      handleCancelledUi(results);
    } else {
      presentParsedError(err, "포스팅 준비 중 오류가 발생했습니다");
      setProgress(0, `오류: ${parsed.friendly}`, "error");
      setInlineStatus(els.publishStatus, parsed.friendly, true);
      appendLog(`포스팅 준비 실패: ${parsed.friendly}${parsed.detail ? ` (${parsed.detail})` : ""}`);
    }
  } finally {
    if (genTimer) clearInterval(genTimer);
    state.cancelRequested = false;
    state.activePublishPrefix = "";
    state.progressRange = { base: 0, span: 0 };
    setExecutionBusy(false);
  }
}

// ---------- WYSIWYG Editor ----------

const IMG_MARKER_EXACT_RE = /^\[\[IMG:?\s*(\d+)\]\]$/i;
const IMG_MARKER_GLOBAL_RE = /\[\[IMG:?\s*(\d+)\]\]/gi;

function createEditorImageBlock(idx) {
  const fig = document.createElement("figure");
  fig.className = "editor-img-block";
  fig.contentEditable = "false";
  fig.dataset.imgIndex = String(idx);

  const path = getActiveImages()[idx];
  const meta = path ? state.imageMeta[path] : null;
  if (meta?.thumb) {
    const img = document.createElement("img");
    img.className = "editor-img-preview";
    img.src = meta.thumb;
    img.alt = meta.title || "";
    img.draggable = false;
    fig.appendChild(img);
  } else {
    const missing = document.createElement("div");
    missing.className = "editor-img-missing";
    missing.textContent = path
      ? `[[IMG:${idx}]] 미리보기를 불러오는 중...`
      : `[[IMG:${idx}]] 연결된 첨부 이미지가 없습니다.`;
    fig.appendChild(missing);
  }

  const caption = document.createElement("figcaption");
  caption.className = "editor-img-caption";
  const label = meta?.title || (path ? path.split(/[\\/]/).pop() : "첨부 없음");
  caption.textContent = `[[IMG:${idx}]] · ${label}`;
  fig.appendChild(caption);
  return fig;
}

function refreshEditorImageBlocks() {
  els.postEditor.querySelectorAll("figure.editor-img-block[data-img-index]").forEach((fig) => {
    const idx = parseInt(fig.dataset.imgIndex || "", 10);
    if (Number.isFinite(idx)) {
      fig.replaceWith(createEditorImageBlock(idx));
    }
  });
}

async function ensureImageThumbnails(paths) {
  const pending = (paths || []).filter((p) => p && !state.imageMeta[p]?.thumb);
  if (pending.length === 0) return;

  let updated = false;
  await Promise.allSettled(
    pending.map(async (path) => {
      try {
        const thumb = await invoke("read_image_thumbnail", { path });
        if (thumb) {
          state.imageMeta[path] = { ...(state.imageMeta[path] || {}), thumb };
          updated = true;
        }
      } catch (_) {
        // Skip thumbnail if file is missing or unreadable; upload will still report file errors.
      }
    })
  );
  if (updated) {
    renderImages();
    refreshEditorImageBlocks();
  }
}

function replaceMarkerNodesWithBlocks(rootEl) {
  rootEl.querySelectorAll("p, div").forEach((block) => {
    if (block.querySelector("img, hr, figure")) return;
    const text = (block.textContent || "").replace(/\u200B/g, "").trim();
    const match = text.match(IMG_MARKER_EXACT_RE);
    if (match) {
      block.replaceWith(createEditorImageBlock(parseInt(match[1], 10)));
    }
  });

  const walker = document.createTreeWalker(rootEl, NodeFilter.SHOW_TEXT);
  const textNodes = [];
  let curr;
  while ((curr = walker.nextNode())) {
    if (curr.parentElement?.closest("figure.editor-img-block")) continue;
    IMG_MARKER_GLOBAL_RE.lastIndex = 0;
    if (IMG_MARKER_GLOBAL_RE.test(curr.nodeValue || "")) {
      textNodes.push(curr);
    }
  }

  for (const node of textNodes) {
    const val = node.nodeValue || "";
    const frag = document.createDocumentFragment();
    let lastIdx = 0;
    IMG_MARKER_GLOBAL_RE.lastIndex = 0;
    let m;
    while ((m = IMG_MARKER_GLOBAL_RE.exec(val)) !== null) {
      if (m.index > lastIdx) {
        frag.appendChild(document.createTextNode(val.slice(lastIdx, m.index)));
      }
      frag.appendChild(createEditorImageBlock(parseInt(m[1], 10)));
      lastIdx = m.index + m[0].length;
    }
    if (lastIdx < val.length) {
      frag.appendChild(document.createTextNode(val.slice(lastIdx)));
    }
    node.replaceWith(frag);
  }
}

function setEditorHtml(html) {
  els.postEditor.innerHTML = (html || "").trim();
  replaceMarkerNodesWithBlocks(els.postEditor);
  normalizeEmptyEditor();
  updateToolbarState();
  void ensureImageThumbnails(getActiveImages());
}

function getEditorHtml() {
  const clone = els.postEditor.cloneNode(true);
  clone.querySelectorAll("figure.editor-img-block[data-img-index]").forEach((fig) => {
    const idx = parseInt(fig.dataset.imgIndex || "", 10);
    const p = document.createElement("p");
    p.textContent = Number.isFinite(idx) ? `[[IMG:${idx}]]` : "";
    fig.replaceWith(p);
  });
  clone.querySelectorAll("div").forEach((div) => {
    const p = document.createElement("p");
    while (div.firstChild) {
      p.appendChild(div.firstChild);
    }
    div.replaceWith(p);
  });
  const text = (clone.textContent || "").replace(/\u200B/g, "").trim();
  const hasMedia = clone.querySelector("img, hr") !== null;
  if (!text && !hasMedia) {
    return "";
  }
  return clone.innerHTML.trim();
}

function normalizeEmptyEditor() {
  const text = (els.postEditor.textContent || "").trim();
  const hasMedia = els.postEditor.querySelector("img, hr, figure.editor-img-block") !== null;
  if (!text && !hasMedia && els.postEditor.innerHTML !== "") {
    els.postEditor.innerHTML = "";
  }
}

function insertImageToken(idx) {
  setEditorExpanded(true);
  const block = createEditorImageBlock(idx);
  const trailing = document.createElement("p");
  trailing.innerHTML = "<br>";

  els.postEditor.focus();
  const sel = window.getSelection();
  if (sel && sel.rangeCount > 0 && els.postEditor.contains(sel.anchorNode)) {
    const range = sel.getRangeAt(0);
    range.deleteContents();
    range.insertNode(trailing);
    range.insertNode(block);
    range.setStart(trailing, 0);
    range.collapse(true);
    sel.removeAllRanges();
    sel.addRange(range);
  } else {
    els.postEditor.appendChild(block);
    els.postEditor.appendChild(trailing);
  }
  state.editorDirty = true;
  saveCurrentEditorToDraft();
  scheduleAutoSave();
  updateToolbarState();
  const activeImg = getActiveImages()[idx];
  if (activeImg) {
    void ensureImageThumbnails([activeImg]);
  }
}

function currentBlockTag() {
  const sel = window.getSelection();
  if (!sel || !sel.anchorNode || !els.postEditor.contains(sel.anchorNode)) {
    return "";
  }
  let node =
    sel.anchorNode.nodeType === Node.ELEMENT_NODE
      ? sel.anchorNode
      : sel.anchorNode.parentElement;
  while (node && node !== els.postEditor) {
    if (["H2", "H3", "P", "BLOCKQUOTE"].includes(node.tagName)) {
      return node.tagName;
    }
    node = node.parentElement;
  }
  return "";
}

function updateToolbarState() {
  const inEditor =
    document.activeElement === els.postEditor || els.postEditor.contains(document.activeElement);
  const blockTag = currentBlockTag();
  els.editorToolbar.querySelectorAll(".tool-btn").forEach((btn) => {
    const block = btn.dataset.block;
    const cmd = btn.dataset.cmd;
    if (block) {
      btn.classList.toggle("active", inEditor && blockTag === block);
    } else if (cmd && !["insertHorizontalRule", "removeFormat"].includes(cmd)) {
      let active = false;
      try {
        active = inEditor && document.queryCommandState(cmd);
      } catch (_) {
        active = false;
      }
      btn.classList.toggle("active", active);
    }
  });
}

// ---------- Instruction Presets ----------

function renderPresetSelect() {
  els.presetSelect.innerHTML = "";
  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent =
    state.presets.length > 0 ? `프리셋 선택... (${state.presets.length}개)` : "저장된 프리셋 없음";
  els.presetSelect.appendChild(placeholder);

  for (const preset of state.presets) {
    const opt = document.createElement("option");
    opt.value = preset.id;
    opt.textContent = preset.name;
    els.presetSelect.appendChild(opt);
  }

  const stillExists = state.presets.some((p) => p.id === state.selectedPresetId);
  if (!stillExists) {
    state.selectedPresetId = "";
  }
  els.presetSelect.value = state.selectedPresetId;
  els.deletePresetBtn.disabled = !state.selectedPresetId;
  renderPlatformList();
}

async function loadInstructionPresets() {
  try {
    const list = await invoke("load_instruction_presets");
    state.presets = Array.isArray(list) ? list : [];
    renderPresetSelect();
  } catch (err) {
    appendLog(`프리셋 불러오기 실패: ${err}`);
  }
}

async function persistInstructionPresets() {
  await invoke("save_instruction_presets", { presets: state.presets });
  renderPresetSelect();
}

async function commitSavePreset() {
  const name = els.presetNameInput.value.trim();
  const text = els.instructionsInput.value.trim();
  if (!name) {
    setInlineStatus(els.publishStatus, "프리셋 이름을 입력해 주세요.", true);
    getMotion().springShake(els.presetNameInput);
    els.presetNameInput.focus();
    return;
  }
  if (!text) {
    els.presetSaveRow.classList.add("hidden");
    return;
  }

  const prevPresets = state.presets.map((p) => ({ ...p }));
  const prevSelectedId = state.selectedPresetId;

  // Optimistic UI: update preset list & close row immediately
  const existing = state.presets.find((p) => p.name === name);
  if (existing) {
    existing.text = text;
    state.selectedPresetId = existing.id;
  } else {
    const id = String(Date.now());
    state.presets.push({ id, name, text });
    state.selectedPresetId = id;
  }
  renderPresetSelect();
  els.presetSaveRow.classList.add("hidden");
  setInlineStatus(els.publishStatus, `프리셋 '${name}' 저장 완료`);

  try {
    await invoke("save_instruction_presets", { presets: state.presets });
    appendLog(`지시사항 프리셋 저장 완료: "${name}"`);
  } catch (err) {
    state.presets = prevPresets;
    state.selectedPresetId = prevSelectedId;
    renderPresetSelect();
    els.presetSaveRow.classList.remove("hidden");
    getMotion().springShake(els.presetSaveRow);
    presentParsedError(err, "프리셋 저장 중 오류가 발생했습니다");
    appendLog(`프리셋 저장 실패: ${err}`);
  }
}

// ---------- Event Bindings ----------

els.onboardingRecheckBtn.addEventListener("click", () => runEnvironmentCheck({ autoEnter: false }));
els.onboardingEnterBtn.addEventListener("click", showWorkspaceView);
els.onboardingSkipBtn.addEventListener("click", showWorkspaceView);

els.envStatusBtn.addEventListener("click", () => {
  showOnboardingView();
  runEnvironmentCheck({ autoEnter: false });
});

els.themeToggleBtn.addEventListener("click", () => {
  applyTheme(state.theme === "dark" ? "light" : "dark");
});

els.sidebarToggleBtn.addEventListener("click", () => {
  state.sidebarCollapsed = !state.sidebarCollapsed;
  applySidebarState({ animate: true });
});

els.newPostBtn.addEventListener("click", resetForNewPost);
els.postsList.addEventListener("scroll", hideBadgeTooltip);
els.postSearchInput.addEventListener("input", () => {
  state.postSearchQuery = els.postSearchInput.value;
  renderPostsSidebar();
});

els.alertCloseBtn.addEventListener("click", clearAlert);
els.checkAllLoginBtn.addEventListener("click", checkAllPlatformLogins);

els.platformTabs.addEventListener("click", (e) => {
  const tabBtn = e.target.closest(".tab-pill");
  if (!tabBtn) return;
  state.platformTab = tabBtn.dataset.platformTab || "all";
  localStorage.setItem(STORAGE_KEYS.platformTab, state.platformTab);
  getMotion().flipGroup(getFunnelFlipElements, renderPlatformList, { preset: "snappy", enterOffsetY: 8 });
});

// Funnel Navigation, Collapsed Summary Click & IME-safe Enter Keys
document.querySelectorAll("[data-open-step]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const idx = parseInt(btn.dataset.openStep || "", 10);
    if (Number.isFinite(idx)) openFunnelStep(idx);
  });
});

els.nextStepTopicBtn.addEventListener("click", () => advanceFunnelStep(0));
els.nextStepTargetsBtn.addEventListener("click", () => advanceFunnelStep(1));
els.nextStepOptionsBtn.addEventListener("click", () => advanceFunnelStep(2));

els.topicInput.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    e.preventDefault();
    advanceFunnelStep(0);
  }
});

els.funnelSteps[1]?.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter" && !e.target.closest(".manual-blog-row") && e.target.tagName !== "BUTTON") {
    e.preventDefault();
    advanceFunnelStep(1);
  }
});

els.funnelSteps[2]?.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    if (e.target.tagName === "TEXTAREA" && !(e.metaKey || e.ctrlKey)) return;
    if (e.target.id === "preset-name-input" || e.target.tagName === "BUTTON") return;
    e.preventDefault();
    advanceFunnelStep(2);
  }
});

document.querySelectorAll(".quick-topic-chip").forEach((chip) => {
  chip.addEventListener("click", () => {
    const text = chip.dataset.topic || "";
    if (!text) return;
    els.topicInput.value = text;
    setStepError(0, "");
    syncActionButtonsState();
    updateFunnelSummaries();
    els.topicInput.focus();
  });
});

els.skipToManualBtn.addEventListener("click", () => {
  state.maxUnlockedStep = 3;
  state.activeStep = 3;
  renderFunnel({ animate: true, focus: false });
  setEditorExpanded(true, { animate: true });
  getMotion().scrollAndFocus(els.editorCard, els.postTitle);
});

document.querySelectorAll('input[name="pub-mode"]').forEach((radio) => {
  radio.addEventListener("change", () => {
    const mode = document.querySelector('input[name="pub-mode"]:checked').value;
    getMotion().flipGroup(getFunnelFlipElements, () => {
      els.publishExtra.classList.toggle("hidden", mode !== "publish");
      syncSelectionUi();
    }, { preset: "snappy", enterOffsetY: 8 });
  });
});

document.querySelectorAll('input[name="visibility"]').forEach((radio) => {
  radio.addEventListener("change", syncSelectionUi);
});

els.modelInput.addEventListener("input", updateFunnelSummaries);

els.autoImageToggle.checked = state.autoImageEnabled;
els.autoImageToggle.addEventListener("change", () => {
  state.autoImageEnabled = els.autoImageToggle.checked;
  localStorage.setItem(STORAGE_KEYS.autoImageEnabled, String(state.autoImageEnabled));
  updateFunnelSummaries();
});

els.autoImageCount.value = String(state.autoImageCount);
els.autoImageCount.addEventListener("change", () => {
  const n = Math.min(5, Math.max(1, parseInt(els.autoImageCount.value, 10) || 2));
  state.autoImageCount = n;
  localStorage.setItem(STORAGE_KEYS.autoImageCount, String(n));
  updateFunnelSummaries();
});

els.autoFetchImagesBtn.addEventListener("click", async () => {
  if (state.busyImageFetch || state.busyExecution) return;
  const query = els.topicInput.value.trim() || els.postTitle.value.trim();
  if (!query) {
    setInlineStatus(els.publishStatus, "이미지를 찾으려면 먼저 글 주제나 제목을 입력해 주세요.", true);
    showAlert({
      level: "warn",
      title: "검색할 주제가 필요합니다",
      message: "글 주제 또는 제목을 입력한 뒤 '이미지 자동 찾기'를 눌러주세요.",
    });
    els.topicInput.focus();
    return;
  }

  clearAlert();
  state.busyImageFetch = true;
  const prevLabel = els.autoFetchImagesBtn.textContent;
  els.autoFetchImagesBtn.disabled = true;
  els.autoFetchImagesBtn.textContent = "찾는 중...";
  setInlineStatus(els.publishStatus, `'${query}' 관련 외부 이미지를 찾는 중...`);
  appendLog(`이미지 자동 찾기: "${query}" (${state.autoImageCount}장)`);

  try {
    const added = await fetchRelevantImagesForTopic(query, state.autoImageCount, { silentOnEmpty: false });
    if (added > 0) {
      setInlineStatus(els.publishStatus, `관련 이미지 ${added}장을 첨부했습니다.`);
      appendLog(`관련 이미지 ${added}장 첨부 완료`);
      scheduleAutoSave();
    }
  } finally {
    state.busyImageFetch = false;
    els.autoFetchImagesBtn.disabled = state.busyExecution;
    els.autoFetchImagesBtn.textContent = prevLabel;
  }
});

els.pickImagesBtn.addEventListener("click", async () => {
  try {
    const files = await invoke("pick_images");
    if (!Array.isArray(files) || files.length === 0) return;
    const next = [...getActiveImages()];
    for (const f of files) {
      if (!next.includes(f)) {
        next.push(f);
      }
    }
    setActiveImages(next);
    renderImages();
    void ensureImageThumbnails(files);
    scheduleAutoSave();
  } catch (err) {
    presentParsedError(err, "이미지 파일 선택 실패");
    appendLog(`이미지 선택 실패: ${err}`);
  }
});

els.startBtn.addEventListener("click", runStartPipeline);
els.generateOnlyBtn.addEventListener("click", runGenerateOnly);
els.cancelBtn.addEventListener("click", requestCancelExecution);
els.topicInput.addEventListener("input", () => {
  setStepError(0, "");
  syncActionButtonsState();
  updateFunnelSummaries();
});

els.toggleLogBtn.addEventListener("click", () => {
  getMotion().flipGroup(() => [...getFunnelFlipElements(), els.progressLog], () => {
    state.logVisible = !state.logVisible;
    els.progressLog.classList.toggle("hidden", !state.logVisible);
    els.toggleLogBtn.setAttribute("aria-expanded", String(state.logVisible));
    els.toggleLogBtn.textContent = state.logVisible ? "로그 접기" : "로그 보기";
  }, { preset: "snappy", enterOffsetY: 8 });
});

els.toggleEditorBtn.addEventListener("click", () => {
  setEditorExpanded(!state.editorExpanded);
});

els.savePostBtn.addEventListener("click", async () => {
  try {
    await saveActiveEditorPost({ explicit: true });
  } catch (err) {
    presentParsedError(err, "글 저장 중 오류가 발생했습니다");
  }
});

els.regenActiveDraftBtn.addEventListener("click", async () => {
  const topic = els.topicInput.value.trim();
  if (!topic) {
    setInlineStatus(els.publishStatus, "글 주제를 먼저 입력해 주세요.", true);
    return;
  }
  const checked = getCheckedTargets();
  const activeTarget = checked.find((t) => t.key === state.activeDraftKey);
  if (!activeTarget) return;

  saveCurrentEditorToDraft();
  clearAlert();
  state.cancelRequested = false;
  const model = els.modelInput.value.trim() || null;
  const otherTitles = checked
    .filter((t) => t.key !== activeTarget.key)
    .map((t) => state.draftsByTarget[t.key]?.title)
    .filter(Boolean);

  let elapsed = 0;
  setProgress(25, `'${activeTarget.name}' 글 다시 생성 중... (0초)`, "running");
  const timer = setInterval(() => {
    elapsed += 1;
    if (!state.cancelRequested) {
      els.progressStage.textContent = `'${activeTarget.name}' 글 다시 생성 중... (${elapsed}초)`;
    }
  }, 1000);

  try {
    setExecutionBusy(true);
    appendLog(`[${activeTarget.platformLabel} · ${activeTarget.name}] 개별 글 재생성 시작`);
    const draft = await generateForTarget(
      activeTarget,
      topic,
      model,
      checked.indexOf(activeTarget),
      checked.length,
      otherTitles
    );
    if (state.cancelRequested) {
      handleCancelledUi();
      return;
    }
    setProgress(100, `'${activeTarget.name}' 글 재생성 및 저장 완료`, "done");
    setInlineStatus(els.publishStatus, `'${activeTarget.name}' 글 재생성 완료!`);
    appendLog(`[${activeTarget.platformLabel} · ${activeTarget.name}] 재생성 완료: "${draft.title}"`);
  } catch (err) {
    const parsed = parseAppError(err);
    if (parsed.code === "CANCELLED" || state.cancelRequested) {
      handleCancelledUi();
    } else {
      presentParsedError(err, "개별 글 재생성 중 오류가 발생했습니다");
      setProgress(0, `재생성 실패: ${parsed.friendly}`, "error");
      setInlineStatus(els.publishStatus, parsed.friendly, true);
      appendLog(`개별 글 재생성 실패: ${parsed.friendly}`);
    }
  } finally {
    clearInterval(timer);
    state.cancelRequested = false;
    setExecutionBusy(false);
  }
});

els.editorToolbar.addEventListener("mousedown", (e) => {
  if (e.target.closest(".tool-btn")) {
    e.preventDefault();
  }
});

els.editorToolbar.addEventListener("click", (e) => {
  const btn = e.target.closest(".tool-btn");
  if (!btn) return;
  els.postEditor.focus();
  try {
    document.execCommand("defaultParagraphSeparator", false, "p");
  } catch (_) {}

  if (btn.dataset.block) {
    const targetTag = currentBlockTag() === btn.dataset.block ? "P" : btn.dataset.block;
    document.execCommand("formatBlock", false, `<${targetTag}>`);
  } else if (btn.dataset.cmd) {
    document.execCommand(btn.dataset.cmd, false, null);
  }
  normalizeEmptyEditor();
  state.editorDirty = true;
  saveCurrentEditorToDraft({ syncTopic: true });
  scheduleAutoSave();
  updateToolbarState();
});

function handleEditorInput() {
  state.editorDirty = true;
  saveCurrentEditorToDraft({ syncTopic: true });
  if (state.perBlogGenerate) renderDraftTabs();
  syncActionButtonsState();
  scheduleAutoSave();
}

els.postEditor.addEventListener("input", () => {
  normalizeEmptyEditor();
  handleEditorInput();
});
els.postTitle.addEventListener("input", handleEditorInput);
els.postTags.addEventListener("input", handleEditorInput);
els.postEditor.addEventListener("keyup", updateToolbarState);
els.postEditor.addEventListener("mouseup", updateToolbarState);
document.addEventListener("selectionchange", () => {
  if (document.activeElement === els.postEditor) {
    updateToolbarState();
  }
});

els.presetSelect.addEventListener("change", () => {
  state.selectedPresetId = els.presetSelect.value;
  els.deletePresetBtn.disabled = !state.selectedPresetId;
  const found = state.presets.find((p) => p.id === state.selectedPresetId);
  if (found) {
    els.instructionsInput.value = found.text;
    appendLog(`프리셋 적용: "${found.name}"`);
  }
});

els.savePresetBtn.addEventListener("click", () => {
  const text = els.instructionsInput.value.trim();
  if (!text) {
    setInlineStatus(els.publishStatus, "저장할 추가 지시사항을 먼저 입력해 주세요.", true);
    showAlert({
      level: "warn",
      title: "저장할 지시사항이 비어 있습니다",
      message: "추가 지시사항 / 톤앤매너 입력칸에 내용을 적은 뒤 '프리셋 저장'을 눌러주세요.",
    });
    return;
  }
  const current = state.presets.find((p) => p.id === state.selectedPresetId);
  els.presetNameInput.value = current ? current.name : "";
  els.presetSaveRow.classList.remove("hidden");
  els.presetNameInput.focus();
  els.presetNameInput.select();
});

els.confirmSavePresetBtn.addEventListener("click", commitSavePreset);
els.cancelSavePresetBtn.addEventListener("click", () => {
  els.presetSaveRow.classList.add("hidden");
});
els.presetNameInput.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    e.preventDefault();
    commitSavePreset();
  } else if (e.key === "Escape") {
    els.presetSaveRow.classList.add("hidden");
  }
});

els.deletePresetBtn.addEventListener("click", async () => {
  if (!state.selectedPresetId) return;
  const prevPresets = state.presets.map((p) => ({ ...p }));
  const prevSelectedId = state.selectedPresetId;
  const target = state.presets.find((p) => p.id === state.selectedPresetId);

  // Optimistic UI: remove immediately
  state.presets = state.presets.filter((p) => p.id !== state.selectedPresetId);
  state.selectedPresetId = "";
  renderPresetSelect();
  setInlineStatus(els.publishStatus, target ? `프리셋 '${target.name}' 삭제됨` : "프리셋 삭제됨");

  try {
    await invoke("save_instruction_presets", { presets: state.presets });
    appendLog(`지시사항 프리셋 삭제: "${target ? target.name : ""}"`);
  } catch (err) {
    state.presets = prevPresets;
    state.selectedPresetId = prevSelectedId;
    renderPresetSelect();
    getMotion().springShake(els.presetSelect);
    presentParsedError(err, "프리셋 삭제 중 오류가 발생했습니다");
    appendLog(`프리셋 삭제 실패: ${err}`);
  }
});

listen("post-progress", (event) => {
  const msg = String(event.payload || "");
  appendLog(`${state.activePublishPrefix}${msg}`);
  if (state.busyExecution && state.progressRange.span > 0) {
    const current = state.progressPct || state.progressRange.base;
    const cap = state.progressRange.base + state.progressRange.span * 0.9;
    const next = Math.min(cap, Math.max(current + state.progressRange.span * 0.14, state.progressRange.base));
    setProgress(next, `${state.activePublishPrefix}${msg}`, "running");
  }
});

window.addEventListener("error", (e) => {
  showAlert({
    level: "err",
    title: "화면 스크립트 오류가 발생했습니다",
    message: "잠시 후 다시 시도하거나 앱을 재시작해 주세요.",
    detail: e.message,
  });
  appendLog(`UI 오류: ${e.message}`);
});

window.addEventListener("unhandledrejection", (e) => {
  const parsed = presentParsedError(e.reason, "처리 중 오류가 발생했습니다");
  appendLog(`비동기 오류: ${parsed.friendly}`);
});

// ---------- Initial Boot ----------

applyTheme(state.theme);
applySidebarState();
setEditorExpanded(false, { animate: false });
renderPlatformList();
syncSelectionUi();
renderFunnel({ animate: false, focus: false });
loadInstructionPresets();
loadSavedPosts();
runEnvironmentCheck({ autoEnter: true });
