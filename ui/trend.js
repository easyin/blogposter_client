(function (root, factory) {
  const exportsObj = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = exportsObj;
  }
  if (root) {
    root.TrendPure = exportsObj;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const SERIES_COLORS = [
    "#4c6ef5",
    "#0ea572",
    "#f59e0b",
    "#ec4899",
    "#8b5cf6",
    "#06b6d4",
    "#ef4444",
    "#84cc16",
    "#f97316",
    "#6366f1",
  ];

  function formatVolume(val) {
    if (typeof val !== "number" || !Number.isFinite(val)) return "-";
    if (val >= 10000) {
      const man = val / 10000;
      return `${man >= 10 ? Math.round(man) : man.toFixed(1)}만`;
    }
    return Math.round(val).toLocaleString("ko-KR");
  }

  function formatMomentum(val) {
    if (typeof val !== "number" || !Number.isFinite(val)) return "-";
    const rounded = Math.round(val * 10) / 10;
    const sign = rounded > 0 ? "+" : "";
    return `${sign}${rounded}%`;
  }

  function formatSaturation(val) {
    if (typeof val !== "number" || !Number.isFinite(val)) return "-";
    return val.toFixed(2);
  }

  function parseManualKeywords(raw) {
    const parts = String(raw || "")
      .split(/[,;\n]+/)
      .map((s) => s.trim())
      .filter(Boolean);
    const out = [];
    const seen = new Set();
    for (const kw of parts) {
      const norm = kw.replace(/\s+/g, "").toLowerCase();
      if (!seen.has(norm)) {
        seen.add(norm);
        out.push(kw);
        if (out.length >= 10) break;
      }
    }
    return out;
  }

  function effectiveMomentum(item) {
    const hasN = typeof item?.naver_momentum_pct === "number";
    const hasG = typeof item?.google_momentum_pct === "number";
    if (hasN && hasG) return (item.naver_momentum_pct + item.google_momentum_pct) / 2;
    if (hasN) return item.naver_momentum_pct;
    if (hasG) return item.google_momentum_pct;
    return -Infinity;
  }

  function sortKeywordMetrics(list, sortKey = "score") {
    const arr = Array.isArray(list) ? [...list] : [];
    return arr.sort((a, b) => {
      if (sortKey === "volume") {
        return (b.naver_total_volume ?? -1) - (a.naver_total_volume ?? -1);
      }
      if (sortKey === "momentum") {
        return effectiveMomentum(b) - effectiveMomentum(a);
      }
      if (sortKey === "saturation") {
        const sa = typeof a.saturation_ratio === "number" ? a.saturation_ratio : Infinity;
        const sb = typeof b.saturation_ratio === "number" ? b.saturation_ratio : Infinity;
        return sa - sb;
      }
      return (b.opportunity_score ?? 0) - (a.opportunity_score ?? 0);
    });
  }

  function parseDateMs(dateStr) {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(String(dateStr || "").trim());
    if (!m) return NaN;
    const ms = Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
    return Number.isFinite(ms) ? ms : NaN;
  }

  /**
   * Builds normalized SVG chart coordinates for up to 10 keywords across Naver/Google/overlay modes.
   */
  function buildSvgChartModel(keywords, mode = "overlay", opts = {}) {
    const width = opts.width || 640;
    const height = opts.height || 230;
    const pad = { top: 18, right: 16, bottom: 28, left: 34 };
    const plotW = Math.max(40, width - pad.left - pad.right);
    const plotH = Math.max(40, height - pad.top - pad.bottom);

    const hiddenSet = opts.hiddenKeywords instanceof Set ? opts.hiddenKeywords : new Set();
    const candidates = (Array.isArray(keywords) ? keywords : [])
      .filter((k) => k && (k.is_primary || (k.naver_trend?.length || 0) > 0 || (k.google_trend?.length || 0) > 0))
      .slice(0, 10);

    const seriesSpecs = [];
    const dateSet = new Set();

    candidates.forEach((kw, idx) => {
      const color = SERIES_COLORS[idx % SERIES_COLORS.length];
      const isHidden = hiddenSet.has(kw.keyword);
      const addSeries = (source, rawPoints, dashed) => {
        if (!Array.isArray(rawPoints) || rawPoints.length === 0) return;
        for (const p of rawPoints) {
          if (p?.date) dateSet.add(p.date);
        }
        seriesSpecs.push({
          id: `${kw.keyword}__${source}`,
          keyword: kw.keyword,
          source,
          label: mode === "overlay" ? `${kw.keyword} (${source === "naver" ? "네이버" : "구글"})` : kw.keyword,
          color,
          dashed,
          hidden: isHidden,
          rawPoints,
        });
      };

      if (mode === "naver") {
        addSeries("naver", kw.naver_trend, false);
      } else if (mode === "google") {
        addSeries("google", kw.google_trend, false);
      } else {
        addSeries("naver", kw.naver_trend, false);
        addSeries("google", kw.google_trend, true);
      }
    });

    const dates = Array.from(dateSet).sort();
    const dateCount = dates.length;
    const dateMs = dates.map(parseDateMs);
    const useTimeScale =
      dateCount > 1 &&
      dateMs.every(Number.isFinite) &&
      dateMs[dateCount - 1] > dateMs[0];
    const minMs = useTimeScale ? dateMs[0] : 0;
    const spanMs = useTimeScale ? dateMs[dateCount - 1] - minMs : 1;

    const xForIndex = (i) => {
      if (dateCount <= 1) return pad.left + plotW / 2;
      if (useTimeScale) {
        return pad.left + ((dateMs[i] - minMs) / spanMs) * plotW;
      }
      return pad.left + (i / (dateCount - 1)) * plotW;
    };
    const yForValue = (val) => {
      const clamped = Math.max(0, Math.min(100, Number(val) || 0));
      return pad.top + plotH - (clamped / 100) * plotH;
    };

    const xPositions = dates.map((d, i) => ({ date: d, x: xForIndex(i) }));
    const series = seriesSpecs.map((spec) => {
      const valueByDate = new Map();
      for (const p of spec.rawPoints) {
        if (!p?.date) continue;
        const val = Math.max(0, Math.min(100, Number(p.value) || 0));
        valueByDate.set(p.date, val);
      }
      const points = [];
      for (let i = 0; i < dates.length; i += 1) {
        const d = dates[i];
        if (!valueByDate.has(d)) continue;
        const val = valueByDate.get(d);
        points.push({ date: d, value: val, x: xPositions[i].x, y: yForValue(val) });
      }
      const pathD = points
        .map((pt, i) => `${i === 0 ? "M" : "L"}${pt.x.toFixed(1)},${pt.y.toFixed(1)}`)
        .join(" ");
      return {
        ...spec,
        points,
        valueByDate,
        pathD,
      };
    });

    return {
      width,
      height,
      pad,
      plotW,
      plotH,
      dates,
      series,
      yTicks: [0, 25, 50, 75, 100].map((v) => ({ value: v, y: yForValue(v) })),
      xPositions,
    };
  }

  /**
   * Samples a series at SVG X coordinate (exact point on matching date, otherwise linear interpolation along the drawn segment).
   */
  function sampleSeriesAtX(series, x, date) {
    if (!series || !Array.isArray(series.points) || series.points.length === 0) return null;
    if (date && series.valueByDate?.has(date)) {
      const pt = series.points.find((p) => p.date === date);
      if (pt) return { value: pt.value, y: pt.y, interpolated: false };
    }
    const pts = series.points;
    if (x < pts[0].x || x > pts[pts.length - 1].x) return null;
    for (let i = 0; i < pts.length - 1; i += 1) {
      const p0 = pts[i];
      const p1 = pts[i + 1];
      if (x >= p0.x && x <= p1.x) {
        if (x === p0.x) return { value: p0.value, y: p0.y, interpolated: false };
        if (x === p1.x) return { value: p1.value, y: p1.y, interpolated: false };
        const t = p1.x > p0.x ? (x - p0.x) / (p1.x - p0.x) : 0;
        return {
          value: p0.value + t * (p1.value - p0.value),
          y: p0.y + t * (p1.y - p0.y),
          interpolated: true,
        };
      }
    }
    return null;
  }

  return {
    SERIES_COLORS,
    formatVolume,
    formatMomentum,
    formatSaturation,
    parseManualKeywords,
    sortKeywordMetrics,
    buildSvgChartModel,
    sampleSeriesAtX,
  };
});

