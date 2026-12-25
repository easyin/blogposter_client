(function (root) {
  "use strict";

  /** Clamps an image count input to an integer in 1..8 (default 1). */
  function clampImageCount(raw) {
    const parsed = parseInt(String(raw ?? ""), 10);
    if (!Number.isFinite(parsed) || parsed < 1) return 1;
    return Math.min(8, parsed);
  }

  const ASPECT_PRESETS = {
    auto: { aspect_ratio: null, width: null, height: null },
    "1:1": { aspect_ratio: "1:1", width: 1024, height: 1024 },
    "4:5": { aspect_ratio: "4:5", width: 1024, height: 1280 },
    "16:9": { aspect_ratio: "16:9", width: 1280, height: 720 },
    "9:16": { aspect_ratio: "9:16", width: 720, height: 1280 },
  };

  /** Resolves an aspect ratio preset key into aspect_ratio, width, and height. */
  function resolveAspectPreset(raw) {
    const key = String(raw || "auto").trim();
    return ASPECT_PRESETS[key] || ASPECT_PRESETS.auto;
  }

  /** Builds `ImagePromptInput` payloads for a single prompt repeated `count` times. */
  function buildSingleImagePrompts(promptText, count, opts = {}) {
    const trimmed = String(promptText || "").trim();
    if (!trimmed) return [];
    const total = clampImageCount(count);
    const preset = resolveAspectPreset(opts?.aspectRatio);
    const refPath = typeof opts?.refImagePath === "string" && opts.refImagePath.trim()
      ? opts.refImagePath.trim()
      : null;
    return Array.from({ length: total }, (_, index) => ({
      index,
      prompt: trimmed,
      caption: `생성 이미지 ${index + 1}`,
      ref_image_path: refPath,
      extra_ref_paths: [],
      aspect_ratio: preset.aspect_ratio,
      width: preset.width,
      height: preset.height,
    }));
  }

  /** Parses "(done/total)" progress strings into a monotonic 15..95% value. */
  function parseImageProgressPct(msg, prevPct = 0) {
    const prev = Math.max(0, Math.min(100, Number(prevPct) || 0));
    const match = String(msg || "").match(/\((\d+)\s*\/\s*(\d+)\)/);
    if (!match) return prev;
    const done = parseInt(match[1], 10);
    const total = parseInt(match[2], 10);
    if (!Number.isFinite(done) || !Number.isFinite(total) || total <= 0) return prev;
    const ratio = Math.max(0, Math.min(1, done / total));
    const next = 15 + Math.round(ratio * 80);
    return Math.max(prev, next);
  }

  function formatUsdPrice(usd) {
    const n = Number(usd);
    if (!Number.isFinite(n)) return "-";
    if (Math.abs(n) < 0.01 && n !== 0) return `$${n.toFixed(4)}`;
    return `$${n.toFixed(3)}`;
  }

  /** Formats the estimated price badge text for the chosen provider, model, and count. */
  function formatSingleImagePrice({ provider, count, modelMeta, livePrice } = {}) {
    if (provider !== "kie" && provider !== "deapi") {
      return "API 키 설정 필요";
    }
    const n = clampImageCount(count);
    if (provider === "kie") {
      const unitCredits = Number.isFinite(livePrice?.unit_credits)
        ? livePrice.unit_credits
        : modelMeta?.approx_credits;
      const unitUsd = Number.isFinite(livePrice?.unit_price_usd)
        ? livePrice.unit_price_usd
        : modelMeta?.approx_price_usd;
      if (Number.isFinite(unitCredits) && unitCredits > 0) {
        const totalCr = Math.round(unitCredits * n * 10) / 10;
        const usdPart = Number.isFinite(unitUsd)
          ? ` (${formatUsdPrice(unitUsd * n)})`
          : "";
        return `${n}장 약 ${totalCr}cr${usdPart}`;
      }
      if (Number.isFinite(unitUsd)) {
        return `${n}장 약 ${formatUsdPrice(unitUsd * n)}`;
      }
      return `${n}장 (단가 확인 중)`;
    }

    const unitUsd = Number.isFinite(livePrice?.unit_price_usd)
      ? livePrice.unit_price_usd
      : modelMeta?.approx_price_usd;
    if (Number.isFinite(unitUsd)) {
      return `${n}장 약 ${formatUsdPrice(unitUsd * n)}`;
    }
    return `${n}장 (단가 조회 중)`;
  }

  /** Extracts the parent directory from a POSIX or Windows file path. */
  function parentDirOfPath(filePath) {
    const s = String(filePath || "").trim();
    if (!s) return "";
    const sepIdx = Math.max(s.lastIndexOf("/"), s.lastIndexOf("\\"));
    if (sepIdx <= 0) return sepIdx === 0 ? s.slice(0, 1) : "";
    return s.slice(0, sepIdx);
  }

  /** Builds a deterministic export filename for single-image results. */
  function makeExportFilename(stamp, index) {
    const safeStamp = String(stamp || Date.now()).replace(/[^a-zA-Z0-9_-]/g, "") || "img";
    const num = String((Number(index) || 0) + 1).padStart(2, "0");
    return `single_${safeStamp}_${num}.jpg`;
  }

  const pureExports = {
    ASPECT_PRESETS,
    resolveAspectPreset,
    clampImageCount,
    buildSingleImagePrompts,
    parseImageProgressPct,
    formatSingleImagePrice,
    parentDirOfPath,
    makeExportFilename,
  };

  if (typeof module !== "undefined" && module.exports) {
    module.exports = pureExports;
  }

  if (typeof window === "undefined" || !window.BlogPosterBridge) {
    return;
  }

  const {
    invoke,
    listen,
    state: sharedState,
    isProviderConfigured,
    getSelectedImageModel,
    resolveEffectiveImageProvider,
    reportTrayProgress,
    notifyCompletionIfUnfocused,
    presentParsedError,
    showAlert: bridgeShowAlert,
    clearAlert: bridgeClearAlert,
    showToast,
    attachImageToBlog,
    attachImageToCardNews,
    syncTopbarForActiveTab,
    appendLog,
    getMotion,
    loadModelsForProvider,
  } = window.BlogPosterBridge;

  const MAX_RESULTS = 40;
  const HISTORY_KEY = "blogposter.singleImageHistory";
  let itemSeq = 1;

  const els = {
    providerSelect: document.getElementById("si-provider-select"),
    modelSelect: document.getElementById("si-model-select"),
    refreshModelsBtn: document.getElementById("si-refresh-models-btn"),
    priceBadge: document.getElementById("si-price-badge"),
    aspectSelect: document.getElementById("si-aspect-select"),
    countSelect: document.getElementById("si-count-select"),
    pickRefBtn: document.getElementById("si-pick-ref-btn"),
    refPreview: document.getElementById("si-ref-preview"),
    refThumb: document.getElementById("si-ref-thumb"),
    refName: document.getElementById("si-ref-name"),
    clearRefBtn: document.getElementById("si-clear-ref-btn"),
    promptInput: document.getElementById("si-prompt-input"),
    generateBtn: document.getElementById("si-generate-btn"),
    cancelBtn: document.getElementById("si-cancel-btn"),
    statusText: document.getElementById("si-status-text"),
    progressWrap: document.getElementById("si-progress-wrap"),
    progressFill: document.getElementById("si-progress-fill"),
    progressStage: document.getElementById("si-progress-stage"),
    resultsSection: document.getElementById("si-results-section"),
    resultsCount: document.getElementById("si-results-count"),
    emptyState: document.getElementById("si-empty-state"),
    exportAllBtn: document.getElementById("si-export-all-btn"),
    clearResultsBtn: document.getElementById("si-clear-results-btn"),
    resultsGrid: document.getElementById("si-results-grid"),
    lightboxModal: document.getElementById("si-lightbox-modal"),
    lightboxTitle: document.getElementById("si-lightbox-title"),
    lightboxToBlogBtn: document.getElementById("si-lightbox-to-blog-btn"),
    lightboxToCnBtn: document.getElementById("si-lightbox-to-cn-btn"),
    lightboxSaveBtn: document.getElementById("si-lightbox-save-btn"),
    lightboxCloseBtn: document.getElementById("si-lightbox-close-btn"),
    lightboxImg: document.getElementById("si-lightbox-img"),
    lightboxPrompt: document.getElementById("si-lightbox-prompt"),
  };

  const siState = {
    initialized: false,
    historyLoaded: false,
    busy: false,
    cancelRequested: false,
    provider: "deapi",
    model: "",
    aspectRatio: "auto",
    count: 1,
    refImagePath: null,
    refThumbUrl: "",
    progressPct: 0,
    items: [], // { uid, path, prompt, provider, model, width, height, thumb_data_url, fullDataUrl }
    priceCache: new Map(), // "provider:model" -> ModelPriceResult
    lightboxUid: null,
    confirmClear: false,
    confirmClearTimer: null,
  };

  function showAlert(title, message) {
    if (typeof bridgeShowAlert === "function") {
      bridgeShowAlert({ level: "err", title, message });
    }
  }

  function clearAlert() {
    if (typeof bridgeClearAlert === "function") {
      bridgeClearAlert();
    }
  }

  function saveHistory() {
    try {
      const compact = siState.items.slice(0, MAX_RESULTS).map((it) => ({
        uid: it.uid,
        path: it.path,
        prompt: it.prompt,
        provider: it.provider,
        model: it.model,
        width: it.width,
        height: it.height,
      }));
      localStorage.setItem(HISTORY_KEY, JSON.stringify(compact));
    } catch (_) {}
  }

  async function loadHistoryIfNeeded() {
    if (siState.historyLoaded) return;
    siState.historyLoaded = true;
    let saved = [];
    try {
      const raw = localStorage.getItem(HISTORY_KEY);
      saved = raw ? JSON.parse(raw) : [];
    } catch (_) {
      saved = [];
    }
    if (!Array.isArray(saved) || saved.length === 0) return;

    siState.items = saved
      .filter((it) => it && typeof it.path === "string" && it.path.trim())
      .slice(0, MAX_RESULTS)
      .map((it) => ({
        uid: it.uid || `si_${Date.now()}_${itemSeq++}`,
        path: it.path,
        prompt: it.prompt || "",
        provider: it.provider || "",
        model: it.model || "",
        width: it.width || 0,
        height: it.height || 0,
        thumb_data_url: "",
        fullDataUrl: null,
      }));
    renderResults();

    let pruned = false;
    await Promise.allSettled(
      siState.items.map(async (item) => {
        try {
          const thumb = await invoke("read_image_thumbnail", { path: item.path });
          if (thumb) {
            item.thumb_data_url = thumb;
            const imgEl = els.resultsGrid?.querySelector(`img[data-uid="${item.uid}"]`);
            if (imgEl && !item.fullDataUrl) imgEl.src = thumb;
          }
        } catch (_) {
          item._missing = true;
          pruned = true;
        }
      })
    );
    if (pruned) {
      siState.items = siState.items.filter((it) => !it._missing);
      saveHistory();
      renderResults();
    }
  }

  function renderRefImageUi() {
    if (!els.refPreview) return;
    if (!siState.refImagePath) {
      els.refPreview.classList.add("hidden");
      return;
    }
    els.refPreview.classList.remove("hidden");
    if (els.refThumb) els.refThumb.src = siState.refThumbUrl || "";
    if (els.refName) {
      els.refName.textContent = siState.refImagePath.split(/[\\/]/).pop() || siState.refImagePath;
      els.refName.title = siState.refImagePath;
    }
  }

  function getTopbarImageLabel() {
    const provTitleMap = { deapi: "deAPI", kie: "Kie.ai" };
    const provLabel = provTitleMap[siState.provider] || "이미지 API 미설정";
    if (siState.model) {
      return `${provLabel} · ${siState.model}`;
    }
    return provLabel;
  }

  function setStatus(text, isError = false) {
    if (!els.statusText) return;
    els.statusText.textContent = text;
    els.statusText.classList.toggle("is-error", isError);
  }

  function setProgress(pct, stageText, visible = true) {
    if (!els.progressWrap) return;
    els.progressWrap.classList.toggle("hidden", !visible);
    const clamped = Math.max(0, Math.min(100, Number(pct) || 0));
    siState.progressPct = clamped;
    if (els.progressFill) {
      els.progressFill.style.transform = `scaleX(${(clamped / 100).toFixed(4)})`;
    }
    if (els.progressStage && stageText !== undefined) {
      els.progressStage.textContent = stageText;
    }
    reportTrayProgress?.(
      "single-image",
      visible && siState.busy && clamped < 100 ? clamped : null,
      stageText
    );
  }

  function setBusy(busy) {
    siState.busy = Boolean(busy);
    if (!siState.busy) {
      siState.cancelRequested = false;
      reportTrayProgress?.("single-image", null);
    }

    const disable = siState.busy;
    if (els.providerSelect) els.providerSelect.disabled = disable;
    if (els.modelSelect) {
      els.modelSelect.disabled = disable || (!isProviderConfigured("deapi") && !isProviderConfigured("kie"));
    }
    if (els.refreshModelsBtn) els.refreshModelsBtn.disabled = disable;
    if (els.aspectSelect) els.aspectSelect.disabled = disable;
    if (els.countSelect) els.countSelect.disabled = disable;
    if (els.pickRefBtn) els.pickRefBtn.disabled = disable;
    if (els.clearRefBtn) els.clearRefBtn.disabled = disable;
    if (els.promptInput) els.promptInput.disabled = disable;
    if (els.generateBtn) els.generateBtn.disabled = disable;
    if (els.exportAllBtn) els.exportAllBtn.disabled = disable;
    if (els.clearResultsBtn) els.clearResultsBtn.disabled = disable;
    if (els.cancelBtn) {
      els.cancelBtn.classList.toggle("hidden", !disable);
      els.cancelBtn.disabled = !disable || siState.cancelRequested;
    }
  }

  function getSelectedModelMeta() {
    const models = sharedState.imageModelsByProvider?.[siState.provider] || [];
    return models.find((m) => m.id === siState.model) || null;
  }

  async function refreshPriceBadge({ force = false } = {}) {
    if (!els.priceBadge) return;
    const provider = siState.provider;
    const model = siState.model;
    const count = clampImageCount(els.countSelect?.value || siState.count);
    const modelMeta = getSelectedModelMeta();
    const preset = resolveAspectPreset(els.aspectSelect?.value || siState.aspectRatio);
    const width = preset.width || modelMeta?.default_width || 1024;
    const height = preset.height || modelMeta?.default_height || 768;
    const cacheKey = `${provider}:${model}:${width}x${height}`;
    const cachedPrice = !force ? siState.priceCache.get(cacheKey) || null : null;

    els.priceBadge.textContent = formatSingleImagePrice({
      provider,
      count,
      modelMeta,
      livePrice: cachedPrice,
    });

    if (provider !== "deapi" || !model || cachedPrice) {
      return;
    }

    try {
      const priceRes = await invoke("get_image_model_price", {
        provider,
        model,
        width,
        height,
        steps: modelMeta?.default_steps || 4,
        guidance: modelMeta?.default_guidance ?? null,
      });
      siState.priceCache.set(cacheKey, priceRes);
      if (siState.provider === provider && siState.model === model) {
        els.priceBadge.textContent = formatSingleImagePrice({
          provider,
          count: clampImageCount(els.countSelect?.value || siState.count),
          modelMeta: getSelectedModelMeta(),
          livePrice: priceRes,
        });
      }
    } catch (_) {
      // Keep the fallback badge text when live price lookup fails.
    }
  }

  async function syncProviderAndModels({ forceModels = false } = {}) {
    if (!els.providerSelect || !els.modelSelect) return;
    const hasDeapi = isProviderConfigured("deapi");
    const hasKie = isProviderConfigured("kie");

    const preferred =
      siState.provider && siState.provider !== "web" && siState.provider !== "antigravity"
        ? siState.provider
        : sharedState.imageProvider !== "web"
          ? sharedState.imageProvider
          : "deapi";
    let targetProvider = resolveEffectiveImageProvider(preferred);
    if (targetProvider === "web") {
      targetProvider = hasDeapi ? "deapi" : hasKie ? "kie" : "deapi";
    }
    siState.provider = targetProvider;

    const options = [
      { value: "deapi", label: hasDeapi ? "deAPI (API 연결됨)" : "deAPI (API 키 미설정)", disabled: !hasDeapi },
      { value: "kie", label: hasKie ? "Kie.ai (API 연결됨)" : "Kie.ai (API 키 미설정)", disabled: !hasKie },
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
    if ((forceModels || models.length === 0) && typeof loadModelsForProvider === "function") {
      await loadModelsForProvider(targetProvider, { force: forceModels, updateBlogUi: false });
      if (siState.provider !== targetProvider) return;
      models = sharedState.imageModelsByProvider?.[targetProvider] || [];
    }

    els.modelSelect.innerHTML = "";
    if (!hasDeapi && !hasKie) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "API 키 설정 필요 (deAPI / Kie.ai)";
      els.modelSelect.appendChild(opt);
      siState.model = "";
      els.modelSelect.disabled = true;
    } else {
      els.modelSelect.disabled = siState.busy;
      for (const m of models) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.description ? `${m.name} — ${m.description}` : m.name;
        els.modelSelect.appendChild(opt);
      }
      const chosen =
        (models.some((m) => m.id === siState.model) ? siState.model : null) ||
        getSelectedImageModel(targetProvider) ||
        models[0]?.id ||
        "";
      siState.model = chosen;
      if (chosen) els.modelSelect.value = chosen;
    }

    void refreshPriceBadge({ force: forceModels });
    syncTopbarForActiveTab?.();
  }

  async function hydrateFullPreview(item) {
    if (!item?.path || item.fullDataUrl) return item?.fullDataUrl || item?.thumb_data_url || "";
    try {
      const dataUrl = await invoke("read_image_data_url", { path: item.path });
      if (dataUrl) {
        item.fullDataUrl = dataUrl;
        const imgEl = els.resultsGrid?.querySelector(`img[data-uid="${item.uid}"]`);
        if (imgEl) imgEl.src = dataUrl;
        if (siState.lightboxUid === item.uid && els.lightboxImg) {
          els.lightboxImg.src = dataUrl;
        }
        return dataUrl;
      }
    } catch (_) {
      // Keep thumbnail fallback if full preview read fails.
    }
    return item.thumb_data_url || "";
  }

  function openLightbox(uid) {
    const item = siState.items.find((it) => it.uid === uid);
    if (!item || !els.lightboxModal) return;
    siState.lightboxUid = uid;
    if (els.lightboxTitle) {
      els.lightboxTitle.textContent = `${item.provider} · ${item.model} (${item.width}×${item.height})`;
    }
    if (els.lightboxImg) {
      els.lightboxImg.src = item.fullDataUrl || item.thumb_data_url || "";
    }
    if (els.lightboxPrompt) {
      els.lightboxPrompt.textContent = item.prompt || "";
    }
    els.lightboxModal.classList.remove("hidden");
    if (!item.fullDataUrl) {
      void hydrateFullPreview(item);
    }
  }

  function closeLightbox() {
    siState.lightboxUid = null;
    els.lightboxModal?.classList.add("hidden");
  }

  async function exportItems(items) {
    if (!items.length || siState.busy) return;
    try {
      const folder = await invoke("pick_export_folder");
      if (!folder) return;

      const stamp = Date.now();
      const files = items.map((item, idx) => ({
        filename: makeExportFilename(stamp, idx),
        data_url: null,
        source_path: item.path,
      }));
      const res = await invoke("export_cardnews_files", {
        destDir: folder,
        files,
        captionText: null,
      });
      setStatus(`저장 완료 (${res.file_count}개 파일)`);
      showToast?.(`이미지 ${res.file_count}개 파일을 저장했습니다.`);
      appendLog(`단일 이미지 저장 완료: ${res.export_dir} (${res.file_count}개)`);
      await invoke("open_folder_path", { path: res.export_dir });
    } catch (err) {
      const parsed = presentParsedError(err, "이미지 저장 실패");
      showAlert("이미지 저장 실패", parsed?.friendly || String(err));
      setStatus("저장 실패", true);
    }
  }

  async function openItemFolder(item) {
    const dir = parentDirOfPath(item?.path);
    if (!dir) return;
    try {
      await invoke("open_folder_path", { path: dir });
    } catch (err) {
      const parsed = presentParsedError(err, "폴더 열기 실패");
      showAlert("폴더 열기 실패", parsed?.friendly || String(err));
    }
  }

  function renderResults() {
    if (!els.resultsSection || !els.resultsGrid || !els.resultsCount) return;
    const count = siState.items.length;
    els.resultsSection.classList.remove("hidden");
    els.emptyState?.classList.toggle("hidden", count > 0);
    els.resultsGrid.classList.toggle("hidden", count === 0);
    els.exportAllBtn?.classList.toggle("hidden", count === 0);
    els.clearResultsBtn?.classList.toggle("hidden", count === 0);
    els.resultsCount.textContent = `${count}장`;
    els.resultsGrid.innerHTML = "";

    for (const item of siState.items) {
      const card = document.createElement("article");
      card.className = "si-result-card";

      const thumbBtn = document.createElement("button");
      thumbBtn.type = "button";
      thumbBtn.className = "si-result-thumb-btn";
      thumbBtn.title = "크게 보기";
      thumbBtn.addEventListener("click", () => openLightbox(item.uid));

      const img = document.createElement("img");
      img.className = "si-result-img";
      img.dataset.uid = item.uid;
      img.alt = item.prompt || "생성된 이미지";
      img.src = item.fullDataUrl || item.thumb_data_url || "";
      thumbBtn.appendChild(img);

      const meta = document.createElement("div");
      meta.className = "si-result-meta";
      meta.textContent = `${item.provider} · ${item.model} · ${item.width}×${item.height}`;

      const promptP = document.createElement("p");
      promptP.className = "si-result-prompt";
      promptP.textContent = item.prompt;
      promptP.title = item.prompt;

      const actions = document.createElement("div");
      actions.className = "si-result-actions";

      const saveBtn = document.createElement("button");
      saveBtn.type = "button";
      saveBtn.className = "btn btn-primary btn-sm";
      saveBtn.textContent = "저장";
      saveBtn.addEventListener("click", () => void exportItems([item]));

      const toBlogBtn = document.createElement("button");
      toBlogBtn.type = "button";
      toBlogBtn.className = "btn btn-secondary btn-sm";
      toBlogBtn.textContent = "블로그 첨부";
      toBlogBtn.addEventListener("click", () => {
        attachImageToBlog?.(item.path, {
          thumb: item.thumb_data_url || item.fullDataUrl || "",
          title: item.prompt ? item.prompt.slice(0, 32) : "단일 생성 이미지",
        });
      });

      const folderBtn = document.createElement("button");
      folderBtn.type = "button";
      folderBtn.className = "btn btn-ghost btn-sm";
      folderBtn.textContent = "폴더";
      folderBtn.title = "생성된 폴더 열기";
      folderBtn.addEventListener("click", () => void openItemFolder(item));

      actions.append(saveBtn, toBlogBtn, folderBtn);
      card.append(thumbBtn, meta, promptP, actions);
      els.resultsGrid.appendChild(card);
    }
  }

  async function generateImages() {
    if (siState.busy) return;
    clearAlert();

    const promptText = String(els.promptInput?.value || "").trim();
    if (!promptText) {
      setStatus("프롬프트를 입력해 주세요.", true);
      getMotion()?.springShake(els.promptInput);
      els.promptInput?.focus();
      return;
    }

    const count = clampImageCount(els.countSelect?.value || siState.count);
    siState.count = count;
    const aspectRatio = els.aspectSelect?.value || siState.aspectRatio || "auto";
    siState.aspectRatio = aspectRatio;
    const prompts = buildSingleImagePrompts(promptText, count, {
      aspectRatio,
      refImagePath: siState.refImagePath,
    });
    const provider = siState.provider === "kie" ? "kie" : "deapi";
    if (!isProviderConfigured(provider)) {
      showToast("설정에서 deAPI 또는 Kie.ai API 키를 먼저 등록해 주세요.");
      openSettingsModal?.();
      return;
    }
    const model = siState.model || null;

    setBusy(true);
    setStatus(`${count}장 생성 중...`);
    setProgress(12, `[${provider}] ${count}장 이미지 생성 준비 중...`, true);

    try {
      const results = await invoke("generate_ai_images", {
        provider,
        model,
        prompts,
      });
      const list = Array.isArray(results) ? results : [];
      const newItems = list.map((res) => ({
        uid: `si_${Date.now()}_${itemSeq++}`,
        path: res.path,
        prompt: res.prompt || promptText,
        provider: res.provider || provider,
        model: res.model || model || "",
        width: res.width || 0,
        height: res.height || 0,
        thumb_data_url: res.thumb_data_url || "",
        fullDataUrl: null,
      }));

      siState.items = [...newItems, ...siState.items].slice(0, MAX_RESULTS);
      saveHistory();
      renderResults();
      setProgress(100, `완료 (${newItems.length}장 생성됨)`, true);
      setStatus(`${newItems.length}장 생성 완료`);
      appendLog(`단일 이미지 생성 완료: ${provider} (${newItems.length}장)`);
      notifyCompletionIfUnfocused(
        "BlogPoster — 이미지 생성 완료",
        `${newItems.length}장의 이미지 생성이 완료되었습니다.`
      );

      for (const item of newItems) {
        void hydrateFullPreview(item);
      }
    } catch (err) {
      const parsed = presentParsedError(err, "이미지 생성 실패");
      if (parsed?.code === "CANCELLED") {
        setStatus("생성이 중단되었습니다.");
        setProgress(0, "생성이 중단되었습니다.", false);
      } else {
        const msg = parsed?.detail ? `${parsed.friendly}\n(${parsed.detail})` : parsed?.friendly || String(err);
        showAlert("이미지 생성 실패", msg);
        setStatus("생성 실패", true);
        setProgress(0, "", false);
      }
    } finally {
      setBusy(false);
    }
  }

  async function cancelGeneration() {
    if (!siState.busy || siState.cancelRequested) return;
    siState.cancelRequested = true;
    if (els.cancelBtn) els.cancelBtn.disabled = true;
    setStatus("생성 중단 요청 중...");
    try {
      await invoke("cancel_active_task");
    } catch (_) {
      // Ignore cancel dispatch errors.
    }
  }

  function resetClearConfirm() {
    clearTimeout(siState.confirmClearTimer);
    siState.confirmClear = false;
    if (els.clearResultsBtn) {
      els.clearResultsBtn.textContent = "비우기";
    }
  }

  function bindEvents() {
    els.providerSelect?.addEventListener("change", () => {
      siState.provider = els.providerSelect.value || "deapi";
      siState.model = "";
      void syncProviderAndModels();
    });

    els.modelSelect?.addEventListener("change", () => {
      siState.model = els.modelSelect.value || "";
      void refreshPriceBadge();
      syncTopbarForActiveTab?.();
    });

    els.refreshModelsBtn?.addEventListener("click", () => {
      void syncProviderAndModels({ forceModels: true });
    });

    els.aspectSelect?.addEventListener("change", () => {
      siState.aspectRatio = els.aspectSelect.value || "auto";
      void refreshPriceBadge();
    });

    els.countSelect?.addEventListener("change", () => {
      siState.count = clampImageCount(els.countSelect.value);
      void refreshPriceBadge();
    });

    els.pickRefBtn?.addEventListener("click", async () => {
      if (siState.busy) return;
      try {
        const files = await invoke("pick_images");
        if (!Array.isArray(files) || files.length === 0) return;
        const chosen = files[0];
        siState.refImagePath = chosen;
        siState.refThumbUrl = "";
        renderRefImageUi();
        try {
          const thumb = await invoke("read_image_thumbnail", { path: chosen });
          if (thumb && siState.refImagePath === chosen) {
            siState.refThumbUrl = thumb;
            renderRefImageUi();
          }
        } catch (_) {}
      } catch (err) {
        const parsed = presentParsedError(err, "참고 이미지 선택 실패");
        showAlert("참고 이미지 선택 실패", parsed?.friendly || String(err));
      }
    });

    els.clearRefBtn?.addEventListener("click", () => {
      if (siState.busy) return;
      siState.refImagePath = null;
      siState.refThumbUrl = "";
      renderRefImageUi();
    });

    els.promptInput?.addEventListener("keydown", (e) => {
      if (e.isComposing || e.keyCode === 229) return;
      if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
        e.preventDefault();
        void generateImages();
      }
    });

    els.generateBtn?.addEventListener("click", () => void generateImages());
    els.cancelBtn?.addEventListener("click", () => void cancelGeneration());

    els.exportAllBtn?.addEventListener("click", () => void exportItems(siState.items));
    els.clearResultsBtn?.addEventListener("click", () => {
      if (siState.busy) return;
      if (!siState.confirmClear) {
        siState.confirmClear = true;
        if (els.clearResultsBtn) els.clearResultsBtn.textContent = "정말 비울까요?";
        clearTimeout(siState.confirmClearTimer);
        siState.confirmClearTimer = setTimeout(resetClearConfirm, 3000);
        return;
      }
      resetClearConfirm();
      siState.items = [];
      saveHistory();
      closeLightbox();
      renderResults();
      setStatus("");
      showToast?.("생성된 이미지 목록을 비웠습니다.");
    });

    els.lightboxCloseBtn?.addEventListener("click", closeLightbox);
    els.lightboxModal?.addEventListener("click", (e) => {
      if (e.target === els.lightboxModal) closeLightbox();
    });
    els.lightboxToBlogBtn?.addEventListener("click", () => {
      const item = siState.items.find((it) => it.uid === siState.lightboxUid);
      if (item) {
        attachImageToBlog?.(item.path, {
          thumb: item.thumb_data_url || item.fullDataUrl || "",
          title: item.prompt ? item.prompt.slice(0, 32) : "단일 생성 이미지",
        });
      }
    });
    els.lightboxToCnBtn?.addEventListener("click", () => {
      const item = siState.items.find((it) => it.uid === siState.lightboxUid);
      if (item) {
        void attachImageToCardNews?.(
          item.path,
          item.prompt ? item.prompt.slice(0, 20) : "단일 생성 이미지"
        );
      }
    });
    els.lightboxSaveBtn?.addEventListener("click", () => {
      const item = siState.items.find((it) => it.uid === siState.lightboxUid);
      if (item) void exportItems([item]);
    });
    window.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && siState.lightboxUid) {
        closeLightbox();
      }
    });

    listen("image-progress", (event) => {
      if (!siState.busy) return;
      const msg = String(event.payload || "").trim();
      if (!msg) return;
      const nextPct = parseImageProgressPct(msg, siState.progressPct);
      setProgress(nextPct, msg, true);
      setStatus(msg);
    });
  }

  window.SingleImageStudio = {
    async onActivate() {
      if (!siState.initialized) {
        siState.initialized = true;
        bindEvents();
      }
      await loadHistoryIfNeeded();
      await syncProviderAndModels();
      syncTopbarForActiveTab?.();
      els.promptInput?.focus();
    },
    onSharedStateChanged() {
      if (!siState.initialized) return;
      void syncProviderAndModels();
    },
    getTopbarImageLabel,
  };
})(typeof window !== "undefined" ? window : globalThis);
