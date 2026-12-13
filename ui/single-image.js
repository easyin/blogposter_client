(function (root) {
  "use strict";

  /** Clamps an image count input to an integer in 1..8 (default 1). */
  function clampImageCount(raw) {
    const parsed = parseInt(String(raw ?? ""), 10);
    if (!Number.isFinite(parsed) || parsed < 1) return 1;
    return Math.min(8, parsed);
  }

  /** Builds `ImagePromptInput` payloads for a single prompt repeated `count` times. */
  function buildSingleImagePrompts(promptText, count) {
    const trimmed = String(promptText || "").trim();
    if (!trimmed) return [];
    const total = clampImageCount(count);
    return Array.from({ length: total }, (_, index) => ({
      index,
      prompt: trimmed,
      caption: `생성 이미지 ${index + 1}`,
      ref_image_path: null,
      extra_ref_paths: [],
      aspect_ratio: null,
      width: null,
      height: null,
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
    if (provider === "antigravity") {
      return "기본 할당량";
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
    openSettingsModal,
    presentParsedError,
    appendLog,
    getMotion,
    loadModelsForProvider,
  } = window.BlogPosterBridge;

  const MAX_RESULTS = 40;
  let itemSeq = 1;

  const els = {
    alertBanner: document.getElementById("si-alert-banner"),
    alertTitle: document.getElementById("si-alert-title"),
    alertBody: document.getElementById("si-alert-body"),
    alertCloseBtn: document.getElementById("si-alert-close-btn"),
    openSettingsBtn: document.getElementById("si-open-settings-btn"),
    providerSelect: document.getElementById("si-provider-select"),
    modelSelect: document.getElementById("si-model-select"),
    refreshModelsBtn: document.getElementById("si-refresh-models-btn"),
    priceBadge: document.getElementById("si-price-badge"),
    countSelect: document.getElementById("si-count-select"),
    promptInput: document.getElementById("si-prompt-input"),
    generateBtn: document.getElementById("si-generate-btn"),
    cancelBtn: document.getElementById("si-cancel-btn"),
    statusText: document.getElementById("si-status-text"),
    progressWrap: document.getElementById("si-progress-wrap"),
    progressFill: document.getElementById("si-progress-fill"),
    progressStage: document.getElementById("si-progress-stage"),
    resultsSection: document.getElementById("si-results-section"),
    resultsCount: document.getElementById("si-results-count"),
    exportAllBtn: document.getElementById("si-export-all-btn"),
    clearResultsBtn: document.getElementById("si-clear-results-btn"),
    resultsGrid: document.getElementById("si-results-grid"),
    lightboxModal: document.getElementById("si-lightbox-modal"),
    lightboxTitle: document.getElementById("si-lightbox-title"),
    lightboxSaveBtn: document.getElementById("si-lightbox-save-btn"),
    lightboxCloseBtn: document.getElementById("si-lightbox-close-btn"),
    lightboxImg: document.getElementById("si-lightbox-img"),
    lightboxPrompt: document.getElementById("si-lightbox-prompt"),
  };

  const siState = {
    initialized: false,
    busy: false,
    cancelRequested: false,
    provider: "antigravity",
    model: "",
    count: 1,
    progressPct: 0,
    items: [], // { uid, path, prompt, provider, model, width, height, thumb_data_url, fullDataUrl }
    priceCache: new Map(), // "provider:model" -> ModelPriceResult
    lightboxUid: null,
  };

  function showAlert(title, message) {
    if (!els.alertBanner) return;
    els.alertTitle.textContent = title;
    els.alertBody.textContent = message;
    els.alertBanner.classList.remove("hidden");
  }

  function clearAlert() {
    els.alertBanner?.classList.add("hidden");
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
  }

  function setBusy(busy) {
    siState.busy = Boolean(busy);
    if (!busy) siState.cancelRequested = false;

    const disable = siState.busy;
    if (els.providerSelect) els.providerSelect.disabled = disable;
    if (els.modelSelect) {
      els.modelSelect.disabled = disable || siState.provider === "antigravity";
    }
    if (els.refreshModelsBtn) els.refreshModelsBtn.disabled = disable;
    if (els.countSelect) els.countSelect.disabled = disable;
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
    const cacheKey = `${provider}:${model}`;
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
        width: modelMeta?.default_width || 1024,
        height: modelMeta?.default_height || 768,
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
      siState.provider && siState.provider !== "web"
        ? siState.provider
        : sharedState.imageProvider !== "web"
          ? sharedState.imageProvider
          : "antigravity";
    let targetProvider = resolveEffectiveImageProvider(preferred);
    if (targetProvider === "web") targetProvider = "antigravity";
    siState.provider = targetProvider;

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
    if ((forceModels || models.length === 0) && typeof loadModelsForProvider === "function") {
      await loadModelsForProvider(targetProvider, { force: forceModels, updateBlogUi: false });
      if (siState.provider !== targetProvider) return;
      models = sharedState.imageModelsByProvider?.[targetProvider] || [];
    }

    els.modelSelect.innerHTML = "";
    if (targetProvider === "antigravity") {
      const opt = document.createElement("option");
      opt.value = "antigravity-cli";
      opt.textContent = "Antigravity CLI 내장 이미지";
      els.modelSelect.appendChild(opt);
      siState.model = "antigravity-cli";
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
    els.resultsSection.classList.toggle("hidden", count === 0);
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

      const folderBtn = document.createElement("button");
      folderBtn.type = "button";
      folderBtn.className = "btn btn-secondary btn-sm";
      folderBtn.textContent = "폴더 열기";
      folderBtn.addEventListener("click", () => void openItemFolder(item));

      actions.append(saveBtn, folderBtn);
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
    const prompts = buildSingleImagePrompts(promptText, count);
    const provider = siState.provider === "web" ? "antigravity" : siState.provider;
    const model = provider === "antigravity" ? null : siState.model || null;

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
        model: res.model || model || "antigravity-cli",
        width: res.width || 0,
        height: res.height || 0,
        thumb_data_url: res.thumb_data_url || "",
        fullDataUrl: null,
      }));

      siState.items = [...newItems, ...siState.items].slice(0, MAX_RESULTS);
      renderResults();
      setProgress(100, `완료 (${newItems.length}장 생성됨)`, true);
      setStatus(`${newItems.length}장 생성 완료`);
      appendLog(`단일 이미지 생성 완료: ${provider} (${newItems.length}장)`);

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

  function bindEvents() {
    els.alertCloseBtn?.addEventListener("click", clearAlert);
    els.openSettingsBtn?.addEventListener("click", () => {
      if (typeof openSettingsModal === "function") openSettingsModal();
    });

    els.providerSelect?.addEventListener("change", () => {
      siState.provider = els.providerSelect.value || "antigravity";
      siState.model = "";
      void syncProviderAndModels();
    });

    els.modelSelect?.addEventListener("change", () => {
      siState.model = els.modelSelect.value || "";
      void refreshPriceBadge();
    });

    els.refreshModelsBtn?.addEventListener("click", () => {
      void syncProviderAndModels({ forceModels: true });
    });

    els.countSelect?.addEventListener("change", () => {
      siState.count = clampImageCount(els.countSelect.value);
      void refreshPriceBadge();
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
      siState.items = [];
      closeLightbox();
      renderResults();
      setStatus("");
    });

    els.lightboxCloseBtn?.addEventListener("click", closeLightbox);
    els.lightboxModal?.addEventListener("click", (e) => {
      if (e.target === els.lightboxModal) closeLightbox();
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
      await syncProviderAndModels();
      els.promptInput?.focus();
    },
    onSharedStateChanged() {
      if (!siState.initialized) return;
      void syncProviderAndModels();
    },
  };
})(typeof window !== "undefined" ? window : globalThis);