(function () {
  "use strict";

  if (typeof window === "undefined" || !window.BlogPosterBridge) return;

  const bridge = window.BlogPosterBridge;
  const pure = window.TrendPure;
  const {
    invoke,
    listen,
    state: sharedState,
    presentParsedError,
    showAlert,
    showToast,
    appendLog,
    reportTrayProgress,
    notifyCompletionIfUnfocused,
    formatShortTimestamp,
    createSidebarTaskItem,
    applySidebarProgressBar,
    renderSidebarEmptyState,
  } = bridge;

  const SVG_NS = "http://www.w3.org/2000/svg";

  const els = {
    reportsCount: document.getElementById("trend-reports-count"),
    newAnalysisBtn: document.getElementById("trend-new-analysis-btn"),
    reportSearch: document.getElementById("trend-report-search"),
    reportsList: document.getElementById("trend-reports-list"),

    naverStatusChip: document.getElementById("trend-naver-status-chip"),
    openSettingsBtn: document.getElementById("trend-open-settings-btn"),
    naverWarningBanner: document.getElementById("trend-naver-warning-banner"),
    naverWarningDesc: document.getElementById("trend-naver-warning-desc"),
    warnOpenapiChip: document.getElementById("trend-warn-openapi-chip"),
    warnAdChip: document.getElementById("trend-warn-ad-chip"),
    bannerSetupBtn: document.getElementById("trend-banner-setup-btn"),
    reportNaverAlert: document.getElementById("trend-report-naver-alert"),
    reportNaverAlertText: document.getElementById("trend-report-naver-alert-text"),
    reportSetupBtn: document.getElementById("trend-report-setup-btn"),
    promptInput: document.getElementById("trend-prompt-input"),
    presetChips: Array.from(document.querySelectorAll("[data-trend-preset]")),
    businessSelect: document.getElementById("trend-business-select"),
    rangeSelect: document.getElementById("trend-range-select"),
    geoSelect: document.getElementById("trend-geo-select"),
    manualKeywordsInput: document.getElementById("trend-manual-keywords"),
    analyzeBtn: document.getElementById("trend-analyze-btn"),
    cancelBtn: document.getElementById("trend-cancel-btn"),
    statusText: document.getElementById("trend-status-text"),
    progressWrap: document.getElementById("trend-progress-wrap"),
    progressFill: document.getElementById("trend-progress-fill"),
    progressStage: document.getElementById("trend-progress-stage"),

    dashboard: document.getElementById("trend-report-dashboard"),
    reportTitleInput: document.getElementById("trend-report-title-input"),
    reportMeta: document.getElementById("trend-report-meta"),
    saveTitleBtn: document.getElementById("trend-save-title-btn"),
    reanalyzeBtn: document.getElementById("trend-reanalyze-btn"),
    toSchedulerBtn: document.getElementById("trend-to-scheduler-blog-btn"),

    sourceBadges: document.getElementById("trend-source-badges"),
    kpiGrid: document.getElementById("trend-kpi-grid"),
    intentSummary: document.getElementById("trend-intent-summary"),
    executiveSummary: document.getElementById("trend-executive-summary"),

    chartModeTabs: Array.from(document.querySelectorAll("[data-trend-chart-mode]")),
    chartLegend: document.getElementById("trend-chart-legend"),
    chartBox: document.getElementById("trend-chart-box"),
    demographicsBox: document.getElementById("trend-demographics-box"),
    risingChips: document.getElementById("trend-rising-chips"),
    dailyChips: document.getElementById("trend-daily-chips"),

    tableSort: document.getElementById("trend-table-sort"),
    keywordsTbody: document.getElementById("trend-keywords-tbody"),
    recFilterTabs: Array.from(document.querySelectorAll("[data-trend-rec-filter]")),
    recommendationsGrid: document.getElementById("trend-recommendations-grid"),
  };

  const tState = {
    initialized: false,
    busy: false,
    reports: [],
    activeReportId: null,
    searchQuery: "",
    chartMode: "overlay",
    hiddenChartKeywords: new Set(),
    expandedKeyword: null,
    sortKey: "score",
    recFilter: "all",
    confirmDeleteId: null,
    confirmDeleteTimer: null,
    pendingAnalysis: null,
  };

  function getActiveReport() {
    return tState.reports.find((r) => r.id === tState.activeReportId) || null;
  }

  function syncNaverStatusChip() {
    const cfg = bridge.getTrendSettings?.() || {};
    const hasOa = Boolean(cfg.naver_client_id?.trim() && cfg.naver_client_secret?.trim());
    const hasAd = Boolean(
      cfg.naver_ad_api_key?.trim() &&
        cfg.naver_ad_secret_key?.trim() &&
        cfg.naver_ad_customer_id?.trim()
    );

    if (els.naverStatusChip) {
      els.naverStatusChip.classList.remove("pill-ok", "pill-warn", "pill-err", "pill-neutral");
      if (hasOa && hasAd) {
        els.naverStatusChip.classList.add("pill-ok");
        els.naverStatusChip.textContent = "✓ 네이버+구글 전체 연동";
      } else if (hasOa || hasAd) {
        els.naverStatusChip.classList.add("pill-warn");
        els.naverStatusChip.textContent = "⚠️ 네이버 일부만 연동";
      } else {
        els.naverStatusChip.classList.add("pill-err");
        els.naverStatusChip.textContent = "⚠️ 네이버 API 미연동";
      }
    }

    if (els.naverWarningBanner) {
      const fullyConnected = hasOa && hasAd;
      els.naverWarningBanner.classList.toggle("hidden", fullyConnected);
      if (els.warnOpenapiChip) {
        els.warnOpenapiChip.classList.remove("pill-ok", "pill-err");
        els.warnOpenapiChip.classList.add(hasOa ? "pill-ok" : "pill-err");
        els.warnOpenapiChip.textContent = hasOa
          ? "✓ NAVER API HUB 연동됨 (추이·블로그)"
          : "✗ NAVER API HUB 미연동 (추이·블로그 문서수)";
      }
      if (els.warnAdChip) {
        els.warnAdChip.classList.remove("pill-ok", "pill-err");
        els.warnAdChip.classList.add(hasAd ? "pill-ok" : "pill-err");
        els.warnAdChip.textContent = hasAd
          ? "✓ 네이버 검색광고 연동됨 (월간 검색량)"
          : "✗ 네이버 검색광고 미연동 (월간 검색량)";
      }
      if (els.naverWarningDesc) {
        els.naverWarningDesc.textContent =
          !hasOa && !hasAd
            ? "현재 Google Trends · 자동완성 데이터만 수집됩니다. 네이버 월간 검색량(PC/모바일), 추이, 블로그 포화도까지 분석하려면 API 키를 등록해 주세요."
            : !hasAd
              ? "네이버 검색광고 키가 미설정되어 월간 검색량(PC/모바일)과 블로그 포화도가 비어 나옵니다."
              : "NAVER API HUB 키가 미설정되어 네이버 데이터랩 추이와 블로그 경쟁 문서수가 비어 나옵니다.";
      }
    }
  }

  function syncBusinessSelect() {
    if (!els.businessSelect) return;
    const prev = els.businessSelect.value || sharedState.selectedBusinessId || "";
    els.businessSelect.innerHTML = "";
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = "업체 연동 안 함 (일반 주제 분석)";
    els.businessSelect.appendChild(noneOpt);
    for (const biz of sharedState.businesses || []) {
      const opt = document.createElement("option");
      opt.value = biz.id;
      opt.textContent = biz.category ? `${biz.name} (${biz.category})` : biz.name;
      els.businessSelect.appendChild(opt);
    }
    els.businessSelect.value = (sharedState.businesses || []).some((b) => b.id === prev) ? prev : "";
  }

  function setBusy(busy, stage = "") {
    tState.busy = busy;
    if (els.analyzeBtn) {
      els.analyzeBtn.disabled = busy;
      els.analyzeBtn.textContent = busy ? "데이터 수집 · 분석 중..." : "트렌드 분석 시작";
    }
    if (els.reanalyzeBtn) els.reanalyzeBtn.disabled = busy;
    els.cancelBtn?.classList.toggle("hidden", !busy);
    els.progressWrap?.classList.toggle("hidden", !busy && !stage);
    if (els.statusText) {
      els.statusText.textContent = stage || "";
      els.statusText.classList.remove("is-err");
    }
    if (!busy) {
      reportTrayProgress?.("trend", null);
    }
  }

  function setProgress(pct, stage) {
    const clamped = Math.max(0, Math.min(100, Number(pct) || 0));
    els.progressWrap?.classList.remove("hidden");
    if (els.progressFill) {
      els.progressFill.style.transform = `scaleX(${clamped / 100})`;
    }
    if (els.progressStage) els.progressStage.textContent = stage || "";
    if (els.statusText) els.statusText.textContent = stage || "";
    reportTrayProgress?.("trend", clamped, stage || "트렌드 분석 중");

    if (tState.pendingAnalysis) {
      tState.pendingAnalysis.pct = clamped;
      tState.pendingAnalysis.shortText = stage || "트렌드 분석 중...";
      const existingRow = els.reportsList?.querySelector(
        `.sidebar-task-item[data-report-id="${CSS.escape(tState.pendingAnalysis.id)}"]`
      );
      const bar = existingRow?.querySelector(".sidebar-task-progress");
      if (!(bar && applySidebarProgressBar?.(bar, tState.pendingAnalysis))) {
        renderReportsSidebar();
      }
    }
  }

  function renderReportsSidebar() {
    if (!els.reportsList) return;
    const q = tState.searchQuery.trim().toLowerCase();
    const filtered = tState.reports.filter((r) => {
      if (!q) return true;
      return (
        String(r.title || "").toLowerCase().includes(q) ||
        String(r.prompt || "").toLowerCase().includes(q) ||
        (r.primary_keywords || []).some((k) => k.toLowerCase().includes(q))
      );
    });

    const pending = tState.pendingAnalysis;
    if (els.reportsCount) {
      els.reportsCount.textContent = String(tState.reports.length + (pending ? 1 : 0));
    }

    if (filtered.length === 0 && !pending) {
      const emptyMsg =
        tState.reports.length === 0
          ? "아직 저장된 트렌드 분석이 없습니다. 오른쪽에서 프롬프트를 입력해 분석을 시작하세요."
          : "검색 조건에 맞는 리포트가 없습니다.";
      if (renderSidebarEmptyState) {
        renderSidebarEmptyState(els.reportsList, emptyMsg);
      } else {
        els.reportsList.innerHTML = "";
        const empty = document.createElement("div");
        empty.className = "hint";
        empty.textContent = emptyMsg;
        els.reportsList.appendChild(empty);
      }
      return;
    }

    els.reportsList.innerHTML = "";
    if (pending && createSidebarTaskItem) {
      const pendingTags = [{ text: "분석 중", variant: "mode" }];
      if (pending.businessName) {
        pendingTags.push({ text: pending.businessName, variant: "biz" });
      }
      els.reportsList.appendChild(
        createSidebarTaskItem({
          title: pending.title || "새 트렌드 분석",
          active: true,
          dataset: { reportId: pending.id },
          tags: pendingTags,
          meta: `${pending.geo} · ${pending.range} 분석 중`,
          progress: pending,
          onSelect: () => {},
        })
      );
    }

    for (const rep of filtered) {
      const ts = formatShortTimestamp ? formatShortTimestamp(rep.updated_at) : "";
      const kws = (rep.primary_keywords || []).slice(0, 3).join(", ");
      if (createSidebarTaskItem) {
        els.reportsList.appendChild(
          createSidebarTaskItem({
            title: rep.title || "트렌드 리포트",
            active: rep.id === tState.activeReportId && !pending,
            dataset: { reportId: rep.id },
            tags: rep.business_name ? [{ text: rep.business_name, variant: "biz" }] : [],
            meta: `${rep.recommendations?.length || 0}개 추천${kws ? ` · ${kws}` : ""}`,
            bottomRight: ts,
            onSelect: () => selectReport(rep.id),
            deleteConfig: {
              isConfirming: tState.confirmDeleteId === rep.id,
              title: "리포트 삭제",
              ariaLabel: `${rep.title || "트렌드 리포트"} 삭제`,
              onRequestConfirm: () => {
                clearTimeout(tState.confirmDeleteTimer);
                tState.confirmDeleteId = rep.id;
                tState.confirmDeleteTimer = setTimeout(() => {
                  tState.confirmDeleteId = null;
                  renderReportsSidebar();
                }, 3000);
                renderReportsSidebar();
              },
              onConfirmDelete: async () => {
                clearTimeout(tState.confirmDeleteTimer);
                tState.confirmDeleteId = null;
                try {
                  const remaining = await invoke("delete_trend_report", { id: rep.id });
                  tState.reports = Array.isArray(remaining) ? remaining : [];
                  if (tState.activeReportId === rep.id) {
                    tState.activeReportId = tState.reports[0]?.id || null;
                  }
                  renderReportsSidebar();
                  renderActiveReport();
                  showToast("트렌드 리포트를 삭제했습니다.");
                } catch (err) {
                  presentParsedError(err, "트렌드 리포트 삭제 실패");
                }
              },
            },
          })
        );
      }
    }
  }

  function initDefaultHiddenChartKeywords(report) {
    tState.hiddenChartKeywords.clear();
    if (!report) return;
    const withSeries = (report.keywords || []).filter(
      (k) => k && (k.is_primary || (k.naver_trend?.length || 0) > 0 || (k.google_trend?.length || 0) > 0)
    );
    // Keep top 5 visible by default; keywords 6..10 stay toggleable in legend
    withSeries.slice(5, 10).forEach((k) => tState.hiddenChartKeywords.add(k.keyword));
  }

  function selectReport(reportId) {
    tState.activeReportId = reportId;
    initDefaultHiddenChartKeywords(getActiveReport());
    tState.expandedKeyword = null;
    renderReportsSidebar();
    renderActiveReport();
  }

  function renderSourceBadges(report) {
    if (!els.sourceBadges) return;
    els.sourceBadges.innerHTML = "";
    const st = report.source_status || {};
    const entries = [
      { label: "네이버 검색광고", val: st.naver_searchad },
      { label: "네이버 데이터랩", val: st.naver_datalab },
      { label: "네이버 블로그", val: st.naver_blog },
      { label: "Google Trends", val: st.google_trends },
      { label: "자동완성", val: st.autocomplete },
    ];
    for (const item of entries) {
      const pill = document.createElement("span");
      const val = String(item.val || "미수집");
      const isOk = val.startsWith("연결됨") || val.startsWith("연관어");
      pill.className = `pill ${isOk ? "pill-ok" : val === "미설정" ? "pill-neutral" : "pill-warn"}`;
      pill.textContent = `${item.label}: ${val}`;
      els.sourceBadges.appendChild(pill);
    }
  }

  function renderKpiCards(report) {
    if (!els.kpiGrid) return;
    els.kpiGrid.innerHTML = "";
    const kws = report.keywords || [];
    const primaryVol = kws
      .filter((k) => k.is_primary && typeof k.naver_total_volume === "number")
      .reduce((acc, k) => acc + k.naver_total_volume, 0);
    const hasVol = kws.some((k) => typeof k.naver_total_volume === "number");
    const topKw = [...kws].sort((a, b) => (b.opportunity_score || 0) - (a.opportunity_score || 0))[0];
    const leadCount = kws.filter((k) => k.google_lead_signal).length;

    const cards = [
      {
        label: "핵심 키워드 월간 검색량",
        value: hasVol ? `${pure.formatVolume(primaryVol)}회` : "키 미설정",
        sub: hasVol ? "네이버 PC+모바일 합산" : "네이버 검색광고 키 연결 시 표시",
      },
      {
        label: "최고 기회 키워드",
        value: topKw ? `${topKw.keyword}` : "-",
        sub: topKw ? `기회 ${topKw.opportunity_score}점 · ${topKw.badge_label}` : "",
      },
      {
        label: "구글 선행 시그널",
        value: `${leadCount}건`,
        sub: leadCount > 0 ? "구글 선행 상승 감지됨" : "일반 동반 추이",
      },
      {
        label: "추천 콘텐츠 주제",
        value: `${(report.recommendations || []).length}개`,
        sub: "블로그 · 카드뉴스 · 스케줄러 연동",
      },
    ];

    for (const c of cards) {
      const box = document.createElement("div");
      box.className = "trend-kpi-card";
      const lbl = document.createElement("span");
      lbl.className = "trend-kpi-label";
      lbl.textContent = c.label;
      const val = document.createElement("strong");
      val.className = "trend-kpi-val";
      val.textContent = c.value;
      const sub = document.createElement("span");
      sub.className = "trend-kpi-sub";
      sub.textContent = c.sub;
      box.append(lbl, val, sub);
      els.kpiGrid.appendChild(box);
    }
  }

  function renderChart(report) {
    if (!els.chartBox || !els.chartLegend) return;
    els.chartBox.innerHTML = "";
    els.chartLegend.innerHTML = "";

    const model = pure.buildSvgChartModel(report.keywords || [], tState.chartMode, {
      hiddenKeywords: tState.hiddenChartKeywords,
    });

    // Legend pills per keyword
    const seenKw = new Set();
    for (const s of model.series) {
      if (seenKw.has(s.keyword)) continue;
      seenKw.add(s.keyword);
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `trend-legend-btn${s.hidden ? " is-muted" : ""}`;
      btn.onclick = () => {
        if (tState.hiddenChartKeywords.has(s.keyword)) {
          tState.hiddenChartKeywords.delete(s.keyword);
        } else {
          tState.hiddenChartKeywords.add(s.keyword);
        }
        renderChart(report);
      };
      const dot = document.createElement("span");
      dot.className = "trend-legend-dot";
      dot.style.background = s.color;
      const txt = document.createElement("span");
      txt.textContent = s.keyword;
      btn.append(dot, txt);
      els.chartLegend.appendChild(btn);
    }

    if (tState.chartMode === "overlay" && seenKw.size > 0) {
      const note = document.createElement("span");
      note.className = "hint";
      note.textContent = "실선: 네이버 · 점선: 구글";
      els.chartLegend.appendChild(note);
    }

    const activeSeries = model.series.filter((s) => !s.hidden && s.points.length > 0);
    if (model.dates.length === 0 || activeSeries.length === 0) {
      const empty = document.createElement("div");
      empty.className = "trend-chart-empty hint";
      empty.textContent =
        tState.chartMode === "naver"
          ? "표시할 네이버 데이터랩 시계열 데이터가 없습니다. (API 설정에서 NAVER API HUB 키와 '검색어 트렌드' API 등록 여부를 확인하세요)"
          : "표시할 검색 추이 시계열 데이터가 없습니다.";
      els.chartBox.appendChild(empty);
      return;
    }

    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("viewBox", `0 0 ${model.width} ${model.height}`);
    svg.setAttribute("class", "trend-svg");

    // Horizontal grid + Y labels
    for (const tick of model.yTicks) {
      const line = document.createElementNS(SVG_NS, "line");
      line.setAttribute("x1", String(model.pad.left));
      line.setAttribute("x2", String(model.width - model.pad.right));
      line.setAttribute("y1", String(tick.y));
      line.setAttribute("y2", String(tick.y));
      line.setAttribute("class", "trend-grid-line");
      svg.appendChild(line);

      const label = document.createElementNS(SVG_NS, "text");
      label.setAttribute("x", String(model.pad.left - 6));
      label.setAttribute("y", String(tick.y + 3));
      label.setAttribute("text-anchor", "end");
      label.setAttribute("class", "trend-axis-label");
      label.textContent = String(tick.value);
      svg.appendChild(label);
    }

    // X labels (first, middle, last)
    const xIdxs = Array.from(
      new Set([0, Math.floor((model.dates.length - 1) / 2), model.dates.length - 1])
    );
    for (const idx of xIdxs) {
      const xp = model.xPositions[idx];
      if (!xp) continue;
      const lbl = document.createElementNS(SVG_NS, "text");
      lbl.setAttribute("x", String(xp.x));
      lbl.setAttribute("y", String(model.height - 6));
      lbl.setAttribute("text-anchor", idx === 0 ? "start" : idx === model.dates.length - 1 ? "end" : "middle");
      lbl.setAttribute("class", "trend-axis-label");
      lbl.textContent = xp.date.slice(5);
      svg.appendChild(lbl);
    }

    // Lines
    for (const s of activeSeries) {
      const path = document.createElementNS(SVG_NS, "path");
      path.setAttribute("d", s.pathD);
      path.setAttribute("fill", "none");
      path.setAttribute("stroke", s.color);
      path.setAttribute("stroke-width", s.dashed ? "2" : "2.4");
      if (s.dashed) path.setAttribute("stroke-dasharray", "5 4");
      path.setAttribute("class", "trend-series-path");
      svg.appendChild(path);
    }

    // Hover cursor & tooltip
    const hoverLine = document.createElementNS(SVG_NS, "line");
    hoverLine.setAttribute("y1", String(model.pad.top));
    hoverLine.setAttribute("y2", String(model.pad.top + model.plotH));
    hoverLine.setAttribute("class", "trend-hover-line hidden");
    svg.appendChild(hoverLine);

    const hoverDots = document.createElementNS(SVG_NS, "g");
    hoverDots.setAttribute("class", "trend-hover-dots");
    svg.appendChild(hoverDots);

    const tooltip = document.createElement("div");
    tooltip.className = "trend-chart-tooltip hidden";

    const formatTooltipVal = (sample) => {
      const rounded = Math.round(sample.value * 10) / 10;
      return `${sample.interpolated ? "~" : ""}${rounded}`;
    };

    svg.addEventListener("pointermove", (e) => {
      const rect = svg.getBoundingClientRect();
      if (rect.width <= 0) return;
      const svgX = ((e.clientX - rect.left) / rect.width) * model.width;
      let nearest = model.xPositions[0];
      let bestDist = Infinity;
      for (const xp of model.xPositions) {
        const d = Math.abs(xp.x - svgX);
        if (d < bestDist) {
          bestDist = d;
          nearest = xp;
        }
      }
      if (!nearest) return;

      const sampled = [];
      for (const s of activeSeries) {
        const sample = pure.sampleSeriesAtX(s, nearest.x, nearest.date);
        if (sample) sampled.push({ series: s, sample });
      }
      if (sampled.length === 0) {
        hoverLine.classList.add("hidden");
        hoverDots.innerHTML = "";
        tooltip.classList.add("hidden");
        return;
      }

      hoverLine.setAttribute("x1", String(nearest.x));
      hoverLine.setAttribute("x2", String(nearest.x));
      hoverLine.classList.remove("hidden");

      hoverDots.innerHTML = "";
      for (const { series: s, sample } of sampled) {
        const dot = document.createElementNS(SVG_NS, "circle");
        dot.setAttribute("cx", String(nearest.x));
        dot.setAttribute("cy", String(sample.y));
        dot.setAttribute("r", s.dashed ? "3" : "3.5");
        dot.setAttribute("fill", s.color);
        dot.setAttribute("class", "trend-hover-dot");
        hoverDots.appendChild(dot);
      }

      tooltip.innerHTML = "";
      const head = document.createElement("div");
      head.className = "trend-tooltip-date";
      head.textContent = nearest.date;
      tooltip.appendChild(head);

      if (tState.chartMode === "overlay") {
        const byKw = new Map();
        for (const item of sampled) {
          const kw = item.series.keyword;
          let entry = byKw.get(kw);
          if (!entry) {
            entry = { keyword: kw, color: item.series.color, naver: null, google: null };
            byKw.set(kw, entry);
          }
          if (item.series.source === "naver") entry.naver = item.sample;
          else entry.google = item.sample;
        }
        for (const entry of byKw.values()) {
          const row = document.createElement("div");
          row.className = "trend-tooltip-row";
          const dot = document.createElement("span");
          dot.className = "trend-legend-dot";
          dot.style.background = entry.color;
          const lbl = document.createElement("span");
          lbl.textContent = entry.keyword;
          const vals = document.createElement("span");
          vals.className = "trend-tooltip-vals";
          const parts = [];
          if (entry.naver) parts.push(["네이버 ", formatTooltipVal(entry.naver)]);
          if (entry.google) parts.push(["구글 ", formatTooltipVal(entry.google)]);
          parts.forEach(([prefix, valText], idx) => {
            if (idx > 0) vals.appendChild(document.createTextNode(" · "));
            vals.appendChild(document.createTextNode(prefix));
            const strong = document.createElement("strong");
            strong.textContent = valText;
            vals.appendChild(strong);
          });
          row.append(dot, lbl, vals);
          tooltip.appendChild(row);
        }
      } else {
        for (const { series: s, sample } of sampled) {
          const row = document.createElement("div");
          row.className = "trend-tooltip-row";
          const dot = document.createElement("span");
          dot.className = "trend-legend-dot";
          dot.style.background = s.color;
          const lbl = document.createElement("span");
          lbl.textContent = s.label;
          const vals = document.createElement("span");
          vals.className = "trend-tooltip-vals";
          const vEl = document.createElement("strong");
          vEl.textContent = formatTooltipVal(sample);
          vals.appendChild(vEl);
          row.append(dot, lbl, vals);
          tooltip.appendChild(row);
        }
      }

      tooltip.classList.remove("hidden");
      const cursorPct = (nearest.x / model.width) * 100;
      if (nearest.x <= model.width * 0.55) {
        tooltip.style.left = `${Math.min(62, Math.max(2, cursorPct + 2))}%`;
        tooltip.style.right = "auto";
      } else {
        tooltip.style.left = "auto";
        tooltip.style.right = `${Math.min(62, Math.max(2, 100 - cursorPct + 2))}%`;
      }
    });

    svg.addEventListener("pointerleave", () => {
      hoverLine.classList.add("hidden");
      hoverDots.innerHTML = "";
      tooltip.classList.add("hidden");
    });

    els.chartBox.append(svg, tooltip);
  }

  function renderSideInsights(report) {
    if (els.demographicsBox) {
      els.demographicsBox.innerHTML = "";
      const demo = report.demographics || {};
      if (typeof demo.mobile_pct === "number" && typeof demo.pc_pct === "number") {
        const label = document.createElement("div");
        label.className = "trend-demo-label";
        label.textContent = `네이버 기기 비중 · 모바일 ${demo.mobile_pct}% / PC ${demo.pc_pct}%`;
        const bar = document.createElement("div");
        bar.className = "trend-demo-bar";
        const moFill = document.createElement("div");
        moFill.className = "trend-demo-mo";
        moFill.style.width = `${Math.min(100, Math.max(0, demo.mobile_pct))}%`;
        bar.appendChild(moFill);
        els.demographicsBox.append(label, bar);
      } else {
        const empty = document.createElement("div");
        empty.className = "hint";
        empty.textContent = "기기 비중은 네이버 검색광고 API 연결 시 표시됩니다.";
        els.demographicsBox.appendChild(empty);
      }
    }

    const renderQueryChips = (container, list, emptyText, limit) => {
      if (!container) return;
      container.innerHTML = "";
      if (!Array.isArray(list) || list.length === 0) {
        const empty = document.createElement("span");
        empty.className = "hint";
        empty.textContent = emptyText;
        container.appendChild(empty);
        return;
      }
      for (const q of list.slice(0, limit)) {
        const cleanKw = String(q).replace(/\s*\([^)]*\)\s*$/, "").trim();
        const chip = document.createElement("button");
        chip.type = "button";
        chip.className = "trend-chip-btn";
        chip.title = `'${cleanKw}' 키워드로 바로 재분석`;
        chip.textContent = q;
        chip.onclick = () => {
          if (els.manualKeywordsInput) els.manualKeywordsInput.value = cleanKw;
          if (els.promptInput) els.promptInput.value = `'${cleanKw}' 중심 검색 트렌드와 블로그 공략 주제 분석`;
          void runAnalyze();
        };
        container.appendChild(chip);
      }
    };

    renderQueryChips(els.risingChips, report.rising_queries, "수집된 급상승 관련 검색어 없음", 20);
    renderQueryChips(els.dailyChips, report.daily_hot_topics, "수집된 일간 인기 이슈 없음", 15);
  }

  function renderKeywordsTable(report) {
    if (!els.keywordsTbody) return;
    els.keywordsTbody.innerHTML = "";
    const sorted = pure.sortKeywordMetrics(report.keywords || [], tState.sortKey);

    if (sorted.length === 0) {
      const tr = document.createElement("tr");
      const td = document.createElement("td");
      td.colSpan = 7;
      td.className = "hint";
      td.textContent = "수집된 키워드 데이터가 없습니다.";
      tr.appendChild(td);
      els.keywordsTbody.appendChild(tr);
      return;
    }

    for (const kw of sorted) {
      const tr = document.createElement("tr");
      tr.className = `trend-kw-row${tState.expandedKeyword === kw.keyword ? " is-expanded" : ""}`;
      tr.onclick = () => {
        tState.expandedKeyword = tState.expandedKeyword === kw.keyword ? null : kw.keyword;
        renderKeywordsTable(report);
      };

      const tdName = document.createElement("td");
      const kwStrong = document.createElement("strong");
      kwStrong.textContent = kw.keyword;
      const badge = document.createElement("span");
      badge.className = `trend-badge trend-badge-${kw.badge || "steady"}`;
      badge.textContent = kw.badge_label || "📌 스테디";
      tdName.append(kwStrong, badge);

      const tdVol = document.createElement("td");
      if (typeof kw.naver_total_volume === "number") {
        const mainVol = document.createElement("strong");
        mainVol.textContent = `${pure.formatVolume(kw.naver_total_volume)}`;
        const subVol = document.createElement("div");
        subVol.className = "hint";
        subVol.textContent = `PC ${pure.formatVolume(kw.naver_pc_volume)} / MO ${pure.formatVolume(
          kw.naver_mobile_volume
        )}`;
        tdVol.append(mainVol, subVol);
      } else {
        tdVol.textContent = "-";
      }

      const makeMomTd = (val) => {
        const td = document.createElement("td");
        td.textContent = pure.formatMomentum(val);
        if (typeof val === "number") {
          td.className = val >= 15 ? "trend-pos" : val <= -15 ? "trend-neg" : "";
        }
        return td;
      };

      const tdDocs = document.createElement("td");
      tdDocs.textContent =
        typeof kw.naver_blog_docs === "number" ? `${pure.formatVolume(kw.naver_blog_docs)}건` : "-";

      const tdSat = document.createElement("td");
      tdSat.textContent = pure.formatSaturation(kw.saturation_ratio);
      if (typeof kw.saturation_ratio === "number" && kw.saturation_ratio <= 1.0) {
        tdSat.className = "trend-pos";
      }

      const tdScore = document.createElement("td");
      const scorePill = document.createElement("span");
      scorePill.className = `pill ${
        kw.opportunity_score >= 70
          ? "pill-ok"
          : kw.opportunity_score >= 45
            ? "pill-warn"
            : "pill-neutral"
      }`;
      scorePill.textContent = `${kw.opportunity_score}점`;
      tdScore.appendChild(scorePill);

      tr.append(
        tdName,
        tdVol,
        makeMomTd(kw.naver_momentum_pct),
        makeMomTd(kw.google_momentum_pct),
        tdDocs,
        tdSat,
        tdScore
      );
      els.keywordsTbody.appendChild(tr);

      if (tState.expandedKeyword === kw.keyword) {
        const detTr = document.createElement("tr");
        detTr.className = "trend-kw-detail-row";
        const detTd = document.createElement("td");
        detTd.colSpan = 7;

        const detWrap = document.createElement("div");
        detWrap.className = "trend-kw-detail";

        const relBox = document.createElement("div");
        const relHead = document.createElement("div");
        relHead.className = "trend-subhead";
        relHead.textContent = "연관 · 자동완성 키워드 (클릭 시 심화 분석)";
        const relWrap = document.createElement("div");
        relWrap.className = "trend-chips-wrap";
        if ((kw.related_keywords || []).length === 0) {
          const none = document.createElement("span");
          none.className = "hint";
          none.textContent = "수집된 연관 키워드가 없습니다.";
          relWrap.appendChild(none);
        } else {
          for (const rk of kw.related_keywords) {
            const c = document.createElement("button");
            c.type = "button";
            c.className = "trend-chip-btn";
            c.textContent = rk;
            c.onclick = (e) => {
              e.stopPropagation();
              if (els.manualKeywordsInput) els.manualKeywordsInput.value = rk;
              if (els.promptInput) els.promptInput.value = `'${rk}' 심화 트렌드 분석 및 콘텐츠 추천`;
              void runAnalyze();
            };
            relWrap.appendChild(c);
          }
        }
        relBox.append(relHead, relWrap);

        const blogBox = document.createElement("div");
        const blogHead = document.createElement("div");
        blogHead.className = "trend-subhead";
        blogHead.textContent = "현재 네이버 상위 블로그 글 참고";
        const blogList = document.createElement("div");
        blogList.className = "trend-top-blogs";
        if ((kw.top_blogs || []).length === 0) {
          const none = document.createElement("span");
          none.className = "hint";
          none.textContent = "NAVER API HUB 연결 시 상위 블로그 경쟁 글을 확인할 수 있습니다.";
          blogList.appendChild(none);
        } else {
          for (const b of kw.top_blogs) {
            const linkBtn = document.createElement("button");
            linkBtn.type = "button";
            linkBtn.className = "trend-blog-sample-btn";
            linkBtn.onclick = (e) => {
              e.stopPropagation();
              if (b.link) void bridge.openExternalSafe?.(b.link);
            };
            const t = document.createElement("span");
            t.textContent = b.title;
            const m = document.createElement("span");
            m.className = "hint";
            const rawDate = String(b.postdate || "").trim();
            const fmtDate = /^\d{8}$/.test(rawDate)
              ? `${rawDate.slice(0, 4)}.${rawDate.slice(4, 6)}.${rawDate.slice(6, 8)}`
              : rawDate;
            m.textContent = `${b.blogger || "블로그"}${fmtDate ? ` · ${fmtDate}` : ""}`;
            linkBtn.append(t, m);
            blogList.appendChild(linkBtn);
          }
        }
        blogBox.append(blogHead, blogList);

        detWrap.append(relBox, blogBox);
        detTd.appendChild(detWrap);
        detTr.appendChild(detTd);
        els.keywordsTbody.appendChild(detTr);
      }
    }
  }

  function renderRecommendations(report) {
    if (!els.recommendationsGrid) return;
    els.recommendationsGrid.innerHTML = "";
    const recs = (report.recommendations || []).filter((r) => {
      if (tState.recFilter === "blog") return r.format === "blog" || r.format === "both";
      if (tState.recFilter === "cardnews") return r.format === "cardnews" || r.format === "both";
      return true;
    });

    if (recs.length === 0) {
      const empty = document.createElement("div");
      empty.className = "hint";
      empty.textContent = "선택한 포맷 조건에 맞는 추천 주제가 없습니다.";
      els.recommendationsGrid.appendChild(empty);
      return;
    }

    for (const rec of recs) {
      const card = document.createElement("div");
      card.className = "trend-rec-card";

      const top = document.createElement("div");
      top.className = "trend-rec-top";
      const fmtPill = document.createElement("span");
      fmtPill.className = `pill ${
        rec.format === "blog"
          ? "pill-ok"
          : rec.format === "cardnews"
            ? "pill-warn"
            : "pill-neutral"
      }`;
      fmtPill.textContent =
        rec.format === "blog"
          ? "블로그 추천"
          : rec.format === "cardnews"
            ? "카드뉴스 추천"
            : "블로그 · 카드뉴스";

      const badgesRow = document.createElement("div");
      badgesRow.className = "trend-rec-badges";
      for (const b of rec.data_badges || []) {
        const sp = document.createElement("span");
        sp.className = "trend-data-badge";
        sp.textContent = b;
        badgesRow.appendChild(sp);
      }
      top.append(fmtPill, badgesRow);

      const title = document.createElement("h4");
      title.className = "trend-rec-title";
      title.textContent = rec.title;

      const kwRow = document.createElement("div");
      kwRow.className = "trend-chips-wrap";
      if (rec.main_keyword) {
        const mk = document.createElement("span");
        mk.className = "trend-kw-pill is-main";
        mk.textContent = `#${rec.main_keyword}`;
        kwRow.appendChild(mk);
      }
      for (const sk of rec.sub_keywords || []) {
        const sp = document.createElement("span");
        sp.className = "trend-kw-pill";
        sp.textContent = `#${sk}`;
        kwRow.appendChild(sp);
      }

      const angle = document.createElement("p");
      angle.className = "trend-rec-angle";
      angle.textContent = rec.angle || rec.reason || "";

      const outlineUl = document.createElement("ul");
      outlineUl.className = "trend-rec-outline";
      for (const item of rec.outline || []) {
        const li = document.createElement("li");
        li.textContent = item;
        outlineUl.appendChild(li);
      }

      const reason = document.createElement("div");
      reason.className = "hint";
      reason.textContent = rec.reason ? `근거: ${rec.reason}` : "";

      const actions = document.createElement("div");
      actions.className = "trend-rec-actions";

      const blogBtn = document.createElement("button");
      blogBtn.type = "button";
      blogBtn.className = "btn btn-primary btn-sm";
      blogBtn.textContent = "블로그 글 쓰기 →";
      blogBtn.onclick = () => {
        const parts = [rec.custom_prompt, rec.reason ? `선정 근거: ${rec.reason}` : ""]
          .filter(Boolean)
          .join("\n");
        const kwNote = [rec.main_keyword, ...(rec.sub_keywords || [])].filter(Boolean).join(", ");
        const instructions = [parts, kwNote ? `포함 키워드: ${kwNote}` : ""]
          .filter(Boolean)
          .join("\n");
        bridge.applyTrendToBlog?.({
          topic: rec.title,
          instructions,
          businessId: report.business_id || null,
        });
      };

      const cnBtn = document.createElement("button");
      cnBtn.type = "button";
      cnBtn.className = "btn btn-secondary btn-sm";
      cnBtn.textContent = "카드뉴스 만들기 →";
      cnBtn.onclick = () => {
        const fullTopic = [
          rec.title,
          rec.angle ? `공략 각도: ${rec.angle}` : "",
          (rec.outline || []).length > 0 ? `구성: ${rec.outline.join(" / ")}` : "",
        ]
          .filter(Boolean)
          .join("\n");
        bridge.applyTrendToCardNews?.({
          topic: fullTopic,
          modeId: rec.suggested_cardnews_mode || "info_card",
          businessId: report.business_id || null,
        });
      };

      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.className = "btn btn-ghost btn-sm";
      copyBtn.textContent = "프롬프트 복사";
      copyBtn.onclick = async () => {
        const txt = `${rec.title}\n${rec.custom_prompt || rec.angle || ""}`;
        try {
          await navigator.clipboard.writeText(txt);
          showToast("추천 주제와 지시사항을 복사했습니다.");
        } catch (_) {
          showToast("클립보드 복사에 실패했습니다.");
        }
      };

      actions.append(blogBtn, cnBtn, copyBtn);
      card.append(top, title, kwRow, angle, outlineUl, reason, actions);
      els.recommendationsGrid.appendChild(card);
    }
  }

  function renderActiveReport() {
    const report = getActiveReport();
    els.dashboard?.classList.toggle("hidden", !report);
    if (!report) return;

    if (els.reportTitleInput) els.reportTitleInput.value = report.title || "";
    if (els.reportMeta) {
      const rangeLabel = report.range === "1m" ? "1개월" : report.range === "1y" ? "1년" : "3개월";
      const bizPart = report.business_name ? ` · ${report.business_name}` : "";
      const timePart = formatShortTimestamp ? formatShortTimestamp(report.updated_at) : "";
      els.reportMeta.textContent = `${rangeLabel} · ${report.geo || "KR"}${bizPart} · ${timePart}`;
    }
    if (els.intentSummary) els.intentSummary.textContent = report.intent_summary || report.prompt || "";
    if (els.executiveSummary) els.executiveSummary.textContent = report.executive_summary || "";

    if (els.reportNaverAlert) {
      const st = report.source_status || {};
      const missingAd = !st.naver_searchad || st.naver_searchad === "미설정";
      const missingDl = !st.naver_datalab || st.naver_datalab === "미설정";
      els.reportNaverAlert.classList.toggle("hidden", !missingAd && !missingDl);
      if (els.reportNaverAlertText && (missingAd || missingDl)) {
        const missingParts = [];
        if (missingAd) missingParts.push("검색광고(월간 검색량)");
        if (missingDl) missingParts.push("NAVER API HUB(데이터랩 추이·블로그 문서수)");
        els.reportNaverAlertText.textContent = `⚠️ 이 리포트는 네이버 ${missingParts.join(" · ")} 키가 미연동된 상태로 분석되어 해당 지표가 비어 있습니다.`;
      }
    }

    renderSourceBadges(report);
    renderKpiCards(report);
    renderChart(report);
    renderSideInsights(report);
    renderKeywordsTable(report);
    renderRecommendations(report);
  }

  async function loadReports({ selectFirstIfNone = false } = {}) {
    try {
      const prevActive = tState.activeReportId;
      const list = await invoke("load_trend_reports");
      tState.reports = Array.isArray(list) ? list : [];
      if (selectFirstIfNone && !tState.activeReportId && tState.reports.length > 0) {
        tState.activeReportId = tState.reports[0].id;
      } else if (
        tState.activeReportId &&
        !tState.reports.some((r) => r.id === tState.activeReportId)
      ) {
        tState.activeReportId = tState.reports[0]?.id || null;
      }
      if (tState.activeReportId !== prevActive) {
        initDefaultHiddenChartKeywords(getActiveReport());
      }
      renderReportsSidebar();
      renderActiveReport();
    } catch (err) {
      appendLog(`트렌드 리포트 로드 실패: ${err}`);
    }
  }

  async function runAnalyze({ overridePrompt = null, overrideRange = null, overrideGeo = null, overrideBizId = null } = {}) {
    if (tState.busy) return;
    const prompt = String(overridePrompt ?? els.promptInput?.value ?? "").trim();
    const manualKeywords = pure.parseManualKeywords(els.manualKeywordsInput?.value || "");
    if (!prompt && manualKeywords.length === 0) {
      showAlert({
        level: "warn",
        title: "분석할 내용을 입력해 주세요",
        message: "프롬프트 입력창에 찾고 싶은 주제나 질문을 입력하거나, 비교 키워드를 직접 입력해 주세요.",
      });
      els.promptInput?.focus();
      return;
    }

    const bizId = (overrideBizId ?? els.businessSelect?.value ?? "").trim() || null;
    const biz = bizId ? (sharedState.businesses || []).find((b) => b.id === bizId) : null;
    const businessContext = biz
      ? {
          name: biz.name,
          category: biz.category || "",
          description: biz.description || "",
          ref_images: [],
          image_ref_mode: "auto",
        }
      : null;

    const rangeVal = overrideRange || els.rangeSelect?.value || "3m";
    const geoVal = overrideGeo || els.geoSelect?.value || "KR";
    const displayPrompt = prompt || manualKeywords.join(", ");
    tState.pendingAnalysis = {
      id: `pending_trend_${Date.now()}`,
      title: displayPrompt || "새 트렌드 분석",
      prompt: displayPrompt,
      range: rangeVal,
      geo: geoVal,
      businessName: biz?.name || "",
      pct: 8,
      shortText: "트렌드 분석 준비 중...",
    };
    renderReportsSidebar();

    setBusy(true, "트렌드 분석을 시작하는 중...");
    setProgress(8, "트렌드 분석 준비 중...");

    try {
      const report = await invoke("analyze_trend", {
        req: {
          prompt: prompt || `${manualKeywords.join(", ")} 트렌드 분석`,
          manual_keywords: manualKeywords,
          range: rangeVal,
          geo: geoVal,
          business_id: bizId,
          business_context: businessContext,
          model: bridge.getTextModel?.() || null,
        },
      });
      tState.activeReportId = report.id;
      tState.pendingAnalysis = null;
      await loadReports();
      setProgress(100, "트렌드 분석 완료 · 자동 저장됨");
      showToast(`'${report.title}' 트렌드 분석이 저장되었습니다.`);
      notifyCompletionIfUnfocused?.(
        "BlogPoster — 트렌드 분석 완료",
        `'${report.title}' 분석 및 ${report.recommendations?.length || 0}개 주제 추천 완료`
      );
    } catch (err) {
      const parsed = presentParsedError(err, "트렌드 분석 실패");
      if (els.statusText) {
        els.statusText.textContent = parsed?.friendly || "분석 실패";
        els.statusText.classList.add("is-err");
      }
    } finally {
      if (tState.pendingAnalysis) {
        tState.pendingAnalysis = null;
        renderReportsSidebar();
      }
      setBusy(false);
    }
  }

  // Event bindings
  els.newAnalysisBtn?.addEventListener("click", () => {
    if (els.promptInput) els.promptInput.value = "";
    if (els.manualKeywordsInput) els.manualKeywordsInput.value = "";
    els.promptInput?.focus();
  });

  els.reportSearch?.addEventListener("input", () => {
    tState.searchQuery = els.reportSearch.value || "";
    renderReportsSidebar();
  });

  els.openSettingsBtn?.addEventListener("click", () =>
    bridge.openSettingsModal?.({ focusNaverTrend: true })
  );
  els.bannerSetupBtn?.addEventListener("click", () =>
    bridge.openSettingsModal?.({ focusNaverTrend: true })
  );
  els.reportSetupBtn?.addEventListener("click", () =>
    bridge.openSettingsModal?.({ focusNaverTrend: true })
  );

  for (const chip of els.presetChips) {
    chip.addEventListener("click", () => {
      if (els.promptInput) {
        els.promptInput.value = chip.dataset.trendPreset || "";
        els.promptInput.focus();
      }
    });
  }

  els.promptInput?.addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key === "Enter") {
      e.preventDefault();
      void runAnalyze();
    }
  });

  els.analyzeBtn?.addEventListener("click", () => void runAnalyze());
  els.cancelBtn?.addEventListener("click", () => {
    void invoke("cancel_active_task");
    showToast("트렌드 분석 중단을 요청했습니다.");
  });

  els.saveTitleBtn?.addEventListener("click", async () => {
    const report = getActiveReport();
    if (!report) return;
    const nextTitle = els.reportTitleInput?.value.trim() || "";
    if (!nextTitle) {
      showToast("리포트 제목을 입력해 주세요.");
      return;
    }
    try {
      const saved = await invoke("upsert_trend_report", {
        report: { ...report, title: nextTitle, updated_at: Date.now() },
      });
      tState.activeReportId = saved.id;
      await loadReports();
      showToast("리포트 제목을 저장했습니다.");
    } catch (err) {
      presentParsedError(err, "리포트 제목 저장 실패");
    }
  });

  els.reanalyzeBtn?.addEventListener("click", () => {
    const report = getActiveReport();
    if (!report) return;
    if (els.promptInput && report.prompt) els.promptInput.value = report.prompt;
    if (els.manualKeywordsInput) {
      els.manualKeywordsInput.value = (report.primary_keywords || []).join(", ");
    }
    if (els.rangeSelect && report.range) els.rangeSelect.value = report.range;
    if (els.geoSelect && report.geo) els.geoSelect.value = report.geo;
    if (els.businessSelect) els.businessSelect.value = report.business_id || "";
    void runAnalyze({
      overridePrompt: report.prompt,
      overrideRange: report.range,
      overrideGeo: report.geo,
      overrideBizId: report.business_id || "",
    });
  });

  els.toSchedulerBtn?.addEventListener("click", () => {
    const report = getActiveReport();
    if (!report) return;
    bridge.openSchedulerWithTrendReport?.(report.id, "blog_auto");
  });

  for (const tab of els.chartModeTabs) {
    tab.addEventListener("click", () => {
      tState.chartMode = tab.dataset.trendChartMode || "overlay";
      for (const b of els.chartModeTabs) {
        b.classList.toggle("active", b === tab);
      }
      const report = getActiveReport();
      if (report) renderChart(report);
    });
  }

  els.tableSort?.addEventListener("change", () => {
    tState.sortKey = els.tableSort.value || "score";
    const report = getActiveReport();
    if (report) renderKeywordsTable(report);
  });

  for (const tab of els.recFilterTabs) {
    tab.addEventListener("click", () => {
      tState.recFilter = tab.dataset.trendRecFilter || "all";
      for (const b of els.recFilterTabs) {
        b.classList.toggle("active", b === tab);
      }
      const report = getActiveReport();
      if (report) renderRecommendations(report);
    });
  }

  listen("trend-progress", (event) => {
    if (!tState.busy) return;
    const p = event.payload || {};
    setProgress(p.pct ?? 20, p.stage || "분석 중...");
  });

  listen("trend-reports-updated", () => {
    if (tState.initialized) void loadReports();
  });

  window.TrendStudio = {
    async onActivate() {
      tState.initialized = true;
      syncNaverStatusChip();
      syncBusinessSelect();
      await loadReports({ selectFirstIfNone: true });
    },
    onSharedStateChanged() {
      syncNaverStatusChip();
      syncBusinessSelect();
    },
    async openReport(reportId) {
      tState.initialized = true;
      await loadReports();
      if (reportId) selectReport(reportId);
    },
  };
})();
