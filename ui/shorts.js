(function (root, factory) {
  const pure = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = pure;
  }
  if (root) {
    root.ShortsPure = pure;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const CUSTOM_MODEL_VALUE = "__custom__";
  const DEFAULT_SHORTS_MODEL = "veo3_fast";

  function hasKieApiKey(imageSettings) {
    return Boolean(String(imageSettings?.kie_api_key || "").trim());
  }

  function resolveEffectiveShortsModel(selectedValue, customModelInput) {
    const sel = String(selectedValue || "").trim();
    if (sel === CUSTOM_MODEL_VALUE) {
      const custom = String(customModelInput || "").trim();
      return custom || DEFAULT_SHORTS_MODEL;
    }
    return sel || DEFAULT_SHORTS_MODEL;
  }

  function parseHashtagsInput(raw) {
    return String(raw || "")
      .split(/[\s,#]+/)
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 20);
  }

  function formatCaptionWithHashtags(caption, hashtags) {
    const body = String(caption || "").trim();
    const tags = (Array.isArray(hashtags) ? hashtags : [])
      .map((h) => String(h || "").trim().replace(/^#+/, ""))
      .filter(Boolean)
      .map((h) => `#${h.replace(/\s+/g, "")}`);
    if (body && tags.length) return `${body}\n\n${tags.join(" ")}`;
    return body || tags.join(" ");
  }

  function buildQuickShortsProject({
    prompt,
    model,
    aspectRatio = "9:16",
    durationSec = 8,
    withAudio = true,
    businessId = null,
    refImagePath = null,
  }) {
    const cleanPrompt = String(prompt || "").trim();
    const now = Date.now();
    return {
      id: `shorts_${now}`,
      title: cleanPrompt.slice(0, 40) || "새 쇼츠 영상",
      topic: cleanPrompt,
      aspect_ratio: aspectRatio || "9:16",
      model: model || DEFAULT_SHORTS_MODEL,
      duration_sec: Math.min(15, Math.max(4, Number(durationSec) || 8)),
      with_audio: Boolean(withAudio),
      business_id: businessId || null,
      hook_line: "",
      caption: cleanPrompt,
      hashtags: ["쇼츠", "릴스"],
      style_direction: "",
      scenes: [
        {
          index: 0,
          role: "hook",
          duration_sec: Math.min(15, Math.max(4, Number(durationSec) || 8)),
          narration: "",
          on_screen_text: "",
          camera_motion: "",
          visual_prompt: cleanPrompt,
          ref_image_path: refImagePath || null,
          video_path: null,
          video_url: null,
          model: null,
          task_id: null,
          status: "planned",
          error_message: null,
        },
      ],
      created_at: now,
      updated_at: now,
    };
  }

  function countCompletedScenes(project) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    return scenes.filter((s) => Boolean(s?.video_path)).length;
  }

  function filterShortsProjects(projects, query) {
    const list = Array.isArray(projects) ? projects : [];
    const q = String(query || "").trim().toLowerCase();
    if (!q) return list;
    return list.filter((p) => {
      const hay = `${p.title || ""} ${p.topic || ""} ${p.model || ""} ${p.hook_line || ""}`.toLowerCase();
      return hay.includes(q);
    });
  }

  return {
    CUSTOM_MODEL_VALUE,
    DEFAULT_SHORTS_MODEL,
    hasKieApiKey,
    resolveEffectiveShortsModel,
    parseHashtagsInput,
    formatCaptionWithHashtags,
    buildQuickShortsProject,
    countCompletedScenes,
    filterShortsProjects,
  };
});

(function () {
  "use strict";
  if (typeof window === "undefined" || !window.BlogPosterBridge) return;

  const bridge = window.BlogPosterBridge;
  const pure = window.ShortsPure;
  const {
    invoke,
    listen,
    openSettingsModal,
    openExternalSafe,
    presentParsedError,
    showAlert,
    showToast,
    getTextModel,
    getBusinesses,
    getImageSettings,
    saveKieApiKeyQuick,
    renderSidebarEmptyState,
    formatShortTimestamp,
  } = bridge;

  const els = {
    // Sidebar
    projectsCount: document.getElementById("shorts-projects-count"),
    newProjectBtn: document.getElementById("shorts-new-project-btn"),
    searchInput: document.getElementById("shorts-search-input"),
    projectsList: document.getElementById("shorts-projects-list"),

    // Kie.ai Key Gate
    noKeyBanner: document.getElementById("shorts-no-key-banner"),
    kieDocsBtn: document.getElementById("shorts-kie-docs-btn"),
    openSettingsBtn: document.getElementById("shorts-open-settings-btn"),
    inlineKeyInput: document.getElementById("shorts-inline-kie-key"),
    inlineKeySaveBtn: document.getElementById("shorts-inline-kie-save-btn"),
    kieStatusPill: document.getElementById("shorts-kie-status-pill"),
    manageKeyBtn: document.getElementById("shorts-manage-key-btn"),

    // Controls
    modelSelect: document.getElementById("shorts-model-select"),
    customModelWrap: document.getElementById("shorts-custom-model-wrap"),
    customModelInput: document.getElementById("shorts-custom-model-input"),
    priceBadge: document.getElementById("shorts-price-badge"),
    aspectSelect: document.getElementById("shorts-aspect-select"),
    durationSelect: document.getElementById("shorts-duration-select"),
    scenesSelect: document.getElementById("shorts-scenes-select"),
    businessSelect: document.getElementById("shorts-business-select"),
    audioChk: document.getElementById("shorts-audio-chk"),
    pickRefBtn: document.getElementById("shorts-pick-ref-btn"),
    refPreview: document.getElementById("shorts-ref-preview"),
    refThumb: document.getElementById("shorts-ref-thumb"),
    refName: document.getElementById("shorts-ref-name"),
    clearRefBtn: document.getElementById("shorts-clear-ref-btn"),
    topicInput: document.getElementById("shorts-topic-input"),
    instructionsInput: document.getElementById("shorts-instructions-input"),
    planBtn: document.getElementById("shorts-plan-btn"),
    quickGenBtn: document.getElementById("shorts-quick-gen-btn"),
    cancelBtn: document.getElementById("shorts-cancel-btn"),
    statusText: document.getElementById("shorts-status-text"),
    progressWrap: document.getElementById("shorts-progress-wrap"),
    progressFill: document.getElementById("shorts-progress-fill"),
    progressStage: document.getElementById("shorts-progress-stage"),

    // Project / Storyboard / Video Preview
    projectSection: document.getElementById("shorts-project-section"),
    projectHeading: document.getElementById("shorts-project-heading"),
    projectMeta: document.getElementById("shorts-project-meta"),
    confirmToggleBtn: document.getElementById("shorts-confirm-toggle-btn"),
    genAllBtn: document.getElementById("shorts-gen-all-btn"),
    exportBtn: document.getElementById("shorts-export-btn"),
    titleInput: document.getElementById("shorts-title-input"),
    hookInput: document.getElementById("shorts-hook-input"),
    scenesList: document.getElementById("shorts-scenes-list"),
    captionInput: document.getElementById("shorts-caption-input"),
    hashtagsInput: document.getElementById("shorts-hashtags-input"),
    copyCaptionBtn: document.getElementById("shorts-copy-caption-btn"),
    videoPublishBox: document.getElementById("shorts-video-publish-box"),
    manageProfilesBtn: document.getElementById("shorts-manage-profiles-btn"),
    publishBtn: document.getElementById("shorts-publish-btn"),
    uploadHistory: document.getElementById("shorts-upload-history"),
    uploadTargetsList: document.getElementById("shorts-upload-targets-list"),
    uploadProgressRow: document.getElementById("shorts-upload-progress-row"),
    uploadStatusText: document.getElementById("shorts-upload-status-text"),
    uploadResultsList: document.getElementById("shorts-upload-results-list"),
  };

  const sState = {
    initialized: false,
    models: [],
    projects: [],
    activeProject: null,
    refImagePath: null,
    busy: false,
    publishBusy: false,
    videoUrlCache: new Map(),
    saveTimer: null,
    uploadTargets: [
      { id: "sh_t_1", enabled: true, platform: "youtube", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_2", enabled: false, platform: "tiktok", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_3", enabled: false, platform: "instagram", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_4", enabled: false, platform: "threads", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
      { id: "sh_t_5", enabled: false, platform: "naver_tv", profile_id: "", visibility: "public", authText: "미확인", authCls: "pill-neutral" },
    ],
  };

  const VIDEO_PLATFORMS = [
    { id: "youtube", label: "유튜브 (Shorts)" },
    { id: "tiktok", label: "틱톡" },
    { id: "instagram", label: "인스타그램 (릴스)" },
    { id: "threads", label: "쓰레드" },
    { id: "naver_tv", label: "네이버TV" },
  ];

  function renderVideoPublishUi() {
    const proj = sState.activeProject;
    if (!proj) return;
    if (els.confirmToggleBtn) {
      const isConf = Boolean(proj.confirmed);
      els.confirmToggleBtn.textContent = isConf ? "✓ 발행 승인됨" : "발행 승인";
      els.confirmToggleBtn.className = `btn ${isConf ? "btn-success" : "btn-secondary"} btn-sm`;
    }

    const bizId = proj.business_id || els.businessSelect?.value || null;
    if (els.uploadTargetsList) {
      els.uploadTargetsList.innerHTML = "";
      for (const rowData of sState.uploadTargets) {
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
        for (const p of VIDEO_PLATFORMS) {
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
          renderVideoPublishUi();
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
          renderVideoPublishUi();
        };

        row.append(chk, platSel, profSel);

        if (rowData.platform === "youtube") {
          const visSel = document.createElement("select");
          visSel.className = "upload-target-vis-select";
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
          visSel.value = rowData.visibility || "public";
          visSel.onchange = () => {
            rowData.visibility = visSel.value;
          };
          row.appendChild(visSel);
        }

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
          renderVideoPublishUi();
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
          renderVideoPublishUi();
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
            presentParsedError(err, "로그인 창 열기 실패");
          }
        };

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "btn btn-ghost btn-sm";
        delBtn.textContent = "×";
        delBtn.title = "업로드 대상 제거";
        delBtn.onclick = () => {
          sState.uploadTargets = sState.uploadTargets.filter((t) => t.id !== rowData.id);
          renderVideoPublishUi();
        };

        row.append(authPill, chkBtn, loginBtn, delBtn);
        els.uploadTargetsList.appendChild(row);
      }
    }

    if (els.uploadHistory) {
      const uploads = Array.isArray(proj.uploads) ? proj.uploads : [];
      if (!uploads.length) {
        els.uploadHistory.classList.add("hidden");
        els.uploadHistory.innerHTML = "";
      } else {
        els.uploadHistory.classList.remove("hidden");
        els.uploadHistory.innerHTML = "";
        for (const u of uploads.slice(-8).reverse()) {
          const meta = VIDEO_PLATFORMS.find((x) => x.id === u.platform);
          const profTag = u.profile_id ? ` · ${u.profile_id}` : "";
          const chip = document.createElement("span");
          chip.className = "pill pill-ok";
          chip.textContent = `${meta?.label || u.platform}${profTag} 업로드됨 (${formatShortTimestamp ? formatShortTimestamp(u.uploaded_at) : ""})`;
          els.uploadHistory.appendChild(chip);
        }
      }
    }
  }

  async function publishActiveShortsToTargets() {
    if (sState.publishBusy || !sState.activeProject) return;
    const targets = sState.uploadTargets
      .filter((t) => t.enabled)
      .map((t) => ({
        platform: t.platform,
        profile_id: t.profile_id || null,
        target_url: null,
        visibility: t.platform === "youtube" ? t.visibility || "public" : null,
      }));
    if (!targets.length) {
      showToast("업로드할 영상 플랫폼(유튜브·틱톡·인스타·쓰레드·네이버TV)을 1개 이상 체크해 주세요.");
      return;
    }
    if (pure.countCompletedScenes(sState.activeProject) === 0) {
      showToast("생성 완료된 MP4 영상이 없습니다. 먼저 Kie.ai로 영상을 생성해 주세요.");
      return;
    }

    sState.publishBusy = true;
    if (els.publishBtn) els.publishBtn.disabled = true;
    els.uploadProgressRow?.classList.remove("hidden");
    if (els.uploadStatusText) els.uploadStatusText.textContent = "영상 업로드 준비 중...";
    els.uploadResultsList?.classList.add("hidden");

    try {
      const saved = await invoke("upsert_shorts_project", { project: sState.activeProject });
      upsertLocalProject(saved);

      const resp = await invoke("publish_shorts_video", {
        projectId: saved.id,
        targets,
        businessId: saved.business_id || els.businessSelect?.value || null,
        sceneIndex: null,
        titleOverride: null,
        captionOverride: null,
      });

      if (resp?.project) {
        upsertLocalProject(resp.project);
        renderVideoPublishUi();
      }
      if (els.uploadResultsList && Array.isArray(resp?.outcomes)) {
        els.uploadResultsList.innerHTML = "";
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
            openExternalSafe?.(o.url);
          });
          els.uploadResultsList.appendChild(row);
        }
        els.uploadResultsList.classList.remove("hidden");
      }
      if (resp?.success_count > 0) {
        showToast(`영상 플랫폼 ${resp.success_count}곳에 업로드를 완료했습니다!`);
      } else {
        showToast("영상 업로드에 실패했습니다. 선택한 브라우저 프로필의 로그인 상태를 확인해 주세요.");
      }
    } catch (err) {
      presentParsedError(err, "쇼츠 영상 업로드 실패");
    } finally {
      sState.publishBusy = false;
      if (els.publishBtn) els.publishBtn.disabled = false;
      els.uploadProgressRow?.classList.add("hidden");
    }
  }

  function hasKieKey() {
    return pure.hasKieApiKey(getImageSettings?.());
  }

  function promptKieApiKey(reason = "쇼츠 영상 생성은 Kie.ai 전용입니다. Kie.ai API 키를 입력해 주세요.") {
    syncKieKeyGate();
    if (els.noKeyBanner) {
      els.noKeyBanner.classList.remove("hidden");
      els.noKeyBanner.scrollIntoView({ behavior: "smooth", block: "center" });
      els.noKeyBanner.classList.add("is-highlighted");
      setTimeout(() => els.noKeyBanner?.classList.remove("is-highlighted"), 1800);
    }
    if (els.inlineKeyInput) {
      els.inlineKeyInput.focus();
    }
    showAlert({
      level: "warn",
      title: "Kie.ai API 키 입력이 필요합니다",
      message: reason,
      actionLabel: "API 설정에서 입력",
      onAction: () => openSettingsModal({ focusKie: true }),
    });
  }

  function syncKieKeyGate() {
    const ok = hasKieKey();
    els.noKeyBanner?.classList.toggle("hidden", ok);
    if (els.kieStatusPill) {
      els.kieStatusPill.textContent = ok ? "Kie.ai 연동됨" : "Kie.ai 키 미설정";
      els.kieStatusPill.className = `pill ${ok ? "pill-ok" : "pill-warn"}`;
    }
  }

  function syncModelUi() {
    if (!els.modelSelect) return;
    const sel = els.modelSelect.value;
    const isCustom = sel === pure.CUSTOM_MODEL_VALUE;
    els.customModelWrap?.classList.toggle("hidden", !isCustom);
    const modelObj = sState.models.find((m) => m.id === sel);
    if (els.priceBadge) {
      els.priceBadge.textContent = isCustom
        ? "커스텀 모델"
        : modelObj?.price_display || "Kie.ai 크레딧 과금";
    }
    if (modelObj && els.durationSelect && Array.isArray(modelObj.durations) && modelObj.durations.length) {
      const curDur = Number(els.durationSelect.value);
      if (!modelObj.durations.includes(curDur)) {
        els.durationSelect.value = String(modelObj.default_duration || modelObj.durations[0]);
      }
    }
  }

  function renderModelsSelect() {
    if (!els.modelSelect) return;
    const prev = els.modelSelect.value;
    els.modelSelect.innerHTML = "";
    const groups = new Map();
    const ungrouped = [];
    for (const m of sState.models) {
      const gName = String(m.group || "").trim();
      if (gName) {
        if (!groups.has(gName)) groups.set(gName, []);
        groups.get(gName).push(m);
      } else {
        ungrouped.push(m);
      }
    }
    for (const m of ungrouped) {
      const opt = document.createElement("option");
      opt.value = m.id;
      opt.textContent = m.name;
      els.modelSelect.appendChild(opt);
    }
    for (const [gName, items] of groups.entries()) {
      const og = document.createElement("optgroup");
      og.label = gName;
      for (const m of items) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.name;
        og.appendChild(opt);
      }
      els.modelSelect.appendChild(og);
    }
    const customOpt = document.createElement("option");
    customOpt.value = pure.CUSTOM_MODEL_VALUE;
    customOpt.textContent = "직접 모델 ID 입력...";
    els.modelSelect.appendChild(customOpt);

    if (prev && Array.from(els.modelSelect.options).some((o) => o.value === prev)) {
      els.modelSelect.value = prev;
    } else if (sState.models.length) {
      els.modelSelect.value = sState.models[0].id;
    }
    syncModelUi();
  }

  function syncBusinessSelector() {
    if (!els.businessSelect) return;
    const prev = els.businessSelect.value;
    const list = getBusinesses?.() || [];
    els.businessSelect.innerHTML = `<option value="">업체 미선택 (일반 주제)</option>`;
    for (const biz of list) {
      const opt = document.createElement("option");
      opt.value = biz.id;
      opt.textContent = biz.category ? `${biz.name} (${biz.category})` : biz.name;
      els.businessSelect.appendChild(opt);
    }
    if (prev && list.some((b) => b.id === prev)) {
      els.businessSelect.value = prev;
    }
  }

  function setBusy(busy, stageText = "", pct = 0) {
    sState.busy = busy;
    if (els.planBtn) els.planBtn.disabled = busy;
    if (els.quickGenBtn) els.quickGenBtn.disabled = busy;
    if (els.genAllBtn) els.genAllBtn.disabled = busy;
    els.cancelBtn?.classList.toggle("hidden", !busy);
    els.progressWrap?.classList.toggle("hidden", !busy);
    if (els.progressFill) els.progressFill.style.width = `${Math.min(100, Math.max(0, pct))}%`;
    if (els.progressStage) els.progressStage.textContent = stageText;
    if (els.statusText) els.statusText.textContent = busy ? stageText : "";
  }

  function renderSidebar() {
    if (!els.projectsList) return;
    const filtered = pure.filterShortsProjects(sState.projects, els.searchInput?.value || "");
    if (els.projectsCount) els.projectsCount.textContent = String(sState.projects.length);
    els.projectsList.innerHTML = "";

    if (!filtered.length) {
      if (renderSidebarEmptyState) {
        renderSidebarEmptyState(
          els.projectsList,
          sState.projects.length ? "검색 결과가 없습니다" : "아직 생성한 쇼츠가 없습니다",
          "주제를 입력해 Kie.ai 쇼츠 영상을 만들어 보세요."
        );
      }
      return;
    }

    for (const proj of filtered) {
      const item = document.createElement("div");
      item.className = `post-item${sState.activeProject?.id === proj.id ? " active" : ""}`;
      const doneCnt = pure.countCompletedScenes(proj);
      const totalCnt = (proj.scenes || []).length;
      const badgeCls = doneCnt > 0 ? "pill-ok" : "pill-neutral";
      const badgeText = doneCnt > 0 ? `MP4 ${doneCnt}/${totalCnt}` : `기획 ${totalCnt}씬`;
      item.innerHTML = `
        <div class="post-item-top">
          <strong class="post-item-title"></strong>
          <button type="button" class="btn btn-ghost btn-sm post-item-del" title="삭제" aria-label="쇼츠 삭제">×</button>
        </div>
        <div class="post-item-meta">
          <span class="pill ${badgeCls}">${badgeText}</span>
          <span class="hint">${proj.model || "veo3_fast"} · ${proj.aspect_ratio || "9:16"}</span>
        </div>
        <div class="post-item-date hint">${formatShortTimestamp ? formatShortTimestamp(proj.updated_at) : ""}</div>
      `;
      item.querySelector(".post-item-title").textContent = proj.title || "제목 없는 쇼츠";
      item.addEventListener("click", (e) => {
        if (e.target.closest(".post-item-del")) return;
        selectProject(proj.id);
      });
      item.querySelector(".post-item-del")?.addEventListener("click", async (e) => {
        e.stopPropagation();
        if (!confirm(`"${proj.title}" 쇼츠 프로젝트를 삭제할까요?`)) return;
        try {
          const next = await invoke("delete_shorts_project", { id: proj.id });
          sState.projects = Array.isArray(next) ? next : [];
          if (sState.activeProject?.id === proj.id) {
            sState.activeProject = sState.projects[0] || null;
          }
          renderSidebar();
          renderActiveProject();
          showToast("쇼츠 프로젝트를 삭제했습니다.");
        } catch (err) {
          presentParsedError(err, "쇼츠 삭제 실패");
        }
      });
      els.projectsList.appendChild(item);
    }
  }

  function scheduleProjectAutoSave() {
    if (!sState.activeProject) return;
    clearTimeout(sState.saveTimer);
    sState.saveTimer = setTimeout(async () => {
      if (!sState.activeProject) return;
      try {
        const saved = await invoke("upsert_shorts_project", { project: sState.activeProject });
        upsertLocalProject(saved);
      } catch (_) {}
    }, 600);
  }

  function upsertLocalProject(saved) {
    if (!saved?.id) return;
    const idx = sState.projects.findIndex((p) => p.id === saved.id);
    if (idx >= 0) {
      sState.projects[idx] = saved;
    } else {
      sState.projects.unshift(saved);
    }
    sState.projects.sort((a, b) => (b.updated_at || 0) - (a.updated_at || 0));
    sState.activeProject = saved;
    renderSidebar();
  }

  function selectProject(id) {
    const found = sState.projects.find((p) => p.id === id);
    if (!found) return;
    sState.activeProject = JSON.parse(JSON.stringify(found));
    if (els.topicInput) els.topicInput.value = found.topic || "";
    if (els.aspectSelect && found.aspect_ratio) els.aspectSelect.value = found.aspect_ratio;
    if (els.durationSelect && found.duration_sec) els.durationSelect.value = String(found.duration_sec);
    if (els.audioChk) els.audioChk.checked = found.with_audio !== false;
    if (els.businessSelect) els.businessSelect.value = found.business_id || "";
    if (els.modelSelect && found.model) {
      const hasPreset = Array.from(els.modelSelect.options).some((o) => o.value === found.model);
      if (hasPreset) {
        els.modelSelect.value = found.model;
      } else {
        els.modelSelect.value = pure.CUSTOM_MODEL_VALUE;
        if (els.customModelInput) els.customModelInput.value = found.model;
      }
      syncModelUi();
    }
    renderSidebar();
    renderActiveProject();
  }

  async function hydrateVideoElement(videoEl, videoPath) {
    if (!videoEl || !videoPath) return;
    if (sState.videoUrlCache.has(videoPath)) {
      videoEl.src = sState.videoUrlCache.get(videoPath);
      return;
    }
    try {
      const dataUrl = await invoke("read_video_data_url", { path: videoPath });
      sState.videoUrlCache.set(videoPath, dataUrl);
      videoEl.src = dataUrl;
    } catch (err) {
      const note = videoEl.parentElement?.querySelector(".shorts-video-err");
      if (note) {
        note.textContent = String(err);
        note.classList.remove("hidden");
      }
    }
  }

  function renderActiveProject() {
    const proj = sState.activeProject;
    els.projectSection?.classList.toggle("hidden", !proj);
    if (!proj) return;

    const doneCnt = pure.countCompletedScenes(proj);
    if (els.projectHeading) els.projectHeading.textContent = proj.title || "쇼츠 스토리보드";
    if (els.projectMeta) {
      els.projectMeta.textContent = `모델: ${proj.model} (Kie.ai 전용) · 비율: ${proj.aspect_ratio} · 영상 완료: ${doneCnt}/${(proj.scenes || []).length}씬`;
    }
    if (els.titleInput) els.titleInput.value = proj.title || "";
    if (els.hookInput) els.hookInput.value = proj.hook_line || "";
    if (els.captionInput) els.captionInput.value = proj.caption || "";
    if (els.hashtagsInput) els.hashtagsInput.value = (proj.hashtags || []).join(", ");
    if (els.exportBtn) els.exportBtn.disabled = doneCnt === 0;
    renderVideoPublishUi();

    if (!els.scenesList) return;
    els.scenesList.innerHTML = "";

    (proj.scenes || []).forEach((sc, idx) => {
      const card = document.createElement("div");
      card.className = "shorts-scene-card";
      const statusPill =
        sc.video_path
          ? `<span class="pill pill-ok">MP4 생성 완료</span>`
          : sc.status === "error"
            ? `<span class="pill pill-err">오류</span>`
            : `<span class="pill pill-neutral">대기 중</span>`;

      card.innerHTML = `
        <div class="shorts-scene-head">
          <div class="row-actions">
            <strong>씬 ${idx + 1} (${sc.role || "scene"})</strong>
            <span class="pill pill-neutral">${sc.duration_sec || proj.duration_sec || 8}초</span>
            ${statusPill}
          </div>
          <div class="row-actions">
            <button type="button" class="btn btn-ghost btn-sm shorts-scene-ref-btn">+ 시작 이미지</button>
            <button type="button" class="btn btn-primary btn-sm shorts-scene-gen-btn">이 씬 생성 (Kie.ai)</button>
          </div>
        </div>
        <div class="shorts-scene-body">
          <div class="shorts-scene-fields">
            <div class="shorts-scene-meta-row">
              <div class="field">
                <label>화면 자막</label>
                <input type="text" class="shorts-sc-text" placeholder="짧은 자막" />
              </div>
              <div class="field">
                <label>내레이션</label>
                <input type="text" class="shorts-sc-narr" placeholder="대사/내레이션" />
              </div>
            </div>
            <div class="field">
              <label>Kie.ai 영상 프롬프트 (영문 권장)</label>
              <textarea rows="3" class="shorts-sc-prompt" placeholder="Cinematic vertical 9:16 video prompt..."></textarea>
            </div>
            <div class="shorts-scene-ref-note hint ${sc.ref_image_path ? "" : "hidden"}"></div>
            <div class="shorts-scene-err-note hint ${sc.error_message ? "" : "hidden"}"></div>
          </div>
          <div class="shorts-scene-player ${sc.video_path ? "" : "hidden"}">
            <video class="shorts-video-el" controls playsinline preload="metadata"></video>
            <p class="shorts-video-err hint hidden"></p>
            <button type="button" class="btn btn-ghost btn-sm shorts-open-file-folder">폴더 열기</button>
          </div>
        </div>
      `;

      const textEl = card.querySelector(".shorts-sc-text");
      const narrEl = card.querySelector(".shorts-sc-narr");
      const promptEl = card.querySelector(".shorts-sc-prompt");
      const refNote = card.querySelector(".shorts-scene-ref-note");
      const errNote = card.querySelector(".shorts-scene-err-note");

      textEl.value = sc.on_screen_text || "";
      narrEl.value = sc.narration || "";
      promptEl.value = sc.visual_prompt || "";
      if (sc.ref_image_path && refNote) {
        const fname = sc.ref_image_path.split(/[/\\]/).pop();
        refNote.textContent = `시작 이미지(i2v): ${fname}`;
      }
      if (sc.error_message && errNote) {
        errNote.textContent = sc.error_message;
      }

      textEl.addEventListener("input", () => {
        sc.on_screen_text = textEl.value;
        scheduleProjectAutoSave();
      });
      narrEl.addEventListener("input", () => {
        sc.narration = narrEl.value;
        scheduleProjectAutoSave();
      });
      promptEl.addEventListener("input", () => {
        sc.visual_prompt = promptEl.value;
        scheduleProjectAutoSave();
      });

      card.querySelector(".shorts-scene-ref-btn")?.addEventListener("click", async () => {
        try {
          const paths = await invoke("pick_images");
          if (Array.isArray(paths) && paths.length) {
            sc.ref_image_path = paths[0];
            scheduleProjectAutoSave();
            renderActiveProject();
          }
        } catch (err) {
          presentParsedError(err, "시작 이미지 선택 실패");
        }
      });

      card.querySelector(".shorts-scene-gen-btn")?.addEventListener("click", () => {
        void runGenerateVideos([idx]);
      });

      if (sc.video_path) {
        const videoEl = card.querySelector(".shorts-video-el");
        void hydrateVideoElement(videoEl, sc.video_path);
        card.querySelector(".shorts-open-file-folder")?.addEventListener("click", () => {
          const dir = sc.video_path.replace(/[/\\][^/\\]+$/, "");
          if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
        });
      }

      els.scenesList.appendChild(card);
    });
  }

  function currentModelId() {
    return pure.resolveEffectiveShortsModel(
      els.modelSelect?.value,
      els.customModelInput?.value
    );
  }

  async function runPlanShorts() {
    if (sState.busy) return;
    const topic = String(els.topicInput?.value || "").trim();
    if (!topic) {
      showToast("쇼츠 주제를 입력해 주세요.");
      els.topicInput?.focus();
      return;
    }

    setBusy(true, "AI가 쇼츠 대본과 장면 프롬프트를 기획하고 있습니다...", 28);
    try {
      const bizId = els.businessSelect?.value || null;
      const biz = (getBusinesses?.() || []).find((b) => b.id === bizId) || null;
      const req = {
        topic,
        instructions: String(els.instructionsInput?.value || "").trim() || null,
        aspect_ratio: els.aspectSelect?.value || "9:16",
        model: currentModelId(),
        duration_sec: Number(els.durationSelect?.value) || 8,
        scene_count: Number(els.scenesSelect?.value) || 1,
        with_audio: Boolean(els.audioChk?.checked),
        business_id: bizId,
        business_context: biz
          ? {
              name: biz.name,
              category: biz.category || "",
              description: biz.description || "",
              ref_images: (biz.images || []).map((img, i) => ({
                index: i,
                label: img.label || `업체 사진 ${i + 1}`,
              })),
              image_ref_mode: "auto",
            }
          : null,
        quality_directives: [],
        ref_image_path: sState.refImagePath || null,
        text_model: getTextModel?.() || null,
      };
      const planned = await invoke("plan_shorts_project", { req });
      upsertLocalProject(planned);
      renderActiveProject();
      showToast("쇼츠 기획이 완료되었습니다! 이제 Kie.ai로 영상을 생성하세요.");
      if (!hasKieKey()) {
        syncKieKeyGate();
      }
    } catch (err) {
      presentParsedError(err, "쇼츠 기획 실패");
    } finally {
      setBusy(false);
    }
  }

  async function runGenerateVideos(sceneIndices = null) {
    if (sState.busy) return;
    if (!hasKieKey()) {
      promptKieApiKey("쇼츠 영상 생성은 Kie.ai 전용입니다. 먼저 Kie.ai API 키를 입력해 주세요.");
      return;
    }
    if (!sState.activeProject) return;

    sState.activeProject.model = currentModelId();
    sState.activeProject.aspect_ratio = els.aspectSelect?.value || "9:16";
    sState.activeProject.duration_sec = Number(els.durationSelect?.value) || 8;
    sState.activeProject.with_audio = Boolean(els.audioChk?.checked);

    setBusy(true, `Kie.ai(${sState.activeProject.model}) 영상 생성 요청 중...`, 20);
    try {
      const updated = await invoke("generate_shorts_videos", {
        project: sState.activeProject,
        sceneIndices: sceneIndices,
      });
      upsertLocalProject(updated);
      renderActiveProject();
      showToast("쇼츠 MP4 영상 생성이 완료되었습니다!");
    } catch (err) {
      presentParsedError(err, "쇼츠 영상 생성 실패");
    } finally {
      setBusy(false);
    }
  }

  async function runQuickGenerate() {
    if (sState.busy) return;
    if (!hasKieKey()) {
      promptKieApiKey("쇼츠 영상 생성은 Kie.ai 전용입니다. 먼저 Kie.ai API 키를 입력해 주세요.");
      return;
    }
    const prompt = String(els.topicInput?.value || "").trim();
    if (!prompt) {
      showToast("영상 프롬프트 또는 주제를 입력해 주세요.");
      els.topicInput?.focus();
      return;
    }
    const proj = pure.buildQuickShortsProject({
      prompt,
      model: currentModelId(),
      aspectRatio: els.aspectSelect?.value || "9:16",
      durationSec: Number(els.durationSelect?.value) || 8,
      withAudio: Boolean(els.audioChk?.checked),
      businessId: els.businessSelect?.value || null,
      refImagePath: sState.refImagePath || null,
    });
    sState.activeProject = proj;
    renderActiveProject();
    await runGenerateVideos([0]);
  }

  async function loadProjects() {
    try {
      const list = await invoke("load_shorts_projects");
      sState.projects = Array.isArray(list) ? list : [];
      if (!sState.activeProject && sState.projects.length) {
        sState.activeProject = JSON.parse(JSON.stringify(sState.projects[0]));
      }
      renderSidebar();
      renderActiveProject();
    } catch (_) {}
  }

  async function initIfNeeded() {
    if (sState.initialized) return;
    sState.initialized = true;
    try {
      const models = await invoke("list_shorts_video_models");
      sState.models = Array.isArray(models) ? models : [];
    } catch (_) {
      sState.models = [];
    }
    renderModelsSelect();
    syncBusinessSelector();
    syncKieKeyGate();
    await loadProjects();
  }

  // Event bindings
  els.modelSelect?.addEventListener("change", syncModelUi);
  els.searchInput?.addEventListener("input", renderSidebar);
  els.newProjectBtn?.addEventListener("click", () => {
    sState.activeProject = null;
    if (els.topicInput) els.topicInput.value = "";
    if (els.instructionsInput) els.instructionsInput.value = "";
    renderSidebar();
    renderActiveProject();
    els.topicInput?.focus();
  });

  els.kieDocsBtn?.addEventListener("click", () => openExternalSafe("https://kie.ai/api-key"));
  els.openSettingsBtn?.addEventListener("click", () => openSettingsModal({ focusKie: true }));
  els.manageKeyBtn?.addEventListener("click", () => openSettingsModal({ focusKie: true }));
  els.inlineKeySaveBtn?.addEventListener("click", async () => {
    const raw = String(els.inlineKeyInput?.value || "").trim();
    if (!raw) {
      showToast("Kie.ai API 키를 입력해 주세요.");
      els.inlineKeyInput?.focus();
      return;
    }
    els.inlineKeySaveBtn.disabled = true;
    try {
      await saveKieApiKeyQuick(raw);
      if (els.inlineKeyInput) els.inlineKeyInput.value = "";
      syncKieKeyGate();
    } catch (err) {
      presentParsedError(err, "Kie.ai API 키 저장 실패");
    } finally {
      els.inlineKeySaveBtn.disabled = false;
    }
  });

  els.pickRefBtn?.addEventListener("click", async () => {
    try {
      const paths = await invoke("pick_images");
      if (Array.isArray(paths) && paths.length) {
        sState.refImagePath = paths[0];
        if (els.refName) els.refName.textContent = paths[0].split(/[/\\]/).pop() || "이미지";
        try {
          const thumb = await invoke("read_image_thumbnail", { path: paths[0] });
          if (els.refThumb && thumb) els.refThumb.src = thumb;
        } catch (_) {}
        els.refPreview?.classList.remove("hidden");
      }
    } catch (err) {
      presentParsedError(err, "시작 이미지 선택 실패");
    }
  });

  els.clearRefBtn?.addEventListener("click", () => {
    sState.refImagePath = null;
    els.refPreview?.classList.add("hidden");
    if (els.refThumb) els.refThumb.removeAttribute("src");
  });

  els.planBtn?.addEventListener("click", runPlanShorts);
  els.quickGenBtn?.addEventListener("click", runQuickGenerate);
  els.genAllBtn?.addEventListener("click", () => void runGenerateVideos(null));
  els.cancelBtn?.addEventListener("click", () => void invoke("cancel_active_task").catch(() => {}));
  els.confirmToggleBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    try {
      const updated = await invoke("set_shorts_confirmed", {
        projectId: sState.activeProject.id,
        confirmed: !sState.activeProject.confirmed,
      });
      upsertLocalProject(updated);
      renderVideoPublishUi();
      showToast(updated.confirmed ? "쇼츠를 스케줄러 발행 승인 목록에 추가했습니다." : "쇼츠 발행 승인을 해제했습니다.");
    } catch (err) {
      presentParsedError(err, "쇼츠 승인 상태 변경 실패");
    }
  });
  els.manageProfilesBtn?.addEventListener("click", () => {
    const bizId = sState.activeProject?.business_id || els.businessSelect?.value || null;
    bridge.openBrowserProfileManager?.(bizId);
  });
  els.publishBtn?.addEventListener("click", () => void publishActiveShortsToTargets());
  els.videoPublishBox?.querySelectorAll(".shorts-add-target-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const plat = btn.dataset.platform || "youtube";
      sState.uploadTargets.push({
        id: `sh_t_${Date.now()}_${Math.random().toString(36).slice(2, 5)}`,
        enabled: true,
        platform: plat,
        profile_id: "",
        visibility: "public",
        authText: "미확인",
        authCls: "pill-neutral",
      });
      renderVideoPublishUi();
    });
  });
  els.businessSelect?.addEventListener("change", () => {
    if (sState.activeProject) {
      sState.activeProject.business_id = els.businessSelect.value || null;
      scheduleProjectAutoSave();
    }
    renderVideoPublishUi();
  });

  els.titleInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.title = els.titleInput.value;
    scheduleProjectAutoSave();
  });
  els.hookInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hook_line = els.hookInput.value;
    scheduleProjectAutoSave();
  });
  els.captionInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.caption = els.captionInput.value;
    scheduleProjectAutoSave();
  });
  els.hashtagsInput?.addEventListener("input", () => {
    if (!sState.activeProject) return;
    sState.activeProject.hashtags = pure.parseHashtagsInput(els.hashtagsInput.value);
    scheduleProjectAutoSave();
  });
  els.copyCaptionBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    const text = pure.formatCaptionWithHashtags(
      sState.activeProject.caption,
      sState.activeProject.hashtags
    );
    try {
      await navigator.clipboard.writeText(text);
      showToast("쇼츠 캡션과 해시태그를 복사했습니다.");
    } catch (_) {}
  });

  els.exportBtn?.addEventListener("click", async () => {
    if (!sState.activeProject) return;
    try {
      const folder = await invoke("pick_export_folder");
      if (!folder) return;
      const res = await invoke("export_shorts_project", {
        project: sState.activeProject,
        exportDir: folder,
      });
      showToast(`MP4 영상 ${res.video_count}개와 대본 파일을 내보냈습니다.`);
      void invoke("open_folder_path", { path: res.export_dir }).catch(() => {});
    } catch (err) {
      presentParsedError(err, "쇼츠 MP4 내보내기 실패");
    }
  });

  listen("shorts-progress", (event) => {
    const msg = String(event.payload || "");
    if (!msg || !sState.busy) return;
    const curW = parseFloat(els.progressFill?.style.width || "20") || 20;
    const nextPct = Math.min(92, curW + 6);
    if (els.progressFill) els.progressFill.style.width = `${nextPct}%`;
    if (els.progressStage) els.progressStage.textContent = msg;
    if (els.statusText) els.statusText.textContent = msg;
  });

  listen("video-upload-progress", (event) => {
    const msg = String(event.payload || "");
    if (msg && els.uploadStatusText) {
      els.uploadProgressRow?.classList.remove("hidden");
      els.uploadStatusText.textContent = msg;
    }
  });

  window.ShortsStudio = {
    async onActivate() {
      await initIfNeeded();
      syncKieKeyGate();
      syncBusinessSelector();
      renderSidebar();
      renderVideoPublishUi();
    },
    onSharedStateChanged() {
      if (!sState.initialized) return;
      syncKieKeyGate();
      syncBusinessSelector();
      renderVideoPublishUi();
      void loadProjects();
    },
    getModels: () => sState.models,
    getProjects: () => sState.projects,
    async openProject(id) {
      await initIfNeeded();
      await loadProjects();
      if (id) selectProject(id);
    },
  };
})();
