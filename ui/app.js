const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const PLATFORMS = [
  { id: "naver", label: "네이버 블로그", multiBlog: false, badge: "N" },
  { id: "tistory", label: "티스토리", multiBlog: true, badge: "T" },
];

const STORAGE_KEYS = {
  theme: "blogposter.theme",
  sidebarCollapsed: "blogposter.sidebarCollapsed",
  manualTistoryBlogs: "blogposter.manualTistoryBlogs",
  manualTistoryBlogsByProfile: "blogposter.manualTistoryBlogsByProfile",
  legacyTistoryUrl: "blogposter.tistoryBlogUrl",
  targetPrefs: "blogposter.targetPrefs",
  targetPrefsByProfile: "blogposter.targetPrefsByProfile",
  autoImageEnabled: "blogposter.autoImageEnabled",
  autoImageCount: "blogposter.autoImageCount",
  blogImageMode: "blogposter.blogImageMode",
  selectedBusinessId: "blogposter.selectedBusinessId",
  imageRefMode: "blogposter.imageRefMode",
  textModel: "blogposter.textModel",
  textModelsByCli: "blogposter.textModelsByCli",
  perBlogGenerate: "blogposter.perBlogGenerate",
  defaultExtraProfiles: "blogposter.defaultExtraProfiles",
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

function getProfileKey(businessId, profileId = null) {
  const biz = String(businessId || "").trim() || "__default__";
  const prof = String(profileId || "").trim();
  return prof ? `${biz}::${prof}` : biz;
}

function emptyAuthPair() {
  return {
    naver: { status: "neutral", account: null, blogs: [] },
    tistory: { status: "neutral", account: null, blogs: [] },
  };
}

function ensureAuthForProfile(businessId, profileId = null) {
  const key = getProfileKey(businessId, profileId);
  if (!state.authByProfile[key]) {
    state.authByProfile[key] = emptyAuthPair();
  }
  return state.authByProfile[key];
}

function getAuthForProfile(businessId, profileId, platformId) {
  const key = getProfileKey(businessId, profileId);
  return state.authByProfile[key]?.[platformId] || { status: "neutral", account: null, blogs: [] };
}

const ALL_UPLOAD_PLATFORMS = [
  { id: "naver", label: "네이버 블로그", short: "네이버", badge: "N" },
  { id: "tistory", label: "티스토리", short: "티스토리", badge: "T" },
  { id: "instagram", label: "인스타그램", short: "인스타", badge: "IG" },
  { id: "facebook", label: "페이스북", short: "페이스북", badge: "FB" },
  { id: "threads", label: "쓰레드", short: "쓰레드", badge: "TH" },
  { id: "youtube", label: "유튜브", short: "유튜브", badge: "YT" },
  { id: "tiktok", label: "틱톡", short: "틱톡", badge: "TT" },
  { id: "naver_tv", label: "네이버TV", short: "네이버TV", badge: "TV" },
];

function getExtraProfilesFor(businessId, platformId = null) {
  const cleanBiz = String(businessId || "").trim();
  const list = cleanBiz
    ? state.businesses.find((b) => b.id === cleanBiz)?.extra_profiles || []
    : Array.isArray(state.defaultExtraProfiles)
      ? state.defaultExtraProfiles
      : [];
  const target = String(platformId || "").trim().toLowerCase();
  const filtered = target
    ? list.filter((p) => {
        const pp = String(p.platform || "all").trim().toLowerCase();
        return pp === "all" || pp === target;
      })
    : list;
  return filtered.map((p) => ({ ...p }));
}

function getSelectableBrowserProfiles(businessId, platformId = null) {
  const cleanBiz = String(businessId || "").trim();
  const biz = cleanBiz ? state.businesses.find((b) => b.id === cleanBiz) : null;
  const defLabel = biz ? `${biz.name} 기본 프로필` : "공용 기본 프로필";
  const extras = getExtraProfilesFor(cleanBiz || null, platformId);
  return [
    {
      id: "",
      isDefault: true,
      platform: "all",
      label: defLabel,
      displayLabel: `${defLabel} (기본)`,
      note: "",
    },
    ...extras.map((ep) => {
      const acct =
        (platformId && ep.accounts?.[platformId]) ||
        ep.account ||
        "";
      const scope = ep.platform === "all" ? "범용" : ALL_UPLOAD_PLATFORMS.find((x) => x.id === ep.platform)?.short || ep.platform;
      return {
        id: ep.id,
        isDefault: false,
        platform: ep.platform || "all",
        label: ep.label,
        displayLabel: acct ? `${ep.label} (${acct})` : `${ep.label} [${scope}]`,
        note: ep.note || "",
        account: acct || null,
      };
    }),
  ];
}

const CHANNEL_PROFILE_PLATFORMS = {
  blog: ["naver", "tistory"],
  cardnews: ["instagram", "facebook", "threads"],
  shorts: ["youtube", "tiktok", "instagram", "threads", "naver_tv"],
  motion: ["youtube", "tiktok", "instagram", "threads", "naver_tv"],
};

function getSelectableBrowserProfilesForChannel(businessId, channel) {
  const cleanBiz = String(businessId || "").trim();
  const biz = cleanBiz ? state.businesses.find((b) => b.id === cleanBiz) : null;
  const defLabel = biz ? `${biz.name} 기본 프로필` : "공용 기본 프로필";
  const allowed = CHANNEL_PROFILE_PLATFORMS[channel] || [];
  const allExtras = cleanBiz
    ? biz?.extra_profiles || []
    : Array.isArray(state.defaultExtraProfiles)
      ? state.defaultExtraProfiles
      : [];
  const filtered = allowed.length
    ? allExtras.filter((ep) => {
        const pp = String(ep.platform || "all").trim().toLowerCase();
        return pp === "all" || allowed.includes(pp);
      })
    : allExtras;
  return [
    {
      id: "",
      isDefault: true,
      platform: "all",
      label: defLabel,
      displayLabel: `${defLabel} (기본)`,
      note: "",
    },
    ...filtered.map((ep) => {
      const scope =
        ep.platform === "all"
          ? "범용"
          : ALL_UPLOAD_PLATFORMS.find((x) => x.id === ep.platform)?.short || ep.platform;
      return {
        id: ep.id,
        isDefault: false,
        platform: ep.platform || "all",
        label: ep.label,
        displayLabel: ep.account ? `${ep.label} (${ep.account})` : `${ep.label} [${scope}]`,
        note: ep.note || "",
        account: ep.account || null,
      };
    }),
  ];
}

function getDefaultBrowserProfileForChannel(businessId, channel, platformId = null) {
  const cleanBiz = String(businessId || "").trim();
  if (!cleanBiz) return "";
  const biz = state.businesses.find((b) => b.id === cleanBiz);
  const rawId = String(biz?.default_profiles?.[channel] || "").trim();
  if (!rawId) return "";
  const candidates = platformId
    ? getSelectableBrowserProfiles(cleanBiz, platformId)
    : getSelectableBrowserProfilesForChannel(cleanBiz, channel);
  return candidates.some((p) => p.id === rawId) ? rawId : "";
}

function loadInitialProfileMap(perProfileKey, legacyLoader) {
  const map = loadJsonStorage(perProfileKey, null);
  if (map && typeof map === "object" && !Array.isArray(map)) {
    return map;
  }
  const seeded = {};
  seeded.__default__ = legacyLoader();
  return seeded;
}

const initialProfileKey = getProfileKey(localStorage.getItem(STORAGE_KEYS.selectedBusinessId) || "");
const initialTargetPrefsByProfile = loadInitialProfileMap(STORAGE_KEYS.targetPrefsByProfile, () =>
  loadJsonStorage(STORAGE_KEYS.targetPrefs, {})
);
const initialManualTistoryByProfile = loadInitialProfileMap(
  STORAGE_KEYS.manualTistoryBlogsByProfile,
  loadInitialManualTistoryBlogs
);

const state = {
  env: null,
  aiAuthOk: false,
  theme: localStorage.getItem(STORAGE_KEYS.theme) === "dark" ? "dark" : "light",
  sidebarCollapsed: localStorage.getItem(STORAGE_KEYS.sidebarCollapsed) === "true",
  editorExpanded: false,
  logVisible: false,
  authByProfile: { [initialProfileKey]: emptyAuthPair() },
  auth: emptyAuthPair(),
  manualTistoryBlogsByProfile: initialManualTistoryByProfile,
  manualTistoryBlogs: Array.isArray(initialManualTistoryByProfile[initialProfileKey])
    ? initialManualTistoryByProfile[initialProfileKey]
    : [],
  targetPrefsByProfile: initialTargetPrefsByProfile,
  targetPrefs:
    initialTargetPrefsByProfile[initialProfileKey] &&
    typeof initialTargetPrefsByProfile[initialProfileKey] === "object"
      ? initialTargetPrefsByProfile[initialProfileKey]
      : {},
  perBlogGenerate: localStorage.getItem(STORAGE_KEYS.perBlogGenerate) !== "false",
  sharedDraft: { title: "", html: "", tags: "", topic: "" },
  draftsByTarget: {},
  activeDraftKey: "",
  activePostId: null,
  postIdsByTarget: {},
  posts: [],
  postSearchQuery: "",
  postProgress: new Map(),
  activeProgressPostId: null,
  activePublishPostId: null,
  runningSchedulerJobId: null,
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
  blogImageMode:
    localStorage.getItem(STORAGE_KEYS.blogImageMode) ||
    (localStorage.getItem(STORAGE_KEYS.autoImageEnabled) === "true" ? "auto" : "none"),
  autoImageCount: (() => {
    let raw = localStorage.getItem(STORAGE_KEYS.autoImageCount);
    if (!localStorage.getItem("bp_migrated_dynamic_img_count")) {
      if (raw === null || raw === "2") {
        raw = "auto";
        localStorage.setItem(STORAGE_KEYS.autoImageCount, "auto");
      }
      localStorage.setItem("bp_migrated_dynamic_img_count", "1");
    }
    if (!raw || raw === "auto") return "auto";
    return Math.min(12, Math.max(1, parseInt(raw, 10) || 6));
  })(),
  busyImageFetch: false,
  imageSettings: {
    deapi_api_key: "",
    kie_api_key: "",
    provider: null,
    deapi_model: null,
    kie_model: null,
  },
  imageProvider: "web",
  imageModelsByProvider: { deapi: [], kie: [] },
  imagePriceCache: {},
  activeImagePrice: null,
  balances: { deapi: null, kie: null },
  trendSettings: {
    naver_client_id: "",
    naver_client_secret: "",
    naver_ad_api_key: "",
    naver_ad_secret_key: "",
    naver_ad_customer_id: "",
  },
  busySettingsSave: false,
  stageTab: "compose",
  businesses: [],
  editingBusinessId: null,
  editingBusinessDraftId: "",
  editingBusinessImages: [],
  businessDirty: false,
  confirmDeleteBizId: null,
  confirmDeleteBizTimer: null,
  selectedBusinessId: localStorage.getItem(STORAGE_KEYS.selectedBusinessId) || "",
  defaultExtraProfiles: loadJsonStorage(STORAGE_KEYS.defaultExtraProfiles, []),
  openAddAccountPlatform: null,
  confirmDeleteProfileKey: null,
  confirmDeleteProfileTimer: null,
  imageRefMode: localStorage.getItem(STORAGE_KEYS.imageRefMode) || "auto",
  presets: [],
  selectedPresetId: "",
  confirmDeletePresetId: null,
  confirmDeletePresetTimer: null,
  toastTimer: null,
  busyLoginCheck: false,
  busyExecution: false,
  cancelRequested: false,
  activeStep: 0,
  stepValidationSeq: 0,
  progressPct: 0,
  onboardingProgressPct: 0,
  availableUpdate: null,
  updatingApp: false,
  qualityDirectives: [],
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
  workspaceMain: document.getElementById("workspace-main"),
  businessView: document.getElementById("business-view"),
  cardnewsView: document.getElementById("cardnews-view"),
  shortsView: document.getElementById("shorts-view"),
  motionView: document.getElementById("motion-view"),
  singleImageView: document.getElementById("single-image-view"),
  trendView: document.getElementById("trend-view"),
  qualityView: document.getElementById("quality-view"),
  agentView: document.getElementById("agent-view"),
  schedulerView: document.getElementById("scheduler-view"),
  blogSidebarPane: document.getElementById("blog-sidebar-pane"),
  cardnewsSidebarPane: document.getElementById("cardnews-sidebar-pane"),
  shortsSidebarPane: document.getElementById("shorts-sidebar-pane"),
  motionSidebarPane: document.getElementById("motion-sidebar-pane"),
  sidebarToggleBtn: document.getElementById("sidebar-toggle-btn"),
  navStudioAgent: document.getElementById("nav-studio-agent"),
  agentNavCount: document.getElementById("agent-nav-count"),
  agentRunningDot: document.getElementById("agent-running-dot"),
  navStudioBlog: document.getElementById("nav-studio-blog"),
  navStudioTrend: document.getElementById("nav-studio-trend"),
  navStudioQuality: document.getElementById("nav-studio-quality"),
  navStudioCardnews: document.getElementById("nav-studio-cardnews"),
  navStudioShorts: document.getElementById("nav-studio-shorts"),
  navStudioMotion: document.getElementById("nav-studio-motion"),
  blogQualityBar: document.getElementById("blog-quality-bar"),
  blogQualityApplyChk: document.getElementById("blog-quality-apply-chk"),
  blogQualityBarText: document.getElementById("blog-quality-bar-text"),
  blogQualityManageBtn: document.getElementById("blog-quality-manage-btn"),
  navStudioSingleImage: document.getElementById("nav-studio-single-image"),
  businessTabBtn: document.getElementById("business-tab-btn"),
  navStudioScheduler: document.getElementById("nav-studio-scheduler"),
  businessNavCount: document.getElementById("business-nav-count"),
  schedulerNavCount: document.getElementById("scheduler-nav-count"),
  schedulerRunningDot: document.getElementById("scheduler-running-dot"),
  topbarSchedRunningPill: document.getElementById("topbar-sched-running-pill"),
  topbarSchedRunningText: document.getElementById("topbar-sched-running-text"),
  apiStatusDot: document.getElementById("api-status-dot"),
  envStatusBtn: document.getElementById("env-status-btn"),
  themeToggleBtn: document.getElementById("theme-toggle-btn"),
  themeIconSun: document.getElementById("theme-icon-sun"),
  themeIconMoon: document.getElementById("theme-icon-moon"),
  topbarSectionTitle: document.getElementById("topbar-section-title"),
  topbarAiCliPill: document.getElementById("topbar-ai-cli-pill"),
  topbarAiCliSelect: document.getElementById("topbar-ai-cli-select"),
  topbarModelPill: document.getElementById("topbar-model-pill"),
  topbarModelSelect: document.getElementById("topbar-model-select"),
  onboardingCliPicker: document.getElementById("onboarding-cli-picker"),
  checkStepCliLabel: document.getElementById("check-step-cli-label"),
  checkStepAuthLabel: document.getElementById("check-step-auth-label"),
  aiCliProviderSelect: document.getElementById("ai-cli-provider-select"),
  aiCliStatusPill: document.getElementById("ai-cli-status-pill"),
  aiCliVerifyBtn: document.getElementById("ai-cli-verify-btn"),
  aiCliLoginBtn: document.getElementById("ai-cli-login-btn"),
  modelPresets: document.getElementById("model-presets"),
  topbarImagePill: document.getElementById("topbar-image-pill"),
  topbarImageLabel: document.getElementById("topbar-image-label"),

  // Business management & selectors
  postBusinessSelect: document.getElementById("post-business-select"),
  imageRefModeSelect: document.getElementById("image-ref-mode-select"),
  businessRefEmptyHint: document.getElementById("business-ref-empty-hint"),
  businessRefActiveBar: document.getElementById("business-ref-active-bar"),
  businessRefName: document.getElementById("business-ref-name"),
  businessRefSummary: document.getElementById("business-ref-summary"),
  newBusinessBtn: document.getElementById("new-business-btn"),
  businessList: document.getElementById("business-list"),
  bizFormTitle: document.getElementById("biz-form-title"),
  bizUseForPostBtn: document.getElementById("biz-use-for-post-btn"),
  bizDeleteBtn: document.getElementById("biz-delete-btn"),
  bizSaveBtn: document.getElementById("biz-save-btn"),
  bizNameInput: document.getElementById("biz-name-input"),
  bizCategoryInput: document.getElementById("biz-category-input"),
  bizDescriptionInput: document.getElementById("biz-description-input"),
  bizPickImagesBtn: document.getElementById("biz-pick-images-btn"),
  bizImagesList: document.getElementById("biz-images-list"),
  bizProfileDirText: document.getElementById("biz-profile-dir-text"),
  bizBrowserProfilesPanel: document.getElementById("biz-browser-profiles-panel"),
  bizBrowserProfilesBoard: document.getElementById("biz-browser-profiles-board"),
  bizOpenNaverLoginBtn: document.getElementById("biz-open-naver-login-btn"),
  bizOpenTistoryLoginBtn: document.getElementById("biz-open-tistory-login-btn"),
  bizCheckLoginBtn: document.getElementById("biz-check-login-btn"),
  bizProfileAuthSummary: document.getElementById("biz-profile-auth-summary"),
  bizExtraProfilesList: document.getElementById("biz-extra-profiles-list"),
  bizExtraProfilePlatform: document.getElementById("biz-extra-profile-platform"),
  bizExtraProfileLabel: document.getElementById("biz-extra-profile-label"),
  bizExtraProfileNote: document.getElementById("biz-extra-profile-note"),
  bizAddExtraProfileBtn: document.getElementById("biz-add-extra-profile-btn"),
  bizDefaultProfBlog: document.getElementById("biz-default-prof-blog"),
  bizDefaultProfCardnews: document.getElementById("biz-default-prof-cardnews"),
  bizDefaultProfShorts: document.getElementById("biz-default-prof-shorts"),
  bizDefaultProfMotion: document.getElementById("biz-default-prof-motion"),
  bizDefaultPresetSelect: document.getElementById("biz-default-preset-select"),
  bizPresetsList: document.getElementById("biz-presets-list"),
  bizNewPresetName: document.getElementById("biz-new-preset-name"),
  bizNewPresetText: document.getElementById("biz-new-preset-text"),
  bizAddPresetBtn: document.getElementById("biz-add-preset-btn"),

  // Blog 3-Step Tabs & Panels (1: setup, 2: editor, 3: upload)
  blogStepTabs: [
    document.getElementById("blog-step-tab-setup"),
    document.getElementById("blog-step-tab-editor"),
    document.getElementById("blog-step-tab-targets"),
  ],
  blogStepTargetsBadge: document.getElementById("blog-step-targets-badge"),
  blogStepEditorBadge: document.getElementById("blog-step-editor-badge"),
  blogSetupGenerateBtn: document.getElementById("blog-setup-generate-btn"),
  blogManageProfilesBtn: document.getElementById("blog-manage-profiles-btn"),
  funnelSteps: [
    document.getElementById("blog-step-setup"),
    document.getElementById("blog-step-editor"),
    document.getElementById("blog-step-targets"),
  ],
  errorStepTopic: document.getElementById("error-step-topic"),
  errorStepTargets: document.getElementById("error-step-targets"),
  nextStepTopicBtn: document.getElementById("next-step-topic-btn"),
  nextStepEditorBtn: document.getElementById("next-step-editor-btn"),
  skipToManualBtn: document.getElementById("skip-to-manual-btn"),

  // Sidebar
  postsSidebar: document.getElementById("posts-sidebar"),
  postsCount: document.getElementById("posts-count"),
  newPostBtn: document.getElementById("new-post-btn"),
  postSearchInput: document.getElementById("post-search-input"),
  postsList: document.getElementById("posts-list"),

  // Alerts & Toast
  alertBanner: document.getElementById("alert-banner"),
  alertTitle: document.getElementById("alert-title"),
  alertBody: document.getElementById("alert-body"),
  alertActions: document.getElementById("alert-actions"),
  alertDetails: document.getElementById("alert-details"),
  alertDetailText: document.getElementById("alert-detail-text"),
  alertCloseBtn: document.getElementById("alert-close-btn"),
  appToast: document.getElementById("app-toast"),

  // Platform & targets
  checkAllLoginBtn: document.getElementById("check-all-login-btn"),
  activeBrowserProfilePill: document.getElementById("active-browser-profile-pill"),
  platformAccountsList: document.getElementById("platform-accounts-list"),
  profileDirText: document.getElementById("profile-dir-text"),

  // Options & execution
  publishPlatformBadge: document.getElementById("publish-platform-badge"),
  blogScopeBar: document.getElementById("blog-scope-bar"),
  topicInput: document.getElementById("topic-input"),
  modelInput: document.getElementById("model-input"),
  publishExtra: document.getElementById("publish-extra"),
  tistoryVisHint: document.getElementById("tistory-vis-hint"),
  presetSelect: document.getElementById("preset-select"),
  savePresetBtn: document.getElementById("save-preset-btn"),
  setDefaultPresetBtn: document.getElementById("set-default-preset-btn"),
  deletePresetBtn: document.getElementById("delete-preset-btn"),
  presetSaveRow: document.getElementById("preset-save-row"),
  presetScopeSelect: document.getElementById("preset-scope-select"),
  presetNameInput: document.getElementById("preset-name-input"),
  confirmSavePresetBtn: document.getElementById("confirm-save-preset-btn"),
  cancelSavePresetBtn: document.getElementById("cancel-save-preset-btn"),
  instructionsInput: document.getElementById("instructions-input"),
  autoImageCount: document.getElementById("auto-image-count"),
  pickImagesBtn: document.getElementById("pick-images-btn"),
  blogAdvancedSummary: document.getElementById("blog-advanced-summary"),
  imageProviderSelect: document.getElementById("image-provider-select"),
  imageModelRow: document.getElementById("image-model-row"),
  imageModelSelect: document.getElementById("image-model-select"),
  refreshModelsBtn: document.getElementById("refresh-models-btn"),
  imagePriceBar: document.getElementById("image-price-bar"),
  imagePriceText: document.getElementById("image-price-text"),
  imagePriceNote: document.getElementById("image-price-note"),
  imageSourceHint: document.getElementById("image-source-hint"),
  imageList: document.getElementById("image-list"),
  settingsBtn: document.getElementById("settings-btn"),
  settingsModal: document.getElementById("settings-modal"),
  settingsCloseBtn: document.getElementById("settings-close-btn"),
  settingsCancelBtn: document.getElementById("settings-cancel-btn"),
  settingsSaveBtn: document.getElementById("settings-save-btn"),
  deapiStatusPill: document.getElementById("deapi-status-pill"),
  deapiDocsBtn: document.getElementById("deapi-docs-btn"),
  deapiKeyInput: document.getElementById("deapi-key-input"),
  deapiKeyToggle: document.getElementById("deapi-key-toggle"),
  deapiBalanceText: document.getElementById("deapi-balance-text"),
  deapiBalanceBtn: document.getElementById("deapi-balance-btn"),
  deapiBalanceHint: document.getElementById("deapi-balance-hint"),
  kieStatusPill: document.getElementById("kie-status-pill"),
  kieDocsBtn: document.getElementById("kie-docs-btn"),
  settingsKieCard: document.getElementById("settings-kie-card"),
  kieKeyInput: document.getElementById("kie-key-input"),
  kieKeyToggle: document.getElementById("kie-key-toggle"),
  kieBalanceText: document.getElementById("kie-balance-text"),
  kieBalanceBtn: document.getElementById("kie-balance-btn"),
  kieBalanceHint: document.getElementById("kie-balance-hint"),
  naverTrendStatusPill: document.getElementById("naver-trend-status-pill"),
  naverOpenapiDocsBtn: document.getElementById("naver-openapi-docs-btn"),
  naverAdDocsBtn: document.getElementById("naver-ad-docs-btn"),
  naverClientIdInput: document.getElementById("naver-client-id-input"),
  naverClientSecretInput: document.getElementById("naver-client-secret-input"),
  naverAdKeyInput: document.getElementById("naver-ad-key-input"),
  naverAdSecretInput: document.getElementById("naver-ad-secret-input"),
  naverAdCustomerInput: document.getElementById("naver-ad-customer-input"),
  naverTrendTestHint: document.getElementById("naver-trend-test-hint"),
  naverTrendTestBtn: document.getElementById("naver-trend-test-btn"),
  settingsNaverTrendCard: document.getElementById("settings-naver-trend-card"),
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
  editorSummaryThumbs: document.getElementById("editor-summary-thumbs"),
  editorSummaryUploads: document.getElementById("editor-summary-uploads"),
  toggleConfirmPostBtn: document.getElementById("toggle-confirm-post-btn"),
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
  badgeTooltip: document.getElementById("badge-tooltip"),
  updatePillBtn: document.getElementById("update-pill-btn"),
  updateToast: document.getElementById("update-toast"),
  updateToastTitle: document.getElementById("update-toast-title"),
  updateToastVersions: document.getElementById("update-toast-versions"),
  updateToastNotes: document.getElementById("update-toast-notes"),
  updateToastProgress: document.getElementById("update-toast-progress"),
  updateToastProgressFill: document.getElementById("update-toast-progress-fill"),
  updateToastStatus: document.getElementById("update-toast-status"),
  updateToastError: document.getElementById("update-toast-error"),
  updateToastInstallBtn: document.getElementById("update-toast-install-btn"),
  updateToastLaterBtn: document.getElementById("update-toast-later-btn"),
  updateToastCloseBtn: document.getElementById("update-toast-close-btn"),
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
    cancelAnimation: () => {},
    springShake: () => {},
    springScaleX: (el, _from, to) => {
      if (el) el.style.transform = `scaleX(${to})`;
    },
    scrollAndFocus: (container, focusEl) => {
      focusEl?.focus({ preventScroll: true });
      container?.scrollIntoView({ behavior: "smooth", block: "nearest" });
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
    getMotion().flipGroup(
      () => [els.postsSidebar, els.workspaceMain, els.cardnewsView, els.shortsView, els.motionView].filter(Boolean),
      mutate,
      {
        preset: "snappy",
        enterOffsetY: 0,
      }
    );
  } else {
    mutate();
  }
}

function setEditorExpanded(expanded, { animate = true } = {}) {
  const next = Boolean(expanded);
  if (state.editorExpanded === next && els.editorCollapsible.classList.contains("hidden") === !next) {
    syncEditorCardVisibility();
    return;
  }
  const mutate = () => {
    state.editorExpanded = next;
    els.editorCollapsible.classList.toggle("hidden", !state.editorExpanded);
    els.toggleEditorBtn.setAttribute("aria-expanded", String(state.editorExpanded));
    els.toggleEditorLabel.textContent = state.editorExpanded ? "접기" : "글·이미지 보기";
    syncEditorCardVisibility();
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

const AI_CLI_MODEL_PRESETS = {
  antigravity: [
    { value: "gemini-helium-low", label: "gemini-helium-low (추천·빠름)" },
    { value: "gemini-helium-medium", label: "gemini-helium-medium" },
    { value: "gemini-4-carbon-low", label: "gemini-4-carbon-low (균형)" },
    { value: "gemini-4-carbon-high", label: "gemini-4-carbon-high (고품질)" },
    { value: "gemini-4-neon-low", label: "gemini-4-neon-low (플래그십)" },
    { value: "gemini-4-neon-medium", label: "gemini-4-neon-medium (모션 추천)" },
    { value: "gemini-4-neon-high", label: "gemini-4-neon-high (최고 품질)" },
    { value: "claude-sonnet-5-5-low", label: "claude-sonnet-5-5-low" },
    { value: "claude-sonnet-5-5-medium", label: "claude-sonnet-5-5-medium" },
    { value: "gemini-4-hydrogen-low", label: "gemini-4-hydrogen-low" },
  ],
  gemini: [
    { value: "gemini-2.5-flash", label: "gemini-2.5-flash (빠름)" },
    { value: "gemini-2.5-pro", label: "gemini-2.5-pro (고품질)" },
    { value: "gemini-2.0-flash", label: "gemini-2.0-flash" },
  ],
  claude: [
    { value: "sonnet", label: "sonnet (균형 · 추천)" },
    { value: "haiku", label: "haiku (빠름)" },
    { value: "opus", label: "opus (고품질)" },
  ],
  gpt: [
    { value: "gpt-5.4", label: "gpt-5.4" },
    { value: "gpt-5.3-codex", label: "gpt-5.3-codex" },
    { value: "o4-mini", label: "o4-mini (빠름)" },
  ],
};

function getActiveAiCliId() {
  return state.env?.active_ai_cli || "antigravity";
}

function getActiveAiCliOption(cliId = getActiveAiCliId()) {
  const list = state.env?.ai_cli_options || [];
  return list.find((o) => o.id === cliId) || null;
}

function getActiveAiCliLabel(cliId = getActiveAiCliId()) {
  const opt = getActiveAiCliOption(cliId);
  if (opt?.label) return opt.label;
  return {
    antigravity: "Antigravity CLI (agy)",
    gemini: "Gemini CLI (gemini)",
    claude: "Claude CLI (claude)",
    gpt: "GPT / Codex CLI (codex)",
  }[cliId] || "AI CLI";
}

function getActiveAiCliPresets(cliId = getActiveAiCliId()) {
  return AI_CLI_MODEL_PRESETS[cliId] || AI_CLI_MODEL_PRESETS.antigravity;
}

function loadTextModelsByCli() {
  const saved = loadJsonStorage(STORAGE_KEYS.textModelsByCli, null);
  if (saved && typeof saved === "object") return saved;
  const legacy = localStorage.getItem(STORAGE_KEYS.textModel);
  return legacy ? { antigravity: legacy } : {};
}

function getSavedModelForCli(cliId) {
  const map = loadTextModelsByCli();
  if (Object.prototype.hasOwnProperty.call(map, cliId)) {
    return String(map[cliId] || "").trim();
  }
  return "";
}

function saveModelForCli(cliId, modelVal) {
  const clean = String(modelVal || "").trim();
  const map = loadTextModelsByCli();
  map[cliId] = clean;
  localStorage.setItem(STORAGE_KEYS.textModelsByCli, JSON.stringify(map));
  localStorage.setItem(STORAGE_KEYS.textModel, clean);
}

function populateModelPresetsForCli(cliId = getActiveAiCliId()) {
  const presets = getActiveAiCliPresets(cliId);
  if (els.modelPresets) {
    els.modelPresets.innerHTML = "";
    for (const p of presets) {
      const opt = document.createElement("option");
      opt.value = p.value;
      opt.textContent = p.label;
      els.modelPresets.appendChild(opt);
    }
  }
  if (els.topbarModelSelect) {
    els.topbarModelSelect.innerHTML = "";
    const defOpt = document.createElement("option");
    defOpt.value = "";
    defOpt.textContent = "기본 모델 (자동)";
    els.topbarModelSelect.appendChild(defOpt);
    for (const p of presets) {
      const opt = document.createElement("option");
      opt.value = p.value;
      opt.textContent = p.label;
      els.topbarModelSelect.appendChild(opt);
    }
  }
}

function renderAiCliSelectors() {
  const opts = state.env?.ai_cli_options || [];
  const activeId = getActiveAiCliId();

  if (els.topbarAiCliSelect && opts.length > 0) {
    els.topbarAiCliSelect.innerHTML = "";
    for (const o of opts) {
      const el = document.createElement("option");
      el.value = o.id;
      el.textContent = o.installed ? o.short_label : `${o.short_label} (미설치)`;
      el.disabled = !o.installed;
      els.topbarAiCliSelect.appendChild(el);
    }
    els.topbarAiCliSelect.value = activeId;
  }

  if (els.aiCliProviderSelect && opts.length > 0) {
    els.aiCliProviderSelect.innerHTML = "";
    for (const o of opts) {
      const el = document.createElement("option");
      el.value = o.id;
      el.textContent = o.installed
        ? `${o.label}${o.version ? ` · ${o.version}` : ""}`
        : `${o.label} (미설치)`;
      els.aiCliProviderSelect.appendChild(el);
    }
    els.aiCliProviderSelect.value = activeId;
  }

  if (els.aiCliStatusPill) {
    const activeOpt = getActiveAiCliOption(activeId);
    if (!activeOpt?.installed) {
      setPillState(els.aiCliStatusPill, "err", "미설치");
    } else if (state.aiAuthOk) {
      setPillState(els.aiCliStatusPill, "ok", "인증 완료");
    } else {
      setPillState(els.aiCliStatusPill, "warn", "로그인 필요");
    }
  }

  if (els.onboardingCliPicker && opts.length > 0) {
    els.onboardingCliPicker.innerHTML = "";
    for (const o of opts) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `cli-pick-pill${o.id === activeId ? " is-active" : ""}${o.installed ? " is-installed" : ""}`;
      btn.title = o.installed ? `${o.label} (${o.path || "설치됨"})` : `${o.label} 미설치 — 클릭하여 설치 안내 보기`;
      btn.innerHTML = `<span class="cli-dot" aria-hidden="true"></span><span>${o.short_label}</span>`;
      btn.addEventListener("click", async () => {
        if (o.id === getActiveAiCliId()) return;
        await switchActiveAiCli(o.id, { rerunOnboarding: true });
      });
      els.onboardingCliPicker.appendChild(btn);
    }
  }
}

async function switchActiveAiCli(cliId, { rerunOnboarding = false } = {}) {
  try {
    const env = await invoke("save_ai_settings", { settings: { provider: cliId } });
    state.env = env;
    state.aiAuthOk = false;
    populateModelPresetsForCli(env.active_ai_cli);
    if (els.modelInput) {
      els.modelInput.value = getSavedModelForCli(env.active_ai_cli);
    }
    renderAiCliSelectors();
    syncTopbarChips();
    updateFunnelSummaries();
    if (rerunOnboarding) {
      await runEnvironmentCheck({ autoEnter: false });
      return;
    }
    if (env.ai_cli?.installed) {
      const auth = await invoke("verify_ai_auth", { provider: env.active_ai_cli });
      state.aiAuthOk = Boolean(auth?.authenticated);
      if (!state.aiAuthOk) {
        showToast(`${getActiveAiCliLabel(env.active_ai_cli)} 로그인이 필요합니다. 설정에서 로그인해 주세요.`);
      } else {
        showToast(`${getActiveAiCliLabel(env.active_ai_cli)}로 전환되었습니다.`);
      }
    } else {
      showToast(`${getActiveAiCliLabel(env.active_ai_cli)}가 설치되어 있지 않습니다.`);
    }
    renderAiCliSelectors();
    updateEnvStatusButton();
    syncActionButtonsState();
  } catch (err) {
    presentParsedError(err, "AI CLI 전환 실패");
  }
}

function syncTopbarModelLabel() {
  if (!els.topbarModelSelect) return;
  const val = (els.modelInput?.value ?? "").trim();
  const prevCustom = els.topbarModelSelect.querySelector('option[data-custom-model="1"]');
  const hasPreset = Array.from(els.topbarModelSelect.options).some(
    (opt) => opt.dataset.customModel !== "1" && opt.value === val
  );
  if (hasPreset) {
    if (prevCustom) prevCustom.remove();
  } else {
    const opt = prevCustom || document.createElement("option");
    opt.value = val;
    opt.textContent = val;
    opt.dataset.customModel = "1";
    if (!prevCustom) els.topbarModelSelect.appendChild(opt);
  }
  els.topbarModelSelect.value = val;
}

function syncTopbarChips() {
  syncTopbarModelLabel();
  const tab = state.stageTab;
  const showModel = tab === "blog" || tab === "cardnews" || tab === "shorts" || tab === "trend";
  const showImage = tab === "blog" || tab === "cardnews" || tab === "single-image";

  els.topbarAiCliPill?.classList.toggle("hidden", !showModel);
  els.topbarModelPill?.classList.toggle("hidden", !showModel);
  els.topbarImagePill?.classList.toggle("hidden", !showImage);

  if (els.topbarImageLabel) {
    if (tab === "cardnews" && typeof window.CardNewsStudio?.getTopbarImageLabel === "function") {
      els.topbarImageLabel.textContent = window.CardNewsStudio.getTopbarImageLabel();
    } else if (tab === "single-image" && typeof window.SingleImageStudio?.getTopbarImageLabel === "function") {
      els.topbarImageLabel.textContent = window.SingleImageStudio.getTopbarImageLabel();
    } else {
      const provTitleMap = {
        deapi: "deAPI",
        kie: "Kie.ai",
        web: "웹 이미지 검색",
      };
      const activeProvLabel = provTitleMap[state.imageProvider] || "이미지 API 미설정";
      const activeModelId = isAiImageProvider(state.imageProvider)
        ? getSelectedImageModel(state.imageProvider)
        : null;
      els.topbarImageLabel.textContent = activeModelId
        ? `${activeProvLabel} · ${activeModelId}`
        : activeProvLabel;
    }
  }
}

function hasAnyDraftContent() {
  if (state.perBlogGenerate) {
    return Object.values(state.draftsByTarget).some(
      (d) => d && (d.title?.trim() || stripHtmlPlainText(d.html).length > 0)
    );
  }
  const d = state.sharedDraft;
  return Boolean(d && (d.title?.trim() || stripHtmlPlainText(d.html).length > 0));
}

function syncEditorCardVisibility() {
  if (!els.editorCard) return;
  els.editorCard.classList.remove("hidden");
}

function updateFunnelSummaries() {
  const checked = getCheckedTargets();
  if (els.blogStepTargetsBadge) {
    els.blogStepTargetsBadge.textContent = `${checked.length}곳`;
    els.blogStepTargetsBadge.classList.toggle("hidden", checked.length === 0);
  }
  if (els.blogStepEditorBadge) {
    els.blogStepEditorBadge.classList.toggle("hidden", !hasAnyDraftContent());
  }
  syncTopbarModelLabel();
}

function setStepError(stepIdx, message = "") {
  const errEls = [els.errorStepTopic, null, els.errorStepTargets];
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
  if (stepIdx === 1) return els.postTitle || els.generateOnlyBtn;
  return els.platformAccountsList.querySelector('input[type="checkbox"]') || els.startBtn;
}

function renderFunnel({ animate = true, focus = true } = {}) {
  updateFunnelSummaries();
  const applyStates = () => {
    els.funnelSteps.forEach((stepEl, idx) => {
      if (!stepEl) return;
      stepEl.classList.toggle("hidden", idx !== state.activeStep);
    });
    els.blogStepTabs.forEach((tabEl, idx) => {
      if (!tabEl) return;
      const active = idx === state.activeStep;
      tabEl.classList.toggle("active", active);
      tabEl.setAttribute("aria-selected", String(active));
    });
  };

  if (animate) {
    getMotion().flipGroup(getFunnelFlipElements, applyStates, { preset: "smooth", enterOffsetY: 16 });
  } else {
    applyStates();
  }
  syncEditorCardVisibility();

  if (focus) {
    const sc = document.querySelector(".stage-content");
    if (sc) sc.scrollTop = 0;
    const focusEl = getStepFocusTarget(state.activeStep);
    requestAnimationFrame(() => focusEl?.focus({ preventScroll: true }));
  }
}

function openFunnelStep(idx) {
  if (idx < 0 || idx >= els.funnelSteps.length) return;
  setStepError(0, "");
  setStepError(2, "");
  state.activeStep = idx;
  if (idx === 1) {
    setEditorExpanded(true, { animate: false });
  }
  const sc = document.querySelector(".stage-content");
  if (sc && idx === 0) sc.scrollTop = 0;
  renderFunnel({ animate: true, focus: true });
}

function getShakeTargetForStep(stepIdx) {
  if (stepIdx === 0) return els.topicInput;
  if (stepIdx === 2) return els.platformAccountsList;
  return els.funnelSteps[stepIdx];
}

async function advanceFunnelStep(fromIdx) {
  const prevActive = state.activeStep;
  const nextIdx = Math.min(2, fromIdx + 1);
  setStepError(fromIdx, "");

  state.activeStep = nextIdx;
  if (nextIdx === 1) {
    setEditorExpanded(true, { animate: false });
  }
  renderFunnel({ animate: true, focus: true });

  if (fromIdx !== 0) return;

  const seq = ++state.stepValidationSeq;
  const checked = getCheckedTargets();
  const req = {
    step: "topic",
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
      state.activeStep = prevActive;
      renderFunnel({ animate: true, focus: true });
      setStepError(fromIdx, res?.message || "입력값을 다시 확인해 주세요.");
      getMotion().springShake(getShakeTargetForStep(fromIdx));
      return;
    }
    if (res.normalized && els.topicInput.value !== res.normalized) {
      els.topicInput.value = res.normalized;
      updateFunnelSummaries();
    }
  } catch (err) {
    if (seq !== state.stepValidationSeq) return;
    state.activeStep = prevActive;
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

const trayProgressCache = new Map();

function reportTrayProgress(source, pct, label = "") {
  const key = String(source || "").trim();
  if (!key) return;
  const normalizedPct =
    pct === null || pct === undefined || !Number.isFinite(Number(pct))
      ? null
      : Math.max(0, Math.min(100, Math.round(Number(pct))));
  const normalizedLabel = normalizedPct === null ? "" : String(label || "").trim();
  const prev = trayProgressCache.get(key);
  if (normalizedPct === null) {
    if (!prev) return;
    trayProgressCache.delete(key);
  } else {
    if (prev && prev.pct === normalizedPct && prev.label === normalizedLabel) return;
    trayProgressCache.set(key, { pct: normalizedPct, label: normalizedLabel });
  }
  invoke("set_tray_progress", {
    source: key,
    pct: normalizedPct,
    label: normalizedLabel || null,
  }).catch(() => {});
}

function notifyCompletionIfUnfocused(title, body) {
  invoke("notify_if_unfocused", {
    title: String(title || "BlogPoster"),
    body: String(body || ""),
  }).catch(() => {});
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
  reportTrayProgress("blog", stateKind === "running" ? clamped : null, stageText);
}

function setPillState(el, kind, label) {
  if (!el) return;
  el.classList.remove("pill-ok", "pill-warn", "pill-err", "pill-loading", "pill-neutral");
  el.classList.add("pill", `pill-${kind}`);
  el.textContent = label;
}

function showToast(message, { isError = false, duration = 3000 } = {}) {
  const text = String(message || "").trim();
  if (!text || !els.appToast) return;
  clearTimeout(state.toastTimer);
  els.appToast.textContent = text;
  els.appToast.classList.toggle("is-error", Boolean(isError));
  els.appToast.classList.remove("hidden");
  getMotion().springAnimate(els.appToast, {
    fromTransform: "translate3d(-50%, 10px, 0px)",
    toTransform: "translate3d(-50%, 0px, 0px)",
    fromOpacity: 0,
    toOpacity: 1,
    preset: "snappy",
  });
  state.toastTimer = setTimeout(() => {
    if (!els.appToast || els.appToast.classList.contains("hidden")) return;
    getMotion().animateExit(els.appToast, () => {
      els.appToast.classList.add("hidden");
    }, { offsetY: 8 });
  }, duration);
}

function setInlineStatus(el, text, isError = false) {
  if (el) {
    el.textContent = text;
    el.classList.toggle("is-error", isError);
  }
  if (el === els.publishStatus && text && (state.stageTab !== "blog" || state.activeStep !== 2)) {
    showToast(text, { isError });
  }
}

function clearAlert() {
  if (!els.alertBanner || els.alertBanner.classList.contains("hidden")) return;
  getMotion().animateExit(els.alertBanner, () => {
    els.alertBanner.classList.add("hidden");
    els.alertActions.innerHTML = "";
    els.alertActions.classList.add("hidden");
    els.alertDetails.classList.add("hidden");
    els.alertDetailText.textContent = "";
  }, { offsetY: -8 });
}

function showAlert({ level = "err", title, message, detail = "", actionLabel = "", onAction = null }) {
  if (!els.alertBanner) return;
  const wasHidden = els.alertBanner.classList.contains("hidden");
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

  if (wasHidden) {
    getMotion().springAnimate(els.alertBanner, {
      fromTransform: "translate3d(0px, -10px, 0px) scale(0.98)",
      toTransform: "translate3d(0px, 0px, 0px) scale(1)",
      fromOpacity: 0,
      toOpacity: 1,
      preset: "snappy",
    });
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
    "INSTAGRAM_LOGIN_REQUIRED",
    "FACEBOOK_LOGIN_REQUIRED",
    "THREADS_LOGIN_REQUIRED",
    "YOUTUBE_LOGIN_REQUIRED",
    "TIKTOK_LOGIN_REQUIRED",
    "NAVER_TV_LOGIN_REQUIRED",
    "KIE_API_KEY_REQUIRED",
    "VIDEO_GEN_ERROR",
    "TIMEOUT",
    "QUOTA_EXCEEDED",
    "NETWORK_ERROR",
    "AI_ERROR",
    "PARSE_ERROR",
    "INVALID_INPUT",
    "IMAGE_FETCH_EMPTY",
    "INVALID_API_KEY",
    "INSUFFICIENT_BALANCE",
    "IMAGE_GEN_ERROR",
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

async function openPostUrlSmart(url, mode = "publish", profileId = null) {
  if (!url) return;
  if (mode === "draft" || isEditorOrAdminUrl(url)) {
    try {
      await invoke("open_in_dedicated_chrome", {
        url,
        businessId: state.selectedBusinessId || null,
        profileId: profileId || null,
      });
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

  if (parsed.code === "KIE_API_KEY_REQUIRED") {
    showAlert({
      level: "warn",
      title: "Kie.ai API 키가 필요합니다",
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: "Kie.ai API 키 입력하기",
      onAction: () => openSettingsModal({ focusKie: true }),
    });
    return parsed;
  }

  if (
    parsed.code === "INSTAGRAM_LOGIN_REQUIRED" ||
    parsed.code === "FACEBOOK_LOGIN_REQUIRED" ||
    parsed.code === "THREADS_LOGIN_REQUIRED" ||
    parsed.code === "YOUTUBE_LOGIN_REQUIRED" ||
    parsed.code === "TIKTOK_LOGIN_REQUIRED" ||
    parsed.code === "NAVER_TV_LOGIN_REQUIRED"
  ) {
    const snsMap = {
      INSTAGRAM_LOGIN_REQUIRED: { id: "instagram", label: "인스타그램" },
      FACEBOOK_LOGIN_REQUIRED: { id: "facebook", label: "페이스북" },
      THREADS_LOGIN_REQUIRED: { id: "threads", label: "쓰레드" },
      YOUTUBE_LOGIN_REQUIRED: { id: "youtube", label: "유튜브" },
      TIKTOK_LOGIN_REQUIRED: { id: "tiktok", label: "틱톡" },
      NAVER_TV_LOGIN_REQUIRED: { id: "naver_tv", label: "네이버TV" },
    };
    const info = snsMap[parsed.code];
    showAlert({
      level: "warn",
      title: `${info.label} 로그인이 필요합니다`,
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: `${info.label} 로그인 창 열기`,
      onAction: () => triggerPlatformLogin(info.id, state.selectedBusinessId || null, null),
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
          : `${getActiveAiCliLabel()} 설치가 필요합니다`,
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

  if (parsed.code === "INVALID_API_KEY" || parsed.code === "INSUFFICIENT_BALANCE") {
    showAlert({
      level: "warn",
      title: parsed.code === "INVALID_API_KEY" ? "이미지 API 키를 확인해 주세요" : "이미지 API 잔액이 부족합니다",
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: "이미지 API 설정 열기",
      onAction: () => openSettingsModal(),
    });
    return parsed;
  }

  const titles = {
    TIMEOUT: "응답 시간이 초과되었습니다",
    QUOTA_EXCEEDED: "AI 사용량 한도에 도달했습니다",
    NETWORK_ERROR: "네트워크 연결을 확인해 주세요",
    PARSE_ERROR: "응답 형식을 읽지 못했습니다",
    INVALID_INPUT: "입력을 확인해 주세요",
    AI_ERROR: `${getActiveAiCliLabel()} 실행 오류`,
    IMAGE_GEN_ERROR: "AI 이미지 생성 오류",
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

  const normalized = typeof guide === "string" ? { summary: guide } : guide;
  const summary = document.createElement("p");
  summary.className = "guide-summary";
  summary.textContent = normalized.summary || "";
  guideEl.appendChild(summary);

  for (const cmd of normalized.commands || []) {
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

  if (Array.isArray(normalized.steps) && normalized.steps.length > 0) {
    const ol = document.createElement("ol");
    ol.className = "guide-steps";
    for (const s of normalized.steps) {
      const li = document.createElement("li");
      li.textContent = String(s || "").replace(/^\s*\d+\.\s*/, "");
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
  if (normalized.download_url) {
    const dlBtn = document.createElement("button");
    dlBtn.type = "button";
    dlBtn.className = "btn btn-secondary btn-sm";
    dlBtn.textContent = "공식 페이지 열기";
    dlBtn.onclick = () => openExternalSafe(normalized.download_url);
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
  if (els.onboardingRecheckBtn) {
    const hasGuidePrimary = Boolean(activeEntry?.extraAction);
    els.onboardingRecheckBtn.classList.toggle("btn-primary", !hasGuidePrimary);
    els.onboardingRecheckBtn.classList.toggle("btn-secondary", hasGuidePrimary);
  }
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
  const effectivePerBlog = checked.length >= 2 && state.perBlogGenerate;
  const currentReady = effectivePerBlog
    ? checked.every((t) => isDraftCurrentForTopic(state.draftsByTarget[t.key], topic))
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
    detailText: "설치된 AI CLI 바이너리를 찾는 중입니다...",
  });
  updateCheckStep(els.checkStepAuth, {
    status: "loading",
    badgeText: "대기 중",
    detailText: "AI CLI 설치 확인 후 계정 로그인 상태를 점검합니다...",
  });

  try {
    const env = await invoke("check_environment");
    state.env = env;
    const activeCliOpt = getActiveAiCliOption(env.active_ai_cli);
    const cliShort = activeCliOpt?.short_label || "AI CLI";
    const cliLabel = activeCliOpt?.label || "AI CLI";
    if (els.checkStepCliLabel) els.checkStepCliLabel.textContent = cliShort;
    if (els.checkStepAuthLabel) els.checkStepAuthLabel.textContent = "계정 인증";
    renderAiCliSelectors();
    populateModelPresetsForCli(env.active_ai_cli);
    if (els.modelInput) {
      els.modelInput.value = getSavedModelForCli(env.active_ai_cli);
    }
    syncTopbarChips();

    const osLabel = env.os === "macos" ? "macOS" : env.os === "windows" ? "Windows" : env.os;
    els.onboardingOsBadge.textContent = osLabel;
    void refreshActiveBrowserProfileInfo();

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
        detailText: `${env.ai_cli.version || cliShort} · ${env.ai_cli.path || ""}`,
      });
    } else {
      state.aiAuthOk = false;
      updateCheckStep(els.checkStepCli, {
        status: "err",
        badgeText: "미설치",
        detailText: `${cliLabel}가 설치되어 있지 않습니다.`,
        guide: env.ai_cli.install_guide,
      });
      updateCheckStep(els.checkStepAuth, {
        status: "warn",
        badgeText: "대기",
        detailText: `먼저 ${cliLabel}를 설치해 주세요.`,
      });
    }

    updateOnboardingProgress(passed);

    if (env.ai_cli.installed) {
      updateCheckStep(els.checkStepAuth, {
        status: "loading",
        badgeText: "확인 중",
        detailText: `${cliLabel} 로그인 세션을 확인하고 있습니다...`,
      });

      const auth = await invoke("verify_ai_auth", { provider: env.active_ai_cli });
      if (auth.authenticated) {
        state.aiAuthOk = true;
        passed += 1;
        updateCheckStep(els.checkStepAuth, {
          status: "ok",
          badgeText: "완료",
          detailText: auth.message || `${cliLabel} 인증이 확인되었습니다.`,
        });
      } else {
        state.aiAuthOk = false;
        updateCheckStep(els.checkStepAuth, {
          status: "warn",
          badgeText: "로그인 필요",
          detailText: auth.message || `${cliLabel} 로그인을 완료해 주세요.`,
          guide: env.agy_login_guide,
          extraAction: {
            label: "터미널에서 로그인 열기",
            onClick: triggerAiLoginFromOnboarding,
          },
        });
      }
      updateOnboardingProgress(passed);
    }

    renderAiCliSelectors();
    updateEnvStatusButton();
    renderPlatformList();
    syncActionButtonsState();

    if (passed === 3) {
      els.onboardingSubtitle.textContent = "모든 준비가 완료되었습니다! 잠시 후 작업 화면으로 이동합니다.";
      els.onboardingEnterBtn.classList.remove("hidden");
      els.onboardingSkipBtn.classList.add("hidden");
      appendLog(`환경 점검 완료 — Chrome 및 ${cliLabel} 준비됨`);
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
    const msg = await invoke("open_ai_login", { provider: getActiveAiCliId() });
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
  const key = getProfileKey(state.selectedBusinessId);
  state.targetPrefsByProfile[key] = state.targetPrefs;
  localStorage.setItem(
    STORAGE_KEYS.targetPrefsByProfile,
    JSON.stringify(state.targetPrefsByProfile)
  );
  if (!state.selectedBusinessId) {
    localStorage.setItem(STORAGE_KEYS.targetPrefs, JSON.stringify(state.targetPrefs));
  }
}

function persistManualTistoryBlogs() {
  const key = getProfileKey(state.selectedBusinessId);
  state.manualTistoryBlogsByProfile[key] = state.manualTistoryBlogs;
  localStorage.setItem(
    STORAGE_KEYS.manualTistoryBlogsByProfile,
    JSON.stringify(state.manualTistoryBlogsByProfile)
  );
  if (!state.selectedBusinessId) {
    localStorage.setItem(STORAGE_KEYS.manualTistoryBlogs, JSON.stringify(state.manualTistoryBlogs));
  }
}

function syncActiveProfileState(businessId) {
  const key = getProfileKey(businessId);
  if (!state.authByProfile[key]) {
    state.authByProfile[key] = emptyAuthPair();
  }
  if (!state.targetPrefsByProfile[key] || typeof state.targetPrefsByProfile[key] !== "object") {
    state.targetPrefsByProfile[key] = {};
  }
  if (!Array.isArray(state.manualTistoryBlogsByProfile[key])) {
    state.manualTistoryBlogsByProfile[key] = [];
  }
  state.auth = state.authByProfile[key];
  state.targetPrefs = state.targetPrefsByProfile[key];
  state.manualTistoryBlogs = state.manualTistoryBlogsByProfile[key];
}

async function refreshActiveBrowserProfileInfo() {
  const biz = getSelectedBusiness();
  const bizId = state.selectedBusinessId || null;
  const blogProfId = getDefaultBrowserProfileForChannel(bizId, "blog") || null;
  const blogProf = blogProfId
    ? (biz?.extra_profiles || []).find((ep) => ep.id === blogProfId) || null
    : null;
  if (els.activeBrowserProfilePill) {
    setPillState(
      els.activeBrowserProfilePill,
      biz ? "accent" : "neutral",
      biz
        ? blogProf
          ? `프로필: ${biz.name} · ${blogProf.label}`
          : `프로필: ${biz.name}`
        : "프로필: 미지정 (기본)"
    );
  }
  try {
    const info = await invoke("get_browser_profile_info", {
      businessId: bizId,
      profileId: blogProfId,
    });
    if (els.profileDirText && info?.profile_dir) {
      els.profileDirText.textContent = info.profile_dir;
    }
  } catch (_) {
    // Fallback ignored if env not checked yet
  }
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
  const blogProfId = getDefaultBrowserProfileForChannel(state.selectedBusinessId, "blog");
  if (blogProfId) {
    const biz = getSelectedBusiness();
    const ep = (biz?.extra_profiles || []).find((p) => p.id === blogProfId);
    const defaultKey =
      ep && ep.platform === "tistory"
        ? `tistory:profile:${blogProfId}:auto`
        : `naver:profile:${blogProfId}`;
    return {
      checked: key === defaultKey,
      category: "",
      presetId: "",
    };
  }
  return {
    checked: key === "naver:default",
    category: "",
    presetId: "",
  };
}

function applyBlogDefaultProfilePref(bizId, prevProfId, nextProfId) {
  const key = getProfileKey(bizId);
  if (!state.targetPrefsByProfile[key] || typeof state.targetPrefsByProfile[key] !== "object") {
    state.targetPrefsByProfile[key] = {};
  }
  const prefs = state.targetPrefsByProfile[key];
  const biz = state.businesses.find((b) => b.id === bizId);
  const keyForProf = (pid) => {
    if (!pid) return "naver:default";
    const ep = (biz?.extra_profiles || []).find((p) => p.id === pid);
    return ep && ep.platform === "tistory"
      ? `tistory:profile:${pid}:auto`
      : `naver:profile:${pid}`;
  };
  const oldKey = keyForProf(prevProfId);
  const newKey = keyForProf(nextProfId);
  if (oldKey !== newKey && prefs[oldKey]) {
    prefs[oldKey] = { ...prefs[oldKey], checked: false };
  }
  prefs[newKey] = {
    ...(prefs[newKey] || { category: "", presetId: "" }),
    checked: true,
  };
  if (getProfileKey(state.selectedBusinessId) === key) {
    state.targetPrefs = prefs;
    persistTargetPrefs();
  } else {
    localStorage.setItem(STORAGE_KEYS.targetPrefsByProfile, JSON.stringify(state.targetPrefsByProfile));
  }
}

function updateTargetPref(key, patch) {
  const next = { ...getTargetPref(key), ...patch };
  state.targetPrefs[key] = next;
  persistTargetPrefs();
  return next;
}

async function addExtraProfile(businessId, platformId, rawLabel = "", rawNote = "") {
  const cleanBiz = String(businessId || "").trim() || null;
  const cleanPlat = String(platformId || "all").trim().toLowerCase() || "all";
  const platMeta =
    ALL_UPLOAD_PLATFORMS.find((p) => p.id === cleanPlat) || {
      id: cleanPlat,
      label: cleanPlat === "all" ? "범용" : cleanPlat,
      short: cleanPlat === "all" ? "범용" : cleanPlat,
    };
  const existing = getExtraProfilesFor(cleanBiz, cleanPlat === "all" ? null : cleanPlat);
  const label =
    String(rawLabel || "").trim() ||
    `${platMeta.short || platMeta.label} 프로필 ${existing.length + 2}`;
  const note = String(rawNote || "").trim();
  const newProfile = {
    id: `acc_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
    platform: cleanPlat,
    label,
    account: null,
    note,
    accounts: {},
  };

  if (cleanBiz) {
    const biz = state.businesses.find((b) => b.id === cleanBiz);
    if (!biz) return null;
    const nextExtras = [...(biz.extra_profiles || []), newProfile];
    const saved = await invoke("upsert_business", {
      profile: {
        ...biz,
        extra_profiles: nextExtras,
        updated_at: Date.now(),
      },
    });
    const idx = state.businesses.findIndex((b) => b.id === saved.id);
    if (idx >= 0) {
      state.businesses[idx] = saved;
    }
  } else {
    const list = Array.isArray(state.defaultExtraProfiles) ? state.defaultExtraProfiles : [];
    state.defaultExtraProfiles = [...list, newProfile];
    localStorage.setItem(STORAGE_KEYS.defaultExtraProfiles, JSON.stringify(state.defaultExtraProfiles));
  }

  if ((state.selectedBusinessId || null) === cleanBiz && (cleanPlat === "naver" || cleanPlat === "tistory")) {
    const autoKey =
      cleanPlat === "naver"
        ? `naver:profile:${newProfile.id}`
        : `tistory:profile:${newProfile.id}:auto`;
    updateTargetPref(autoKey, { checked: true });
  }

  renderPlatformList();
  syncSelectionUi();
  if (cleanBiz && state.editingBusinessId === cleanBiz) {
    void renderBusinessProfileSection();
  }
  window.CardNewsStudio?.onSharedStateChanged?.();
  window.ShortsStudio?.onSharedStateChanged?.();
  window.MotionStudio?.onSharedStateChanged?.();
  window.SchedulerStudio?.onSharedStateChanged?.();
  window.AgentStudio?.onSharedStateChanged?.();
  showToast(`'${label}' 전용 브라우저 프로필을 만들었습니다. 원하는 플랫폼에서 로그인해 주세요.`);
  return newProfile;
}

async function removeExtraProfile(businessId, profileId) {
  const cleanBiz = String(businessId || "").trim() || null;
  const cleanProf = String(profileId || "").trim();
  if (!cleanProf) return;

  if (cleanBiz) {
    const biz = state.businesses.find((b) => b.id === cleanBiz);
    if (!biz) return;
    const nextExtras = (biz.extra_profiles || []).filter((p) => p.id !== cleanProf);
    const saved = await invoke("upsert_business", {
      profile: {
        ...biz,
        extra_profiles: nextExtras,
        updated_at: Date.now(),
      },
    });
    const idx = state.businesses.findIndex((b) => b.id === saved.id);
    if (idx >= 0) {
      state.businesses[idx] = saved;
    }
  } else {
    state.defaultExtraProfiles = (state.defaultExtraProfiles || []).filter((p) => p.id !== cleanProf);
    localStorage.setItem(STORAGE_KEYS.defaultExtraProfiles, JSON.stringify(state.defaultExtraProfiles));
    try {
      await invoke("delete_browser_profile_dir", { businessId: null, profileId: cleanProf });
    } catch (_) {}
  }

  delete state.authByProfile[getProfileKey(cleanBiz, cleanProf)];
  const prefOwnerKey = getProfileKey(cleanBiz, null);
  const ownerPrefs = state.targetPrefsByProfile[prefOwnerKey];
  if (ownerPrefs && typeof ownerPrefs === "object") {
    const marker = `:profile:${cleanProf}`;
    for (const k of Object.keys(ownerPrefs)) {
      if (k === `naver:profile:${cleanProf}` || k.startsWith(`tistory${marker}:`)) {
        delete ownerPrefs[k];
      }
    }
    localStorage.setItem(STORAGE_KEYS.targetPrefsByProfile, JSON.stringify(state.targetPrefsByProfile));
    if (!cleanBiz) {
      localStorage.setItem(STORAGE_KEYS.targetPrefs, JSON.stringify(ownerPrefs));
    }
  }

  renderPlatformList();
  syncSelectionUi();
  if (cleanBiz && state.editingBusinessId === cleanBiz) {
    void renderBusinessProfileSection();
  }
  window.SchedulerStudio?.onSharedStateChanged?.();
  showToast("추가 계정 프로필을 삭제했습니다.");
}

function targetsForPlatform(platformId) {
  const meta = getPlatformMeta(platformId);
  const auth = state.auth[platformId] || { blogs: [] };
  const bizId = state.selectedBusinessId || null;
  const extras = getExtraProfilesFor(bizId, platformId);

  if (platformId === "naver") {
    const discovered = auth.blogs && auth.blogs.length > 0 ? auth.blogs[0] : null;
    const rawHost = discovered?.url ? discovered.url.replace(/^https?:\/\//, "") : "blog.naver.com";
    const list = [
      {
        key: "naver:default",
        platform: "naver",
        platformLabel: meta.label,
        name:
          discovered?.name && discovered.name !== "내 네이버 블로그"
            ? `내 블로그 (${discovered.name})`
            : extras.length > 0
              ? "기본 네이버 블로그"
              : "내 네이버 블로그",
        shortUrl: extras.length > 0 && !discovered?.url ? `${rawHost} · 기본 프로필` : rawHost,
        blogUrl: null,
        profileId: null,
        profileLabel: null,
        isExtraProfile: false,
        isManual: false,
      },
    ];
    for (const prof of extras) {
      const profAuth = getAuthForProfile(bizId, prof.id, "naver");
      const profBlog = profAuth.blogs && profAuth.blogs.length > 0 ? profAuth.blogs[0] : null;
      const acctLabel = profAuth.account || prof.account || "";
      const urlText = profBlog?.url
        ? profBlog.url.replace(/^https?:\/\//, "")
        : acctLabel
          ? `blog.naver.com · ${acctLabel}`
          : "별도 브라우저 프로필";
      list.push({
        key: `naver:profile:${prof.id}`,
        platform: "naver",
        platformLabel: meta.label,
        name:
          profBlog?.name && profBlog.name !== "내 네이버 블로그"
            ? `${prof.label} (${profBlog.name})`
            : prof.label,
        shortUrl: urlText,
        blogUrl: null,
        profileId: prof.id,
        profileLabel: prof.label,
        extraProfile: prof,
        isExtraProfile: true,
        isManual: false,
      });
    }
    return list;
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
        profileId: null,
        profileLabel: null,
        isExtraProfile: false,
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
        profileId: null,
        profileLabel: null,
        isExtraProfile: false,
        isManual: true,
      });
    }
    if (list.length === 0) {
      list.push({
        key: "tistory:auto",
        platform: "tistory",
        platformLabel: meta.label,
        name: extras.length > 0 ? "기본 티스토리 블로그" : "기본 티스토리 블로그",
        shortUrl: "확인 시 자동 감지",
        blogUrl: null,
        profileId: null,
        profileLabel: null,
        isExtraProfile: false,
        isManual: false,
      });
    }
    for (const prof of extras) {
      const profAuth = getAuthForProfile(bizId, prof.id, "tistory");
      const profBlogs = Array.isArray(profAuth.blogs) ? profAuth.blogs : [];
      if (profBlogs.length > 0) {
        for (const b of profBlogs) {
          if (!b?.url) continue;
          list.push({
            key: `tistory:profile:${prof.id}:${b.url}`,
            platform: "tistory",
            platformLabel: meta.label,
            name: b.name || b.url.replace(/^https?:\/\//, ""),
            shortUrl: b.url.replace(/^https?:\/\//, ""),
            blogUrl: b.url,
            profileId: prof.id,
            profileLabel: prof.label,
            extraProfile: prof,
            isExtraProfile: true,
            isManual: false,
          });
        }
      } else {
        list.push({
          key: `tistory:profile:${prof.id}:auto`,
          platform: "tistory",
          platformLabel: meta.label,
          name: `${prof.label} 블로그`,
          shortUrl: profAuth.account || prof.account || "확인 시 자동 감지",
          blogUrl: null,
          profileId: prof.id,
          profileLabel: prof.label,
          extraProfile: prof,
          isExtraProfile: true,
          isManual: false,
        });
      }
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

function clearConfirmDeleteProfile() {
  state.confirmDeleteProfileKey = null;
  if (state.confirmDeleteProfileTimer) {
    clearTimeout(state.confirmDeleteProfileTimer);
    state.confirmDeleteProfileTimer = null;
  }
}

function buildExtraProfileActionControls(bizId, prof, platId, { compact = false } = {}) {
  const chromeReady = Boolean(state.env?.chrome?.installed);
  const profAuth = getAuthForProfile(bizId, prof.id, platId);
  const isOk = profAuth.status === "ok";

  const badge = document.createElement("span");
  const [kind, label] = formatAuthBadge(profAuth);
  setPillState(badge, kind, label);

  const loginBtn = document.createElement("button");
  loginBtn.type = "button";
  loginBtn.className = isOk
    ? "btn btn-ghost btn-sm"
    : profAuth.status === "warn"
      ? "btn btn-primary btn-sm"
      : "btn btn-secondary btn-sm";
  loginBtn.textContent = isOk ? "재로그인" : "로그인 창";
  loginBtn.disabled = !chromeReady || state.busyLoginCheck;
  loginBtn.onclick = () => triggerPlatformLogin(platId, bizId, prof.id);

  const checkBtn = document.createElement("button");
  checkBtn.type = "button";
  checkBtn.className = isOk ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
  checkBtn.textContent = isOk ? "↻" : "확인";
  checkBtn.title = "이 계정의 로그인 상태 확인";
  checkBtn.disabled = !chromeReady || state.busyLoginCheck;
  checkBtn.onclick = () => checkPlatformLoginState(platId, bizId, prof.id);

  const delKey = `${bizId || "__default__"}:${prof.id}`;
  const delBtn = document.createElement("button");
  delBtn.type = "button";
  delBtn.className = "btn btn-ghost btn-sm";
  delBtn.textContent = state.confirmDeleteProfileKey === delKey ? "삭제?" : compact ? "×" : "삭제";
  delBtn.title = "이 추가 계정 프로필 삭제";
  delBtn.onclick = async () => {
    if (state.confirmDeleteProfileKey !== delKey) {
      clearConfirmDeleteProfile();
      state.confirmDeleteProfileKey = delKey;
      delBtn.textContent = "삭제?";
      state.confirmDeleteProfileTimer = setTimeout(() => {
        clearConfirmDeleteProfile();
        delBtn.textContent = compact ? "×" : "삭제";
      }, 2800);
      return;
    }
    clearConfirmDeleteProfile();
    await removeExtraProfile(bizId, prof.id);
  };

  return { badge, loginBtn, checkBtn, delBtn };
}

function buildTargetRowEl(target, bizId) {
  const pref = getTargetPref(target.key);
  const row = document.createElement("div");
  row.className = `blog-target-row${target.isExtraProfile ? " is-extra-profile" : ""}`;

  const checkLabel = document.createElement("label");
  checkLabel.className = "blog-check";
  const cb = document.createElement("input");
  cb.type = "checkbox";
  cb.checked = pref.checked;

  const blogName = document.createElement("span");
  blogName.className = "blog-name";
  blogName.textContent = target.name;
  const blogUrl = document.createElement("span");
  blogUrl.className = "blog-url";
  blogUrl.textContent = `(${target.shortUrl})`;
  checkLabel.append(cb, blogName, blogUrl);

  const rowMeta = document.createElement("div");
  rowMeta.className = `blog-meta${pref.checked ? "" : " hidden"}`;

  cb.onchange = () => {
    saveCurrentEditorToDraft();
    updateTargetPref(target.key, { checked: cb.checked });
    rowMeta.classList.toggle("hidden", !cb.checked);
    syncSelectionUi();
  };

  const catInput = document.createElement("input");
  catInput.type = "text";
  catInput.className = "blog-cat-input";
  catInput.placeholder = "카테고리 (선택)";
  catInput.value = pref.category;
  catInput.title = `${target.name} 카테고리`;
  catInput.oninput = () => {
    updateTargetPref(target.key, { category: catInput.value.trim() });
  };
  rowMeta.appendChild(catInput);

  const visibleList = getVisiblePresetListForBusiness(state.selectedBusinessId);
  if (visibleList.length > 0) {
    const presetSel = document.createElement("select");
    presetSel.className = "blog-preset-select";
    presetSel.title = `${target.name} 지시사항 프리셋`;
    const defaultOpt = document.createElement("option");
    defaultOpt.value = "";
    defaultOpt.textContent = "공통 지시사항";
    presetSel.appendChild(defaultOpt);
    for (const p of visibleList) {
      const opt = document.createElement("option");
      opt.value = p.id;
      opt.textContent = p.business_id ? `[업체] ${p.name}` : p.name;
      presetSel.appendChild(opt);
    }
    const presetExists = visibleList.some((p) => p.id === pref.presetId);
    presetSel.value = presetExists ? pref.presetId : "";
    if (pref.presetId && !presetExists) {
      updateTargetPref(target.key, { presetId: "" });
    }
    presetSel.onchange = () => {
      updateTargetPref(target.key, { presetId: presetSel.value });
    };
    rowMeta.appendChild(presetSel);
  }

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
    rowMeta.appendChild(rmBtn);
  }

  if (target.isExtraProfile && target.platform === "naver" && target.extraProfile) {
    const { badge, loginBtn, checkBtn, delBtn } = buildExtraProfileActionControls(
      bizId,
      target.extraProfile,
      "naver",
      { compact: true }
    );
    const profActions = document.createElement("div");
    profActions.className = "blog-row-actions";
    profActions.append(badge, loginBtn, checkBtn, delBtn);
    row.append(checkLabel, profActions, rowMeta);
  } else {
    row.append(checkLabel, rowMeta);
  }

  return row;
}

function renderPlatformList() {
  els.platformAccountsList.innerHTML = "";
  const chromeReady = Boolean(state.env?.chrome?.installed);
  const bizId = state.selectedBusinessId || null;

  for (const plat of PLATFORMS) {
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

    const isLoggedOk = auth.status === "ok";
    const loginBtn = document.createElement("button");
    loginBtn.type = "button";
    loginBtn.className = isLoggedOk
      ? "btn btn-ghost btn-sm"
      : auth.status === "warn"
        ? "btn btn-primary btn-sm"
        : "btn btn-secondary btn-sm";
    loginBtn.textContent = isLoggedOk ? "재로그인" : "로그인 창";
    loginBtn.disabled = !chromeReady || state.busyLoginCheck;
    loginBtn.onclick = () => triggerPlatformLogin(plat.id);

    const checkBtn = document.createElement("button");
    checkBtn.type = "button";
    checkBtn.className = isLoggedOk ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
    checkBtn.textContent = isLoggedOk ? "↻" : "확인";
    checkBtn.title = "로그인 상태 다시 확인";
    checkBtn.disabled = !chromeReady || state.busyLoginCheck;
    checkBtn.onclick = () => checkPlatformLoginState(plat.id);

    actions.append(loginBtn, checkBtn);
    head.append(titleWrap, actions);
    card.appendChild(head);

    const blogList = document.createElement("div");
    blogList.className = "blog-target-list";
    const allPlatTargets = targetsForPlatform(plat.id);
    const defaultTargets = allPlatTargets.filter((t) => !t.isExtraProfile);
    for (const target of defaultTargets) {
      blogList.appendChild(buildTargetRowEl(target, bizId));
    }

    if (plat.id === "naver") {
      for (const target of allPlatTargets.filter((t) => t.isExtraProfile)) {
        blogList.appendChild(buildTargetRowEl(target, bizId));
      }
    } else {
      const extras = getExtraProfilesFor(bizId, plat.id);
      for (const prof of extras) {
        const extraHead = document.createElement("div");
        extraHead.className = "platform-extra-header";
        const extraTitle = document.createElement("div");
        extraTitle.className = "platform-extra-title";
        const extraName = document.createElement("span");
        extraName.textContent = prof.label;
        const controls = buildExtraProfileActionControls(bizId, prof, plat.id, { compact: true });
        extraTitle.append(extraName, controls.badge);
        const extraBtns = document.createElement("div");
        extraBtns.className = "blog-row-actions";
        extraBtns.append(controls.loginBtn, controls.checkBtn, controls.delBtn);
        extraHead.append(extraTitle, extraBtns);
        blogList.appendChild(extraHead);

        for (const target of allPlatTargets.filter((t) => t.profileId === prof.id)) {
          blogList.appendChild(buildTargetRowEl(target, bizId));
        }
      }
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
          setStepError(2, "예: myblog 또는 https://myblog.tistory.com 형식으로 입력해 주세요.");
          getMotion().springShake(input);
          input.focus();
          return;
        }
        clearAlert();
        setStepError(2, "");
        const prevManual = [...state.manualTistoryBlogs];
        const prevPrefs = { ...state.targetPrefs };
        const key = `tistory:${parsed.url}`;
        const alreadyKnown = targetsForPlatform("tistory").some(
          (t) => !t.isExtraProfile && t.blogUrl === parsed.url
        );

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
            setStepError(2, check?.message || "올바른 티스토리 주소를 입력해 주세요.");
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
          setStepError(2, String(err));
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

    const addAccountRow = document.createElement("div");
    addAccountRow.className = "platform-add-account-row";
    if (state.openAddAccountPlatform === plat.id) {
      const form = document.createElement("div");
      form.className = "platform-add-account-form";
      const aliasInput = document.createElement("input");
      aliasInput.type = "text";
      aliasInput.placeholder = "계정 별칭 (예: 서브계정 1 · 비워두면 자동)";
      const submitBtn = document.createElement("button");
      submitBtn.type = "button";
      submitBtn.className = "btn btn-primary btn-sm";
      submitBtn.textContent = "추가";
      const cancelBtn = document.createElement("button");
      cancelBtn.type = "button";
      cancelBtn.className = "btn btn-ghost btn-sm";
      cancelBtn.textContent = "취소";

      const submitExtra = async () => {
        submitBtn.disabled = true;
        try {
          state.openAddAccountPlatform = null;
          await addExtraProfile(bizId, plat.id, aliasInput.value);
        } catch (err) {
          presentParsedError(err, "추가 계정 프로필 생성 실패");
          renderPlatformList();
        }
      };
      submitBtn.onclick = submitExtra;
      cancelBtn.onclick = () => {
        state.openAddAccountPlatform = null;
        renderPlatformList();
      };
      aliasInput.onkeydown = (e) => {
        if (e.isComposing || e.keyCode === 229) return;
        if (e.key === "Enter") {
          e.preventDefault();
          e.stopPropagation();
          void submitExtra();
        } else if (e.key === "Escape") {
          state.openAddAccountPlatform = null;
          renderPlatformList();
        }
      };
      form.append(aliasInput, submitBtn, cancelBtn);
      addAccountRow.appendChild(form);
      setTimeout(() => aliasInput.focus(), 20);
    } else {
      const toggleAddBtn = document.createElement("button");
      toggleAddBtn.type = "button";
      toggleAddBtn.className = "btn btn-ghost btn-sm";
      toggleAddBtn.textContent = `+ 다른 ${plat.label} 계정 추가`;
      toggleAddBtn.title = `같은 업체에서 다른 ${plat.label} 아이디를 쓰기 위해 별도 Chrome 프로필을 추가합니다`;
      toggleAddBtn.onclick = () => {
        state.openAddAccountPlatform = plat.id;
        renderPlatformList();
      };
      addAccountRow.appendChild(toggleAddBtn);
    }
    card.appendChild(addAccountRow);

    els.platformAccountsList.appendChild(card);
  }

  els.checkAllLoginBtn.disabled = !chromeReady || state.busyLoginCheck;
}

async function triggerPlatformLogin(platformId, overrideBusinessId = undefined, overrideProfileId = null) {
  const meta = getPlatformMeta(platformId);
  const bizId = overrideBusinessId !== undefined ? overrideBusinessId : state.selectedBusinessId || null;
  const profId = overrideProfileId ? String(overrideProfileId).trim() : null;
  const bizName = bizId ? state.businesses.find((b) => b.id === bizId)?.name : null;
  const extraProf = profId ? getExtraProfilesFor(bizId, platformId).find((p) => p.id === profId) : null;
  const baseLabel = bizName ? `${bizName} 전용` : "미지정 (기본)";
  const profileLabel = extraProf ? `${baseLabel} · ${extraProf.label}` : baseLabel;
  try {
    const msg = await invoke("open_login_browser", {
      platform: platformId,
      businessId: bizId,
      profileId: profId,
    });
    showAlert({
      level: "info",
      title: `${profileLabel} 프로필에서 ${meta.label} 로그인을 진행해 주세요`,
      message: msg,
      actionLabel: `${meta.label} 로그인 상태 확인`,
      onAction: () => checkPlatformLoginState(platformId, bizId, profId),
    });
    appendLog(`[${profileLabel}] ${msg}`);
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

function migrateExtraTistoryPrefIfNeeded(profileId, blogs) {
  if (!profileId || !Array.isArray(blogs) || blogs.length === 0) return;
  const autoKey = `tistory:profile:${profileId}:auto`;
  const autoPref = state.targetPrefs[autoKey];
  const firstKey = `tistory:profile:${profileId}:${blogs[0].url}`;
  if (autoPref && autoPref.checked && !state.targetPrefs[firstKey]) {
    state.targetPrefs[firstKey] = { ...autoPref };
    state.targetPrefs[autoKey] = { ...autoPref, checked: false };
    persistTargetPrefs();
  }
  if (state.draftsByTarget[autoKey] && !state.draftsByTarget[firstKey]) {
    state.draftsByTarget[firstKey] = state.draftsByTarget[autoKey];
    delete state.draftsByTarget[autoKey];
  }
}

async function checkSinglePlatformLogin(
  platformId,
  showPromptAlert = true,
  overrideBusinessId = undefined,
  overrideProfileId = null
) {
  const meta = getPlatformMeta(platformId);
  const bizId = overrideBusinessId !== undefined ? overrideBusinessId : state.selectedBusinessId || null;
  const profId = overrideProfileId ? String(overrideProfileId).trim() : null;
  const profileKey = getProfileKey(bizId, profId);
  const targetAuth = ensureAuthForProfile(bizId, profId);
  const isCurrentBase = profileKey === getProfileKey(state.selectedBusinessId, null);
  const isSelectedWorkspace = (bizId || null) === (state.selectedBusinessId || null);

  targetAuth[platformId] = { ...targetAuth[platformId], status: "loading" };
  if (isCurrentBase) {
    state.auth = targetAuth;
  }
  if (isSelectedWorkspace) {
    renderPlatformList();
  }

  try {
    const res = await invoke("check_platform_login", {
      platform: platformId,
      businessId: bizId,
      profileId: profId,
    });
    const loggedIn = Boolean(res?.logged_in);
    const account = res?.account || null;
    const blogs = Array.isArray(res?.blogs) ? res.blogs : [];
    targetAuth[platformId] = {
      status: loggedIn ? "ok" : "warn",
      account,
      blogs,
    };
    if (isCurrentBase) {
      state.auth = targetAuth;
      if (platformId === "tistory") {
        migrateAutoTistoryPrefIfNeeded(blogs);
      }
    } else if (profId && isSelectedWorkspace && platformId === "tistory") {
      migrateExtraTistoryPrefIfNeeded(profId, blogs);
    }

    if (profId && account) {
      if (bizId) {
        const biz = state.businesses.find((b) => b.id === bizId);
        const prof = biz?.extra_profiles?.find((p) => p.id === profId);
        if (prof && prof.account !== account) {
          prof.account = account;
          void invoke("upsert_business", {
            profile: { ...biz, updated_at: Date.now() },
          }).catch(() => {});
        }
      } else {
        const prof = (state.defaultExtraProfiles || []).find((p) => p.id === profId);
        if (prof && prof.account !== account) {
          prof.account = account;
          localStorage.setItem(
            STORAGE_KEYS.defaultExtraProfiles,
            JSON.stringify(state.defaultExtraProfiles)
          );
        }
      }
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
          onAction: () => triggerPlatformLogin(platformId, bizId, profId),
        });
      }
    }
    return loggedIn;
  } catch (err) {
    targetAuth[platformId] = { ...targetAuth[platformId], status: "err" };
    if (isCurrentBase) state.auth = targetAuth;
    if (showPromptAlert) {
      presentParsedError(err, `${meta.label} 로그인 상태 확인 실패`, platformId);
    }
    appendLog(`${meta.label} 로그인 상태 확인 실패: ${err}`);
    return false;
  } finally {
    if (isSelectedWorkspace) {
      renderPlatformList();
      syncSelectionUi();
    }
    if (bizId && bizId === state.editingBusinessId) {
      void renderBusinessProfileSection();
    }
  }
}

async function checkPlatformLoginState(
  platformId,
  overrideBusinessId = undefined,
  overrideProfileId = null
) {
  if (state.busyLoginCheck) return;
  state.busyLoginCheck = true;
  renderPlatformList();
  try {
    await checkSinglePlatformLogin(platformId, true, overrideBusinessId, overrideProfileId);
  } finally {
    state.busyLoginCheck = false;
    renderPlatformList();
    syncSelectionUi();
  }
}

async function checkAllPlatformLogins({ silent = false, businessId = undefined } = {}) {
  if (state.busyLoginCheck) return;
  const bizId = businessId !== undefined ? businessId : state.selectedBusinessId || null;
  state.busyLoginCheck = true;
  if (!silent) clearAlert();
  renderPlatformList();
  try {
    const missing = [];
    for (const plat of PLATFORMS) {
      const ok = await checkSinglePlatformLogin(plat.id, false, bizId, null);
      if (!ok) missing.push({ plat, profId: null, label: plat.label });
    }
    for (const prof of getExtraProfilesFor(bizId)) {
      const plat = getPlatformMeta(prof.platform);
      const ok = await checkSinglePlatformLogin(prof.platform, false, bizId, prof.id);
      if (!ok) missing.push({ plat, profId: prof.id, label: `${plat.label} (${prof.label})` });
    }
    if (!silent) {
      if (missing.length > 0) {
        showAlert({
          level: "warn",
          title: `${missing.map((m) => m.label).join(", ")} 로그인이 필요합니다`,
          message: "로그인 창 열기로 세션을 저장한 뒤 다시 확인을 눌러주세요.",
          actionLabel: `${missing[0].label} 로그인 창 열기`,
          onAction: () => triggerPlatformLogin(missing[0].plat.id, bizId, missing[0].profId),
        });
      } else {
        clearAlert();
      }
    }
  } finally {
    state.busyLoginCheck = false;
    renderPlatformList();
    syncSelectionUi();
    if (bizId && bizId === state.editingBusinessId) {
      void renderBusinessProfileSection();
    }
  }
}

// ---------- Drafts & Collapsible Editor Summary ----------

function getEmptyDraft() {
  return { title: "", html: "", tags: "", topic: "" };
}

function getActiveDraft() {
  return state.perBlogGenerate
    ? state.draftsByTarget[state.activeDraftKey] || getEmptyDraft()
    : state.sharedDraft || getEmptyDraft();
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
  parts.push(state.editorExpanded ? "접기를 눌러 닫기" : "글·이미지 보기를 눌러 확인/수정");
  els.editorSummaryMeta.textContent = parts.join(" · ");

  renderEditorSummaryThumbs();
  const activePost = getCurrentActivePostRecord();
  renderUploadBadges(activePost?.uploads || [], els.editorSummaryUploads);

  if (els.savePostBtn) {
    if (state.editorDirty) {
      els.savePostBtn.textContent = "지금 저장";
      els.savePostBtn.className = "btn btn-secondary btn-sm";
      els.savePostBtn.disabled = false;
    } else if (activePost) {
      els.savePostBtn.textContent = "자동 저장됨";
      els.savePostBtn.className = "btn btn-ghost btn-sm";
      els.savePostBtn.disabled = true;
    } else {
      els.savePostBtn.textContent = "보관함에 저장";
      els.savePostBtn.className = "btn btn-ghost btn-sm";
      els.savePostBtn.disabled = true;
    }
  }
  if (els.toggleConfirmPostBtn) {
    if (activePost) {
      els.toggleConfirmPostBtn.classList.remove("hidden");
      els.toggleConfirmPostBtn.disabled = false;
      const isConfirmed = Boolean(activePost.confirmed);
      els.toggleConfirmPostBtn.textContent = isConfirmed ? "✓ 승인됨 (스케줄 대기)" : "발행 승인";
      els.toggleConfirmPostBtn.className = isConfirmed
        ? "btn btn-success btn-sm"
        : "btn btn-secondary btn-sm";
    } else {
      els.toggleConfirmPostBtn.classList.add("hidden");
    }
  }
  syncEditorCardVisibility();
}

function renderEditorSummaryThumbs() {
  if (!els.editorSummaryThumbs) return;
  const imgs = getActiveImages();
  els.editorSummaryThumbs.innerHTML = "";
  if (!imgs || imgs.length === 0) {
    els.editorSummaryThumbs.classList.add("hidden");
    return;
  }
  els.editorSummaryThumbs.classList.remove("hidden");
  const maxShow = 4;
  imgs.slice(0, maxShow).forEach((path, i) => {
    const meta = state.imageMeta[path];
    if (meta?.thumb) {
      const el = document.createElement("img");
      el.className = "editor-summary-thumb";
      el.src = meta.thumb;
      el.alt = meta.title || `이미지 ${i + 1}`;
      els.editorSummaryThumbs.appendChild(el);
    }
  });
  if (imgs.length > maxShow) {
    const more = document.createElement("span");
    more.className = "editor-summary-thumb-more";
    more.textContent = `+${imgs.length - maxShow}`;
    els.editorSummaryThumbs.appendChild(more);
  }
}

function updateStartButtonLabel() {
  const topic = els.topicInput.value.trim();
  const checked = getCheckedTargets();
  const effectivePerBlog = checked.length >= 2 && state.perBlogGenerate;
  const allReady = effectivePerBlog
    ? checked.every((t) => isDraftCurrentForTopic(state.draftsByTarget[t.key], topic))
    : isDraftCurrentForTopic(state.sharedDraft, topic);
  const hasAny = effectivePerBlog
    ? checked.some((t) => isDraftReady(state.draftsByTarget[t.key]))
    : isDraftReady(state.sharedDraft);

  if (allReady) {
    els.startBtnLabel.textContent = "선택한 블로그에 업로드";
    if (els.generateOnlyBtn) els.generateOnlyBtn.textContent = "새 글로 다시 생성";
  } else if (hasAny) {
    els.startBtnLabel.textContent = "선택 · 블로그 업로드";
    if (els.generateOnlyBtn) els.generateOnlyBtn.textContent = "AI 글 생성";
  } else {
    els.startBtnLabel.textContent = "생성 · 블로그 업로드";
    if (els.generateOnlyBtn) els.generateOnlyBtn.textContent = "AI 글 생성";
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

  if (checked.length >= 2) {
    state.perBlogGenerate = localStorage.getItem(STORAGE_KEYS.perBlogGenerate) !== "false";
    els.blogScopeBar?.classList.remove("hidden");
    const targetRadio = document.querySelector(
      `input[name="blog-scope"][value="${state.perBlogGenerate ? "per_blog" : "shared"}"]`
    );
    if (targetRadio) targetRadio.checked = true;
  } else {
    state.perBlogGenerate = false;
    els.blogScopeBar?.classList.add("hidden");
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
        openPostUrlSmart(openUrl, u.mode, u.profile_id || null);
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

function renderSidebarEmptyState(container, text) {
  if (!container) return;
  container.innerHTML = "";
  const empty = document.createElement("div");
  empty.className = "posts-empty";
  empty.textContent = text;
  container.appendChild(empty);
}

function createSidebarTagList(tags = []) {
  const valid = (tags || []).filter((t) => t && String(t.text || "").trim());
  if (valid.length === 0) return null;
  const wrap = document.createElement("div");
  wrap.className = "sidebar-task-tags";
  for (const tag of valid) {
    const el = document.createElement("span");
    el.className = `sidebar-task-tag is-${tag.variant || "mode"}`;
    el.textContent = tag.text;
    if (tag.title) el.title = tag.title;
    wrap.appendChild(el);
  }
  return wrap;
}

function applySidebarProgressBar(wrapEl, info) {
  if (!wrapEl || !info) return false;
  const clamped = Math.max(0, Math.min(100, Number(info.pct) || 0));
  const lbl = wrapEl.querySelector(".sidebar-task-progress-label");
  const pctEl = wrapEl.querySelector(".sidebar-task-progress-pct");
  const fill = wrapEl.querySelector(".sidebar-task-progress-fill");
  if (!lbl || !pctEl || !fill) return false;
  lbl.textContent = info.shortText || info.stageText || "진행 중...";
  pctEl.textContent = `${Math.round(clamped)}%`;
  fill.style.transform = `scaleX(${(clamped / 100).toFixed(4)})`;
  return true;
}

function createSidebarProgressBar(info, extraClass = "") {
  const wrap = document.createElement("div");
  wrap.className = `sidebar-task-progress${extraClass ? ` ${extraClass}` : ""}`;
  const head = document.createElement("div");
  head.className = "sidebar-task-progress-head";
  const lbl = document.createElement("span");
  lbl.className = "sidebar-task-progress-label";
  const pct = document.createElement("span");
  pct.className = "sidebar-task-progress-pct";
  head.append(lbl, pct);

  const track = document.createElement("div");
  track.className = "sidebar-task-progress-track";
  const fill = document.createElement("div");
  fill.className = "sidebar-task-progress-fill";
  track.appendChild(fill);

  wrap.append(head, track);
  applySidebarProgressBar(wrap, info);
  return wrap;
}

function createSidebarTaskItem({
  title,
  prefix = "",
  active = false,
  extraClasses = [],
  dataset = {},
  tags = [],
  meta = "",
  bottomRight = null,
  progress = null,
  extraActions = [],
  onSelect,
  deleteConfig = null,
}) {
  const item = document.createElement("div");
  item.className = [
    "sidebar-task-item",
    active ? "active" : "",
    progress ? "is-generating" : "",
    ...extraClasses,
  ]
    .filter(Boolean)
    .join(" ");
  for (const [k, v] of Object.entries(dataset || {})) {
    if (v !== undefined && v !== null) item.dataset[k] = String(v);
  }
  item.tabIndex = 0;
  item.setAttribute("role", "button");
  item.onclick = () => onSelect?.();
  item.onkeydown = (e) => {
    if (e.target !== item) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onSelect?.();
    }
  };

  const top = document.createElement("div");
  top.className = "sidebar-task-top";

  const titleWrap = document.createElement("div");
  titleWrap.className = "sidebar-task-title-wrap";
  if (prefix) {
    const prefixEl = document.createElement("span");
    prefixEl.className = "sidebar-task-prefix";
    prefixEl.textContent = prefix;
    titleWrap.appendChild(prefixEl);
  }
  const titleEl = document.createElement("div");
  titleEl.className = "sidebar-task-title";
  titleEl.textContent = title || "제목 없음";
  titleWrap.appendChild(titleEl);

  const actions = document.createElement("div");
  actions.className = "sidebar-task-actions";
  for (const btn of extraActions || []) {
    if (btn) actions.appendChild(btn);
  }
  if (deleteConfig) {
    if (deleteConfig.isConfirming) {
      const confirmBtn = document.createElement("button");
      confirmBtn.type = "button";
      confirmBtn.className = "sidebar-task-delete-confirm";
      confirmBtn.textContent = "삭제 확인";
      confirmBtn.disabled = Boolean(deleteConfig.disabled);
      confirmBtn.onclick = (e) => {
        e.stopPropagation();
        if (!deleteConfig.disabled) deleteConfig.onConfirmDelete?.();
      };
      actions.appendChild(confirmBtn);
    } else {
      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "sidebar-task-delete-btn";
      delBtn.title = deleteConfig.title || "삭제";
      delBtn.setAttribute("aria-label", deleteConfig.ariaLabel || delBtn.title);
      delBtn.disabled = Boolean(deleteConfig.disabled);
      delBtn.appendChild(createSvgIcon("trash"));
      delBtn.onclick = (e) => {
        e.stopPropagation();
        if (!deleteConfig.disabled) deleteConfig.onRequestConfirm?.();
      };
      actions.appendChild(delBtn);
    }
  }
  top.append(titleWrap, actions);
  item.appendChild(top);

  const tagsEl = createSidebarTagList(tags);
  if (tagsEl) item.appendChild(tagsEl);

  if (meta || bottomRight) {
    const bottom = document.createElement("div");
    bottom.className = "sidebar-task-bottom";
    const metaEl = document.createElement("span");
    metaEl.className = "sidebar-task-meta";
    metaEl.textContent = meta || "";
    bottom.appendChild(metaEl);
    if (bottomRight instanceof HTMLElement) {
      bottom.appendChild(bottomRight);
    } else if (bottomRight) {
      const rightEl = document.createElement("span");
      rightEl.className = "sidebar-task-meta-right";
      rightEl.textContent = String(bottomRight);
      bottom.appendChild(rightEl);
    }
    item.appendChild(bottom);
  }

  if (progress) {
    item.appendChild(createSidebarProgressBar(progress));
  }
  return item;
}

function getPostBusinessName(post) {
  if (!post?.business_id) return "";
  return (state.businesses || []).find((b) => b.id === post.business_id)?.name || "";
}

function getPostTagItems(post) {
  const tags = [];
  const uploads = post.uploads || [];
  let statusText = "작성 중";
  if (uploads.some((u) => u.mode !== "draft")) {
    statusText = "발행 완료";
  } else if (uploads.length > 0) {
    statusText = "임시저장됨";
  }
  tags.push({ text: statusText, variant: "mode", title: `상태: ${statusText}` });

  if (post.confirmed && !uploads.some((u) => u.mode !== "draft")) {
    tags.push({ text: "승인됨", variant: "ok", title: "스케줄러 순차 업로드 승인 글" });
  }

  const bizName = getPostBusinessName(post);
  if (bizName) {
    tags.push({ text: bizName, variant: "biz", title: `업체: ${bizName}` });
  }
  return tags;
}

function setPostProgress(postId, info) {
  if (!postId || !info) return;
  const prev = state.postProgress.get(postId) || { id: postId };
  const merged = { ...prev, ...info, id: postId };
  state.postProgress.set(postId, merged);
  if (!merged.isScheduled && Number.isFinite(merged.pct)) {
    reportTrayProgress("blog", merged.pct, merged.shortText || merged.title || "블로그 생성 중");
  }

  if (els.postsList) {
    const existingRow = els.postsList.querySelector(
      `.sidebar-task-item[data-post-id="${CSS.escape(postId)}"]`
    );
    const bar = existingRow?.querySelector(".sidebar-task-progress");
    if (bar && applySidebarProgressBar(bar, merged)) {
      if (merged.title) {
        const titleEl = existingRow.querySelector(".sidebar-task-title");
        if (titleEl && titleEl.textContent !== merged.title) {
          titleEl.textContent = merged.title;
        }
      }
      return;
    }
  }
  renderPostsSidebar();
}

function migratePostProgress(oldId, newId, patch = {}) {
  if (!newId) return;
  const existing = (oldId && state.postProgress.get(oldId)) || {};
  if (oldId && oldId !== newId) {
    state.postProgress.delete(oldId);
  }
  const merged = { ...existing, ...patch, id: newId };
  state.postProgress.set(newId, merged);
  if (!merged.isScheduled && Number.isFinite(merged.pct)) {
    reportTrayProgress("blog", merged.pct, merged.shortText || merged.title || "블로그 생성 중");
  }
  if (state.activeProgressPostId === oldId) {
    state.activeProgressPostId = newId;
  }
  if (state.activePublishPostId === oldId) {
    state.activePublishPostId = newId;
  }
  renderPostsSidebar();
}

function clearPostProgress(postId) {
  if (!postId) return;
  const existed = state.postProgress.delete(postId);
  if (state.activeProgressPostId === postId) state.activeProgressPostId = null;
  if (state.activePublishPostId === postId) state.activePublishPostId = null;
  if (existed) renderPostsSidebar();
}

function syncSchedulerRunningGlobal(info) {
  state.runningSchedulerJobId = info?.job_id || null;
  const isRunning = Boolean(info && info.job_id);

  els.schedulerRunningDot?.classList.toggle("hidden", !isRunning);
  els.navStudioScheduler?.classList.toggle("is-running", isRunning);
  if (els.navStudioScheduler) {
    els.navStudioScheduler.title = isRunning
      ? `실행 중: ${info.job_name || "워크플로우"} (${info.stage || "진행 중"})`
      : "백그라운드 자동 스케줄러";
  }

  if (els.topbarSchedRunningPill && els.topbarSchedRunningText) {
    els.topbarSchedRunningPill.classList.toggle("hidden", !isRunning);
    if (isRunning) {
      const pct = Math.max(0, Math.min(100, Math.round(Number(info.pct) || 0)));
      const stage = info.stage ? ` · ${info.stage}` : "";
      els.topbarSchedRunningText.textContent = `${info.job_name || "워크플로우"}${stage} (${pct}%)`;
      els.topbarSchedRunningPill.title = `${info.job_name || "워크플로우"}${stage} — 클릭하여 보기`;
    }
  }
}

function renderPostsSidebar() {
  const query = state.postSearchQuery.trim().toLowerCase();
  const filtered = query
    ? state.posts.filter(
        (p) =>
          (p.title || "").toLowerCase().includes(query) ||
          (p.topic || "").toLowerCase().includes(query) ||
          getPostBusinessName(p).toLowerCase().includes(query) ||
          (p.tags || []).some((t) => String(t).toLowerCase().includes(query))
      )
    : state.posts;

  const savedIdSet = new Set(state.posts.map((p) => p.id));
  const pendingEntries = [...state.postProgress.values()]
    .filter((entry) => entry && !savedIdSet.has(entry.id))
    .reverse();

  els.postsCount.textContent = String(state.posts.length + pendingEntries.length);
  if (filtered.length === 0 && pendingEntries.length === 0) {
    renderSidebarEmptyState(
      els.postsList,
      state.posts.length === 0
        ? "아직 저장된 글이 없습니다.\n글을 생성하거나 작성하면 여기에 자동으로 보관됩니다."
        : "검색어와 일치하는 글이 없습니다."
    );
    return;
  }

  els.postsList.innerHTML = "";
  for (const entry of pendingEntries) {
    const bizName = getPostBusinessName(entry);
    const pendingTags = [{ text: entry.isScheduled ? "스케줄러" : "생성 중", variant: "mode" }];
    if (bizName) pendingTags.push({ text: bizName, variant: "biz" });
    els.postsList.appendChild(
      createSidebarTaskItem({
        title: entry.title || entry.topic || "새 글 생성 중...",
        active: !entry.isScheduled,
        dataset: { postId: entry.id },
        tags: pendingTags,
        meta: entry.isScheduled
          ? "자동 스케줄러 작업 중"
          : entry.targetLabel
            ? `${entry.targetLabel} · 작성 중`
            : "작성 중",
        progress: entry,
        onSelect: () => {},
      })
    );
  }

  for (const post of filtered) {
    const isActive =
      post.id === state.activePostId ||
      (state.perBlogGenerate && post.id === state.postIdsByTarget[state.activeDraftKey]);
    const imgCount = post.images?.length || 0;
    const meta = `${formatShortTimestamp(post.updated_at)}${imgCount > 0 ? ` · 이미지 ${imgCount}장` : ""}`;
    const badges = document.createElement("div");
    badges.className = "upload-badges";
    renderUploadBadges(post.uploads || [], badges);

    els.postsList.appendChild(
      createSidebarTaskItem({
        title: post.title || post.topic || "제목 없는 글",
        active: isActive,
        dataset: { postId: post.id },
        tags: getPostTagItems(post),
        meta,
        bottomRight: badges.childElementCount > 0 ? badges : null,
        progress: state.postProgress.get(post.id) || null,
        onSelect: () => selectSavedPost(post.id),
        deleteConfig: {
          isConfirming: state.confirmDeleteId === post.id,
          title: "이 글 삭제",
          ariaLabel: `${post.title || "글"} 삭제`,
          onRequestConfirm: () => {
            state.confirmDeleteId = post.id;
            clearTimeout(state.confirmDeleteTimer);
            state.confirmDeleteTimer = setTimeout(() => {
              state.confirmDeleteId = null;
              renderPostsSidebar();
            }, 3000);
            renderPostsSidebar();
          },
          onConfirmDelete: () => deleteSavedPost(post.id),
        },
      })
    );
  }
}

async function loadSavedPosts() {
  try {
    const list = await invoke("load_posts");
    state.posts = Array.isArray(list) ? list : [];
    renderPostsSidebar();
    renderEditorSummary();
    window.QualityStudio?.onSharedStateChanged?.();
    window.AgentStudio?.onSharedStateChanged?.();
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
    business_id: state.selectedBusinessId || existing?.business_id || null,
    confirmed: Boolean(existing?.confirmed),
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
  setStageTab("compose");

  clearTimeout(state.autoSaveTimer);
  state.editorDirty = false;
  state.confirmDeleteId = null;
  state.perBlogGenerate = false;

  state.activePostId = post.id;
  if ((post.business_id || "") !== (state.selectedBusinessId || "")) {
    setSelectedBusinessId(post.business_id || "", {
      applyDefaultPreset: false,
      autoCheckAuth: true,
    });
  }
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

  // Switch directly to Editor step
  state.activeStep = 1;
  setEditorExpanded(true, { animate: false });
  setStepError(0, "");
  setStepError(2, "");
  if (state.logVisible) {
    state.logVisible = false;
    els.progressLog.classList.add("hidden");
    els.toggleLogBtn.setAttribute("aria-expanded", "false");
    els.toggleLogBtn.textContent = "로그 보기";
  }
  els.resultBanner.classList.add("hidden");
  setProgress(0, "불러온 글 준비됨 — 바로 포스팅하거나 아래 편집기에서 내용을 수정할 수 있습니다.", "idle");
  renderFunnel({ animate: true, focus: true });
  setInlineStatus(els.publishStatus, `저장된 글을 불러왔습니다: '${post.title}'`);
}

function resetForNewPost() {
  setStageTab("compose");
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

  // Reset to Step 0
  state.activeStep = 0;
  setStepError(0, "");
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
  const profAuth = getAuthForProfile(
    state.selectedBusinessId || null,
    target.profileId || null,
    target.platform
  );
  let account = profAuth?.account || null;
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
        profile_id: target.profileId || null,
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

function syncBlogImageModeUi() {
  const mode = ["none", "auto", "manual"].includes(state.blogImageMode)
    ? state.blogImageMode
    : state.autoImageEnabled
      ? "auto"
      : "none";
  state.blogImageMode = mode;
  state.autoImageEnabled = mode === "auto";
  localStorage.setItem(STORAGE_KEYS.blogImageMode, mode);
  localStorage.setItem(STORAGE_KEYS.autoImageEnabled, String(state.autoImageEnabled));

  const radio = document.querySelector(`input[name="blog-image-mode"][value="${mode}"]`);
  if (radio) radio.checked = true;

  els.autoImageCount?.classList.toggle("hidden", mode !== "auto");
  els.pickImagesBtn?.classList.toggle("hidden", mode !== "manual");

  const hasImgs = getActiveImages().length > 0;
  els.imageList?.classList.toggle("hidden", mode === "none" || (mode !== "manual" && !hasImgs));

  if (els.imageSourceHint) {
    if (mode === "none") {
      els.imageSourceHint.textContent = "이미지 없이 글만 작성합니다.";
    } else if (mode === "manual") {
      els.imageSourceHint.textContent =
        "선택한 이미지를 본문 [[IMG:0]] 자리에 정식 이미지 블록으로 업로드합니다.";
    } else if (state.imageProvider === "web") {
      els.imageSourceHint.textContent =
        "글 생성 시 관련 외부 이미지를 자동 검색합니다. 출처·저작권을 확인해 주세요.";
    } else {
      els.imageSourceHint.textContent =
        "3단계에서 글 생성 후 본문 문맥에 맞는 이미지를 자동 생성·삽입합니다.";
    }
  }
  updateFunnelSummaries();
}

function renderImages() {
  const imgs = getActiveImages();
  const canInsert = isDraftReady(getActiveDraft()) || state.editorExpanded;
  getMotion().flipGroup(() => [...getFunnelFlipElements(), ...Array.from(els.imageList.children)], () => {
    els.imageList.innerHTML = "";
    if (imgs.length === 0) {
      const span = document.createElement("span");
      span.className = "muted";
      span.textContent =
        "첨부된 이미지가 없습니다. 파일을 선택하면 본문 [[IMG:0]] 자리에 업로드됩니다.";
      els.imageList.appendChild(span);
      refreshEditorImageBlocks();
      syncBlogImageModeUi();
      syncEditorCardVisibility();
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

      if (canInsert) {
        const insertBtn = document.createElement("button");
        insertBtn.type = "button";
        insertBtn.className = "btn btn-secondary btn-sm";
        insertBtn.textContent = "본문 삽입";
        insertBtn.onclick = () => insertImageToken(idx);
        actions.appendChild(insertBtn);
      }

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

      actions.append(up, down, rm);
      chip.append(left, actions);
      els.imageList.appendChild(chip);
    });
    refreshEditorImageBlocks();
    renderEditorSummaryThumbs();
    syncBlogImageModeUi();
    syncEditorCardVisibility();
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

// ---------- AI Image Providers, Settings, Balance & Pricing ----------

function isAiImageProvider(provider) {
  return provider === "deapi" || provider === "kie";
}

function isProviderConfigured(provider) {
  if (provider === "deapi") return Boolean(state.imageSettings.deapi_api_key?.trim());
  if (provider === "kie") return Boolean(state.imageSettings.kie_api_key?.trim());
  return provider === "web";
}

function resolveEffectiveImageProvider(preferred) {
  if (["deapi", "kie", "web"].includes(preferred) && isProviderConfigured(preferred)) {
    return preferred;
  }
  if (isProviderConfigured("deapi")) return "deapi";
  if (isProviderConfigured("kie")) return "kie";
  return "web";
}

function getSelectedImageModel(provider) {
  if (provider === "deapi") {
    return (
      state.imageSettings.deapi_model ||
      state.imageModelsByProvider.deapi?.[0]?.id ||
      "Flux1schnell"
    );
  }
  if (provider === "kie") {
    return (
      state.imageSettings.kie_model ||
      state.imageModelsByProvider.kie?.[0]?.id ||
      "z-image"
    );
  }
  return null;
}

function formatUsdShort(usd) {
  if (!Number.isFinite(usd)) return "-";
  if (Math.abs(usd) < 0.01 && usd !== 0) return `$${usd.toFixed(4)}`;
  return `$${usd.toFixed(3)}`;
}

function updateImagePriceDisplay() {
  if (!els.imagePriceText || !els.imagePriceNote) return;
  if (state.imageProvider === "web") {
    els.imagePriceText.textContent = "";
    els.imagePriceNote.textContent = "";
    return;
  }

  const priceInfo = state.activeImagePrice;
  const isDynamic = state.autoImageCount === "auto";
  const count = isDynamic ? 6 : (state.autoImageCount || 1);
  if (!priceInfo) {
    els.imagePriceText.textContent = "단가 확인 중...";
    els.imagePriceNote.textContent = "";
    return;
  }

  if (state.imageProvider === "kie" && Number.isFinite(priceInfo.unit_credits)) {
    const c1 = priceInfo.unit_credits;
    const u1 = priceInfo.unit_price_usd ?? c1 * 0.005;
    if (isDynamic) {
      els.imagePriceText.textContent =
        `1장 약 ${c1} credits (~${formatUsdShort(u1)}) · 글 길이 자동(약 5~8장)`;
    } else {
      const cTotal = c1 * count;
      const uTotal = u1 * count;
      els.imagePriceText.textContent =
        `1장 약 ${c1} credits (~${formatUsdShort(u1)}) · ${count}장 약 ${cTotal} credits (~${formatUsdShort(uTotal)})`;
    }
  } else if (Number.isFinite(priceInfo.unit_price_usd)) {
    const u1 = priceInfo.unit_price_usd;
    if (isDynamic) {
      els.imagePriceText.textContent =
        `1장 약 ${formatUsdShort(u1)} · 글 길이 자동(약 5~8장)`;
    } else {
      const uTotal = u1 * count;
      els.imagePriceText.textContent =
        `1장 약 ${formatUsdShort(u1)} · ${count}장 약 ${formatUsdShort(uTotal)}`;
    }
  } else {
    els.imagePriceText.textContent = priceInfo.display || "단가 정보 없음";
  }
  els.imagePriceNote.textContent = priceInfo.note || "";
}

async function loadPriceForSelection({ force = false } = {}) {
  const provider = state.imageProvider;
  if (provider === "web") return;
  const model = els.imageModelSelect?.value || getSelectedImageModel(provider) || "";
  const models = state.imageModelsByProvider[provider] || [];
  const meta = models.find((m) => m.id === model);
  const width = meta?.default_width || 1024;
  const height = meta?.default_height || 768;
  const steps = meta?.default_steps || 4;
  const guidance = meta?.default_guidance ?? null;

  const cacheKey = `${provider}:${model}:${width}x${height}:${steps}`;
  if (!force && state.imagePriceCache[cacheKey]) {
    state.activeImagePrice = state.imagePriceCache[cacheKey];
    updateImagePriceDisplay();
    return;
  }

  state.activeImagePrice = null;
  if (els.imagePriceText) {
    els.imagePriceText.textContent = "단가 조회 중...";
  }

  try {
    const res = await invoke("get_image_model_price", {
      provider,
      model,
      width,
      height,
      steps,
      guidance,
    });
    state.imagePriceCache[cacheKey] = res;
    const currentModel = els.imageModelSelect?.value || getSelectedImageModel(state.imageProvider) || "";
    if (state.imageProvider === provider && currentModel === model) {
      state.activeImagePrice = res;
      updateImagePriceDisplay();
    }
  } catch (err) {
    const currentModel = els.imageModelSelect?.value || getSelectedImageModel(state.imageProvider) || "";
    if (state.imageProvider === provider && currentModel === model) {
      state.activeImagePrice = {
        display: "단가 조회 실패",
        note: String(err),
      };
      updateImagePriceDisplay();
    }
  }
}

let blogModelLoadSeq = 0;

async function loadModelsForProvider(provider, { force = false, updateBlogUi = true } = {}) {
  const shouldUpdateBlog = updateBlogUi && state.imageProvider === provider;
  if (provider === "web") {
    if (shouldUpdateBlog) {
      blogModelLoadSeq += 1;
      if (els.imageModelRow) els.imageModelRow.classList.add("hidden");
      state.activeImagePrice = null;
      updateImagePriceDisplay();
    }
    return;
  }

  const reqSeq = shouldUpdateBlog ? ++blogModelLoadSeq : null;
  if (shouldUpdateBlog && els.imageModelRow) {
    els.imageModelRow.classList.remove("hidden");
  }

  if (force || !Array.isArray(state.imageModelsByProvider[provider]) || state.imageModelsByProvider[provider].length === 0) {
    if (shouldUpdateBlog && els.imageModelSelect) {
      els.imageModelSelect.innerHTML = "";
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "모델 목록 불러오는 중...";
      els.imageModelSelect.appendChild(opt);
    }
    try {
      const models = await invoke("list_image_models", { provider });
      state.imageModelsByProvider[provider] = Array.isArray(models) ? models : [];
    } catch (err) {
      state.imageModelsByProvider[provider] = [];
      appendLog(`이미지 모델 목록 조회 실패 (${provider}): ${err}`);
    }
  }

  if (!shouldUpdateBlog || state.imageProvider !== provider || reqSeq !== blogModelLoadSeq) {
    return;
  }
  if (!els.imageModelRow || !els.imageModelSelect) return;

  const list = state.imageModelsByProvider[provider] || [];
  els.imageModelSelect.innerHTML = "";
  if (list.length === 0) {
    const opt = document.createElement("option");
    opt.value = "";
    opt.textContent = "사용 가능한 모델 없음";
    els.imageModelSelect.appendChild(opt);
    state.activeImagePrice = null;
    updateImagePriceDisplay();
    return;
  }

  for (const m of list) {
    const opt = document.createElement("option");
    opt.value = m.id;
    opt.textContent = m.description ? `${m.name} — ${m.description}` : m.name;
    els.imageModelSelect.appendChild(opt);
  }

  const desired = getSelectedImageModel(provider);
  const chosen = list.some((m) => m.id === desired) ? desired : list[0].id;
  els.imageModelSelect.value = chosen;
  if (provider === "deapi") state.imageSettings.deapi_model = chosen;
  if (provider === "kie") state.imageSettings.kie_model = chosen;

  syncImageProviderUi({ reloadModels: false });
  await loadPriceForSelection({ force });
}

function updateBlogAdvancedSummary() {
  if (!els.blogAdvancedSummary) return;
  const biz = getSelectedBusiness();
  if (biz && (biz.images?.length || 0) > 0 && state.imageProvider !== "web") {
    const modeMap = {
      auto: "img2img 자동",
      always_img2img: "항상 img2img",
      txt2img_only: "텍스트만 참고",
    };
    els.blogAdvancedSummary.textContent = `업체 참고 이미지 설정 · ${biz.name} (${modeMap[state.imageRefMode] || "자동"})`;
  } else {
    els.blogAdvancedSummary.textContent = "업체 참고 이미지 설정";
  }
}

function syncImageProviderUi({ reloadModels = true } = {}) {
  if (!els.imageProviderSelect) return;
  const hasDeapi = isProviderConfigured("deapi");
  const hasKie = isProviderConfigured("kie");

  const deapiOpt = els.imageProviderSelect.querySelector('option[value="deapi"]');
  const kieOpt = els.imageProviderSelect.querySelector('option[value="kie"]');
  if (deapiOpt) {
    deapiOpt.disabled = !hasDeapi;
    deapiOpt.textContent = hasDeapi ? "deAPI (기본)" : "deAPI (설정에서 API 키 필요)";
  }
  if (kieOpt) {
    kieOpt.disabled = !hasKie;
    kieOpt.textContent = hasKie ? "Kie.ai" : "Kie.ai (설정에서 API 키 필요)";
  }

  state.imageProvider = resolveEffectiveImageProvider(state.imageProvider);
  els.imageProviderSelect.value = state.imageProvider;

  if (els.apiStatusDot) {
    els.apiStatusDot.classList.toggle("hidden", !hasDeapi && !hasKie);
  }

  syncBlogImageModeUi();
  syncBusinessImageRefUi();
  updateBlogAdvancedSummary();
  syncTopbarChips();
  updateFunnelSummaries();
  window.CardNewsStudio?.onSharedStateChanged();
  window.SingleImageStudio?.onSharedStateChanged();
  if (reloadModels) {
    void loadModelsForProvider(state.imageProvider);
  }
}

// ---------- Business Profiles Management & Context ----------

function setStageTab(tab) {
  const normalized =
    tab === "business"
      ? "business"
      : tab === "agent"
        ? "agent"
        : tab === "trend"
          ? "trend"
          : tab === "quality"
            ? "quality"
            : tab === "cardnews"
              ? "cardnews"
              : tab === "shorts"
                ? "shorts"
                : tab === "motion"
                  ? "motion"
                  : tab === "single-image"
                  ? "single-image"
                  : tab === "scheduler"
                    ? "scheduler"
                    : "blog";
  state.stageTab = normalized;
  if (els.workspaceBody) {
    els.workspaceBody.dataset.studioMode = normalized;
  }

  const isAgent = normalized === "agent";
  const isBlog = normalized === "blog";
  const isTrend = normalized === "trend";
  const isQuality = normalized === "quality";
  const isBiz = normalized === "business";
  const isCard = normalized === "cardnews";
  const isShorts = normalized === "shorts";
  const isMotion = normalized === "motion";
  const isSingleImage = normalized === "single-image";
  const isScheduler = normalized === "scheduler";

  els.workspaceMain?.classList.toggle("hidden", !isBlog);
  els.agentView?.classList.toggle("hidden", !isAgent);
  els.trendView?.classList.toggle("hidden", !isTrend);
  els.qualityView?.classList.toggle("hidden", !isQuality);
  els.businessView?.classList.toggle("hidden", !isBiz);
  els.cardnewsView?.classList.toggle("hidden", !isCard);
  els.shortsView?.classList.toggle("hidden", !isShorts);
  els.motionView?.classList.toggle("hidden", !isMotion);
  els.singleImageView?.classList.toggle("hidden", !isSingleImage);
  els.schedulerView?.classList.toggle("hidden", !isScheduler);
  els.blogSidebarPane?.classList.toggle("hidden", isCard || isShorts || isMotion);
  els.cardnewsSidebarPane?.classList.toggle("hidden", !isCard);
  els.shortsSidebarPane?.classList.toggle("hidden", !isShorts);
  els.motionSidebarPane?.classList.toggle("hidden", !isMotion);

  els.navStudioAgent?.classList.toggle("active", isAgent);
  els.navStudioBlog?.classList.toggle("active", isBlog);
  els.navStudioTrend?.classList.toggle("active", isTrend);
  els.navStudioQuality?.classList.toggle("active", isQuality);
  els.navStudioCardnews?.classList.toggle("active", isCard);
  els.navStudioShorts?.classList.toggle("active", isShorts);
  els.navStudioMotion?.classList.toggle("active", isMotion);
  els.navStudioSingleImage?.classList.toggle("active", isSingleImage);
  els.businessTabBtn?.classList.toggle("active", isBiz);
  els.navStudioScheduler?.classList.toggle("active", isScheduler);

  const sc = document.querySelector(".stage-content");
  if (sc) sc.scrollTop = 0;

  if (els.topbarSectionTitle) {
    els.topbarSectionTitle.textContent = isBiz
      ? "내 업체정보"
      : isAgent
        ? "AI 총괄 에이전트"
        : isTrend
          ? "트렌드 분석 스튜디오"
          : isQuality
            ? "콘텐츠 품질 · 성과"
            : isCard
              ? "카드뉴스 스튜디오"
              : isShorts
                ? "영상 생성 스튜디오"
                : isMotion
                  ? "모션그래픽 스튜디오"
                  : isSingleImage
                  ? "단일 이미지 생성"
                  : isScheduler
                    ? "자동 스케줄러"
                    : "블로그 스튜디오";
  }

  if (isBiz) {
    renderBusinessList();
    renderBusinessProfileSection();
    renderBusinessPresetsSection();
  }
  if (isAgent) {
    window.AgentStudio?.onActivate?.();
  }
  if (isTrend) {
    window.TrendStudio?.onActivate?.();
  }
  if (isQuality) {
    window.QualityStudio?.onActivate?.();
  }
  if (isCard) {
    window.CardNewsStudio?.onActivate();
  }
  if (isShorts) {
    window.ShortsStudio?.onActivate?.();
  }
  if (isMotion) {
    window.MotionStudio?.onActivate?.();
  }
  if (isSingleImage) {
    window.SingleImageStudio?.onActivate();
  }
  if (isScheduler) {
    window.SchedulerStudio?.onActivate();
  }
  syncTopbarChips();
}

function getSelectedBusiness() {
  if (!state.selectedBusinessId) return null;
  return state.businesses.find((b) => b.id === state.selectedBusinessId) || null;
}

function syncBusinessImageRefUi() {
  const biz = getSelectedBusiness();
  const refCount = biz?.images?.length || 0;
  const isWeb = state.imageProvider === "web";

  if (els.businessRefEmptyHint && els.businessRefActiveBar) {
    els.businessRefEmptyHint.classList.toggle("hidden", Boolean(biz));
    els.businessRefActiveBar.classList.toggle("hidden", !biz);
  }
  if (els.businessRefName) {
    els.businessRefName.textContent = biz ? `${biz.name} 참고` : "업체 참고";
  }
  if (els.imageRefModeSelect) {
    els.imageRefModeSelect.value = state.imageRefMode;
    els.imageRefModeSelect.disabled = isWeb || !biz || refCount === 0;
  }
  if (els.businessRefSummary) {
    if (!biz) {
      els.businessRefSummary.textContent = "";
    } else if (refCount === 0) {
      els.businessRefSummary.textContent = "텍스트 기초자료만 적용됨 (참고 사진 없음)";
    } else if (isWeb) {
      els.businessRefSummary.textContent = `참고 사진 ${refCount}장 (AI 이미지 플랫폼 선택 시 img2img 가능)`;
    } else {
      els.businessRefSummary.textContent = `참고 사진 ${refCount}장 (img2img 가능)`;
    }
  }
  updateBlogAdvancedSummary();
  updateFunnelSummaries();
}

function syncBusinessSelectors() {
  if (els.businessNavCount) {
    els.businessNavCount.textContent = String(state.businesses.length);
  }
  if (
    state.selectedBusinessId &&
    !state.businesses.some((b) => b.id === state.selectedBusinessId)
  ) {
    state.selectedBusinessId = "";
    localStorage.setItem(STORAGE_KEYS.selectedBusinessId, "");
  }

  if (els.postBusinessSelect) {
    els.postBusinessSelect.innerHTML = "";
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = "선택 안 함 (일반 주제로 작성)";
    els.postBusinessSelect.appendChild(noneOpt);

    for (const biz of state.businesses) {
      const opt = document.createElement("option");
      opt.value = biz.id;
      const imgCnt = biz.images?.length || 0;
      const parts = [biz.name];
      if (biz.category) parts.push(biz.category);
      if (imgCnt > 0) parts.push(`사진 ${imgCnt}장`);
      opt.textContent = parts.join(" · ");
      els.postBusinessSelect.appendChild(opt);
    }

    const manageOpt = document.createElement("option");
    manageOpt.value = "__manage__";
    manageOpt.textContent = "+ 업체 추가 · 관리...";
    els.postBusinessSelect.appendChild(manageOpt);

    els.postBusinessSelect.value = state.selectedBusinessId || "";
  }
  syncActiveProfileState(state.selectedBusinessId);
  void refreshActiveBrowserProfileInfo();
  syncBusinessImageRefUi();
  renderPresetSelect();
  renderPlatformList();
  window.CardNewsStudio?.onSharedStateChanged();
  window.SchedulerStudio?.onSharedStateChanged();
  window.TrendStudio?.onSharedStateChanged?.();
  window.QualityStudio?.onSharedStateChanged?.();
  window.AgentStudio?.onSharedStateChanged?.();
  renderBlogQualityBar();
}

function setSelectedBusinessId(id, { applyDefaultPreset = true, autoCheckAuth = true } = {}) {
  const nextId = id || "";
  const prevId = state.selectedBusinessId || "";
  state.selectedBusinessId = nextId;
  localStorage.setItem(STORAGE_KEYS.selectedBusinessId, state.selectedBusinessId);
  if (els.postBusinessSelect) els.postBusinessSelect.value = state.selectedBusinessId;

  syncActiveProfileState(nextId);
  void refreshActiveBrowserProfileInfo();
  syncBusinessImageRefUi();
  renderPresetSelect();
  renderPlatformList();
  syncSelectionUi();
  renderBlogQualityBar();

  const biz = getSelectedBusiness();
  if (applyDefaultPreset) {
    const currentPreset = state.presets.find((p) => p.id === state.selectedPresetId);
    if (biz?.default_preset_id) {
      const defPreset = state.presets.find((p) => p.id === biz.default_preset_id);
      if (defPreset) {
        state.selectedPresetId = defPreset.id;
        if (els.instructionsInput) els.instructionsInput.value = defPreset.text;
        renderPresetSelect();
        appendLog(`업체 기본 프리셋 자동 적용: "${defPreset.name}"`);
      }
    } else if (currentPreset?.business_id && currentPreset.business_id !== nextId) {
      state.selectedPresetId = "";
      if (els.instructionsInput) els.instructionsInput.value = "";
      renderPresetSelect();
    }
  }

  if (autoCheckAuth && prevId !== nextId && state.env?.chrome?.installed) {
    const auth = state.auth;
    const unchecked = PLATFORMS.some((p) => (auth[p.id]?.status || "neutral") === "neutral");
    if (unchecked && !state.busyLoginCheck) {
      void checkAllPlatformLogins({ silent: true, businessId: nextId || null });
    }
  }
}

function buildBusinessContextPayload() {
  const biz = getSelectedBusiness();
  if (!biz) return null;
  return {
    name: biz.name,
    category: biz.category || "",
    description: biz.description || "",
    ref_images: (biz.images || []).map((img, index) => ({
      index,
      label: img.label || img.path.split(/[\\/]/).pop() || `업체 사진 ${index + 1}`,
    })),
    image_ref_mode: state.imageRefMode || "auto",
  };
}

function renderBusinessList() {
  if (!els.businessList) return;
  els.businessList.innerHTML = "";
  if (state.businesses.length === 0) {
    const empty = document.createElement("div");
    empty.className = "muted";
    empty.textContent = "아직 등록된 업체가 없습니다. 오른쪽에서 첫 사업장을 등록해 보세요.";
    els.businessList.appendChild(empty);
    return;
  }

  for (const biz of state.businesses) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `business-card${biz.id === state.editingBusinessId ? " active" : ""}`;
    const nameEl = document.createElement("span");
    nameEl.className = "business-card-name";
    nameEl.textContent = biz.name;
    const metaEl = document.createElement("span");
    metaEl.className = "business-card-meta";
    const imgCnt = biz.images?.length || 0;
    metaEl.textContent = [biz.category || "업종 미입력", `이미지 ${imgCnt}장`].join(" · ");
    btn.append(nameEl, metaEl);
    btn.onclick = () => selectBusinessForEdit(biz.id);
    els.businessList.appendChild(btn);
  }
}

function renderEditingBusinessImages() {
  if (!els.bizImagesList) return;
  els.bizImagesList.innerHTML = "";
  if (state.editingBusinessImages.length === 0) {
    const span = document.createElement("span");
    span.className = "muted";
    span.textContent =
      "등록된 참고 이미지가 없습니다. 매장/제품 사진을 추가하고 설명을 적어두면 AI가 알맞은 자리에 img2img로 활용합니다.";
    els.bizImagesList.appendChild(span);
    return;
  }

  state.editingBusinessImages.forEach((img, idx) => {
    const card = document.createElement("div");
    card.className = "biz-img-item";

    const thumb = document.createElement("img");
    thumb.className = "biz-img-thumb";
    thumb.src = img.thumb || state.imageMeta[img.path]?.thumb || "";
    thumb.alt = img.label || `참고 이미지 ${idx + 1}`;
    card.appendChild(thumb);

    const foot = document.createElement("div");
    foot.className = "biz-img-foot";

    const labelInput = document.createElement("input");
    labelInput.type = "text";
    labelInput.className = "biz-img-label-input";
    labelInput.placeholder = "사진 설명 (예: 시그니처 라떼)";
    labelInput.value = img.label || "";
    labelInput.addEventListener("input", () => {
      state.editingBusinessImages[idx].label = labelInput.value;
      setBusinessDirty(true);
    });

    const rmBtn = document.createElement("button");
    rmBtn.type = "button";
    rmBtn.className = "btn btn-ghost btn-sm";
    rmBtn.textContent = "삭제";
    rmBtn.onclick = () => {
      state.editingBusinessImages.splice(idx, 1);
      setBusinessDirty(true);
      renderEditingBusinessImages();
    };

    foot.append(labelInput, rmBtn);
    card.appendChild(foot);
    els.bizImagesList.appendChild(card);
  });
}

function setBusinessDirty(dirty) {
  state.businessDirty = Boolean(dirty);
  if (els.bizSaveBtn) {
    els.bizSaveBtn.textContent = state.businessDirty ? "업체정보 저장 •" : "업체정보 저장";
  }
}

function clearBizDeleteConfirm() {
  if (state.confirmDeleteBizTimer) {
    clearTimeout(state.confirmDeleteBizTimer);
    state.confirmDeleteBizTimer = null;
  }
  state.confirmDeleteBizId = null;
  if (els.bizDeleteBtn) els.bizDeleteBtn.textContent = "업체 삭제";
}

function resetBusinessForm() {
  clearBizDeleteConfirm();
  setBusinessDirty(false);
  state.editingBusinessId = null;
  state.editingBusinessDraftId = `biz_${Date.now()}`;
  state.editingBusinessImages = [];
  if (els.bizFormTitle) els.bizFormTitle.textContent = "새 업체 등록";
  if (els.bizUseForPostBtn) els.bizUseForPostBtn.classList.add("hidden");
  if (els.bizDeleteBtn) els.bizDeleteBtn.classList.add("hidden");
  if (els.bizNameInput) els.bizNameInput.value = "";
  if (els.bizCategoryInput) els.bizCategoryInput.value = "";
  if (els.bizDescriptionInput) els.bizDescriptionInput.value = "";
  if (els.bizDefaultPresetSelect) els.bizDefaultPresetSelect.value = "";
  renderBusinessList();
  renderEditingBusinessImages();
  renderBusinessProfileSection();
  renderBusinessDefaultProfilesSection(null);
  renderBusinessPresetsSection();
}

function selectBusinessForEdit(id) {
  const found = state.businesses.find((b) => b.id === id);
  if (!found) return;
  clearBizDeleteConfirm();
  setBusinessDirty(false);
  state.editingBusinessId = found.id;
  state.editingBusinessDraftId = found.id;
  state.editingBusinessImages = (found.images || []).map((img) => ({
    id: img.id,
    path: img.path,
    label: img.label || "",
    thumb: state.imageMeta[img.path]?.thumb || "",
  }));
  if (els.bizFormTitle) els.bizFormTitle.textContent = `업체 수정 · ${found.name}`;
  if (els.bizUseForPostBtn) els.bizUseForPostBtn.classList.remove("hidden");
  if (els.bizDeleteBtn) els.bizDeleteBtn.classList.remove("hidden");
  if (els.bizNameInput) els.bizNameInput.value = found.name || "";
  if (els.bizCategoryInput) els.bizCategoryInput.value = found.category || "";
  if (els.bizDescriptionInput) els.bizDescriptionInput.value = found.description || "";
  renderBusinessList();
  renderEditingBusinessImages();
  renderBusinessProfileSection();
  renderBusinessDefaultProfilesSection(found);
  renderBusinessPresetsSection(found.default_preset_id || "");

  const paths = state.editingBusinessImages.map((i) => i.path);
  void ensureImageThumbnails(paths).then(() => {
    if (state.editingBusinessId === found.id) {
      renderEditingBusinessImages();
    }
  });
}

function renderBusinessDefaultProfilesSection(bizOverride = undefined) {
  const bizId = state.editingBusinessId;
  const hasSavedBiz = Boolean(bizId);
  const biz =
    bizOverride !== undefined
      ? bizOverride
      : hasSavedBiz
        ? state.businesses.find((b) => b.id === bizId) || null
        : null;
  const map = [
    ["blog", els.bizDefaultProfBlog],
    ["cardnews", els.bizDefaultProfCardnews],
    ["shorts", els.bizDefaultProfShorts],
    ["motion", els.bizDefaultProfMotion],
  ];
  for (const [ch, sel] of map) {
    if (!sel) continue;
    const prevVal = bizOverride !== undefined ? biz?.default_profiles?.[ch] || "" : sel.value || biz?.default_profiles?.[ch] || "";
    sel.disabled = !hasSavedBiz;
    sel.innerHTML = "";
    const opts = hasSavedBiz
      ? getSelectableBrowserProfilesForChannel(bizId, ch)
      : [{ id: "", displayLabel: "업체 저장 후 선택 가능" }];
    for (const pr of opts) {
      const opt = document.createElement("option");
      opt.value = pr.id;
      opt.textContent = pr.displayLabel;
      sel.appendChild(opt);
    }
    sel.value = hasSavedBiz && opts.some((o) => o.id === prevVal) ? prevVal : "";
  }
}

async function renderBusinessProfileSection() {
  const bizId = state.editingBusinessId;
  const hasSavedBiz = Boolean(bizId);
  if (els.bizExtraProfilePlatform) els.bizExtraProfilePlatform.disabled = !hasSavedBiz;
  if (els.bizExtraProfileLabel) els.bizExtraProfileLabel.disabled = !hasSavedBiz;
  if (els.bizExtraProfileNote) els.bizExtraProfileNote.disabled = !hasSavedBiz;
  if (els.bizAddExtraProfileBtn) els.bizAddExtraProfileBtn.disabled = !hasSavedBiz;

  const board = els.bizBrowserProfilesBoard;
  if (!board) return;

  if (!hasSavedBiz) {
    board.innerHTML = `<div class="muted">업체를 먼저 저장하면 업체 전용 브라우저 프로필 관리 카드가 생성됩니다.</div>`;
    return;
  }

  let profiles = [];
  try {
    profiles = await invoke("list_business_browser_profiles", { businessId: bizId });
  } catch (_) {
    profiles = [];
  }
  if (state.editingBusinessId !== bizId) return;

  board.innerHTML = "";
  for (const prof of profiles) {
    const card = document.createElement("div");
    card.className = `biz-profile-card${prof.is_default ? " is-default" : ""}`;

    const scopeLabel =
      prof.is_default
        ? "업체 기본"
        : prof.platform === "all"
          ? "범용 (전체)"
          : ALL_UPLOAD_PLATFORMS.find((p) => p.id === prof.platform)?.short || prof.platform;

    const head = document.createElement("div");
    head.className = "biz-profile-card-head";
    head.innerHTML = `
      <div class="biz-profile-card-title-wrap">
        <strong class="biz-profile-card-title"></strong>
        <span class="pill ${prof.is_default ? "pill-accent" : "pill-neutral"}">${scopeLabel}</span>
        <span class="pill ${prof.exists ? "pill-ok" : "pill-neutral"}">${prof.exists ? "세션 폴더 있음" : "미초기화"}</span>
      </div>
      <div class="row-actions">
        <button type="button" class="btn btn-secondary btn-sm biz-prof-open-chrome">Chrome 열기</button>
        <button type="button" class="btn btn-ghost btn-sm biz-prof-open-dir">폴더</button>
        ${prof.is_default ? "" : `<button type="button" class="btn btn-danger-soft btn-sm biz-prof-del">삭제</button>`}
      </div>
    `;
    head.querySelector(".biz-profile-card-title").textContent = prof.label;

    head.querySelector(".biz-prof-open-chrome")?.addEventListener("click", async () => {
      try {
        const msg = await invoke("open_browser_profile_window", {
          businessId: bizId,
          profileId: prof.profile_id || null,
          url: null,
        });
        showToast(msg || "전용 Chrome 창을 열었습니다.");
        setTimeout(() => void renderBusinessProfileSection(), 1200);
      } catch (err) {
        presentParsedError(err, "Chrome 프로필 열기 실패");
      }
    });

    head.querySelector(".biz-prof-open-dir")?.addEventListener("click", () => {
      if (prof.profile_dir) {
        void invoke("open_folder_path", { path: prof.profile_dir }).catch((err) =>
          presentParsedError(err, "프로필 폴더 열기 실패")
        );
      }
    });

    if (!prof.is_default && prof.profile_id) {
      head.querySelector(".biz-prof-del")?.addEventListener("click", async () => {
        if (!confirm(`'${prof.label}' 브라우저 프로필과 로그인 세션을 삭제할까요?`)) return;
        try {
          await removeExtraProfile(bizId, prof.profile_id);
          window.CardNewsStudio?.onSharedStateChanged?.();
          window.ShortsStudio?.onSharedStateChanged?.();
  window.MotionStudio?.onSharedStateChanged?.();
        } catch (err) {
          presentParsedError(err, "브라우저 프로필 삭제 실패");
        }
      });
    }

    card.appendChild(head);

    if (prof.note) {
      const noteEl = document.createElement("div");
      noteEl.className = "hint";
      noteEl.textContent = prof.note;
      card.appendChild(noteEl);
    }

    const pathEl = document.createElement("div");
    pathEl.className = "path-box biz-profile-path";
    pathEl.textContent = prof.profile_dir || "";
    card.appendChild(pathEl);

    // 8-platform quick login + check matrix inside this Chrome profile
    const platWrap = document.createElement("div");
    platWrap.className = "biz-profile-plat-chips";
    const visiblePlats =
      prof.is_default || prof.platform === "all"
        ? ALL_UPLOAD_PLATFORMS
        : ALL_UPLOAD_PLATFORMS.filter((p) => p.id === prof.platform);

    for (const plat of visiblePlats) {
      const chip = document.createElement("div");
      chip.className = "biz-plat-chip";
      const knownAcct =
        (prof.accounts && prof.accounts[plat.id]) ||
        (!prof.is_default && prof.platform === plat.id ? prof.account : null) ||
        getAuthForProfile(bizId, prof.profile_id || null, plat.id)?.account ||
        "";

      const loginBtn = document.createElement("button");
      loginBtn.type = "button";
      loginBtn.className = "biz-plat-chip-login";
      loginBtn.title = `이 브라우저 프로필로 ${plat.label} 로그인 창 열기`;
      loginBtn.textContent = knownAcct ? `${plat.short} (${knownAcct})` : plat.short;
      loginBtn.onclick = () =>
        void triggerPlatformLogin(plat.id, bizId, prof.profile_id || null);

      const chkBtn = document.createElement("button");
      chkBtn.type = "button";
      chkBtn.className = "biz-plat-chip-check";
      chkBtn.title = `${plat.label} 로그인 상태 확인`;
      chkBtn.textContent = "확인";
      chkBtn.onclick = async () => {
        chkBtn.disabled = true;
        chkBtn.textContent = "...";
        try {
          const st = await invoke("check_platform_login", {
            platform: plat.id,
            businessId: bizId,
            profileId: prof.profile_id || null,
          });
          if (st?.logged_in) {
            chip.classList.add("is-ok");
            chip.classList.remove("is-warn");
            loginBtn.textContent = st.account ? `${plat.short} (${st.account})` : `${plat.short} ✓`;
            chkBtn.textContent = "✓";
            // Persist detected account on extra profile
            if (!prof.is_default && prof.profile_id && st.account) {
              const bizObj = state.businesses.find((b) => b.id === bizId);
              if (bizObj) {
                const nextExtras = (bizObj.extra_profiles || []).map((ep) =>
                  ep.id === prof.profile_id
                    ? {
                        ...ep,
                        account: ep.platform === plat.id ? st.account : ep.account,
                        accounts: { ...(ep.accounts || {}), [plat.id]: st.account },
                      }
                    : ep
                );
                const savedBiz = await invoke("upsert_business", {
                  profile: { ...bizObj, extra_profiles: nextExtras, updated_at: Date.now() },
                });
                const bIdx = state.businesses.findIndex((b) => b.id === savedBiz.id);
                if (bIdx >= 0) state.businesses[bIdx] = savedBiz;
              }
            }
          } else {
            chip.classList.add("is-warn");
            chip.classList.remove("is-ok");
            chkBtn.textContent = "필요";
          }
        } catch (_) {
          chkBtn.textContent = "오류";
        } finally {
          chkBtn.disabled = false;
        }
      };

      chip.append(loginBtn, chkBtn);
      platWrap.appendChild(chip);
    }

    card.appendChild(platWrap);
    board.appendChild(card);
  }
  renderBusinessDefaultProfilesSection();
}

function renderBusinessPresetsSection(selectedDefaultId = undefined) {
  const bizId = state.editingBusinessId || state.editingBusinessDraftId || "";
  const currentBiz = state.businesses.find((b) => b.id === state.editingBusinessId);
  const effectiveDefaultId =
    selectedDefaultId !== undefined
      ? selectedDefaultId
      : els.bizDefaultPresetSelect?.value || currentBiz?.default_preset_id || "";

  if (els.bizDefaultPresetSelect) {
    els.bizDefaultPresetSelect.innerHTML = "";
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = "설정 안 함 (직접 입력 유지)";
    els.bizDefaultPresetSelect.appendChild(noneOpt);

    const { businessPresets, sharedPresets } = getVisiblePresetsForBusiness(state.editingBusinessId || "");
    if (businessPresets.length > 0) {
      const grp = document.createElement("optgroup");
      grp.label = "이 업체 전용 프리셋";
      for (const p of businessPresets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.name;
        grp.appendChild(opt);
      }
      els.bizDefaultPresetSelect.appendChild(grp);
    }
    if (sharedPresets.length > 0) {
      const grp = document.createElement("optgroup");
      grp.label = "공용 프리셋";
      for (const p of sharedPresets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.name;
        grp.appendChild(opt);
      }
      els.bizDefaultPresetSelect.appendChild(grp);
    }
    const valid =
      businessPresets.some((p) => p.id === effectiveDefaultId) ||
      sharedPresets.some((p) => p.id === effectiveDefaultId);
    els.bizDefaultPresetSelect.value = valid ? effectiveDefaultId : "";
  }

  if (els.bizPresetsList) {
    els.bizPresetsList.innerHTML = "";
    const exclusive = state.presets.filter(
      (p) => p.business_id && (p.business_id === state.editingBusinessId || p.business_id === bizId)
    );
    if (exclusive.length === 0) {
      const empty = document.createElement("div");
      empty.className = "muted";
      empty.textContent = "등록된 이 업체 전용 프리셋이 없습니다.";
      els.bizPresetsList.appendChild(empty);
    } else {
      for (const p of exclusive) {
        const item = document.createElement("div");
        item.className = "biz-preset-item";
        const info = document.createElement("div");
        info.className = "biz-preset-info";
        const nameEl = document.createElement("strong");
        nameEl.textContent = p.name;
        const textEl = document.createElement("span");
        textEl.className = "hint";
        textEl.textContent = p.text;
        info.append(nameEl, textEl);

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn btn-ghost btn-sm";
        delBtn.textContent = "삭제";
        delBtn.onclick = async () => {
          const prev = state.presets.map((x) => ({ ...x }));
          state.presets = state.presets.filter((x) => x.id !== p.id);
          if (state.selectedPresetId === p.id) state.selectedPresetId = "";
          renderPresetSelect();
          renderBusinessPresetsSection();
          try {
            await invoke("save_instruction_presets", { presets: state.presets });
            showToast(`전용 프리셋 '${p.name}' 삭제됨`);
          } catch (err) {
            state.presets = prev;
            renderPresetSelect();
            renderBusinessPresetsSection();
            presentParsedError(err, "전용 프리셋 삭제 실패");
          }
        };

        item.append(info, delBtn);
        els.bizPresetsList.appendChild(item);
      }
    }
  }
}

async function loadBusinesses() {
  try {
    const list = await invoke("load_businesses");
    state.businesses = Array.isArray(list) ? list : [];
    syncBusinessSelectors();
    renderBusinessList();
    renderPostsSidebar();
    if (state.editingBusinessId && state.businesses.some((b) => b.id === state.editingBusinessId)) {
      selectBusinessForEdit(state.editingBusinessId);
    } else if (state.businesses.length > 0 && !state.editingBusinessId && !els.bizNameInput?.value.trim()) {
      selectBusinessForEdit(state.businesses[0].id);
    } else if (!state.editingBusinessDraftId) {
      resetBusinessForm();
    }
  } catch (err) {
    appendLog(`업체정보 불러오기 실패: ${err}`);
  }
}

async function saveBusinessForm() {
  const name = els.bizNameInput?.value.trim() || "";
  if (!name) {
    getMotion().springShake(els.bizNameInput);
    els.bizNameInput?.focus();
    showAlert({
      level: "warn",
      title: "업체명을 입력해 주세요",
      message: "등록 또는 수정할 업체의 이름을 먼저 입력해 주세요.",
    });
    return;
  }

  const now = Date.now();
  const id = state.editingBusinessId || state.editingBusinessDraftId || `biz_${now}`;
  const existing = state.businesses.find((b) => b.id === id);
  const profile = {
    id,
    name,
    category: els.bizCategoryInput?.value.trim() || "",
    description: els.bizDescriptionInput?.value.trim() || "",
    images: state.editingBusinessImages.map((img) => ({
      id: img.id,
      path: img.path,
      label: (img.label || "").trim(),
    })),
    default_preset_id: els.bizDefaultPresetSelect?.value.trim() || null,
    extra_profiles: existing?.extra_profiles || [],
    default_profiles: {
      blog: els.bizDefaultProfBlog?.value.trim() || null,
      cardnews: els.bizDefaultProfCardnews?.value.trim() || null,
      shorts: els.bizDefaultProfShorts?.value.trim() || null,
      motion: els.bizDefaultProfMotion?.value.trim() || null,
    },
    created_at: existing?.created_at || now,
    updated_at: now,
  };

  const prevBlogProf = existing?.default_profiles?.blog || "";
  els.bizSaveBtn.disabled = true;
  try {
    const saved = await invoke("upsert_business", { profile });
    const rest = state.businesses.filter((b) => b.id !== saved.id);
    state.businesses = [saved, ...rest];
    const nextBlogProf = saved.default_profiles?.blog || "";
    if (prevBlogProf !== nextBlogProf) {
      applyBlogDefaultProfilePref(saved.id, prevBlogProf, nextBlogProf);
    }
    if (!state.selectedBusinessId) {
      setSelectedBusinessId(saved.id);
    } else {
      syncBusinessSelectors();
      if (state.selectedBusinessId === saved.id) {
        void refreshActiveBrowserProfileInfo();
        renderPlatformList();
        syncSelectionUi();
      }
    }
    window.CardNewsStudio?.onSharedStateChanged?.();
    window.ShortsStudio?.onSharedStateChanged?.();
    window.MotionStudio?.onSharedStateChanged?.();
    selectBusinessForEdit(saved.id);
    setBusinessDirty(false);
    showToast(`'${saved.name}' 업체정보가 저장되었습니다.`);
    appendLog(`업체정보 저장 완료: "${saved.name}" (참고 이미지 ${saved.images.length}장)`);
  } catch (err) {
    presentParsedError(err, "업체정보 저장 실패");
  } finally {
    els.bizSaveBtn.disabled = false;
    if (!state.businessDirty && els.bizSaveBtn) {
      els.bizSaveBtn.textContent = "업체정보 저장";
    }
  }
}

async function handleDeleteBusinessClick() {
  const targetId = state.editingBusinessId;
  if (!targetId) return;
  if (state.confirmDeleteBizId !== targetId) {
    state.confirmDeleteBizId = targetId;
    els.bizDeleteBtn.textContent = "정말 삭제할까요?";
    state.confirmDeleteBizTimer = setTimeout(clearBizDeleteConfirm, 3000);
    return;
  }

  clearBizDeleteConfirm();
  try {
    const remaining = await invoke("delete_business", { id: targetId });
    state.businesses = Array.isArray(remaining) ? remaining : [];
    if (state.selectedBusinessId === targetId) {
      setSelectedBusinessId("");
    } else {
      syncBusinessSelectors();
    }
    state.presets = state.presets.filter((p) => p.business_id !== targetId);
    renderPresetSelect();
    if (state.businesses.length > 0) {
      selectBusinessForEdit(state.businesses[0].id);
    } else {
      resetBusinessForm();
    }
    showToast("업체정보를 삭제했습니다.");
    appendLog("업체정보를 삭제했습니다.");
  } catch (err) {
    presentParsedError(err, "업체정보 삭제 실패");
  }
}

async function pickAndImportBusinessImages() {
  try {
    const files = await invoke("pick_images");
    if (!Array.isArray(files) || files.length === 0) return;
    const bizId = state.editingBusinessId || state.editingBusinessDraftId || `biz_${Date.now()}`;
    state.editingBusinessDraftId = bizId;
    const imported = await invoke("import_business_images", {
      businessId: bizId,
      paths: files,
    });
    for (const item of imported || []) {
      state.imageMeta[item.path] = {
        ...(state.imageMeta[item.path] || {}),
        thumb: item.thumb_data_url || "",
        title: item.label || "",
      };
      state.editingBusinessImages.push({
        id: item.id,
        path: item.path,
        label: item.label || "",
        thumb: item.thumb_data_url || "",
      });
    }
    renderEditingBusinessImages();
    setBusinessDirty(true);
  } catch (err) {
    presentParsedError(err, "업체 참고 이미지 추가 실패");
  }
}

async function persistImageSettingsPatch(patch = {}) {
  const next = { ...state.imageSettings, ...patch };
  try {
    const saved = await invoke("save_image_settings", { settings: next });
    state.imageSettings = saved;
  } catch (err) {
    appendLog(`이미지 설정 저장 실패: ${err}`);
  }
}

async function loadImageSettings() {
  try {
    const loaded = await invoke("load_image_settings");
    if (loaded) {
      state.imageSettings = loaded;
    }
  } catch (err) {
    appendLog(`이미지 설정 불러오기 실패: ${err}`);
  }
  const preferred = state.imageSettings.provider || (isProviderConfigured("deapi") ? "deapi" : isProviderConfigured("kie") ? "kie" : "web");
  state.imageProvider = resolveEffectiveImageProvider(preferred);
  syncImageProviderUi({ reloadModels: true });
}

function renderNaverTrendStatusPill(src = state.trendSettings) {
  if (!els.naverTrendStatusPill) return;
  const hasOpenApi = Boolean(src?.naver_client_id?.trim() && src?.naver_client_secret?.trim());
  const hasAd = Boolean(
    src?.naver_ad_api_key?.trim() &&
      src?.naver_ad_secret_key?.trim() &&
      src?.naver_ad_customer_id?.trim()
  );
  if (hasOpenApi && hasAd) {
    setPillState(els.naverTrendStatusPill, "ok", "전체 연결됨");
  } else if (hasOpenApi || hasAd) {
    setPillState(els.naverTrendStatusPill, "ok", hasOpenApi ? "오픈API 입력됨" : "검색광고 입력됨");
  } else {
    setPillState(els.naverTrendStatusPill, "neutral", "미설정");
  }
}

async function loadTrendSettings() {
  try {
    const loaded = await invoke("load_trend_settings");
    if (loaded) {
      state.trendSettings = loaded;
    }
  } catch (err) {
    appendLog(`트렌드 API 설정 불러오기 실패: ${err}`);
  }
  renderNaverTrendStatusPill();
  window.TrendStudio?.onSharedStateChanged?.();
}

function renderProviderBalanceUi(provider, bal) {
  const isDeapi = provider === "deapi";
  const textEl = isDeapi ? els.deapiBalanceText : els.kieBalanceText;
  const hintEl = isDeapi ? els.deapiBalanceHint : els.kieBalanceHint;
  const pillEl = isDeapi ? els.deapiStatusPill : els.kieStatusPill;
  const inputEl = isDeapi ? els.deapiKeyInput : els.kieKeyInput;

  const hasKey = Boolean(inputEl?.value.trim());
  if (pillEl) {
    if (!hasKey) {
      setPillState(pillEl, "neutral", "미설정");
    } else if (bal?.ok) {
      setPillState(pillEl, "ok", "연결됨");
    } else if (bal && bal.display.includes("인증 실패")) {
      setPillState(pillEl, "err", "키 오류");
    } else {
      setPillState(pillEl, "ok", "키 입력됨");
    }
  }

  if (textEl) {
    textEl.textContent = bal?.display || (hasKey ? "조회 전" : "-");
  }
  if (hintEl) {
    if (bal?.note) {
      hintEl.textContent = bal.note;
      hintEl.classList.remove("hidden");
    } else {
      hintEl.textContent = "";
      hintEl.classList.add("hidden");
    }
  }
}

async function refreshProviderBalance(provider, { apiKeyOverride = null, silent = false } = {}) {
  const isDeapi = provider === "deapi";
  const textEl = isDeapi ? els.deapiBalanceText : els.kieBalanceText;
  const btnEl = isDeapi ? els.deapiBalanceBtn : els.kieBalanceBtn;
  if (!silent && textEl) textEl.textContent = "조회 중...";
  if (btnEl) btnEl.disabled = true;

  try {
    const res = await invoke("check_image_provider_balance", {
      provider,
      apiKey: apiKeyOverride,
    });
    state.balances[provider] = res;
    renderProviderBalanceUi(provider, res);
    return res;
  } catch (err) {
    const parsed = parseAppError(err);
    const fallback = {
      provider,
      ok: false,
      display: "조회 실패",
      note: parsed.friendly,
    };
    state.balances[provider] = fallback;
    renderProviderBalanceUi(provider, fallback);
    return fallback;
  } finally {
    if (btnEl) btnEl.disabled = false;
  }
}

function closeSettingsModal() {
  if (!els.settingsModal || els.settingsModal.classList.contains("hidden")) return;
  const card = els.settingsModal.querySelector(".modal-card");
  getMotion().animateExit(card, () => {
    els.settingsModal.classList.add("hidden");
  }, { offsetY: 10 });
}

function openSettingsModal({ focusModel = false, focusNaverTrend = false, focusKie = false } = {}) {
  if (!els.settingsModal) return;
  renderAiCliSelectors();
  populateModelPresetsForCli(getActiveAiCliId());
  if (els.modelInput) {
    els.modelInput.value = getSavedModelForCli(getActiveAiCliId());
  }
  els.deapiKeyInput.value = state.imageSettings.deapi_api_key || "";
  els.kieKeyInput.value = state.imageSettings.kie_api_key || "";
  els.deapiKeyInput.type = "password";
  els.kieKeyInput.type = "password";
  els.deapiKeyToggle.textContent = "보기";
  els.kieKeyToggle.textContent = "보기";

  renderProviderBalanceUi("deapi", state.balances.deapi);
  renderProviderBalanceUi("kie", state.balances.kie);

  if (els.naverClientIdInput) els.naverClientIdInput.value = state.trendSettings.naver_client_id || "";
  if (els.naverClientSecretInput) els.naverClientSecretInput.value = state.trendSettings.naver_client_secret || "";
  if (els.naverAdKeyInput) els.naverAdKeyInput.value = state.trendSettings.naver_ad_api_key || "";
  if (els.naverAdSecretInput) els.naverAdSecretInput.value = state.trendSettings.naver_ad_secret_key || "";
  if (els.naverAdCustomerInput) els.naverAdCustomerInput.value = state.trendSettings.naver_ad_customer_id || "";
  if (els.naverTrendTestHint) els.naverTrendTestHint.textContent = "";
  renderNaverTrendStatusPill(state.trendSettings);

  els.settingsModal.classList.remove("hidden");
  const card = els.settingsModal.querySelector(".modal-card");
  getMotion().springAnimate(card, {
    fromTransform: "translate3d(0px, 16px, 0px) scale(0.95)",
    toTransform: "translate3d(0px, 0px, 0px) scale(1)",
    fromOpacity: 0,
    toOpacity: 1,
    preset: "pop",
  });
  if (focusModel && els.modelInput) {
    setTimeout(() => els.modelInput.focus(), 60);
  } else if (focusKie && els.kieKeyInput) {
    setTimeout(() => {
      const cardEl = els.settingsKieCard || els.kieKeyInput.closest(".settings-provider-card");
      cardEl?.scrollIntoView({ behavior: "smooth", block: "center" });
      cardEl?.classList.add("is-highlighted");
      setTimeout(() => cardEl?.classList.remove("is-highlighted"), 2000);
      els.kieKeyInput.focus();
    }, 90);
  } else if (focusNaverTrend && els.settingsNaverTrendCard) {
    setTimeout(() => {
      els.settingsNaverTrendCard.scrollIntoView({ behavior: "smooth", block: "center" });
      els.settingsNaverTrendCard.classList.add("is-highlighted");
      setTimeout(() => els.settingsNaverTrendCard?.classList.remove("is-highlighted"), 1800);
      const firstEmpty = [
        els.naverClientIdInput,
        els.naverClientSecretInput,
        els.naverAdKeyInput,
        els.naverAdSecretInput,
        els.naverAdCustomerInput,
      ].find((el) => el && !el.value.trim());
      (firstEmpty || els.naverClientIdInput)?.focus();
    }, 90);
  }

  if (els.deapiKeyInput.value.trim()) {
    void refreshProviderBalance("deapi", { apiKeyOverride: els.deapiKeyInput.value.trim(), silent: true });
  }
  if (els.kieKeyInput.value.trim()) {
    void refreshProviderBalance("kie", { apiKeyOverride: els.kieKeyInput.value.trim(), silent: true });
  }
}

async function saveSettingsFromModal() {
  if (state.busySettingsSave) return;
  const selectedCli = els.aiCliProviderSelect?.value || getActiveAiCliId();
  if (selectedCli !== getActiveAiCliId()) {
    await switchActiveAiCli(selectedCli, { rerunOnboarding: false });
  }
  if (els.modelInput) {
    saveModelForCli(selectedCli, els.modelInput.value.trim());
    syncTopbarChips();
    updateFunnelSummaries();
  }
  state.busySettingsSave = true;
  els.settingsSaveBtn.disabled = true;

  const prevHadDeapi = Boolean(state.imageSettings.deapi_api_key?.trim());
  const prevHadKie = Boolean(state.imageSettings.kie_api_key?.trim());
  const nextDeapi = els.deapiKeyInput.value.trim();
  const nextKie = els.kieKeyInput.value.trim();

  let nextProvider = state.imageProvider;
  if (!prevHadDeapi && nextDeapi) {
    nextProvider = "deapi";
  } else if (!prevHadKie && nextKie && !nextDeapi && nextProvider === "web") {
    nextProvider = "kie";
  } else if ((nextProvider === "deapi" && !nextDeapi) || (nextProvider === "kie" && !nextKie)) {
    nextProvider = nextDeapi ? "deapi" : nextKie ? "kie" : "web";
  }

  const nextSettings = {
    ...state.imageSettings,
    deapi_api_key: nextDeapi,
    kie_api_key: nextKie,
    provider: nextProvider,
  };

  try {
    const nextTrendSettings = {
      naver_client_id: els.naverClientIdInput?.value.trim() || "",
      naver_client_secret: els.naverClientSecretInput?.value.trim() || "",
      naver_ad_api_key: els.naverAdKeyInput?.value.trim() || "",
      naver_ad_secret_key: els.naverAdSecretInput?.value.trim() || "",
      naver_ad_customer_id: els.naverAdCustomerInput?.value.trim() || "",
    };
    const [saved, savedTrend] = await Promise.all([
      invoke("save_image_settings", { settings: nextSettings }),
      invoke("save_trend_settings", { settings: nextTrendSettings }),
    ]);
    state.imageSettings = saved;
    if (savedTrend) {
      state.trendSettings = savedTrend;
      renderNaverTrendStatusPill(savedTrend);
      window.TrendStudio?.onSharedStateChanged?.();
    }
    state.imageProvider = resolveEffectiveImageProvider(saved.provider || nextProvider);
    state.imageModelsByProvider.deapi = [];
    for (const k of Object.keys(state.imagePriceCache)) {
      if (k.startsWith("deapi:")) delete state.imagePriceCache[k];
    }
    if (!nextDeapi) state.balances.deapi = null;
    if (!nextKie) state.balances.kie = null;

    syncImageProviderUi({ reloadModels: true });
    window.ShortsStudio?.onSharedStateChanged?.();
  window.MotionStudio?.onSharedStateChanged?.();
    closeSettingsModal();
    setInlineStatus(els.publishStatus, "이미지 API 설정을 저장했습니다.");
    appendLog(`이미지 API 설정 저장 완료 (활성 플랫폼: ${state.imageProvider})`);
  } catch (err) {
    presentParsedError(err, "이미지 API 설정 저장 실패");
  } finally {
    state.busySettingsSave = false;
    els.settingsSaveBtn.disabled = false;
  }
}

function buildFallbackImagePrompts(draft, topic, count) {
  const doc = new DOMParser().parseFromString(draft?.html || "", "text/html");
  const headings = Array.from(doc.querySelectorAll("h2, h3"))
    .map((el) => (el.textContent || "").trim())
    .filter(Boolean);
  const subject = (draft?.title || topic || "Korean lifestyle blog post").trim();
  const out = [];
  for (let i = 0; i < count; i++) {
    const section = headings[i] || (i === 0 ? "overview" : `detail ${i + 1}`);
    out.push({
      index: i,
      prompt: `Editorial lifestyle blog photograph illustrating "${subject}" (${section}), natural daylight, clean composition, high quality, no text or watermark`,
      caption: headings[i] || `${subject} 이미지 ${i + 1}`,
    });
  }
  return out;
}

function computeDynamicBlogImageCount(html, aiPromptCount = 0) {
  const plain = String(html || "")
    .replace(/<[^>]+>/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  const len = plain.length;
  let minC = 3, targetC = 3, maxC = 4;
  if (len >= 3400) {
    minC = 8; targetC = 9; maxC = 12;
  } else if (len >= 2800) {
    minC = 7; targetC = 8; maxC = 10;
  } else if (len >= 2300) {
    minC = 6; targetC = 7; maxC = 9;
  } else if (len >= 1800) {
    minC = 5; targetC = 6; maxC = 8;
  } else if (len >= 1400) {
    minC = 5; targetC = 5; maxC = 7;
  } else if (len >= 900) {
    minC = 4; targetC = 4; maxC = 6;
  }
  if (aiPromptCount < minC) return targetC;
  return Math.min(maxC, aiPromptCount);
}

function normalizeGeneratedImagePrompts(rawPrompts, draft, topic, count, biz = null) {
  const fallback = buildFallbackImagePrompts(draft, topic, count);
  const byIdx = new Map();
  for (const item of rawPrompts || []) {
    if (item && typeof item.prompt === "string" && item.prompt.trim()) {
      const idx = Number.isFinite(item.index) ? item.index : byIdx.size;
      if (!byIdx.has(idx)) {
        byIdx.set(idx, {
          index: idx,
          prompt: item.prompt.trim(),
          caption: (item.caption || "").trim(),
          mode: item.mode || null,
          ref_image_index: Number.isInteger(item.ref_image_index) ? item.ref_image_index : null,
        });
      }
    }
  }

  const refImgs = biz?.images || [];
  const canUseRef = refImgs.length > 0 && state.imageRefMode !== "txt2img_only";
  const out = [];
  for (let i = 0; i < count; i++) {
    const base = byIdx.get(i) || { ...fallback[i], mode: null, ref_image_index: null };
    let refImagePath = null;
    if (canUseRef) {
      if (state.imageRefMode === "always_img2img") {
        const refIdx =
          base.ref_image_index !== null && base.ref_image_index >= 0 && base.ref_image_index < refImgs.length
            ? base.ref_image_index
            : i % refImgs.length;
        refImagePath = refImgs[refIdx]?.path || null;
      } else {
        const wantsImg2Img =
          base.mode === "img2img" ||
          (base.ref_image_index !== null && base.ref_image_index >= 0 && base.ref_image_index < refImgs.length);
        if (wantsImg2Img) {
          const refIdx =
            base.ref_image_index !== null && base.ref_image_index >= 0 && base.ref_image_index < refImgs.length
              ? base.ref_image_index
              : i % refImgs.length;
          refImagePath = refImgs[refIdx]?.path || null;
        }
      }
    }
    out.push({
      index: base.index,
      prompt: base.prompt,
      caption: base.caption,
      ref_image_path: refImagePath,
    });
  }
  return out;
}

function ensureImagePlaceholdersInHtml(html, count) {
  if (!count || count <= 0) return html;
  const doc = new DOMParser().parseFromString(`<div>${html || ""}</div>`, "text/html");
  const root = doc.body.firstElementChild;
  if (!root) return html;

  const existing = new Set();
  const text = root.textContent || "";
  for (let i = 0; i < count; i++) {
    if (new RegExp(`\\[\\[IMG:?\\s*${i}\\]\\]`, "i").test(text)) {
      existing.add(i);
    }
  }
  const missing = [];
  for (let i = 0; i < count; i++) {
    if (!existing.has(i)) missing.push(i);
  }
  if (missing.length === 0) return html;

  const blocks = Array.from(root.children);
  missing.forEach((imgIdx, k) => {
    const p = doc.createElement("p");
    p.textContent = `[[IMG:${imgIdx}]]`;
    const ratio = (k + 1) / (missing.length + 1);
    const insertAt = Math.min(blocks.length, Math.max(1, Math.round(blocks.length * ratio)));
    if (blocks[insertAt]) {
      root.insertBefore(p, blocks[insertAt]);
    } else {
      root.appendChild(p);
    }
  });
  return root.innerHTML;
}

function saveGeneratedImageMeta(items) {
  const paths = [];
  for (const item of items || []) {
    if (!item?.path) continue;
    paths.push(item.path);
    const modeTag = item.mode === "img2img" ? " [img2img]" : "";
    state.imageMeta[item.path] = {
      thumb: item.thumb_data_url || "",
      title: `${item.title || ""}${modeTag}`.trim(),
      sourceUrl: null,
      auto: true,
      provider: item.provider || "",
      model: item.model || "",
      mode: item.mode || "txt2img",
    };
  }
  return paths;
}

async function generateAiImagesForPrompts(prompts) {
  const provider = state.imageProvider;
  const model = getSelectedImageModel(provider);
  const items = await invoke("generate_ai_images", {
    provider,
    model,
    prompts,
  });
  if (provider === "deapi" || provider === "kie") {
    void refreshProviderBalance(provider, { silent: true });
  }
  return saveGeneratedImageMeta(items);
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

async function generateForTarget(target, topic, model, idx, total, prevTitles, existingProgressKey = null) {
  const instructions = buildTargetInstructions(target, idx, total, prevTitles);
  const existingImages = target ? getImagesForTarget(target.key) : state.images;
  const shouldAutoAiImages =
    state.autoImageEnabled && existingImages.length === 0 && isAiImageProvider(state.imageProvider);
  const selectedBiz = getSelectedBusiness();
  const businessContext = buildBusinessContextPayload();

  let progressKey = existingProgressKey || `pending_blog_${Date.now()}_${idx}`;
  let itemElapsed = 0;
  setPostProgress(progressKey, {
    id: progressKey,
    title: topic.trim(),
    topic: topic.trim(),
    business_id: state.selectedBusinessId || null,
    targetLabel: target?.name || "",
    pct: 12,
    shortText: "AI 본문 작성 중... (0초)",
    isScheduled: false,
  });
  state.activeProgressPostId = progressKey;

  let itemTimer = setInterval(() => {
    itemElapsed += 1;
    if (!state.cancelRequested && state.activeProgressPostId === progressKey) {
      setPostProgress(progressKey, {
        pct: Math.min(54, Math.round(12 + itemElapsed * 1.1)),
        shortText: `AI 본문 작성 중... (${itemElapsed}초)`,
      });
    }
  }, 1000);

  try {
    const qualityDirectives =
      els.blogQualityApplyChk?.checked !== false && typeof window.QualityPure?.buildDirectivePromptLines === "function"
        ? window.QualityPure.buildDirectivePromptLines(state.qualityDirectives, state.selectedBusinessId || null, "blog")
        : [];
    const isDynamicImages = shouldAutoAiImages && state.autoImageCount === "auto";
    const res = await invoke("generate_post", {
      req: {
        topic,
        instructions,
        image_paths: existingImages,
        model: model || null,
        auto_image_count: shouldAutoAiImages && !isDynamicImages ? state.autoImageCount : 0,
        auto_image_dynamic: isDynamicImages,
        business_context: businessContext,
        quality_directives: qualityDirectives,
      },
    });
    clearInterval(itemTimer);
    itemTimer = null;

    const draft = {
      title: res.title,
      html: res.html,
      tags: (res.tags || []).join(", "),
      topic: topic.trim(),
    };

    let targetImages = [...existingImages];
    let persistedId = null;

    const persistCurrentDraft = async (imagesToSave) => {
      if (target) {
        const prevDraft = state.draftsByTarget[target.key];
        const isSameTopic = prevDraft && (prevDraft.topic || "").trim() === topic.trim();
        state.draftsByTarget[target.key] = draft;
        const saved = await persistDraftAsPost({
          id: persistedId || (isSameTopic ? state.postIdsByTarget[target.key] || null : null),
          topic,
          draft,
          images: imagesToSave,
        });
        persistedId = saved.id;
        state.postIdsByTarget[target.key] = saved.id;
        if (progressKey !== saved.id) {
          migratePostProgress(progressKey, saved.id, {
            title: draft.title,
            pct: shouldAutoAiImages ? 58 : 94,
            shortText: shouldAutoAiImages ? "본문 완료 · 이미지 생성 중..." : "저장 완료",
          });
          progressKey = saved.id;
        }
        if (target.key === state.activeDraftKey) {
          loadDraftIntoEditor(draft);
          renderImages();
        }
        renderDraftTabs();
      } else {
        state.sharedDraft = draft;
        const saved = await persistDraftAsPost({
          id: persistedId,
          topic,
          draft,
          images: imagesToSave,
        });
        persistedId = saved.id;
        state.activePostId = saved.id;
        if (progressKey !== saved.id) {
          migratePostProgress(progressKey, saved.id, {
            title: draft.title,
            pct: shouldAutoAiImages ? 58 : 94,
            shortText: shouldAutoAiImages ? "본문 완료 · 이미지 생성 중..." : "저장 완료",
          });
          progressKey = saved.id;
        }
        state.editorDirty = false;
        loadDraftIntoEditor(draft);
      }
    };

    // Persist text draft immediately so text is preserved even if image generation fails.
    await persistCurrentDraft(targetImages);

    if (shouldAutoAiImages) {
      const effectiveCount =
        state.autoImageCount === "auto"
          ? computeDynamicBlogImageCount(draft.html, (res.image_prompts || []).length)
          : state.autoImageCount;
      const prompts = normalizeGeneratedImagePrompts(
        res.image_prompts,
        draft,
        topic,
        effectiveCount,
        selectedBiz
      );
      draft.html = ensureImagePlaceholdersInHtml(draft.html, prompts.length);
      const provLabel = { deapi: "deAPI", kie: "Kie.ai" }[state.imageProvider] || state.imageProvider;
      const selectedModel = getSelectedImageModel(state.imageProvider);
      appendLog(`[${provLabel} · ${selectedModel}] 본문 문맥 맞춤 이미지 ${prompts.length}장 생성 시작`);
      els.progressStage.textContent = `${provLabel}로 문맥 맞춤 이미지 ${prompts.length}장 생성 중...`;
      setPostProgress(progressKey, {
        pct: 60,
        shortText: `${provLabel} 이미지 ${prompts.length}장 생성 중...`,
      });

      const genPaths = await generateAiImagesForPrompts(prompts);
      if (target) {
        state.imagesByTarget[target.key] = genPaths;
      } else {
        state.images = genPaths;
      }
      targetImages = genPaths;
      await persistCurrentDraft(targetImages);
      if (!target || target.key === state.activeDraftKey) {
        renderImages();
      }
      appendLog(`[${provLabel}] AI 이미지 ${genPaths.length}장 생성 및 본문 삽입 완료`);
    }

    return draft;
  } finally {
    clearInterval(itemTimer);
    clearPostProgress(progressKey);
  }
}

function setExecutionBusy(busy) {
  state.busyExecution = busy;
  els.cancelBtn.classList.toggle("hidden", !busy);
  if (busy) {
    els.cancelBtn.disabled = false;
    els.cancelBtnLabel.textContent = "중단";
  } else {
    reportTrayProgress("blog", null);
  }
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
    const scopeRadio = document.querySelector('input[name="blog-scope"]:checked');
    state.perBlogGenerate = scopeRadio ? scopeRadio.value === "per_blog" : state.perBlogGenerate;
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

  const preCreatedKeys = [];
  try {
    setExecutionBusy(true);
    const willFetchExt = state.autoImageEnabled && !isAiImageProvider(state.imageProvider);
    if (!state.perBlogGenerate) {
      const k = `pending_blog_${Date.now()}_0`;
      preCreatedKeys.push(k);
      setPostProgress(k, {
        id: k,
        title: topic,
        topic,
        business_id: state.selectedBusinessId || null,
        targetLabel: "",
        pct: 5,
        shortText: willFetchExt && state.images.length === 0 ? "관련 이미지 검색 중..." : "생성 준비 중...",
        isScheduled: false,
      });
      state.activeProgressPostId = k;
    } else {
      const baseTs = Date.now();
      for (let i = 0; i < checked.length; i++) {
        const k = `pending_blog_${baseTs}_${i}`;
        preCreatedKeys.push(k);
        setPostProgress(k, {
          id: k,
          title: topic,
          topic,
          business_id: state.selectedBusinessId || null,
          targetLabel: checked[i].name || "",
          pct: 5,
          shortText: i === 0 ? (willFetchExt ? "관련 이미지 검색 중..." : "생성 준비 중...") : "생성 대기 중...",
          isScheduled: false,
        });
      }
      state.activeProgressPostId = preCreatedKeys[0] || null;
    }
    clearAutoFetchedImages("*");
    if (state.autoImageEnabled && !isAiImageProvider(state.imageProvider)) {
      if (state.perBlogGenerate) {
        stageLabel = "관련 외부 이미지 풀 검색 중";
        setProgress(6, `${stageLabel}...`, "running");
        const webCnt = state.autoImageCount === "auto" ? 6 : state.autoImageCount;
        appendLog(`외부 이미지 풀 자동 검색 시작: "${topic}" (블로그 ${checked.length}개 × ${webCnt}장)`);
        const poolCount = await fetchImagePoolForTargets(topic, checked, webCnt, { silentOnEmpty: true });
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
        const webCnt = state.autoImageCount === "auto" ? 6 : state.autoImageCount;
        appendLog(`외부 이미지 자동 검색 시작: "${topic}" (${webCnt}장)`);
        const added = await fetchRelevantImagesForTopic(topic, webCnt, { silentOnEmpty: true });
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
      const draft = await generateForTarget(null, topic, model, 0, 1, [], preCreatedKeys[0]);
      if (state.cancelRequested) {
        handleCancelledUi();
        return;
      }
      setProgress(100, `글 생성 및 저장 완료: "${draft.title}"`, "done");
      setInlineStatus(els.publishStatus, "글 생성 완료! 아래에서 본문·이미지를 확인한 뒤 '시작하기'로 포스팅하세요.");
      setEditorExpanded(true, { animate: true });
      appendLog(`글 생성 완료: "${draft.title}"`);
      notifyCompletionIfUnfocused("BlogPoster — 글 생성 완료", `"${draft.title}" 생성이 완료되었습니다.`);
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
        const draft = await generateForTarget(target, topic, model, i, checked.length, prevTitles, preCreatedKeys[i]);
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
      setInlineStatus(els.publishStatus, `총 ${checked.length}개 글 생성 완료! 아래에서 확인 후 '시작하기'를 눌러 포스팅하세요.`);
      setEditorExpanded(true, { animate: true });
      notifyCompletionIfUnfocused("BlogPoster — 글 생성 완료", `총 ${checked.length}개 블로그별 새 글 생성이 완료되었습니다.`);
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
    for (const k of preCreatedKeys) clearPostProgress(k);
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
        openBtn.onclick = () => openPostUrlSmart(item.result.url, mode, item.target?.profileId || null);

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

async function runStartPipeline() {
  saveCurrentEditorToDraft();
  const checked = getCheckedTargets();
  if (checked.length === 0) {
    setInlineStatus(els.publishStatus, "2단계(발행 블로그)에서 포스팅할 블로그를 1개 이상 선택해 주세요.", true);
    openFunnelStep(2);
    setStepError(2, "포스팅할 블로그를 1개 이상 선택해 주세요.");
    getMotion().springShake(els.platformAccountsList);
    return;
  }

  clearAlert();
  state.cancelRequested = false;
  const topic = els.topicInput.value.trim();
  const model = els.modelInput?.value.trim() || null;
  const aiReady = Boolean(state.aiAuthOk && state.env?.ai_cli?.installed);

  if (checked.length >= 2) {
    const scopeRadio = document.querySelector('input[name="blog-scope"]:checked');
    state.perBlogGenerate = scopeRadio ? scopeRadio.value === "per_blog" : state.perBlogGenerate;
    if (state.perBlogGenerate && !checked.some((t) => t.key === state.activeDraftKey)) {
      state.activeDraftKey = checked[0]?.key || "";
    }
  } else {
    state.perBlogGenerate = false;
  }

  const hasExistingDraft = state.perBlogGenerate
    ? checked.some((t) => isDraftReady(state.draftsByTarget[t.key]))
    : isDraftReady(state.sharedDraft);

  const topicChanged = Boolean(
    hasExistingDraft &&
      topic &&
      (!state.perBlogGenerate
        ? !isDraftCurrentForTopic(state.sharedDraft, topic)
        : checked.some((t) => !isDraftCurrentForTopic(state.draftsByTarget[t.key], topic)))
  );

  let forceNew = false;
  if (hasExistingDraft && topicChanged) {
    const firstReadyDraft = state.perBlogGenerate
      ? checked.map((t) => state.draftsByTarget[t.key]).find((d) => isDraftReady(d))
      : state.sharedDraft;
    const currentTitle = firstReadyDraft?.title || "";

    const choice = await askStartChoice({ currentTitle, topic, topicChanged: true });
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
  renderDraftTabs();

  const singleNeedsGen = !state.perBlogGenerate && (forceNew || !isDraftReady(state.sharedDraft));
  const missingTargets = state.perBlogGenerate
    ? forceNew
      ? [...checked]
      : checked.filter((t) => !isDraftReady(state.draftsByTarget[t.key]))
    : [];

  if (!state.perBlogGenerate) {
    if (singleNeedsGen) {
      if (!topic) {
        setInlineStatus(els.publishStatus, "글 주제를 입력하거나 '글·이미지 보기'에서 직접 글을 작성해 주세요.", true);
        showAlert({
          level: "warn",
          title: "글 주제가 필요합니다",
          message: "주제를 입력하면 AI가 글을 생성해 바로 포스팅합니다. 직접 작성하려면 아래 '글·이미지 보기'를 펼쳐 주세요.",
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
  const preCreatedKeys = [];

  try {
    if (singleNeedsGen || missingTargets.length > 0) {
      const willFetchExt =
        state.autoImageEnabled && Boolean(topic) && !isAiImageProvider(state.imageProvider);
      if (singleNeedsGen) {
        const k = `pending_blog_${Date.now()}_0`;
        preCreatedKeys.push(k);
        setPostProgress(k, {
          id: k,
          title: topic,
          topic,
          business_id: state.selectedBusinessId || null,
          targetLabel: "",
          pct: 5,
          shortText: willFetchExt && state.images.length === 0 ? "관련 이미지 검색 중..." : "생성 준비 중...",
          isScheduled: false,
        });
        state.activeProgressPostId = k;
      } else {
        const baseTs = Date.now();
        for (let i = 0; i < missingTargets.length; i++) {
          const k = `pending_blog_${baseTs}_${i}`;
          preCreatedKeys.push(k);
          setPostProgress(k, {
            id: k,
            title: topic,
            topic,
            business_id: state.selectedBusinessId || null,
            targetLabel: missingTargets[i].name || "",
            pct: 5,
            shortText: i === 0 ? (willFetchExt ? "관련 이미지 검색 중..." : "생성 준비 중...") : "생성 대기 중...",
            isScheduled: false,
          });
        }
        state.activeProgressPostId = preCreatedKeys[0] || null;
      }
    }
    const topicChangedForRun = Boolean(
      topic &&
        (!state.perBlogGenerate
          ? !isDraftCurrentForTopic(state.sharedDraft, topic)
          : checked.some((t) => !isDraftCurrentForTopic(state.draftsByTarget[t.key], topic)))
    );
    if ((singleNeedsGen || missingTargets.length > 0) && (forceNew || topicChangedForRun)) {
      clearAutoFetchedImages("*");
    }
    if ((singleNeedsGen || missingTargets.length > 0) && state.autoImageEnabled && topic && !isAiImageProvider(state.imageProvider)) {
      if (state.perBlogGenerate && missingTargets.some((t) => getImagesForTarget(t.key).length === 0)) {
        setProgress(6, "관련 외부 이미지 풀 검색 및 다운로드 중...", "running");
        setInlineStatus(els.publishStatus, "관련 이미지 풀 찾는 중...");
        const webCnt = state.autoImageCount === "auto" ? 6 : state.autoImageCount;
        appendLog(`외부 이미지 풀 자동 검색 시작: "${topic}" (블로그 ${missingTargets.length}개 × ${webCnt}장)`);
        const poolCount = await fetchImagePoolForTargets(topic, missingTargets, webCnt, { silentOnEmpty: true });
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
        const webCnt = state.autoImageCount === "auto" ? 6 : state.autoImageCount;
        appendLog(`외부 이미지 자동 검색 시작: "${topic}" (${webCnt}장)`);
        const added = await fetchRelevantImagesForTopic(topic, webCnt, { silentOnEmpty: true });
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
      const draft = await generateForTarget(null, topic, model, 0, 1, [], preCreatedKeys[0]);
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
          const draft = await generateForTarget(target, topic, model, idxInAll, checked.length, existingTitles, preCreatedKeys[i]);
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

      const pubPostId = state.perBlogGenerate
        ? state.postIdsByTarget[target.key]
        : state.activePostId;
      if (pubPostId) {
        state.activePublishPostId = pubPostId;
        setPostProgress(pubPostId, {
          id: pubPostId,
          pct: 20,
          shortText: `${target.name} 업로드 중...`,
        });
      }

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
          businessId: state.selectedBusinessId || null,
          profileId: target.profileId || null,
        });
        results.push({ target, ok: true, result });
        appendLog(`${state.activePublishPrefix}완료: ${result.message}`);

        await recordUploadForPost(pubPostId, target, mode, result);
      } catch (err) {
        const parsed = parseAppError(err);
        if (parsed.code === "CANCELLED" || state.cancelRequested) {
          handleCancelledUi(results);
          return;
        }
        if (parsed.code === "KIE_API_KEY_REQUIRED") {
    showAlert({
      level: "warn",
      title: "Kie.ai API 키가 필요합니다",
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: "Kie.ai API 키 입력하기",
      onAction: () => openSettingsModal({ focusKie: true }),
    });
    return parsed;
  }

  if (
    parsed.code === "INSTAGRAM_LOGIN_REQUIRED" ||
    parsed.code === "FACEBOOK_LOGIN_REQUIRED" ||
    parsed.code === "THREADS_LOGIN_REQUIRED" ||
    parsed.code === "YOUTUBE_LOGIN_REQUIRED" ||
    parsed.code === "TIKTOK_LOGIN_REQUIRED" ||
    parsed.code === "NAVER_TV_LOGIN_REQUIRED"
  ) {
    const snsMap = {
      INSTAGRAM_LOGIN_REQUIRED: { id: "instagram", label: "인스타그램" },
      FACEBOOK_LOGIN_REQUIRED: { id: "facebook", label: "페이스북" },
      THREADS_LOGIN_REQUIRED: { id: "threads", label: "쓰레드" },
      YOUTUBE_LOGIN_REQUIRED: { id: "youtube", label: "유튜브" },
      TIKTOK_LOGIN_REQUIRED: { id: "tiktok", label: "틱톡" },
      NAVER_TV_LOGIN_REQUIRED: { id: "naver_tv", label: "네이버TV" },
    };
    const info = snsMap[parsed.code];
    showAlert({
      level: "warn",
      title: `${info.label} 로그인이 필요합니다`,
      message: parsed.friendly,
      detail: parsed.detail,
      actionLabel: `${info.label} 로그인 창 열기`,
      onAction: () => triggerPlatformLogin(info.id, state.selectedBusinessId || null, null),
    });
    return parsed;
  }

  if (parsed.code === "NAVER_LOGIN_REQUIRED" || parsed.code === "PLATFORM_LOGIN_REQUIRED") {
          ensureAuthForProfile(state.selectedBusinessId, target.profileId || null)[target.platform].status = "warn";
          renderPlatformList();
        }
        results.push({ target, ok: false, rawErr: err, parsed });
        appendLog(`${state.activePublishPrefix}실패: ${parsed.friendly}${parsed.detail ? ` (${parsed.detail})` : ""}`);
      } finally {
        if (pubPostId) clearPostProgress(pubPostId);
        if (state.activePublishPostId === pubPostId) {
          state.activePublishPostId = null;
        }
      }
    }

    renderPublishResults(results, mode);
    const okCount = results.filter((r) => r.ok).length;
    const firstFail = results.find((r) => !r.ok);
    if (!firstFail) {
      setProgress(100, `모든 작업 완료! (${okCount}/${results.length}개 블로그 성공)`, "done");
      setInlineStatus(els.publishStatus, `완료! (${okCount}/${results.length} 성공)`);
      notifyCompletionIfUnfocused(
        "BlogPoster — 포스팅 완료",
        `${okCount}/${results.length}개 블로그 작업이 완료되었습니다.`
      );
    } else {
      setProgress(100, `작업 종료: 성공 ${okCount}건 / 실패 ${results.length - okCount}건`, "error");
      setInlineStatus(els.publishStatus, `성공 ${okCount}건 / 실패 ${results.length - okCount}건`, true);
      notifyCompletionIfUnfocused(
        "BlogPoster — 포스팅 종료",
        `성공 ${okCount}건 / 실패 ${results.length - okCount}건`
      );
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
    for (const k of preCreatedKeys) clearPostProgress(k);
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

function clearPresetDeleteConfirm() {
  clearTimeout(state.confirmDeletePresetTimer);
  state.confirmDeletePresetId = null;
  if (els.deletePresetBtn) {
    els.deletePresetBtn.textContent = "삭제";
  }
}

function getVisiblePresetsForBusiness(businessId) {
  const bizId = String(businessId || "").trim();
  const businessPresets = bizId
    ? state.presets.filter((p) => p.business_id === bizId)
    : [];
  const sharedPresets = state.presets.filter((p) => !p.business_id);
  return { businessPresets, sharedPresets };
}

function getVisiblePresetListForBusiness(businessId) {
  const { businessPresets, sharedPresets } = getVisiblePresetsForBusiness(businessId);
  return [...businessPresets, ...sharedPresets];
}

function renderPresetSelect() {
  clearPresetDeleteConfirm();
  const biz = getSelectedBusiness();
  const bizId = biz?.id || "";
  const { businessPresets, sharedPresets } = getVisiblePresetsForBusiness(bizId);
  const visibleAll = [...businessPresets, ...sharedPresets];

  if (els.presetScopeSelect) {
    els.presetScopeSelect.innerHTML = "";
    const sharedOpt = document.createElement("option");
    sharedOpt.value = "";
    sharedOpt.textContent = "공용 프리셋";
    els.presetScopeSelect.appendChild(sharedOpt);
    if (biz) {
      const bizOpt = document.createElement("option");
      bizOpt.value = biz.id;
      bizOpt.textContent = `${biz.name} 전용`;
      els.presetScopeSelect.appendChild(bizOpt);
    }
  }

  els.presetSelect.innerHTML = "";
  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent =
    visibleAll.length > 0 ? `프리셋 선택... (${visibleAll.length}개)` : "저장된 프리셋 없음";
  els.presetSelect.appendChild(placeholder);

  const appendOption = (parent, preset) => {
    const opt = document.createElement("option");
    opt.value = preset.id;
    const isDefault = Boolean(biz?.default_preset_id && biz.default_preset_id === preset.id);
    opt.textContent = isDefault ? `★ ${preset.name} (기본)` : preset.name;
    parent.appendChild(opt);
  };

  if (businessPresets.length > 0 && biz) {
    const grp = document.createElement("optgroup");
    grp.label = `${biz.name} 전용 프리셋`;
    for (const preset of businessPresets) appendOption(grp, preset);
    els.presetSelect.appendChild(grp);
  }
  if (sharedPresets.length > 0) {
    const grp = document.createElement("optgroup");
    grp.label = "공용 프리셋";
    for (const preset of sharedPresets) appendOption(grp, preset);
    els.presetSelect.appendChild(grp);
  }

  const stillExists = visibleAll.some((p) => p.id === state.selectedPresetId);
  if (!stillExists) {
    state.selectedPresetId = "";
  }
  els.presetSelect.value = state.selectedPresetId;
  els.deletePresetBtn.classList.toggle("hidden", !state.selectedPresetId);
  els.deletePresetBtn.disabled = !state.selectedPresetId;
  if (els.setDefaultPresetBtn) {
    const showDefaultBtn = Boolean(biz && state.selectedPresetId);
    els.setDefaultPresetBtn.classList.toggle("hidden", !showDefaultBtn);
    const isAlreadyDefault = Boolean(biz && biz.default_preset_id === state.selectedPresetId);
    els.setDefaultPresetBtn.textContent = isAlreadyDefault ? "★ 기본 해제" : "기본으로";
  }
  renderPlatformList();
  renderBusinessPresetsSection();
  window.SchedulerStudio?.onSharedStateChanged();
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

async function commitSavePreset() {
  const name = els.presetNameInput.value.trim();
  const text = els.instructionsInput.value.trim();
  const scopeBizId = els.presetScopeSelect?.value.trim() || null;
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

  // Optimistic UI: match both name AND scope so business-exclusive and shared presets don't clobber each other
  const existing = state.presets.find(
    (p) => p.name === name && (p.business_id || null) === scopeBizId
  );
  if (existing) {
    existing.text = text;
    state.selectedPresetId = existing.id;
  } else {
    const id = String(Date.now());
    state.presets.push({ id, name, text, business_id: scopeBizId });
    state.selectedPresetId = id;
  }
  renderPresetSelect();
  els.presetSaveRow.classList.add("hidden");
  setInlineStatus(els.publishStatus, `프리셋 '${name}' 저장 완료`);

  try {
    await invoke("save_instruction_presets", { presets: state.presets });
    appendLog(`지시사항 프리셋 저장 완료: "${name}"${scopeBizId ? " (업체 전용)" : " (공용)"}`);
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
els.checkAllLoginBtn.addEventListener("click", () => checkAllPlatformLogins());

// Funnel Navigation, Collapsed Summary Click & IME-safe Enter Keys
document.querySelectorAll("[data-open-step]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const idx = parseInt(btn.dataset.openStep || "", 10);
    if (Number.isFinite(idx)) openFunnelStep(idx);
  });
});

els.nextStepTopicBtn.addEventListener("click", () => advanceFunnelStep(0));
els.nextStepEditorBtn?.addEventListener("click", () => openFunnelStep(2));
els.blogManageProfilesBtn?.addEventListener("click", () => {
  window.BlogPosterBridge?.openBrowserProfileManager?.(state.selectedBusinessId || null);
});
els.blogSetupGenerateBtn?.addEventListener("click", () => {
  const topic = els.topicInput.value.trim();
  if (!topic) {
    setStepError(0, "생성할 글 주제를 입력해 주세요.");
    getMotion().springShake(els.topicInput);
    els.topicInput.focus();
    return;
  }
  openFunnelStep(1);
  void runGenerateOnly();
});

els.topicInput.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    e.preventDefault();
    advanceFunnelStep(0);
  }
});

els.instructionsInput?.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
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
  state.activeStep = 1;
  setEditorExpanded(true, { animate: false });
  renderFunnel({ animate: true, focus: false });
  const sc = document.querySelector(".stage-content");
  if (sc) sc.scrollTop = 0;
  requestAnimationFrame(() => els.postTitle?.focus({ preventScroll: true }));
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

els.modelInput?.addEventListener("input", () => {
  const cliId = els.aiCliProviderSelect?.value || getActiveAiCliId();
  saveModelForCli(cliId, els.modelInput.value.trim());
  syncTopbarChips();
  updateFunnelSummaries();
});

els.aiCliProviderSelect?.addEventListener("change", () => {
  const cliId = els.aiCliProviderSelect.value;
  populateModelPresetsForCli(cliId);
  if (els.modelInput) els.modelInput.value = getSavedModelForCli(cliId);
});

els.aiCliVerifyBtn?.addEventListener("click", async () => {
  const cliId = els.aiCliProviderSelect?.value || getActiveAiCliId();
  try {
    els.aiCliVerifyBtn.disabled = true;
    const auth = await invoke("verify_ai_auth", { provider: cliId });
    if (cliId === getActiveAiCliId()) {
      state.aiAuthOk = Boolean(auth?.authenticated);
      updateEnvStatusButton();
      syncActionButtonsState();
    }
    if (els.aiCliStatusPill) {
      setPillState(els.aiCliStatusPill, auth?.authenticated ? "ok" : "warn", auth?.authenticated ? "인증 완료" : "로그인 필요");
    }
    showToast(auth?.message || (auth?.authenticated ? "인증이 확인되었습니다." : "로그인이 필요합니다."));
  } catch (err) {
    presentParsedError(err, "AI CLI 인증 확인 실패");
  } finally {
    els.aiCliVerifyBtn.disabled = false;
  }
});

els.aiCliLoginBtn?.addEventListener("click", async () => {
  const cliId = els.aiCliProviderSelect?.value || getActiveAiCliId();
  try {
    const msg = await invoke("open_ai_login", { provider: cliId });
    showToast(msg);
  } catch (err) {
    presentParsedError(err, "AI CLI 로그인 열기 실패");
  }
});

document.querySelectorAll('input[name="blog-image-mode"]').forEach((radio) => {
  radio.addEventListener("change", () => {
    state.blogImageMode = radio.value || "none";
    syncBlogImageModeUi();
  });
});

document.querySelectorAll('input[name="blog-scope"]').forEach((radio) => {
  radio.addEventListener("change", () => {
    state.perBlogGenerate = radio.value === "per_blog";
    localStorage.setItem(STORAGE_KEYS.perBlogGenerate, String(state.perBlogGenerate));
    renderDraftTabs();
    renderImages();
    renderEditorSummary();
    syncActionButtonsState();
  });
});

els.autoImageCount.value = String(state.autoImageCount);
els.autoImageCount.addEventListener("change", () => {
  const raw = els.autoImageCount.value;
  if (raw === "auto") {
    state.autoImageCount = "auto";
    localStorage.setItem(STORAGE_KEYS.autoImageCount, "auto");
  } else {
    const n = Math.min(12, Math.max(1, parseInt(raw, 10) || 6));
    state.autoImageCount = n;
    localStorage.setItem(STORAGE_KEYS.autoImageCount, String(n));
  }
  updateImagePriceDisplay();
  updateFunnelSummaries();
});

els.imageProviderSelect?.addEventListener("change", () => {
  const chosen = els.imageProviderSelect.value;
  if (!isProviderConfigured(chosen)) {
    openSettingsModal();
    syncImageProviderUi({ reloadModels: false });
    return;
  }
  state.imageProvider = chosen;
  state.activeImagePrice = null;
  syncImageProviderUi({ reloadModels: true });
  void persistImageSettingsPatch({ provider: chosen });
});

els.imageModelSelect?.addEventListener("change", () => {
  const chosen = els.imageModelSelect.value;
  if (state.imageProvider === "deapi") {
    state.imageSettings.deapi_model = chosen;
    void persistImageSettingsPatch({ deapi_model: chosen });
  } else if (state.imageProvider === "kie") {
    state.imageSettings.kie_model = chosen;
    void persistImageSettingsPatch({ kie_model: chosen });
  }
  syncImageProviderUi({ reloadModels: false });
  void loadPriceForSelection();
});

els.refreshModelsBtn?.addEventListener("click", () => {
  if (state.imageProvider === "web") return;
  void loadModelsForProvider(state.imageProvider, { force: true });
});

els.settingsBtn?.addEventListener("click", () => openSettingsModal());
els.settingsCloseBtn?.addEventListener("click", closeSettingsModal);
els.settingsCancelBtn?.addEventListener("click", closeSettingsModal);
els.settingsSaveBtn?.addEventListener("click", saveSettingsFromModal);
els.settingsModal?.addEventListener("click", (e) => {
  if (e.target === els.settingsModal) closeSettingsModal();
});
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  if (els.settingsModal && !els.settingsModal.classList.contains("hidden")) {
    closeSettingsModal();
    return;
  }
  const hasOpenModal = Array.from(document.querySelectorAll(".modal-backdrop")).some(
    (m) => !m.classList.contains("hidden")
  );
  if (!hasOpenModal && els.alertBanner && !els.alertBanner.classList.contains("hidden")) {
    clearAlert();
  }
});

els.deapiDocsBtn?.addEventListener("click", () => openExternalSafe("https://docs.deapi.ai/models"));
els.kieDocsBtn?.addEventListener("click", () => openExternalSafe("https://docs.kie.ai"));
els.naverOpenapiDocsBtn?.addEventListener("click", () =>
  openExternalSafe("https://console.ncloud.com/")
);
els.naverAdDocsBtn?.addEventListener("click", () =>
  openExternalSafe("https://manage.searchad.naver.com/")
);
els.naverTrendTestBtn?.addEventListener("click", async () => {
  if (!els.naverTrendTestBtn) return;
  const candidate = {
    naver_client_id: els.naverClientIdInput?.value.trim() || "",
    naver_client_secret: els.naverClientSecretInput?.value.trim() || "",
    naver_ad_api_key: els.naverAdKeyInput?.value.trim() || "",
    naver_ad_secret_key: els.naverAdSecretInput?.value.trim() || "",
    naver_ad_customer_id: els.naverAdCustomerInput?.value.trim() || "",
  };
  els.naverTrendTestBtn.disabled = true;
  if (els.naverTrendTestHint) els.naverTrendTestHint.textContent = "연결 확인 중...";
  try {
    const res = await invoke("test_trend_api_settings", { settings: candidate });
    renderNaverTrendStatusPill(candidate);
    if (els.naverTrendTestHint) {
      els.naverTrendTestHint.textContent = `NAVER API HUB: ${res.naver_openapi_msg} · 검색광고: ${res.naver_searchad_msg}`;
    }
  } catch (err) {
    if (els.naverTrendTestHint) {
      els.naverTrendTestHint.textContent = `테스트 실패: ${err}`;
    }
  } finally {
    els.naverTrendTestBtn.disabled = false;
  }
});

els.deapiKeyToggle?.addEventListener("click", () => {
  const hidden = els.deapiKeyInput.type === "password";
  els.deapiKeyInput.type = hidden ? "text" : "password";
  els.deapiKeyToggle.textContent = hidden ? "숨기기" : "보기";
});

els.kieKeyToggle?.addEventListener("click", () => {
  const hidden = els.kieKeyInput.type === "password";
  els.kieKeyInput.type = hidden ? "text" : "password";
  els.kieKeyToggle.textContent = hidden ? "숨기기" : "보기";
});

els.deapiKeyInput?.addEventListener("input", () => renderProviderBalanceUi("deapi", null));
els.kieKeyInput?.addEventListener("input", () => renderProviderBalanceUi("kie", null));

els.deapiBalanceBtn?.addEventListener("click", () => {
  void refreshProviderBalance("deapi", { apiKeyOverride: els.deapiKeyInput.value.trim() });
});
els.kieBalanceBtn?.addEventListener("click", () => {
  void refreshProviderBalance("kie", { apiKeyOverride: els.kieKeyInput.value.trim() });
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

els.toggleConfirmPostBtn?.addEventListener("click", async () => {
  try {
    let post = getCurrentActivePostRecord();
    if (!post || state.editorDirty) {
      post = await saveActiveEditorPost({ explicit: false });
    }
    if (!post) return;
    const nextConfirmed = !Boolean(post.confirmed);
    const updated = await invoke("set_post_confirmed", {
      postId: post.id,
      confirmed: nextConfirmed,
    });
    mergeUpdatedPostIntoState(updated);
    window.SchedulerStudio?.onSharedStateChanged();
    showToast(
      nextConfirmed
        ? "이 글을 스케줄러 업로드 대상(승인됨)으로 지정했습니다."
        : "글의 발행 승인을 해제했습니다."
    );
  } catch (err) {
    presentParsedError(err, "글 승인 상태 변경 실패");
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
    if (state.autoImageEnabled && isAiImageProvider(state.imageProvider)) {
      clearAutoFetchedImages(activeTarget.key);
    }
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
    notifyCompletionIfUnfocused("BlogPoster — 글 재생성 완료", `${activeTarget.name} · "${draft.title}"`);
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
  clearPresetDeleteConfirm();
  const biz = getSelectedBusiness();
  els.deletePresetBtn.classList.toggle("hidden", !state.selectedPresetId);
  els.deletePresetBtn.disabled = !state.selectedPresetId;
  if (els.setDefaultPresetBtn) {
    const showDefaultBtn = Boolean(biz && state.selectedPresetId);
    els.setDefaultPresetBtn.classList.toggle("hidden", !showDefaultBtn);
    const isAlreadyDefault = Boolean(biz && biz.default_preset_id === state.selectedPresetId);
    els.setDefaultPresetBtn.textContent = isAlreadyDefault ? "★ 기본 해제" : "기본으로";
  }
  const found = state.presets.find((p) => p.id === state.selectedPresetId);
  if (found) {
    els.instructionsInput.value = found.text;
    appendLog(`프리셋 적용: "${found.name}"`);
  }
});

els.setDefaultPresetBtn?.addEventListener("click", async () => {
  const biz = getSelectedBusiness();
  if (!biz || !state.selectedPresetId) return;
  const isClearing = biz.default_preset_id === state.selectedPresetId;
  const nextDefaultId = isClearing ? null : state.selectedPresetId;
  const updatedProfile = {
    ...biz,
    default_preset_id: nextDefaultId,
    updated_at: Date.now(),
  };
  try {
    const saved = await invoke("upsert_business", { profile: updatedProfile });
    const rest = state.businesses.filter((b) => b.id !== saved.id);
    state.businesses = [saved, ...rest];
    renderPresetSelect();
    if (state.editingBusinessId === saved.id) {
      renderBusinessPresetsSection(saved.default_preset_id || "");
    }
    showToast(
      nextDefaultId
        ? `'${saved.name}'의 기본 프리셋으로 설정했습니다.`
        : `'${saved.name}'의 기본 프리셋을 해제했습니다.`
    );
  } catch (err) {
    presentParsedError(err, "기본 프리셋 지정 실패");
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
  if (els.presetScopeSelect) {
    els.presetScopeSelect.value = current?.business_id || (state.selectedBusinessId || "");
  }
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
  if (state.confirmDeletePresetId !== state.selectedPresetId) {
    state.confirmDeletePresetId = state.selectedPresetId;
    els.deletePresetBtn.textContent = "삭제 확인";
    clearTimeout(state.confirmDeletePresetTimer);
    state.confirmDeletePresetTimer = setTimeout(() => {
      clearPresetDeleteConfirm();
    }, 3000);
    return;
  }

  clearPresetDeleteConfirm();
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

els.navStudioAgent?.addEventListener("click", () => setStageTab("agent"));
els.navStudioBlog?.addEventListener("click", () => setStageTab("blog"));
els.navStudioTrend?.addEventListener("click", () => setStageTab("trend"));
els.navStudioQuality?.addEventListener("click", () => setStageTab("quality"));
els.blogQualityManageBtn?.addEventListener("click", () => {
  window.QualityStudio?.openDirectives?.(state.selectedBusinessId || "", "blog");
});
els.navStudioCardnews?.addEventListener("click", () => setStageTab("cardnews"));
els.navStudioShorts?.addEventListener("click", () => setStageTab("shorts"));
els.navStudioMotion?.addEventListener("click", () => setStageTab("motion"));
els.navStudioSingleImage?.addEventListener("click", () => setStageTab("single-image"));
els.businessTabBtn?.addEventListener("click", () => setStageTab("business"));
els.navStudioScheduler?.addEventListener("click", () => setStageTab("scheduler"));

els.topbarAiCliSelect?.addEventListener("change", () => {
  const chosen = els.topbarAiCliSelect.value;
  if (chosen && chosen !== getActiveAiCliId()) {
    void switchActiveAiCli(chosen, { rerunOnboarding: false });
  }
});

els.topbarModelSelect?.addEventListener("change", () => {
  const chosen = els.topbarModelSelect.value.trim();
  if (els.modelInput) els.modelInput.value = chosen;
  saveModelForCli(getActiveAiCliId(), chosen);
  syncTopbarChips();
  updateFunnelSummaries();
});
els.topbarImagePill?.addEventListener("click", () => openSettingsModal());

els.bizUseForPostBtn?.addEventListener("click", () => {
  if (state.editingBusinessId) {
    setSelectedBusinessId(state.editingBusinessId);
  }
  resetForNewPost();
  setStageTab("blog");
  els.topicInput?.focus();
});

els.postBusinessSelect?.addEventListener("change", () => {
  if (els.postBusinessSelect.value === "__manage__") {
    els.postBusinessSelect.value = state.selectedBusinessId || "";
    setStageTab("business");
    return;
  }
  setSelectedBusinessId(els.postBusinessSelect.value);
});
els.imageRefModeSelect?.addEventListener("change", () => {
  state.imageRefMode = els.imageRefModeSelect.value || "auto";
  localStorage.setItem(STORAGE_KEYS.imageRefMode, state.imageRefMode);
  syncBusinessImageRefUi();
});

els.bizNameInput?.addEventListener("input", () => setBusinessDirty(true));
els.bizCategoryInput?.addEventListener("input", () => setBusinessDirty(true));
els.bizDescriptionInput?.addEventListener("input", () => setBusinessDirty(true));

els.newBusinessBtn?.addEventListener("click", resetBusinessForm);
els.bizSaveBtn?.addEventListener("click", saveBusinessForm);
els.bizDeleteBtn?.addEventListener("click", handleDeleteBusinessClick);
els.bizPickImagesBtn?.addEventListener("click", pickAndImportBusinessImages);
els.bizDefaultPresetSelect?.addEventListener("change", () => setBusinessDirty(true));
[
  els.bizDefaultProfBlog,
  els.bizDefaultProfCardnews,
  els.bizDefaultProfShorts,
  els.bizDefaultProfMotion,
].forEach((sel) => sel?.addEventListener("change", () => setBusinessDirty(true)));
els.bizOpenNaverLoginBtn?.addEventListener("click", () => {
  if (state.editingBusinessId) void triggerPlatformLogin("naver", state.editingBusinessId);
});
els.bizOpenTistoryLoginBtn?.addEventListener("click", () => {
  if (state.editingBusinessId) void triggerPlatformLogin("tistory", state.editingBusinessId);
});
els.bizCheckLoginBtn?.addEventListener("click", () => {
  if (state.editingBusinessId) {
    void checkAllPlatformLogins({ silent: false, businessId: state.editingBusinessId });
  }
});
const handleAddBizExtraProfile = async () => {
  if (!state.editingBusinessId) return;
  const platId = els.bizExtraProfilePlatform?.value || "all";
  const label = els.bizExtraProfileLabel?.value || "";
  const note = els.bizExtraProfileNote?.value || "";
  if (els.bizAddExtraProfileBtn) els.bizAddExtraProfileBtn.disabled = true;
  try {
    await addExtraProfile(state.editingBusinessId, platId, label, note);
    if (els.bizExtraProfileLabel) els.bizExtraProfileLabel.value = "";
    if (els.bizExtraProfileNote) els.bizExtraProfileNote.value = "";
  } catch (err) {
    presentParsedError(err, "브라우저 프로필 생성 실패");
  } finally {
    if (els.bizAddExtraProfileBtn) els.bizAddExtraProfileBtn.disabled = !state.editingBusinessId;
  }
};
els.bizAddExtraProfileBtn?.addEventListener("click", handleAddBizExtraProfile);
els.bizExtraProfileLabel?.addEventListener("keydown", (e) => {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Enter") {
    e.preventDefault();
    void handleAddBizExtraProfile();
  }
});
els.bizAddPresetBtn?.addEventListener("click", async () => {
  const bizId = state.editingBusinessId;
  if (!bizId) {
    showAlert({
      level: "warn",
      title: "업체를 먼저 저장해 주세요",
      message: "업체 전용 프리셋을 추가하려면 먼저 업체정보를 저장해야 합니다.",
    });
    return;
  }
  const name = els.bizNewPresetName?.value.trim() || "";
  const text = els.bizNewPresetText?.value.trim() || "";
  if (!name || !text) {
    getMotion().springShake(!name ? els.bizNewPresetName : els.bizNewPresetText);
    return;
  }
  const prev = state.presets.map((p) => ({ ...p }));
  const existing = state.presets.find((p) => p.name === name && p.business_id === bizId);
  if (existing) {
    existing.text = text;
  } else {
    state.presets.push({ id: String(Date.now()), name, text, business_id: bizId });
  }
  renderPresetSelect();
  if (els.bizNewPresetName) els.bizNewPresetName.value = "";
  if (els.bizNewPresetText) els.bizNewPresetText.value = "";
  try {
    await invoke("save_instruction_presets", { presets: state.presets });
    showToast(`'${name}' 전용 프리셋을 추가했습니다.`);
  } catch (err) {
    state.presets = prev;
    renderPresetSelect();
    presentParsedError(err, "업체 전용 프리셋 저장 실패");
  }
});

els.topbarSchedRunningPill?.addEventListener("click", () => {
  setStageTab("scheduler");
  if (state.runningSchedulerJobId) {
    window.SchedulerStudio?.focusJob?.(state.runningSchedulerJobId);
  }
});

listen("navigate-tab", (event) => {
  const tab = String(event.payload || "").trim();
  if (tab) setStageTab(tab);
});

listen("open-settings", (event) => {
  if (els.onboardingView && !els.onboardingView.classList.contains("hidden")) {
    showWorkspaceView();
  }
  const target = String(event?.payload || "").trim().toLowerCase();
  openSettingsModal({
    focusKie: target === "kie",
    focusNaverTrend: target === "naver" || target === "trend",
  });
});

listen("scheduler-shorts-updated", () => {
  window.ShortsStudio?.onSharedStateChanged?.();
  window.MotionStudio?.onSharedStateChanged?.();
  window.SchedulerStudio?.onSharedStateChanged?.();
});

listen("scheduler-posts-updated", () => {
  void loadSavedPosts();
  window.SchedulerStudio?.onSharedStateChanged();
});

listen("scheduler-progress", (event) => {
  const p = event.payload || {};
  syncSchedulerRunningGlobal(p.finished ? null : p);

  const tempKey = `sched_job_${p.job_id}`;
  if (p.action === "generate_blog" || p.action === "generate_and_upload_blog") {
    if (p.finished) {
      clearPostProgress(tempKey);
      if (p.post_id) clearPostProgress(p.post_id);
      return;
    }
    if (p.post_id) {
      if (state.postProgress.has(tempKey)) {
        migratePostProgress(tempKey, p.post_id, {
          title: p.title || p.topic || p.job_name,
          pct: p.pct,
          shortText: p.stage,
          isScheduled: true,
        });
      } else {
        setPostProgress(p.post_id, {
          id: p.post_id,
          title: p.title || p.topic || p.job_name,
          topic: p.topic || "",
          business_id: p.business_id || null,
          pct: p.pct,
          shortText: p.stage,
          isScheduled: true,
        });
      }
    } else {
      setPostProgress(tempKey, {
        id: tempKey,
        title: p.title || p.topic || p.job_name,
        topic: p.topic || "",
        business_id: p.business_id || null,
        pct: p.pct,
        shortText: p.stage,
        isScheduled: true,
      });
    }
  } else if (p.action === "upload_confirmed_blog" && p.post_id) {
    if (p.finished) {
      clearPostProgress(p.post_id);
    } else {
      setPostProgress(p.post_id, {
        id: p.post_id,
        pct: p.pct,
        shortText: p.stage,
        isScheduled: true,
      });
    }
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
  if (state.activePublishPostId && state.postProgress.has(state.activePublishPostId)) {
    const cur = state.postProgress.get(state.activePublishPostId);
    setPostProgress(state.activePublishPostId, {
      pct: Math.min(95, (cur?.pct || 20) + 14),
      shortText: msg || cur?.shortText || "업로드 중...",
    });
  }
});

listen("image-progress", (event) => {
  const msg = String(event.payload || "");
  if (!msg) return;
  appendLog(msg);
  if (state.busyExecution || state.busyImageFetch) {
    els.progressStage.textContent = msg;
    setInlineStatus(els.publishStatus, msg);
  }
  if (state.activeProgressPostId && state.postProgress.has(state.activeProgressPostId)) {
    const cur = state.postProgress.get(state.activeProgressPostId);
    setPostProgress(state.activeProgressPostId, {
      pct: Math.min(92, Math.max(60, (cur?.pct || 60) + 6)),
      shortText: msg,
    });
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

window.BlogPosterBridge = {
  invoke,
  listen,
  state,
  isProviderConfigured,
  getSelectedImageModel,
  resolveEffectiveImageProvider,
  openSettingsModal,
  setStageTab,
  reportTrayProgress,
  notifyCompletionIfUnfocused,
  presentParsedError,
  showAlert,
  clearAlert,
  showToast,
  getTextModel: () => els.modelInput?.value.trim() || null,
  getActiveAiCliId: () => getActiveAiCliId(),
  getModelPresets: () => getActiveAiCliPresets(),
  syncTopbarForActiveTab: syncTopbarChips,
  attachImageToBlog(path, meta = {}) {
    if (!path) return false;
    const next = [...getActiveImages()];
    if (!next.includes(path)) {
      next.push(path);
    }
    state.imageMeta[path] = {
      ...(state.imageMeta[path] || {}),
      thumb: meta.thumb || state.imageMeta[path]?.thumb || "",
      title: meta.title || state.imageMeta[path]?.title || "단일 생성 이미지",
      sourceUrl: null,
      auto: false,
    };
    setActiveImages(next);
    if (state.blogImageMode === "none") {
      state.blogImageMode = "manual";
    }
    renderImages();
    scheduleAutoSave();
    showToast("블로그 글에 이미지를 첨부했습니다.");
    return true;
  },
  attachImageToCardNews(path, label = "") {
    if (!path) return false;
    return window.CardNewsStudio?.addExternalRefImage?.(path, label) ?? false;
  },
  appendLog,
  getMotion,
  loadModelsForProvider,
  syncImageProviderUi,
  createSidebarTaskItem,
  createSidebarTagList,
  createSidebarProgressBar,
  applySidebarProgressBar,
  renderSidebarEmptyState,
  formatShortTimestamp,
  loadSavedPosts,
  loadBusinesses,
  loadInstructionPresets,
  getVisiblePresetsForBusiness,
  getExtraProfilesForBusiness: (businessId, platformId = null) =>
    getExtraProfilesFor(businessId || null, platformId),
  getSelectableBrowserProfiles: (businessId, platformId = null) =>
    getSelectableBrowserProfiles(businessId || null, platformId),
  getSelectableBrowserProfilesForChannel: (businessId, channel) =>
    getSelectableBrowserProfilesForChannel(businessId || null, channel),
  getDefaultBrowserProfileForChannel: (businessId, channel, platformId = null) =>
    getDefaultBrowserProfileForChannel(businessId || null, channel, platformId),
  createBlogStylePublishBoard({
    containerEl,
    profilePillEl = null,
    checkAllBtnEl = null,
    countBadgeEl = null,
    platforms = [],
    channel = "cardnews",
    getBusinessId = () => null,
    defaultPrimaryPlatform = "",
    onChange = null,
  }) {
    const selectedMap = new Map(); // key: `${platId}::${profId}` -> { checked, visibility, target_url }
    let lastBizProfKey = "__init__";
    let checkingAll = false;

    const makeKey = (platId, profId) => `${platId}::${profId || ""}`;
    const ensureRow = (platId, profId) => {
      const k = makeKey(platId, profId);
      if (!selectedMap.has(k)) {
        selectedMap.set(k, { checked: false, visibility: "public", target_url: "" });
      }
      return selectedMap.get(k);
    };

    const syncSummary = () => {
      const count = getSelectedTargets().length;
      if (countBadgeEl) {
        countBadgeEl.textContent = `선택 ${count}곳`;
        countBadgeEl.className = `pill ${count > 0 ? "pill-accent" : "pill-neutral"}`;
      }
    };

    const getSelectedTargets = () => {
      const bizId = getBusinessId() || null;
      const out = [];
      for (const plat of platforms) {
        const profiles = getSelectableBrowserProfiles(bizId, plat.id);
        for (const pr of profiles) {
          const st = selectedMap.get(makeKey(plat.id, pr.id));
          if (!st?.checked) continue;
          out.push({
            platform: plat.id,
            profile_id: pr.id || null,
            visibility: plat.id === "youtube" ? st.visibility || "public" : null,
            target_url: plat.id === "facebook" && st.target_url?.trim() ? st.target_url.trim() : null,
          });
        }
      }
      return out;
    };

    const checkOne = async (platId, profId) => {
      const bizId = getBusinessId() || null;
      const auth = ensureAuthForProfile(bizId, profId || null);
      auth[platId] = { ...(auth[platId] || {}), status: "loading", account: auth[platId]?.account || "" };
      render();
      try {
        const st = await invoke("check_platform_login", {
          platform: platId,
          businessId: bizId,
          profileId: profId || null,
        });
        if (st?.logged_in) {
          auth[platId] = { status: "ok", account: st.account || "" };
        } else {
          auth[platId] = { status: "warn", account: "" };
        }
      } catch (_) {
        auth[platId] = { status: "err", account: "" };
      }
      render();
    };

    const checkAllLogins = async () => {
      if (checkingAll) return;
      checkingAll = true;
      if (checkAllBtnEl) {
        checkAllBtnEl.disabled = true;
        checkAllBtnEl.textContent = "확인 중...";
      }
      try {
        const bizId = getBusinessId() || null;
        for (const plat of platforms) {
          await checkOne(plat.id, "");
          const extras = getExtraProfilesFor(bizId, plat.id);
          for (const ep of extras) {
            if (selectedMap.get(makeKey(plat.id, ep.id))?.checked) {
              await checkOne(plat.id, ep.id);
            }
          }
        }
      } finally {
        checkingAll = false;
        if (checkAllBtnEl) {
          checkAllBtnEl.disabled = false;
          checkAllBtnEl.textContent = "전체 로그인 확인";
        }
      }
    };

    if (checkAllBtnEl) {
      checkAllBtnEl.onclick = () => void checkAllLogins();
    }

    const render = () => {
      if (!containerEl) return;
      const bizId = getBusinessId() || null;
      const biz = bizId ? state.businesses.find((b) => b.id === bizId) : null;
      const defChanProf = getDefaultBrowserProfileForChannel(bizId, channel) || "";
      const defProfObj = defChanProf
        ? (biz?.extra_profiles || []).find((ep) => ep.id === defChanProf) || null
        : null;

      if (profilePillEl) {
        setPillState(
          profilePillEl,
          biz ? "accent" : "neutral",
          biz
            ? defProfObj
              ? `프로필: ${biz.name} · ${defProfObj.label}`
              : `프로필: ${biz.name}`
            : "프로필: 미지정 (기본)"
        );
      }

      const bizProfKey = `${bizId || ""}|${defChanProf}`;
      if (bizProfKey !== lastBizProfKey) {
        lastBizProfKey = bizProfKey;
        const primaryPlat = defaultPrimaryPlatform || platforms[0]?.id || "";
        if (primaryPlat) {
          const autoProf = getDefaultBrowserProfileForChannel(bizId, channel, primaryPlat) || "";
          for (const st of selectedMap.values()) {
            st.checked = false;
          }
          ensureRow(primaryPlat, autoProf).checked = true;
        }
      }

      const chromeReady = Boolean(state.env?.chrome?.installed);
      containerEl.innerHTML = "";
      for (const plat of platforms) {
        const meta = ALL_UPLOAD_PLATFORMS.find((x) => x.id === plat.id) || {
          id: plat.id,
          label: plat.label,
          badge: plat.id.slice(0, 2).toUpperCase(),
        };
        const defAuth = ensureAuthForProfile(bizId, null)[plat.id] || { status: "neutral", account: "" };
        const isOk = defAuth.status === "ok";

        const card = document.createElement("div");
        card.className = "platform-card";

        const head = document.createElement("div");
        head.className = "platform-head";

        const titleWrap = document.createElement("div");
        titleWrap.className = "platform-title";

        const mark = document.createElement("span");
        mark.className = `platform-mark platform-mark-${plat.id}`;
        mark.textContent = meta.badge;
        mark.setAttribute("aria-hidden", "true");

        const nameSpan = document.createElement("span");
        nameSpan.textContent = plat.label;

        const badge = document.createElement("span");
        const [kind, label] = formatAuthBadge(defAuth);
        setPillState(badge, kind, label);
        titleWrap.append(mark, nameSpan, badge);

        const actions = document.createElement("div");
        actions.className = "platform-actions";

        const loginBtn = document.createElement("button");
        loginBtn.type = "button";
        loginBtn.className = isOk
          ? "btn btn-ghost btn-sm"
          : defAuth.status === "warn"
            ? "btn btn-primary btn-sm"
            : "btn btn-secondary btn-sm";
        loginBtn.textContent = isOk ? "재로그인" : "로그인 창";
        loginBtn.disabled = !chromeReady;
        loginBtn.onclick = () => void triggerPlatformLogin(plat.id, bizId, null);

        const checkBtn = document.createElement("button");
        checkBtn.type = "button";
        checkBtn.className = isOk ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
        checkBtn.textContent = isOk ? "↻" : "확인";
        checkBtn.title = "로그인 상태 다시 확인";
        checkBtn.disabled = !chromeReady;
        checkBtn.onclick = () => void checkOne(plat.id, "");

        actions.append(loginBtn, checkBtn);
        head.append(titleWrap, actions);
        card.appendChild(head);

        const listEl = document.createElement("div");
        listEl.className = "blog-target-list";
        const profiles = getSelectableBrowserProfiles(bizId, plat.id);
        for (const pr of profiles) {
          const rowState = ensureRow(plat.id, pr.id);
          const row = document.createElement("label");
          row.className = `blog-target-row${rowState.checked ? " is-checked" : ""}`;

          const cb = document.createElement("input");
          cb.type = "checkbox";
          cb.checked = rowState.checked;
          cb.onchange = () => {
            rowState.checked = cb.checked;
            row.classList.toggle("is-checked", cb.checked);
            syncSummary();
            onChange?.();
          };

          const info = document.createElement("div");
          info.className = "blog-target-info";
          const nameEl = document.createElement("span");
          nameEl.className = "blog-target-name";
          nameEl.textContent = pr.displayLabel;
          const subEl = document.createElement("span");
          subEl.className = "blog-target-url";
          subEl.textContent = pr.isDefault
            ? defAuth.account || (biz ? "업체 기본 Chrome 프로필" : "공용 기본 Chrome 프로필")
            : pr.note || "추가 Chrome 프로필";
          info.append(nameEl, subEl);

          row.append(cb, info);

          if (plat.id === "youtube") {
            const visSel = document.createElement("select");
            visSel.className = "blog-target-extra-input";
            for (const [v, lbl] of [
              ["public", "전체공개"],
              ["unlisted", "일부공개"],
              ["private", "비공개"],
            ]) {
              const opt = document.createElement("option");
              opt.value = v;
              opt.textContent = lbl;
              visSel.appendChild(opt);
            }
            visSel.value = rowState.visibility || "public";
            visSel.onclick = (e) => e.stopPropagation();
            visSel.onchange = () => {
              rowState.visibility = visSel.value;
            };
            row.appendChild(visSel);
          } else if (plat.id === "facebook") {
            const fbIn = document.createElement("input");
            fbIn.type = "text";
            fbIn.className = "blog-target-extra-input";
            fbIn.placeholder = "페이지 URL (선택)";
            fbIn.value = rowState.target_url || "";
            fbIn.onclick = (e) => e.stopPropagation();
            fbIn.oninput = () => {
              rowState.target_url = fbIn.value;
            };
            row.appendChild(fbIn);
          }

          if (!pr.isDefault && pr.id) {
            const exAuth = ensureAuthForProfile(bizId, pr.id)[plat.id] || { status: "neutral", account: "" };
            const exOk = exAuth.status === "ok";
            const exActions = document.createElement("div");
            exActions.className = "blog-row-actions";
            exActions.onclick = (e) => e.preventDefault();

            const exBadge = document.createElement("span");
            const [ek, el] = formatAuthBadge(exAuth);
            setPillState(exBadge, ek, el);

            const exLoginBtn = document.createElement("button");
            exLoginBtn.type = "button";
            exLoginBtn.className = exOk ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
            exLoginBtn.textContent = exOk ? "재로그인" : "로그인 창";
            exLoginBtn.disabled = !chromeReady;
            exLoginBtn.onclick = (e) => {
              e.stopPropagation();
              void triggerPlatformLogin(plat.id, bizId, pr.id);
            };

            const exCheckBtn = document.createElement("button");
            exCheckBtn.type = "button";
            exCheckBtn.className = exOk ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
            exCheckBtn.textContent = exOk ? "↻" : "확인";
            exCheckBtn.disabled = !chromeReady;
            exCheckBtn.onclick = (e) => {
              e.stopPropagation();
              void checkOne(plat.id, pr.id);
            };

            exActions.append(exBadge, exLoginBtn, exCheckBtn);
            row.appendChild(exActions);
          }

          listEl.appendChild(row);
        }

        card.appendChild(listEl);
        containerEl.appendChild(card);
      }

      syncSummary();
    };

    return { render, getSelectedTargets, checkAllLogins };
  },
  addExtraBrowserProfile: (businessId, platformId, label, note = "") =>
    addExtraProfile(businessId || null, platformId || "all", label, note),
  openBrowserProfileManager(businessId = null) {
    setStageTab("business");
    if (businessId && state.businesses.some((b) => b.id === businessId)) {
      selectBusinessForEdit(businessId);
    }
    setTimeout(() => {
      els.bizBrowserProfilesPanel?.scrollIntoView({ behavior: "smooth", block: "start" });
    }, 100);
  },
  triggerPlatformLoginForBusiness: (platformId, businessId, profileId = null) =>
    triggerPlatformLogin(platformId, businessId || null, profileId || null),
  getCardNewsConfig: () => window.CardNewsStudio?.getConfig?.() || { modes: [], specs: [] },
  syncSchedulerRunningGlobal,
  openExternalSafe,
  getTrendSettings: () => state.trendSettings,
  applyTrendToBlog({ topic = "", instructions = "", businessId = null } = {}) {
    if (businessId) {
      setSelectedBusinessId(businessId, { applyDefaultPreset: false, autoCheckAuth: false });
    }
    resetForNewPost();
    if (els.topicInput) els.topicInput.value = String(topic || "");
    if (els.instructionsInput) els.instructionsInput.value = String(instructions || "");
    state.activeStep = 0;
    renderFunnel({ animate: false, focus: false });
    updateFunnelSummaries();
    els.topicInput?.focus();
    showToast("추천 주제와 데이터 분석 지시사항을 블로그 스튜디오에 채웠습니다.");
  },
  applyTrendToCardNews({ topic = "", modeId = null, businessId = null } = {}) {
    setStageTab("cardnews");
    void window.CardNewsStudio?.applyExternalTopic?.({ topic, modeId, businessId });
    showToast("추천 주제를 카드뉴스 스튜디오에 적용했습니다.");
  },
  openSchedulerWithTrendReport(reportId, targetAction = "blog_auto") {
    setStageTab("scheduler");
    void window.SchedulerStudio?.createWorkflowFromTrendReport?.(reportId, targetAction);
  },
  getImageSettings: () => state.imageSettings,
  async saveKieApiKeyQuick(rawKey) {
    const clean = String(rawKey || "").trim();
    if (!clean) throw new Error("INVALID_INPUT|Kie.ai API 키를 입력해 주세요.");
    const nextSettings = {
      ...state.imageSettings,
      kie_api_key: clean,
    };
    const saved = await invoke("save_image_settings", { settings: nextSettings });
    state.imageSettings = saved;
    syncImageProviderUi({ reloadModels: false });
    window.ShortsStudio?.onSharedStateChanged?.();
  window.MotionStudio?.onSharedStateChanged?.();
    window.SchedulerStudio?.onSharedStateChanged?.();
    void refreshProviderBalance("kie", { apiKeyOverride: clean, silent: true });
    showToast("Kie.ai API 키를 저장했습니다.");
    return saved;
  },
  getSavedPosts: () => state.posts,
  getBusinesses: () => state.businesses,
  getQualityDirectives: () => state.qualityDirectives,
  refreshQualityDirectives: loadQualityDirectives,
  openQualityDirectives(businessId = "", channel = "blog") {
    window.QualityStudio?.openDirectives?.(businessId, channel);
  },
  async openSavedPost(postId) {
    if (!postId) return;
    if (!state.posts.some((p) => p.id === postId)) {
      await loadSavedPosts();
    }
    selectSavedPost(postId);
  },
  openCardNewsDeck(deckId) {
    setStageTab("cardnews");
    void window.CardNewsStudio?.openDeck?.(deckId);
  },
  openTrendReport(reportId) {
    setStageTab("trend");
    void window.TrendStudio?.openReport?.(reportId);
  },
  openQualityAudit(auditId) {
    setStageTab("quality");
    void window.QualityStudio?.openAudit?.(auditId);
  },
};

function renderBlogQualityBar() {
  if (!els.blogQualityBar) return;
  const lines =
    typeof window.QualityPure?.buildDirectivePromptLines === "function"
      ? window.QualityPure.buildDirectivePromptLines(
          state.qualityDirectives,
          state.selectedBusinessId || null,
          "blog"
        )
      : [];
  els.blogQualityBar.classList.toggle("hidden", lines.length === 0);
  if (els.blogQualityBarText && lines.length > 0) {
    els.blogQualityBarText.textContent = `품질 개선 지침 ${lines.length}건 자동 적용 (${lines[0].slice(0, 34)}${lines[0].length > 34 ? "…" : ""})`;
  }
}

async function loadQualityDirectives() {
  try {
    const store = await invoke("load_quality_store");
    const audits = Array.isArray(store?.audits) ? store.audits : [];
    state.qualityDirectives = Array.isArray(store?.directives) ? store.directives : [];
    const navCountEl = document.getElementById("quality-nav-count");
    if (navCountEl) {
      const pending = audits.filter(
        (a) => a.conversion_feedback?.status === "pending" || a.diagnosis?.verdict_code === "ask_conversion"
      ).length;
      const activeCount = state.qualityDirectives.filter((d) => d.active).length;
      const val = pending > 0 ? pending : activeCount;
      navCountEl.textContent = String(val);
      navCountEl.classList.toggle("hidden", val === 0);
    }
    renderBlogQualityBar();
    window.CardNewsStudio?.onSharedStateChanged?.();
    window.AgentStudio?.onSharedStateChanged?.();
  } catch (_) {}
}

listen("quality-store-updated", () => {
  void loadQualityDirectives();
});

listen("presets-updated", () => {
  void loadInstructionPresets();
});

async function loadAgentNavBadge() {
  try {
    const snap = await invoke("load_agent_store");
    const agents = Array.isArray(snap?.store?.agents) ? snap.store.agents : [];
    const openCount = agents.reduce(
      (sum, ag) =>
        sum + (Array.isArray(ag.inbox) ? ag.inbox.filter((i) => i.status === "open").length : 0),
      0
    );
    if (els.agentNavCount) {
      els.agentNavCount.textContent = String(openCount);
      els.agentNavCount.classList.toggle("hidden", openCount === 0);
    }
    if (els.agentRunningDot) {
      els.agentRunningDot.classList.toggle("hidden", !snap?.running_agent_id);
    }
  } catch (_) {}
}

listen("agent-store-updated", () => {
  void loadAgentNavBadge();
});

listen("agent-progress", (event) => {
  const p = event.payload || {};
  if (els.agentRunningDot) {
    els.agentRunningDot.classList.toggle("hidden", !p.running);
  }
});

listen("businesses-updated", () => {
  void loadBusinesses();
});

// ---------- In-App Auto Updater ----------

function formatUpdateVersion(ver) {
  const clean = String(ver || "").trim();
  if (!clean) return "";
  return clean.startsWith("v") ? clean : `v${clean}`;
}

function showUpdateToast() {
  if (!els.updateToast || !state.availableUpdate) return;
  const info = state.availableUpdate;
  const currentVer = formatUpdateVersion(info.current_version);
  const nextVer = formatUpdateVersion(info.version);
  els.updateToastTitle.textContent = `새 버전 ${nextVer} 사용 가능`;
  els.updateToastVersions.textContent = currentVer
    ? `현재 ${currentVer} → 최신 ${nextVer}`
    : `최신 ${nextVer}`;
  const notes = String(info.body || "").trim();
  if (notes) {
    els.updateToastNotes.textContent = notes;
    els.updateToastNotes.classList.remove("hidden");
  } else {
    els.updateToastNotes.textContent = "";
    els.updateToastNotes.classList.add("hidden");
  }
  els.updateToastError.classList.add("hidden");
  els.updateToast.classList.remove("hidden");
}

function hideUpdateToast() {
  if (state.updatingApp || !els.updateToast) return;
  els.updateToast.classList.add("hidden");
}

async function checkForAppUpdate({ silent = true } = {}) {
  try {
    const info = await invoke("check_for_update");
    if (info?.available && info?.version) {
      state.availableUpdate = info;
      if (els.updatePillBtn) {
        els.updatePillBtn.textContent = `${formatUpdateVersion(info.version)} 업데이트`;
        els.updatePillBtn.classList.remove("hidden");
      }
      showUpdateToast();
      appendLog(`새 버전 ${formatUpdateVersion(info.version)} 업데이트가 확인되었습니다.`);
    } else if (!silent) {
      appendLog("현재 최신 버전을 사용 중입니다.");
    }
  } catch (err) {
    const parsed = parseAppError(err);
    appendLog(`업데이트 확인 건너뜀: ${parsed.friendly}`);
    if (!silent) {
      presentParsedError(err, "업데이트 확인 실패");
    }
  }
}

async function installAppUpdate() {
  if (state.updatingApp) return;
  state.updatingApp = true;
  els.updateToastInstallBtn.disabled = true;
  els.updateToastLaterBtn.disabled = true;
  els.updateToastCloseBtn.disabled = true;
  els.updateToastError.classList.add("hidden");
  els.updateToastProgress.classList.remove("hidden");
  els.updateToastProgressFill.style.transform = "scaleX(0)";
  els.updateToastStatus.textContent = "업데이트 다운로드 준비 중...";

  try {
    await invoke("install_update");
  } catch (err) {
    state.updatingApp = false;
    els.updateToastInstallBtn.disabled = false;
    els.updateToastLaterBtn.disabled = false;
    els.updateToastCloseBtn.disabled = false;
    const parsed = parseAppError(err);
    els.updateToastError.textContent = parsed.friendly || "업데이트 설치에 실패했습니다.";
    els.updateToastError.classList.remove("hidden");
    appendLog(`업데이트 설치 실패: ${parsed.friendly}`);
  }
}

els.updatePillBtn?.addEventListener("click", showUpdateToast);
els.updateToastInstallBtn?.addEventListener("click", installAppUpdate);
els.updateToastLaterBtn?.addEventListener("click", hideUpdateToast);
els.updateToastCloseBtn?.addEventListener("click", hideUpdateToast);

listen("update-progress", (event) => {
  const payload = event.payload || {};
  if (payload.finished) {
    els.updateToastProgressFill.style.transform = "scaleX(1)";
    els.updateToastStatus.textContent = "설치 완료! 앱을 재시작하는 중...";
    return;
  }
  const pct = typeof payload.percent === "number" ? Math.max(0, Math.min(100, payload.percent)) : null;
  if (pct !== null) {
    els.updateToastProgressFill.style.transform = `scaleX(${pct / 100})`;
    els.updateToastStatus.textContent = `다운로드 중... ${pct}%`;
  } else if (typeof payload.downloaded === "number") {
    const mb = (payload.downloaded / (1024 * 1024)).toFixed(1);
    els.updateToastStatus.textContent = `다운로드 중... ${mb} MB`;
  }
});

// ---------- Initial Boot ----------

let savedTextModel = localStorage.getItem(STORAGE_KEYS.textModel);
if (!localStorage.getItem("bp_migrated_helium_default")) {
  if (savedTextModel === "gemini-4-hydrogen-low") {
    savedTextModel = "gemini-helium-low";
    localStorage.setItem(STORAGE_KEYS.textModel, savedTextModel);
  }
  localStorage.setItem("bp_migrated_helium_default", "1");
}
if (savedTextModel !== null && els.modelInput) {
  els.modelInput.value = savedTextModel;
}
applyTheme(state.theme);
applySidebarState();
setStageTab("blog");
setEditorExpanded(false, { animate: false });
syncBlogImageModeUi();
renderPlatformList();
syncSelectionUi();
renderFunnel({ animate: false, focus: false });
syncTopbarChips();
loadInstructionPresets();
loadSavedPosts();
loadImageSettings();
loadTrendSettings();
loadBusinesses();
loadQualityDirectives();
loadAgentNavBadge();
runEnvironmentCheck({ autoEnter: true });
setTimeout(() => void checkForAppUpdate({ silent: true }), 1500);
