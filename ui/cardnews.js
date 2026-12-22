(function () {
  "use strict";

  const bridge = window.BlogPosterBridge;
  if (!bridge) return;

  const {
    invoke,
    listen,
    state: sharedState,
    isProviderConfigured,
    getSelectedImageModel,
    resolveEffectiveImageProvider,
    openSettingsModal,
    reportTrayProgress,
    notifyCompletionIfUnfocused,
    presentParsedError,
    showAlert,
    clearAlert,
    showToast,
    getTextModel,
    syncTopbarForActiveTab,
    appendLog,
    getMotion,
    loadModelsForProvider,
    createSidebarTaskItem,
    createSidebarTagList,
    createSidebarProgressBar,
    applySidebarProgressBar,
    renderSidebarEmptyState,
    formatShortTimestamp,
  } = bridge;

  const ROLE_LABELS = {
    cover: "표지 (후킹)",
    setup: "도입 (기)",
    body: "전개 (승/전)",
    climax: "핵심/반전",
    cta: "마무리 (결/CTA)",
  };

  const ROLE_LABELS_BY_MODE = {
    info_card: {
      cover: "표지 (핵심 키워드)",
      setup: "배경 · 문제 제기",
      body: "핵심 인사이트",
      climax: "심화 · 데이터/비교",
      cta: "핵심 요약 · CTA",
    },
    magazine_photo: {
      cover: "커버 무드",
      setup: "시그니처 디테일",
      body: "공간 · 경험 컷",
      climax: "핵심 포인트",
      cta: "방문 · 이용 팁",
    },
    checklist_tips: {
      cover: "체크리스트 표지",
      setup: "점검 포인트",
      body: "O/X · 비교 팁",
      climax: "핵심 기준",
      cta: "최종 체크 · CTA",
    },
  };

  const TOPIC_PLACEHOLDERS_BY_MODE = {
    info_card: "예: 2026 직장인 연말정산 놓치기 쉬운 공제 4가지 핵심 정리",
    swipe_comic: "예: 월요일 아침 커피 없이 버티려다 결국 카페로 달려가는 직장인 6컷 공감툰",
    magazine_photo: "예: 성수동 로스터리 카페 신메뉴 핸드드립과 우드톤 공간 감성 소개",
    checklist_tips: "예: 자취방 계약 전 반드시 확인해야 할 등기부등본 체크리스트 O/X 5가지",
  };

  function isComicModeDeck(deck) {
    if (!deck) return false;
    if (deck.layout_mode === "webtoon_2cut") return true;
    if (deck.mode_id === "swipe_comic") return true;
    if (["info_card", "magazine_photo", "checklist_tips"].includes(deck.mode_id)) return false;
    return deck.ref_strategy === "hybrid_chain" || deck.overlay_theme === "comic_strip";
  }

  function getRoleLabel(role, modeId) {
    const modeMap = ROLE_LABELS_BY_MODE[modeId];
    if (modeMap && modeMap[role]) return modeMap[role];
    return ROLE_LABELS[role] || role || "장면";
  }

  function applyModeToDeck(deck, mode, { applyDefaults = false } = {}) {
    if (!deck || !mode) return;
    deck.mode_id = mode.id;
    deck.text_mode = "ai_render";
    deck.ref_strategy = mode.ref_strategy || "anchor_lock";
    deck.overlay_theme = mode.overlay_theme || "editorial";
    const isComicTarget =
      mode.id === "swipe_comic" ||
      deck.ref_strategy === "hybrid_chain" ||
      deck.overlay_theme === "comic_strip";
    if (!isComicTarget) {
      deck.layout_mode = "single";
    }
    if (applyDefaults) {
      if (mode.default_spec_id && cnState.config.specs.some((s) => s.id === mode.default_spec_id)) {
        deck.spec_id = mode.default_spec_id;
      }
      if (els.slideCountSelect && mode.default_slides) {
        els.slideCountSelect.value = String(Math.min(10, Math.max(3, mode.default_slides)));
      }
    }
  }

  const BUBBLE_KIND_OPTIONS = [
    ["speech", "말풍선"],
    ["thought", "속마음"],
    ["narration", "나레이션"],
    ["sfx", "효과음"],
  ];

  const BUBBLE_POS_OPTIONS = [
    ["", "위치 자동"],
    ["top-left", "좌상"],
    ["top-right", "우상"],
    ["mid-left", "좌중"],
    ["mid-right", "우중"],
    ["bottom-left", "좌하"],
    ["bottom-right", "우하"],
  ];

  function ensureSlideBubbles(slide) {
    if (!slide) return [];
    if (!Array.isArray(slide.speech_bubbles)) {
      slide.speech_bubbles = [];
    }
    if (slide.speech_bubbles.length === 0 && slide.speech_bubble && slide.speech_bubble.trim()) {
      slide.speech_bubbles.push({
        speaker: "",
        kind: "speech",
        text: slide.speech_bubble.trim(),
        position: "",
      });
    }
    return slide.speech_bubbles;
  }

  function syncLegacySpeechBubble(slide) {
    if (!slide) return;
    const list = Array.isArray(slide.speech_bubbles) ? slide.speech_bubbles : [];
    slide.speech_bubble = list
      .map((b) => String(b?.text || "").trim())
      .filter(Boolean)
      .join(" / ");
  }

  function formatBubblesAsMultiline(slide) {
    const bubbles = ensureSlideBubbles(slide);
    if (!bubbles.length) return slide?.body_text || "";
    const kindPrefix = { thought: "[속마음] ", narration: "[나레이션] ", sfx: "[효과음] " };
    return bubbles
      .map((b) => {
        const pre = kindPrefix[b.kind] || "";
        const spk = b.speaker ? `${b.speaker}: ` : "";
        return `${pre}${spk}${b.text || ""}`;
      })
      .join("\n");
  }

  function parseMultilineToBubbles(raw, prevBubbles = []) {
    const lines = String(raw || "").split(/\r?\n/).slice(0, 6);
    const tagMap = { 속마음: "thought", 나레이션: "narration", 효과음: "sfx", 말풍선: "speech" };
    return lines
      .map((line, i) => {
        let rest = line.trim();
        if (!rest) return null;
        let kind = "speech";
        const tagMatch = rest.match(/^\[(속마음|나레이션|효과음|말풍선)\]\s*(.*)$/);
        if (tagMatch) {
          kind = tagMap[tagMatch[1]] || "speech";
          rest = tagMatch[2].trim();
        }
        let speaker = "";
        const colonIdx = rest.indexOf(":");
        if (colonIdx > 0 && colonIdx <= 12) {
          speaker = rest.slice(0, colonIdx).trim();
          rest = rest.slice(colonIdx + 1).trim();
        }
        if (!rest && !speaker) return null;
        return {
          speaker,
          kind,
          text: rest || speaker,
          position: prevBubbles[i]?.position || "",
        };
      })
      .filter(Boolean);
  }

  const els = {
    // Sidebar
    decksCount: document.getElementById("cn-decks-count"),
    newDeckBtn: document.getElementById("cn-new-deck-btn"),
    deckSearchInput: document.getElementById("cn-deck-search-input"),
    decksList: document.getElementById("cn-decks-list"),

    // Warning & Step Navigation
    noApiWarning: document.getElementById("cn-no-api-warning"),
    openSettingsBtn: document.getElementById("cn-open-settings-btn"),
    warningDismissBtn: document.getElementById("cn-warning-dismiss-btn"),
    stepTabSetup: document.getElementById("cn-step-tab-setup"),
    stepTabStoryboard: document.getElementById("cn-step-tab-storyboard"),
    stepTabPreview: document.getElementById("cn-step-tab-preview"),
    stepStoryboardBadge: document.getElementById("cn-step-storyboard-badge"),
    stepPreviewBadge: document.getElementById("cn-step-preview-badge"),
    statusStrip: document.getElementById("cn-action-status-strip"),
    stepSetup: document.getElementById("cn-step-setup"),

    // Setup & Mode
    modePills: document.getElementById("cn-mode-pills"),
    customManageBtn: document.getElementById("cn-custom-manage-btn"),
    sequelBanner: document.getElementById("cn-sequel-banner"),
    sequelBannerTitle: document.getElementById("cn-sequel-banner-title"),
    sequelBannerDesc: document.getElementById("cn-sequel-banner-desc"),
    syncAnchorsBtn: document.getElementById("cn-sync-anchors-btn"),
    clearSequelBtn: document.getElementById("cn-clear-sequel-btn"),
    topicInput: document.getElementById("cn-topic-input"),
    enrichStoryCheckbox: document.getElementById("cn-enrich-story-checkbox"),
    refCount: document.getElementById("cn-ref-count"),
    pickRefsBtn: document.getElementById("cn-pick-refs-btn"),
    clearRefsBtn: document.getElementById("cn-clear-refs-btn"),
    refsList: document.getElementById("cn-refs-list"),
    businessSelect: document.getElementById("cn-business-select"),
    advancedSummary: document.getElementById("cn-advanced-summary"),
    specSelect: document.getElementById("cn-spec-select"),
    slideCountSelect: document.getElementById("cn-slide-count-select"),
    layoutModeSelect: document.getElementById("cn-layout-mode-select"),
    refStrategySelect: document.getElementById("cn-ref-strategy-select"),
    providerSelect: document.getElementById("cn-provider-select"),
    modelSelect: document.getElementById("cn-model-select"),
    priceBadge: document.getElementById("cn-price-badge"),
    qualityBar: document.getElementById("cn-quality-bar"),
    qualityApplyChk: document.getElementById("cn-quality-apply-chk"),
    qualityBarText: document.getElementById("cn-quality-bar-text"),
    qualityManageBtn: document.getElementById("cn-quality-manage-btn"),
    planBtn: document.getElementById("cn-plan-btn"),
    cancelBtn: document.getElementById("cn-cancel-btn"),
    statusText: document.getElementById("cn-status-text"),
    progressWrap: document.getElementById("cn-progress-wrap"),
    progressFill: document.getElementById("cn-progress-fill"),
    progressStage: document.getElementById("cn-progress-stage"),

    // Storyboard
    storyboardSection: document.getElementById("cn-storyboard-section"),
    goPreviewBtn: document.getElementById("cn-go-preview-btn"),
    generateImagesBtn: document.getElementById("cn-generate-images-btn"),
    seriesBar: document.getElementById("cn-series-bar"),
    seriesBarTitle: document.getElementById("cn-series-bar-title"),
    seriesPills: document.getElementById("cn-series-pills"),
    seriesNextBtn: document.getElementById("cn-series-next-btn"),
    storyFitBanner: document.getElementById("cn-story-fit-banner"),
    fitTitle: document.getElementById("cn-fit-title"),
    fitMeta: document.getElementById("cn-fit-meta"),
    fitBody: document.getElementById("cn-fit-body"),
    fit2cutBtn: document.getElementById("cn-fit-2cut-btn"),
    fitPartsSelect: document.getElementById("cn-fit-parts-select"),
    fitSplitPartsBtn: document.getElementById("cn-fit-split-parts-btn"),
    fitIgnoreBtn: document.getElementById("cn-fit-ignore-btn"),
    bibleArt: document.getElementById("cn-bible-art"),
    biblePalette: document.getElementById("cn-bible-palette"),
    bibleChar: document.getElementById("cn-bible-char"),
    bibleLight: document.getElementById("cn-bible-light"),
    storyboardList: document.getElementById("cn-storyboard-list"),

    // Preview, QC & Export
    previewSection: document.getElementById("cn-preview-section"),
    viewCarouselBtn: document.getElementById("cn-view-carousel-btn"),
    viewGridBtn: document.getElementById("cn-view-grid-btn"),
    autosaveBadge: document.getElementById("cn-autosave-badge"),
    confirmToggleBtn: document.getElementById("cn-confirm-toggle-btn"),
    exportBtn: document.getElementById("cn-export-btn"),
    snsPublishBox: document.getElementById("cn-sns-publish-box"),
    snsManageProfilesBtn: document.getElementById("cn-sns-manage-profiles-btn"),
    snsPublishBtn: document.getElementById("cn-sns-publish-btn"),
    snsUploadHistory: document.getElementById("cn-sns-upload-history"),
    snsTargetsList: document.getElementById("cn-sns-targets-list"),
    snsProgressRow: document.getElementById("cn-sns-progress-row"),
    snsStatusText: document.getElementById("cn-sns-status-text"),
    snsResultsList: document.getElementById("cn-sns-results-list"),
    qcOverall: document.getElementById("cn-qc-overall"),
    qcStyle: document.getElementById("cn-qc-style"),
    qcContinuity: document.getElementById("cn-qc-continuity"),
    qcProgression: document.getElementById("cn-qc-progression"),
    qcReadability: document.getElementById("cn-qc-readability"),
    qcSummary: document.getElementById("cn-qc-summary"),
    qcSlidePills: document.getElementById("cn-qc-slide-pills"),
    runQcBtn: document.getElementById("cn-run-qc-btn"),
    fixFlaggedBtn: document.getElementById("cn-fix-flagged-btn"),
    carouselStage: document.getElementById("cn-carousel-stage"),
    prevSlideBtn: document.getElementById("cn-prev-slide-btn"),
    nextSlideBtn: document.getElementById("cn-next-slide-btn"),
    activeCanvas: document.getElementById("cn-active-canvas"),
    carouselDots: document.getElementById("cn-carousel-dots"),
    activeSlideMeta: document.getElementById("cn-active-slide-meta"),
    activeHeadline: document.getElementById("cn-active-headline"),
    activeBody: document.getElementById("cn-active-body"),
    editTargetLabel: document.getElementById("cn-edit-target-label"),
    editFromCurrent: document.getElementById("cn-edit-from-current"),
    editSlidePrompt: document.getElementById("cn-edit-slide-prompt"),
    applyEditBtn: document.getElementById("cn-apply-edit-btn"),
    gridStage: document.getElementById("cn-grid-stage"),
    captionInput: document.getElementById("cn-caption-input"),
    hashtagsInput: document.getElementById("cn-hashtags-input"),
    copyCaptionBtn: document.getElementById("cn-copy-caption-btn"),

    // Custom Mode & Spec Modal
    customModal: document.getElementById("cn-custom-modal"),
    customCloseBtn: document.getElementById("cn-custom-close-btn"),
    customDoneBtn: document.getElementById("cn-custom-done-btn"),
    tabCustomModes: document.getElementById("cn-tab-custom-modes"),
    tabCustomSpecs: document.getElementById("cn-tab-custom-specs"),
    paneCustomModes: document.getElementById("cn-pane-custom-modes"),
    paneCustomSpecs: document.getElementById("cn-pane-custom-specs"),
    customModesList: document.getElementById("cn-custom-modes-list"),
    restoreBuiltinModesBtn: document.getElementById("cn-restore-builtin-modes-btn"),
    cmAiPrompt: document.getElementById("cn-cm-ai-prompt"),
    cmAiFillBtn: document.getElementById("cn-cm-ai-fill-btn"),
    cmAiStatus: document.getElementById("cn-cm-ai-status"),
    cmName: document.getElementById("cn-cm-name"),
    cmDesc: document.getElementById("cn-cm-desc"),
    cmStylePrompt: document.getElementById("cn-cm-style-prompt"),
    cmStylePresets: document.getElementById("cn-cm-style-presets"),
    cmRules: document.getElementById("cn-cm-rules"),
    cmStrategy: document.getElementById("cn-cm-strategy"),
    cmSlides: document.getElementById("cn-cm-slides"),
    cmSpec: document.getElementById("cn-cm-spec"),
    cmAddBtn: document.getElementById("cn-cm-add-btn"),
    cmCancelEditBtn: document.getElementById("cn-cm-cancel-edit-btn"),
    customSpecsList: document.getElementById("cn-custom-specs-list"),
    csName: document.getElementById("cn-cs-name"),
    csRatio: document.getElementById("cn-cs-ratio"),
    csWidth: document.getElementById("cn-cs-width"),
    csHeight: document.getElementById("cn-cs-height"),
    csAddBtn: document.getElementById("cn-cs-add-btn"),
    csCancelEditBtn: document.getElementById("cn-cs-cancel-edit-btn"),
  };

  const COLLAPSED_SERIES_STORAGE_KEY = "blogposter_cn_collapsed_series";

  function loadCollapsedSeries() {
    try {
      const raw = localStorage.getItem(COLLAPSED_SERIES_STORAGE_KEY);
      const arr = raw ? JSON.parse(raw) : [];
      return new Set(Array.isArray(arr) ? arr.filter((s) => typeof s === "string" && s) : []);
    } catch (_) {
      return new Set();
    }
  }

  function persistCollapsedSeries() {
    try {
      localStorage.setItem(
        COLLAPSED_SERIES_STORAGE_KEY,
        JSON.stringify(Array.from(cnState.collapsedSeries))
      );
    } catch (_) {}
  }

  const cnState = {
    initialized: false,
    warningDismissed: false,
    busy: false,
    busyDeckId: null,
    busyModeDraft: false,
    cancelRequested: false,
    activeStep: "setup", // "setup" | "storyboard" | "preview"
    viewMode: "carousel", // "carousel" | "grid"
    activeSlideIndex: 0,
    config: { modes: [], specs: [], hidden_builtin_modes: [], has_builtin_overrides: false },
    decks: [],
    provider: "antigravity",
    model: "",
    deck: null,
    deckProgress: new Map(), // deckId -> { pct, completed, total, stageText, shortText, kind }
    collapsedSeries: loadCollapsedSeries(),
    confirmDeleteDeckId: null,
    confirmDeleteDeckTimer: null,
    autosaveTimer: null,
    refThumbCache: new Map(), // path -> dataUrl
    imageCache: new Map(), // path -> HTMLImageElement
    imagePromises: new Map(),
    customModalTab: "modes",
    editingModeId: null,
    editingSpecId: null,
  };

  function createEmptyDeck() {
    const firstMode = cnState.config.modes[0] || {
      id: "info_card",
      default_spec_id: "ig_4_5",
      default_text_mode: "ai_render",
      ref_strategy: "anchor_lock",
      overlay_theme: "editorial",
      default_slides: 6,
    };
    const now = Date.now();
    return {
      id: `cn_${now}`,
      title: "",
      topic: "",
      mode_id: firstMode.id,
      spec_id: firstMode.default_spec_id || "ig_4_5",
      text_mode: "ai_render",
      ref_strategy: firstMode.ref_strategy || "anchor_lock",
      overlay_theme: firstMode.overlay_theme || "editorial",
      layout_mode: "single",
      enrich_story: true,
      business_id: sharedState.selectedBusinessId || null,
      ref_images: [],
      style_bible: {
        art_style: "",
        color_palette: "",
        lighting_mood: "",
        character_sheet: "",
        composition_rule: "",
        negative_rules: "",
      },
      slides: [],
      caption: "",
      hashtags: [],
      consistency: null,
      story_fit: null,
      series_id: null,
      series_title: null,
      part_number: null,
      total_parts: null,
      parent_deck_id: null,
      sequel_recap: "",
      created_at: now,
      updated_at: now,
    };
  }

  function showCnAlert(title, message) {
    if (typeof showAlert === "function") {
      showAlert({ level: "err", title, message });
    }
  }

  function clearCnAlert() {
    if (typeof clearAlert === "function") {
      clearAlert();
    }
  }

  function showCardNewsError(err, fallbackTitle) {
    const parsed = presentParsedError(err, fallbackTitle);
    const friendly = String(parsed?.friendly || err || fallbackTitle).trim();
    const rawDetail = String(parsed?.detail || "").trim();
    const detail = rawDetail.length > 280 ? `${rawDetail.slice(0, 280)}…` : rawDetail;
    if (typeof showAlert === "function") {
      showAlert({ level: "err", title: fallbackTitle, message: friendly, detail });
    }
    return parsed;
  }

  function syncStatusStripVisibility() {
    if (!els.statusStrip) return;
    const hasCancel = els.cancelBtn && !els.cancelBtn.classList.contains("hidden");
    const hasStatus = Boolean((els.statusText?.textContent || "").trim());
    const hasProgress = els.progressWrap && !els.progressWrap.classList.contains("hidden");
    els.statusStrip.classList.toggle("is-empty", !hasCancel && !hasStatus && !hasProgress);
  }

  function setStatus(text, isError = false) {
    if (!els.statusText) return;
    els.statusText.textContent = text;
    els.statusText.classList.toggle("is-error", isError);
    syncStatusStripVisibility();
  }

  function setProgress(pct, stageText, visible = true) {
    if (!els.progressWrap) return;
    els.progressWrap.classList.toggle("hidden", !visible);
    const clamped = Math.max(0, Math.min(100, Number(pct) || 0));
    if (els.progressFill) {
      els.progressFill.style.transform = `scaleX(${(clamped / 100).toFixed(4)})`;
    }
    if (els.progressStage && stageText !== undefined) {
      els.progressStage.textContent = stageText;
    }
    if (cnState.busy && visible && clamped < 100) {
      reportTrayProgress?.("cardnews", clamped, stageText);
    }
    syncStatusStripVisibility();
  }

  function getTopbarImageLabel() {
    const provLabel =
      cnState.provider === "deapi"
        ? "deAPI"
        : cnState.provider === "kie"
          ? "Kie.ai"
          : "Antigravity CLI";
    if (cnState.provider !== "antigravity" && cnState.model) {
      return `${provLabel} · ${cnState.model}`;
    }
    return provLabel;
  }

  function updateAdvancedSummary() {
    if (!els.advancedSummary) return;
    const spec = getActiveSpec();
    const ratio = spec?.aspect_ratio || "4:5";
    const layout = (els.layoutModeSelect?.value || cnState.deck?.layout_mode) === "webtoon_2cut" ? "2컷 분할" : "1컷";
    const strategyMap = {
      anchor_lock: "앵커 고정",
      hybrid_chain: "만화 앵커",
      business_anchor: "업체 사진 결합",
      prev_chain: "순차 연쇄",
    };
    const stratKey = els.refStrategySelect?.value || cnState.deck?.ref_strategy || "anchor_lock";
    const stratLabel = strategyMap[stratKey] || stratKey;
    els.advancedSummary.textContent = `세부 연출 설정 — ${ratio} · ${layout} · ${stratLabel}`;
  }

  function syncStepNav() {
    const slides = cnState.deck?.slides || [];
    const hasSlides = slides.length > 0;
    const imgCount = slides.filter((s) => Boolean(s.image_path)).length;

    if (!hasSlides && cnState.activeStep !== "setup") {
      cnState.activeStep = "setup";
    }

    if (els.stepTabStoryboard) {
      els.stepTabStoryboard.disabled = !hasSlides;
      els.stepTabStoryboard.classList.toggle("active", cnState.activeStep === "storyboard");
      els.stepTabStoryboard.setAttribute("aria-selected", String(cnState.activeStep === "storyboard"));
    }
    if (els.stepTabPreview) {
      els.stepTabPreview.disabled = !hasSlides;
      els.stepTabPreview.classList.toggle("active", cnState.activeStep === "preview");
      els.stepTabPreview.setAttribute("aria-selected", String(cnState.activeStep === "preview"));
    }
    if (els.stepTabSetup) {
      els.stepTabSetup.classList.toggle("active", cnState.activeStep === "setup");
      els.stepTabSetup.setAttribute("aria-selected", String(cnState.activeStep === "setup"));
    }

    if (els.stepStoryboardBadge) {
      els.stepStoryboardBadge.textContent = `${slides.length}장`;
      els.stepStoryboardBadge.classList.toggle("hidden", !hasSlides);
    }
    if (els.stepPreviewBadge) {
      const qc = cnState.deck?.consistency;
      els.stepPreviewBadge.textContent = qc ? `${qc.overall_score}점` : `${imgCount}/${slides.length}`;
      els.stepPreviewBadge.classList.toggle("hidden", !hasSlides);
    }

    els.stepSetup?.classList.toggle("hidden", cnState.activeStep !== "setup");
    els.storyboardSection?.classList.toggle("hidden", !hasSlides || cnState.activeStep !== "storyboard");
    els.previewSection?.classList.toggle("hidden", !hasSlides || cnState.activeStep !== "preview");
    els.goPreviewBtn?.classList.toggle("hidden", !hasSlides || imgCount === 0);
  }

  function setCardNewsStep(step) {
    const hasSlides = (cnState.deck?.slides?.length || 0) > 0;
    const normalized =
      step === "preview" && hasSlides
        ? "preview"
        : step === "storyboard" && hasSlides
          ? "storyboard"
          : "setup";
    cnState.activeStep = normalized;
    syncStepNav();
    if (normalized === "preview") {
      void renderPreview();
    }
  }

  function updateSidebarDeckProgressDom(deckId) {
    if (!els.decksList || !deckId) return false;
    const info = cnState.deckProgress.get(deckId);
    if (!info) return false;
    const deck = (cnState.decks || []).find((d) => d.id === deckId);
    let updated = false;
    for (const el of els.decksList.querySelectorAll(".sidebar-task-item")) {
      if (el.dataset.deckId === deckId) {
        const bar = el.querySelector(".sidebar-task-progress");
        if (bar && applySidebarProgressBar(bar, info)) {
          updated = true;
        }
      }
    }
    if (deck?.series_id) {
      for (const hdr of els.decksList.querySelectorAll(".cn-series-group-header")) {
        if (hdr.dataset.seriesId === deck.series_id) {
          const bar = hdr.querySelector(".sidebar-task-progress");
          if (bar) {
            applySidebarProgressBar(bar, info);
            updated = true;
          }
        }
      }
    }
    return updated;
  }

  function setDeckProgress(deckId, info) {
    if (!deckId) return;
    const prev = cnState.deckProgress.get(deckId);
    const next = {
      pct: Math.max(0, Math.min(100, Number(info?.pct) || 0)),
      completed: info?.completed ?? prev?.completed ?? 0,
      total: info?.total ?? prev?.total ?? 0,
      stageText: info?.stageText ?? prev?.stageText ?? "작업 진행 중...",
      shortText: info?.shortText ?? prev?.shortText ?? info?.stageText ?? "진행 중...",
      kind: info?.kind ?? prev?.kind ?? "generate",
    };
    const hadPrev = Boolean(prev);
    cnState.deckProgress.set(deckId, next);

    if (cnState.deck?.id === deckId) {
      setProgress(next.pct, next.stageText, true);
      setStatus(next.shortText || next.stageText);
    }
    if (cnState.busy && (!cnState.busyDeckId || cnState.busyDeckId === deckId)) {
      reportTrayProgress?.("cardnews", next.pct, next.shortText || next.stageText);
    }

    if (!hadPrev || !updateSidebarDeckProgressDom(deckId)) {
      renderDecksSidebar();
    }
  }

  function clearDeckProgress(deckId) {
    if (!deckId) return;
    if (cnState.deckProgress.delete(deckId)) {
      renderDecksSidebar();
    }
  }

  function isViewingBusyDeck() {
    return Boolean(cnState.busy && cnState.busyDeckId && cnState.deck?.id === cnState.busyDeckId);
  }

  function syncProgressUiForCurrentDeck() {
    const deck = cnState.deck;
    if (!deck) return;
    const prog = cnState.deckProgress.get(deck.id);
    if (prog) {
      setProgress(prog.pct, prog.stageText, true);
      setStatus(prog.shortText || prog.stageText);
    } else {
      setProgress(0, "", false);
      if (cnState.busy && cnState.busyDeckId && cnState.busyDeckId !== deck.id) {
        const busyDeck = (cnState.decks || []).find((d) => d.id === cnState.busyDeckId);
        const label = busyDeck?.title || busyDeck?.topic || "다른 작업";
        setStatus(`"${label.slice(0, 18)}" 작업 진행 중 — 새 초안을 먼저 작성해 둘 수 있어요`);
      } else {
        setStatus("");
      }
    }
  }

  function upsertDeckInMemory(deckObj) {
    if (!deckObj?.id) return;
    const snapshot = JSON.parse(JSON.stringify(deckObj));
    const idx = cnState.decks.findIndex((d) => d.id === snapshot.id);
    if (idx >= 0) {
      cnState.decks[idx] = snapshot;
    } else {
      cnState.decks.unshift(snapshot);
    }
  }

  function selectDeck(deckId) {
    const found = (cnState.decks || []).find((d) => d.id === deckId);
    if (!found) return;
    cnState.deck = JSON.parse(JSON.stringify(found));
    cnState.activeSlideIndex = 0;
    clearCnAlert();
    const hasSlides = (cnState.deck.slides || []).length > 0;
    const hasImages = (cnState.deck.slides || []).some((s) => Boolean(s.image_path));
    cnState.activeStep = hasImages ? "preview" : hasSlides ? "storyboard" : "setup";
    syncControlsFromDeck();
    renderModePills();
    renderStoryboard();
    void renderPreview();
    syncProgressUiForCurrentDeck();
    setBusy(cnState.busy);
    renderDecksSidebar();
    syncStepNav();
  }

  function setBusy(busy) {
    cnState.busy = busy;
    if (!busy) {
      reportTrayProgress?.("cardnews", null);
    }
    const disableExec = Boolean(busy);
    const disableDraft = isViewingBusyDeck();
    if (els.planBtn) els.planBtn.disabled = disableExec;
    if (els.enrichStoryCheckbox) els.enrichStoryCheckbox.disabled = disableDraft;
    if (els.generateImagesBtn) els.generateImagesBtn.disabled = disableExec;
    if (els.runQcBtn) els.runQcBtn.disabled = disableExec;
    if (els.fixFlaggedBtn) els.fixFlaggedBtn.disabled = disableExec;
    if (els.applyEditBtn) els.applyEditBtn.disabled = disableExec;
    if (els.pickRefsBtn) els.pickRefsBtn.disabled = disableDraft;
    if (els.exportBtn) els.exportBtn.disabled = disableExec;
    if (els.layoutModeSelect) els.layoutModeSelect.disabled = disableDraft;
    if (els.fit2cutBtn) els.fit2cutBtn.disabled = disableExec;
    if (els.fitPartsSelect) els.fitPartsSelect.disabled = disableExec;
    if (els.fitSplitPartsBtn) els.fitSplitPartsBtn.disabled = disableExec;
    if (els.fitIgnoreBtn) els.fitIgnoreBtn.disabled = disableExec;
    if (els.syncAnchorsBtn) els.syncAnchorsBtn.disabled = disableExec;
    if (els.clearSequelBtn) els.clearSequelBtn.disabled = disableExec;
    if (els.seriesNextBtn) els.seriesNextBtn.disabled = disableExec;
    if (els.cancelBtn) els.cancelBtn.classList.toggle("hidden", !disableExec);
    syncStatusStripVisibility();
  }

  function getActiveSpec() {
    return (
      cnState.config.specs.find((s) => s.id === cnState.deck?.spec_id) ||
      cnState.config.specs[0] || {
        id: "ig_4_5",
        name: "4:5 인스타 피드 (1080×1350)",
        aspect_ratio: "4:5",
        width: 1080,
        height: 1350,
      }
    );
  }

  function syncWarningBanner() {
    if (!els.noApiWarning) return;
    const hasAnyKey = isProviderConfigured("deapi") || isProviderConfigured("kie");
    els.noApiWarning.classList.toggle("hidden", hasAnyKey || cnState.warningDismissed);
  }

  function renderModePills() {
    if (!els.modePills || !cnState.deck) return;
    els.modePills.innerHTML = "";
    for (const mode of cnState.config.modes) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `cn-mode-pill${cnState.deck.mode_id === mode.id ? " active" : ""}`;
      btn.innerHTML = "";
      const title = document.createElement("span");
      title.className = "cn-mode-pill-name";
      title.textContent = mode.name;
      const desc = document.createElement("span");
      desc.className = "cn-mode-pill-desc";
      desc.textContent = mode.description || mode.ref_strategy;
      btn.append(title, desc);
      btn.onclick = () => {
        if (isViewingBusyDeck()) return;
        readControlsIntoDeck();
        applyModeToDeck(cnState.deck, mode, { applyDefaults: true });
        syncControlsFromDeck();
        renderModePills();
        if (cnState.deck.slides.length > 0) {
          renderStoryboard();
          void renderPreview();
        }
        updatePriceBadge();
      };
      els.modePills.appendChild(btn);
    }
  }

  function syncSpecSelectors() {
    const populate = (selectEl, selectedId) => {
      if (!selectEl) return;
      selectEl.innerHTML = "";
      for (const spec of cnState.config.specs) {
        const opt = document.createElement("option");
        opt.value = spec.id;
        const dimStr = `${spec.width}×${spec.height}`;
        opt.textContent = String(spec.name || "").includes(dimStr)
          ? spec.name
          : `${spec.name} (${dimStr})`;
        selectEl.appendChild(opt);
      }
      if (selectedId && cnState.config.specs.some((s) => s.id === selectedId)) {
        selectEl.value = selectedId;
      }
    };
    populate(els.specSelect, cnState.deck?.spec_id);
    populate(els.cmSpec, cnState.config.specs[0]?.id);
  }

  function syncBusinessSelector() {
    if (!els.businessSelect) return;
    const prev = cnState.deck?.business_id || "";
    els.businessSelect.innerHTML = "";
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = "업체 미선택 (일반 주제)";
    els.businessSelect.appendChild(noneOpt);

    for (const biz of sharedState.businesses || []) {
      const opt = document.createElement("option");
      opt.value = biz.id;
      const cnt = biz.images?.length || 0;
      opt.textContent = cnt > 0 ? `${biz.name} (참고사진 ${cnt}장)` : biz.name;
      els.businessSelect.appendChild(opt);
    }
    els.businessSelect.value = (sharedState.businesses || []).some((b) => b.id === prev) ? prev : "";
    syncQualityBar();
  }

  function getActiveSnsQualityDirectives() {
    if (els.qualityApplyChk && !els.qualityApplyChk.checked) return [];
    const pure = window.QualityPure;
    if (!pure?.buildDirectivePromptLines) return [];
    const list = bridge.getQualityDirectives?.() || sharedState.qualityDirectives || [];
    return pure.buildDirectivePromptLines(list, cnState.deck?.business_id || null, "sns");
  }

  function syncQualityBar() {
    if (!els.qualityBar) return;
    const pure = window.QualityPure;
    const list = bridge.getQualityDirectives?.() || sharedState.qualityDirectives || [];
    const lines = pure?.buildDirectivePromptLines
      ? pure.buildDirectivePromptLines(list, cnState.deck?.business_id || null, "sns")
      : [];
    els.qualityBar.classList.toggle("hidden", lines.length === 0);
    if (els.qualityBarText && lines.length > 0) {
      els.qualityBarText.textContent = `SNS 품질 개선 지침 ${lines.length}건 자동 적용 (${lines[0].slice(0, 34)}${lines[0].length > 34 ? "…" : ""})`;
    }
  }

  async function syncProviderAndModels() {
    if (!els.providerSelect || !els.modelSelect) return;
    const hasDeapi = isProviderConfigured("deapi");
    const hasKie = isProviderConfigured("kie");

    const preferred =
      cnState.provider && cnState.provider !== "web"
        ? cnState.provider
        : sharedState.imageProvider !== "web"
          ? sharedState.imageProvider
          : "antigravity";
    cnState.provider = resolveEffectiveImageProvider(preferred);
    if (cnState.provider === "web") cnState.provider = "antigravity";
    const targetProvider = cnState.provider;

    const options = [
      { value: "deapi", label: hasDeapi ? "deAPI (API 연결됨)" : "deAPI (API 키 미설정)", disabled: !hasDeapi },
      { value: "kie", label: hasKie ? "Kie.ai (API 연결됨)" : "Kie.ai (API 키 미설정)", disabled: !hasKie },
      { value: "antigravity", label: "Antigravity CLI (기본 무료 할당량)", disabled: false },
    ];
    els.providerSelect.innerHTML = "";
    for (const o of options) {
      const opt = document.createElement("option");
      opt.value = o.value;
      opt.textContent = o.label;
      opt.disabled = o.disabled;
      els.providerSelect.appendChild(opt);
    }
    els.providerSelect.value = targetProvider;

    let models = sharedState.imageModelsByProvider?.[targetProvider] || [];
    if (models.length === 0 && typeof loadModelsForProvider === "function") {
      await loadModelsForProvider(targetProvider, { updateBlogUi: false });
      if (cnState.provider !== targetProvider) return;
      models = sharedState.imageModelsByProvider?.[targetProvider] || [];
    }

    els.modelSelect.innerHTML = "";
    if (cnState.provider === "antigravity") {
      const opt = document.createElement("option");
      opt.value = "antigravity-cli";
      opt.textContent = "Antigravity CLI 내장 이미지";
      els.modelSelect.appendChild(opt);
      cnState.model = "antigravity-cli";
      els.modelSelect.disabled = true;
    } else {
      els.modelSelect.disabled = false;
      for (const m of models) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.supports_img2img ? `${m.name} (img2img)` : m.name;
        els.modelSelect.appendChild(opt);
      }
      const chosen =
        (models.some((m) => m.id === cnState.model) ? cnState.model : null) ||
        getSelectedImageModel(cnState.provider) ||
        models[0]?.id ||
        "";
      cnState.model = chosen;
      if (chosen) els.modelSelect.value = chosen;
    }

    updatePriceBadge();
    updateAdvancedSummary();
    syncTopbarForActiveTab?.();
  }

  function updatePriceBadge() {
    if (!els.priceBadge) return;
    if (cnState.provider === "antigravity") {
      els.priceBadge.textContent = "기본 할당량";
      return;
    }
    const count = parseInt(els.slideCountSelect?.value || "6", 10) || 6;
    const models = sharedState.imageModelsByProvider?.[cnState.provider] || [];
    const found = models.find((m) => m.id === cnState.model);
    if (!found || found.approx_price_usd === null || found.approx_price_usd === undefined) {
      els.priceBadge.textContent = `${count}장 (단가 조회 중)`;
      return;
    }
    const totalUsd = Number(found.approx_price_usd) * count;
    const usdStr = totalUsd < 0.01 && totalUsd > 0 ? `$${totalUsd.toFixed(4)}` : `$${totalUsd.toFixed(3)}`;
    if (found.approx_credits) {
      els.priceBadge.textContent = `${count}장 약 ${Math.round(found.approx_credits * count)}cr (${usdStr})`;
    } else {
      els.priceBadge.textContent = `${count}장 약 ${usdStr}`;
    }
  }

  function syncControlsFromDeck() {
    const deck = cnState.deck;
    if (!deck) return;
    if (els.topicInput) {
      els.topicInput.value = deck.topic || "";
      els.topicInput.placeholder =
        TOPIC_PLACEHOLDERS_BY_MODE[deck.mode_id] || TOPIC_PLACEHOLDERS_BY_MODE.swipe_comic;
    }
    if (els.enrichStoryCheckbox) els.enrichStoryCheckbox.checked = deck.enrich_story === false;
    if (els.businessSelect) els.businessSelect.value = deck.business_id || "";
    syncQualityBar();
    if (els.specSelect) els.specSelect.value = deck.spec_id || "ig_4_5";
    if (els.slideCountSelect && deck.slides.length >= 3) {
      els.slideCountSelect.value = String(Math.min(10, Math.max(3, deck.slides.length)));
    }
    if (els.layoutModeSelect) els.layoutModeSelect.value = deck.layout_mode || "single";
    if (els.refStrategySelect) els.refStrategySelect.value = deck.ref_strategy || "anchor_lock";

    if (els.bibleArt) els.bibleArt.value = deck.style_bible?.art_style || "";
    if (els.biblePalette) els.biblePalette.value = deck.style_bible?.color_palette || "";
    if (els.bibleChar) els.bibleChar.value = deck.style_bible?.character_sheet || "";
    if (els.bibleLight) els.bibleLight.value = deck.style_bible?.lighting_mood || "";

    if (els.captionInput) els.captionInput.value = deck.caption || "";
    if (els.hashtagsInput) {
      els.hashtagsInput.value = (deck.hashtags || []).map((t) => `#${t}`).join(" ");
    }
    renderDeckRefBundle();
    renderSequelBanner();
    renderSeriesBar();
    renderStoryFitBanner();
    updateAdvancedSummary();
    syncStepNav();
  }

  function renderDeckRefBundle() {
    const refs = cnState.deck?.ref_images || [];
    if (els.refCount) {
      els.refCount.textContent = `${refs.length}장`;
      els.refCount.className = `pill ${refs.length > 0 ? "pill-ok" : "pill-neutral"}`;
    }
    els.clearRefsBtn?.classList.toggle("hidden", refs.length === 0);
    if (!els.refsList) return;
    els.refsList.classList.toggle("hidden", refs.length === 0);
    els.refsList.innerHTML = "";

    const missingThumbPaths = [];
    refs.forEach((img, idx) => {
      const card = document.createElement("div");
      card.className = "cn-ref-card";

      const thumbUrl = img.thumb || cnState.refThumbCache.get(img.path) || "";
      if (thumbUrl) {
        const el = document.createElement("img");
        el.className = "cn-ref-thumb";
        el.src = thumbUrl;
        el.alt = img.label || `참고 ${idx + 1}`;
        card.appendChild(el);
      } else {
        missingThumbPaths.push(img.path);
        const placeholder = document.createElement("div");
        placeholder.className = "cn-ref-thumb";
        card.appendChild(placeholder);
      }

      const foot = document.createElement("div");
      foot.className = "cn-ref-foot";
      const labelIn = document.createElement("input");
      labelIn.type = "text";
      labelIn.className = "cn-ref-label-input";
      labelIn.placeholder = `참고 ${idx + 1} 설명`;
      labelIn.value = img.label || "";
      labelIn.oninput = () => {
        img.label = labelIn.value;
      };

      const rmBtn = document.createElement("button");
      rmBtn.type = "button";
      rmBtn.className = "btn btn-ghost btn-sm";
      rmBtn.textContent = "×";
      rmBtn.title = "참고 이미지 제거";
      rmBtn.onclick = () => {
        if (isViewingBusyDeck()) return;
        cnState.deck.ref_images.splice(idx, 1);
        for (const s of cnState.deck.slides || []) {
          if (s.deck_ref_index === idx) s.deck_ref_index = null;
          else if (typeof s.deck_ref_index === "number" && s.deck_ref_index > idx) {
            s.deck_ref_index -= 1;
          }
        }
        renderDeckRefBundle();
        renderStoryboard();
      };

      foot.append(labelIn, rmBtn);
      card.appendChild(foot);
      els.refsList.appendChild(card);
    });

    if (missingThumbPaths.length > 0) {
      void Promise.allSettled(
        missingThumbPaths.map(async (p) => {
          const t = await invoke("read_image_thumbnail", { path: p });
          if (t) cnState.refThumbCache.set(p, t);
        })
      ).then(() => {
        if ((cnState.deck?.ref_images || []).some((r) => missingThumbPaths.includes(r.path))) {
          renderDeckRefBundle();
        }
      });
    }
  }

  async function pickAndImportDeckRefs() {
    if (isViewingBusyDeck() || !cnState.deck) return;
    try {
      const paths = await invoke("pick_images");
      if (!Array.isArray(paths) || paths.length === 0) return;
      const imported = await invoke("import_cardnews_ref_images", {
        deckId: cnState.deck.id,
        paths,
      });
      if (!Array.isArray(cnState.deck.ref_images)) cnState.deck.ref_images = [];
      for (const item of imported || []) {
        cnState.refThumbCache.set(item.path, item.thumb_data_url);
        cnState.deck.ref_images.push({
          id: item.id,
          path: item.path,
          label: item.label || "",
        });
      }
      renderDeckRefBundle();
      renderStoryboard();
      setStatus(`참고 이미지 ${imported.length}장 첨부됨`);
    } catch (err) {
      showCardNewsError(err, "참고 이미지 묶음 첨부 실패");
    }
  }

  function readControlsIntoDeck() {
    const deck = cnState.deck;
    if (!deck) return;
    deck.topic = els.topicInput?.value.trim() || "";
    deck.enrich_story = !Boolean(els.enrichStoryCheckbox?.checked);
    deck.business_id = els.businessSelect?.value || null;
    deck.spec_id = els.specSelect?.value || "ig_4_5";
    deck.layout_mode = els.layoutModeSelect?.value || deck.layout_mode || "single";
    deck.text_mode = "ai_render";
    deck.overlay_theme = deck.overlay_theme || "editorial";
    deck.ref_strategy = els.refStrategySelect?.value || "anchor_lock";
    deck.style_bible = {
      ...deck.style_bible,
      art_style: els.bibleArt?.value.trim() || "",
      color_palette: els.biblePalette?.value.trim() || "",
      character_sheet: els.bibleChar?.value.trim() || "",
      lighting_mood: els.bibleLight?.value.trim() || "",
    };
    deck.caption = els.captionInput?.value || "";
    deck.hashtags = (els.hashtagsInput?.value || "")
      .split(/[\s,]+/)
      .map((s) => s.trim().replace(/^#/, ""))
      .filter(Boolean);
    if (!deck.title && deck.topic) {
      deck.title = deck.topic.slice(0, 36);
    }
  }

  function buildBusinessPayload(bizId) {
    if (!bizId) return { ctx: null, refPaths: [] };
    const biz = (sharedState.businesses || []).find((b) => b.id === bizId);
    if (!biz) return { ctx: null, refPaths: [] };
    const images = biz.images || [];
    return {
      ctx: {
        name: biz.name,
        category: biz.category || "",
        description: biz.description || "",
        ref_images: images.map((img, index) => ({
          index,
          label: img.label || `업체 사진 ${index + 1}`,
        })),
        image_ref_mode: "auto",
      },
      refPaths: images.map((img) => img.path),
    };
  }

  // ---------- Image Loading & Korean Canvas Compositor ----------

  async function ensureLoadedSlideImage(path) {
    if (!path) return null;
    if (cnState.imageCache.has(path)) {
      return cnState.imageCache.get(path);
    }
    if (cnState.imagePromises.has(path)) {
      return cnState.imagePromises.get(path);
    }
    const p = (async () => {
      try {
        const dataUrl = await invoke("read_image_data_url", { path });
        const img = await new Promise((resolve, reject) => {
          const el = new Image();
          el.onload = () => resolve(el);
          el.onerror = reject;
          el.src = dataUrl;
        });
        cnState.imageCache.set(path, img);
        return img;
      } catch (err) {
        appendLog(`카드뉴스 이미지 로드 실패: ${err}`);
        return null;
      } finally {
        cnState.imagePromises.delete(path);
      }
    })();
    cnState.imagePromises.set(path, p);
    return p;
  }

  function drawRoundedRect(ctx, x, y, w, h, r) {
    const radius = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + radius, y);
    ctx.arcTo(x + w, y, x + w, y + h, radius);
    ctx.arcTo(x + w, y + h, x, y + h, radius);
    ctx.arcTo(x, y + h, x, y, radius);
    ctx.arcTo(x, y, x + w, y, radius);
    ctx.closePath();
  }

  function drawCoverImage(ctx, img, w, h) {
    const ir = img.naturalWidth / Math.max(1, img.naturalHeight);
    const cr = w / Math.max(1, h);
    let sx = 0;
    let sy = 0;
    let sw = img.naturalWidth;
    let sh = img.naturalHeight;
    if (ir > cr) {
      sw = Math.round(img.naturalHeight * cr);
      sx = Math.round((img.naturalWidth - sw) / 2);
    } else if (ir < cr) {
      sh = Math.round(img.naturalWidth / cr);
      sy = Math.round((img.naturalHeight - sh) / 2);
    }
    ctx.drawImage(img, sx, sy, sw, sh, 0, 0, w, h);
  }

  async function renderSlideToCanvas(canvas, slide, index, deck) {
    if (!canvas || !slide || !deck) return;
    const spec = getActiveSpec();
    const W = spec.width || 1080;
    const H = spec.height || 1350;
    canvas.width = W;
    canvas.height = H;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.fillStyle = "#161924";
    ctx.fillRect(0, 0, W, H);

    const img = slide.image_path ? await ensureLoadedSlideImage(slide.image_path) : null;
    if (img) {
      drawCoverImage(ctx, img, W, H);
    } else {
      const grad = ctx.createLinearGradient(0, 0, W, H);
      grad.addColorStop(0, "#232a42");
      grad.addColorStop(1, "#141826");
      ctx.fillStyle = grad;
      ctx.fillRect(0, 0, W, H);
      ctx.fillStyle = "rgba(255,255,255,0.45)";
      ctx.font = `600 ${Math.round(W * 0.036)}px "Pretendard", "Apple SD Gothic Neo", sans-serif`;
      ctx.textAlign = "center";
      ctx.fillText(`슬라이드 ${index + 1} 이미지 대기 중`, W / 2, H / 2);
      ctx.textAlign = "left";
    }

    const total = Math.max(1, deck.slides.length);
    const fontFamily = `"Pretendard", "Apple SD Gothic Neo", "Noto Sans KR", -apple-system, sans-serif`;
    const padX = Math.round(W * 0.075);

    // Minimal corner page pill so Instagram viewer sees slide order subtly
    const badge = `${index + 1}/${total}`;
    ctx.font = `700 ${Math.round(W * 0.024)}px ${fontFamily}`;
    const bw = Math.round(ctx.measureText(badge).width + W * 0.036);
    const bh = Math.round(W * 0.044);
    const bx = W - padX * 0.65 - bw;
    const by = Math.round(H * 0.032);
    ctx.fillStyle = "rgba(14, 17, 26, 0.56)";
    drawRoundedRect(ctx, bx, by, bw, bh, bh / 2);
    ctx.fill();
    ctx.fillStyle = "#ffffff";
    ctx.textBaseline = "middle";
    ctx.textAlign = "center";
    ctx.fillText(badge, bx + bw / 2, by + bh / 2);
    ctx.textAlign = "left";
    ctx.textBaseline = "alphabetic";
  }

  // ---------- Rendering Sections & Series / Fit Helpers ----------

  function isSplit2CutSlide(slide) {
    return slide?.layout === "split_2v" && Array.isArray(slide.panels) && slide.panels.length >= 2;
  }

  function getDeckCutCount(deck) {
    return (deck?.slides || []).reduce((acc, s) => acc + (isSplit2CutSlide(s) ? 2 : 1), 0);
  }

  function ensureSlidePanels(slide) {
    if (!slide) return [];
    if (!Array.isArray(slide.panels)) slide.panels = [];
    if (slide.panels.length < 2) {
      const existing0 = slide.panels[0] || {};
      const existing1 = slide.panels[1] || {};
      const legacyBubbles = Array.isArray(slide.speech_bubbles)
        ? slide.speech_bubbles.map((b) => ({ ...b }))
        : [];
      slide.panels = [
        {
          camera_shot: existing0.camera_shot ?? slide.camera_shot ?? "",
          scene_action: existing0.scene_action ?? slide.scene_action ?? "",
          visual_prompt: existing0.visual_prompt ?? slide.visual_prompt ?? "",
          headline: existing0.headline ?? slide.headline ?? "",
          body_text: existing0.body_text ?? slide.body_text ?? "",
          speech_bubbles: Array.isArray(existing0.speech_bubbles) && existing0.speech_bubbles.length
            ? existing0.speech_bubbles
            : legacyBubbles.slice(0, 2),
        },
        {
          camera_shot: existing1.camera_shot ?? "",
          scene_action: existing1.scene_action ?? "",
          visual_prompt: existing1.visual_prompt ?? "",
          headline: existing1.headline ?? "",
          body_text: existing1.body_text ?? "",
          speech_bubbles: Array.isArray(existing1.speech_bubbles) ? existing1.speech_bubbles : [],
        },
      ];
    }
    if (slide.panels.length > 2) slide.panels = slide.panels.slice(0, 2);
    return slide.panels;
  }

  function buildBubbleEditor(ownerObj, maxBubbles, onChanged) {
    const bubbles = ensureSlideBubbles(ownerObj);
    const bWrap = document.createElement("div");
    bWrap.className = "cn-bubble-editor";

    const bHead = document.createElement("div");
    bHead.className = "cn-bubble-head";
    const bTitle = document.createElement("span");
    bTitle.className = "cn-bubble-title";
    bTitle.textContent = `말풍선 · 대사 (${bubbles.length}/${maxBubbles})`;

    const addBubbleBtn = document.createElement("button");
    addBubbleBtn.type = "button";
    addBubbleBtn.className = "btn btn-ghost btn-sm";
    addBubbleBtn.textContent = "+ 말풍선 추가";
    addBubbleBtn.disabled = bubbles.length >= maxBubbles || cnState.busy;
    addBubbleBtn.onclick = () => {
      if (bubbles.length >= maxBubbles) return;
      bubbles.push({ speaker: "", kind: "speech", text: "", position: "" });
      onChanged(true);
    };
    bHead.append(bTitle, addBubbleBtn);
    bWrap.appendChild(bHead);

    const bList = document.createElement("div");
    bList.className = "cn-bubble-list";

    bubbles.forEach((b, bIdx) => {
      const row = document.createElement("div");
      row.className = "cn-bubble-row";

      const num = document.createElement("span");
      num.className = "cn-bubble-idx";
      num.textContent = `#${bIdx + 1}`;

      const kindSel = document.createElement("select");
      for (const [val, label] of BUBBLE_KIND_OPTIONS) {
        const opt = document.createElement("option");
        opt.value = val;
        opt.textContent = label;
        kindSel.appendChild(opt);
      }
      kindSel.value = b.kind || "speech";
      kindSel.onchange = () => {
        b.kind = kindSel.value;
        onChanged(false);
      };

      const spkIn = document.createElement("input");
      spkIn.type = "text";
      spkIn.placeholder = "화자 (예: 엄마)";
      spkIn.value = b.speaker || "";
      spkIn.oninput = () => {
        b.speaker = spkIn.value;
        onChanged(false);
      };

      const txtIn = document.createElement("input");
      txtIn.type = "text";
      txtIn.className = "cn-bubble-text-in";
      txtIn.placeholder = b.kind === "sfx" ? "효과음 (예: 번쩍!)" : "대사 또는 자막 (15자 내외 권장)";
      txtIn.value = b.text || "";
      txtIn.oninput = () => {
        b.text = txtIn.value;
        onChanged(false);
      };

      const posSel = document.createElement("select");
      for (const [val, label] of BUBBLE_POS_OPTIONS) {
        const opt = document.createElement("option");
        opt.value = val;
        opt.textContent = label;
        posSel.appendChild(opt);
      }
      posSel.value = b.position || "";
      posSel.onchange = () => {
        b.position = posSel.value;
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "cn-bubble-del";
      delBtn.textContent = "×";
      delBtn.title = "말풍선 삭제";
      delBtn.onclick = () => {
        bubbles.splice(bIdx, 1);
        onChanged(true);
      };

      row.append(num, kindSel, spkIn, txtIn, posSel, delBtn);
      bList.appendChild(row);
    });

    bWrap.appendChild(bList);
    return bWrap;
  }

  function updateSplitPartsButtonLabel() {
    if (!els.fitSplitPartsBtn || !els.fitPartsSelect) return;
    const deck = cnState.deck;
    const fit = deck?.story_fit;
    const rec = Math.min(6, Math.max(2, Number(fit?.recommended_parts) || 2));
    const chosen = parseInt(els.fitPartsSelect.value, 10) || rec;
    const isContinuation = Boolean(
      deck?.parent_deck_id ||
        deck?.sequel_recap ||
        (deck?.series_id && Number(deck?.part_number) > 1)
    );
    const startNum = isContinuation ? Number(deck?.part_number) || 2 : 1;
    const endNum = startNum + chosen - 1;
    els.fitSplitPartsBtn.textContent = isContinuation
      ? `${startNum}화~${endNum}화로 나눠 이어쓰기 (${chosen}개)`
      : `1화~${chosen}화 연재로 나누기`;
  }

  function mergeCharacterSheetText(baseSheet, additionSheet) {
    const base = String(baseSheet || "").trim();
    const add = String(additionSheet || "").trim();
    if (!base) return add;
    if (!add) return base;
    const parts = base
      .split(/[;\n]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    let combinedLower = parts.join("; ").toLowerCase();
    for (const raw of add.split(/[;\n]+/)) {
      const seg = raw.trim();
      if (!seg) continue;
      if (!combinedLower.includes(seg.toLowerCase())) {
        parts.push(seg);
        combinedLower += `; ${seg.toLowerCase()}`;
      }
    }
    return parts.join("; ");
  }

  function buildEpisodeRecap(deck) {
    if (!deck) return "";
    const epNum = deck.part_number || 1;
    const title = (deck.title || deck.topic || `${epNum}화`).trim();
    const slides = Array.isArray(deck.slides) ? deck.slides : [];
    const beats = slides
      .slice(0, 8)
      .map((s) => {
        const head = (s.headline || "").trim();
        const bubble = (s.speech_bubble || "").trim();
        return head || bubble || (s.scene_action || "").trim().slice(0, 40);
      })
      .filter(Boolean)
      .slice(0, 5)
      .join(" → ");
    const lastSlide = slides[slides.length - 1];
    const ending = lastSlide
      ? `${lastSlide.headline || ""} ${lastSlide.speech_bubble || lastSlide.scene_action || ""}`.trim()
      : "";
    const taggedChars = slides
      .map((s) => (s.anchor_label || "").trim())
      .filter(Boolean)
      .join(", ");
    const charNote = taggedChars ? ` (주요 인물/장소: ${taggedChars})` : "";
    const body = beats || (deck.topic || "").trim().slice(0, 140);
    const tail = ending ? ` / 끝장면: ${ending.slice(0, 90)}` : "";
    return `[${epNum}화: ${title}]${charNote} ${body}${tail}`.trim();
  }

  function resolveEpisodeChain(sourceDeck) {
    if (!sourceDeck) return [];
    const allDecks = cnState.decks || [];
    const deckMap = new Map(allDecks.map((d) => [d.id, d]));
    deckMap.set(sourceDeck.id, sourceDeck);

    if (sourceDeck.series_id) {
      const targetPart = sourceDeck.part_number || 9999;
      const sameSeries = Array.from(deckMap.values())
        .filter((d) => d.series_id === sourceDeck.series_id && (d.part_number || 1) <= targetPart)
        .sort((a, b) => (a.part_number || 0) - (b.part_number || 0) || (a.created_at || 0) - (b.created_at || 0));
      if (sameSeries.length > 0) return sameSeries;
    }

    const chain = [];
    const seen = new Set();
    let cur = sourceDeck;
    while (cur && !seen.has(cur.id)) {
      seen.add(cur.id);
      chain.unshift(cur);
      cur = cur.parent_deck_id ? deckMap.get(cur.parent_deck_id) : null;
    }
    return chain;
  }

  function collectRollingAnchorsForSequel(sourceDeck) {
    const chain = resolveEpisodeChain(sourceDeck);
    const anchorItems = [];
    const seenPaths = new Set();
    const recapLines = [];
    let mergedBible = null;

    const addAnchor = (path, label) => {
      const cleanPath = String(path || "").trim();
      if (!cleanPath || seenPaths.has(cleanPath)) return;
      seenPaths.add(cleanPath);
      anchorItems.push({ path: cleanPath, label: String(label || "").trim() });
    };

    chain.forEach((ep, epIdx) => {
      const epNum = ep.part_number || epIdx + 1;
      const epSlides = Array.isArray(ep.slides) ? ep.slides : [];
      const sb = ep.style_bible || {};

      if (!mergedBible) {
        mergedBible = {
          art_style: sb.art_style || "",
          color_palette: sb.color_palette || "",
          lighting_mood: sb.lighting_mood || "",
          character_sheet: sb.character_sheet || "",
          composition_rule: sb.composition_rule || "",
          negative_rules: sb.negative_rules || "",
        };
      } else {
        mergedBible.art_style = mergedBible.art_style || sb.art_style || "";
        mergedBible.color_palette = mergedBible.color_palette || sb.color_palette || "";
        mergedBible.lighting_mood = mergedBible.lighting_mood || sb.lighting_mood || "";
        mergedBible.character_sheet = mergeCharacterSheetText(mergedBible.character_sheet, sb.character_sheet);
        mergedBible.composition_rule = mergedBible.composition_rule || sb.composition_rule || "";
        mergedBible.negative_rules = mergedBible.negative_rules || sb.negative_rules || "";
      }

      const recapLine = buildEpisodeRecap(ep);
      if (recapLine) recapLines.push(recapLine);

      // Base anchor: Episode 1 opening slide (or first generated slide of Ep 1)
      if (epIdx === 0 && epSlides.length > 0) {
        const firstGen = epSlides.find((s) => s.image_path) || epSlides[0];
        if (firstGen?.image_path) {
          addAnchor(
            firstGen.image_path,
            `${epNum}화 기준 앵커 (${(ep.title || firstGen.headline || "기본 화풍/주인공").slice(0, 16)})`
          );
        }
      }

      // Rolling character/location anchors tagged across Ep 1 .. Ep N
      for (const s of epSlides) {
        const tag = (s.anchor_label || "").trim();
        if (tag && s.image_path) {
          addAnchor(s.image_path, `${epNum}화 신규: ${tag}`);
        }
      }

      // Last slide of the immediate source episode for scene continuity
      if (epIdx === chain.length - 1 && epSlides.length > 0) {
        const lastSlide = epSlides[epSlides.length - 1];
        if (lastSlide?.image_path) {
          addAnchor(lastSlide.image_path, `${epNum}화 직전 마지막 장면`);
        }
      }
    });

    for (const r of sourceDeck?.ref_images || []) {
      if (anchorItems.length >= 6) break;
      if (r?.path && !/^\d+화 (기준 앵커|신규:|직전 마지막 장면)/.test(r.label || "")) {
        addAnchor(r.path, r.label || "이전 화 첨부 참고");
      }
    }

    const cappedAnchors = anchorItems.slice(0, 6);
    const joinedRecap = recapLines.join("\n").slice(-2200);
    return {
      anchors: cappedAnchors,
      styleBible: mergedBible || createEmptyDeck().style_bible,
      recap: joinedRecap,
      lastEnding: recapLines[recapLines.length - 1] || "",
    };
  }

  function findImmediatePreviousEpisode(deck) {
    if (!deck) return null;
    const all = cnState.decks || [];
    return (
      all.find((d) => deck.parent_deck_id && d.id === deck.parent_deck_id) ||
      all
        .filter(
          (d) =>
            deck.series_id &&
            d.series_id === deck.series_id &&
            (d.part_number || 0) < (deck.part_number || 999)
        )
        .sort((a, b) => (b.part_number || 0) - (a.part_number || 0))[0] ||
      null
    );
  }

  async function syncDeckRollingAnchors(targetDeck, { forceReplaceSynced = false } = {}) {
    if (!targetDeck) return { importedCount: 0, fallbackPaths: [] };
    const parent = findImmediatePreviousEpisode(targetDeck);
    if (!parent) return { importedCount: 0, fallbackPaths: [] };

    const { anchors, styleBible, recap } = collectRollingAnchorsForSequel(parent);
    const isAutoLabel = (lbl) => /^\d+화 (기준 앵커|신규:|직전 마지막 장면)/.test(lbl || "");
    const existingRefs = Array.isArray(targetDeck.ref_images) ? targetDeck.ref_images : [];
    const customRefs = existingRefs.filter((r) => !isAutoLabel(r.label));
    const existingAutoLabels = new Set(
      existingRefs.filter((r) => isAutoLabel(r.label)).map((r) => r.label)
    );

    const hasExplicitSlideRef = (targetDeck.slides || []).some(
      (s) => typeof s.deck_ref_index === "number"
    );

    let importedAnchors = [];
    const fallbackPaths = [];
    if (anchors.length > 0) {
      const toImport = forceReplaceSynced
        ? anchors
        : anchors.filter((a) => !existingAutoLabels.has(a.label));
      if (toImport.length > 0) {
        try {
          const imported = await invoke("import_cardnews_ref_images", {
            deckId: targetDeck.id,
            paths: toImport.map((a) => a.path),
          });
          importedAnchors = (imported || []).map((item, i) => ({
            ...item,
            label: toImport[i]?.label || item.label,
          }));
        } catch (err) {
          console.warn("이전 화 앵커 이미지 동기화 일부 실패:", err);
          for (const a of toImport) {
            if (a.path) fallbackPaths.push(a.path);
          }
        }
      }
    }

    if (forceReplaceSynced) {
      targetDeck.ref_images = [...importedAnchors, ...customRefs].slice(0, 8);
    } else if (importedAnchors.length > 0) {
      targetDeck.ref_images = hasExplicitSlideRef
        ? [...existingRefs, ...importedAnchors].slice(0, 8)
        : [...importedAnchors, ...existingRefs].slice(0, 8);
    }

    targetDeck.style_bible = {
      ...styleBible,
      character_sheet: mergeCharacterSheetText(
        styleBible.character_sheet,
        targetDeck.style_bible?.character_sheet
      ),
    };
    if (!targetDeck.parent_deck_id) {
      targetDeck.parent_deck_id = parent.id;
    }
    targetDeck.sequel_recap = recap || targetDeck.sequel_recap || "";

    return {
      importedCount: importedAnchors.length,
      fallbackPaths,
      totalAnchors: anchors.length,
    };
  }

  function renderSequelBanner() {
    const deck = cnState.deck;
    if (!els.sequelBanner) return;
    const isEpisodeContinuation = Boolean(
      deck?.parent_deck_id ||
        deck?.sequel_recap ||
        (deck?.series_id && Number(deck?.part_number) > 1)
    );
    if (!isEpisodeContinuation) {
      els.sequelBanner.classList.add("hidden");
      return;
    }
    const parent = findImmediatePreviousEpisode(deck);
    const parentLabel = parent ? `"${parent.title || `${parent.part_number || 1}화`}"` : "이전 화";
    const epNum = deck.part_number || 2;
    const refCount = (deck.ref_images || []).length;
    const availableCount = parent ? collectRollingAnchorsForSequel(parent).anchors.length : 0;

    els.sequelBanner.classList.remove("hidden");
    if (els.sequelBannerTitle) {
      els.sequelBannerTitle.textContent = `📖 ${epNum}화 연재 이어쓰기 (${parentLabel}에서 이어짐 · 누적 앵커 ${refCount}개)`;
    }
    if (els.sequelBannerDesc) {
      if (refCount > 0) {
        els.sequelBannerDesc.textContent =
          "1화 기준 앵커와 이전 화에서 새로 등장해 태깅된 인물/장소 앵커(📌) + 비주얼 바이블이 자동 반영됩니다. 앞 화 이미지를 생성·수정한 뒤에는 '🔄 이전 화 앵커 갱신'을 누르거나 이미지 생성 시 자동 동기화됩니다.";
      } else if (availableCount > 0) {
        els.sequelBannerDesc.textContent =
          `이전 화에서 ${availableCount}개의 앵커 이미지가 준비되었습니다. 지금 이미지 생성 시 아래 참고 이미지 묶음에 자동 반영되거나 '🔄 이전 화 앵커 갱신'으로 바로 확인할 수 있습니다.`;
      } else {
        els.sequelBannerDesc.textContent =
          "비주얼 바이블과 이전 화 줄거리를 이어받았습니다. 아직 1화 등 앞 화의 이미지가 생성되지 않아 앵커가 0개입니다. 앞 화 이미지를 먼저 생성한 뒤 '🔄 이전 화 앵커 갱신'을 눌러 주세요.";
      }
    }
  }

  async function startSequelFromDeck(sourceDeck) {
    if (cnState.busy || !sourceDeck) return;
    if (cnState.deck && sourceDeck.id === cnState.deck.id) {
      readControlsIntoDeck();
      sourceDeck = cnState.deck;
    }

    cnState.cancelRequested = false;
    setBusy(true);
    clearCnAlert();
    setStatus("후속작 작업 및 누적 앵커 준비 중...");

    try {
      const seriesId = sourceDeck.series_id || `seq_${Date.now()}`;
      const existingSiblings = (cnState.decks || []).filter((d) => d.series_id === seriesId);
      const maxExistingPart = existingSiblings.reduce(
        (mx, d) => Math.max(mx, Number(d.part_number) || 1),
        Number(sourceDeck.part_number) || 1
      );
      const sourcePartNum = Number(sourceDeck.part_number) || 1;
      const nextPartNum = maxExistingPart + 1;
      const nextTotalParts = Math.max(nextPartNum, Number(sourceDeck.total_parts) || nextPartNum);
      const baseSeriesTitle =
        sourceDeck.series_title ||
        String(sourceDeck.title || sourceDeck.topic || "연재 시리즈")
          .replace(/\s*\d+[부화].*$/, "")
          .trim()
          .slice(0, 32) ||
        "연재 시리즈";

      if (!sourceDeck.series_id || sourceDeck.total_parts !== nextTotalParts) {
        const updatedSource = {
          ...sourceDeck,
          series_id: seriesId,
          series_title: baseSeriesTitle,
          part_number: sourcePartNum,
          total_parts: nextTotalParts,
        };
        const savedSource = await invoke("upsert_cardnews_deck", { deck: updatedSource });
        const sIdx = cnState.decks.findIndex((d) => d.id === savedSource.id);
        if (sIdx >= 0) cnState.decks[sIdx] = savedSource;
        else cnState.decks.unshift(savedSource);
        sourceDeck = savedSource;
      }

      const { anchors, styleBible, recap } = collectRollingAnchorsForSequel(sourceDeck);

      const nextDeck = createEmptyDeck();
      nextDeck.id = `cn_${Date.now()}_${nextPartNum}`;
      nextDeck.title = `${baseSeriesTitle} ${nextPartNum}화`;
      nextDeck.topic = "";
      nextDeck.mode_id = sourceDeck.mode_id;
      nextDeck.spec_id = sourceDeck.spec_id;
      nextDeck.text_mode = sourceDeck.text_mode;
      nextDeck.ref_strategy = sourceDeck.ref_strategy || "hybrid_chain";
      nextDeck.overlay_theme = sourceDeck.overlay_theme;
      nextDeck.layout_mode = sourceDeck.layout_mode;
      nextDeck.enrich_story = sourceDeck.enrich_story !== false;
      nextDeck.business_id = sourceDeck.business_id || null;
      nextDeck.style_bible = styleBible;
      nextDeck.series_id = seriesId;
      nextDeck.series_title = baseSeriesTitle;
      nextDeck.part_number = nextPartNum;
      nextDeck.total_parts = nextTotalParts;
      nextDeck.parent_deck_id = sourceDeck.id;
      nextDeck.sequel_recap = recap;

      if (anchors.length > 0) {
        try {
          const imported = await invoke("import_cardnews_ref_images", {
            deckId: nextDeck.id,
            paths: anchors.map((a) => a.path),
          });
          nextDeck.ref_images = (imported || []).map((item, i) => ({
            ...item,
            label: anchors[i]?.label || item.label,
          }));
        } catch (impErr) {
          console.warn("앵커 이미지 복사 일부 실패:", impErr);
        }
      }

      cnState.collapsedSeries.delete(seriesId);
      persistCollapsedSeries();
      const savedNext = await invoke("upsert_cardnews_deck", { deck: nextDeck });
      cnState.decks.unshift(savedNext);
      cnState.deck = JSON.parse(JSON.stringify(savedNext));
      cnState.activeSlideIndex = 0;

      if (els.slideCountSelect && sourceDeck.slides?.length >= 3) {
        els.slideCountSelect.value = String(Math.min(10, Math.max(3, sourceDeck.slides.length)));
      }
      updatePriceBadge();
      syncControlsFromDeck();
      renderModePills();
      renderStoryboard();
      await renderPreview();
      renderSeriesBar();
      renderDecksSidebar();
      els.topicInput?.focus();
      setStatus(
        `${nextPartNum}화 후속작 준비 완료 (누적 앵커 ${savedNext.ref_images?.length || 0}개 · 인물 시트 계승). 다음 화 내용을 입력하고 스토리보드를 기획해 주세요.`
      );
    } catch (err) {
      showCardNewsError(err, "후속작 생성 준비 실패");
      setStatus("후속작 준비 실패", true);
    } finally {
      setBusy(false);
    }
  }

  async function syncAnchorsFromPreviousEpisodes() {
    if (cnState.busy || !cnState.deck) return;
    readControlsIntoDeck();
    const deck = cnState.deck;
    const parent = findImmediatePreviousEpisode(deck);

    if (!parent) {
      showCnAlert("이전 화를 찾을 수 없습니다", "연결된 이전 화가 보관함에 없습니다.");
      return;
    }

    setBusy(true);
    setStatus("이전 화들에서 앵커·인물 설정 재수집 중...");
    try {
      const { importedCount, totalAnchors } = await syncDeckRollingAnchors(deck, {
        forceReplaceSynced: true,
      });
      syncControlsFromDeck();
      await saveDeckQuietly();
      renderStoryboard();
      if (totalAnchors === 0) {
        setStatus("이전 화에 아직 생성된 이미지가 없어 앵커 0개입니다 (비주얼 바이블만 동기화됨)");
      } else {
        setStatus(`이전 화 누적 앵커 ${importedCount}개 및 비주얼 바이블 갱신 완료`);
      }
    } catch (err) {
      showCardNewsError(err, "이전 화 앵커 갱신 실패");
    } finally {
      setBusy(false);
    }
  }

  function renderSeriesBar() {
    const deck = cnState.deck;
    if (!els.seriesBar || !els.seriesPills) return;
    if (!deck?.series_id) {
      els.seriesBar.classList.add("hidden");
      els.seriesPills.innerHTML = "";
      return;
    }

    const siblings = (cnState.decks || [])
      .filter((d) => d.series_id === deck.series_id)
      .sort((a, b) => (a.part_number || 0) - (b.part_number || 0) || (a.created_at || 0) - (b.created_at || 0));

    if (siblings.length <= 1) {
      els.seriesBar.classList.add("hidden");
      return;
    }

    els.seriesBar.classList.remove("hidden");
    if (els.seriesBarTitle) {
      els.seriesBarTitle.textContent = `${deck.series_title || deck.title} (총 ${siblings.length}화)`;
    }
    els.seriesPills.innerHTML = "";
    for (const part of siblings) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `tab-pill${part.id === deck.id ? " active" : ""}`;
      btn.textContent = `${part.part_number || 1}화`;
      btn.title = part.title || "";
      btn.onclick = () => {
        if (part.id === cnState.deck?.id) return;
        selectDeck(part.id);
      };
      els.seriesPills.appendChild(btn);
    }
  }

  function renderStoryFitBanner() {
    const deck = cnState.deck;
    if (!els.storyFitBanner) return;
    const fit = deck?.story_fit;
    if (!fit || fit.status === "ok" || !(deck.slides?.length > 0)) {
      els.storyFitBanner.classList.add("hidden");
      return;
    }

    els.storyFitBanner.classList.remove("hidden");
    const isParts = fit.status === "split_parts";
    const plannedCuts = fit.planned_cuts || getDeckCutCount(deck);
    const estCuts = fit.estimated_cuts || plannedCuts;
    const recParts = Math.min(6, Math.max(2, Number(fit.recommended_parts) || 2));
    const isContinuation = Boolean(
      deck?.parent_deck_id ||
        deck?.sequel_recap ||
        (deck?.series_id && Number(deck?.part_number) > 1)
    );
    const startNum = isContinuation ? Number(deck?.part_number) || 2 : 1;
    const recEndNum = startNum + recParts - 1;

    if (els.fitTitle) {
      els.fitTitle.textContent =
        fit.warning ||
        (isParts
          ? isContinuation
            ? `${startNum}화 스토리가 길어 ${startNum}화~${recEndNum}화(${recParts}개)로 나누는 것이 좋아요`
            : `스토리가 매우 길어 ${recParts}화 연재로 나누는 것이 좋아요`
          : "스토리가 길어 1장 1컷으로는 장면 비약이 생길 수 있어요");
    }
    if (els.fitMeta) {
      els.fitMeta.textContent = `예상 ${estCuts}컷 / 현재 ${plannedCuts}컷 (${deck.slides.length}장)`;
    }
    if (els.fitBody) {
      els.fitBody.textContent =
        fit.reason ||
        (isParts
          ? isContinuation
            ? `내용을 압축하지 않고 기존 시리즈·앵커를 이어받아 ${startNum}화~${recEndNum}화로 한 번에 생성되며 좌측 보관함에 순서대로 추가됩니다.`
            : `내용을 줄이지 않고 1화~${recParts}화 연재 시리즈로 나누면 좌측 보관함에 각각 생성되며 1화 앵커가 다음 화로 자동 계승됩니다.`
          : "웹툰 2컷 분할로 재기획하면 10장 한도 안에 최대 20컷까지 자연스럽게 담을 수 있습니다.");
    }

    if (els.fitPartsSelect) {
      for (const opt of els.fitPartsSelect.options) {
        if (!opt.value) {
          opt.textContent = isContinuation
            ? `자동 (${startNum}~${recEndNum}화 · ${recParts}개)`
            : `자동 (${recParts}화)`;
        } else {
          const n = parseInt(opt.value, 10);
          if (Number.isFinite(n) && n >= 2) {
            opt.textContent = isContinuation
              ? `${n}개 (${startNum}~${startNum + n - 1}화)`
              : `${n}화로 나누기`;
          }
        }
      }
      els.fitPartsSelect.value = "";
    }
    updateSplitPartsButtonLabel();

    if (els.fit2cutBtn) {
      const isComicDeck = isComicModeDeck(deck);
      const already2Cut = deck.layout_mode === "webtoon_2cut";
      const hide2Cut = !isComicDeck || (isParts && already2Cut);
      els.fit2cutBtn.className = `btn ${isParts ? "btn-secondary" : "btn-primary"} btn-sm${hide2Cut ? " hidden" : ""}`;
    }
    if (els.fitSplitPartsBtn) {
      els.fitSplitPartsBtn.className = `btn ${isParts ? "btn-primary" : "btn-secondary"} btn-sm`;
    }
  }

  function renderStoryboard() {
    const deck = cnState.deck;
    if (!deck || !els.storyboardSection || !els.storyboardList) return;
    const hasSlides = deck.slides && deck.slides.length > 0;
    syncStepNav();
    if (!hasSlides) return;

    const isComicDeck = isComicModeDeck(deck);
    els.storyboardList.innerHTML = "";
    deck.slides.forEach((slide, idx) => {
      const card = document.createElement("div");
      card.className = "cn-slide-editor-card";

      const head = document.createElement("div");
      head.className = "cn-slide-editor-head";

      const badgeWrap = document.createElement("div");
      badgeWrap.className = "cn-slide-badge-wrap";

      const numPill = document.createElement("span");
      numPill.className = "cn-slide-num-pill";
      numPill.textContent = `${idx + 1}장 · ${getRoleLabel(slide.role, deck.mode_id)}`;
      badgeWrap.appendChild(numPill);

      if (slide.camera_shot) {
        const shotPill = document.createElement("span");
        shotPill.className = "pill pill-neutral";
        shotPill.textContent = slide.camera_shot;
        badgeWrap.appendChild(shotPill);
      }
      if (isSplit2CutSlide(slide)) {
        const cutPill = document.createElement("span");
        cutPill.className = "pill pill-accent";
        cutPill.textContent = "2컷 분할";
        badgeWrap.appendChild(cutPill);
        if (slide.panel_style) {
          const stylePill = document.createElement("span");
          stylePill.className = "pill pill-neutral";
          stylePill.textContent = slide.panel_style;
          badgeWrap.appendChild(stylePill);
        }
      }
      if (slide.generation_mode) {
        const modePill = document.createElement("span");
        modePill.className = "pill pill-ok";
        modePill.textContent =
          slide.generation_mode === "ai_render"
            ? "AI 디자인"
            : slide.generation_mode === "canvas_overlay"
              ? "오버레이"
              : slide.generation_mode;
        badgeWrap.appendChild(modePill);
      }
      if ((slide.anchor_label || "").trim()) {
        const anchorPill = document.createElement("span");
        anchorPill.className = "pill pill-accent cn-slide-anchor-pill";
        anchorPill.textContent = `📌 앵커: ${slide.anchor_label.trim()}`;
        badgeWrap.appendChild(anchorPill);
      }
      if (idx > 0 && slide.scene_continuity === "same_scene") {
        const contPill = document.createElement("span");
        contPill.className = "pill pill-ok cn-slide-continuity-pill";
        contPill.textContent = "🔗 같은 장면 고정";
        badgeWrap.appendChild(contPill);
      }

      const actions = document.createElement("div");
      actions.className = "row-actions cn-slide-head-actions";

      const reindexSlides = () => {
        deck.slides.forEach((s, i) => {
          s.index = i;
        });
        cnState.activeSlideIndex = Math.max(0, Math.min(deck.slides.length - 1, cnState.activeSlideIndex));
        scheduleDeckAutoSave();
        renderStoryboard();
        void renderPreview();
      };

      const upBtn = document.createElement("button");
      upBtn.type = "button";
      upBtn.className = "btn btn-ghost btn-sm";
      upBtn.textContent = "↑";
      upBtn.title = "앞으로 이동";
      upBtn.disabled = cnState.busy || idx === 0;
      upBtn.onclick = () => {
        if (idx <= 0 || cnState.busy) return;
        const [moved] = deck.slides.splice(idx, 1);
        deck.slides.splice(idx - 1, 0, moved);
        reindexSlides();
      };

      const downBtn = document.createElement("button");
      downBtn.type = "button";
      downBtn.className = "btn btn-ghost btn-sm";
      downBtn.textContent = "↓";
      downBtn.title = "뒤로 이동";
      downBtn.disabled = cnState.busy || idx >= deck.slides.length - 1;
      downBtn.onclick = () => {
        if (idx >= deck.slides.length - 1 || cnState.busy) return;
        const [moved] = deck.slides.splice(idx, 1);
        deck.slides.splice(idx + 1, 0, moved);
        reindexSlides();
      };

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm";
      delBtn.textContent = "삭제";
      delBtn.title = "이 슬라이드 삭제";
      delBtn.disabled = cnState.busy || deck.slides.length <= 1;
      delBtn.onclick = () => {
        if (deck.slides.length <= 1 || cnState.busy) return;
        deck.slides.splice(idx, 1);
        reindexSlides();
      };

      const regenBtn = document.createElement("button");
      regenBtn.type = "button";
      regenBtn.className = "btn btn-secondary btn-sm";
      regenBtn.textContent = slide.image_path ? "이 장 재생성" : "이 장만 생성";
      regenBtn.disabled = cnState.busy;
      regenBtn.onclick = () => regenerateSpecificSlides([slide.index]);
      actions.append(upBtn, downBtn, delBtn, regenBtn);

      head.append(badgeWrap, actions);
      card.appendChild(head);

      const advancedControlsRow = document.createElement("div");
      advancedControlsRow.className = "row-actions";

      const is2Cut = isSplit2CutSlide(slide);
      if (idx > 0 && (isComicDeck || is2Cut)) {
        const isSameScene = slide.scene_continuity === "same_scene";
        const contBtn = document.createElement("button");
        contBtn.type = "button";
        contBtn.className = `btn btn-ghost btn-sm cn-continuity-btn${isSameScene ? " active" : ""}`;
        contBtn.textContent = isSameScene ? "🔗 장면 고정" : "🎬 장면 전환";
        contBtn.title =
          "같은 배경·의상·기본 자세를 유지하고 카메라 구도/표정만 바꿀 때 켜세요 (장면 전환 컷은 꺼두세요).";
        contBtn.disabled = cnState.busy;
        contBtn.onclick = () => {
          if (cnState.busy) return;
          slide.scene_continuity = isSameScene ? "new_scene" : "same_scene";
          renderStoryboard();
        };
        advancedControlsRow.appendChild(contBtn);
      }

      const anchorPinBtn = document.createElement("button");
      anchorPinBtn.type = "button";
      const hasAnchor = Boolean((slide.anchor_label || "").trim());
      anchorPinBtn.className = `btn btn-ghost btn-sm cn-anchor-pin-btn${hasAnchor ? " active" : ""}`;
      anchorPinBtn.textContent = hasAnchor ? "📌 앵커 해제" : "📌 앵커 지정";
      anchorPinBtn.title = "이 장을 후속작 생성 시 자동 참조할 인물/장소 앵커로 등록합니다.";
      anchorPinBtn.disabled = cnState.busy;
      anchorPinBtn.onclick = () => {
        if (cnState.busy) return;
        if ((slide.anchor_label || "").trim()) {
          slide.anchor_label = "";
        } else {
          slide.anchor_label = idx === 0 ? "주인공/화풍" : `${idx + 1}장 인물/장면`;
        }
        renderStoryboard();
      };
      advancedControlsRow.appendChild(anchorPinBtn);

      if (isComicDeck || is2Cut) {
        const layoutSel = document.createElement("select");
        layoutSel.className = "blog-preset-select";
        layoutSel.title = "이 장의 컷 분할 방식";
        layoutSel.disabled = cnState.busy;
        for (const [val, lbl] of [
          ["single", "1컷"],
          ["split_2v", "만화 2컷 분할"],
        ]) {
          const opt = document.createElement("option");
          opt.value = val;
          opt.textContent = lbl;
          layoutSel.appendChild(opt);
        }
        layoutSel.value = isSplit2CutSlide(slide) ? "split_2v" : "single";
        layoutSel.onchange = () => {
          if (layoutSel.value === "split_2v") {
            slide.layout = "split_2v";
            ensureSlidePanels(slide);
          } else {
            slide.layout = "single";
          }
          renderStoryboard();
          void renderPreview();
        };
        advancedControlsRow.appendChild(layoutSel);
      }

      const deckRefs = deck.ref_images || [];
      if (deckRefs.length > 0) {
        const refSel = document.createElement("select");
        refSel.className = "blog-preset-select";
        refSel.title = "이 장에 우선 반영할 첨부 참고 이미지";
        const autoOpt = document.createElement("option");
        autoOpt.value = "";
        autoOpt.textContent = "참고: 자동";
        refSel.appendChild(autoOpt);
        deckRefs.forEach((r, rIdx) => {
          const opt = document.createElement("option");
          opt.value = String(rIdx);
          opt.textContent = `첨부 #${rIdx + 1}${r.label ? ` · ${r.label.slice(0, 10)}` : ""}`;
          refSel.appendChild(opt);
        });
        refSel.value =
          typeof slide.deck_ref_index === "number" && slide.deck_ref_index < deckRefs.length
            ? String(slide.deck_ref_index)
            : "";
        refSel.onchange = () => {
          slide.deck_ref_index = refSel.value === "" ? null : parseInt(refSel.value, 10);
        };
        advancedControlsRow.appendChild(refSel);
      }

      if ((slide.anchor_label || "").trim()) {
        const anchorRow = document.createElement("div");
        anchorRow.className = "cn-anchor-label-row";
        const aLbl = document.createElement("span");
        aLbl.className = "hint";
        aLbl.textContent = "📌 앵커 태그 (후속작 전승 이름):";
        const aIn = document.createElement("input");
        aIn.type = "text";
        aIn.placeholder = "예: 무당(신규인물), 보살(조연), 폐건물(장소)";
        aIn.value = slide.anchor_label || "";
        aIn.oninput = () => {
          slide.anchor_label = aIn.value;
          const badge = badgeWrap.querySelector(".cn-slide-anchor-pill");
          if (badge) {
            badge.textContent = aIn.value.trim() ? `📌 앵커: ${aIn.value.trim()}` : "📌 앵커";
          }
        };
        anchorRow.append(aLbl, aIn);
        card.appendChild(anchorRow);
      }

      const isComicMode = isComicDeck;

      if (is2Cut) {
        const panels = ensureSlidePanels(slide);
        const panelsGrid = document.createElement("div");
        panelsGrid.className = "cn-panels-grid";

        panels.forEach((panel, pIdx) => {
          const box = document.createElement("div");
          box.className = "cn-panel-box";

          const boxHead = document.createElement("div");
          boxHead.className = "cn-panel-box-head";
          const lbl = document.createElement("strong");
          lbl.textContent = pIdx === 0 ? "1번 컷 (1/2)" : "2번 컷 (2/2)";
          const shotTag = document.createElement("span");
          shotTag.className = "hint";
          shotTag.textContent = panel.camera_shot || "";
          boxHead.append(lbl, shotTag);
          box.appendChild(boxHead);

          const pf1 = document.createElement("div");
          pf1.className = "field";
          const pl1 = document.createElement("label");
          pl1.textContent = "컷 요약";
          const pi1 = document.createElement("input");
          pi1.type = "text";
          pi1.value = panel.headline || "";
          pi1.oninput = () => {
            panel.headline = pi1.value;
            if (pIdx === 0) slide.headline = pi1.value;
            if (idx === cnState.activeSlideIndex) void renderPreview();
          };
          pf1.append(pl1, pi1);
          box.appendChild(pf1);

          box.appendChild(
            buildBubbleEditor(panel, 4, (rerender) => {
              if (idx === cnState.activeSlideIndex) void renderPreview();
              if (rerender) renderStoryboard();
            })
          );

          panelsGrid.appendChild(box);
        });

        card.appendChild(panelsGrid);
      } else {
        const fields = document.createElement("div");
        fields.className = isComicMode ? "cn-slide-editor-fields single-col" : "cn-slide-editor-fields";

        const f1 = document.createElement("div");
        f1.className = "field";
        const l1 = document.createElement("label");
        l1.textContent = isComicMode ? "컷 제목 / 상황" : "슬라이드 제목 (이미지 내 디자인 타이포)";
        const i1 = document.createElement("input");
        i1.type = "text";
        i1.value = slide.headline || "";
        i1.oninput = () => {
          slide.headline = i1.value;
          if (idx === cnState.activeSlideIndex) {
            if (els.activeHeadline) els.activeHeadline.value = i1.value;
            void renderPreview();
          }
        };
        f1.append(l1, i1);
        fields.appendChild(f1);

        if (isComicMode) {
          fields.appendChild(
            buildBubbleEditor(slide, 6, (rerender) => {
              syncLegacySpeechBubble(slide);
              if (idx === cnState.activeSlideIndex) {
                if (els.activeBody && document.activeElement !== els.activeBody) {
                  els.activeBody.value = formatBubblesAsMultiline(slide);
                }
                void renderPreview();
              }
              if (rerender) renderStoryboard();
            })
          );
        } else {
          const f2 = document.createElement("div");
          f2.className = "field";
          const l2 = document.createElement("label");
          l2.textContent = "본문 카피 (이미지 내 디자인 타이포)";
          const i2 = document.createElement("input");
          i2.type = "text";
          i2.value = slide.body_text || "";
          i2.oninput = () => {
            slide.body_text = i2.value;
            if (idx === cnState.activeSlideIndex) {
              if (els.activeBody) els.activeBody.value = i2.value;
              void renderPreview();
            }
          };
          f2.append(l2, i2);
          fields.appendChild(f2);
        }

        card.appendChild(fields);
      }

      const details = document.createElement("details");
      details.className = "profile-disclosure";
      const sum = document.createElement("summary");
      sum.textContent = is2Cut
        ? "세부 연출 · 컷 분할 · 영문 프롬프트 설정"
        : "세부 연출 · 구도 · 영문 프롬프트 설정";
      details.appendChild(sum);

      const dBody = document.createElement("div");
      dBody.className = "profile-disclosure-body";
      dBody.appendChild(advancedControlsRow);

      if (is2Cut) {
        const panelStyleIn = document.createElement("input");
        panelStyleIn.type = "text";
        panelStyleIn.placeholder = "만화 컷 분할 형태 (예: diagonal slash / inset closeup overlay / asymmetric 35/65)";
        panelStyleIn.value = slide.panel_style || "";
        panelStyleIn.oninput = () => {
          slide.panel_style = panelStyleIn.value;
        };
        dBody.appendChild(panelStyleIn);

        const panels = ensureSlidePanels(slide);
        panels.forEach((panel, pIdx) => {
          const pLbl = document.createElement("strong");
          pLbl.className = "hint";
          pLbl.textContent = pIdx === 0 ? "1번 컷 (1/2)" : "2번 컷 (2/2)";
          const pShot = document.createElement("input");
          pShot.type = "text";
          pShot.placeholder = "카메라 샷 (영문)";
          pShot.value = panel.camera_shot || "";
          pShot.oninput = () => {
            panel.camera_shot = pShot.value;
            if (pIdx === 0) slide.camera_shot = pShot.value;
          };
          const pVp = document.createElement("textarea");
          pVp.rows = 2;
          pVp.placeholder = "영문 이미지 생성 프롬프트";
          pVp.value = panel.visual_prompt || "";
          pVp.oninput = () => {
            panel.visual_prompt = pVp.value;
            if (pIdx === 0) slide.visual_prompt = pVp.value;
          };
          dBody.append(pLbl, pShot, pVp);
        });
      } else {
        const shotIn = document.createElement("input");
        shotIn.type = "text";
        shotIn.placeholder = "카메라 샷 (영문)";
        shotIn.value = slide.camera_shot || "";
        shotIn.oninput = () => {
          slide.camera_shot = shotIn.value;
        };

        const deltaIn = document.createElement("input");
        deltaIn.type = "text";
        deltaIn.placeholder = "이전 장과의 시각적 변화 (구도·동작·배경 변화)";
        deltaIn.value = slide.delta_from_prev || "";
        deltaIn.oninput = () => {
          slide.delta_from_prev = deltaIn.value;
        };

        const vpIn = document.createElement("textarea");
        vpIn.rows = 2;
        vpIn.placeholder = "영문 이미지 생성 프롬프트";
        vpIn.value = slide.visual_prompt || "";
        vpIn.oninput = () => {
          slide.visual_prompt = vpIn.value;
        };

        dBody.append(shotIn, deltaIn, vpIn);
      }

      details.appendChild(dBody);
      card.appendChild(details);

      els.storyboardList.appendChild(card);
    });

    const addBar = document.createElement("div");
    addBar.className = "cn-storyboard-add-bar";
    const addSlideBtn = document.createElement("button");
    addSlideBtn.type = "button";
    addSlideBtn.className = "btn btn-secondary btn-sm";
    addSlideBtn.textContent = "+ 슬라이드 추가";
    addSlideBtn.disabled = cnState.busy || deck.slides.length >= 16;
    addSlideBtn.onclick = () => {
      if (cnState.busy || deck.slides.length >= 16) return;
      const nextIdx = deck.slides.length;
      deck.slides.push({
        index: nextIdx,
        role: "body",
        layout: "single",
        panel_style: "",
        panels: [],
        headline: "",
        body_text: "",
        speech_bubble: "",
        speech_bubbles: [],
        camera_shot: "Medium shot",
        scene_action: "",
        delta_from_prev: "",
        visual_prompt: "",
        continuity_note: "",
        biz_ref_index: null,
        deck_ref_index: null,
        anchor_label: "",
        scene_continuity: "new_scene",
        image_path: null,
        provider: null,
        model: null,
        generation_mode: null,
        qc_status: null,
        qc_note: null,
      });
      scheduleDeckAutoSave();
      renderStoryboard();
      void renderPreview();
    };
    addBar.appendChild(addSlideBtn);
    els.storyboardList.appendChild(addBar);
  }

  function renderQcDashboard() {
    const deck = cnState.deck;
    if (!deck) return;
    const rep = deck.consistency;
    if (!rep) {
      if (els.qcOverall) {
        els.qcOverall.className = "pill pill-neutral";
        els.qcOverall.textContent = "검수 대기";
      }
      if (els.qcStyle) els.qcStyle.textContent = "화풍 -";
      if (els.qcContinuity) els.qcContinuity.textContent = "연속성 -";
      if (els.qcProgression) els.qcProgression.textContent = "전개·구도차별 -";
      if (els.qcReadability) els.qcReadability.textContent = "가독성 -";
      if (els.qcSummary) {
        els.qcSummary.textContent = "이미지 생성 후 '전체 일관성 검수'로 썸네일 반복 여부와 화풍 통일성을 점검합니다.";
      }
      if (els.qcSlidePills) els.qcSlidePills.innerHTML = "";
      els.fixFlaggedBtn?.classList.add("hidden");
      return;
    }

    if (els.qcOverall) {
      els.qcOverall.className = `pill ${rep.overall_score >= 80 ? "pill-ok" : rep.overall_score >= 60 ? "pill-warn" : "pill-err"}`;
      els.qcOverall.textContent = `종합 ${rep.overall_score}점`;
    }
    if (els.qcStyle) els.qcStyle.textContent = `화풍 ${rep.style_score}점`;
    if (els.qcContinuity) els.qcContinuity.textContent = `연속성 ${rep.continuity_score}점`;
    if (els.qcProgression) els.qcProgression.textContent = `전개·구도차별 ${rep.progression_score}점`;
    if (els.qcReadability) els.qcReadability.textContent = `가독성 ${rep.readability_score}점`;
    if (els.qcSummary) els.qcSummary.textContent = rep.summary || "";

    const flagged = (rep.slide_reviews || []).filter((r) => r.status !== "pass");
    els.fixFlaggedBtn?.classList.toggle("hidden", flagged.length === 0);

    if (els.qcSlidePills) {
      els.qcSlidePills.innerHTML = "";
      for (const rev of rep.slide_reviews || []) {
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = `pill pill-btn ${rev.status === "pass" ? "pill-ok" : rev.status === "warn" ? "pill-warn" : "pill-err"}`;
        chip.textContent = `${rev.index + 1}장 ${rev.status === "pass" ? "통과" : rev.status === "warn" ? "보완" : "재생성 권장"}`;
        chip.title = rev.issue || "";
        chip.onclick = () => {
          cnState.activeSlideIndex = rev.index;
          void renderPreview();
        };
        els.qcSlidePills.appendChild(chip);
      }
    }
  }

  function syncUnifiedEditButton() {
    if (!els.applyEditBtn) return;
    const hasPrompt = Boolean((els.editSlidePrompt?.value || "").trim());
    els.applyEditBtn.textContent = hasPrompt ? "수정 지시 반영해 재생성" : "이 장 다시 생성";
    els.applyEditBtn.className = `btn ${hasPrompt ? "btn-primary" : "btn-secondary"} btn-sm`;
  }

  async function renderPreview() {
    const deck = cnState.deck;
    if (!deck || !els.previewSection) return;
    const hasSlides = deck.slides && deck.slides.length > 0;
    syncStepNav();
    if (!hasSlides) return;

    cnState.activeSlideIndex = Math.max(0, Math.min(deck.slides.length - 1, cnState.activeSlideIndex));
    const activeSlide = deck.slides[cnState.activeSlideIndex];

    const isGrid = cnState.viewMode === "grid";
    els.viewCarouselBtn?.classList.toggle("active", !isGrid);
    els.viewGridBtn?.classList.toggle("active", isGrid);
    els.carouselStage?.classList.toggle("hidden", isGrid);
    els.gridStage?.classList.toggle("hidden", !isGrid);

    renderQcDashboard();
    renderSnsPublishUi();

    if (!isGrid) {
      await renderSlideToCanvas(els.activeCanvas, activeSlide, cnState.activeSlideIndex, deck);

      if (els.carouselDots) {
        els.carouselDots.innerHTML = "";
        deck.slides.forEach((_, idx) => {
          const dot = document.createElement("button");
          dot.type = "button";
          dot.className = `cn-dot${idx === cnState.activeSlideIndex ? " active" : ""}`;
          dot.setAttribute("aria-label", `${idx + 1}번 슬라이드`);
          dot.onclick = () => {
            cnState.activeSlideIndex = idx;
            void renderPreview();
          };
          els.carouselDots.appendChild(dot);
        });
      }

      if (els.activeSlideMeta) {
        const rev = deck.consistency?.slide_reviews?.find((r) => r.index === activeSlide.index);
        const qcMsg = rev?.issue ? ` · 검수: ${rev.issue}` : "";
        els.activeSlideMeta.textContent = `${cnState.activeSlideIndex + 1} / ${deck.slides.length} · ${getRoleLabel(activeSlide.role, deck.mode_id)}${qcMsg}`;
      }
      if (els.activeHeadline) els.activeHeadline.value = activeSlide.headline || "";
      if (els.activeBody && document.activeElement !== els.activeBody) {
        if (isComicModeDeck(deck)) {
          const val = formatBubblesAsMultiline(activeSlide);
          els.activeBody.value = val;
          els.activeBody.rows = Math.min(5, Math.max(2, val ? val.split("\n").length : 2));
        } else {
          els.activeBody.value = activeSlide.body_text || "";
          els.activeBody.rows = 2;
        }
      }
      if (els.prevSlideBtn) els.prevSlideBtn.disabled = cnState.activeSlideIndex === 0;
      if (els.nextSlideBtn) els.nextSlideBtn.disabled = cnState.activeSlideIndex >= deck.slides.length - 1;
      if (els.editTargetLabel) {
        els.editTargetLabel.textContent = `${cnState.activeSlideIndex + 1}번 장면 (${getRoleLabel(activeSlide.role, deck.mode_id)}) 이미지 수정 · 재생성`;
      }
      if (els.editFromCurrent) {
        const hasImg = Boolean(activeSlide.image_path);
        els.editFromCurrent.disabled = !hasImg;
        if (!hasImg) els.editFromCurrent.checked = false;
        else if (!els.editSlidePrompt?.value.trim()) els.editFromCurrent.checked = true;
      }
      syncUnifiedEditButton();
    } else if (els.gridStage) {
      els.gridStage.innerHTML = "";
      for (let i = 0; i < deck.slides.length; i++) {
        const s = deck.slides[i];
        const tile = document.createElement("div");
        tile.className = `cn-grid-tile${i === cnState.activeSlideIndex ? " active" : ""}`;
        tile.onclick = () => {
          cnState.activeSlideIndex = i;
          cnState.viewMode = "carousel";
          void renderPreview();
        };

        const c = document.createElement("canvas");
        tile.appendChild(c);

        const foot = document.createElement("div");
        foot.className = "cn-grid-tile-foot";
        const lbl = document.createElement("strong");
        lbl.textContent = `${i + 1}장 · ${getRoleLabel(s.role, deck.mode_id)}`;

        const tileActs = document.createElement("div");
        tileActs.className = "cn-grid-tile-actions";

        const rev = deck.consistency?.slide_reviews?.find((r) => r.index === s.index);
        const pill = document.createElement("span");
        pill.className = `pill ${
          !rev ? "pill-neutral" : rev.status === "pass" ? "pill-ok" : rev.status === "warn" ? "pill-warn" : "pill-err"
        }`;
        pill.textContent = !rev
          ? s.image_path
            ? "완료"
            : "대기"
          : rev.status === "pass"
            ? "통과"
            : rev.status === "fail"
              ? "재생성 권장"
              : "보완";

        const editBtn = document.createElement("button");
        editBtn.type = "button";
        editBtn.className = "btn btn-ghost btn-sm";
        editBtn.textContent = "수정";
        editBtn.onclick = (e) => {
          e.stopPropagation();
          cnState.activeSlideIndex = i;
          cnState.viewMode = "carousel";
          void renderPreview().then(() => {
            els.editSlidePrompt?.focus();
            els.editSlidePrompt?.scrollIntoView({ behavior: "smooth", block: "center" });
          });
        };

        tileActs.append(pill, editBtn);
        foot.append(lbl, tileActs);
        tile.appendChild(foot);
        els.gridStage.appendChild(tile);
        void renderSlideToCanvas(c, s, i, deck);
      }
    }
  }

  function getDeckModeName(deck) {
    if (!deck?.mode_id) return "";
    return cnState.config.modes.find((m) => m.id === deck.mode_id)?.name || deck.mode_id;
  }

  function getDeckBusinessName(deck) {
    if (!deck?.business_id) return "";
    return (sharedState.businesses || []).find((b) => b.id === deck.business_id)?.name || "";
  }

  function getDeckTagItems(deck) {
    const modeName = getDeckModeName(deck);
    const bizName = getDeckBusinessName(deck);
    const tags = [];
    if (modeName) {
      tags.push({ text: modeName, variant: "mode", title: `컨셉: ${modeName}` });
    }
    if (bizName) {
      tags.push({ text: bizName, variant: "biz", title: `업체: ${bizName}` });
    }
    return tags;
  }

  function buildDeckItemElement(deck, { isSeriesPart }) {
    const prog = cnState.deckProgress.get(deck.id);
    const slideCount = deck.slides?.length || 0;
    const cutCount = getDeckCutCount(deck);
    const cutText = cutCount > slideCount ? ` (${cutCount}컷)` : "";
    const qcText = deck.consistency ? ` · QC ${deck.consistency.overall_score}점` : "";

    const sequelBtn = document.createElement("button");
    sequelBtn.type = "button";
    sequelBtn.className = "btn btn-ghost btn-sm cn-sequel-btn";
    sequelBtn.textContent = "+후속";
    sequelBtn.title = "이 작업의 앵커·인물 설정을 이어받아 다음 화 후속작 생성";
    sequelBtn.disabled = cnState.busy;
    sequelBtn.onclick = (e) => {
      e.stopPropagation();
      if (cnState.busy) return;
      void startSequelFromDeck(deck);
    };

    return createSidebarTaskItem({
      title: deck.title || deck.topic || "제목 없음",
      prefix: isSeriesPart ? `${deck.part_number}화` : "",
      active: cnState.deck?.id === deck.id,
      extraClasses: isSeriesPart ? ["is-series"] : [],
      dataset: { deckId: deck.id },
      tags: getDeckTagItems(deck),
      meta: `${slideCount}장${cutText}${qcText}`,
      bottomRight: deck.updated_at ? formatShortTimestamp(deck.updated_at) : "",
      progress: prog || null,
      extraActions: [sequelBtn],
      onSelect: () => selectDeck(deck.id),
      deleteConfig: {
        isConfirming: cnState.confirmDeleteDeckId === deck.id,
        disabled: cnState.busy,
        title: "카드뉴스 삭제",
        ariaLabel: `${deck.title || deck.topic || "카드뉴스"} 삭제`,
        onRequestConfirm: () => {
          cnState.confirmDeleteDeckId = deck.id;
          clearTimeout(cnState.confirmDeleteDeckTimer);
          cnState.confirmDeleteDeckTimer = setTimeout(() => {
            cnState.confirmDeleteDeckId = null;
            renderDecksSidebar();
          }, 3000);
          renderDecksSidebar();
        },
        onConfirmDelete: async () => {
          clearTimeout(cnState.confirmDeleteDeckTimer);
          cnState.confirmDeleteDeckId = null;
          try {
            const rest = await invoke("delete_cardnews_deck", { id: deck.id });
            cnState.decks = Array.isArray(rest) ? rest : [];
            if (cnState.deck?.id === deck.id) {
              startNewDeck();
            } else {
              renderDecksSidebar();
            }
            showToast?.("카드뉴스를 삭제했습니다.");
          } catch (err) {
            showCardNewsError(err, "카드뉴스 삭제 실패");
          }
        },
      },
    });
  }

  function renderDecksSidebar() {
    if (!els.decksList || !els.decksCount) return;
    els.decksCount.textContent = String(cnState.decks.length);
    const query = (els.deckSearchInput?.value || "").trim().toLowerCase();
    const filtered = query
      ? cnState.decks.filter(
          (d) =>
            cnState.deckProgress.has(d.id) ||
            (d.title || "").toLowerCase().includes(query) ||
            (d.topic || "").toLowerCase().includes(query) ||
            (d.series_title || "").toLowerCase().includes(query) ||
            getDeckModeName(d).toLowerCase().includes(query) ||
            getDeckBusinessName(d).toLowerCase().includes(query)
        )
      : cnState.decks;

    if (filtered.length === 0) {
      renderSidebarEmptyState(
        els.decksList,
        query
          ? "검색어와 일치하는 카드뉴스가 없습니다."
          : "아직 제작한 카드뉴스가 없습니다.\n주제를 입력하고 스토리보드를 기획하면 여기에 보관됩니다."
      );
      return;
    }

    els.decksList.innerHTML = "";

    const groups = [];
    const seriesMap = new Map();
    for (const d of filtered) {
      if (d.series_id) {
        let g = seriesMap.get(d.series_id);
        if (!g) {
          g = { seriesId: d.series_id, sortAt: 0, items: [] };
          seriesMap.set(d.series_id, g);
          groups.push(g);
        }
        g.items.push(d);
        g.sortAt = Math.max(g.sortAt, Number(d.updated_at) || 0);
      } else {
        groups.push({ seriesId: null, sortAt: Number(d.updated_at) || 0, items: [d] });
      }
    }
    groups.sort((a, b) => {
      const aActive = a.items.some((d) => cnState.deckProgress.has(d.id)) ? 1 : 0;
      const bActive = b.items.some((d) => cnState.deckProgress.has(d.id)) ? 1 : 0;
      if (aActive !== bActive) return bActive - aActive;
      return b.sortAt - a.sortAt;
    });

    for (const g of groups) {
      if (g.items.length > 1) {
        g.items.sort((a, b) => (a.part_number || 0) - (b.part_number || 0));
      }

      if (g.seriesId && g.items.length > 1) {
        const isCollapsed = !query && cnState.collapsedSeries.has(g.seriesId);
        const seriesTitle =
          g.items.find((d) => (d.series_title || "").trim())?.series_title?.trim() ||
          String(g.items[0]?.title || g.items[0]?.topic || "연재 시리즈")
            .replace(/\s*[—\-·]\s*\d+[부화].*$/, "")
            .trim() ||
          "연재 시리즈";
        const hasActiveChild = g.items.some((d) => d.id === cnState.deck?.id);
        const activeProgDeck = g.items.find((d) => cnState.deckProgress.has(d.id));
        const activeProg = activeProgDeck ? cnState.deckProgress.get(activeProgDeck.id) : null;

        const groupWrap = document.createElement("div");
        groupWrap.className = `cn-series-group${isCollapsed ? " is-collapsed" : ""}`;

        const hdr = document.createElement("button");
        hdr.type = "button";
        hdr.dataset.seriesId = g.seriesId;
        hdr.className = `cn-series-group-header${isCollapsed && hasActiveChild ? " has-active" : ""}${isCollapsed && activeProg ? " is-generating" : ""}`;
        hdr.setAttribute("aria-expanded", String(!isCollapsed));
        hdr.title = isCollapsed ? "클릭하여 시리즈 펼치기" : "클릭하여 시리즈 접기";

        const row = document.createElement("div");
        row.className = "cn-series-group-row";

        const chevron = document.createElement("span");
        chevron.className = "cn-series-group-chevron";
        chevron.textContent = "▾";
        chevron.setAttribute("aria-hidden", "true");

        const titleEl = document.createElement("span");
        titleEl.className = "cn-series-group-title";
        titleEl.textContent = seriesTitle;

        const countEl = document.createElement("span");
        countEl.className = "cn-series-group-count";
        countEl.textContent = `${g.items.length}화`;

        row.append(chevron, titleEl, countEl);
        hdr.appendChild(row);
        const repDeck = g.items.find((d) => d.business_id) || g.items[0];
        const hdrTags = createSidebarTagList(getDeckTagItems(repDeck));
        if (hdrTags) hdr.appendChild(hdrTags);
        if (isCollapsed && activeProg) {
          hdr.appendChild(createSidebarProgressBar(activeProg, "is-compact"));
        }

        hdr.onclick = () => {
          if (cnState.collapsedSeries.has(g.seriesId)) {
            cnState.collapsedSeries.delete(g.seriesId);
          } else {
            cnState.collapsedSeries.add(g.seriesId);
          }
          persistCollapsedSeries();
          renderDecksSidebar();
        };

        const itemsBox = document.createElement("div");
        itemsBox.className = `cn-series-group-items${isCollapsed ? " hidden" : ""}`;
        for (const deck of g.items) {
          const isSeriesPart = Boolean(deck.part_number && (deck.total_parts || deck.series_id));
          itemsBox.appendChild(
            buildDeckItemElement(deck, { isSeriesPart, isSequelEpisode: true })
          );
        }

        groupWrap.append(hdr, itemsBox);
        els.decksList.appendChild(groupWrap);
      } else {
        for (const deck of g.items) {
          const isSeriesPart = Boolean(deck.part_number && (deck.total_parts || deck.series_id));
          const isSequelEpisode = Boolean(deck.parent_deck_id || deck.sequel_recap);
          els.decksList.appendChild(
            buildDeckItemElement(deck, { isSeriesPart, isSequelEpisode })
          );
        }
      }
    }
  }

  function startNewDeck() {
    cnState.deck = createEmptyDeck();
    cnState.activeSlideIndex = 0;
    cnState.activeStep = "setup";
    clearCnAlert();
    syncControlsFromDeck();
    renderModePills();
    renderStoryboard();
    void renderPreview();
    syncProgressUiForCurrentDeck();
    setBusy(cnState.busy);
    renderDecksSidebar();
    syncStepNav();
    els.topicInput?.focus();
  }

  // ---------- Pipelines: Plan / Generate / QC / Save / Export ----------

  function scheduleDeckAutoSave() {
    if (!cnState.deck || isViewingBusyDeck()) return;
    if (els.autosaveBadge) els.autosaveBadge.textContent = "저장 대기...";
    clearTimeout(cnState.autosaveTimer);
    cnState.autosaveTimer = setTimeout(async () => {
      if (!cnState.deck || isViewingBusyDeck()) return;
      try {
        if (els.autosaveBadge) els.autosaveBadge.textContent = "저장 중...";
        await saveDeckQuietly();
        if (els.autosaveBadge) els.autosaveBadge.textContent = "자동 저장됨";
      } catch (_) {
        if (els.autosaveBadge) els.autosaveBadge.textContent = "저장 실패";
      }
    }, 1200);
  }

  async function saveSpecificDeckQuietly(deckToSave) {
    if (!deckToSave) return null;
    if (cnState.deck?.id === deckToSave.id) {
      readControlsIntoDeck();
      deckToSave = cnState.deck;
    }
    const saved = await invoke("upsert_cardnews_deck", { deck: deckToSave });
    if (cnState.deck?.id === saved.id) {
      cnState.deck = saved;
    }
    const idx = cnState.decks.findIndex((d) => d.id === saved.id);
    if (idx >= 0) {
      cnState.decks[idx] = saved;
    } else {
      cnState.decks.unshift(saved);
    }
    renderDecksSidebar();
    return saved;
  }

  async function saveDeckQuietly() {
    readControlsIntoDeck();
    if (!cnState.deck) return null;
    return saveSpecificDeckQuietly(cnState.deck);
  }

  async function runPlanStep() {
    if (cnState.busy) return;
    readControlsIntoDeck();
    clearCnAlert();
    if (!cnState.deck.topic) {
      getMotion().springShake(els.topicInput);
      els.topicInput?.focus();
      showCnAlert("주제를 입력해 주세요", "카드뉴스 주제나 인스타툰 스토리를 먼저 입력해 주세요.");
      return;
    }

    const jobDeck = cnState.deck;
    const jobDeckId = jobDeck.id;
    upsertDeckInMemory(jobDeck);
    cnState.cancelRequested = false;
    cnState.busyDeckId = jobDeckId;
    setBusy(true);
    setDeckProgress(jobDeckId, {
      pct: 12,
      stageText: "1단계 · AI 스토리보드 & 비주얼 바이블 기획 중...",
      shortText: "스토리보드 기획 중...",
      kind: "plan",
    });

    try {
      const { ctx } = buildBusinessPayload(jobDeck.business_id);
      const slideCount = parseInt(els.slideCountSelect?.value || "6", 10) || 6;
      const deckRefs = (jobDeck.ref_images || []).map((img, index) => ({
        index,
        label: img.label || `참고 이미지 ${index + 1}`,
      }));

      let partContext = null;
      const isContinuation = Boolean(
        jobDeck.parent_deck_id ||
          jobDeck.sequel_recap ||
          (jobDeck.series_id && Number(jobDeck.part_number) > 1)
      );
      if (isContinuation || (jobDeck.series_id && jobDeck.part_number)) {
        const prevDeck = findImmediatePreviousEpisode(jobDeck);
        const prevLast = prevDeck?.slides?.[prevDeck.slides.length - 1];
        const prevEnding = prevLast
          ? `${prevLast.headline || ""} ${prevLast.speech_bubble || prevLast.scene_action || ""}`.trim()
          : "";
        const sb = jobDeck.style_bible || {};
        const hasBible = Boolean(sb.art_style || sb.character_sheet || sb.color_palette);
        const epNum = jobDeck.part_number || 2;
        partContext = {
          part_number: epNum,
          total_parts: jobDeck.total_parts || epNum,
          is_sequel: isContinuation,
          part_title: jobDeck.series_title
            ? `${jobDeck.series_title} ${epNum}화`
            : `${epNum}화`,
          part_summary: jobDeck.topic,
          prev_part_ending: prevEnding,
          prev_story_recap: jobDeck.sequel_recap || "",
          next_part_hook: "",
          shared_style_bible: hasBible ? sb : null,
        };
      }

      const plan = await invoke("plan_cardnews_deck", {
        req: {
          topic: jobDeck.topic,
          mode_id: jobDeck.mode_id,
          spec_id: jobDeck.spec_id,
          slide_count: slideCount,
          layout_mode: jobDeck.layout_mode || "single",
          enrich_story: jobDeck.enrich_story !== false,
          model: typeof getTextModel === "function" ? getTextModel() : null,
          business_context: ctx,
          deck_ref_images: deckRefs,
          extra_instructions: null,
          part_context: partContext,
          quality_directives: getActiveSnsQualityDirectives(),
        },
      });

      if (cnState.cancelRequested) {
        if (cnState.deck?.id === jobDeckId) {
          setStatus("작업 중단됨");
          setProgress(0, "", false);
        }
        return;
      }

      if (isContinuation && jobDeck.series_title) {
        const epNum = jobDeck.part_number || 2;
        jobDeck.title = plan.title?.includes(`${epNum}화`)
          ? plan.title
          : `${jobDeck.series_title} ${epNum}화 · ${plan.title}`;
      } else {
        jobDeck.title = plan.title;
      }
      jobDeck.style_bible = plan.style_bible;
      jobDeck.slides = plan.slides;
      jobDeck.caption = plan.caption;
      jobDeck.hashtags = plan.hashtags;
      jobDeck.consistency = null;
      jobDeck.story_fit = plan.story_fit || null;
      upsertDeckInMemory(jobDeck);

      const viewingJobDeck = cnState.deck?.id === jobDeckId;
      if (viewingJobDeck) {
        cnState.deck = jobDeck;
        cnState.activeSlideIndex = 0;
        cnState.activeStep = "storyboard";
        syncControlsFromDeck();
        renderStoryboard();
        await renderPreview();
        renderSeriesBar();
        syncStepNav();
      }
      await saveSpecificDeckQuietly(jobDeck);

      const fitStatus = plan.story_fit?.status || "ok";
      const taggedAnchors = (plan.slides || []).filter((s) => (s.anchor_label || "").trim()).length;
      const anchorHint = taggedAnchors > 0 ? ` (신규 앵커 ${taggedAnchors}개 자동 태깅됨)` : "";
      if (cnState.deck?.id === jobDeckId) {
        if (fitStatus === "split_cuts" || fitStatus === "split_parts") {
          setProgress(
            100,
            "스토리 분량이 많아 아래 안내 배너를 확인해 주세요 (2컷 분할 또는 1화·2화... 연재 분할 권장).",
            true
          );
          setStatus(`스토리 분량 경고 확인 필요${anchorHint}`);
          els.storyFitBanner?.scrollIntoView({ behavior: "smooth", block: "center" });
        } else {
          setProgress(100, `스토리보드 기획 완료!${anchorHint} 문구와 구도를 확인한 뒤 이미지를 생성하세요.`, true);
          setStatus(`스토리보드 준비 완료${anchorHint}`);
        }
      } else {
        showToast?.(`"${plan.title || "카드뉴스"}" 스토리보드 기획이 완료되었습니다.`);
      }
      appendLog(`카드뉴스 스토리보드 기획 완료: "${plan.title}" (${plan.slides.length}장)`);
      notifyCompletionIfUnfocused(
        "BlogPoster — 카드뉴스 기획 완료",
        `"${jobDeck.title || plan.title}" (${plan.slides.length}장)`
      );
    } catch (err) {
      const msg = String(err);
      if (cnState.deck?.id === jobDeckId) {
        if (msg.includes("CANCELLED|")) {
          setStatus("중단됨");
        } else {
          showCardNewsError(err, "카드뉴스 스토리보드 기획 실패");
          setStatus("기획 실패", true);
        }
        setProgress(0, "", false);
      } else if (!msg.includes("CANCELLED|")) {
        showCardNewsError(err, "카드뉴스 스토리보드 기획 실패");
      }
    } finally {
      clearDeckProgress(jobDeckId);
      cnState.busyDeckId = null;
      setBusy(false);
      if (cnState.deck?.id === jobDeckId) {
        renderStoryboard();
      } else {
        syncProgressUiForCurrentDeck();
      }
    }
  }

  async function runSplitSeries() {
    if (cnState.busy) return;
    readControlsIntoDeck();
    clearCnAlert();
    if (!cnState.deck?.topic) {
      getMotion().springShake(els.topicInput);
      els.topicInput?.focus();
      showCnAlert("주제를 입력해 주세요", "시리즈로 나눌 주제나 스토리를 먼저 입력해 주세요.");
      return;
    }

    const prevDeckId = cnState.deck.id;
    const prevHasImages = (cnState.deck.slides || []).some((s) => Boolean(s.image_path));
    const prevWasSeries = Boolean(cnState.deck.series_id);
    const isContinuationSplit = Boolean(
      cnState.deck.parent_deck_id ||
        cnState.deck.sequel_recap ||
        (cnState.deck.series_id && Number(cnState.deck.part_number) > 1)
    );
    const startPartNumber = isContinuationSplit ? Number(cnState.deck.part_number) || 2 : 1;
    const origSeriesId = isContinuationSplit ? cnState.deck.series_id || null : null;
    const origSeriesTitle = isContinuationSplit ? cnState.deck.series_title || null : null;
    const origParentDeckId = isContinuationSplit ? cnState.deck.parent_deck_id || null : null;
    const origSequelRecap = isContinuationSplit ? cnState.deck.sequel_recap || "" : "";

    let prevPartEnding = "";
    if (isContinuationSplit) {
      const prevDeck = findImmediatePreviousEpisode(cnState.deck);
      const prevLast = prevDeck?.slides?.[prevDeck.slides.length - 1];
      if (prevLast) {
        prevPartEnding = `${prevLast.headline || ""} ${prevLast.speech_bubble || prevLast.scene_action || ""}`.trim();
      }
    }
    const sb = cnState.deck.style_bible || {};
    const sharedStyleBible =
      isContinuationSplit && (sb.art_style || sb.character_sheet || sb.color_palette)
        ? { ...sb }
        : null;

    const snapshot = {
      topic: cnState.deck.topic,
      mode_id: cnState.deck.mode_id,
      spec_id: cnState.deck.spec_id,
      text_mode: "ai_render",
      ref_strategy: cnState.deck.ref_strategy || "anchor_lock",
      overlay_theme: cnState.deck.overlay_theme || "editorial",
      layout_mode: cnState.deck.layout_mode || "single",
      enrich_story: cnState.deck.enrich_story !== false,
      business_id: cnState.deck.business_id || null,
      ref_images: Array.isArray(cnState.deck.ref_images) ? [...cnState.deck.ref_images] : [],
    };
    const slidesPerPart = parseInt(els.slideCountSelect?.value || "6", 10) || 6;
    const chosenParts = parseInt(els.fitPartsSelect?.value || "", 10);
    const recParts = Math.min(6, Math.max(2, Number(cnState.deck.story_fit?.recommended_parts) || 2));
    const partCount = Number.isFinite(chosenParts) && chosenParts >= 2 ? chosenParts : recParts;

    const splitStageText = isContinuationSplit
      ? `긴 후속 스토리를 ${startPartNumber}화~${startPartNumber + partCount - 1}화로 분할 기획 중...`
      : `긴 스토리를 1화~${partCount}화 연재 시리즈로 분할 기획 중...`;
    upsertDeckInMemory(cnState.deck);
    cnState.cancelRequested = false;
    cnState.busyDeckId = prevDeckId;
    setBusy(true);
    setDeckProgress(prevDeckId, {
      pct: 10,
      stageText: splitStageText,
      shortText: "시리즈 분할 기획 중...",
      kind: "plan",
    });

    try {
      const { ctx } = buildBusinessPayload(snapshot.business_id);
      const deckRefs = snapshot.ref_images.map((img, index) => ({
        index,
        label: img.label || `참고 이미지 ${index + 1}`,
      }));

      const res = await invoke("split_cardnews_series", {
        req: {
          topic: snapshot.topic,
          mode_id: snapshot.mode_id,
          spec_id: snapshot.spec_id,
          slides_per_part: slidesPerPart,
          layout_mode: snapshot.layout_mode,
          enrich_story: snapshot.enrich_story,
          part_count: partCount,
          model: typeof getTextModel === "function" ? getTextModel() : null,
          business_context: ctx,
          deck_ref_images: deckRefs,
          start_part_number: startPartNumber,
          existing_series_id: origSeriesId,
          existing_series_title: origSeriesTitle,
          is_sequel: isContinuationSplit,
          prev_part_ending: prevPartEnding || null,
          prev_story_recap: origSequelRecap || null,
          shared_style_bible: sharedStyleBible,
          quality_directives: getActiveSnsQualityDirectives(),
        },
      });

      if (cnState.cancelRequested) {
        setStatus("작업 중단됨");
        setProgress(0, "", false);
        return;
      }

      const reuseDraftId = !prevHasImages && Boolean(prevDeckId) && (isContinuationSplit || !prevWasSeries);
      const baseTs = Date.now();
      const createdDecks = [];
      let chainParentId = origParentDeckId;
      let runningRecap = origSequelRecap;
      const splitPartsList = res.parts || [];

      for (let pIdx = 0; pIdx < splitPartsList.length; pIdx++) {
        const part = splitPartsList[pIdx];
        const isFirstSplitPart = pIdx === 0;
        const deckId = reuseDraftId && isFirstSplitPart ? prevDeckId : `cn_${baseTs}_p${part.part_number}`;

        let partRefs = snapshot.ref_images;
        if (!isFirstSplitPart && snapshot.ref_images.length > 0) {
          try {
            const imported = await invoke("import_cardnews_ref_images", {
              deckId,
              paths: snapshot.ref_images.map((r) => r.path),
            });
            if (Array.isArray(imported) && imported.length > 0) {
              partRefs = imported.map((item, rIdx) => ({
                ...item,
                label: snapshot.ref_images[rIdx]?.label || item.label,
              }));
            }
          } catch (impErr) {
            console.warn("분할 화 앵커 이미지 복사 일부 실패:", impErr);
          }
        }

        const cleanPartSub = String(part.part_title || "")
          .replace(/^\d+[부화]\s*[·\-—:]?\s*/, "")
          .trim();
        const partTitleText = cleanPartSub
          ? `${res.series_title} ${part.part_number}화 · ${cleanPartSub}`
          : `${res.series_title} ${part.part_number}화`;

        const partDeck = {
          id: deckId,
          title: partTitleText,
          topic: part.part_summary || snapshot.topic,
          mode_id: snapshot.mode_id,
          spec_id: snapshot.spec_id,
          text_mode: snapshot.text_mode,
          ref_strategy: snapshot.ref_strategy,
          overlay_theme: snapshot.overlay_theme,
          layout_mode: snapshot.layout_mode,
          enrich_story: snapshot.enrich_story,
          business_id: snapshot.business_id,
          ref_images: partRefs,
          style_bible: part.plan?.style_bible || res.style_bible,
          slides: part.plan?.slides || [],
          caption: part.plan?.caption || "",
          hashtags: part.plan?.hashtags || [],
          consistency: null,
          story_fit: part.plan?.story_fit || null,
          series_id: res.series_id,
          series_title: res.series_title,
          part_number: part.part_number,
          total_parts: part.total_parts,
          parent_deck_id: chainParentId,
          sequel_recap: runningRecap,
          created_at: baseTs + pIdx,
          updated_at: baseTs + pIdx,
        };
        const saved = await invoke("upsert_cardnews_deck", { deck: partDeck });
        createdDecks.push(saved);

        chainParentId = saved.id;
        const epRecap = buildEpisodeRecap(saved);
        if (epRecap) {
          runningRecap = `${runningRecap ? `${runningRecap}\n` : ""}${epRecap}`.slice(-2200);
        }
      }

      cnState.collapsedSeries.delete(res.series_id);
      persistCollapsedSeries();
      const refreshed = await invoke("load_cardnews_decks");
      cnState.decks = Array.isArray(refreshed) ? refreshed : createdDecks;
      cnState.deck = JSON.parse(JSON.stringify(createdDecks[0] || createEmptyDeck()));
      cnState.activeSlideIndex = 0;
      cnState.activeStep = (cnState.deck?.slides?.length || 0) > 0 ? "storyboard" : "setup";

      syncControlsFromDeck();
      renderStoryboard();
      await renderPreview();
      renderDecksSidebar();
      syncStepNav();

      if (isContinuationSplit && createdDecks.length > 0) {
        const endEp = startPartNumber + createdDecks.length - 1;
        setProgress(
          100,
          `${startPartNumber}화~${endEp}화 (${createdDecks.length}개)가 기존 시리즈에 이어 생성되었습니다! ${startPartNumber}화부터 확인하세요.`,
          true
        );
        setStatus(`${startPartNumber}화~${endEp}화 분할 완료`);
      } else {
        setProgress(
          100,
          `총 ${createdDecks.length}화 연재 시리즈가 좌측 보관함에 생성되었습니다! 1화부터 이미지를 생성하면 2화부터 앵커가 자동 계승됩니다.`,
          true
        );
        setStatus(`${createdDecks.length}화 시리즈 분할 완료`);
      }
      appendLog(`시리즈 분할 완료: "${res.series_title}" (${createdDecks.length}화)`);
      notifyCompletionIfUnfocused(
        "BlogPoster — 시리즈 분할 완료",
        `"${res.series_title}" (${createdDecks.length}화)`
      );
    } catch (err) {
      const msg = String(err);
      if (msg.includes("CANCELLED|")) {
        setStatus("중단됨");
      } else {
        showCardNewsError(err, "시리즈 분할 기획 실패");
        setStatus("시리즈 분할 실패", true);
      }
      setProgress(0, "", false);
    } finally {
      clearDeckProgress(prevDeckId);
      cnState.busyDeckId = null;
      setBusy(false);
    }
  }

  async function runGenerateAndQc({ targetIndices = [], fixHints = {}, editFromCurrent = false, runQc = true } = {}) {
    if (cnState.busy) return;
    readControlsIntoDeck();
    clearCnAlert();

    if (!cnState.deck?.slides?.length) {
      showCnAlert("스토리보드가 필요합니다", "먼저 '스토리보드 기획하기'로 스토리보드를 생성해 주세요.");
      return;
    }

    const jobDeck = cnState.deck;
    const jobDeckId = jobDeck.id;
    upsertDeckInMemory(jobDeck);
    cnState.cancelRequested = false;
    cnState.busyDeckId = jobDeckId;
    setBusy(true);
    const total = targetIndices.length > 0 ? targetIndices.length : jobDeck.slides.length;
    setDeckProgress(jobDeckId, {
      pct: 8,
      completed: 0,
      total,
      stageText: `이미지 일관성 연쇄 생성 준비 중 (${total}장)...`,
      shortText: `생성 준비 (0/${total})`,
      kind: "generate",
    });

    try {
      const { refPaths } = buildBusinessPayload(jobDeck.business_id);
      let extraFallbackPaths = [];
      if (jobDeck.parent_deck_id || (jobDeck.series_id && Number(jobDeck.part_number) > 1)) {
        const synced = await syncDeckRollingAnchors(jobDeck);
        extraFallbackPaths = synced.fallbackPaths || [];
        if (synced.importedCount > 0) {
          upsertDeckInMemory(jobDeck);
          if (cnState.deck?.id === jobDeckId) {
            cnState.deck.ref_images = [...(jobDeck.ref_images || [])];
            cnState.deck.style_bible = { ...(jobDeck.style_bible || {}) };
            syncControlsFromDeck();
          }
        }
      }
      const deckRefPaths = Array.from(
        new Set([
          ...(jobDeck.ref_images || []).map((r) => r.path).filter(Boolean),
          ...extraFallbackPaths,
        ])
      );
      const spec = getActiveSpec();

      const activeMode = (cnState.config.modes || []).find((m) => m.id === jobDeck.mode_id);
      const items = await invoke("generate_cardnews_slides", {
        req: {
          deck_id: jobDeckId,
          provider: cnState.provider,
          model: cnState.model || null,
          spec,
          mode_id: jobDeck.mode_id || "",
          mode_style_prompt: activeMode?.style_prompt || "",
          overlay_theme: jobDeck.overlay_theme || "editorial",
          ref_strategy: jobDeck.ref_strategy,
          style_bible: jobDeck.style_bible,
          slides: jobDeck.slides,
          biz_ref_paths: refPaths,
          deck_ref_paths: deckRefPaths,
          target_indices: targetIndices,
          fix_hints: fixHints,
          edit_from_current: Boolean(editFromCurrent),
        },
      });

      const memDeck = cnState.decks.find((d) => d.id === jobDeckId);
      for (const item of items || []) {
        cnState.imageCache.delete(item.image_path);
        const applySlide = (targetDeck) => {
          const s = targetDeck?.slides?.find((sl) => sl.index === item.index);
          if (s) {
            s.image_path = item.image_path;
            s.provider = item.provider;
            s.model = item.model;
            s.generation_mode = item.generation_mode;
          }
        };
        applySlide(jobDeck);
        applySlide(memDeck);
        if (cnState.deck?.id === jobDeckId) {
          applySlide(cnState.deck);
        }
      }

      if (cnState.deck?.id === jobDeckId) {
        if (targetIndices.length === 0) {
          cnState.activeStep = "preview";
        }
        renderStoryboard();
        await renderPreview();
        syncStepNav();
      }
      await saveSpecificDeckQuietly(jobDeck);

      if (cnState.cancelRequested) {
        if (cnState.deck?.id === jobDeckId) {
          setStatus("중단됨");
        }
        return;
      }

      if (runQc && jobDeck.slides.filter((s) => s.image_path).length >= 2) {
        setDeckProgress(jobDeckId, {
          pct: 84,
          completed: total,
          total,
          stageText: "전체 슬라이드 밀착 시트 생성 및 일관성/구도차별 QC 검수 중...",
          shortText: "일관성 검수 중...",
          kind: "qc",
        });
        const report = await invoke("review_cardnews_consistency", {
          deck: jobDeck,
          model: typeof getTextModel === "function" ? getTextModel() : null,
          focusIndices: targetIndices,
        });
        jobDeck.consistency = report;
        const latestMem = cnState.decks.find((d) => d.id === jobDeckId);
        if (latestMem) latestMem.consistency = report;
        if (cnState.deck?.id === jobDeckId) {
          cnState.deck.consistency = report;
          await renderPreview();
          setProgress(
            100,
            `완료! 일관성 종합 ${report.overall_score}점 (화풍 ${report.style_score} · 연속성 ${report.continuity_score} · 전개 ${report.progression_score})`,
            true
          );
          setStatus(`완료 (일관성 ${report.overall_score}점)`);
        } else {
          showToast?.(`"${jobDeck.title || "카드뉴스"}" 이미지 생성·검수 완료 (종합 ${report.overall_score}점)`);
        }
        notifyCompletionIfUnfocused(
          "BlogPoster — 카드뉴스 생성 완료",
          `"${jobDeck.title || "카드뉴스"}" 이미지·검수 완료 (종합 ${report.overall_score}점)`
        );
        await saveSpecificDeckQuietly(jobDeck);
      } else {
        if (cnState.deck?.id === jobDeckId) {
          setProgress(100, "슬라이드 이미지 생성이 완료되었습니다.", true);
          setStatus("이미지 생성 완료");
        } else {
          showToast?.(`"${jobDeck.title || "카드뉴스"}" 슬라이드 이미지 생성이 완료되었습니다.`);
        }
        notifyCompletionIfUnfocused(
          "BlogPoster — 카드뉴스 생성 완료",
          `"${jobDeck.title || "카드뉴스"}" 슬라이드 이미지 생성이 완료되었습니다.`
        );
      }
    } catch (err) {
      if ((jobDeck?.slides || []).some((s) => s.image_path)) {
        void saveSpecificDeckQuietly(jobDeck);
      }
      const msg = String(err);
      if (msg.includes("CANCELLED|")) {
        if (cnState.deck?.id === jobDeckId) setStatus("중단됨");
      } else {
        showCardNewsError(err, "카드뉴스 이미지 생성/검수 실패");
        if (cnState.deck?.id === jobDeckId) setStatus("생성 오류", true);
      }
    } finally {
      clearDeckProgress(jobDeckId);
      cnState.busyDeckId = null;
      setBusy(false);
      if (cnState.deck?.id === jobDeckId) {
        renderStoryboard();
      } else {
        syncProgressUiForCurrentDeck();
      }
    }
  }

  async function regenerateSpecificSlides(indices) {
    if (!indices || indices.length === 0) return;
    await runGenerateAndQc({ targetIndices: indices, runQc: true });
  }

  async function applyPromptEditToActiveSlide() {
    if (cnState.busy) return;
    const s = cnState.deck?.slides?.[cnState.activeSlideIndex];
    if (!s) return;
    const editText = els.editSlidePrompt?.value.trim() || "";
    if (!editText) {
      await regenerateSpecificSlides([s.index]);
      return;
    }
    const useCurrent = Boolean(els.editFromCurrent?.checked && s.image_path);
    await runGenerateAndQc({
      targetIndices: [s.index],
      fixHints: { [s.index]: editText },
      editFromCurrent: useCurrent,
      runQc: true,
    });
    if (els.editSlidePrompt) {
      els.editSlidePrompt.value = "";
      syncUnifiedEditButton();
    }
  }

  async function fixFlaggedSlides() {
    const rep = cnState.deck?.consistency;
    if (!rep) return;
    const flagged = (rep.slide_reviews || []).filter((r) => r.status !== "pass");
    if (flagged.length === 0) return;
    const targetIndices = flagged.map((r) => r.index);
    const fixHints = {};
    for (const r of flagged) {
      if (r.fix_hint) fixHints[r.index] = r.fix_hint;
    }
    await runGenerateAndQc({ targetIndices, fixHints, runQc: true });
  }

  async function runStandaloneQc() {
    if (cnState.busy) return;
    readControlsIntoDeck();
    const validCount = (cnState.deck?.slides || []).filter((s) => s.image_path).length;
    if (validCount < 2) {
      showCnAlert("이미지가 부족합니다", "최소 2장 이상의 이미지가 생성된 후 전체 일관성 검수를 실행할 수 있습니다.");
      return;
    }
    const jobDeck = cnState.deck;
    const jobDeckId = jobDeck.id;
    upsertDeckInMemory(jobDeck);
    cnState.busyDeckId = jobDeckId;
    setBusy(true);
    setDeckProgress(jobDeckId, {
      pct: 55,
      stageText: "밀착 시트 생성 및 일관성·전개 검수 중...",
      shortText: "일관성 검수 중...",
      kind: "qc",
    });
    try {
      const report = await invoke("review_cardnews_consistency", {
        deck: jobDeck,
        model: typeof getTextModel === "function" ? getTextModel() : null,
        focusIndices: null,
      });
      jobDeck.consistency = report;
      const latestMem = cnState.decks.find((d) => d.id === jobDeckId);
      if (latestMem) latestMem.consistency = report;
      if (cnState.deck?.id === jobDeckId) {
        cnState.deck.consistency = report;
        await renderPreview();
        setProgress(100, `일관성 검수 완료 (종합 ${report.overall_score}점)`, true);
        setStatus(`검수 완료 (${report.overall_score}점)`);
      } else {
        showToast?.(`"${jobDeck.title || "카드뉴스"}" 일관성 검수 완료 (${report.overall_score}점)`);
      }
      await saveSpecificDeckQuietly(jobDeck);
    } catch (err) {
      showCardNewsError(err, "일관성 검수 실패");
      if (cnState.deck?.id === jobDeckId) setStatus("검수 실패", true);
    } finally {
      clearDeckProgress(jobDeckId);
      cnState.busyDeckId = null;
      setBusy(false);
      if (cnState.deck?.id === jobDeckId) {
        renderStoryboard();
      } else {
        syncProgressUiForCurrentDeck();
      }
    }
  }

  async function exportAllPngs() {
    if (cnState.busy) return;
    readControlsIntoDeck();
    const deck = cnState.deck;
    if (!deck?.slides?.length) return;

    const folder = await invoke("pick_export_folder");
    if (!folder) return;

    setBusy(true);
    setStatus("고해상도 PNG 합성 및 저장 중...");
    try {
      const files = [];
      const offscreen = document.createElement("canvas");
      for (let i = 0; i < deck.slides.length; i++) {
        const s = deck.slides[i];
        await renderSlideToCanvas(offscreen, s, i, deck);
        const dataUrl = offscreen.toDataURL("image/png");
        const num = String(i + 1).padStart(2, "0");
        const roleTag = i === 0 ? "cover" : s.role === "cta" ? "cta" : "slide";
        files.push({
          filename: `${num}_${roleTag}.png`,
          data_url: dataUrl,
          source_path: null,
        });
      }
      const hashtagLine = (deck.hashtags || []).map((t) => `#${t}`).join(" ");
      const capFull = [deck.caption || "", hashtagLine].filter(Boolean).join("\n\n");
      const res = await invoke("export_cardnews_files", {
        destDir: folder,
        files,
        captionText: capFull || null,
      });
      setStatus(`내보내기 완료 (${res.file_count}개 파일)`);
      showToast?.(`PNG ${res.file_count}개 파일을 저장했습니다.`);
      appendLog(`카드뉴스 내보내기 완료: ${res.export_dir} (${res.file_count}개)`);
      await invoke("open_folder_path", { path: res.export_dir });
    } catch (err) {
      showCardNewsError(err, "PNG 일괄 내보내기 실패");
      setStatus("내보내기 실패", true);
    } finally {
      setBusy(false);
    }
  }

  async function copyCaptionAndHashtags() {
    readControlsIntoDeck();
    const tags = (cnState.deck?.hashtags || []).map((t) => `#${t}`).join(" ");
    const full = [cnState.deck?.caption || "", tags].filter(Boolean).join("\n\n");
    if (!full) {
      setStatus("복사할 캡션이 없습니다", true);
      showToast?.("복사할 캡션이 없습니다.", { isError: true });
      return;
    }
    try {
      await navigator.clipboard.writeText(full);
      setStatus("인스타 캡션·해시태그 복사됨");
      showToast?.("인스타 캡션·해시태그를 복사했습니다.");
    } catch (err) {
      setStatus(`복사 실패: ${err}`, true);
    }
  }

  // ---------- Custom Modes & Custom Specs Modal ----------

  function setModeAiStatus(msg, isError = false) {
    if (!els.cmAiStatus) return;
    if (!msg) {
      els.cmAiStatus.textContent = "";
      els.cmAiStatus.classList.add("hidden");
      els.cmAiStatus.classList.remove("is-error");
      return;
    }
    els.cmAiStatus.textContent = msg;
    els.cmAiStatus.classList.remove("hidden");
    els.cmAiStatus.classList.toggle("is-error", isError);
  }

  const MODE_STYLE_PRESETS = [
    {
      label: "에디토리얼 그래픽",
      prompt: "modern Korean editorial graphic design, refined minimalist 3D/studio object visual metaphors, clean negative space, soft diffused studio lighting",
    },
    {
      label: "35mm 필름 포토",
      prompt: "authentic 35mm editorial lifestyle photography, Kinfolk and Magazine B aesthetic, natural window daylight, shallow depth of field, rich tactile textures",
    },
    {
      label: "플랫레이 가이드",
      prompt: "crisp high-contrast overhead flat-lay and clean studio object comparison photography, tidy geometric staging, bright clean lighting",
    },
    {
      label: "따뜻한 수채화",
      prompt: "warm hand-painted watercolor illustration on textured cotton paper, soft pastel color palette, delicate ink outlines, cozy natural daylight",
    },
    {
      label: "3D 클레이",
      prompt: "cute tactile matte 3D clay render, soft studio rim lighting, clean pastel backdrop, smooth rounded miniature objects",
    },
    {
      label: "감성 인스타툰",
      prompt: "warm expressive Korean Instagram webtoon illustration, clean ink outlines, soft cel shading, cozy pastel color palette",
    },
  ];

  function renderModeStylePresets() {
    if (!els.cmStylePresets) return;
    els.cmStylePresets.innerHTML = "";
    for (const preset of MODE_STYLE_PRESETS) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "pill pill-btn pill-neutral";
      btn.textContent = preset.label;
      btn.title = preset.prompt;
      btn.onclick = () => {
        if (!els.cmStylePrompt) return;
        els.cmStylePrompt.value = preset.prompt;
        els.cmStylePrompt.focus();
      };
      els.cmStylePresets.appendChild(btn);
    }
  }

  function resetModeForm() {
    cnState.editingModeId = null;
    if (els.cmAiPrompt) els.cmAiPrompt.value = "";
    setModeAiStatus("");
    if (els.cmName) els.cmName.value = "";
    if (els.cmDesc) els.cmDesc.value = "";
    if (els.cmStylePrompt) els.cmStylePrompt.value = "";
    if (els.cmRules) els.cmRules.value = "";
    if (els.cmStrategy) els.cmStrategy.value = "anchor_lock";
    if (els.cmSlides) els.cmSlides.value = "6";
    if (els.cmSpec && cnState.config.specs[0]) els.cmSpec.value = cnState.config.specs[0].id;
    if (els.cmAddBtn) els.cmAddBtn.textContent = "모드 추가 (OK)";
    els.cmCancelEditBtn?.classList.add("hidden");
  }

  function loadModeIntoForm(m) {
    cnState.editingModeId = m.id;
    if (els.cmName) els.cmName.value = m.name || "";
    if (els.cmDesc) els.cmDesc.value = m.description || "";
    if (els.cmStylePrompt) els.cmStylePrompt.value = m.style_prompt || "";
    if (els.cmRules) els.cmRules.value = m.system_rules || "";
    if (els.cmStrategy) els.cmStrategy.value = m.ref_strategy || "anchor_lock";
    if (els.cmSlides) els.cmSlides.value = String(m.default_slides || 6);
    if (els.cmSpec && m.default_spec_id) els.cmSpec.value = m.default_spec_id;
    if (els.cmAddBtn) els.cmAddBtn.textContent = "모드 수정 저장 (OK)";
    els.cmCancelEditBtn?.classList.remove("hidden");
    setModeAiStatus(`'${m.name}' 모드를 수정 중입니다. 변경 후 저장해 주세요.`);
    els.cmName?.focus();
  }

  function resetSpecForm() {
    cnState.editingSpecId = null;
    if (els.csName) els.csName.value = "";
    if (els.csRatio) els.csRatio.value = "4:5";
    if (els.csWidth) els.csWidth.value = "1200";
    if (els.csHeight) els.csHeight.value = "1500";
    if (els.csAddBtn) els.csAddBtn.textContent = "커스텀 규격 추가";
    els.csCancelEditBtn?.classList.add("hidden");
  }

  function loadSpecIntoForm(s) {
    cnState.editingSpecId = s.id;
    if (els.csName) els.csName.value = s.name || "";
    if (els.csRatio) els.csRatio.value = s.aspect_ratio || "4:5";
    if (els.csWidth) els.csWidth.value = String(s.width || 1080);
    if (els.csHeight) els.csHeight.value = String(s.height || 1350);
    if (els.csAddBtn) els.csAddBtn.textContent = "규격 수정 저장";
    els.csCancelEditBtn?.classList.remove("hidden");
    els.csName?.focus();
  }

  function renderCustomModalLists() {
    if (els.restoreBuiltinModesBtn) {
      const showRestore = Boolean(
        cnState.config.has_builtin_overrides ||
          (cnState.config.hidden_builtin_modes || []).length > 0
      );
      els.restoreBuiltinModesBtn.classList.toggle("hidden", !showRestore);
    }

    if (els.customModesList) {
      els.customModesList.innerHTML = "";
      const allModes = cnState.config.modes || [];
      if (allModes.length === 0) {
        const empty = document.createElement("span");
        empty.className = "hint";
        empty.textContent = "표시된 모드가 없습니다. 새 모드를 추가하거나 '기본 모드 복원'을 눌러주세요.";
        els.customModesList.appendChild(empty);
      } else {
        for (const m of allModes) {
          const row = document.createElement("div");
          row.className = "cn-custom-item";

          const info = document.createElement("div");
          info.className = "cn-custom-item-info";
          const badge = document.createElement("span");
          badge.className = `pill ${m.builtin ? "pill-neutral" : "pill-ok"}`;
          badge.textContent = m.builtin ? "기본" : "커스텀";
          const txt = document.createElement("span");
          txt.textContent = `${m.name} (${m.default_slides}장)`;
          info.append(badge, txt);

          const acts = document.createElement("div");
          acts.className = "cn-custom-item-actions";
          const editBtn = document.createElement("button");
          editBtn.type = "button";
          editBtn.className = "btn btn-secondary btn-sm";
          editBtn.textContent = "수정";
          editBtn.onclick = () => loadModeIntoForm(m);

          const del = document.createElement("button");
          del.type = "button";
          del.className = "btn btn-ghost btn-sm";
          del.textContent = "삭제";
          del.onclick = () => deleteMode(m);

          acts.append(editBtn, del);
          row.append(info, acts);
          els.customModesList.appendChild(row);
        }
      }
    }

    if (els.customSpecsList) {
      els.customSpecsList.innerHTML = "";
      const customs = (cnState.config.specs || []).filter((s) => !s.builtin);
      if (customs.length === 0) {
        const empty = document.createElement("span");
        empty.className = "hint";
        empty.textContent = "추가한 커스텀 규격이 없습니다.";
        els.customSpecsList.appendChild(empty);
      } else {
        for (const s of customs) {
          const row = document.createElement("div");
          row.className = "cn-custom-item";
          const txt = document.createElement("span");
          txt.textContent = `${s.name} · ${s.aspect_ratio} (${s.width}×${s.height})`;
          const acts = document.createElement("div");
          acts.className = "cn-custom-item-actions";
          const editBtn = document.createElement("button");
          editBtn.type = "button";
          editBtn.className = "btn btn-secondary btn-sm";
          editBtn.textContent = "수정";
          editBtn.onclick = () => loadSpecIntoForm(s);

          const del = document.createElement("button");
          del.type = "button";
          del.className = "btn btn-ghost btn-sm";
          del.textContent = "삭제";
          del.onclick = () => deleteCustomSpec(s.id);

          acts.append(editBtn, del);
          row.append(txt, acts);
          els.customSpecsList.appendChild(row);
        }
      }
    }
  }

  async function persistCustomConfig(customModes, customSpecs, hiddenBuiltinModes = null) {
    const hidden =
      hiddenBuiltinModes !== null
        ? hiddenBuiltinModes
        : cnState.config.hidden_builtin_modes || [];
    const saved = await invoke("save_cardnews_config", {
      config: {
        custom_modes: customModes,
        custom_specs: customSpecs,
        hidden_builtin_modes: hidden,
      },
    });
    cnState.config = saved;
    if (
      cnState.deck &&
      !(saved.modes || []).some((m) => m.id === cnState.deck.mode_id) &&
      saved.modes?.length > 0
    ) {
      readControlsIntoDeck();
      applyModeToDeck(cnState.deck, saved.modes[0]);
      syncControlsFromDeck();
    }
    syncSpecSelectors();
    renderModePills();
    renderCustomModalLists();
  }

  async function draftModeWithAi() {
    if (cnState.busyModeDraft) return;
    const idea = els.cmAiPrompt?.value.trim() || "";
    if (!idea) {
      getMotion().springShake(els.cmAiPrompt);
      els.cmAiPrompt?.focus();
      setModeAiStatus("어떤 모드를 만들지 한 줄로 설명해 주세요.", true);
      return;
    }

    cnState.busyModeDraft = true;
    if (els.cmAiFillBtn) els.cmAiFillBtn.disabled = true;
    setModeAiStatus("AI가 모드 이름·연출 규칙·추천 옵션을 분석해 채우는 중...");

    try {
      const draft = await invoke("draft_cardnews_mode", {
        req: { idea, model: typeof getTextModel === "function" ? getTextModel() : null },
      });
      if (els.cmName) els.cmName.value = draft.name || "";
      if (els.cmDesc) els.cmDesc.value = draft.description || "";
      if (els.cmStylePrompt) els.cmStylePrompt.value = draft.style_prompt || "";
      if (els.cmRules) els.cmRules.value = draft.system_rules || "";
      if (els.cmStrategy && draft.ref_strategy) els.cmStrategy.value = draft.ref_strategy;
      if (els.cmSlides && draft.default_slides) els.cmSlides.value = String(draft.default_slides);
      if (els.cmSpec && draft.default_spec_id) els.cmSpec.value = draft.default_spec_id;
      setModeAiStatus("빈칸을 채웠습니다. 내용을 확인·수정한 뒤 아래 버튼으로 저장하세요!");
      els.cmName?.focus();
    } catch (err) {
      showCardNewsError(err, "AI 모드 분석 실패");
      setModeAiStatus("모드 분석에 실패했습니다. 아래 빈칸을 직접 입력해 주세요.", true);
    } finally {
      cnState.busyModeDraft = false;
      if (els.cmAiFillBtn) els.cmAiFillBtn.disabled = false;
    }
  }

  function buildStoredModesReplacing(targetMode) {
    // Pass all current modes with targetMode replaced so save_cardnews_config_to preserves overrides
    const all = (cnState.config.modes || []).filter((m) => m.id !== targetMode.id);
    return [...all, targetMode];
  }

  async function saveModeFromModal() {
    const name = els.cmName?.value.trim() || "";
    if (!name) {
      getMotion().springShake(els.cmName);
      els.cmName?.focus();
      return;
    }
    const existing = cnState.editingModeId
      ? (cnState.config.modes || []).find((m) => m.id === cnState.editingModeId)
      : null;
    const isBuiltin = Boolean(existing?.builtin);
    const nextMode = {
      id: existing ? existing.id : `cm_${Date.now()}`,
      name,
      description: els.cmDesc?.value.trim() || "사용자 정의 모드",
      builtin: isBuiltin,
      style_prompt: els.cmStylePrompt?.value.trim() || "",
      system_rules: els.cmRules?.value.trim() || name,
      ref_strategy: els.cmStrategy?.value || "anchor_lock",
      default_text_mode: "ai_render",
      default_slides: Math.min(10, Math.max(3, parseInt(els.cmSlides?.value || "6", 10) || 6)),
      default_spec_id: els.cmSpec?.value || "ig_4_5",
      overlay_theme: existing?.overlay_theme || (els.cmStrategy?.value === "hybrid_chain" ? "comic_strip" : els.cmStrategy?.value === "business_anchor" ? "magazine" : "editorial"),
    };

    const existingSpecs = (cnState.config.specs || []).filter((s) => !s.builtin);
    await persistCustomConfig(buildStoredModesReplacing(nextMode), existingSpecs);

    if (cnState.deck && cnState.editingModeId === cnState.deck.mode_id) {
      readControlsIntoDeck();
      applyModeToDeck(cnState.deck, nextMode);
      cnState.deck.spec_id = nextMode.default_spec_id;
      syncControlsFromDeck();
    }

    resetModeForm();
    setModeAiStatus(existing ? `'${nextMode.name}' 모드가 수정되었습니다.` : `'${nextMode.name}' 모드가 추가되었습니다.`);
  }

  async function deleteMode(mode) {
    const existingSpecs = (cnState.config.specs || []).filter((s) => !s.builtin);
    if (mode.builtin) {
      const nextHidden = Array.from(
        new Set([...(cnState.config.hidden_builtin_modes || []), mode.id])
      );
      const nextModes = (cnState.config.modes || []).filter((m) => m.id !== mode.id);
      await persistCustomConfig(nextModes, existingSpecs, nextHidden);
    } else {
      const nextModes = (cnState.config.modes || []).filter((m) => m.id !== mode.id);
      await persistCustomConfig(nextModes, existingSpecs);
    }
    if (cnState.editingModeId === mode.id) {
      resetModeForm();
    }
  }

  async function restoreBuiltinModes() {
    const customsOnly = (cnState.config.modes || []).filter((m) => !m.builtin);
    const existingSpecs = (cnState.config.specs || []).filter((s) => !s.builtin);
    await persistCustomConfig(customsOnly, existingSpecs, []);
    resetModeForm();
    setModeAiStatus("기본 제공 모드 4종을 복원했습니다.");
  }

  async function addCustomSpec() {
    const name = els.csName?.value.trim() || "";
    const ratio = els.csRatio?.value.trim() || "4:5";
    const width = Math.min(4096, Math.max(320, parseInt(els.csWidth?.value || "1080", 10) || 1080));
    const height = Math.min(4096, Math.max(320, parseInt(els.csHeight?.value || "1350", 10) || 1350));
    if (!name) {
      getMotion().springShake(els.csName);
      els.csName?.focus();
      return;
    }
    const existingModes = [...(cnState.config.modes || [])];
    const otherSpecs = (cnState.config.specs || []).filter(
      (s) => !s.builtin && s.id !== cnState.editingSpecId
    );
    const nextSpec = {
      id: cnState.editingSpecId || `cs_${Date.now()}`,
      name,
      aspect_ratio: ratio,
      width,
      height,
      builtin: false,
    };
    await persistCustomConfig(existingModes, [...otherSpecs, nextSpec]);
    resetSpecForm();
  }

  async function deleteCustomSpec(id) {
    const existingModes = [...(cnState.config.modes || [])];
    const existingSpecs = (cnState.config.specs || []).filter((s) => !s.builtin && s.id !== id);
    await persistCustomConfig(existingModes, existingSpecs);
    if (cnState.editingSpecId === id) {
      resetSpecForm();
    }
  }

  function openCustomModal() {
    if (!els.customModal) return;
    syncSpecSelectors();
    renderModeStylePresets();
    resetModeForm();
    resetSpecForm();
    renderCustomModalLists();
    els.customModal.classList.remove("hidden");
    const card = els.customModal.querySelector(".modal-card");
    getMotion().springAnimate(card, {
      fromTransform: "translate3d(0px, 16px, 0px) scale(0.95)",
      toTransform: "translate3d(0px, 0px, 0px) scale(1)",
      fromOpacity: 0,
      toOpacity: 1,
      preset: "pop",
    });
  }

  function closeCustomModal() {
    if (!els.customModal || els.customModal.classList.contains("hidden")) return;
    const card = els.customModal.querySelector(".modal-card");
    getMotion().animateExit(card, () => {
      els.customModal.classList.add("hidden");
    }, { offsetY: 10 });
  }

  function setCustomModalTab(tab) {
    cnState.customModalTab = tab === "specs" ? "specs" : "modes";
    const isModes = cnState.customModalTab === "modes";
    els.tabCustomModes?.classList.toggle("active", isModes);
    els.tabCustomSpecs?.classList.toggle("active", !isModes);
    els.paneCustomModes?.classList.toggle("hidden", !isModes);
    els.paneCustomSpecs?.classList.toggle("hidden", isModes);
  }

  // ---------- Initialization & Events ----------

  async function initIfNeeded() {
    if (cnState.initialized) return;
    cnState.initialized = true;
    try {
      const [cfg, decks] = await Promise.all([
        invoke("load_cardnews_config"),
        invoke("load_cardnews_decks"),
      ]);
      cnState.config = cfg || { modes: [], specs: [] };
      cnState.decks = Array.isArray(decks) ? decks : [];
    } catch (err) {
      appendLog(`카드뉴스 초기화 오류: ${err}`);
    }

    cnState.deck = createEmptyDeck();
    syncWarningBanner();
    syncSpecSelectors();
    syncBusinessSelector();
    renderModePills();
    syncControlsFromDeck();
    renderDecksSidebar();
    await syncProviderAndModels();
  }

  // Bind UI events
  els.stepTabSetup?.addEventListener("click", () => setCardNewsStep("setup"));
  els.stepTabStoryboard?.addEventListener("click", () => setCardNewsStep("storyboard"));
  els.stepTabPreview?.addEventListener("click", () => setCardNewsStep("preview"));
  els.goPreviewBtn?.addEventListener("click", () => setCardNewsStep("preview"));

  els.newDeckBtn?.addEventListener("click", () => {
    startNewDeck();
  });
  els.deckSearchInput?.addEventListener("input", renderDecksSidebar);
  els.warningDismissBtn?.addEventListener("click", () => {
    cnState.warningDismissed = true;
    syncWarningBanner();
  });
  els.openSettingsBtn?.addEventListener("click", () => openSettingsModal());

  els.topicInput?.addEventListener("input", () => {
    if (cnState.deck) cnState.deck.topic = els.topicInput.value;
  });
  els.enrichStoryCheckbox?.addEventListener("change", () => {
    if (cnState.deck) cnState.deck.enrich_story = !Boolean(els.enrichStoryCheckbox.checked);
  });

  els.specSelect?.addEventListener("change", () => {
    if (!cnState.deck) return;
    cnState.deck.spec_id = els.specSelect.value;
    updateAdvancedSummary();
    void renderPreview();
  });
  els.businessSelect?.addEventListener("change", () => {
    if (!cnState.deck) return;
    cnState.deck.business_id = els.businessSelect.value || null;
    syncQualityBar();
    renderSnsPublishUi();
    void renderPreview();
  });
  els.qualityManageBtn?.addEventListener("click", () => {
    bridge.openQualityDirectives?.(cnState.deck?.business_id || "", "sns");
  });
  els.slideCountSelect?.addEventListener("change", updatePriceBadge);
  els.layoutModeSelect?.addEventListener("change", () => {
    if (!cnState.deck) return;
    cnState.deck.layout_mode = els.layoutModeSelect.value || "single";
    updateAdvancedSummary();
  });
  els.refStrategySelect?.addEventListener("change", () => {
    if (!cnState.deck) return;
    cnState.deck.ref_strategy = els.refStrategySelect.value || "anchor_lock";
    updateAdvancedSummary();
  });
  els.fitPartsSelect?.addEventListener("change", updateSplitPartsButtonLabel);
  els.fit2cutBtn?.addEventListener("click", () => {
    if (cnState.busy || !cnState.deck) return;
    cnState.deck.layout_mode = "webtoon_2cut";
    if (els.layoutModeSelect) els.layoutModeSelect.value = "webtoon_2cut";
    void runPlanStep();
  });
  els.fitSplitPartsBtn?.addEventListener("click", () => {
    void runSplitSeries();
  });
  els.fitIgnoreBtn?.addEventListener("click", async () => {
    if (cnState.busy || !cnState.deck) return;
    cnState.deck.story_fit = null;
    renderStoryFitBanner();
    await saveDeckQuietly();
    await runGenerateAndQc({ runQc: true });
  });
  els.providerSelect?.addEventListener("change", async () => {
    cnState.provider = els.providerSelect.value;
    await syncProviderAndModels();
  });
  els.modelSelect?.addEventListener("change", () => {
    cnState.model = els.modelSelect.value;
    updatePriceBadge();
    updateAdvancedSummary();
    syncTopbarForActiveTab?.();
  });

  els.planBtn?.addEventListener("click", () => runPlanStep());
  els.syncAnchorsBtn?.addEventListener("click", () => void syncAnchorsFromPreviousEpisodes());
  els.clearSequelBtn?.addEventListener("click", async () => {
    if (cnState.busy || !cnState.deck) return;
    cnState.deck.parent_deck_id = null;
    cnState.deck.sequel_recap = "";
    renderSequelBanner();
    await saveDeckQuietly();
    setStatus("후속작 연결이 해제되었습니다");
  });
  els.seriesNextBtn?.addEventListener("click", () => {
    if (cnState.busy || !cnState.deck) return;
    void startSequelFromDeck(cnState.deck);
  });
  els.generateImagesBtn?.addEventListener("click", () => runGenerateAndQc({ runQc: true }));
  els.cancelBtn?.addEventListener("click", async () => {
    cnState.cancelRequested = true;
    setStatus("중단 요청 중...");
    try {
      await invoke("cancel_active_task");
    } catch (_) {}
  });

  els.exportBtn?.addEventListener("click", exportAllPngs);
  els.runQcBtn?.addEventListener("click", runStandaloneQc);
  els.fixFlaggedBtn?.addEventListener("click", fixFlaggedSlides);
  els.copyCaptionBtn?.addEventListener("click", copyCaptionAndHashtags);

  els.viewCarouselBtn?.addEventListener("click", () => {
    cnState.viewMode = "carousel";
    void renderPreview();
  });
  els.viewGridBtn?.addEventListener("click", () => {
    cnState.viewMode = "grid";
    void renderPreview();
  });
  els.prevSlideBtn?.addEventListener("click", () => {
    if (cnState.activeSlideIndex > 0) {
      cnState.activeSlideIndex -= 1;
      void renderPreview();
    }
  });
  els.nextSlideBtn?.addEventListener("click", () => {
    if (cnState.deck && cnState.activeSlideIndex < cnState.deck.slides.length - 1) {
      cnState.activeSlideIndex += 1;
      void renderPreview();
    }
  });

  els.activeHeadline?.addEventListener("input", () => {
    const s = cnState.deck?.slides?.[cnState.activeSlideIndex];
    if (!s) return;
    s.headline = els.activeHeadline.value;
    renderStoryboard();
    void renderSlideToCanvas(els.activeCanvas, s, cnState.activeSlideIndex, cnState.deck);
    scheduleDeckAutoSave();
  });
  els.activeBody?.addEventListener("input", () => {
    const s = cnState.deck?.slides?.[cnState.activeSlideIndex];
    if (!s || !cnState.deck) return;
    if (isComicModeDeck(cnState.deck)) {
      s.speech_bubbles = parseMultilineToBubbles(els.activeBody.value, s.speech_bubbles);
      syncLegacySpeechBubble(s);
    } else {
      s.body_text = els.activeBody.value;
    }
    renderStoryboard();
    void renderSlideToCanvas(els.activeCanvas, s, cnState.activeSlideIndex, cnState.deck);
    scheduleDeckAutoSave();
  });
  els.captionInput?.addEventListener("input", scheduleDeckAutoSave);
  els.hashtagsInput?.addEventListener("input", scheduleDeckAutoSave);
  els.editSlidePrompt?.addEventListener("input", syncUnifiedEditButton);
  els.applyEditBtn?.addEventListener("click", applyPromptEditToActiveSlide);
  els.editSlidePrompt?.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      void applyPromptEditToActiveSlide();
    }
  });
  els.pickRefsBtn?.addEventListener("click", pickAndImportDeckRefs);
  els.clearRefsBtn?.addEventListener("click", () => {
    if (isViewingBusyDeck() || !cnState.deck) return;
    cnState.deck.ref_images = [];
    for (const s of cnState.deck.slides || []) {
      s.deck_ref_index = null;
    }
    renderDeckRefBundle();
    renderStoryboard();
  });

  els.customManageBtn?.addEventListener("click", openCustomModal);
  els.customCloseBtn?.addEventListener("click", closeCustomModal);
  els.customDoneBtn?.addEventListener("click", closeCustomModal);
  els.customModal?.addEventListener("click", (e) => {
    if (e.target === els.customModal) closeCustomModal();
  });
  els.tabCustomModes?.addEventListener("click", () => setCustomModalTab("modes"));
  els.tabCustomSpecs?.addEventListener("click", () => setCustomModalTab("specs"));
  els.cmAiFillBtn?.addEventListener("click", draftModeWithAi);
  els.cmAiPrompt?.addEventListener("keydown", (e) => {
    if (e.isComposing || e.keyCode === 229) return;
    if (e.key === "Enter") {
      e.preventDefault();
      void draftModeWithAi();
    }
  });
  els.cmAddBtn?.addEventListener("click", saveModeFromModal);
  els.cmCancelEditBtn?.addEventListener("click", resetModeForm);
  els.restoreBuiltinModesBtn?.addEventListener("click", restoreBuiltinModes);
  els.csAddBtn?.addEventListener("click", addCustomSpec);
  els.csCancelEditBtn?.addEventListener("click", resetSpecForm);

  listen("cardnews-series-progress", (event) => {
    const p = event.payload || {};
    if (!cnState.busy) return;
    const pct = p.stage === "blueprint" ? 18 : p.total ? Math.round(25 + (p.completed / p.total) * 70) : 40;
    const msg = p.message || "시리즈 분할 기획 중...";
    if (cnState.busyDeckId) {
      setDeckProgress(cnState.busyDeckId, {
        pct,
        completed: p.completed,
        total: p.total,
        stageText: msg,
        shortText: msg,
        kind: "series",
      });
    } else {
      setProgress(pct, msg, true);
      if (p.message) setStatus(p.message);
    }
  });

  listen("cardnews-progress", (event) => {
    const p = event.payload || {};
    if (!p.deck_id) return;
    const pct = p.total ? Math.round(15 + (p.completed / p.total) * 65) : 30;
    const shortText = p.total ? `생성 중 ${p.completed}/${p.total}` : "생성 중...";
    if (p.stage === "slide_done" && p.image_path) {
      cnState.imageCache.delete(p.image_path);
      const memDeck = (cnState.decks || []).find((d) => d.id === p.deck_id);
      const applySlideUpdate = (targetDeck) => {
        const s = targetDeck?.slides?.find((sl) => sl.index === p.slide_index);
        if (s) {
          s.image_path = p.image_path;
          s.generation_mode = p.generation_mode;
          s.provider = p.provider;
          s.model = p.model;
        }
      };
      applySlideUpdate(memDeck);
      if (cnState.deck?.id === p.deck_id) {
        applySlideUpdate(cnState.deck);
        renderStoryboard();
        void renderPreview();
      }
    }
    setDeckProgress(p.deck_id, {
      pct,
      completed: p.completed,
      total: p.total,
      stageText: p.message || "생성 중...",
      shortText,
      kind: "generate",
    });
  });

  // ---------- SNS Direct Upload (Instagram · Facebook · Threads — Multi-Profile Targets) ----------

  const SNS_PLATFORMS = [
    { id: "instagram", label: "인스타그램" },
    { id: "facebook", label: "페이스북" },
    { id: "threads", label: "쓰레드" },
  ];

  let snsPublishBusy = false;
  let lastAppliedSnsBizProfKey = "";
  let snsUploadTargets = [
    { id: "cn_t_1", enabled: true, platform: "instagram", profile_id: "", target_url: "", authText: "미확인", authCls: "pill-neutral" },
    { id: "cn_t_2", enabled: false, platform: "facebook", profile_id: "", target_url: "", authText: "미확인", authCls: "pill-neutral" },
    { id: "cn_t_3", enabled: false, platform: "threads", profile_id: "", target_url: "", authText: "미확인", authCls: "pill-neutral" },
  ];

  function renderSnsPublishUi() {
    const deck = cnState.deck;
    if (!deck) return;

    if (els.confirmToggleBtn) {
      const isConf = Boolean(deck.confirmed);
      els.confirmToggleBtn.textContent = isConf ? "✓ 발행 승인됨" : "발행 승인";
      els.confirmToggleBtn.className = `btn ${isConf ? "btn-success" : "btn-secondary"} btn-sm`;
    }

    const bizId = deck.business_id || els.businessSelect?.value || null;
    const defaultProf = bridge.getDefaultBrowserProfileForChannel?.(bizId, "cardnews") || "";
    const bizProfKey = `${bizId || ""}|${defaultProf}`;
    if (bizProfKey !== lastAppliedSnsBizProfKey) {
      lastAppliedSnsBizProfKey = bizProfKey;
      for (const rowData of snsUploadTargets) {
        rowData.profile_id =
          bridge.getDefaultBrowserProfileForChannel?.(bizId, "cardnews", rowData.platform) || "";
        rowData.authText = "미확인";
        rowData.authCls = "pill-neutral";
      }
    }
    if (els.snsTargetsList) {
      els.snsTargetsList.innerHTML = "";
      for (const rowData of snsUploadTargets) {
        const profiles = bridge.getSelectableBrowserProfiles?.(bizId, rowData.platform) || [
          { id: "", displayLabel: "기본 프로필" },
        ];
        if (rowData.profile_id && !profiles.some((p) => p.id === rowData.profile_id)) {
          profiles.push({ id: rowData.profile_id, displayLabel: `프로필 (${rowData.profile_id})` });
        }

        const row = document.createElement("div");
        row.className = "upload-target-row";

        const chk = document.createElement("input");
        chk.type = "checkbox";
        chk.checked = rowData.enabled;
        chk.onchange = () => {
          rowData.enabled = chk.checked;
        };

        const platSel = document.createElement("select");
        platSel.className = "upload-target-plat-select";
        for (const p of SNS_PLATFORMS) {
          const opt = document.createElement("option");
          opt.value = p.id;
          opt.textContent = p.label;
          platSel.appendChild(opt);
        }
        platSel.value = rowData.platform;
        platSel.onchange = () => {
          rowData.platform = platSel.value;
          rowData.authText = "미확인";
          rowData.authCls = "pill-neutral";
          renderSnsPublishUi();
        };

        const profSel = document.createElement("select");
        profSel.className = "upload-target-profile-select";
        profSel.title = "이 업로드에 사용할 전용 Chrome 브라우저 프로필 선택";
        for (const pr of profiles) {
          const opt = document.createElement("option");
          opt.value = pr.id;
          opt.textContent = pr.displayLabel;
          profSel.appendChild(opt);
        }
        profSel.value = rowData.profile_id || "";
        profSel.onchange = () => {
          rowData.profile_id = profSel.value;
          rowData.authText = "미확인";
          rowData.authCls = "pill-neutral";
          renderSnsPublishUi();
        };

        const authPill = document.createElement("span");
        authPill.className = `pill ${rowData.authCls || "pill-neutral"}`;
        authPill.textContent = rowData.authText || "미확인";

        const chkBtn = document.createElement("button");
        chkBtn.type = "button";
        chkBtn.className = "btn btn-ghost btn-sm";
        chkBtn.textContent = "확인";
        chkBtn.onclick = async () => {
          rowData.authText = "확인 중...";
          rowData.authCls = "pill-loading";
          renderSnsPublishUi();
          try {
            const st = await invoke("check_platform_login", {
              platform: rowData.platform,
              businessId: bizId,
              profileId: rowData.profile_id || null,
            });
            if (st?.logged_in) {
              rowData.authText = st.account ? `로그인됨 (${st.account})` : "로그인됨";
              rowData.authCls = "pill-ok";
            } else {
              rowData.authText = "로그인 필요";
              rowData.authCls = "pill-warn";
            }
          } catch (_) {
            rowData.authText = "확인 실패";
            rowData.authCls = "pill-err";
          }
          renderSnsPublishUi();
        };

        const loginBtn = document.createElement("button");
        loginBtn.type = "button";
        loginBtn.className = "btn btn-secondary btn-sm";
        loginBtn.textContent = "로그인 창";
        loginBtn.onclick = async () => {
          try {
            const msg = await invoke("open_login_browser", {
              platform: rowData.platform,
              businessId: bizId,
              profileId: rowData.profile_id || null,
            });
            showToast(msg || "전용 Chrome 로그인 창을 열었습니다.");
          } catch (err) {
            presentParsedError(err, "SNS 로그인 창 열기 실패");
          }
        };

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn btn-ghost btn-sm";
        delBtn.textContent = "×";
        delBtn.title = "이 업로드 대상 제거";
        delBtn.onclick = () => {
          snsUploadTargets = snsUploadTargets.filter((t) => t.id !== rowData.id);
          renderSnsPublishUi();
        };

        row.append(chk, platSel, profSel, authPill, chkBtn, loginBtn, delBtn);

        if (rowData.platform === "facebook") {
          const fbIn = document.createElement("input");
          fbIn.type = "url";
          fbIn.className = "upload-target-extra-input";
          fbIn.placeholder = "페이스북 페이지 URL (비우면 개인 피드)";
          fbIn.value = rowData.target_url || "";
          fbIn.oninput = () => {
            rowData.target_url = fbIn.value;
          };
          row.appendChild(fbIn);
        }

        els.snsTargetsList.appendChild(row);
      }
    }

    if (els.snsUploadHistory) {
      const uploads = Array.isArray(deck.uploads) ? deck.uploads : [];
      if (!uploads.length) {
        els.snsUploadHistory.classList.add("hidden");
        els.snsUploadHistory.innerHTML = "";
      } else {
        els.snsUploadHistory.classList.remove("hidden");
        els.snsUploadHistory.innerHTML = "";
        for (const u of uploads.slice(-8).reverse()) {
          const meta = SNS_PLATFORMS.find((x) => x.id === u.platform);
          const profLabel = u.profile_id ? ` · ${u.profile_id}` : "";
          const chip = document.createElement("span");
          chip.className = "pill pill-ok";
          chip.textContent = `${meta?.label || u.platform}${profLabel} 업로드됨 (${formatShortTimestamp ? formatShortTimestamp(u.uploaded_at) : ""})`;
          els.snsUploadHistory.appendChild(chip);
        }
      }
    }
  }

  async function publishDeckToSelectedSns() {
    if (snsPublishBusy || !cnState.deck) return;
    const activeTargets = snsUploadTargets
      .filter((t) => t.enabled)
      .map((t) => ({
        platform: t.platform,
        profile_id: t.profile_id || null,
        target_url: t.platform === "facebook" && t.target_url?.trim() ? t.target_url.trim() : null,
        visibility: null,
      }));
    if (!activeTargets.length) {
      showToast("업로드할 SNS(인스타그램·페이스북·쓰레드) 대상을 1개 이상 체크해 주세요.");
      return;
    }

    const readySlides = (cnState.deck.slides || []).filter((s) => Boolean(s.image_path));
    if (!readySlides.length) {
      showToast("생성된 카드뉴스 슬라이드 이미지가 없습니다. 먼저 이미지를 생성해 주세요.");
      return;
    }

    snsPublishBusy = true;
    if (els.snsPublishBtn) els.snsPublishBtn.disabled = true;
    els.snsProgressRow?.classList.remove("hidden");
    if (els.snsStatusText) els.snsStatusText.textContent = "SNS 업로드 준비 중...";
    els.snsResultsList?.classList.add("hidden");

    try {
      cnState.deck.caption = els.captionInput?.value || "";
      cnState.deck.hashtags = String(els.hashtagsInput?.value || "")
        .split(/[\s,#]+/)
        .map((s) => s.trim())
        .filter(Boolean);
      const savedDeck = await invoke("upsert_cardnews_deck", { deck: cnState.deck });
      cnState.deck = savedDeck;

      const resp = await invoke("publish_cardnews_sns", {
        deckId: cnState.deck.id,
        platforms: null,
        targets: activeTargets,
        businessId: cnState.deck.business_id || els.businessSelect?.value || null,
        profileId: null,
        profileIdsByPlatform: null,
        facebookPageUrl: null,
        captionOverride: null,
      });

      if (resp?.deck) {
        cnState.deck = resp.deck;
        const idx = cnState.decks.findIndex((d) => d.id === resp.deck.id);
        if (idx >= 0) cnState.decks[idx] = resp.deck;
        renderDecksSidebar();
        renderSnsPublishUi();
      }

      if (els.snsResultsList && Array.isArray(resp?.outcomes)) {
        els.snsResultsList.innerHTML = "";
        for (const o of resp.outcomes) {
          const row = document.createElement("div");
          row.className = `cn-sns-result-item ${o.ok ? "is-ok" : "is-err"}`;
          const profTag = o.profile_id ? ` [${o.profile_id}]` : " [기본]";
          row.innerHTML = `
            <span class="pill ${o.ok ? "pill-ok" : "pill-err"}">${o.display_name}${profTag}</span>
            <span class="cn-sns-result-msg"></span>
            ${o.url ? `<button type="button" class="btn btn-ghost btn-sm cn-sns-open-url">열기 ↗</button>` : ""}
          `;
          row.querySelector(".cn-sns-result-msg").textContent = o.message || "";
          row.querySelector(".cn-sns-open-url")?.addEventListener("click", () => {
            bridge.openExternalSafe?.(o.url);
          });
          els.snsResultsList.appendChild(row);
        }
        els.snsResultsList.classList.remove("hidden");
      }

      if (resp?.success_count > 0) {
        showToast(`SNS ${resp.success_count}곳에 카드뉴스 업로드를 완료했습니다!`);
      } else {
        showToast("SNS 업로드에 실패했습니다. 선택한 브라우저 프로필의 로그인 상태를 확인해 주세요.");
      }
    } catch (err) {
      presentParsedError(err, "카드뉴스 SNS 업로드 실패");
    } finally {
      snsPublishBusy = false;
      if (els.snsPublishBtn) els.snsPublishBtn.disabled = false;
      els.snsProgressRow?.classList.add("hidden");
    }
  }

  els.confirmToggleBtn?.addEventListener("click", async () => {
    if (!cnState.deck) return;
    try {
      const updated = await invoke("set_cardnews_confirmed", {
        deckId: cnState.deck.id,
        confirmed: !cnState.deck.confirmed,
      });
      cnState.deck = updated;
      const idx = cnState.decks.findIndex((d) => d.id === updated.id);
      if (idx >= 0) cnState.decks[idx] = updated;
      renderDecksSidebar();
      renderSnsPublishUi();
      showToast(updated.confirmed ? "카드뉴스를 스케줄러 발행 승인 목록에 추가했습니다." : "카드뉴스 발행 승인을 해제했습니다.");
    } catch (err) {
      presentParsedError(err, "카드뉴스 승인 상태 변경 실패");
    }
  });

  els.snsManageProfilesBtn?.addEventListener("click", () => {
    const bizId = cnState.deck?.business_id || els.businessSelect?.value || null;
    bridge.openBrowserProfileManager?.(bizId);
  });
  els.snsPublishBtn?.addEventListener("click", () => void publishDeckToSelectedSns());
  els.snsPublishBox?.querySelectorAll(".cn-sns-add-target-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const plat = btn.dataset.platform || "instagram";
      const bizId = cnState.deck?.business_id || els.businessSelect?.value || null;
      snsUploadTargets.push({
        id: `cn_t_${Date.now()}_${Math.random().toString(36).slice(2, 5)}`,
        enabled: true,
        platform: plat,
        profile_id: bridge.getDefaultBrowserProfileForChannel?.(bizId, "cardnews", plat) || "",
        target_url: "",
        authText: "미확인",
        authCls: "pill-neutral",
      });
      renderSnsPublishUi();
    });
  });

  listen("sns-upload-progress", (event) => {
    const msg = String(event.payload || "");
    if (msg && els.snsStatusText) {
      els.snsProgressRow?.classList.remove("hidden");
      els.snsStatusText.textContent = msg;
    }
  });

  listen("scheduler-cardnews-updated", async () => {
    try {
      const decks = await invoke("load_cardnews_decks");
      cnState.decks = Array.isArray(decks) ? decks : [];
      if (cnState.initialized) renderDecksSidebar();
    } catch (_) {}
  });

  window.CardNewsStudio = {
    getConfig: () => cnState.config,
    getDecks: () => cnState.decks,
    async onActivate() {
      await initIfNeeded();
      syncWarningBanner();
      syncBusinessSelector();
      await syncProviderAndModels();
      renderDecksSidebar();
      syncStepNav();
      syncQualityBar();
      syncTopbarForActiveTab?.();
    },
    onSharedStateChanged() {
      if (!cnState.initialized) return;
      syncWarningBanner();
      syncBusinessSelector();
      syncQualityBar();
      renderDecksSidebar();
      renderSnsPublishUi();
      void syncProviderAndModels();
    },
    getTopbarImageLabel,
    async applyExternalTopic({ topic = "", modeId = null, businessId = null } = {}) {
      await initIfNeeded();
      startNewDeck();
      if (modeId && (cnState.config?.modes || []).some((m) => m.id === modeId)) {
        cnState.deck.mode_id = modeId;
      }
      if (businessId) {
        cnState.deck.business_id = businessId;
      }
      cnState.deck.topic = String(topic || "");
      syncBusinessSelector();
      syncControlsFromDeck();
      renderModePills();
      setCardNewsStep("setup");
      els.topicInput?.focus();
    },
    async addExternalRefImage(path, label = "") {
      await initIfNeeded();
      if (!path || !cnState.deck) return false;
      try {
        const imported = await invoke("import_cardnews_ref_images", {
          deckId: cnState.deck.id,
          paths: [path],
        });
        if (!Array.isArray(cnState.deck.ref_images)) cnState.deck.ref_images = [];
        for (const item of imported || []) {
          cnState.refThumbCache.set(item.path, item.thumb_data_url);
          cnState.deck.ref_images.push({
            id: item.id,
            path: item.path,
            label: label || item.label || "단일 생성 참고",
          });
        }
        renderDeckRefBundle();
        renderStoryboard();
        showToast?.("카드뉴스 참고 이미지에 추가했습니다.");
        return true;
      } catch (err) {
        showCardNewsError(err, "카드뉴스 참고 이미지 추가 실패");
        return false;
      }
    },
    async openDeck(deckId) {
      await initIfNeeded();
      if (!deckId) return;
      if (!(cnState.decks || []).some((d) => d.id === deckId)) {
        try {
          const decks = await invoke("load_cardnews_decks");
          cnState.decks = Array.isArray(decks) ? decks : [];
          renderDecksSidebar();
        } catch (_) {}
      }
      selectDeck(deckId);
    },
  };
})();
