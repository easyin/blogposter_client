(function (root, factory) {
  const exportsObj = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = exportsObj;
  }
  if (root) {
    root.QualityPure = exportsObj;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const VERDICT_META = {
    low_views: { label: "노출·클릭 개선 필요", pillClass: "pill-warn" },
    low_engagement: { label: "소셜 반응·품질 보완", pillClass: "pill-warn" },
    ask_conversion: { label: "문의전환 확인 필요", pillClass: "pill-info" },
    good_keep: { label: "우수 성과 · 강점 유지", pillClass: "pill-ok" },
    improve_conversion: { label: "전환율·이벤트 기획", pillClass: "pill-err" },
    insufficient_data: { label: "성과 수치 부족", pillClass: "pill-neutral" },
  };

  const CATEGORY_LABELS = {
    title_thumbnail: "제목·썸네일",
    content_quality: "본문 품질",
    conversion_cta: "문의전환·CTA",
    event_promo: "이벤트 기획",
    keep_strength: "강점 유지",
    custom: "맞춤 지침",
  };

  function formatMetricCount(val) {
    if (typeof val !== "number" || !Number.isFinite(val) || val < 0) return "-";
    return Math.round(val).toLocaleString("ko-KR");
  }

  function computeEngagementRate(metrics) {
    if (!metrics || typeof metrics.views !== "number" || metrics.views <= 0) return null;
    const total =
      (Number(metrics.likes) || 0) +
      (Number(metrics.comments) || 0) +
      (Number(metrics.saves) || 0) +
      (Number(metrics.shares) || 0);
    return Math.round((total / metrics.views) * 1000) / 10;
  }

  function formatElapsedDays(publishedAtMs, nowMs = Date.now()) {
    if (typeof publishedAtMs !== "number" || !Number.isFinite(publishedAtMs) || publishedAtMs <= 0) {
      return "미상";
    }
    if (nowMs < publishedAtMs) return "오늘";
    const days = Math.floor((nowMs - publishedAtMs) / 86_400_000);
    return days <= 0 ? "오늘" : `${days}일 경과`;
  }

  function verdictMeta(code) {
    return VERDICT_META[String(code || "").trim()] || VERDICT_META.insufficient_data;
  }

  function categoryLabel(category) {
    return CATEGORY_LABELS[String(category || "").trim()] || CATEGORY_LABELS.custom;
  }

  function filterAudits(audits, { filter = "all", businessId = "__all__", query = "" } = {}) {
    const q = String(query || "").trim().toLowerCase();
    return (Array.isArray(audits) ? audits : []).filter((a) => {
      if (!a) return false;
      if (filter === "blog" && a.channel !== "blog") return false;
      if (filter === "sns" && a.channel !== "sns") return false;
      if (filter === "pending") {
        const isPending =
          a.conversion_feedback?.status === "pending" ||
          a.diagnosis?.verdict_code === "ask_conversion";
        if (!isPending) return false;
      }
      if (businessId !== "__all__") {
        const targetBiz = businessId || null;
        if ((a.business_id || null) !== targetBiz) return false;
      }
      if (q) {
        const hay = `${a.title || ""} ${a.url || ""} ${a.platform || ""} ${a.diagnosis?.verdict_label || ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
  }

  function filterDirectivesForScope(directives, businessId, channel, { activeOnly = false } = {}) {
    const normBiz = businessId ? String(businessId).trim() || null : null;
    const normCh = channel === "sns" ? "sns" : "blog";
    return (Array.isArray(directives) ? directives : [])
      .filter((d) => {
        if (!d) return false;
        if ((d.business_id || null) !== normBiz) return false;
        if ((d.channel || "blog") !== normCh) return false;
        if (activeOnly && !d.active) return false;
        return true;
      })
      .sort((a, b) => (b.updated_at || 0) - (a.updated_at || 0));
  }

  function buildDirectivePromptLines(directives, businessId, channel, limit = 8) {
    const active = filterDirectivesForScope(directives, businessId, channel, { activeOnly: true });
    const seen = new Set();
    const out = [];
    for (const d of active) {
      const rule = String(d.rule_text || "").trim();
      if (!rule) continue;
      const key = rule.replace(/\s+/g, " ").toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(`[${categoryLabel(d.category)}] ${rule}`);
      if (out.length >= limit) break;
    }
    return out;
  }

  function extractPublishedBlogCandidates(posts) {
    const list = [];
    for (const p of Array.isArray(posts) ? posts : []) {
      if (!p || !Array.isArray(p.uploads)) continue;
      for (let i = p.uploads.length - 1; i >= 0; i--) {
        const u = p.uploads[i];
        if (u && u.post_url && u.mode !== "draft") {
          list.push({
            key: `${p.id}::${i}`,
            postId: p.id,
            title: p.title || p.topic || "(제목 없음)",
            platform: u.platform || "naver",
            blogName: u.blog_name || "",
            url: u.post_url,
            uploadedAt: u.uploaded_at || p.updated_at || p.created_at || 0,
            businessId: p.business_id || "",
            profileId: u.profile_id || "",
            html: p.html || "",
          });
        }
      }
    }
    return list.sort((a, b) => (b.uploadedAt || 0) - (a.uploadedAt || 0));
  }

  return {
    formatMetricCount,
    computeEngagementRate,
    formatElapsedDays,
    verdictMeta,
    categoryLabel,
    filterAudits,
    filterDirectivesForScope,
    buildDirectivePromptLines,
    extractPublishedBlogCandidates,
  };
});

(function () {
  "use strict";

  if (typeof window === "undefined" || !window.BlogPosterBridge) return;

  const bridge = window.BlogPosterBridge;
  const pure = window.QualityPure;
  const { invoke, listen, state: sharedState, presentParsedError, showToast, formatShortTimestamp } = bridge;

  const els = {
    navCountPill: document.getElementById("quality-nav-count"),
    auditsCount: document.getElementById("quality-audits-count"),
    newAuditBtn: document.getElementById("quality-new-audit-btn"),
    filterTabs: Array.from(document.querySelectorAll("[data-quality-filter]")),
    sidebarBizSelect: document.getElementById("quality-sidebar-biz-select"),
    auditSearch: document.getElementById("quality-audit-search"),
    auditsList: document.getElementById("quality-audits-list"),

    subtabBtns: Array.from(document.querySelectorAll("[data-quality-subtab]")),
    activeDirBadge: document.getElementById("quality-active-dir-badge"),
    statusText: document.getElementById("quality-status-text"),
    paneAudit: document.getElementById("quality-pane-audit"),
    paneDirectives: document.getElementById("quality-pane-directives"),

    deleteAuditBtn: document.getElementById("quality-delete-audit-btn"),
    pickBlogSelect: document.getElementById("quality-pick-blog-select"),
    pickCnSelect: document.getElementById("quality-pick-cn-select"),
    channelSelect: document.getElementById("quality-channel-select"),
    platformSelect: document.getElementById("quality-platform-select"),
    businessSelect: document.getElementById("quality-business-select"),
    publishedDate: document.getElementById("quality-published-date"),
    elapsedBadge: document.getElementById("quality-elapsed-badge"),
    urlInput: document.getElementById("quality-url-input"),
    collectBtn: document.getElementById("quality-collect-btn"),
    openChromeBtn: document.getElementById("quality-open-chrome-btn"),
    titleInput: document.getElementById("quality-title-input"),
    cdpNotes: document.getElementById("quality-cdp-notes"),
    viewsInput: document.getElementById("quality-views-input"),
    likesInput: document.getElementById("quality-likes-input"),
    commentsInput: document.getElementById("quality-comments-input"),
    savesInput: document.getElementById("quality-saves-input"),
    sharesInput: document.getElementById("quality-shares-input"),
    excerptInput: document.getElementById("quality-excerpt-input"),
    autoApplyChk: document.getElementById("quality-auto-apply-chk"),
    saveDraftBtn: document.getElementById("quality-save-draft-btn"),
    cancelBtn: document.getElementById("quality-cancel-btn"),
    evaluateBtn: document.getElementById("quality-evaluate-btn"),

    diagnosisCard: document.getElementById("quality-diagnosis-card"),
    scoreBadge: document.getElementById("quality-score-badge"),
    verdictPill: document.getElementById("quality-verdict-pill"),
    evaluatedAt: document.getElementById("quality-evaluated-at"),
    verdictTitle: document.getElementById("quality-verdict-title"),
    summaryText: document.getElementById("quality-summary-text"),
    conversionBox: document.getElementById("quality-conversion-box"),
    conversionQuestion: document.getElementById("quality-conversion-question"),
    conversionNote: document.getElementById("quality-conversion-note"),
    convYesBtn: document.getElementById("quality-conv-yes-btn"),
    convNoBtn: document.getElementById("quality-conv-no-btn"),
    problemsList: document.getElementById("quality-problems-list"),
    improvementsList: document.getElementById("quality-improvements-list"),
    eventIdeasWrap: document.getElementById("quality-event-ideas-wrap"),
    eventIdeasList: document.getElementById("quality-event-ideas-list"),
    suggestedWrap: document.getElementById("quality-suggested-wrap"),
    applyAllDirBtn: document.getElementById("quality-apply-all-dir-btn"),
    suggestedList: document.getElementById("quality-suggested-list"),

    dirBizSelect: document.getElementById("quality-dir-biz-select"),
    dirChannelSelect: document.getElementById("quality-dir-channel-select"),
    dirActiveCount: document.getElementById("quality-dir-active-count"),
    dirPreviewPre: document.getElementById("quality-dir-preview-pre"),
    dirList: document.getElementById("quality-dir-list"),
    addDirCat: document.getElementById("quality-add-dir-cat"),
    addDirText: document.getElementById("quality-add-dir-text"),
    addDirBtn: document.getElementById("quality-add-dir-btn"),
  };

  const qState = {
    initialized: false,
    busy: false,
    store: { audits: [], directives: [] },
    activeAuditId: null,
    draftAudit: null,
    subtab: "audit",
    filter: "all",
    sidebarBiz: "__all__",
    searchQuery: "",
    dirBizId: "",
    dirChannel: "blog",
    cardnewsDecks: [],
    blogCandidates: [],
  };

  function stripHtmlClient(html) {
    return String(html || "")
      .replace(/<[^>]+>/g, " ")
      .replace(/&nbsp;/g, " ")
      .replace(/\s+/g, " ")
      .trim()
      .slice(0, 900);
  }

  function toDateInputValue(ms) {
    if (!ms || ms <= 0) return "";
    const d = new Date(ms);
    if (Number.isNaN(d.getTime())) return "";
    const yyyy = d.getFullYear();
    const mm = String(d.getMonth() + 1).padStart(2, "0");
    const dd = String(d.getDate()).padStart(2, "0");
    return `${yyyy}-${mm}-${dd}`;
  }

  function parseDateInputMs(val) {
    const s = String(val || "").trim();
    if (!s) return null;
    const ms = Date.parse(`${s}T09:00:00`);
    return Number.isFinite(ms) ? ms : null;
  }

  function parseOptU64(el) {
    const raw = String(el?.value ?? "").trim();
    if (!raw) return null;
    const n = Number(raw);
    return Number.isFinite(n) && n >= 0 ? Math.round(n) : null;
  }

  function makeNewAuditDraft() {
    const now = Date.now();
    return {
      id: `qa_${now}`,
      channel: "blog",
      platform: "naver",
      business_id: sharedState.selectedBusinessId || null,
      profile_id: null,
      source_kind: "manual_url",
      source_id: null,
      url: "",
      title: "",
      content_excerpt: "",
      published_at: null,
      metrics: {
        views: null,
        likes: null,
        comments: null,
        saves: null,
        shares: null,
        source: "manual",
        collected_at: 0,
        notes: [],
      },
      conversion_feedback: { status: "unasked", note: "", answered_at: null },
      diagnosis: null,
      created_at: now,
      updated_at: now,
    };
  }

  function getActiveAudit() {
    if (qState.activeAuditId) {
      const found = qState.store.audits.find((a) => a.id === qState.activeAuditId);
      if (found) return found;
    }
    if (!qState.draftAudit) qState.draftAudit = makeNewAuditDraft();
    return qState.draftAudit;
  }

  function setBusy(busy, statusMsg = "") {
    qState.busy = busy;
    for (const btn of [
      els.collectBtn,
      els.evaluateBtn,
      els.saveDraftBtn,
      els.convYesBtn,
      els.convNoBtn,
    ]) {
      if (btn) btn.disabled = busy;
    }
    els.cancelBtn?.classList.toggle("hidden", !busy);
    if (els.statusText) {
      els.statusText.textContent = statusMsg;
    }
  }

  function setSubtab(tab) {
    qState.subtab = tab === "directives" ? "directives" : "audit";
    for (const b of els.subtabBtns) {
      b.classList.toggle("active", b.dataset.qualitySubtab === qState.subtab);
    }
    els.paneAudit?.classList.toggle("hidden", qState.subtab !== "audit");
    els.paneDirectives?.classList.toggle("hidden", qState.subtab !== "directives");
    if (qState.subtab === "directives") {
      renderDirectivesPane();
    }
  }

  function syncNavAndBadges() {
    const pendingCount = qState.store.audits.filter(
      (a) => a.conversion_feedback?.status === "pending" || a.diagnosis?.verdict_code === "ask_conversion"
    ).length;
    const activeDirCount = qState.store.directives.filter((d) => d.active).length;

    if (els.navCountPill) {
      const badgeVal = pendingCount > 0 ? pendingCount : activeDirCount;
      els.navCountPill.textContent = String(badgeVal);
      els.navCountPill.classList.toggle("hidden", badgeVal === 0);
      els.navCountPill.title =
        pendingCount > 0
          ? `문의전환 확인 대기 ${pendingCount}건`
          : `활성 품질 지침 ${activeDirCount}건`;
    }
    if (els.activeDirBadge) {
      els.activeDirBadge.textContent = String(activeDirCount);
    }
    if (els.auditsCount) {
      els.auditsCount.textContent = String(qState.store.audits.length);
    }
  }

  function syncBusinessDropdowns() {
    const businesses = sharedState.businesses || [];
    const fillBiz = (selectEl, firstLabel, firstValue) => {
      if (!selectEl) return;
      const prev = selectEl.value;
      selectEl.innerHTML = "";
      const def = document.createElement("option");
      def.value = firstValue;
      def.textContent = firstLabel;
      selectEl.appendChild(def);
      for (const b of businesses) {
        const opt = document.createElement("option");
        opt.value = b.id;
        opt.textContent = b.name;
        selectEl.appendChild(opt);
      }
      if (prev && Array.from(selectEl.options).some((o) => o.value === prev)) {
        selectEl.value = prev;
      } else {
        selectEl.value = firstValue;
      }
    };

    fillBiz(els.sidebarBizSelect, "모든 업체", "__all__");
    fillBiz(els.businessSelect, "업체 미선택 (공통)", "");
    fillBiz(els.dirBizSelect, "공통 (업체 미지정)", "");
  }

  function syncSourcePickers() {
    const posts = bridge.getSavedPosts?.() || [];
    qState.blogCandidates = pure.extractPublishedBlogCandidates(posts);
    if (els.pickBlogSelect) {
      els.pickBlogSelect.innerHTML = '<option value="">선택하면 URL·제목·본문 자동 채움...</option>';
      for (const c of qState.blogCandidates) {
        const opt = document.createElement("option");
        opt.value = c.key;
        const plat = c.platform === "tistory" ? "티스토리" : "네이버";
        opt.textContent = `[${plat}] ${c.title}${c.blogName ? ` (${c.blogName})` : ""}`;
        els.pickBlogSelect.appendChild(opt);
      }
    }
    if (els.pickCnSelect) {
      els.pickCnSelect.innerHTML = '<option value="">선택하면 제목·캡션 자동 채움...</option>';
      for (const d of qState.cardnewsDecks) {
        const opt = document.createElement("option");
        opt.value = d.id;
        opt.textContent = `${d.title || d.topic || "카드뉴스"} (${(d.slides || []).length}장)`;
        els.pickCnSelect.appendChild(opt);
      }
    }
  }

  function renderAuditsSidebar() {
    if (!els.auditsList) return;
    const items = pure.filterAudits(qState.store.audits, {
      filter: qState.filter,
      businessId: qState.sidebarBiz,
      query: qState.searchQuery,
    });
    els.auditsList.innerHTML = "";
    if (items.length === 0) {
      const empty = document.createElement("div");
      empty.className = "muted";
      empty.style.padding = "12px 6px";
      empty.textContent = "아직 저장된 품질 평가가 없습니다.";
      els.auditsList.appendChild(empty);
      return;
    }

    for (const a of items) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `sidebar-task-item quality-audit-item${a.id === qState.activeAuditId ? " active" : ""}`;

      const top = document.createElement("div");
      top.className = "sidebar-task-top";
      const title = document.createElement("strong");
      title.className = "sidebar-task-title";
      title.textContent = a.title || a.url || "(제목 없음)";
      const badge = document.createElement("span");
      const meta = a.diagnosis ? pure.verdictMeta(a.diagnosis.verdict_code) : { label: "미평가", pillClass: "pill-neutral" };
      badge.className = `pill ${meta.pillClass}`;
      badge.textContent = a.diagnosis ? `${a.diagnosis.score}점` : "미평가";
      top.append(title, badge);

      const sub = document.createElement("div");
      sub.className = "sidebar-task-meta";
      const ch = a.channel === "sns" ? "SNS" : "블로그";
      const viewsTxt = a.metrics?.views != null ? `조회 ${pure.formatMetricCount(a.metrics.views)}` : "조회 -";
      const likesTxt = a.metrics?.likes != null ? `반응 ${pure.formatMetricCount(a.metrics.likes)}` : "";
      sub.textContent = [ch, a.platform, viewsTxt, likesTxt, formatShortTimestamp?.(a.updated_at || a.created_at) || ""]
        .filter(Boolean)
        .join(" · ");

      btn.append(top, sub);
      btn.addEventListener("click", () => {
        qState.activeAuditId = a.id;
        qState.draftAudit = null;
        setSubtab("audit");
        renderAuditsSidebar();
        renderAuditForm();
      });
      els.auditsList.appendChild(btn);
    }
  }

  function renderCdpNotes(notes) {
    if (!els.cdpNotes) return;
    const list = Array.isArray(notes) ? notes.filter(Boolean) : [];
    els.cdpNotes.classList.toggle("hidden", list.length === 0);
    els.cdpNotes.innerHTML = "";
    for (const msg of list) {
      const p = document.createElement("p");
      p.textContent = `• ${msg}`;
      els.cdpNotes.appendChild(p);
    }
  }

  function syncElapsedBadge(publishedAt) {
    if (!els.elapsedBadge) return;
    els.elapsedBadge.textContent = pure.formatElapsedDays(publishedAt);
  }

  function renderAuditForm() {
    const audit = getActiveAudit();
    const isSaved = qState.store.audits.some((a) => a.id === audit.id);
    els.deleteAuditBtn?.classList.toggle("hidden", !isSaved);

    if (els.channelSelect) els.channelSelect.value = audit.channel === "sns" ? "sns" : "blog";
    if (els.platformSelect) els.platformSelect.value = audit.platform || "naver";
    if (els.businessSelect) els.businessSelect.value = audit.business_id || "";
    if (els.publishedDate) els.publishedDate.value = toDateInputValue(audit.published_at);
    syncElapsedBadge(audit.published_at);

    if (els.urlInput) els.urlInput.value = audit.url || "";
    if (els.titleInput) els.titleInput.value = audit.title || "";
    if (els.viewsInput) els.viewsInput.value = audit.metrics?.views ?? "";
    if (els.likesInput) els.likesInput.value = audit.metrics?.likes ?? "";
    if (els.commentsInput) els.commentsInput.value = audit.metrics?.comments ?? "";
    if (els.savesInput) els.savesInput.value = audit.metrics?.saves ?? "";
    if (els.sharesInput) els.sharesInput.value = audit.metrics?.shares ?? "";
    if (els.excerptInput) els.excerptInput.value = audit.content_excerpt || "";
    renderCdpNotes(audit.metrics?.notes || []);

    renderDiagnosisCard(audit);
  }

  function renderDiagnosisCard(audit) {
    const diag = audit?.diagnosis;
    if (!els.diagnosisCard) return;
    if (!diag) {
      els.diagnosisCard.classList.add("hidden");
      return;
    }
    els.diagnosisCard.classList.remove("hidden");

    const meta = pure.verdictMeta(diag.verdict_code);
    if (els.scoreBadge) els.scoreBadge.textContent = `${diag.score}점`;
    if (els.verdictPill) {
      els.verdictPill.className = `pill ${meta.pillClass}`;
      els.verdictPill.textContent = diag.verdict_label || meta.label;
    }
    if (els.evaluatedAt) {
      const rate = pure.computeEngagementRate(audit.metrics);
      const rateTxt = rate != null ? ` · 반응률 ${rate}%` : "";
      els.evaluatedAt.textContent = `${formatShortTimestamp?.(diag.evaluated_at) || ""}${rateTxt}`;
    }
    if (els.verdictTitle) els.verdictTitle.textContent = diag.verdict_label || meta.label;
    if (els.summaryText) els.summaryText.textContent = diag.summary || "";

    // Conversion feedback box
    const fbStatus = audit.conversion_feedback?.status || "unasked";
    const showConvBox =
      diag.verdict_code === "ask_conversion" ||
      fbStatus === "pending" ||
      fbStatus === "yes" ||
      fbStatus === "no";
    if (els.conversionBox) {
      els.conversionBox.classList.toggle("hidden", !showConvBox);
      els.conversionBox.classList.toggle(
        "is-awaiting",
        diag.verdict_code === "ask_conversion" || fbStatus === "pending"
      );
    }
    if (els.conversionQuestion) {
      if (fbStatus === "yes") {
        els.conversionQuestion.textContent = "응답 완료: 실제 문의전환이 잘 되고 있습니다. (강점 유지 모드)";
      } else if (fbStatus === "no") {
        els.conversionQuestion.textContent = "응답 완료: 실제 문의전환이 부족합니다. (전환·이벤트 개선 모드)";
      } else {
        els.conversionQuestion.textContent =
          diag.conversion_question ||
          "조회수와 소셜 반응이 모두 좋습니다. 실제 문의전환이 많이 되나요?";
      }
    }
    if (els.conversionNote) {
      els.conversionNote.value = audit.conversion_feedback?.note || "";
    }

    const fillList = (ul, items, emptyText) => {
      if (!ul) return;
      ul.innerHTML = "";
      const arr = Array.isArray(items) && items.length > 0 ? items : [emptyText];
      for (const text of arr) {
        const li = document.createElement("li");
        li.textContent = text;
        ul.appendChild(li);
      }
    };
    fillList(els.problemsList, diag.problems, "특이 문제점이 보고되지 않았습니다.");
    fillList(els.improvementsList, diag.improvements, "현재 개선 제안이 없습니다.");

    // Event ideas (with 1-click handoff to Blog or CardNews)
    const ideas = Array.isArray(diag.event_ideas) ? diag.event_ideas : [];
    els.eventIdeasWrap?.classList.toggle("hidden", ideas.length === 0);
    if (els.eventIdeasList) {
      els.eventIdeasList.innerHTML = "";
      for (const idea of ideas) {
        const row = document.createElement("div");
        row.className = "quality-event-idea-item";
        const span = document.createElement("span");
        span.textContent = idea;
        const actions = document.createElement("div");
        actions.className = "row-actions";

        const toBlog = document.createElement("button");
        toBlog.type = "button";
        toBlog.className = "btn btn-secondary btn-sm";
        toBlog.textContent = "블로그로 기획 →";
        toBlog.addEventListener("click", () => {
          bridge.setStageTab?.("blog");
          bridge.applyTrendToBlog?.({
            topic: idea,
            instructions: "전환율 향상 및 문의·예약 유도를 강조하는 이벤트성 블로그 글로 작성해 주세요.",
            businessId: audit.business_id || null,
          });
        });

        const toCn = document.createElement("button");
        toCn.type = "button";
        toCn.className = "btn btn-secondary btn-sm";
        toCn.textContent = "카드뉴스로 기획 →";
        toCn.addEventListener("click", () => {
          bridge.applyTrendToCardNews?.({
            topic: idea,
            businessId: audit.business_id || null,
          });
        });

        actions.append(toBlog, toCn);
        row.append(span, actions);
        els.eventIdeasList.appendChild(row);
      }
    }

    // Suggested directives
    const suggested = Array.isArray(diag.suggested_directives) ? diag.suggested_directives : [];
    els.suggestedWrap?.classList.toggle("hidden", suggested.length === 0);
    if (els.suggestedList) {
      els.suggestedList.innerHTML = "";
      const activeKeys = new Set(
        pure
          .filterDirectivesForScope(qState.store.directives, audit.business_id, audit.channel, {
            activeOnly: true,
          })
          .map((d) => d.rule_text.replace(/\s+/g, " ").toLowerCase())
      );

      for (const item of suggested) {
        const card = document.createElement("div");
        card.className = "quality-directive-card";
        const body = document.createElement("div");
        body.className = "quality-directive-body";

        const badge = document.createElement("span");
        badge.className = "pill pill-neutral";
        badge.textContent = pure.categoryLabel(item.category);
        const ruleEl = document.createElement("strong");
        ruleEl.textContent = item.rule_text;
        body.append(badge, ruleEl);
        if (item.reason) {
          const reasonEl = document.createElement("span");
          reasonEl.className = "hint";
          reasonEl.textContent = item.reason;
          body.appendChild(reasonEl);
        }

        const normKey = String(item.rule_text || "").trim().replace(/\s+/g, " ").toLowerCase();
        const already = activeKeys.has(normKey);
        const applyBtn = document.createElement("button");
        applyBtn.type = "button";
        applyBtn.className = already ? "btn btn-ghost btn-sm" : "btn btn-secondary btn-sm";
        applyBtn.textContent = already ? "적용됨 ✓" : "지침에 적용";
        applyBtn.disabled = already;
        applyBtn.addEventListener("click", async () => {
          try {
            const store = await invoke("apply_audit_directives", {
              auditId: audit.id,
              directives: [item],
            });
            qState.store = store;
            syncNavAndBadges();
            renderDiagnosisCard(getActiveAudit());
            showToast("개선 지침이 다음 생성에 자동 적용됩니다.");
          } catch (err) {
            presentParsedError(err, "개선 지침 적용 실패");
          }
        });

        card.append(body, applyBtn);
        els.suggestedList.appendChild(card);
      }
    }
  }

  function renderDirectivesPane() {
    if (els.dirBizSelect) els.dirBizSelect.value = qState.dirBizId || "";
    if (els.dirChannelSelect) els.dirChannelSelect.value = qState.dirChannel || "blog";

    const list = pure.filterDirectivesForScope(
      qState.store.directives,
      qState.dirBizId || null,
      qState.dirChannel
    );
    const activeLines = pure.buildDirectivePromptLines(
      qState.store.directives,
      qState.dirBizId || null,
      qState.dirChannel
    );

    if (els.dirActiveCount) {
      els.dirActiveCount.textContent = `${activeLines.length}건 활성`;
    }
    if (els.dirPreviewPre) {
      els.dirPreviewPre.textContent =
        activeLines.length > 0
          ? activeLines.map((l) => `- ${l}`).join("\n")
          : "현재 선택된 업체 × 채널에 활성화된 개선 지침이 없습니다.";
    }

    if (!els.dirList) return;
    els.dirList.innerHTML = "";
    if (list.length === 0) {
      const empty = document.createElement("div");
      empty.className = "muted";
      empty.textContent = "등록된 지침이 없습니다. 게시물을 평가하거나 아래에서 직접 추가해 보세요.";
      els.dirList.appendChild(empty);
      return;
    }

    for (const d of list) {
      const row = document.createElement("div");
      row.className = `quality-directive-card${d.active ? "" : " is-inactive"}`;

      const toggleLabel = document.createElement("label");
      toggleLabel.className = "check-option check-option-sm";
      const chk = document.createElement("input");
      chk.type = "checkbox";
      chk.checked = Boolean(d.active);
      chk.addEventListener("change", async () => {
        try {
          qState.store = await invoke("toggle_quality_directive", {
            id: d.id,
            active: chk.checked,
          });
          syncNavAndBadges();
          renderDirectivesPane();
        } catch (err) {
          chk.checked = !chk.checked;
          presentParsedError(err, "지침 상태 변경 실패");
        }
      });
      toggleLabel.appendChild(chk);

      const body = document.createElement("div");
      body.className = "quality-directive-body";
      const badge = document.createElement("span");
      badge.className = "pill pill-neutral";
      badge.textContent = pure.categoryLabel(d.category);
      const text = document.createElement("strong");
      text.textContent = d.rule_text;
      body.append(badge, text);
      if (d.reason) {
        const reason = document.createElement("span");
        reason.className = "hint";
        reason.textContent = d.reason;
        body.appendChild(reason);
      }

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn btn-ghost btn-sm";
      delBtn.textContent = "삭제";
      delBtn.addEventListener("click", async () => {
        try {
          qState.store = await invoke("delete_quality_directive", { id: d.id });
          syncNavAndBadges();
          renderDirectivesPane();
          showToast("지침을 삭제했습니다.");
        } catch (err) {
          presentParsedError(err, "지침 삭제 실패");
        }
      });

      row.append(toggleLabel, body, delBtn);
      els.dirList.appendChild(row);
    }
  }

  function readAuditFromForm() {
    const base = getActiveAudit();
    const publishedAt = parseDateInputMs(els.publishedDate?.value) || base.published_at || null;
    const views = parseOptU64(els.viewsInput);
    const likes = parseOptU64(els.likesInput);
    const comments = parseOptU64(els.commentsInput);
    const saves = parseOptU64(els.savesInput);
    const shares = parseOptU64(els.sharesInput);

    return {
      ...base,
      channel: els.channelSelect?.value === "sns" ? "sns" : "blog",
      platform: els.platformSelect?.value || "other",
      business_id: els.businessSelect?.value || null,
      url: els.urlInput?.value.trim() || "",
      title: els.titleInput?.value.trim() || "",
      content_excerpt: els.excerptInput?.value.trim() || "",
      published_at: publishedAt,
      metrics: {
        ...(base.metrics || {}),
        views,
        likes,
        comments,
        saves,
        shares,
      },
      updated_at: Date.now(),
    };
  }

  async function loadStore({ selectFirstIfNone = false } = {}) {
    try {
      const store = await invoke("load_quality_store");
      qState.store = {
        audits: Array.isArray(store?.audits) ? store.audits : [],
        directives: Array.isArray(store?.directives) ? store.directives : [],
      };
      if (selectFirstIfNone && !qState.activeAuditId && qState.store.audits.length > 0) {
        qState.activeAuditId = qState.store.audits[0].id;
      }
      syncNavAndBadges();
      renderAuditsSidebar();
      if (qState.initialized) {
        renderAuditForm();
        if (qState.subtab === "directives") renderDirectivesPane();
      }
    } catch (err) {
      presentParsedError(err, "품질 데이터 불러오기 실패");
    }
  }

  async function collectMetricsViaCdp() {
    const draft = readAuditFromForm();
    if (!draft.url) {
      showToast("수집할 게시물 URL을 먼저 입력해 주세요.");
      els.urlInput?.focus();
      return;
    }
    setBusy(true, "전용 Chrome(CDP)으로 게시물 지표 수집 중...");
    try {
      const res = await invoke("collect_post_metrics", {
        req: {
          url: draft.url,
          platform_hint: draft.platform !== "other" ? draft.platform : null,
          business_id: draft.business_id || null,
          profile_id: draft.profile_id || null,
        },
      });

      const merged = {
        ...draft,
        channel: res.channel || draft.channel,
        platform: res.platform || draft.platform,
        title: res.title || draft.title,
        content_excerpt: res.content_excerpt || draft.content_excerpt,
        published_at: res.published_at || draft.published_at,
        metrics: {
          views: res.metrics?.views ?? draft.metrics.views,
          likes: res.metrics?.likes ?? draft.metrics.likes,
          comments: res.metrics?.comments ?? draft.metrics.comments,
          saves: res.metrics?.saves ?? draft.metrics.saves,
          shares: res.metrics?.shares ?? draft.metrics.shares,
          source: "cdp",
          collected_at: res.metrics?.collected_at || Date.now(),
          notes: res.metrics?.notes || [],
        },
      };
      if (qState.store.audits.some((a) => a.id === merged.id)) {
        const saved = await invoke("upsert_quality_audit", { audit: merged });
        qState.activeAuditId = saved.id;
        await loadStore();
      } else {
        qState.draftAudit = merged;
        renderAuditForm();
      }
      showToast(
        res.needs_login
          ? "로그인이 필요한 페이지입니다. 전용 Chrome으로 로그인 후 다시 시도해 주세요."
          : "CDP 수집을 완료했습니다. 빠진 지표는 직접 보완할 수 있습니다."
      );
    } catch (err) {
      presentParsedError(err, "CDP 지표 수집 실패");
    } finally {
      setBusy(false);
    }
  }

  async function evaluateCurrentAudit() {
    const audit = readAuditFromForm();
    if (!audit.title && !audit.url && !audit.content_excerpt) {
      showToast("게시물 URL, 제목 또는 본문 요약을 입력해 주세요.");
      return;
    }
    setBusy(true, "AI가 게시물 성과와 품질을 종합 진단 중...");
    try {
      const updated = await invoke("evaluate_quality_audit", {
        req: {
          audit,
          model: bridge.getTextModel?.() || null,
          auto_apply_directives: Boolean(els.autoApplyChk?.checked),
        },
      });
      qState.activeAuditId = updated.id;
      qState.draftAudit = null;
      await loadStore();
      showToast("AI 품질 평가가 완료되었습니다.");
    } catch (err) {
      presentParsedError(err, "AI 품질 평가 실패");
    } finally {
      setBusy(false);
    }
  }

  async function submitConversion(status) {
    const audit = readAuditFromForm();
    setBusy(true, "문의전환 응답을 반영해 개선 방향을 도출 중...");
    try {
      if (!qState.store.audits.some((a) => a.id === audit.id)) {
        await invoke("upsert_quality_audit", { audit });
      }
      const updated = await invoke("submit_conversion_feedback", {
        req: {
          audit_id: audit.id,
          status,
          note: els.conversionNote?.value.trim() || "",
          model: bridge.getTextModel?.() || null,
          auto_apply_directives: Boolean(els.autoApplyChk?.checked),
        },
      });
      qState.activeAuditId = updated.id;
      qState.draftAudit = null;
      await loadStore();
      showToast(
        status === "yes"
          ? "강점 유지 지침을 정리했습니다."
          : "전환율 개선 지침과 이벤트 게시물 기획안을 생성했습니다."
      );
    } catch (err) {
      presentParsedError(err, "문의전환 반영 실패");
    } finally {
      setBusy(false);
    }
  }

  // Event bindings
  els.newAuditBtn?.addEventListener("click", () => {
    qState.activeAuditId = null;
    qState.draftAudit = makeNewAuditDraft();
    setSubtab("audit");
    renderAuditsSidebar();
    renderAuditForm();
    els.urlInput?.focus();
  });

  for (const tab of els.filterTabs) {
    tab.addEventListener("click", () => {
      qState.filter = tab.dataset.qualityFilter || "all";
      for (const b of els.filterTabs) b.classList.toggle("active", b === tab);
      renderAuditsSidebar();
    });
  }

  els.sidebarBizSelect?.addEventListener("change", () => {
    qState.sidebarBiz = els.sidebarBizSelect.value;
    renderAuditsSidebar();
  });

  els.auditSearch?.addEventListener("input", () => {
    qState.searchQuery = els.auditSearch.value || "";
    renderAuditsSidebar();
  });

  for (const btn of els.subtabBtns) {
    btn.addEventListener("click", () => setSubtab(btn.dataset.qualitySubtab));
  }

  els.pickBlogSelect?.addEventListener("change", () => {
    const picked = qState.blogCandidates.find((c) => c.key === els.pickBlogSelect.value);
    if (!picked) return;
    qState.activeAuditId = null;
    const d = makeNewAuditDraft();
    d.channel = "blog";
    d.platform = picked.platform === "tistory" ? "tistory" : "naver";
    d.business_id = picked.businessId || null;
    d.profile_id = picked.profileId || null;
    d.source_kind = "saved_post";
    d.source_id = picked.postId;
    d.url = picked.url;
    d.title = picked.title;
    d.content_excerpt = stripHtmlClient(picked.html);
    d.published_at = picked.uploadedAt || null;
    qState.draftAudit = d;
    renderAuditsSidebar();
    renderAuditForm();
  });

  els.pickCnSelect?.addEventListener("change", () => {
    const deck = qState.cardnewsDecks.find((d) => d.id === els.pickCnSelect.value);
    if (!deck) return;
    qState.activeAuditId = null;
    const d = makeNewAuditDraft();
    d.channel = "sns";
    d.platform = "instagram";
    d.business_id = deck.business_id || null;
    d.source_kind = "cardnews_deck";
    d.source_id = deck.id;
    d.title = deck.title || deck.topic || "";
    const slideSummary = (deck.slides || [])
      .map((s) => `${s.headline || ""} ${s.body_text || ""}`.trim())
      .filter(Boolean)
      .join(" / ");
    d.content_excerpt = [deck.caption || "", slideSummary].filter(Boolean).join("\n").slice(0, 900);
    d.published_at = deck.updated_at || deck.created_at || null;
    qState.draftAudit = d;
    renderAuditsSidebar();
    renderAuditForm();
  });

  els.channelSelect?.addEventListener("change", () => {
    if (!els.platformSelect) return;
    const ch = els.channelSelect.value;
    if (ch === "blog" && !["naver", "tistory"].includes(els.platformSelect.value)) {
      els.platformSelect.value = "naver";
    } else if (ch === "sns" && ["naver", "tistory"].includes(els.platformSelect.value)) {
      els.platformSelect.value = "instagram";
    }
  });

  els.publishedDate?.addEventListener("change", () => {
    syncElapsedBadge(parseDateInputMs(els.publishedDate.value));
  });

  els.collectBtn?.addEventListener("click", () => void collectMetricsViaCdp());
  els.openChromeBtn?.addEventListener("click", async () => {
    const audit = getActiveAudit();
    const url = els.urlInput?.value.trim() || "https://www.instagram.com/";
    try {
      await invoke("open_in_dedicated_chrome", {
        url,
        businessId: els.businessSelect?.value || null,
        profileId: audit.profile_id || null,
      });
    } catch (err) {
      presentParsedError(err, "전용 Chrome 열기 실패");
    }
  });

  els.saveDraftBtn?.addEventListener("click", async () => {
    const audit = readAuditFromForm();
    try {
      const saved = await invoke("upsert_quality_audit", { audit });
      qState.activeAuditId = saved.id;
      qState.draftAudit = null;
      await loadStore();
      showToast("평가 항목을 저장했습니다.");
    } catch (err) {
      presentParsedError(err, "평가 저장 실패");
    }
  });

  els.evaluateBtn?.addEventListener("click", () => void evaluateCurrentAudit());
  els.cancelBtn?.addEventListener("click", () => {
    void invoke("cancel_active_task");
    showToast("품질 분석 중단을 요청했습니다.");
  });
  els.convYesBtn?.addEventListener("click", () => void submitConversion("yes"));
  els.convNoBtn?.addEventListener("click", () => void submitConversion("no"));

  els.deleteAuditBtn?.addEventListener("click", async () => {
    const audit = getActiveAudit();
    try {
      qState.store = await invoke("delete_quality_audit", { id: audit.id });
      qState.activeAuditId = qState.store.audits[0]?.id || null;
      qState.draftAudit = qState.activeAuditId ? null : makeNewAuditDraft();
      syncNavAndBadges();
      renderAuditsSidebar();
      renderAuditForm();
      showToast("평가 기록을 삭제했습니다.");
    } catch (err) {
      presentParsedError(err, "평가 삭제 실패");
    }
  });

  els.applyAllDirBtn?.addEventListener("click", async () => {
    const audit = getActiveAudit();
    const items = audit.diagnosis?.suggested_directives || [];
    if (items.length === 0) return;
    try {
      qState.store = await invoke("apply_audit_directives", {
        auditId: audit.id,
        directives: items,
      });
      syncNavAndBadges();
      renderDiagnosisCard(getActiveAudit());
      showToast("모든 추천 지침을 활성 지침에 적용했습니다.");
    } catch (err) {
      presentParsedError(err, "지침 일괄 적용 실패");
    }
  });

  els.dirBizSelect?.addEventListener("change", () => {
    qState.dirBizId = els.dirBizSelect.value || "";
    renderDirectivesPane();
  });
  els.dirChannelSelect?.addEventListener("change", () => {
    qState.dirChannel = els.dirChannelSelect.value === "sns" ? "sns" : "blog";
    renderDirectivesPane();
  });

  els.addDirBtn?.addEventListener("click", async () => {
    const text = els.addDirText?.value.trim() || "";
    if (!text) {
      showToast("추가할 지침 내용을 입력해 주세요.");
      els.addDirText?.focus();
      return;
    }
    try {
      qState.store = await invoke("upsert_quality_directive", {
        directive: {
          id: `qdir_manual_${Date.now()}`,
          business_id: qState.dirBizId || null,
          channel: qState.dirChannel,
          category: els.addDirCat?.value || "custom",
          rule_text: text,
          reason: "사용자 직접 등록",
          source_audit_id: null,
          active: true,
          created_at: Date.now(),
          updated_at: Date.now(),
        },
      });
      if (els.addDirText) els.addDirText.value = "";
      syncNavAndBadges();
      renderDirectivesPane();
      showToast("개선 지침을 추가했습니다.");
    } catch (err) {
      presentParsedError(err, "지침 추가 실패");
    }
  });

  listen("quality-store-updated", () => {
    void loadStore();
  });

  window.QualityStudio = {
    async onActivate() {
      qState.initialized = true;
      syncBusinessDropdowns();
      try {
        const decks = await invoke("load_cardnews_decks");
        qState.cardnewsDecks = Array.isArray(decks) ? decks : [];
      } catch (_) {}
      syncSourcePickers();
      await loadStore({ selectFirstIfNone: true });
    },
    onSharedStateChanged() {
      syncBusinessDropdowns();
      syncSourcePickers();
    },
    openDirectives(businessId = "", channel = "blog") {
      qState.dirBizId = businessId || "";
      qState.dirChannel = channel === "sns" ? "sns" : "blog";
      bridge.setStageTab?.("quality");
      setSubtab("directives");
      syncBusinessDropdowns();
      renderDirectivesPane();
    },
    async openAudit(auditId) {
      qState.initialized = true;
      await loadStore();
      setSubtab("audit");
      if (auditId && (qState.store.audits || []).some((a) => a.id === auditId)) {
        qState.activeAuditId = auditId;
        qState.draftAudit = null;
        renderAuditsSidebar();
        renderAuditForm();
      }
    },
    getDirectives: () => qState.store.directives,
  };
})();
