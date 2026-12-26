(function (root, factory) {
  const pure = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = pure;
  }
  if (root) {
    root.MotionStudioPure = pure;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const KIE_USD_PER_CREDIT = 0.005;

  const REASONING_EFFORT_OPTIONS = {
    auto: "추론: 기본",
    low: "추론: 낮음",
    medium: "추론: 보통",
    high: "추론: 높음",
    xhigh: "추론: 매우 높음",
    max: "추론: 최대",
  };

  const REASONING_COST_MULTIPLIER = {
    auto: 1.0,
    low: 0.75,
    medium: 1.0,
    high: 1.35,
    xhigh: 1.75,
    max: 2.2,
  };

  const E5 = ["low", "medium", "high", "xhigh", "max"];
  const E4 = ["low", "medium", "high", "xhigh"];
  const E3 = ["low", "medium", "high"];
  const E2 = ["low", "high"];

  const DEFAULT_KIE_CHAT_MODELS = [
    { id: "claude-opus-5-6", company_id: "anthropic", company_name: "Anthropic", name: "Claude Opus 5.6", badge: "추천 · 최상위", input_credits_per_1m: 320, output_credits_per_1m: 1600, reasoning_efforts: E5 },
    { id: "claude-sonnet-5-6", company_id: "anthropic", company_name: "Anthropic", name: "Claude Sonnet 5.6", badge: "균형 · 추천", input_credits_per_1m: 160, output_credits_per_1m: 800, reasoning_efforts: E5 },
    { id: "claude-fable-5-2", company_id: "anthropic", company_name: "Anthropic", name: "Claude Fable 5.2", badge: "최고 추론", input_credits_per_1m: 640, output_credits_per_1m: 3200, reasoning_efforts: E5 },
    { id: "claude-opus-5-5", company_id: "anthropic", company_name: "Anthropic", name: "Claude Opus 5.5", badge: "고품질", input_credits_per_1m: 320, output_credits_per_1m: 1600, reasoning_efforts: E2 },
    { id: "claude-sonnet-5-5", company_id: "anthropic", company_name: "Anthropic", name: "Claude Sonnet 5.5", badge: "균형", input_credits_per_1m: 160, output_credits_per_1m: 800, reasoning_efforts: E2 },
    { id: "claude-haiku-5-5", company_id: "anthropic", company_name: "Anthropic", name: "Claude Haiku 5.5", badge: "초저가·빠름", input_credits_per_1m: 12, output_credits_per_1m: 60, reasoning_efforts: E2 },
    { id: "gpt-6-3-astra", company_id: "openai", company_name: "OpenAI", name: "GPT 6.3 Astra", badge: "프론티어", input_credits_per_1m: 480, output_credits_per_1m: 2400, reasoning_efforts: E5 },
    { id: "gpt-6-2-sol", company_id: "openai", company_name: "OpenAI", name: "GPT 6.2 Sol", badge: "균형", input_credits_per_1m: 120, output_credits_per_1m: 600, reasoning_efforts: E5 },
    { id: "gpt-6-1-terra", company_id: "openai", company_name: "OpenAI", name: "GPT 6.1 Terra", badge: "가성비", input_credits_per_1m: 60, output_credits_per_1m: 300, reasoning_efforts: E5 },
    { id: "gpt-5-6-luna", company_id: "openai", company_name: "OpenAI", name: "GPT 5.6 Luna", badge: "초저가", input_credits_per_1m: 20, output_credits_per_1m: 120, reasoning_efforts: E5 },
    { id: "gemini-4-neon", company_id: "google", company_name: "Google", name: "Gemini 4 Neon", badge: "프론티어", input_credits_per_1m: 240, output_credits_per_1m: 1200, reasoning_efforts: E2 },
    { id: "gemini-4-carbon", company_id: "google", company_name: "Google", name: "Gemini 4 Carbon", badge: "고품질", input_credits_per_1m: 160, output_credits_per_1m: 800, reasoning_efforts: E2 },
    { id: "gemini-4-hydrogen", company_id: "google", company_name: "Google", name: "Gemini 4 Hydrogen", badge: "균형", input_credits_per_1m: 120, output_credits_per_1m: 600, reasoning_efforts: E2 },
    { id: "gemini-3-8-flash", company_id: "google", company_name: "Google", name: "Gemini 3.8 Flash", badge: "빠름", input_credits_per_1m: 45, output_credits_per_1m: 225, reasoning_efforts: E2 },
    { id: "grok-4-7", company_id: "xai", company_name: "xAI", name: "Grok 4.7", badge: "최신", input_credits_per_1m: 160, output_credits_per_1m: 480, reasoning_efforts: E4 },
    { id: "grok-4-6", company_id: "xai", company_name: "xAI", name: "Grok 4.6", badge: "균형", input_credits_per_1m: 160, output_credits_per_1m: 480, reasoning_efforts: E4 },
    { id: "deepseek-v4-1-flash", company_id: "deepseek", company_name: "DeepSeek", name: "DeepSeek V4.1 Flash", badge: "초저가", input_credits_per_1m: 24, output_credits_per_1m: 95, reasoning_efforts: E3 },
    { id: "kimi-k3-1-pro", company_id: "moonshot", company_name: "Moonshot AI", name: "Kimi K3.1 Pro", badge: "고품질", input_credits_per_1m: 320, output_credits_per_1m: 1600, reasoning_efforts: E3 },
    { id: "kimi-k3", company_id: "moonshot", company_name: "Moonshot AI", name: "Kimi K3", badge: "프론티어", input_credits_per_1m: 480, output_credits_per_1m: 2400, reasoning_efforts: E3 },
  ];

  function groupKieChatCompanies(models) {
    const arr = Array.isArray(models) && models.length ? models : DEFAULT_KIE_CHAT_MODELS;
    const map = new Map();
    for (const m of arr) {
      if (!m?.company_id) continue;
      if (!map.has(m.company_id)) {
        map.set(m.company_id, { id: m.company_id, name: m.company_name || m.company_id, models: [] });
      }
      map.get(m.company_id).models.push(m);
    }
    return Array.from(map.values());
  }

  function pickRecommendedCliMotionModel(cliId, presets = []) {
    const list = Array.isArray(presets) ? presets : [];
    const values = list.map((p) => String(p?.value || "").trim()).filter(Boolean);
    const prefs = {
      antigravity: ["gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-low", "gemini-4-carbon-high", "claude-sonnet-5-5-medium", "claude-sonnet-5-5-low"],
      claude: ["opus", "sonnet"],
      gemini: ["gemini-2.5-pro", "gemini-2.5-flash"],
      gpt: ["gpt-5.4", "gpt-5.3-codex"],
    }[cliId] || [];
    for (const p of prefs) {
      if (values.includes(p)) return p;
    }
    return values.find((v) => !v.includes("helium-low")) || values[0] || "";
  }

  function estimateMotionLlmCost({
    provider = "cli",
    modelObj = null,
    mode = "generate",
    topic = "",
    durationSec = 10,
    styleArchetype = "auto",
    htmlLength = 0,
    feedback = "",
    reasoningEffort = "auto",
  } = {}) {
    if (provider !== "kie") {
      return { credits: 0, usd: 0, estIn: 0, estOut: 0, display: "AI CLI · 무료 (로컬)" };
    }
    if (!modelObj) {
      return { credits: 0, usd: 0, estIn: 0, estOut: 0, display: "Kie.ai 모델 선택" };
    }
    const effKey = String(reasoningEffort || "auto").toLowerCase();
    const mult = REASONING_COST_MULTIPLIER[effKey] ?? 1.0;
    let estIn = 0;
    let estOut = 0;
    if (mode === "refine") {
      const hLen = Math.max(2000, Number(htmlLength) || 0);
      estIn = 900 + Math.round(hLen * 0.32 + String(feedback || "").length * 0.7);
      estOut = Math.round((600 + hLen * 0.32) * mult);
    } else {
      const dur = Math.max(4, Math.min(30, Number(durationSec) || 10));
      estIn = 1700 + Math.round(String(topic || "").length * 0.7);
      const baseOut = dur >= 15 ? 6500 : dur >= 12 ? 5600 : 4800;
      const bonus = styleArchetype === "single_take_morph" || styleArchetype === "realtime_3d" || styleArchetype === "brand_showreel" ? 1400 : 500;
      estOut = Math.round((baseOut + bonus) * mult);
    }
    const inRate = Number(modelObj.input_credits_per_1m) || 0;
    const outRate = Number(modelObj.output_credits_per_1m) || 0;
    const credits = (estIn / 1_000_000) * inRate + (estOut / 1_000_000) * outRate;
    const usd = credits * KIE_USD_PER_CREDIT;
    const crTxt = credits >= 10 ? credits.toFixed(1) : credits.toFixed(2);
    const usdTxt = usd > 0 && usd < 0.01 ? `$${usd.toFixed(4)}` : `$${usd.toFixed(3)}`;
    const prefix = mode === "refine" ? "수정 예상" : "생성 예상";
    return {
      credits,
      usd,
      estIn,
      estOut,
      display: `${prefix} 약 ${crTxt} cr (~${usdTxt})`,
    };
  }

  const DEFAULT_MOTION_ARCHETYPES = [
    {
      id: "auto",
      name: "AI 자동 선택",
      badge: "추천",
      recommended_aspect: "9:16",
      default_duration: 10,
      default_bpm: 120,
      description: "주제와 소재를 분석해 Prompt Motion 8대 아키타입 중 가장 완성도 높은 연출을 자동 선택합니다.",
    },
    {
      id: "single_take_morph",
      name: "싱글테이크 UI 모핑",
      badge: "원테이크",
      recommended_aspect: "1:1",
      default_duration: 10,
      default_bpm: 120,
      description: "하나의 도형이 버튼→로더→플레이어→슬라이더→토글→차트로 컷 없이 매끄럽게 변형됩니다.",
    },
    {
      id: "keynote_product",
      name: "키노트 제품 런칭",
      badge: "브랜드·신제품",
      recommended_aspect: "9:16",
      default_duration: 12,
      default_bpm: 124,
      description: "마스크 리빌, 아이리스·플러드 전환, 커서 클릭, 로그 스케일 줌으로 키노트급 런칭 필름을 제작합니다.",
    },
    {
      id: "kinetic_poster",
      name: "키네틱 스트리트 포스터",
      badge: "타이포",
      recommended_aspect: "9:16",
      default_duration: 10,
      default_bpm: 120,
      description: "엄격한 3~4색, 3종 서체 계층, 1/16박 스태거와 글자 마스크 와이프로 강렬한 메시지를 꽂습니다.",
    },
    {
      id: "editorial_explainer",
      name: "에디토리얼 설명 영상",
      badge: "스토리·설명",
      recommended_aspect: "16:9",
      default_duration: 15,
      default_bpm: 100,
      description: "문제→해결→3단계 작동→근거→엔딩 구조로 깔끔한 SVG 도식과 여백 있는 타이포 설명을 만듭니다.",
    },
    {
      id: "glass_showcase",
      name: "리퀴드 글래스 쇼케이스",
      badge: "감성·사진",
      recommended_aspect: "9:16",
      default_duration: 12,
      default_bpm: 120,
      description: "실제 사진 위 프로스트 글래스 UI와 림 라이트, 사진 색상 오라 워시로 세련된 쇼케이스를 만듭니다.",
    },
    {
      id: "realtime_3d",
      name: "시네마틱 3D 씬",
      badge: "3D·공간",
      recommended_aspect: "16:9",
      default_duration: 12,
      default_bpm: 100,
      description: "원근 카메라 달리·크레인 무빙과 부드러운 그림자·깊이감으로 입체적인 공간 연출을 구현합니다.",
    },
    {
      id: "brand_showreel",
      name: "브랜드 쇼릴",
      badge: "하이라이트",
      recommended_aspect: "16:9",
      default_duration: 15,
      default_bpm: 120,
      description: "매 비트마다 타이포→도형→UI→데이터→엔드타이틀이 끊김 없이 변형되고 첫·끝 프레임이 루프됩니다.",
    },
    {
      id: "social_promo",
      name: "소셜 프로모션·특가",
      badge: "릴스·쇼츠",
      recommended_aspect: "9:16",
      default_duration: 10,
      default_bpm: 128,
      description: "모바일 9:16 가독성과 강한 숫자/가격 대비, 비트 싱크 리듬으로 시선을 멈추는 홍보 영상입니다.",
    },
  ];

  function aspectToNativeSize(aspect) {
    if (aspect === "16:9") return { width: 1920, height: 1080 };
    if (aspect === "1:1") return { width: 1080, height: 1080 };
    return { width: 1080, height: 1920 };
  }

  function makeNeutralSvgDataUri(label = "IMAGE") {
    const safe = String(label || "IMAGE").replace(/[<>&"]/g, "");
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="960" viewBox="0 0 960 960"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1e293b"/><stop offset="100%" stop-color="#0f172a"/></linearGradient></defs><rect width="960" height="960" fill="url(#g)"/><rect x="64" y="64" width="832" height="832" rx="40" fill="none" stroke="#ffffff" stroke-opacity="0.14" stroke-width="2"/><text x="480" y="490" text-anchor="middle" fill="#ffffff" fill-opacity="0.45" font-family="sans-serif" font-size="36" font-weight="700" letter-spacing="4">${safe}</text></svg>`;
    return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  }

  function injectHtmlAssets(html, assetsMap = {}) {
    return String(html || "").replace(/\{\{\s*(IMG_\d+)\s*\}\}/g, (_m, slot) => {
      const val = assetsMap && assetsMap[slot];
      return val || makeNeutralSvgDataUri(slot);
    });
  }

  function parseBeatStartSec(timeRange) {
    const m = String(timeRange || "").match(/(\d+(?:\.\d+)?)/);
    return m ? Math.max(0, Number(m[1]) || 0) : 0;
  }

  function buildStarterMotionHtml({
    title = "PROMPT MOTION",
    headline = "한 줄로 시작하는 모션",
    subheadline = "컷 없이 변형되는 결정론적 그래픽",
    brandName = "MY BRAND",
    aspectRatio = "9:16",
    durationSec = 10,
    bpm = 120,
    accentColor = "#FF5A1F",
  } = {}) {
    const { width, height } = aspectToNativeSize(aspectRatio);
    const dur = Math.max(4, Math.min(30, Number(durationSec) || 10));
    const safeBpm = Math.max(60, Math.min(180, Number(bpm) || 120));
    const esc = (s) =>
      String(s || "")
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;");
    const cfg = JSON.stringify({
      width,
      height,
      duration: dur,
      bpm: safeBpm,
      accent: accentColor || "#FF5A1F",
      title: String(title || ""),
      headline: String(headline || "한 줄로 시작하는 모션"),
      subheadline: String(subheadline || "컷 없이 변형되는 결정론적 그래픽"),
      brand: String(brandName || "MY BRAND"),
    });
    return `<!DOCTYPE html>
<html lang="ko">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=${width}, height=${height}" />
<title>${esc(title)}</title>
<style>
  @import url('https://cdn.jsdelivr.net/npm/pretendard@1.3.9/dist/web/variable/woff2/PretendardVariable.css');
  * { box-sizing: border-box; margin: 0; padding: 0; }
  html, body {
    width: ${width}px; height: ${height}px; overflow: hidden;
    background: #F5F5F2; color: #0E0E10;
    font-family: "Pretendard Variable", "Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", sans-serif;
  }
  .stage { position: relative; width: ${width}px; height: ${height}px; overflow: hidden; background: #F5F5F2; }
  .flood { position: absolute; left: 50%; top: 50%; width: 200px; height: 200px; border-radius: 50%; background: #0E0E10; transform: translate(-50%, -50%) scale(0); }
  .dot { position: absolute; left: 50%; top: 50%; width: 44px; height: 44px; border-radius: 999px; background: var(--accent); transform: translate(-50%, -50%); }
  .morph { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); background: #FFFFFF; border: 2px solid rgba(14,14,16,0.1); box-shadow: 0 28px 80px rgba(14,14,16,0.14); overflow: hidden; display: flex; align-items: center; justify-content: center; }
  .mask-wrap { position: relative; overflow: hidden; }
  .headline { font-size: ${aspectRatio === "16:9" ? 96 : 84}px; font-weight: 800; letter-spacing: -0.04em; line-height: 1.08; word-break: keep-all; text-align: center; }
  .sub { font-size: ${aspectRatio === "16:9" ? 34 : 36}px; font-weight: 500; color: rgba(14,14,16,0.62); letter-spacing: -0.02em; word-break: keep-all; text-align: center; }
  .hero-img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .brand-lock { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 28px; color: #F5F5F2; padding: 0 8%; }
  .brand-mark { width: 92px; height: 92px; border-radius: 28px; background: var(--accent); display: flex; align-items: center; justify-content: center; font-size: 40px; font-weight: 900; color: #0E0E10; }
  .brand-word { font-size: ${aspectRatio === "16:9" ? 92 : 76}px; font-weight: 800; letter-spacing: -0.04em; }
  .brand-sub { font-size: 32px; color: rgba(245,245,242,0.72); font-weight: 500; }
  .opening { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 24px; padding: 0 8%; }
  .kicker { font-size: 26px; font-weight: 700; letter-spacing: 0.14em; text-transform: uppercase; color: var(--accent); }
  .bar-track { width: 64%; height: 8px; border-radius: 99px; background: rgba(14,14,16,0.1); overflow: hidden; }
  .bar-fill { height: 100%; width: 0%; background: var(--accent); border-radius: 99px; }
</style>
</head>
<body>
<div class="stage" id="stage">
  <div class="opening" id="opening">
    <div class="mask-wrap"><div class="kicker" id="kicker">${esc(brandName)}</div></div>
    <div class="mask-wrap"><div class="headline" id="headline">${esc(headline)}</div></div>
    <div class="mask-wrap"><div class="sub" id="sub">${esc(subheadline)}</div></div>
    <div class="bar-track" id="barTrack"><div class="bar-fill" id="barFill"></div></div>
  </div>
  <div class="morph" id="morph"><img class="hero-img" id="heroImg" src="{{IMG_1}}" alt="" /></div>
  <div class="flood" id="flood"></div>
  <div class="dot" id="dot"></div>
  <div class="brand-lock" id="brandLock">
    <div class="brand-mark" id="brandMark">${esc((brandName || "M").slice(0, 1).toUpperCase())}</div>
    <div class="mask-wrap"><div class="brand-word" id="brandWord">${esc(brandName)}</div></div>
    <div class="mask-wrap"><div class="brand-sub" id="brandSub">${esc(headline)}</div></div>
  </div>
</div>
<script>
const CFG = ${cfg};
document.documentElement.style.setProperty("--accent", CFG.accent);
const clamp01 = (v) => Math.max(0, Math.min(1, v));
const lerp = (a, b, t) => a + (b - a) * t;
const easeOutExpo = (t) => (t >= 1 ? 1 : 1 - Math.pow(2, -10 * t));
const easeInOutCubic = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
function spring(dt, k = 260, c = 26) {
  if (dt <= 0) return 0;
  const w0 = Math.sqrt(k), z = c / (2 * Math.sqrt(k));
  if (z < 1) {
    const wd = w0 * Math.sqrt(1 - z * z);
    return 1 - Math.exp(-z * w0 * dt) * (Math.cos(wd * dt) + (z * w0 / wd) * Math.sin(wd * dt));
  }
  return 1 - Math.exp(-w0 * dt) * (1 + w0 * dt);
}
const els = {
  opening: document.getElementById("opening"),
  kicker: document.getElementById("kicker"),
  headline: document.getElementById("headline"),
  sub: document.getElementById("sub"),
  barTrack: document.getElementById("barTrack"),
  barFill: document.getElementById("barFill"),
  morph: document.getElementById("morph"),
  heroImg: document.getElementById("heroImg"),
  flood: document.getElementById("flood"),
  dot: document.getElementById("dot"),
  brandLock: document.getElementById("brandLock"),
  brandMark: document.getElementById("brandMark"),
  brandWord: document.getElementById("brandWord"),
  brandSub: document.getElementById("brandSub"),
};

window.seek = function(rawT) {
  const D = CFG.duration;
  const t = Math.max(0, Math.min(D, Number(rawT) || 0));
  const p1 = D * 0.30; // opening -> morph
  const p2 = D * 0.68; // morph -> dark flood

  // Beat 1: Masked headline entrance
  const kIn = spring(t - 0.06, 260, 26);
  const hIn = spring(t - 0.16, 240, 25);
  const sIn = spring(t - 0.28, 220, 24);
  const openOut = easeInOutCubic(clamp01((t - (p1 - 0.35)) / 0.35));
  els.kicker.style.transform = \`translateY(\${(1 - kIn) * 110}%)\`;
  els.headline.style.transform = \`translateY(\${(1 - hIn) * 115}%)\`;
  els.sub.style.transform = \`translateY(\${(1 - sIn) * 115}%)\`;
  els.barFill.style.width = \`\${clamp01(t / p1) * 100}%\`;
  els.opening.style.opacity = String(1 - openOut);
  els.opening.style.transform = \`scale(\${1 - openOut * 0.06})\`;

  // Beat 2: Pill morphs into showcase card
  const mEnter = spring(t - p1, 220, 24);
  const mExit = easeInOutCubic(clamp01((t - (p2 - 0.35)) / 0.4));
  const targetW = CFG.width > CFG.height ? 1120 : 880;
  const targetH = CFG.width > CFG.height ? 720 : 1080;
  const mw = lerp(180, targetW, mEnter);
  const mh = lerp(64, targetH, mEnter);
  const mr = lerp(999, 44, clamp01(mEnter));
  els.morph.style.opacity = String(t < p1 - 0.05 ? 0 : (1 - mExit));
  els.morph.style.width = \`\${Math.max(0, mw)}px\`;
  els.morph.style.height = \`\${Math.max(0, mh)}px\`;
  els.morph.style.borderRadius = \`\${Math.max(0, mr)}px\`;
  const imgZoom = Math.exp(lerp(Math.log(1.0), Math.log(1.07), clamp01((t - p1) / Math.max(0.5, p2 - p1))));
  els.heroImg.style.transform = \`scale(\${imgZoom.toFixed(4)})\`;

  // Shared orange accent dot linking scenes
  const dotY = t < p1
    ? lerp(CFG.height * 0.34, 0, easeInOutCubic(clamp01((t - (p1 - 0.4)) / 0.4)))
    : t < p2
      ? lerp(0, -CFG.height * 0.36, easeInOutCubic(clamp01((t - p1) / 0.55)))
      : lerp(-CFG.height * 0.36, 0, easeInOutCubic(clamp01((t - p2) / 0.45)));
  const dotScale = t < p2 ? 1 : lerp(1, 0, easeOutExpo(clamp01((t - (p2 + 0.15)) / 0.25)));
  els.dot.style.transform = \`translate(-50%, calc(-50% + \${dotY.toFixed(1)}px)) scale(\${dotScale.toFixed(3)})\`;

  // Beat 3: Overscaled dark flood -> brand lockup
  const floodP = easeInOutCubic(clamp01((t - p2) / 0.42));
  const diag = Math.hypot(CFG.width, CFG.height) * 1.15;
  els.flood.style.transform = \`translate(-50%, -50%) scale(\${((diag / 200) * floodP).toFixed(3)})\`;

  const bIn = spring(t - (p2 + 0.26), 240, 26);
  const wIn = spring(t - (p2 + 0.38), 220, 25);
  const bsIn = spring(t - (p2 + 0.50), 210, 24);
  els.brandLock.style.opacity = String(t < p2 + 0.18 ? 0 : 1);
  els.brandMark.style.transform = \`scale(\${bIn.toFixed(3)})\`;
  els.brandWord.style.transform = \`translateY(\${(1 - wIn) * 110}%)\`;
  els.brandSub.style.transform = \`translateY(\${(1 - bsIn) * 110}%)\`;
};

window.renderAudioWav = async function(durationSec) {
  const sr = 44100;
  const dur = Math.max(1, Number(durationSec) || CFG.duration);
  const ctx = new OfflineAudioContext(1, Math.floor(sr * dur), sr);
  const beat = 60 / CFG.bpm;
  for (let t = 0; t < dur - 0.1; t += beat) {
    const osc = ctx.createOscillator();
    const g = ctx.createGain();
    osc.type = "sine";
    osc.frequency.setValueAtTime(125, t);
    osc.frequency.exponentialRampToValueAtTime(42, t + 0.14);
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(0.28, t + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.22);
    osc.connect(g); g.connect(ctx.destination);
    osc.start(t); osc.stop(t + 0.24);
  }
  const buf = await ctx.startRendering();
  const data = buf.getChannelData(0);
  const ab = new ArrayBuffer(44 + data.length * 2);
  const v = new DataView(ab);
  const ws = (o, s) => { for (let i = 0; i < s.length; i++) v.setUint8(o + i, s.charCodeAt(i)); };
  ws(0, "RIFF"); v.setUint32(4, 36 + data.length * 2, true); ws(8, "WAVE");
  ws(12, "fmt "); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true);
  v.setUint32(24, sr, true); v.setUint32(28, sr * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true);
  ws(36, "data"); v.setUint32(40, data.length * 2, true);
  for (let i = 0; i < data.length; i++) {
    const s = Math.max(-1, Math.min(1, data[i]));
    v.setInt16(44 + i * 2, s < 0 ? s * 0x8000 : s * 0x7FFF, true);
  }
  const bytes = new Uint8Array(ab);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return "data:audio/wav;base64," + btoa(bin);
};

window.seek(0);
</script>
</body>
</html>`;
  }

  const DEFAULT_MOTION_TEMPLATES = [
    {
      id: "hero_reveal",
      name: "히어로 등장",
      ref_code: "#51",
      badge: "제품·브랜드",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "회전 빛줄기·반짝이·사선 광택 스위프와 함께 대표 이미지와 헤드라인을 강렬하게 등장시킵니다.",
    },
    {
      id: "shorts_beat",
      name: "비트 쇼츠 광고",
      ref_code: "#54",
      badge: "120BPM",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "30fps 기준 15프레임(120BPM) 박자 단어 슬램 전환 후 바운스 낙하로 시선을 잡습니다.",
    },
    {
      id: "feature_callout",
      name: "특징 콜아웃",
      ref_code: "#53",
      badge: "설명·스펙",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "사진 위 3개 포인트에서 SVG 꺾은선 콜아웃과 펄스 링이 그려지며 핵심 장점을 강조합니다.",
    },
    {
      id: "discount_promo",
      name: "가격·할인 배지",
      ref_code: "#55",
      badge: "프로모션",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "무한 스크롤 띠·진자 카드·별 할인 배지·취소선 가격 전환으로 특가를 돋보이게 합니다.",
    },
    {
      id: "product_carousel",
      name: "라인업 캐러셀",
      ref_code: "#52·#57",
      badge: "다중 상품",
      recommended_aspect: "9:16",
      default_duration: 8,
      description: "배경색 전환과 3D 원근 캐러셀·바닥 반사 효과로 여러 메뉴·제품을 소개합니다.",
    },
    {
      id: "kinetic_story",
      name: "키네틱 카드",
      ref_code: "#45·#12",
      badge: "이미지 불필요",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "3D 회전 글래스 카드와 형광펜 하이라이트로 사진 없이도 세련된 영상을 완성합니다.",
    },
    {
      id: "split_showcase",
      name: "스플릿 쇼케이스",
      ref_code: "#51·#02",
      badge: "분할 화면",
      recommended_aspect: "9:16",
      default_duration: 5,
      description: "대각/수직 분할 레이아웃으로 한쪽엔 사진 줌, 반대쪽엔 에디토리얼 카피와 CTA를 대비시킵니다.",
    },
    {
      id: "stat_counter",
      name: "숫자 카운터",
      ref_code: "#09·#15",
      badge: "지표·성과",
      recommended_aspect: "9:16",
      default_duration: 5,
      description: "핵심 숫자 카운트업, SVG 원형 게이지 링, 막대 지표로 성과·특장점을 각인시킵니다.",
    },
    {
      id: "magazine_editorial",
      name: "매거진 에디토리얼",
      ref_code: "#05b·#16",
      badge: "룩북·감성",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "풀블리드 배경 사진 위 뷰파인더 십자선, 세로 인덱스, 거대 매거진 타이틀로 화보 감성을 만듭니다.",
    },
    {
      id: "polaroid_collage",
      name: "폴라로이드 콜라주",
      ref_code: "#45·#47",
      badge: "다중 컷",
      recommended_aspect: "9:16",
      default_duration: 6,
      description: "마스킹 테이프가 붙은 폴라로이드 카드 2~3장이 시간차로 겹쳐 떨어지며 콜라주를 완성합니다.",
    },
    {
      id: "kinetic_marquee",
      name: "키네틱 마키 월",
      ref_code: "#54·#12",
      badge: "타이포 벽",
      recommended_aspect: "9:16",
      default_duration: 5,
      description: "서로 반대 방향으로 흐르는 솔리드·아웃라인 대형 타이포 월 위에 중앙 히어로 배지를 띄웁니다.",
    },
    {
      id: "spotlight_quote",
      name: "스포트라이트 인용",
      ref_code: "#41·#13",
      badge: "후기·스토리",
      recommended_aspect: "9:16",
      default_duration: 5,
      description: "무대 스포트라이트 조명과 따옴표 인용 카드, 타이핑 모션, 반응 칩으로 핵심 문장을 강조합니다.",
    },
  ];

  const MOTION_BG_FX = [
    { id: "auto", name: "자동 (기본 그라디언트)" },
    { id: "aurora_mesh", name: "오로라 메시" },
    { id: "starburst", name: "회전 방사형 광선" },
    { id: "cyber_grid", name: "사이버 3D 그리드" },
    { id: "liquid_blobs", name: "리퀴드 블롭" },
    { id: "halftone_pop", name: "하프톤 팝" },
    { id: "speed_lines", name: "스피드 라인" },
    { id: "diagonal_stripes", name: "사선 스트라이프" },
    { id: "parallax_waves", name: "패럴랙스 웨이브" },
    { id: "minimal_editorial", name: "미니멀 에디토리얼" },
  ];

  const MOTION_OVERLAY_FX = [
    { id: "sparkles", name: "반짝이" },
    { id: "light_leak", name: "빛 번짐" },
    { id: "confetti_burst", name: "컨페티" },
    { id: "film_grain", name: "필름 그레인" },
    { id: "glitch_rgb", name: "RGB 글리치" },
    { id: "scanlines", name: "스캔라인" },
    { id: "floating_marquee", name: "하단 마키 띠" },
    { id: "neon_frame", name: "네온 프레임" },
    { id: "pulse_rings", name: "펄스 링" },
    { id: "kinetic_bg_text", name: "배경 워터마크" },
    { id: "vignette_cinema", name: "시네마 비네트" },
    { id: "beat_flash", name: "비트 플래시" },
  ];

  const MOTION_TRANSITIONS = [
    { id: "crossfade", name: "크로스페이드" },
    { id: "whip_left", name: "휩 좌측" },
    { id: "whip_up", name: "휩 상단" },
    { id: "zoom_through", name: "줌 스루" },
    { id: "iris_open", name: "아이리스 오픈" },
    { id: "diagonal_wipe", name: "대각선 와이프" },
    { id: "shutter_split", name: "셔터 스플릿" },
    { id: "glitch_cut", name: "글리치 컷" },
    { id: "flash_burst", name: "플래시 버스트" },
    { id: "flip_3d", name: "3D 플립" },
    { id: "ribbon_sweep", name: "리본 스위프" },
    { id: "cut", name: "하드 컷" },
  ];

  const MOTION_TEXT_ANIMS = [
    { id: "spring_up", name: "스프링 업" },
    { id: "slam_impact", name: "슬램 임팩트" },
    { id: "mask_reveal", name: "마스크 리빌" },
    { id: "wave_chars", name: "웨이브 글자" },
    { id: "typewriter", name: "타자기" },
    { id: "blur_focus", name: "블러 포커스" },
    { id: "glitch_in", name: "글리치 등장" },
    { id: "highlighter", name: "형광펜 밑줄" },
  ];

  const MOTION_CAMERA_MOTIONS = [
    { id: "none", name: "고정" },
    { id: "push_in", name: "푸시 인" },
    { id: "pull_out", name: "풀 아웃" },
    { id: "pan_left", name: "좌측 팬" },
    { id: "pan_right", name: "우측 팬" },
    { id: "handheld", name: "핸드헬드" },
    { id: "tilt_3d", name: "3D 틸트" },
    { id: "beat_zoom", name: "비트 줌" },
  ];

  const VALID_OVERLAY_IDS = new Set(MOTION_OVERLAY_FX.map((x) => x.id));

  function normalizeTransitionId(raw) {
    const key = String(raw || "").trim();
    if (key === "fade" || key === "crossfade") return "crossfade";
    if (key === "slide" || key === "whip_left") return "whip_left";
    if (key === "zoom" || key === "zoom_through") return "zoom_through";
    if (MOTION_TRANSITIONS.some((t) => t.id === key)) return key;
    return "crossfade";
  }

  function normalizeOverlayList(raw) {
    if (!Array.isArray(raw)) return [];
    const out = [];
    for (const item of raw) {
      const k = String(item || "").trim();
      if (VALID_OVERLAY_IDS.has(k) && !out.includes(k)) {
        out.push(k);
        if (out.length >= 3) break;
      }
    }
    return out;
  }

  function buildBlankMotionProject({
    templateId = "hero_reveal",
    styleArchetype = "auto",
    bpm = 120,
    engine = "html",
    topic = "",
    aspectRatio = "9:16",
    durationSec = 10,
    businessId = null,
    brandName = "MY BRAND",
  } = {}) {
    const now = Date.now();
    const cleanTopic = String(topic || "").trim();
    const tpl = DEFAULT_MOTION_TEMPLATES.some((t) => t.id === templateId) ? templateId : "hero_reveal";
    const ratio = ["9:16", "16:9", "1:1"].includes(aspectRatio) ? aspectRatio : "9:16";
    const dur = Math.min(30, Math.max(3, Number(durationSec) || 10));
    const safeBpm = Math.max(60, Math.min(180, Number(bpm) || 120));
    const arch = DEFAULT_MOTION_ARCHETYPES.some((a) => a.id === styleArchetype) ? styleArchetype : "auto";
    const headline = cleanTopic.slice(0, 18) || "신메뉴 런칭";
    const subheadline = "컷 없이 변형되는 결정론적 그래픽";
    const htmlCode =
      engine === "html"
        ? buildStarterMotionHtml({
            title: cleanTopic.slice(0, 36) || "새 모션그래픽",
            headline,
            subheadline,
            brandName: brandName || "MY BRAND",
            aspectRatio: ratio,
            durationSec: dur,
            bpm: safeBpm,
            accentColor: "#FF5A1F",
          })
        : "";
    return {
      id: `motion_${now}`,
      title: cleanTopic.slice(0, 36) || "새 모션그래픽",
      topic: cleanTopic,
      template_id: tpl,
      engine: engine === "html" ? "html" : "remotion",
      style_archetype: arch,
      bpm: safeBpm,
      concept: engine === "html" ? "오프화이트 캔버스 → 캡슐 카드 모핑 → 다크 플러드 브랜드 엔딩" : "",
      beat_storyboard:
        engine === "html"
          ? [
              { time_range: `0.0-${(dur * 0.3).toFixed(1)}s`, on_screen: "타이틀 · 키커", motion: "마스크 리빌 등장 + 진행 바", purpose: "오프닝 훅" },
              { time_range: `${(dur * 0.3).toFixed(1)}-${(dur * 0.68).toFixed(1)}s`, on_screen: "대표 비주얼 카드", motion: "캡슐→카드 모핑 + 로그 스케일 줌", purpose: "핵심 소재" },
              { time_range: `${(dur * 0.68).toFixed(1)}-${dur.toFixed(1)}s`, on_screen: "브랜드 마크 · 문구", motion: "원형 다크 플러드 → 엔딩 락업", purpose: "마무리 CTA" },
            ]
          : [],
      html_code: htmlCode,
      revision_history: [],
      render_fps: 30,
      motion_blur_subframes: 1,
      aspect_ratio: ratio,
      duration_sec: dur,
      fps: 30,
      business_id: businessId || null,
      audio_path: null,
      audio_volume: 1.0,
      ai_rationale: "",
      image_provider: "deapi",
      image_model: null,
      needed_images:
        engine === "html"
          ? [{ id: "IMG_1", label: "대표 비주얼", description: "카드 안에 들어갈 대표 사진 (선택)", image_prompt: "Clean editorial studio photo, no text, no watermark", assigned_path: null }]
          : [],
      scenes: [],
      bg_fx: "aurora_mesh",
      overlay_fx: ["sparkles", "light_leak"],
      text_anim: "spring_up",
      camera_motion: "push_in",
      stat_value: "98%",
      stat_label: "고객 만족도",
      headline,
      subheadline,
      eyebrow: tpl === "discount_promo" ? "SPECIAL OFFER" : "NEW RELEASE",
      cta_text: "지금 바로 만나보세요",
      brand_name: brandName || "MY BRAND",
      disclaimer: "",
      primary_color: "#0E0E10",
      secondary_color: "#18181B",
      accent_color: "#FF5A1F",
      text_color: "#F5F5F2",
      hero_image_path: null,
      beat_words: ["오늘", "기분", "리프레시"],
      callouts: [
        { label: "핵심 장점 1", detail: "첫 번째 포인트", x_pct: 32, y_pct: 36 },
        { label: "핵심 장점 2", detail: "두 번째 포인트", x_pct: 68, y_pct: 50 },
        { label: "핵심 장점 3", detail: "세 번째 포인트", x_pct: 40, y_pct: 68 },
      ],
      original_price: "29,000원",
      sale_price: "19,900원",
      discount_badge: "30% OFF",
      marquee_text: "SPECIAL PROMOTION · LIMITED TIME",
      items: [
        { name: "시그니처 A", tag: "BEST", price: "12,000원", bg_color: "#1E293B", image_path: null },
        { name: "시그니처 B", tag: "NEW", price: "15,000원", bg_color: "#312E81", image_path: null },
        { name: "시그니처 C", tag: "HOT", price: "18,000원", bg_color: "#14532D", image_path: null },
      ],
      rendered_video_path: null,
      caption: "",
      hashtags: [],
      uploads: [],
      created_at: now,
      updated_at: now,
    };
  }

  function normalizeMotionProject(raw) {
    const base = buildBlankMotionProject({ engine: "remotion" });
    if (!raw || typeof raw !== "object") return base;
    const rawScenes = Array.isArray(raw.scenes) ? raw.scenes : [];
    const htmlCode = typeof raw.html_code === "string" ? raw.html_code : "";
    const engine = htmlCode.trim() || raw.engine === "html" ? "html" : "remotion";
    return {
      ...base,
      ...raw,
      engine,
      style_archetype: DEFAULT_MOTION_ARCHETYPES.some((a) => a.id === raw.style_archetype)
        ? raw.style_archetype
        : "auto",
      bpm: Math.max(60, Math.min(180, Number(raw.bpm) || 120)),
      concept: String(raw.concept || ""),
      beat_storyboard: Array.isArray(raw.beat_storyboard) ? raw.beat_storyboard : [],
      html_code: htmlCode,
      revision_history: Array.isArray(raw.revision_history) ? raw.revision_history : [],
      render_fps: Number(raw.render_fps) === 60 ? 60 : 30,
      motion_blur_subframes: Math.max(1, Math.min(4, Math.round(Number(raw.motion_blur_subframes) || 1))),
      duration_sec: Math.min(30, Math.max(3, Number(raw.duration_sec) || 10)),
      fps: 30,
      bg_fx: MOTION_BG_FX.some((x) => x.id === raw.bg_fx) ? raw.bg_fx : "auto",
      overlay_fx: normalizeOverlayList(raw.overlay_fx),
      text_anim: MOTION_TEXT_ANIMS.some((x) => x.id === raw.text_anim) ? raw.text_anim : "spring_up",
      camera_motion: MOTION_CAMERA_MOTIONS.some((x) => x.id === raw.camera_motion) ? raw.camera_motion : "none",
      stat_value: String(raw.stat_value || ""),
      stat_label: String(raw.stat_label || ""),
      audio_volume: raw.audio_volume == null ? 1.0 : Math.min(1, Math.max(0, Number(raw.audio_volume))),
      caption: String(raw.caption || ""),
      hashtags: Array.isArray(raw.hashtags) ? raw.hashtags.map((h) => String(h || "").replace(/^#/, "").trim()).filter(Boolean) : [],
      uploads: Array.isArray(raw.uploads) ? raw.uploads : [],
      needed_images: Array.isArray(raw.needed_images) ? raw.needed_images : [],
      scenes: rawScenes.map((sc) => ({
        ...sc,
        transition: sc?.transition ? normalizeTransitionId(sc.transition) : "crossfade",
        bg_fx: MOTION_BG_FX.some((x) => x.id === sc?.bg_fx) ? sc.bg_fx : "auto",
        overlay_fx: normalizeOverlayList(sc?.overlay_fx),
        text_anim: MOTION_TEXT_ANIMS.some((x) => x.id === sc?.text_anim) ? sc.text_anim : "spring_up",
        camera_motion: MOTION_CAMERA_MOTIONS.some((x) => x.id === sc?.camera_motion) ? sc.camera_motion : "none",
        stat_value: String(sc?.stat_value || ""),
        stat_label: String(sc?.stat_label || ""),
      })),
      beat_words: Array.isArray(raw.beat_words) && raw.beat_words.length ? raw.beat_words : base.beat_words,
      callouts: Array.isArray(raw.callouts) && raw.callouts.length ? raw.callouts : base.callouts,
      items: Array.isArray(raw.items) && raw.items.length ? raw.items : base.items,
    };
  }

  function resolveSceneAtTime(project, t) {
    const scenes = Array.isArray(project?.scenes) ? project.scenes : [];
    if (!scenes.length) {
      return {
        index: 0,
        scene: project,
        localTime: Math.max(0, Number(t) || 0),
        totalDuration: Math.max(3, Number(project?.duration_sec) || 6),
        transitionState: null,
      };
    }
    const timeline = [];
    for (let i = 0; i < scenes.length; i++) {
      const dur = Math.max(0.5, Number(scenes[i]?.duration_sec) || 2);
      const rawTr = String(scenes[i]?.transition || "").trim();
      const tr = rawTr ? normalizeTransitionId(rawTr) : "cut";
      if (i === 0) {
        timeline.push({ start: 0, end: dur, dur, overlap: 0, tr: "cut" });
      } else {
        const prev = timeline[i - 1];
        const overlap = tr === "cut" ? 0 : Math.min(0.46, Math.min(prev.dur, dur) * 0.35);
        const start = prev.end - overlap;
        timeline.push({ start, end: start + dur, dur, overlap, tr });
      }
    }
    const total = timeline[timeline.length - 1].end;
    const clamped = Math.max(0, Math.min(Math.max(0, total - 0.001), Number(t) || 0));

    for (let i = timeline.length - 1; i >= 0; i--) {
      const e = timeline[i];
      if (clamped >= e.start && clamped < e.end) {
        const localTime = Math.max(0, clamped - e.start);
        let transitionState = null;
        if (i > 0 && e.overlap > 0 && localTime < e.overlap) {
          transitionState = {
            active: true,
            progress: Math.max(0, Math.min(1, localTime / e.overlap)),
            type: e.tr,
            prevScene: scenes[i - 1],
            prevLocalTime: Math.max(0, clamped - timeline[i - 1].start),
          };
        }
        return {
          index: i,
          scene: scenes[i],
          localTime,
          totalDuration: total,
          transitionState,
        };
      }
    }
    return { index: 0, scene: scenes[0], localTime: 0, totalDuration: total, transitionState: null };
  }

  function filterMotionProjects(list, query, { getTemplateName, getBusinessName } = {}) {
    const arr = Array.isArray(list) ? list : [];
    const q = String(query || "").trim().toLowerCase();
    if (!q) return arr;
    return arr.filter((p) => {
      const sceneTerms = Array.isArray(p.scenes)
        ? p.scenes.map((sc) => `${sc?.effect_type || ""} ${getTemplateName?.(sc?.effect_type) || ""}`).join(" ")
        : "";
      const haystack = [
        p.title || "",
        p.topic || "",
        p.headline || "",
        p.template_id || "",
        getTemplateName?.(p.template_id) || "",
        getBusinessName?.(p.business_id) || "",
        sceneTerms,
      ]
        .join(" ")
        .toLowerCase();
      return haystack.includes(q);
    });
  }

  function buildMotionSidebarItemData(
    project,
    { templates = DEFAULT_MOTION_TEMPLATES, businessName = "" } = {}
  ) {
    const p = project || {};
    const title = p.title || p.headline || p.topic || "제목 없는 모션그래픽";
    const sceneCount = Array.isArray(p.scenes) ? p.scenes.length : 0;
    const tpl = (Array.isArray(templates) ? templates : DEFAULT_MOTION_TEMPLATES).find(
      (t) => t.id === p.template_id
    );
    const tplName = tpl?.name || p.template_id || "";
    const tags = [];
    const isHtml = p.engine === "html" || Boolean(p.html_code && String(p.html_code).trim());
    const archMeta = DEFAULT_MOTION_ARCHETYPES.find((a) => a.id === p.style_archetype);
    if (p.rendered_video_path) {
      tags.push({ text: "MP4 완료", variant: "ok", title: "MP4 렌더링 완료" });
      if (isHtml) {
        tags.push({ text: archMeta?.name || "HTML 모션", variant: "mode", title: "Prompt Motion HTML" });
      } else if (sceneCount > 0) {
        tags.push({ text: `조합 ${sceneCount}씬`, variant: "mode", title: `멀티씬 ${sceneCount}개 구성` });
      } else if (tplName) {
        tags.push({ text: tplName, variant: "mode", title: `템플릿: ${tplName}` });
      }
    } else if (isHtml) {
      tags.push({ text: "HTML 편집", variant: "mode", title: "Prompt Motion HTML 엔진" });
      if (archMeta && archMeta.id !== "auto") {
        tags.push({ text: archMeta.name, variant: "mode", title: `아키타입: ${archMeta.name}` });
      }
    } else if (sceneCount > 0) {
      tags.push({ text: `조합 ${sceneCount}씬`, variant: "mode", title: `멀티씬 ${sceneCount}개 구성` });
    } else {
      tags.push({ text: "편집 중", variant: "mode", title: "상태: 편집 중" });
      if (tplName) {
        tags.push({ text: tplName, variant: "mode", title: `템플릿: ${tplName}` });
      }
    }
    if (businessName) {
      tags.push({ text: businessName, variant: "biz", title: `업체: ${businessName}` });
    }
    const totalDur =
      sceneCount > 0
        ? Math.max(
            3,
            p.scenes.reduce((sum, sc) => sum + Math.max(0.5, Number(sc?.duration_sec) || 2), 0)
          )
        : Math.max(3, Number(p.duration_sec) || 6);
    const durLabel =
      Math.abs(totalDur - Math.round(totalDur)) < 0.05
        ? String(Math.round(totalDur))
        : totalDur.toFixed(1);
    const meta = `${p.aspect_ratio || "9:16"} · ${durLabel}초${p.audio_path ? " · 오디오" : ""}`;
    return { title, tags, meta };
  }

  function escapeHtml(str) {
    return String(str || "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function renderSimpleMarkdownHtml(md, filterQuery = "") {
    const q = String(filterQuery || "").trim().toLowerCase();
    const lines = String(md || "").split(/\r?\n/);
    const out = [];
    let inCode = false;
    let inTable = false;

    for (const rawLine of lines) {
      if (rawLine.startsWith("```")) {
        if (inTable) {
          out.push("</table>");
          inTable = false;
        }
        if (!inCode) {
          out.push("<pre><code>");
          inCode = true;
        } else {
          out.push("</code></pre>");
          inCode = false;
        }
        continue;
      }
      if (inCode) {
        out.push(escapeHtml(rawLine) + "\n");
        continue;
      }
      const line = rawLine.trim();
      if (!line) {
        if (inTable) {
          out.push("</table>");
          inTable = false;
        }
        continue;
      }
      if (line.startsWith("|") && line.endsWith("|")) {
        if (/^\|[\s\-:|]+\|$/.test(line)) continue;
        if (q && !line.toLowerCase().includes(q)) continue;
        const cells = line.slice(1, -1).split("|").map((c) => formatInlineMd(c.trim()));
        if (!inTable) {
          out.push('<table class="motion-guide-table">');
          inTable = true;
          out.push(`<tr>${cells.map((c) => `<th>${c}</th>`).join("")}</tr>`);
        } else {
          out.push(`<tr>${cells.map((c) => `<td>${c}</td>`).join("")}</tr>`);
        }
        continue;
      }
      if (inTable) {
        out.push("</table>");
        inTable = false;
      }
      if (line.startsWith("#")) {
        const m = line.match(/^(#{1,4})\s+(.*)$/);
        if (m) {
          const lvl = Math.min(4, m[1].length);
          out.push(`<h${lvl}>${formatInlineMd(m[2])}</h${lvl}>`);
          continue;
        }
      }
      if (q && !line.toLowerCase().includes(q)) continue;
      if (line.startsWith("- ") || line.startsWith("* ")) {
        out.push(`<div class="motion-guide-li">• ${formatInlineMd(line.slice(2))}</div>`);
      } else if (line.startsWith("> ")) {
        out.push(`<blockquote>${formatInlineMd(line.slice(2))}</blockquote>`);
      } else {
        out.push(`<p>${formatInlineMd(line)}</p>`);
      }
    }
    if (inCode) out.push("</code></pre>");
    if (inTable) out.push("</table>");
    return out.join("");
  }

  function formatInlineMd(str) {
    return escapeHtml(str)
      .replace(/`([^`]+)`/g, "<code>$1</code>")
      .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
      .replace(/\[([^\]]+)\]\((https?:\/\/[^)]+)\)/g, '<a href="$2" target="_blank" rel="noopener noreferrer">$1</a>');
  }

  return {
    KIE_USD_PER_CREDIT,
    REASONING_EFFORT_OPTIONS,
    REASONING_COST_MULTIPLIER,
    DEFAULT_KIE_CHAT_MODELS,
    groupKieChatCompanies,
    pickRecommendedCliMotionModel,
    estimateMotionLlmCost,
    DEFAULT_MOTION_ARCHETYPES,
    DEFAULT_MOTION_TEMPLATES,
    MOTION_BG_FX,
    MOTION_OVERLAY_FX,
    MOTION_TRANSITIONS,
    MOTION_TEXT_ANIMS,
    MOTION_CAMERA_MOTIONS,
    aspectToNativeSize,
    injectHtmlAssets,
    parseBeatStartSec,
    buildStarterMotionHtml,
    normalizeTransitionId,
    normalizeOverlayList,
    buildBlankMotionProject,
    normalizeMotionProject,
    resolveSceneAtTime,
    filterMotionProjects,
    buildMotionSidebarItemData,
    renderSimpleMarkdownHtml,
  };
});

(function () {
  "use strict";
  if (typeof window === "undefined" || !window.BlogPosterBridge) return;

  const bridge = window.BlogPosterBridge;
  const pure = window.MotionStudioPure;
  const {
    invoke,
    listen,
    presentParsedError,
    showToast,
    getTextModel,
    getBusinesses,
    createSidebarTaskItem,
    applySidebarProgressBar,
    reportTrayProgress,
    renderSidebarEmptyState,
    formatShortTimestamp,
  } = bridge;

  const els = {
    projectsCount: document.getElementById("motion-projects-count"),
    newProjectBtn: document.getElementById("motion-new-project-btn"),
    searchInput: document.getElementById("motion-search-input"),
    projectsList: document.getElementById("motion-projects-list"),
    openGuideBtn: document.getElementById("motion-open-guide-btn"),

    stepTabSetup: document.getElementById("motion-step-tab-setup"),
    stepTabStudio: document.getElementById("motion-step-tab-studio"),
    stepTabPublish: document.getElementById("motion-step-tab-publish"),
    stepStudioBadge: document.getElementById("motion-step-studio-badge"),
    stepPublishBadge: document.getElementById("motion-step-publish-badge"),
    stepSetup: document.getElementById("motion-step-setup"),
    stepStudio: document.getElementById("motion-step-studio"),
    stepPublish: document.getElementById("motion-step-publish"),

    statusStrip: document.getElementById("motion-action-status-strip"),
    cancelBtn: document.getElementById("motion-cancel-btn"),
    statusText: document.getElementById("motion-status-text"),
    progressWrap: document.getElementById("motion-progress-wrap"),
    progressFill: document.getElementById("motion-progress-fill"),
    progressStage: document.getElementById("motion-progress-stage"),

    imgProviderSelect: document.getElementById("motion-img-provider-select"),
    imgModelSelect: document.getElementById("motion-img-model-select"),
    llmProviderSelect: document.getElementById("motion-llm-provider-select"),
    llmCompanySelect: document.getElementById("motion-llm-company-select"),
    llmModelSelect: document.getElementById("motion-llm-model-select"),
    llmEffortSelect: document.getElementById("motion-llm-effort-select"),
    llmCustomInput: document.getElementById("motion-llm-custom-input"),
    llmPriceBadge: document.getElementById("motion-llm-price-badge"),
    kieKeyBtn: document.getElementById("motion-kie-key-btn"),
    refinePriceBadge: document.getElementById("motion-refine-price-badge"),
    topicInput: document.getElementById("motion-topic-input"),
    archetypeGrid: document.getElementById("motion-archetype-grid"),
    businessSelect: document.getElementById("motion-business-select"),
    aspectSelect: document.getElementById("motion-aspect-select"),
    durationSelect: document.getElementById("motion-duration-select"),
    bpmSelect: document.getElementById("motion-bpm-select"),
    pickSrcImagesBtn: document.getElementById("motion-pick-src-images-btn"),
    useBizImagesBtn: document.getElementById("motion-use-biz-images-btn"),
    srcImagesList: document.getElementById("motion-src-images-list"),
    pickAudioBtn: document.getElementById("motion-pick-audio-btn"),
    matchAudioBtn: document.getElementById("motion-match-audio-btn"),
    clearAudioBtn: document.getElementById("motion-clear-audio-btn"),
    audioInfo: document.getElementById("motion-audio-info"),
    planBtn: document.getElementById("motion-plan-btn"),
    blankBtn: document.getElementById("motion-blank-btn"),

    rationaleBar: document.getElementById("motion-ai-rationale-bar"),
    comboBadges: document.getElementById("motion-combo-badges"),
    rationaleText: document.getElementById("motion-rationale-text"),
    neededImagesBox: document.getElementById("motion-needed-images-box"),
    genMissingImagesBtn: document.getElementById("motion-gen-missing-images-btn"),
    neededImagesList: document.getElementById("motion-needed-images-list"),
    scenesStrip: document.getElementById("motion-scenes-strip"),

    studioHeading: document.getElementById("motion-studio-heading"),
    studioMeta: document.getElementById("motion-studio-meta"),
    renderQuality: document.getElementById("motion-render-quality"),
    renderBtn: document.getElementById("motion-render-btn"),
    copyHtmlBtn: document.getElementById("motion-copy-html-btn"),
    exportBtn: document.getElementById("motion-export-btn"),
    openFolderBtn: document.getElementById("motion-open-folder-btn"),
    goPublishBtn: document.getElementById("motion-go-publish-btn"),
    htmlInspector: document.getElementById("motion-html-inspector"),
    legacyInspector: document.getElementById("motion-legacy-inspector"),
    htmlBadges: document.getElementById("motion-html-badges"),
    conceptText: document.getElementById("motion-concept-text"),
    beatList: document.getElementById("motion-beat-list"),
    refineInput: document.getElementById("motion-refine-input"),
    refineBtn: document.getElementById("motion-refine-btn"),
    revisionHistory: document.getElementById("motion-revision-history"),
    htmlEditor: document.getElementById("motion-html-editor"),
    applyHtmlBtn: document.getElementById("motion-apply-html-btn"),
    captionInput: document.getElementById("motion-caption-input"),
    hashtagsInput: document.getElementById("motion-hashtags-input"),
    copyCaptionBtn: document.getElementById("motion-copy-caption-btn"),
    activeProfilePill: document.getElementById("motion-active-profile-pill"),
    checkAllLoginBtn: document.getElementById("motion-check-all-login-btn"),
    manageProfilesBtn: document.getElementById("motion-manage-profiles-btn"),
    uploadHistory: document.getElementById("motion-upload-history"),
    uploadTargetsList: document.getElementById("motion-upload-targets-list"),
    publishBtn: document.getElementById("motion-publish-btn"),
    selectedBadge: document.getElementById("motion-selected-badge"),
    uploadProgressRow: document.getElementById("motion-upload-progress-row"),
    uploadStatusText: document.getElementById("motion-upload-status-text"),
    uploadResultsList: document.getElementById("motion-upload-results-list"),
    modeLive: document.getElementById("motion-mode-live"),
    modeRendered: document.getElementById("motion-mode-rendered"),
    refPill: document.getElementById("motion-ref-pill"),
    previewFrame: document.getElementById("motion-preview-frame"),
    iframeStage: document.getElementById("motion-iframe-stage"),
    previewIframe: document.getElementById("motion-preview-iframe"),
    previewCanvas: document.getElementById("motion-preview-canvas"),
    renderedVideo: document.getElementById("motion-rendered-video"),
    previewAudio: document.getElementById("motion-preview-audio"),
    playBtn: document.getElementById("motion-play-btn"),
    scrubber: document.getElementById("motion-scrubber"),
    timeLabel: document.getElementById("motion-time-label"),

    edTemplate: document.getElementById("motion-ed-template"),
    edAspect: document.getElementById("motion-ed-aspect"),
    edDuration: document.getElementById("motion-ed-duration"),
    pickHeroBtn: document.getElementById("motion-pick-hero-btn"),
    useBizHeroBtn: document.getElementById("motion-use-biz-hero-btn"),
    clearHeroBtn: document.getElementById("motion-clear-hero-btn"),
    heroThumb: document.getElementById("motion-hero-thumb"),
    edEyebrow: document.getElementById("motion-ed-eyebrow"),
    edBrand: document.getElementById("motion-ed-brand"),
    edHeadline: document.getElementById("motion-ed-headline"),
    edSubheadline: document.getElementById("motion-ed-subheadline"),
    edCta: document.getElementById("motion-ed-cta"),
    edDisclaimer: document.getElementById("motion-ed-disclaimer"),
    edPrimary: document.getElementById("motion-ed-primary"),
    edSecondary: document.getElementById("motion-ed-secondary"),
    edAccent: document.getElementById("motion-ed-accent"),
    edTextColor: document.getElementById("motion-ed-text-color"),

    edTransition: document.getElementById("motion-ed-transition"),
    edBgFx: document.getElementById("motion-ed-bg-fx"),
    edTextAnim: document.getElementById("motion-ed-text-anim"),
    edCamera: document.getElementById("motion-ed-camera"),
    edOverlayChips: document.getElementById("motion-ed-overlay-chips"),
    groupStat: document.getElementById("motion-group-stat"),
    edStatValue: document.getElementById("motion-ed-stat-value"),
    edStatLabel: document.getElementById("motion-ed-stat-label"),

    groupBeats: document.getElementById("motion-group-beats"),
    edBeats: document.getElementById("motion-ed-beats"),
    groupCallouts: document.getElementById("motion-group-callouts"),
    calloutsList: document.getElementById("motion-callouts-list"),
    groupDiscount: document.getElementById("motion-group-discount"),
    edOrigPrice: document.getElementById("motion-ed-orig-price"),
    edSalePrice: document.getElementById("motion-ed-sale-price"),
    edDiscountBadge: document.getElementById("motion-ed-discount-badge"),
    edMarquee: document.getElementById("motion-ed-marquee"),
    groupCarousel: document.getElementById("motion-group-carousel"),
    addSlideBtn: document.getElementById("motion-add-slide-btn"),
    carouselList: document.getElementById("motion-carousel-list"),

    guideModal: document.getElementById("motion-guide-modal"),
    guideClose: document.getElementById("motion-guide-close"),
    guideDone: document.getElementById("motion-guide-done"),
    guideSearch: document.getElementById("motion-guide-search"),
    guideCopyPath: document.getElementById("motion-guide-copy-path"),
    guideBody: document.getElementById("motion-guide-body"),
    guidePath: document.getElementById("motion-guide-path"),
  };

  const mState = {
    initialized: false,
    lastAppliedBizProfKey: "",
    archetypes: pure.DEFAULT_MOTION_ARCHETYPES,
    selectedArchetypeId: "auto",
    kieChatModels: pure.DEFAULT_KIE_CHAT_MODELS,
    llmPrefs: { provider: "cli", company: "anthropic", model: "", customModel: "", effort: "auto" },
    templates: pure.DEFAULT_MOTION_TEMPLATES,
    selectedTemplateId: "hero_reveal",
    loadedIframeKey: "",
    iframeReady: false,
    iframeResizeObs: null,
    projects: [],
    activeProject: null,
    activeSceneIndex: 0,
    activeStep: "setup",
    previewMode: "live",
    playing: false,
    curTime: 0,
    lastTickTs: 0,
    rafId: null,
    busy: false,
    saveTimer: null,
    confirmDeleteId: null,
    confirmDeleteTimer: null,
    activeProgress: null,
    srcImagePaths: [],
    audioPath: null,
    audioDurationSec: null,
    thumbCache: new Map(),
    videoUrlCache: new Map(),
    audioUrlCache: new Map(),
    guideCache: { path: "", content: "" },
  };

  function getActiveEditableTarget() {
    const p = mState.activeProject;
    if (!p) return null;
    if (Array.isArray(p.scenes) && p.scenes.length) {
      const idx = Math.max(0, Math.min(p.scenes.length - 1, mState.activeSceneIndex));
      return p.scenes[idx];
    }
    return p;
  }

  function getProjectTotalDuration(p) {
    if (Array.isArray(p?.scenes) && p.scenes.length) {
      return Math.max(3, p.scenes.reduce((sum, sc) => sum + Math.max(0.5, Number(sc?.duration_sec) || 2), 0));
    }
    return Math.max(3, Number(p?.duration_sec) || 6);
  }

  async function loadMotionImageModels(provider, preferredModel = null) {
    const sel = els.imgModelSelect;
    if (!sel) return;
    sel.innerHTML = '<option value="">불러오는 중...</option>';
    try {
      const models = await invoke("list_image_models", { provider: provider || "deapi" });
      sel.innerHTML = "";
      for (const m of Array.isArray(models) ? models : []) {
        const opt = document.createElement("option");
        opt.value = m.id;
        opt.textContent = m.price_display ? `${m.name} (${m.price_display})` : m.name;
        sel.appendChild(opt);
      }
      if (preferredModel && [...sel.options].some((o) => o.value === preferredModel)) {
        sel.value = preferredModel;
      }
    } catch (_) {
      sel.innerHTML = '<option value="">기본 모델</option>';
    }
  }

  function renderSetupAssets() {
    const bizId = els.businessSelect?.value || "";
    const biz = (getBusinesses?.() || []).find((b) => b.id === bizId);
    els.useBizImagesBtn?.classList.toggle("hidden", !biz?.images?.length);
    if (els.srcImagesList) {
      els.srcImagesList.innerHTML = "";
      mState.srcImagePaths.forEach((fp, idx) => {
        const chip = document.createElement("div");
        chip.className = "motion-src-chip";
        const fname = fp.split(/[/\\]/).pop();
        chip.innerHTML = `<img alt="" /><span></span><button type="button" class="btn btn-ghost btn-sm" aria-label="제거">×</button>`;
        chip.querySelector("span").textContent = fname;
        void resolveThumb(fp).then((u) => {
          if (u) chip.querySelector("img").src = u;
        });
        chip.querySelector("button").onclick = () => {
          mState.srcImagePaths.splice(idx, 1);
          renderSetupAssets();
        };
        els.srcImagesList.appendChild(chip);
      });
    }
    if (els.audioInfo) {
      if (mState.audioPath) {
        const fname = mState.audioPath.split(/[/\\]/).pop();
        const durText = mState.audioDurationSec ? ` (${mState.audioDurationSec.toFixed(1)}초)` : "";
        els.audioInfo.textContent = `첨부됨: ${fname}${durText}`;
      } else {
        els.audioInfo.textContent = "mp3 / wav / m4a / ogg 파일을 넣으면 미리보기와 최종 MP4 렌더링에 함께 포함됩니다.";
      }
    }
    els.clearAudioBtn?.classList.toggle("hidden", !mState.audioPath);
    els.matchAudioBtn?.classList.toggle("hidden", !mState.audioPath || !mState.audioDurationSec);
  }

  function escapeAttr(val) {
    const s = String(val || "");
    if (typeof CSS !== "undefined" && typeof CSS.escape === "function") return CSS.escape(s);
    return s.replace(/["\\]/g, "\\$&");
  }

  function getBusinessName(bizId) {
    if (!bizId) return "";
    return (getBusinesses?.() || []).find((b) => b.id === bizId)?.name || "";
  }

  function getTemplateName(tplId) {
    if (!tplId) return "";
    return mState.templates.find((t) => t.id === tplId)?.name || tplId;
  }

  function flushPendingAutoSave() {
    if (!mState.saveTimer) return;
    clearTimeout(mState.saveTimer);
    mState.saveTimer = null;
    if (!mState.activeProject) return;
    const snapshot = JSON.parse(JSON.stringify(mState.activeProject));
    void invoke("save_motion_project", { project: snapshot }).catch(() => {});
  }

  function updateSidebarProgressRow(info) {
    if (!els.projectsList || !info?.id) return false;
    const row = els.projectsList.querySelector(
      `.sidebar-task-item[data-motion-id="${escapeAttr(info.id)}"]`
    );
    const bar = row?.querySelector(".sidebar-task-progress");
    if (bar && typeof applySidebarProgressBar === "function" && applySidebarProgressBar(bar, info)) {
      if (info.title) {
        const titleEl = row.querySelector(".sidebar-task-title");
        if (titleEl && titleEl.textContent !== info.title) {
          titleEl.textContent = info.title;
        }
      }
      return true;
    }
    return false;
  }

  function setBusy(busy, msg = "", pct = 0, progressMeta = null) {
    mState.busy = busy;
    if (els.statusStrip) {
      els.statusStrip.classList.toggle("is-empty", !busy && !msg);
    }
    if (els.cancelBtn) els.cancelBtn.classList.toggle("hidden", !busy);
    if (els.progressWrap) els.progressWrap.classList.toggle("hidden", !busy);
    if (els.statusText) els.statusText.textContent = msg;
    if (els.progressStage) els.progressStage.textContent = msg;
    if (els.progressFill && pct > 0) els.progressFill.style.width = `${Math.min(100, pct)}%`;
    if (els.planBtn) els.planBtn.disabled = busy;
    if (els.renderBtn) els.renderBtn.disabled = busy || !mState.activeProject;

    if (busy) {
      const targetId =
        progressMeta?.id ??
        mState.activeProgress?.id ??
        mState.activeProject?.id ??
        "__pending__";
      const next = {
        id: targetId,
        title:
          progressMeta?.title ??
          mState.activeProgress?.title ??
          mState.activeProject?.title ??
          "새 모션그래픽 기획 중...",
        business_id:
          progressMeta?.business_id !== undefined
            ? progressMeta.business_id
            : mState.activeProgress?.business_id ?? mState.activeProject?.business_id ?? null,
        pct: pct > 0 ? Math.min(100, pct) : mState.activeProgress?.pct ?? 10,
        stageText: msg || mState.activeProgress?.stageText || "진행 중...",
        shortText: msg || mState.activeProgress?.shortText || "진행 중...",
      };
      mState.activeProgress = next;
      reportTrayProgress?.("motion", next.pct, next.shortText);
      if (!updateSidebarProgressRow(next)) {
        renderSidebar();
      }
    } else {
      mState.activeProgress = null;
      reportTrayProgress?.("motion", null);
      renderSidebar();
    }
  }

  function scheduleAutoSave() {
    if (!mState.activeProject) return;
    if (mState.saveTimer) clearTimeout(mState.saveTimer);
    mState.saveTimer = setTimeout(async () => {
      mState.saveTimer = null;
      try {
        const saved = await invoke("save_motion_project", { project: mState.activeProject });
        upsertLocal(saved);
      } catch (_) {}
    }, 320);
  }

  function upsertLocal(proj) {
    if (!proj?.id) return;
    const norm = pure.normalizeMotionProject(proj);
    const idx = mState.projects.findIndex((p) => p.id === norm.id);
    if (idx >= 0) mState.projects[idx] = norm;
    else mState.projects.unshift(norm);
    mState.projects.sort((a, b) => (b.updated_at || 0) - (a.updated_at || 0));
    if (mState.activeProject?.id === norm.id) {
      mState.activeProject = norm;
    }
    renderSidebar();
  }

  function syncBusinessSelect() {
    if (!els.businessSelect) return;
    const prev = els.businessSelect.value;
    const list = getBusinesses?.() || [];
    els.businessSelect.innerHTML = '<option value="">업체 미선택 (일반)</option>';
    for (const b of list) {
      const opt = document.createElement("option");
      opt.value = b.id;
      opt.textContent = b.name;
      els.businessSelect.appendChild(opt);
    }
    if (prev && list.some((b) => b.id === prev)) els.businessSelect.value = prev;
  }

  const MOTION_LLM_STORAGE_KEY = "blogposter_motion_llm_v1";

  function loadMotionLlmPrefs() {
    try {
      const raw = JSON.parse(localStorage.getItem(MOTION_LLM_STORAGE_KEY) || "null");
      if (raw && typeof raw === "object") {
        return {
          provider: raw.provider === "kie" ? "kie" : "cli",
          company: String(raw.company || "anthropic"),
          model: String(raw.model || ""),
          customModel: String(raw.customModel || ""),
          effort: String(raw.effort || "auto"),
        };
      }
    } catch (_) {}
    return { provider: "cli", company: "anthropic", model: "", customModel: "", effort: "auto" };
  }

  function saveMotionLlmPrefs() {
    try {
      localStorage.setItem(MOTION_LLM_STORAGE_KEY, JSON.stringify(mState.llmPrefs));
    } catch (_) {}
  }

  function getSelectedMotionLlm() {
    const prov = mState.llmPrefs.provider === "kie" ? "kie" : "cli";
    if (prov === "kie") {
      const modelObj =
        mState.kieChatModels.find((m) => m.id === mState.llmPrefs.model) ||
        mState.kieChatModels.find((m) => m.company_id === mState.llmPrefs.company) ||
        mState.kieChatModels[0] ||
        null;
      const eff = String(mState.llmPrefs.effort || "auto");
      return {
        provider: "kie",
        model: modelObj?.id || "claude-opus-5-6",
        modelObj,
        effort: eff,
        effortParam: eff === "auto" ? null : eff,
      };
    }
    const rawModel =
      mState.llmPrefs.model === "__custom__"
        ? String(mState.llmPrefs.customModel || "").trim()
        : String(mState.llmPrefs.model || "").trim();
    return { provider: "cli", model: rawModel || null, modelObj: null, effort: "auto", effortParam: null };
  }

  function updateMotionLlmCostBadges() {
    const sel = getSelectedMotionLlm();
    const isKie = sel.provider === "kie";
    const hasKieKey = Boolean(bridge.isProviderConfigured?.("kie"));
    els.kieKeyBtn?.classList.toggle("hidden", !isKie || hasKieKey);

    if (els.llmPriceBadge) {
      const est = pure.estimateMotionLlmCost({
        provider: sel.provider,
        modelObj: sel.modelObj,
        mode: "generate",
        topic: els.topicInput?.value || "",
        durationSec: Number(els.durationSelect?.value) || 10,
        styleArchetype: mState.selectedArchetypeId,
        reasoningEffort: sel.effort,
      });
      els.llmPriceBadge.textContent = est.display;
      els.llmPriceBadge.classList.toggle("pill-ok", !isKie);
      els.llmPriceBadge.classList.toggle("pill-neutral", isKie);
      if (isKie && sel.modelObj) {
        els.llmPriceBadge.title = `${sel.modelObj.company_name} ${sel.modelObj.name} · 입력 ${sel.modelObj.input_credits_per_1m} / 출력 ${sel.modelObj.output_credits_per_1m} cr (1M토큰)`;
      } else {
        els.llmPriceBadge.title = "로컬 AI CLI 사용 (크레딧 차감 없음)";
      }
    }

    if (els.refinePriceBadge) {
      const showRefine = isKie && Boolean(mState.activeProject && isHtmlProject(mState.activeProject));
      els.refinePriceBadge.classList.toggle("hidden", !showRefine);
      if (showRefine) {
        const refEst = pure.estimateMotionLlmCost({
          provider: "kie",
          modelObj: sel.modelObj,
          mode: "refine",
          htmlLength: (mState.activeProject?.html_code || "").length,
          feedback: els.refineInput?.value || "",
          reasoningEffort: sel.effort,
        });
        els.refinePriceBadge.textContent = refEst.display;
      }
    }
  }

  function renderMotionLlmSelectors() {
    const prov = mState.llmPrefs.provider === "kie" ? "kie" : "cli";
    if (els.llmProviderSelect) els.llmProviderSelect.value = prov;

    if (prov === "kie") {
      const companies = pure.groupKieChatCompanies(mState.kieChatModels);
      if (!companies.some((c) => c.id === mState.llmPrefs.company)) {
        mState.llmPrefs.company = companies[0]?.id || "anthropic";
      }
      els.llmCompanySelect?.classList.remove("hidden");
      els.llmCustomInput?.classList.add("hidden");
      if (els.llmCompanySelect) {
        els.llmCompanySelect.innerHTML = "";
        for (const c of companies) {
          const opt = document.createElement("option");
          opt.value = c.id;
          opt.textContent = c.name;
          els.llmCompanySelect.appendChild(opt);
        }
        els.llmCompanySelect.value = mState.llmPrefs.company;
      }
      const activeComp = companies.find((c) => c.id === mState.llmPrefs.company) || companies[0];
      const models = activeComp?.models || [];
      if (!models.some((m) => m.id === mState.llmPrefs.model)) {
        mState.llmPrefs.model = models[0]?.id || "claude-opus-5-6";
      }
      if (els.llmModelSelect) {
        els.llmModelSelect.innerHTML = "";
        for (const m of models) {
          const opt = document.createElement("option");
          opt.value = m.id;
          opt.textContent = `${m.name}${m.badge ? ` (${m.badge})` : ""}`;
          els.llmModelSelect.appendChild(opt);
        }
        els.llmModelSelect.value = mState.llmPrefs.model;
      }
      const activeModelObj = models.find((m) => m.id === mState.llmPrefs.model) || models[0];
      const efforts = Array.isArray(activeModelObj?.reasoning_efforts) && activeModelObj.reasoning_efforts.length
        ? activeModelObj.reasoning_efforts
        : ["low", "high"];
      if (mState.llmPrefs.effort !== "auto" && !efforts.includes(mState.llmPrefs.effort)) {
        mState.llmPrefs.effort = "auto";
      }
      els.llmEffortSelect?.classList.remove("hidden");
      if (els.llmEffortSelect) {
        els.llmEffortSelect.innerHTML = "";
        for (const key of ["auto", ...efforts]) {
          const opt = document.createElement("option");
          opt.value = key;
          opt.textContent = pure.REASONING_EFFORT_OPTIONS[key] || `추론: ${key}`;
          els.llmEffortSelect.appendChild(opt);
        }
        els.llmEffortSelect.value = mState.llmPrefs.effort || "auto";
      }
    } else {
      els.llmCompanySelect?.classList.add("hidden");
      els.llmEffortSelect?.classList.add("hidden");
      const cliId = bridge.getActiveAiCliId?.() || "antigravity";
      const presets = bridge.getModelPresets?.() || [];
      const recommended = pure.pickRecommendedCliMotionModel(cliId, presets);
      if (!mState.llmPrefs.model || (!presets.some((p) => p.value === mState.llmPrefs.model) && mState.llmPrefs.model !== "__custom__")) {
        mState.llmPrefs.model = recommended || "";
      }
      if (els.llmModelSelect) {
        els.llmModelSelect.innerHTML = "";
        const defOpt = document.createElement("option");
        defOpt.value = "";
        defOpt.textContent = "CLI 기본값 (전역)";
        els.llmModelSelect.appendChild(defOpt);
        for (const p of presets) {
          const opt = document.createElement("option");
          opt.value = p.value;
          opt.textContent = p.label || p.value;
          els.llmModelSelect.appendChild(opt);
        }
        const customOpt = document.createElement("option");
        customOpt.value = "__custom__";
        customOpt.textContent = "직접 입력...";
        els.llmModelSelect.appendChild(customOpt);
        els.llmModelSelect.value = mState.llmPrefs.model;
      }
      const isCustom = mState.llmPrefs.model === "__custom__";
      els.llmCustomInput?.classList.toggle("hidden", !isCustom);
      if (els.llmCustomInput) els.llmCustomInput.value = mState.llmPrefs.customModel || "";
    }
    updateMotionLlmCostBadges();
  }

  function isHtmlProject(p) {
    return Boolean(p && (p.engine === "html" || (typeof p.html_code === "string" && p.html_code.trim())));
  }

  function renderArchetypeGrid() {
    if (!els.archetypeGrid) return;
    els.archetypeGrid.innerHTML = "";
    for (const arch of mState.archetypes) {
      const card = document.createElement("button");
      card.type = "button";
      card.className = `motion-tpl-card${arch.id === mState.selectedArchetypeId ? " active" : ""}`;
      card.innerHTML = `
        <div class="motion-tpl-card-head">
          <strong></strong>
          <span class="pill pill-neutral"></span>
        </div>
        <p class="hint"></p>
        <span class="motion-tpl-ref"></span>
      `;
      card.querySelector("strong").textContent = arch.name;
      card.querySelector(".pill").textContent = arch.badge;
      card.querySelector("p").textContent = arch.description;
      card.querySelector(".motion-tpl-ref").textContent = `권장 ${arch.recommended_aspect} · ${arch.default_duration}초 · ${arch.default_bpm} BPM`;
      card.onclick = () => {
        mState.selectedArchetypeId = arch.id;
        if (arch.id !== "auto") {
          if (els.aspectSelect) els.aspectSelect.value = arch.recommended_aspect;
          if (els.durationSelect) els.durationSelect.value = String(arch.default_duration);
          if (els.bpmSelect) els.bpmSelect.value = String(arch.default_bpm);
        }
        renderArchetypeGrid();
      };
      els.archetypeGrid.appendChild(card);
    }
  }

  function layoutPreviewIframe() {
    const p = mState.activeProject;
    if (!els.previewIframe || !els.iframeStage || !isHtmlProject(p)) return;
    const { width: nw, height: nh } = pure.aspectToNativeSize(p.aspect_ratio || "9:16");
    const rect = els.iframeStage.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const scale = Math.min(rect.width / nw, rect.height / nh);
    els.previewIframe.style.width = `${nw}px`;
    els.previewIframe.style.height = `${nh}px`;
    els.previewIframe.style.transform = `scale(${scale.toFixed(5)})`;
    els.previewIframe.style.left = `${((rect.width - nw * scale) / 2).toFixed(1)}px`;
    els.previewIframe.style.top = `${((rect.height - nh * scale) / 2).toFixed(1)}px`;
  }

  function callIframeSeek(t) {
    try {
      const win = els.previewIframe?.contentWindow;
      if (win && typeof win.seek === "function") {
        win.seek(t);
      }
    } catch (_) {}
  }

  async function mountHtmlPreviewIframe(forceReload = false) {
    const p = mState.activeProject;
    if (!els.previewIframe || !isHtmlProject(p)) return;
    const assetsMap = {};
    const slotKeyParts = [];
    for (const slot of Array.isArray(p.needed_images) ? p.needed_images : []) {
      if (slot?.id && slot.assigned_path) {
        const dataUrl = await resolveThumb(slot.assigned_path);
        if (dataUrl) {
          assetsMap[slot.id] = dataUrl;
          slotKeyParts.push(`${slot.id}:${slot.assigned_path}`);
        }
      }
    }
    if (!Object.keys(assetsMap).length && p.hero_image_path) {
      const dataUrl = await resolveThumb(p.hero_image_path);
      if (dataUrl) {
        assetsMap.IMG_1 = dataUrl;
        slotKeyParts.push(`IMG_1:${p.hero_image_path}`);
      }
    }
    const key = `${p.id}|${p.aspect_ratio}|${p.html_code.length}|${slotKeyParts.join(",")}|${p.updated_at || 0}`;
    if (!forceReload && mState.loadedIframeKey === key) {
      layoutPreviewIframe();
      callIframeSeek(mState.curTime);
      return;
    }
    mState.loadedIframeKey = key;
    mState.iframeReady = false;
    const injected = pure.injectHtmlAssets(p.html_code, assetsMap);
    els.previewIframe.onload = () => {
      mState.iframeReady = true;
      layoutPreviewIframe();
      callIframeSeek(mState.curTime);
    };
    els.previewIframe.srcdoc = injected;
    layoutPreviewIframe();
  }

  function renderHtmlInspector() {
    const p = mState.activeProject;
    if (!p || !isHtmlProject(p)) return;
    const archMeta = mState.archetypes.find((a) => a.id === p.style_archetype);
    if (els.conceptText) {
      els.conceptText.textContent = p.concept || p.ai_rationale || "단일 HTML 결정론적 모션그래픽";
    }
    if (els.htmlBadges) {
      els.htmlBadges.innerHTML = "";
      const items = [
        archMeta?.name || p.style_archetype || "HTML",
        `${p.bpm || 120} BPM`,
        `${p.aspect_ratio} · ${p.duration_sec}s`,
      ];
      for (const txt of items) {
        const sp = document.createElement("span");
        sp.className = "pill pill-neutral";
        sp.textContent = txt;
        els.htmlBadges.appendChild(sp);
      }
    }
    if (els.beatList) {
      els.beatList.innerHTML = "";
      const beats = Array.isArray(p.beat_storyboard) ? p.beat_storyboard : [];
      if (!beats.length) {
        els.beatList.innerHTML = '<div class="hint">등록된 비트 스토리보드가 없습니다.</div>';
      } else {
        for (const b of beats) {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "motion-beat-row";
          btn.innerHTML = `<span class="motion-beat-time"></span><span class="motion-beat-main"></span><span class="motion-beat-sub"></span>`;
          btn.querySelector(".motion-beat-time").textContent = b.time_range || "0.0s";
          btn.querySelector(".motion-beat-main").textContent = b.on_screen || "";
          btn.querySelector(".motion-beat-sub").textContent = [b.motion, b.purpose].filter(Boolean).join(" · ");
          btn.onclick = () => {
            stopPreviewLoop();
            mState.previewMode = "live";
            mState.curTime = Math.min(getProjectTotalDuration(p), pure.parseBeatStartSec(b.time_range));
            syncStudioUi();
          };
          els.beatList.appendChild(btn);
        }
      }
    }
    if (els.revisionHistory) {
      const hist = Array.isArray(p.revision_history) ? p.revision_history : [];
      els.revisionHistory.classList.toggle("hidden", !hist.length);
      els.revisionHistory.innerHTML = "";
      for (const h of hist.slice(-5).reverse()) {
        const chip = document.createElement("span");
        chip.className = "pill pill-neutral";
        chip.textContent = `수정: ${String(h).slice(0, 26)}`;
        els.revisionHistory.appendChild(chip);
      }
    }
    if (els.htmlEditor && document.activeElement !== els.htmlEditor) {
      els.htmlEditor.value = p.html_code || "";
    }
    if (els.renderQuality) {
      const val = `${p.render_fps === 60 ? 60 : 30}_${p.motion_blur_subframes >= 3 ? 3 : 1}`;
      if ([...els.renderQuality.options].some((o) => o.value === val)) {
        els.renderQuality.value = val;
      }
    }
  }

  function renderTemplateGallery() {
    if (els.templateGrid) {
      els.templateGrid.innerHTML = "";
      for (const tpl of mState.templates) {
        const card = document.createElement("button");
        card.type = "button";
        card.className = `motion-tpl-card${tpl.id === mState.selectedTemplateId ? " active" : ""}`;
        card.innerHTML = `
          <div class="motion-tpl-card-head">
            <strong></strong>
            <span class="pill pill-neutral"></span>
          </div>
          <p class="hint"></p>
          <span class="motion-tpl-ref"></span>
        `;
        card.querySelector("strong").textContent = tpl.name;
        card.querySelector(".pill").textContent = tpl.badge;
        card.querySelector("p").textContent = tpl.description;
        card.querySelector(".motion-tpl-ref").textContent = `가이드 ${tpl.ref_code} · 기본 ${tpl.default_duration}초`;
        card.onclick = () => {
          mState.selectedTemplateId = tpl.id;
          if (els.durationSelect) els.durationSelect.value = String(tpl.default_duration || 6);
          renderTemplateGallery();
        };
        els.templateGrid.appendChild(card);
      }
    }
    if (els.edTemplate) {
      els.edTemplate.innerHTML = "";
      for (const tpl of mState.templates) {
        const opt = document.createElement("option");
        opt.value = tpl.id;
        opt.textContent = `${tpl.name} (${tpl.ref_code})`;
        els.edTemplate.appendChild(opt);
      }
    }
  }

  const MOTION_VIDEO_PLATFORMS = [
    { id: "youtube", label: "유튜브 (Shorts)" },
    { id: "tiktok", label: "틱톡" },
    { id: "instagram", label: "인스타그램 (릴스)" },
    { id: "threads", label: "쓰레드" },
    { id: "naver_tv", label: "네이버TV" },
  ];

  const motionPublishBoard = bridge.createBlogStylePublishBoard
    ? bridge.createBlogStylePublishBoard({
        containerEl: els.uploadTargetsList,
        profilePillEl: els.activeProfilePill,
        checkAllBtnEl: els.checkAllLoginBtn,
        countBadgeEl: els.selectedBadge,
        platforms: MOTION_VIDEO_PLATFORMS,
        channel: "motion",
        getBusinessId: () => mState.activeProject?.business_id || els.businessSelect?.value || null,
        defaultPrimaryPlatform: "youtube",
      })
    : null;

  let motionPublishBusy = false;

  function renderMotionPublishUi() {
    const p = mState.activeProject;
    if (!p) return;
    if (els.captionInput && document.activeElement !== els.captionInput) {
      els.captionInput.value = p.caption || p.headline || "";
    }
    if (els.hashtagsInput && document.activeElement !== els.hashtagsInput) {
      els.hashtagsInput.value = (p.hashtags || []).join(", ");
    }
    motionPublishBoard?.render();

    if (els.uploadHistory) {
      const uploads = Array.isArray(p.uploads) ? p.uploads : [];
      if (!uploads.length) {
        els.uploadHistory.classList.add("hidden");
        els.uploadHistory.innerHTML = "";
      } else {
        els.uploadHistory.classList.remove("hidden");
        els.uploadHistory.innerHTML = "";
        for (const u of uploads.slice(-8).reverse()) {
          const meta = MOTION_VIDEO_PLATFORMS.find((x) => x.id === u.platform);
          const profTag = u.profile_id ? ` · ${u.profile_id}` : "";
          const chip = document.createElement("span");
          chip.className = "pill pill-ok";
          chip.textContent = `${meta?.label || u.platform}${profTag} 업로드됨 (${formatShortTimestamp ? formatShortTimestamp(u.uploaded_at) : ""})`;
          els.uploadHistory.appendChild(chip);
        }
      }
    }
  }

  async function publishActiveMotionToTargets() {
    if (motionPublishBusy || !mState.activeProject) return;
    const targets = motionPublishBoard?.getSelectedTargets() || [];
    if (!targets.length) {
      showToast("업로드할 영상 플랫폼(유튜브·틱톡·인스타·쓰레드·네이버TV)을 1개 이상 체크해 주세요.");
      return;
    }
    if (!mState.activeProject.rendered_video_path) {
      showToast("렌더된 MP4 영상이 없습니다. 먼저 2단계에서 리모션 MP4 렌더링을 실행해 주세요.");
      return;
    }
    flushPendingAutoSave();
    motionPublishBusy = true;
    if (els.publishBtn) els.publishBtn.disabled = true;
    if (els.uploadProgressRow) els.uploadProgressRow.classList.remove("hidden");
    if (els.uploadStatusText) els.uploadStatusText.textContent = "업로드 준비 중...";
    if (els.uploadResultsList) {
      els.uploadResultsList.classList.add("hidden");
      els.uploadResultsList.innerHTML = "";
    }
    try {
      const captionRaw = String(els.captionInput?.value || "").trim();
      const tagTokens = String(els.hashtagsInput?.value || "")
        .split(/[\s,]+/)
        .map((t) => t.replace(/^#/, "").trim())
        .filter(Boolean);
      const captionOverride = tagTokens.length
        ? `${captionRaw}\n\n${tagTokens.map((t) => `#${t}`).join(" ")}`.trim()
        : captionRaw || null;
      const res = await invoke("publish_motion_video", {
        projectId: mState.activeProject.id,
        targets,
        businessId: mState.activeProject.business_id || els.businessSelect?.value || null,
        titleOverride: mState.activeProject.title || null,
        captionOverride,
      });
      if (res?.project) {
        mState.activeProject = pure.normalizeMotionProject(res.project);
        const idx = mState.projects.findIndex((x) => x.id === res.project.id);
        if (idx >= 0) mState.projects[idx] = mState.activeProject;
        renderSidebar();
      }
      if (els.uploadResultsList && Array.isArray(res?.outcomes)) {
        els.uploadResultsList.classList.remove("hidden");
        els.uploadResultsList.innerHTML = "";
        for (const o of res.outcomes) {
          const item = document.createElement("div");
          item.className = `pill ${o.success ? "pill-ok" : "pill-err"}`;
          item.textContent = `${o.platform}${o.profile_id ? ` (${o.profile_id})` : ""}: ${o.success ? "업로드 완료" : o.error_message || "실패"}`;
          els.uploadResultsList.appendChild(item);
        }
      }
      renderMotionPublishUi();
      showToast(`${res?.success_count || 0}개 플랫폼에 업로드를 완료했습니다.`);
    } catch (err) {
      presentParsedError(err, "모션그래픽 영상 업로드 실패");
    } finally {
      motionPublishBusy = false;
      if (els.publishBtn) els.publishBtn.disabled = false;
    }
  }

  function setStep(step) {
    const hasProj = Boolean(mState.activeProject);
    const nextStep = !hasProj
      ? "setup"
      : step === "studio" || step === "publish"
        ? step
        : "setup";
    mState.activeStep = nextStep;
    els.stepTabSetup?.classList.toggle("active", nextStep === "setup");
    els.stepTabStudio?.classList.toggle("active", nextStep === "studio");
    els.stepTabPublish?.classList.toggle("active", nextStep === "publish");
    els.stepTabSetup?.setAttribute("aria-selected", String(nextStep === "setup"));
    els.stepTabStudio?.setAttribute("aria-selected", String(nextStep === "studio"));
    els.stepTabPublish?.setAttribute("aria-selected", String(nextStep === "publish"));
    if (els.stepTabStudio) els.stepTabStudio.disabled = !hasProj;
    if (els.stepTabPublish) els.stepTabPublish.disabled = !hasProj;
    if (els.stepStudioBadge) {
      els.stepStudioBadge.classList.toggle("hidden", !hasProj);
      els.stepStudioBadge.textContent = mState.activeProject?.rendered_video_path ? "렌더됨" : "편집";
    }
    if (els.stepPublishBadge) {
      const upCnt = Array.isArray(mState.activeProject?.uploads) ? mState.activeProject.uploads.length : 0;
      els.stepPublishBadge.classList.toggle("hidden", !hasProj || upCnt === 0);
      els.stepPublishBadge.textContent = `${upCnt}곳`;
    }
    els.stepSetup?.classList.toggle("hidden", nextStep !== "setup");
    els.stepStudio?.classList.toggle("hidden", !hasProj || nextStep !== "studio");
    els.stepPublish?.classList.toggle("hidden", !hasProj || nextStep !== "publish");
    if (nextStep === "studio") {
      syncStudioUi();
    } else if (nextStep === "publish") {
      stopPreviewLoop();
      renderMotionPublishUi();
    } else {
      stopPreviewLoop();
    }
  }

  function syncMotionBrowserProfileUi() {
    renderMotionPublishUi();
  }

  function selectProject(id) {
    const found = mState.projects.find((p) => p.id === id);
    if (!found) return;
    flushPendingAutoSave();
    stopPreviewLoop();
    clearTimeout(mState.confirmDeleteTimer);
    mState.confirmDeleteId = null;
    mState.activeProject = pure.normalizeMotionProject(JSON.parse(JSON.stringify(found)));
    mState.activeSceneIndex = 0;
    mState.curTime = 0;
    mState.previewMode = "live";

    if (els.topicInput) els.topicInput.value = found.topic || "";
    if (els.businessSelect) els.businessSelect.value = found.business_id || "";
    if (els.aspectSelect && found.aspect_ratio) els.aspectSelect.value = found.aspect_ratio;
    if (els.durationSelect && found.duration_sec) {
      const durStr = String(found.duration_sec);
      if ([...els.durationSelect.options].some((o) => o.value === durStr)) {
        els.durationSelect.value = durStr;
      }
    }
    if (els.imgProviderSelect && found.image_provider) {
      const prevProv = els.imgProviderSelect.value;
      if ([...els.imgProviderSelect.options].some((o) => o.value === found.image_provider)) {
        els.imgProviderSelect.value = found.image_provider;
        if (prevProv !== found.image_provider || found.image_model) {
          void loadMotionImageModels(found.image_provider, found.image_model || null);
        }
      }
    }
    renderSetupAssets();
    syncMotionBrowserProfileUi();
    setStep("studio");
    renderSidebar();
  }

  function startNewProject() {
    flushPendingAutoSave();
    stopPreviewLoop();
    clearTimeout(mState.confirmDeleteTimer);
    mState.confirmDeleteId = null;
    mState.activeProject = null;
    mState.activeSceneIndex = 0;
    mState.curTime = 0;
    mState.previewMode = "live";
    setStep("setup");
    renderSidebar();
    els.topicInput?.focus();
  }

  function renderSidebar() {
    if (!els.projectsList) return;
    const query = (els.searchInput?.value || "").trim();
    const filtered = pure.filterMotionProjects(mState.projects, query, {
      getTemplateName,
      getBusinessName,
    });
    const savedIdSet = new Set(mState.projects.map((p) => p.id));
    const pending =
      mState.activeProgress && !savedIdSet.has(mState.activeProgress.id)
        ? mState.activeProgress
        : null;

    if (els.projectsCount) {
      els.projectsCount.textContent = String(mState.projects.length + (pending ? 1 : 0));
    }
    els.projectsList.innerHTML = "";
    if (!filtered.length && !pending) {
      renderSidebarEmptyState?.(
        els.projectsList,
        query
          ? "검색어와 일치하는 모션그래픽이 없습니다."
          : "아직 제작한 모션그래픽이 없습니다.\n주제를 입력해 리모션 모션그래픽을 만들어 보세요."
      );
      return;
    }

    if (pending) {
      const bizName = getBusinessName(pending.business_id);
      const pendingTags = [{ text: "생성 중", variant: "mode" }];
      if (bizName) pendingTags.push({ text: bizName, variant: "biz", title: `업체: ${bizName}` });
      els.projectsList.appendChild(
        createSidebarTaskItem({
          title: pending.title || "새 모션그래픽 기획 중...",
          active: true,
          dataset: { motionId: pending.id },
          tags: pendingTags,
          meta: "AI 모션 기획 중",
          progress: pending,
          onSelect: () => {},
        })
      );
    }

    for (const p of filtered) {
      const { title, tags, meta } = pure.buildMotionSidebarItemData(p, {
        templates: mState.templates,
        businessName: getBusinessName(p.business_id),
      });
      const item = createSidebarTaskItem({
        title,
        active: mState.activeProject?.id === p.id,
        dataset: { motionId: p.id },
        tags,
        meta,
        bottomRight: p.updated_at ? formatShortTimestamp?.(p.updated_at) || "" : "",
        progress: mState.activeProgress?.id === p.id ? mState.activeProgress : null,
        onSelect: () => selectProject(p.id),
        deleteConfig: {
          isConfirming: mState.confirmDeleteId === p.id,
          disabled: mState.busy,
          title: "모션그래픽 삭제",
          ariaLabel: `${title} 삭제`,
          onRequestConfirm: () => {
            mState.confirmDeleteId = p.id;
            clearTimeout(mState.confirmDeleteTimer);
            mState.confirmDeleteTimer = setTimeout(() => {
              mState.confirmDeleteId = null;
              renderSidebar();
            }, 3000);
            renderSidebar();
          },
          onConfirmDelete: async () => {
            clearTimeout(mState.confirmDeleteTimer);
            mState.confirmDeleteId = null;
            try {
              const list = await invoke("delete_motion_project", { id: p.id });
              mState.projects = Array.isArray(list) ? list.map(pure.normalizeMotionProject) : [];
              if (mState.activeProject?.id === p.id) {
                mState.activeProject = null;
                setStep("setup");
              }
              renderSidebar();
              showToast("모션그래픽을 삭제했습니다.");
            } catch (err) {
              presentParsedError(err, "모션그래픽 삭제 실패");
            }
          },
        },
      });
      els.projectsList.appendChild(item);
    }
  }

  async function resolveThumb(filePath) {
    if (!filePath) return "";
    if (mState.thumbCache.has(filePath)) return mState.thumbCache.get(filePath);
    try {
      const url = await invoke("read_image_thumbnail", { path: filePath });
      if (url) mState.thumbCache.set(filePath, url);
      return url || "";
    } catch (_) {
      return "";
    }
  }

  function renderScenePreviewHtml(p, sc, t, scDur, heroSrc) {
    const esc = (s) => String(s || "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    const tplId = sc.effect_type || p.template_id || "hero_reveal";
    const scProg = scDur > 0 ? Math.max(0, Math.min(1, t / scDur)) : 0;
    const primary = sc.primary_color || p.primary_color || "#1E293B";
    const secondary = sc.secondary_color || p.secondary_color || "#0F172A";
    const accent = sc.accent_color || p.accent_color || "#F59E0B";
    const textCol = sc.text_color || p.text_color || "#FFFFFF";
    const headline = sc.headline ?? p.headline;
    const subheadline = sc.subheadline ?? p.subheadline;
    const eyebrow = sc.eyebrow ?? p.eyebrow;
    const ctaText = sc.cta_text ?? p.cta_text;
    const beatWords = Array.isArray(sc.beat_words) && sc.beat_words.length ? sc.beat_words : p.beat_words;
    const callouts = Array.isArray(sc.callouts) && sc.callouts.length ? sc.callouts : p.callouts;
    const items = Array.isArray(sc.items) && sc.items.length ? sc.items : p.items;
    const origPrice = sc.original_price || p.original_price;
    const salePrice = sc.sale_price || p.sale_price;
    const discountBadge = sc.discount_badge || p.discount_badge;
    const marqueeText = sc.marquee_text || p.marquee_text;
    const statValue = sc.stat_value || p.stat_value || "98%";
    const statLabel = sc.stat_label || p.stat_label || eyebrow || "METRIC";
    const bgFx = sc.bg_fx || p.bg_fx || "auto";
    const overlayFx = Array.isArray(sc.overlay_fx) && sc.overlay_fx.length ? sc.overlay_fx : (Array.isArray(p.overlay_fx) ? p.overlay_fx : []);
    const cam = sc.camera_motion || p.camera_motion || "none";

    // Background layer style
    let bgStyle = `background:radial-gradient(circle at 50% 42%,${primary},${secondary} 80%)`;
    if (bgFx === "aurora_mesh") {
      bgStyle = `background:radial-gradient(60% 60% at ${(30 + Math.sin(t * 1.1) * 18).toFixed(0)}% ${(30 + Math.cos(t * 0.9) * 15).toFixed(0)}%,${accent}55,transparent 65%),linear-gradient(150deg,${secondary},${primary})`;
    } else if (bgFx === "cyber_grid") {
      bgStyle = `background-color:${secondary};background-image:linear-gradient(${accent}33 1px,transparent 1px),linear-gradient(90deg,${accent}33 1px,transparent 1px);background-size:22px 22px;background-position:0 ${(t * 24).toFixed(0)}px`;
    } else if (bgFx === "halftone_pop") {
      bgStyle = `background-color:${primary};background-image:radial-gradient(${accent}44 2px,transparent 2px);background-size:14px 14px`;
    } else if (bgFx === "diagonal_stripes") {
      bgStyle = `background:repeating-linear-gradient(-45deg,${primary} 0px,${primary} 16px,${secondary} 16px,${secondary} 32px)`;
    } else if (bgFx === "minimal_editorial") {
      bgStyle = `background-color:${primary};background-image:linear-gradient(${textCol}12 1px,transparent 1px),linear-gradient(90deg,${textCol}12 1px,transparent 1px);background-size:32px 32px`;
    }

    // Camera motion transform
    let camTf = "";
    if (cam === "push_in") camTf = `scale(${(1 + scProg * 0.08).toFixed(3)})`;
    else if (cam === "pull_out") camTf = `scale(${(1.1 - scProg * 0.08).toFixed(3)})`;
    else if (cam === "pan_left") camTf = `scale(1.08) translateX(${(10 - scProg * 20).toFixed(1)}px)`;
    else if (cam === "pan_right") camTf = `scale(1.08) translateX(${(-10 + scProg * 20).toFixed(1)}px)`;
    else if (cam === "handheld") camTf = `scale(1.04) translate(${(Math.sin(t * 5) * 3).toFixed(1)}px,${(Math.cos(t * 4.3) * 2).toFixed(1)}px)`;
    else if (cam === "tilt_3d") camTf = `perspective(500px) scale(1.05) rotateY(${(-4 + scProg * 8).toFixed(1)}deg)`;
    else if (cam === "beat_zoom") camTf = `scale(${(1 + (1 - ((t * 2) % 1)) * 0.05).toFixed(3)})`;

    const mediaHtml = heroSrc
      ? `<img src="${heroSrc}" class="mpv-hero-img" alt="" />`
      : `<div class="mpv-hero-placeholder" style="--mpv-acc:${accent}">${esc(p.brand_name || "MOTION")}</div>`;
    const washHtml = heroSrc ? `<img src="${heroSrc}" class="mpv-backdrop-wash" alt="" />` : "";
    const topBarHtml = `<div class="mpv-top-bar" style="color:${textCol}"><span>${esc((p.brand_name || "MOTION").toUpperCase())}</span>${eyebrow ? `<span class="mpv-eyebrow" style="background:${accent};color:#0F172A">${esc(eyebrow)}</span>` : ""}</div>`;

    let innerHtml = "";
    if (tplId === "shorts_beat") {
      const words = Array.isArray(beatWords) && beatWords.length ? beatWords : ["오늘", "기분", "리프레시"];
      const dropSec = words.length * 0.5;
      if (t < dropSec) {
        const idx = Math.min(words.length - 1, Math.floor(t / 0.5));
        const bg = [secondary, primary, accent][idx % 3];
        const fg = idx % 3 === 2 ? "#0F172A" : textCol;
        innerHtml = `<div class="mpv-fill" style="background:${bg};color:${fg}">
          <div class="mpv-top-bar" style="color:${fg};border-color:${fg}33"><span>${esc((p.brand_name || "BEAT").toUpperCase())}</span><span>0${idx + 1} / 0${words.length}</span></div>
          <div class="mpv-beat-word">${esc(words[idx])}</div>
          <div style="width:100%;display:flex;gap:4px">${words.map((_, i) => `<i style="flex:1;height:4px;border-radius:999px;background:${i <= idx ? fg : `${fg}33`}"></i>`).join("")}</div>
        </div>`;
      } else {
        innerHtml = `<div class="mpv-fill" style="color:${textCol}">
          ${washHtml}${topBarHtml}
          <div class="mpv-media-box">${mediaHtml}</div>
          <div style="width:100%;display:flex;flex-direction:column;gap:5px">
            <div class="mpv-headline">${esc(headline)}</div>
            <div class="mpv-sub">${esc(subheadline)}</div>
            ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)}</div>` : ""}
          </div>
        </div>`;
      }
    } else if (tplId === "discount_promo") {
      const strikeOn = t >= 0.7 ? "is-on" : "";
      const saleOn = t >= 1.1 ? "is-on" : "";
      innerHtml = `<div class="mpv-fill" style="color:${textCol};padding-top:34px;padding-bottom:38px">
        ${washHtml}
        <div class="mpv-marquee" style="background:${accent};color:#0F172A">${esc(marqueeText || "SPECIAL PROMOTION")}</div>
        <div class="mpv-marquee mpv-marquee-bottom" style="color:${accent};border-color:${accent}">${esc(`${discountBadge || "LIMITED OFFER"} ✦ ${p.brand_name || "SPECIAL"}`)}</div>
        <div class="mpv-media-box mpv-media-sm">${mediaHtml}${discountBadge ? `<span class="mpv-badge-star">${esc(discountBadge)}</span>` : ""}</div>
        <div style="width:100%;display:flex;flex-direction:column;gap:4px;align-items:center">
          <div class="mpv-headline">${esc(headline)}</div>
          <div class="mpv-prices">
            ${origPrice ? `<span class="mpv-orig ${strikeOn}">${esc(origPrice)}</span>` : ""}
            ${salePrice ? `<span class="mpv-sale ${saleOn}" style="color:${accent}">${esc(salePrice)}</span>` : ""}
          </div>
          ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)}</div>` : ""}
        </div>
      </div>`;
    } else if (tplId === "feature_callout") {
      const cList = (Array.isArray(callouts) ? callouts : []).slice(0, 3);
      const dots = cList
        .map((c, i) =>
          t >= 0.3 + i * 0.35
            ? `<div class="mpv-callout-chip" style="left:${Math.max(8, Math.min(68, c.x_pct || 30))}%;top:${Math.max(20, Math.min(78, c.y_pct || 45))}%;border-color:${accent}">
                <strong style="color:${accent}">${esc(c.label)}</strong><span>${esc(c.detail)}</span>
              </div>`
            : ""
        )
        .join("");
      innerHtml = `<div class="mpv-fill" style="color:${textCol}">
        ${washHtml}
        <div>
          <div class="mpv-eyebrow-text" style="color:${accent}">${esc(eyebrow)}</div>
          <div class="mpv-headline">${esc(headline)}</div>
        </div>
        <div class="mpv-media-box">${mediaHtml}</div>${dots}
        <div class="mpv-sub">${esc(ctaText || subheadline || p.brand_name)}</div>
      </div>`;
    } else if (tplId === "product_carousel") {
      const cItems = Array.isArray(items) && items.length ? items : [{ name: headline, tag: "BEST", price: "", bg_color: primary }];
      const idx = Math.min(cItems.length - 1, Math.floor(scProg * cItems.length));
      const active = cItems[idx];
      innerHtml = `<div class="mpv-fill" style="background:radial-gradient(circle at 50% 44%,${active.bg_color || primary},#0B0D14 82%);color:${textCol}">
        <div class="mpv-big-num">${String(idx + 1).padStart(2, "0")}</div>
        <div class="mpv-dots">${cItems.map((_, i) => `<i style="${i === idx ? `background:${accent};width:18px` : ""}"></i>`).join("")}</div>
        <div class="mpv-media-box" style="margin-top:24px">${mediaHtml}</div>
        <div style="width:100%;padding:8px 10px;border-radius:12px;background:rgba(11,13,20,0.72);border:1px solid ${accent}66">
          ${active.tag ? `<div class="mpv-eyebrow" style="background:${accent};color:#0F172A">${esc(active.tag)}</div>` : ""}
          <div class="mpv-headline">${esc(active.name || headline)}</div>
          ${active.price ? `<div class="mpv-sale is-on" style="color:${accent}">${esc(active.price)}</div>` : ""}
        </div>
      </div>`;
    } else if (tplId === "kinetic_story") {
      const tags = (Array.isArray(beatWords) ? beatWords : []).slice(0, 3);
      innerHtml = `<div class="mpv-fill" style="color:${textCol};justify-content:center">
        ${washHtml}
        <div class="mpv-glass-card" style="border-color:${accent}66">
          ${topBarHtml}
          <div>
            <div class="mpv-headline mpv-highlight" style="--mpv-acc:${accent}">${esc(headline)}</div>
            <div class="mpv-sub" style="margin-top:8px">${esc(subheadline)}</div>
          </div>
          <div style="width:100%;display:flex;flex-direction:column;gap:8px">
            <div class="mpv-tag-row">${tags.map((tg) => `<span style="border-color:${accent}88">${esc(tg)}</span>`).join("")}</div>
            ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)} →</div>` : ""}
          </div>
        </div>
      </div>`;
    } else if (tplId === "split_showcase") {
      innerHtml = `<div class="mpv-split" style="color:${textCol}">
        <div class="mpv-split-media">${heroSrc ? `<img src="${heroSrc}" alt="" />` : `<div class="mpv-hero-placeholder" style="--mpv-acc:${accent}">${esc(p.brand_name || "SPLIT")}</div>`}</div>
        <div class="mpv-split-copy" style="background:linear-gradient(160deg,${secondary},${primary})">
          ${eyebrow ? `<div class="mpv-eyebrow" style="background:${accent};color:#0F172A">${esc(eyebrow)}</div>` : ""}
          <div class="mpv-headline">${esc(headline)}</div>
          <div class="mpv-sub">${esc(subheadline)}</div>
          ${ctaText ? `<div class="mpv-cta-arrow" style="color:${accent}">→ ${esc(ctaText)}</div>` : ""}
        </div>
      </div>`;
    } else if (tplId === "stat_counter") {
      innerHtml = `<div class="mpv-fill" style="color:${textCol}">
        ${washHtml}
        <div style="width:100%">${topBarHtml}<div class="mpv-headline" style="margin-top:6px">${esc(headline)}</div></div>
        <div class="mpv-stat-ring" style="border-color:${accent}">
          <span class="mpv-stat-val" style="color:${accent}">${esc(statValue)}</span>
          <span class="mpv-stat-lbl">${esc(statLabel)}</span>
        </div>
        <div style="width:100%;display:flex;flex-direction:column;gap:8px;align-items:center">
          <div class="mpv-stat-bars" style="width:94%">
            <i><b style="width:${(72 * Math.min(1, scProg * 2)).toFixed(0)}%;background:${textCol}"></b></i>
            <i><b style="width:${(94 * Math.min(1, scProg * 2)).toFixed(0)}%;background:${accent}"></b></i>
            <i><b style="width:${(81 * Math.min(1, scProg * 2)).toFixed(0)}%;background:${textCol}"></b></i>
          </div>
          ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)}</div>` : ""}
        </div>
      </div>`;
    } else if (tplId === "magazine_editorial") {
      innerHtml = `<div class="mpv-fill" style="padding:0;color:${heroSrc ? "#FFFFFF" : textCol}">
        ${heroSrc ? `<img src="${heroSrc}" style="position:absolute;inset:0;width:100%;height:100%;object-fit:cover;opacity:0.82" alt="" />` : `<div style="position:absolute;left:50%;top:42%;transform:translate(-50%,-50%);font-size:120px;font-weight:900;color:${accent};opacity:0.16">${esc((p.brand_name || "M").slice(0, 2).toUpperCase())}</div>`}
        <div class="mpv-mag-frame"></div>
        <div class="mpv-mag-head"><span>${esc((p.brand_name || "ISSUE").toUpperCase())}</span><span>${esc(eyebrow || "ED.01")}</span></div>
        <div class="mpv-mag-foot">
          <div class="mpv-headline" style="font-size:24px">${esc(headline)}</div>
          ${subheadline ? `<div class="mpv-sub">${esc(subheadline)}</div>` : ""}
          <div class="mpv-cta-arrow" style="color:${accent};margin-top:6px">— ${esc(ctaText || "READ MORE")}</div>
        </div>
      </div>`;
    } else if (tplId === "polaroid_collage") {
      const cards = Array.isArray(items) && items.length >= 2 ? items.slice(0, 3) : [
        { name: beatWords[0] || "CUT 01", bg_color: primary },
        { name: beatWords[1] || "CUT 02", bg_color: accent },
        { name: beatWords[2] || "CUT 03", bg_color: secondary },
      ];
      innerHtml = `<div class="mpv-fill" style="color:${textCol}">
        ${washHtml}${topBarHtml}
        <div class="mpv-collage-wrap" style="flex:1">
          ${cards.map((c, i) => `<div class="mpv-polaroid" style="width:52%;left:${i === 0 ? 4 : i === 1 ? 42 : 22}%;top:${i === 0 ? 2 : i === 1 ? 18 : 38}%;transform:rotate(${i === 0 ? -9 : i === 1 ? 8 : -2}deg)">
            <div class="mpv-polaroid-img" style="aspect-ratio:4/3">${heroSrc ? `<img src="${heroSrc}" alt="" />` : `<div style="width:100%;height:100%;background:${c.bg_color || accent}"></div>`}</div>
            <div>${esc(c.name)}</div>
          </div>`).join("")}
        </div>
        <div style="width:100%;padding:8px 10px;border-radius:12px;background:rgba(15,23,42,0.82);border:1px solid ${accent}88">
          <div class="mpv-headline" style="font-size:16px">${esc(headline)}</div>
        </div>
      </div>`;
    } else if (tplId === "kinetic_marquee") {
      const seedRows = [beatWords[0] || headline || "MOTION", beatWords[1] || p.brand_name || "STUDIO", beatWords[2] || "CREATIVE", headline || "DROP"];
      const rows = Array.from({ length: 9 }, (_, i) => seedRows[i % seedRows.length]);
      innerHtml = `<div class="mpv-fill" style="color:${textCol};justify-content:center">
        <div class="mpv-marquee-wall">
          ${rows.map((r, i) => `<div class="mpv-marquee-row ${i % 2 === 1 ? "is-outline" : ""}" style="color:${i % 3 === 0 ? accent : textCol};transform:translateX(${((i % 2 === 0 ? -1 : 1) * ((t * 28) % 80)).toFixed(1)}px)">${esc(`${r} · `.repeat(6))}</div>`).join("")}
        </div>
        <div class="mpv-glass-card" style="position:relative;min-height:auto;border-color:${accent};width:86%;padding:14px">
          ${eyebrow ? `<div class="mpv-eyebrow-text" style="color:${accent}">${esc(eyebrow)}</div>` : ""}
          <div class="mpv-headline" style="font-size:18px">${esc(headline)}</div>
          ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)}</div>` : ""}
        </div>
      </div>`;
    } else if (tplId === "spotlight_quote") {
      const chips = (Array.isArray(beatWords) ? beatWords : ["추천", "만족"]).slice(0, 3);
      innerHtml = `<div class="mpv-fill" style="color:${textCol};justify-content:center">
        ${washHtml}
        <div class="mpv-spot-card" style="border-color:${accent}">
          ${topBarHtml}
          <div>
            <div class="mpv-spot-quote" style="color:${accent}">“</div>
            <div class="mpv-headline" style="font-size:16px;color:#FFFFFF">${esc(headline)}</div>
            ${subheadline ? `<div class="mpv-sub" style="color:${accent};margin-top:6px">— ${esc(subheadline)}</div>` : ""}
          </div>
          <div style="width:100%;display:flex;flex-direction:column;gap:8px">
            <div class="mpv-tag-row">${chips.map((c) => `<span style="border-color:${accent}88;color:#FFFFFF">${esc(c)}</span>`).join("")}</div>
            ${ctaText ? `<div class="mpv-cta-solid" style="background:${accent};color:#0F172A;width:100%">${esc(ctaText)}</div>` : ""}
          </div>
        </div>
      </div>`;
    } else {
      innerHtml = `<div class="mpv-fill" style="color:${textCol}">
        ${washHtml}${topBarHtml}
        ${bgFx === "auto" || bgFx === "starburst" ? `<div class="mpv-rays" style="transform:translate(-50%,-50%) rotate(${(t * 14).toFixed(1)}deg);background:repeating-conic-gradient(from 0deg,${accent}26 0deg 10deg,transparent 10deg 24deg)"></div>` : ""}
        <div class="mpv-media-box">${mediaHtml}</div>
        <div style="width:100%;display:flex;flex-direction:column;gap:5px">
          <div class="mpv-headline">${esc(headline)}</div>
          <div class="mpv-sub">${esc(subheadline)}</div>
          ${ctaText ? `<div class="mpv-cta-outline" style="border-color:${accent};color:${textCol};width:100%">${esc(ctaText)}</div>` : ""}
        </div>
      </div>`;
    }

    // Stacked Overlay FX HTML
    const ovHtml = overlayFx.slice(0, 3).map((fx) => {
      if (fx === "light_leak") {
        return `<div class="mpv-ov-light-leak" style="background:radial-gradient(55% 55% at ${(25 + Math.sin(t * 1.4) * 30).toFixed(0)}% 25%,${accent}66,transparent 70%)"></div>`;
      }
      if (fx === "film_grain") return `<div class="mpv-ov-grain"></div>`;
      if (fx === "scanlines") return `<div class="mpv-ov-scanlines"></div>`;
      if (fx === "neon_frame") return `<div class="mpv-ov-neon-frame" style="border-color:${accent};box-shadow:0 0 12px ${accent}"></div>`;
      if (fx === "vignette_cinema") return `<div class="mpv-ov-vignette"></div>`;
      if (fx === "kinetic_bg_text") return `<div class="mpv-ov-bg-text" style="transform:translateX(${(-((t * 30) % 120)).toFixed(0)}px)">${esc((p.brand_name || "MOTION").toUpperCase() + " · ").repeat(4)}</div>`;
      if (fx === "floating_marquee") return `<div class="mpv-ov-marquee" style="background:${accent}E6">${esc((marqueeText || "SPECIAL") + " ✦ ").repeat(5)}</div>`;
      if (fx === "pulse_rings") {
        const rp = (t * 0.8) % 1;
        return `<div class="mpv-ov-ring" style="width:${(40 + rp * 200).toFixed(0)}px;height:${(40 + rp * 200).toFixed(0)}px;border-color:${accent};opacity:${((1 - rp) * 0.5).toFixed(2)}"></div>`;
      }
      if (fx === "glitch_rgb") {
        return Math.sin(t * 14) > 0.5
          ? `<div class="mpv-ov-glitch" style="top:32%;background:rgba(0,245,212,0.28)"></div><div class="mpv-ov-glitch" style="top:38%;background:rgba(255,59,48,0.28)"></div>`
          : "";
      }
      if (fx === "sparkles" || fx === "confetti_burst") {
        return [0, 1, 2, 3, 4].map((i) => `<span class="mpv-ov-dot" style="left:${15 + i * 18}%;top:${((t * 25 + i * 23) % 85) + 5}%;background:${i % 2 === 0 ? accent : "#FFFFFF"};opacity:0.8"></span>`).join("");
      }
      if (fx === "beat_flash") {
        const op = Math.max(0, 0.25 - ((t * 2) % 1) * 0.35);
        return `<div style="position:absolute;inset:0;background:${accent};opacity:${op.toFixed(2)};mix-blend-mode:screen"></div>`;
      }
      return "";
    }).join("");

    return `<div class="mpv-layer-scene" style="${bgStyle}">
      <div style="position:absolute;inset:0;transform:${camTf || "none"}">${innerHtml}</div>
      <div class="mpv-ov-layer">${ovHtml}</div>
    </div>`;
  }

  async function renderPreviewFrame() {
    const p = mState.activeProject;
    if (!p || !els.previewCanvas) return;
    const resolved = pure.resolveSceneAtTime(p, mState.curTime);
    const dur = resolved.totalDuration;
    const tGlobal = Math.max(0, Math.min(dur, mState.curTime));
    const prog = dur > 0 ? tGlobal / dur : 0;
    const isMulti = Array.isArray(p.scenes) && p.scenes.length > 0;
    const sc = resolved.scene || p;
    const t = isMulti ? resolved.localTime : tGlobal;
    const scDur = isMulti ? Math.max(0.5, Number(sc.duration_sec) || 2) : dur;

    if (els.scrubber) els.scrubber.value = String(prog * 100);
    if (els.timeLabel) {
      els.timeLabel.textContent = isMulti
        ? `${tGlobal.toFixed(1)} / ${dur.toFixed(1)}s · 씬${resolved.index + 1}`
        : `${tGlobal.toFixed(1)} / ${dur.toFixed(1)}s`;
    }
    if (els.previewFrame) els.previewFrame.dataset.aspect = p.aspect_ratio || "9:16";

    const isRendered = mState.previewMode === "rendered";
    const isHtml = isHtmlProject(p);
    els.iframeStage?.classList.toggle("hidden", isRendered || !isHtml);
    els.previewCanvas.classList.toggle("hidden", isRendered || isHtml);
    els.renderedVideo?.classList.toggle("hidden", !isRendered);
    if (isRendered) return;

    if (isHtml) {
      await mountHtmlPreviewIframe(false);
      callIframeSeek(tGlobal);
      return;
    }

    const accent = sc.accent_color || p.accent_color || "#F59E0B";
    const heroPath = sc.hero_image_path || p.hero_image_path;
    const heroSrc = heroPath ? await resolveThumb(heroPath) : "";
    const curHtml = renderScenePreviewHtml(p, sc, t, scDur, heroSrc);

    let stageHtml = curHtml;
    const ts = resolved.transitionState;
    if (ts && ts.active && ts.prevScene) {
      const prevHeroPath = ts.prevScene.hero_image_path || p.hero_image_path;
      const prevHeroSrc = prevHeroPath ? await resolveThumb(prevHeroPath) : "";
      const prevHtml = renderScenePreviewHtml(
        p,
        ts.prevScene,
        ts.prevLocalTime,
        Math.max(0.5, Number(ts.prevScene.duration_sec) || 2),
        prevHeroSrc
      );
      const q = ts.progress;
      const bell = 1 - Math.abs(q - 0.5) * 2;
      let inStyle = "";
      let bridge = "";
      if (ts.type === "crossfade") inStyle = `opacity:${q.toFixed(2)}`;
      else if (ts.type === "whip_left") inStyle = `transform:translateX(${((1 - q) * 100).toFixed(1)}%)`;
      else if (ts.type === "whip_up") inStyle = `transform:translateY(${((1 - q) * 100).toFixed(1)}%)`;
      else if (ts.type === "zoom_through") inStyle = `opacity:${Math.min(1, q * 1.6).toFixed(2)};transform:scale(${(0.75 + q * 0.25).toFixed(2)})`;
      else if (ts.type === "iris_open") {
        inStyle = `clip-path:circle(${(q * 115).toFixed(1)}% at 50% 50%)`;
        bridge = `<div style="position:absolute;left:50%;top:50%;width:${(q * 360).toFixed(0)}px;height:${(q * 360).toFixed(0)}px;border-radius:50%;border:3px solid ${accent};transform:translate(-50%,-50%);opacity:${bell.toFixed(2)}"></div>`;
      } else if (ts.type === "diagonal_wipe") {
        const k = -30 + q * 160;
        inStyle = `clip-path:polygon(-30% 0%,${k.toFixed(1)}% 0%,${(k + 30).toFixed(1)}% 100%,-30% 100%)`;
        bridge = `<div style="position:absolute;top:-10%;bottom:-10%;left:${(-15 + q * 130).toFixed(1)}%;width:12px;background:${accent};transform:rotate(18deg);opacity:${bell.toFixed(2)}"></div>`;
      } else if (ts.type === "shutter_split") {
        const ins = (1 - q) * 50;
        inStyle = `clip-path:inset(${ins.toFixed(1)}% 0% ${ins.toFixed(1)}% 0%)`;
      } else if (ts.type === "glitch_cut") {
        inStyle = `transform:translateX(${(Math.sin(q * 25) * 12 * (1 - q)).toFixed(1)}px)`;
        bridge = `<div style="position:absolute;top:28%;left:0;right:0;height:14px;background:rgba(0,245,212,0.55);opacity:${bell.toFixed(2)}"></div><div style="position:absolute;top:62%;left:0;right:0;height:10px;background:rgba(255,59,48,0.55);opacity:${bell.toFixed(2)}"></div>`;
      } else if (ts.type === "flash_burst") {
        inStyle = `opacity:${q >= 0.45 ? 1 : 0}`;
        bridge = `<div style="position:absolute;inset:0;background:#FFFFFF;opacity:${(bell * 0.9).toFixed(2)}"></div>`;
      } else if (ts.type === "flip_3d") {
        inStyle = `transform:perspective(600px) rotateY(${(-90 * (1 - q)).toFixed(1)}deg)`;
      } else if (ts.type === "ribbon_sweep") {
        inStyle = `opacity:${q >= 0.48 ? 1 : 0}`;
        bridge = `<div style="position:absolute;top:-20%;bottom:-20%;width:120%;left:${(-125 + q * 250).toFixed(1)}%;background:${accent};transform:skewX(-16deg)"></div>`;
      }
      stageHtml = `<div style="position:absolute;inset:0">${prevHtml}</div>
        <div style="position:absolute;inset:0;${inStyle}">${curHtml}</div>
        <div class="mpv-bridge-layer">${bridge}</div>`;
    }

    els.previewCanvas.innerHTML = `${stageHtml}<div class="mpv-progress"><i style="width:${(prog * 100).toFixed(1)}%;background:${accent}"></i></div>`;
  }

  function stopPreviewLoop() {
    mState.playing = false;
    if (mState.rafId != null) {
      cancelAnimationFrame(mState.rafId);
      mState.rafId = null;
    }
    if (els.previewAudio && !els.previewAudio.paused) {
      els.previewAudio.pause();
    }
    if (els.playBtn) els.playBtn.textContent = "▶ 재생";
  }

  function startPreviewLoop() {
    stopPreviewLoop();
    mState.playing = true;
    mState.lastTickTs = performance.now();
    if (els.playBtn) els.playBtn.textContent = "⏸ 일시정지";
    if (els.previewAudio && mState.activeProject?.audio_path && els.previewAudio.src) {
      try {
        els.previewAudio.currentTime = Math.max(0, mState.curTime);
        void els.previewAudio.play().catch(() => {});
      } catch (_) {}
    }
    const tick = (now) => {
      if (!mState.playing) return;
      const dt = Math.min(0.1, (now - mState.lastTickTs) / 1000);
      mState.lastTickTs = now;
      const dur = getProjectTotalDuration(mState.activeProject);
      const next = mState.curTime + dt;
      if (next >= dur) {
        mState.curTime = 0;
        if (els.previewAudio && mState.activeProject?.audio_path && els.previewAudio.src) {
          try { els.previewAudio.currentTime = 0; } catch (_) {}
        }
      } else {
        mState.curTime = next;
      }
      void renderPreviewFrame();
      mState.rafId = requestAnimationFrame(tick);
    };
    mState.rafId = requestAnimationFrame(tick);
  }

  function renderDynamicTemplateFields() {
    const p = mState.activeProject;
    if (!p) return;
    const isMulti = Array.isArray(p.scenes) && p.scenes.length > 0;
    const tgt = getActiveEditableTarget() || p;
    const tpl = isMulti ? tgt.effect_type || p.template_id : p.template_id;
    els.groupStat?.classList.toggle("hidden", tpl !== "stat_counter");
    els.groupBeats?.classList.toggle(
      "hidden",
      tpl !== "shorts_beat" && tpl !== "kinetic_story" && tpl !== "kinetic_marquee" && tpl !== "spotlight_quote"
    );
    els.groupCallouts?.classList.toggle("hidden", tpl !== "feature_callout");
    els.groupDiscount?.classList.toggle("hidden", tpl !== "discount_promo");
    els.groupCarousel?.classList.toggle("hidden", tpl !== "product_carousel" && tpl !== "polaroid_collage");

    if (els.edStatValue) els.edStatValue.value = tgt.stat_value || p.stat_value || "";
    if (els.edStatLabel) els.edStatLabel.value = tgt.stat_label || p.stat_label || "";
    if (els.edBeats) els.edBeats.value = (tgt.beat_words || []).join("\n");
    if (els.edOrigPrice) els.edOrigPrice.value = tgt.original_price || "";
    if (els.edSalePrice) els.edSalePrice.value = tgt.sale_price || "";
    if (els.edDiscountBadge) els.edDiscountBadge.value = tgt.discount_badge || "";
    if (els.edMarquee) els.edMarquee.value = tgt.marquee_text || "";

    if (els.calloutsList && tpl === "feature_callout") {
      els.calloutsList.innerHTML = "";
      if (!Array.isArray(tgt.callouts) || !tgt.callouts.length) {
        tgt.callouts = [
          { label: "핵심 장점 1", detail: "설명", x_pct: 32, y_pct: 36 },
          { label: "핵심 장점 2", detail: "설명", x_pct: 68, y_pct: 50 },
          { label: "핵심 장점 3", detail: "설명", x_pct: 40, y_pct: 68 },
        ];
      }
      tgt.callouts.forEach((c, idx) => {
        const row = document.createElement("div");
        row.className = "motion-callout-row";
        row.innerHTML = `
          <input type="text" data-k="label" placeholder="라벨" />
          <input type="text" data-k="detail" placeholder="설명" />
          <input type="number" data-k="x_pct" min="15" max="85" title="가로 %" />
          <input type="number" data-k="y_pct" min="22" max="78" title="세로 %" />
        `;
        row.querySelector('[data-k="label"]').value = c.label || "";
        row.querySelector('[data-k="detail"]').value = c.detail || "";
        row.querySelector('[data-k="x_pct"]').value = String(c.x_pct ?? 50);
        row.querySelector('[data-k="y_pct"]').value = String(c.y_pct ?? 50);
        row.querySelectorAll("input").forEach((inp) => {
          inp.addEventListener("input", () => {
            const k = inp.dataset.k;
            tgt.callouts[idx][k] = k === "x_pct" || k === "y_pct" ? Number(inp.value) || 50 : inp.value;
            scheduleAutoSave();
            void renderPreviewFrame();
          });
        });
        els.calloutsList.appendChild(row);
      });
    }

    if (els.carouselList && tpl === "product_carousel") {
      els.carouselList.innerHTML = "";
      if (!Array.isArray(tgt.items)) tgt.items = [];
      tgt.items.forEach((it, idx) => {
        const row = document.createElement("div");
        row.className = "motion-carousel-row";
        row.innerHTML = `
          <input type="text" data-k="name" placeholder="상품명" />
          <input type="text" data-k="tag" placeholder="태그" />
          <input type="text" data-k="price" placeholder="가격" />
          <input type="color" data-k="bg_color" />
          <button type="button" class="btn btn-ghost btn-sm" data-act="img">사진</button>
          <button type="button" class="btn btn-ghost btn-sm" data-act="del">×</button>
        `;
        row.querySelector('[data-k="name"]').value = it.name || "";
        row.querySelector('[data-k="tag"]').value = it.tag || "";
        row.querySelector('[data-k="price"]').value = it.price || "";
        row.querySelector('[data-k="bg_color"]').value = it.bg_color || "#1E293B";
        row.querySelectorAll("input").forEach((inp) => {
          inp.addEventListener("input", () => {
            tgt.items[idx][inp.dataset.k] = inp.value;
            scheduleAutoSave();
            void renderPreviewFrame();
          });
        });
        row.querySelector('[data-act="img"]').onclick = async () => {
          try {
            const paths = await invoke("pick_images");
            if (Array.isArray(paths) && paths[0]) {
              tgt.items[idx].image_path = paths[0];
              scheduleAutoSave();
              showToast(`슬라이드 ${idx + 1} 이미지를 적용했습니다.`);
            }
          } catch (_) {}
        };
        row.querySelector('[data-act="del"]').onclick = () => {
          if (tgt.items.length <= 1) return;
          tgt.items.splice(idx, 1);
          scheduleAutoSave();
          renderDynamicTemplateFields();
          void renderPreviewFrame();
        };
        els.carouselList.appendChild(row);
      });
    }
  }

  function assignSlotImageToProject(slotId, filePath) {
    const p = mState.activeProject;
    if (!p) return;
    const slot = (p.needed_images || []).find((s) => s.id === slotId);
    if (slot) slot.assigned_path = filePath;
    if (Array.isArray(p.scenes)) {
      p.scenes.forEach((sc) => {
        if (sc.image_slot_id === slotId) sc.hero_image_path = filePath;
      });
    }
    if (!p.hero_image_path) p.hero_image_path = filePath;
    scheduleAutoSave();
    syncStudioUi();
  }

  function renderNeededImagesSection() {
    const p = mState.activeProject;
    const slots = Array.isArray(p?.needed_images) ? p.needed_images : [];
    els.neededImagesBox?.classList.toggle("hidden", !slots.length);
    if (!slots.length || !els.neededImagesList) return;
    const hasMissing = slots.some((s) => !s.assigned_path);
    els.genMissingImagesBtn?.classList.toggle("hidden", !hasMissing);
    const biz = (getBusinesses?.() || []).find((b) => b.id === p.business_id);
    els.neededImagesList.innerHTML = "";

    slots.forEach((slot) => {
      const card = document.createElement("div");
      card.className = `motion-slot-card${slot.assigned_path ? " is-filled" : ""}`;
      card.innerHTML = `
        <div class="motion-slot-thumb-wrap">
          <img class="motion-slot-thumb hidden" alt="" />
          <div class="motion-slot-placeholder">이미지 필요</div>
        </div>
        <div class="motion-slot-body">
          <div class="motion-slot-head">
            <strong></strong>
            <span class="pill ${slot.assigned_path ? "pill-ok" : "pill-neutral"}">${slot.assigned_path ? "등록됨" : "필요"}</span>
          </div>
          <p class="hint motion-slot-desc"></p>
          <div class="motion-slot-actions">
            <button type="button" class="btn btn-secondary btn-sm" data-act="upload">📁 업로드</button>
            ${biz?.images?.length ? '<button type="button" class="btn btn-ghost btn-sm" data-act="biz">업체 사진</button>' : ""}
            <button type="button" class="btn btn-primary btn-sm" data-act="gen">✦ ${slot.assigned_path ? "재생성" : "이미지 생성"}</button>
          </div>
        </div>
      `;
      card.querySelector("strong").textContent = slot.label || slot.id;
      card.querySelector(".motion-slot-desc").textContent = slot.description || slot.image_prompt || "";
      if (slot.assigned_path) {
        void resolveThumb(slot.assigned_path).then((u) => {
          if (u) {
            const img = card.querySelector(".motion-slot-thumb");
            img.src = u;
            img.classList.remove("hidden");
            card.querySelector(".motion-slot-placeholder")?.classList.add("hidden");
          }
        });
      }
      card.querySelector('[data-act="upload"]').onclick = async () => {
        try {
          const paths = await invoke("pick_images");
          if (Array.isArray(paths) && paths[0]) {
            assignSlotImageToProject(slot.id, paths[0]);
            showToast(`"${slot.label}" 이미지를 적용했습니다.`);
          }
        } catch (_) {}
      };
      card.querySelector('[data-act="biz"]')?.addEventListener("click", () => {
        const fp = biz?.images?.[0]?.path;
        if (fp) {
          assignSlotImageToProject(slot.id, fp);
          showToast(`업체 대표사진을 "${slot.label}"에 적용했습니다.`);
        }
      });
      card.querySelector('[data-act="gen"]').onclick = async () => {
        if (mState.busy) return;
        const provider = els.imgProviderSelect?.value || p.image_provider || "deapi";
        const model = els.imgModelSelect?.value || p.image_model || null;
        setBusy(true, `"${slot.label}" 이미지 생성 중 (${provider})...`, 25, {
          id: mState.activeProject.id,
          title: mState.activeProject.title,
          business_id: mState.activeProject.business_id,
        });
        try {
          const updated = await invoke("generate_motion_slot_image", {
            project: mState.activeProject,
            slotId: slot.id,
            imageProvider: provider,
            imageModel: model,
          });
          upsertLocal(updated);
          mState.activeProject = pure.normalizeMotionProject(updated);
          syncStudioUi();
          showToast(`"${slot.label}" 이미지가 생성되어 반영되었습니다!`);
        } catch (err) {
          presentParsedError(err, "모션그래픽 이미지 생성 실패");
        } finally {
          setBusy(false);
        }
      };
      els.neededImagesList.appendChild(card);
    });
  }

  function populateSelectOptions(sel, items) {
    if (!sel) return;
    sel.innerHTML = "";
    for (const item of items) {
      const opt = document.createElement("option");
      opt.value = item.id;
      opt.textContent = item.name;
      sel.appendChild(opt);
    }
  }

  function renderOverlayChips() {
    if (!els.edOverlayChips) return;
    const p = mState.activeProject;
    const tgt = getActiveEditableTarget() || p;
    const active = Array.isArray(tgt?.overlay_fx) ? tgt.overlay_fx : [];
    els.edOverlayChips.innerHTML = "";
    for (const ov of pure.MOTION_OVERLAY_FX) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `chip-pill${active.includes(ov.id) ? " active" : ""}`;
      btn.textContent = ov.name;
      btn.onclick = () => {
        if (!mState.activeProject) return;
        const target = getActiveEditableTarget() || mState.activeProject;
        const cur = Array.isArray(target.overlay_fx) ? target.overlay_fx.slice() : [];
        const i = cur.indexOf(ov.id);
        if (i >= 0) {
          cur.splice(i, 1);
        } else if (cur.length >= 3) {
          showToast("오버레이 FX는 최대 3개까지 겹칠 수 있습니다.");
          return;
        } else {
          cur.push(ov.id);
        }
        target.overlay_fx = cur;
        scheduleAutoSave();
        renderOverlayChips();
        renderScenesStrip();
        void renderPreviewFrame();
      };
      els.edOverlayChips.appendChild(btn);
    }
  }

  function renderScenesStrip() {
    const p = mState.activeProject;
    const scenes = Array.isArray(p?.scenes) ? p.scenes : [];
    els.scenesStrip?.classList.toggle("hidden", scenes.length < 1);
    if (!scenes.length || !els.scenesStrip) return;
    els.scenesStrip.innerHTML = "";
    let acc = 0;
    scenes.forEach((sc, idx) => {
      const tpl = mState.templates.find((t) => t.id === sc.effect_type);
      if (idx > 0 && sc.transition && sc.transition !== "cut") {
        const trMeta = pure.MOTION_TRANSITIONS.find((x) => x.id === pure.normalizeTransitionId(sc.transition));
        const trBadge = document.createElement("span");
        trBadge.className = "motion-scene-tr-badge";
        trBadge.textContent = `⇄ ${trMeta?.name || sc.transition}`;
        els.scenesStrip.appendChild(trBadge);
      }
      const startSec = acc;
      acc += Math.max(0.5, Number(sc.duration_sec) || 2);
      const ovCnt = Array.isArray(sc.overlay_fx) ? sc.overlay_fx.length : 0;
      const pill = document.createElement("button");
      pill.type = "button";
      pill.className = `motion-scene-pill${idx === mState.activeSceneIndex ? " active" : ""}`;
      pill.innerHTML = `<strong>씬 ${idx + 1}</strong><span></span><em>${Number(sc.duration_sec || 2).toFixed(1)}s${ovCnt > 0 ? ` · +${ovCnt}FX` : ""}</em>`;
      pill.querySelector("span").textContent = tpl?.name || sc.effect_type;
      pill.onclick = () => {
        mState.activeSceneIndex = idx;
        mState.curTime = startSec;
        syncStudioUi();
      };
      els.scenesStrip.appendChild(pill);
    });
  }

  async function syncPreviewAudio() {
    const p = mState.activeProject;
    if (!els.previewAudio) return;
    if (!p?.audio_path) {
      els.previewAudio.removeAttribute("src");
      return;
    }
    if (mState.audioUrlCache.has(p.audio_path)) {
      els.previewAudio.src = mState.audioUrlCache.get(p.audio_path);
      return;
    }
    try {
      const url = await invoke("read_video_data_url", { path: p.audio_path });
      if (url) {
        mState.audioUrlCache.set(p.audio_path, url);
        els.previewAudio.src = url;
      }
    } catch (_) {}
  }

  async function syncRenderedVideo() {
    const p = mState.activeProject;
    if (!els.renderedVideo) return;
    if (!p?.rendered_video_path) {
      els.renderedVideo.removeAttribute("src");
      els.renderedVideo.load();
      return;
    }
    if (mState.videoUrlCache.has(p.rendered_video_path)) {
      els.renderedVideo.src = mState.videoUrlCache.get(p.rendered_video_path);
      return;
    }
    try {
      const url = await invoke("read_video_data_url", { path: p.rendered_video_path });
      if (url) {
        mState.videoUrlCache.set(p.rendered_video_path, url);
        els.renderedVideo.src = url;
      }
    } catch (_) {}
  }

  function syncStudioUi() {
    const p = mState.activeProject;
    if (!p) return;
    const isMulti = Array.isArray(p.scenes) && p.scenes.length > 0;
    if (isMulti && mState.activeSceneIndex >= p.scenes.length) mState.activeSceneIndex = 0;
    const tgt = getActiveEditableTarget() || p;
    const activeTplId = isMulti ? tgt.effect_type || p.template_id : p.template_id;
    const tpl = mState.templates.find((t) => t.id === activeTplId);
    const totalDur = getProjectTotalDuration(p);

    const isHtml = isHtmlProject(p);
    els.htmlInspector?.classList.toggle("hidden", !isHtml);
    els.legacyInspector?.classList.toggle("hidden", isHtml);
    els.copyHtmlBtn?.classList.toggle("hidden", !isHtml);
    els.renderQuality?.classList.toggle("hidden", !isHtml);

    if (els.studioHeading) els.studioHeading.textContent = p.title || p.headline || "모션그래픽";
    if (els.studioMeta) {
      if (isHtml) {
        const archMeta = mState.archetypes.find((a) => a.id === p.style_archetype);
        const audioTag = p.audio_path ? " · 첨부 오디오" : " · 내장 오디오/무음";
        const costTag = p.last_llm_cost_summary ? ` · ${p.last_llm_cost_summary}` : "";
        els.studioMeta.textContent = `${archMeta?.name || "Prompt Motion"} · ${p.aspect_ratio} · ${totalDur.toFixed(0)}초 · ${p.bpm || 120} BPM${audioTag}${costTag} · 렌더 0원`;
      } else {
        const sceneTag = isMulti ? `${p.scenes.length}씬 조합 · ` : `${tpl?.name || p.template_id} · `;
        const audioTag = p.audio_path ? " · 오디오 포함" : "";
        els.studioMeta.textContent = `${sceneTag}${p.aspect_ratio} · ${totalDur.toFixed(1)}초${audioTag} · 렌더링 비용 0원`;
      }
    }
    if (els.refPill) {
      els.refPill.textContent = isHtml ? "HTML seek(t)" : (tpl?.ref_code || "#51");
    }

    els.rationaleBar?.classList.toggle("hidden", isHtml || (!p.ai_rationale && !isMulti));
    if (els.rationaleText) els.rationaleText.textContent = p.ai_rationale || "";
    if (els.comboBadges) {
      els.comboBadges.innerHTML = "";
      (isMulti ? p.scenes : []).forEach((sc, idx) => {
        const st = mState.templates.find((t) => t.id === sc.effect_type);
        const span = document.createElement("span");
        span.className = "pill pill-neutral";
        span.textContent = `${idx + 1}. ${st?.name || sc.effect_type} (${Number(sc.duration_sec || 2).toFixed(1)}s)`;
        els.comboBadges.appendChild(span);
      });
    }

    if (els.edTemplate) els.edTemplate.value = activeTplId;
    if (els.edTransition) els.edTransition.value = pure.normalizeTransitionId(tgt.transition || "crossfade");
    if (els.edBgFx) els.edBgFx.value = tgt.bg_fx || p.bg_fx || "auto";
    if (els.edTextAnim) els.edTextAnim.value = tgt.text_anim || p.text_anim || "spring_up";
    if (els.edCamera) els.edCamera.value = tgt.camera_motion || p.camera_motion || "none";
    renderOverlayChips();
    if (els.edAspect) els.edAspect.value = p.aspect_ratio;
    if (els.edDuration) els.edDuration.value = String(isMulti ? Number(tgt.duration_sec || 3) : p.duration_sec);
    if (els.edEyebrow) els.edEyebrow.value = tgt.eyebrow || "";
    if (els.edBrand) els.edBrand.value = p.brand_name || "";
    if (els.edHeadline) els.edHeadline.value = tgt.headline || "";
    if (els.edSubheadline) els.edSubheadline.value = tgt.subheadline || "";
    if (els.edCta) els.edCta.value = tgt.cta_text || "";
    if (els.edDisclaimer) els.edDisclaimer.value = p.disclaimer || "";
    if (els.edPrimary) els.edPrimary.value = tgt.primary_color || "#1E293B";
    if (els.edSecondary) els.edSecondary.value = tgt.secondary_color || "#0F172A";
    if (els.edAccent) els.edAccent.value = tgt.accent_color || "#F59E0B";
    if (els.edTextColor) els.edTextColor.value = tgt.text_color || "#FFFFFF";

    const biz = (getBusinesses?.() || []).find((b) => b.id === p.business_id);
    els.useBizHeroBtn?.classList.toggle("hidden", !biz?.images?.length);
    const activeHero = tgt.hero_image_path || (!isMulti ? p.hero_image_path : null);
    els.clearHeroBtn?.classList.toggle("hidden", !activeHero);
    if (els.heroThumb) {
      if (activeHero) {
        void resolveThumb(activeHero).then((u) => {
          if (u) {
            els.heroThumb.src = u;
            els.heroThumb.classList.remove("hidden");
          }
        });
      } else {
        els.heroThumb.classList.add("hidden");
      }
    }

    els.modeLive?.classList.toggle("active", mState.previewMode === "live");
    els.modeRendered?.classList.toggle("active", mState.previewMode === "rendered");
    syncMotionBrowserProfileUi();
    renderNeededImagesSection();
    if (isHtml) {
      els.scenesStrip?.classList.add("hidden");
      renderHtmlInspector();
    updateMotionLlmCostBadges();
    } else {
      renderScenesStrip();
      renderDynamicTemplateFields();
    }
    void syncPreviewAudio();
    void syncRenderedVideo();
    void renderPreviewFrame();
  }

  async function openGuideModal() {
    els.guideModal?.classList.remove("hidden");
    if (!mState.guideCache.content) {
      try {
        const res = await invoke("read_remotion_guide");
        mState.guideCache = { path: res.path || "", content: res.content || "" };
      } catch (err) {
        presentParsedError(err, "리모션 가이드 불러오기 실패");
        return;
      }
    }
    if (els.guidePath) els.guidePath.textContent = mState.guideCache.path;
    if (els.guideBody) {
      els.guideBody.innerHTML = pure.renderSimpleMarkdownHtml(
        mState.guideCache.content,
        els.guideSearch?.value || ""
      );
    }
  }

  async function loadProjects() {
    try {
      const list = await invoke("load_motion_projects");
      mState.projects = Array.isArray(list) ? list.map(pure.normalizeMotionProject) : [];
      renderSidebar();
    } catch (_) {}
  }

  async function initIfNeeded() {
    if (mState.initialized) return;
    mState.initialized = true;
    mState.llmPrefs = loadMotionLlmPrefs();
    try {
      const kieModels = await invoke("list_kie_chat_models");
      if (Array.isArray(kieModels) && kieModels.length) mState.kieChatModels = kieModels;
    } catch (_) {}
    renderMotionLlmSelectors();
    try {
      const archs = await invoke("list_motion_archetypes");
      if (Array.isArray(archs) && archs.length) mState.archetypes = archs;
    } catch (_) {}
    try {
      const tpls = await invoke("list_motion_templates");
      if (Array.isArray(tpls) && tpls.length) mState.templates = tpls;
    } catch (_) {}
    renderArchetypeGrid();
    renderTemplateGallery();
    if (typeof ResizeObserver === "function" && els.iframeStage && !mState.iframeResizeObs) {
      mState.iframeResizeObs = new ResizeObserver(() => layoutPreviewIframe());
      mState.iframeResizeObs.observe(els.iframeStage);
    }
    populateSelectOptions(els.edTransition, pure.MOTION_TRANSITIONS);
    populateSelectOptions(els.edBgFx, pure.MOTION_BG_FX);
    populateSelectOptions(els.edTextAnim, pure.MOTION_TEXT_ANIMS);
    populateSelectOptions(els.edCamera, pure.MOTION_CAMERA_MOTIONS);
    syncBusinessSelect();
    renderSetupAssets();
    await loadMotionImageModels(els.imgProviderSelect?.value || "deapi");
    await loadProjects();
  }

  // Event bindings
  els.stepTabSetup?.addEventListener("click", () => setStep("setup"));
  els.stepTabStudio?.addEventListener("click", () => setStep("studio"));
  els.openGuideBtn?.addEventListener("click", () => void openGuideModal());
  els.guideClose?.addEventListener("click", () => els.guideModal?.classList.add("hidden"));
  els.guideDone?.addEventListener("click", () => els.guideModal?.classList.add("hidden"));
  els.guideSearch?.addEventListener("input", () => {
    if (els.guideBody && mState.guideCache.content) {
      els.guideBody.innerHTML = pure.renderSimpleMarkdownHtml(
        mState.guideCache.content,
        els.guideSearch.value
      );
    }
  });
  els.guideCopyPath?.addEventListener("click", async () => {
    if (mState.guideCache.path) {
      try {
        await navigator.clipboard.writeText(mState.guideCache.path);
        showToast("가이드 MD 파일 경로를 복사했습니다.");
      } catch (_) {}
    }
  });
  els.searchInput?.addEventListener("input", renderSidebar);
  els.newProjectBtn?.addEventListener("click", startNewProject);
  els.llmProviderSelect?.addEventListener("change", () => {
    mState.llmPrefs.provider = els.llmProviderSelect.value === "kie" ? "kie" : "cli";
    mState.llmPrefs.model = "";
    saveMotionLlmPrefs();
    renderMotionLlmSelectors();
  });
  els.llmCompanySelect?.addEventListener("change", () => {
    mState.llmPrefs.company = els.llmCompanySelect.value;
    mState.llmPrefs.model = "";
    saveMotionLlmPrefs();
    renderMotionLlmSelectors();
  });
  els.llmModelSelect?.addEventListener("change", () => {
    mState.llmPrefs.model = els.llmModelSelect.value;
    saveMotionLlmPrefs();
    if (mState.llmPrefs.provider === "kie") {
      renderMotionLlmSelectors();
      return;
    }
    const isCustom = mState.llmPrefs.provider === "cli" && mState.llmPrefs.model === "__custom__";
    els.llmCustomInput?.classList.toggle("hidden", !isCustom);
    if (isCustom) els.llmCustomInput?.focus();
    updateMotionLlmCostBadges();
  });
  els.llmEffortSelect?.addEventListener("change", () => {
    mState.llmPrefs.effort = els.llmEffortSelect.value || "auto";
    saveMotionLlmPrefs();
    updateMotionLlmCostBadges();
  });
  els.llmCustomInput?.addEventListener("input", () => {
    mState.llmPrefs.customModel = els.llmCustomInput.value;
    saveMotionLlmPrefs();
  });
  els.kieKeyBtn?.addEventListener("click", () => {
    bridge.openSettingsModal?.({ focusKie: true });
  });
  els.topicInput?.addEventListener("input", updateMotionLlmCostBadges);
  els.durationSelect?.addEventListener("change", updateMotionLlmCostBadges);
  els.refineInput?.addEventListener("input", updateMotionLlmCostBadges);

  els.imgProviderSelect?.addEventListener("change", () => {
    void loadMotionImageModels(els.imgProviderSelect.value);
  });
  els.businessSelect?.addEventListener("change", () => {
    renderSetupAssets();
    syncMotionBrowserProfileUi();
  });
  els.stepTabPublish?.addEventListener("click", () => setStep("publish"));
  els.goPublishBtn?.addEventListener("click", () => setStep("publish"));
  els.manageProfilesBtn?.addEventListener("click", () => {
    const bizId = mState.activeProject?.business_id || els.businessSelect?.value || null;
    bridge.openBrowserProfileManager?.(bizId);
  });
  els.captionInput?.addEventListener("input", () => {
    if (!mState.activeProject) return;
    mState.activeProject.caption = els.captionInput.value;
    scheduleAutoSave();
  });
  els.hashtagsInput?.addEventListener("input", () => {
    if (!mState.activeProject) return;
    mState.activeProject.hashtags = els.hashtagsInput.value
      .split(/[\s,]+/)
      .map((t) => t.replace(/^#/, "").trim())
      .filter(Boolean);
    scheduleAutoSave();
  });
  els.copyCaptionBtn?.addEventListener("click", async () => {
    const cap = String(els.captionInput?.value || "").trim();
    const tags = String(els.hashtagsInput?.value || "")
      .split(/[\s,]+/)
      .map((t) => t.replace(/^#/, "").trim())
      .filter(Boolean)
      .map((t) => `#${t}`)
      .join(" ");
    const combined = [cap, tags].filter(Boolean).join("\n\n");
    if (!combined) return;
    try {
      await navigator.clipboard.writeText(combined);
      showToast("캡션과 해시태그를 복사했습니다.");
    } catch (_) {}
  });
  els.publishBtn?.addEventListener("click", () => void publishActiveMotionToTargets());
  els.pickSrcImagesBtn?.addEventListener("click", async () => {
    try {
      const paths = await invoke("pick_images");
      if (Array.isArray(paths) && paths.length) {
        mState.srcImagePaths.push(...paths.filter((fp) => !mState.srcImagePaths.includes(fp)));
        renderSetupAssets();
      }
    } catch (_) {}
  });
  els.useBizImagesBtn?.addEventListener("click", () => {
    const biz = (getBusinesses?.() || []).find((b) => b.id === (els.businessSelect?.value || ""));
    if (!biz?.images?.length) return;
    biz.images.forEach((img) => {
      if (img?.path && !mState.srcImagePaths.includes(img.path)) {
        mState.srcImagePaths.push(img.path);
      }
    });
    renderSetupAssets();
    showToast(`업체 사진 ${biz.images.length}장을 첨부했습니다.`);
  });
  els.pickAudioBtn?.addEventListener("click", async () => {
    try {
      const res = await invoke("pick_audio");
      if (res?.path) {
        mState.audioPath = res.path;
        mState.audioDurationSec = res.duration_sec || null;
        renderSetupAssets();
      }
    } catch (err) {
      presentParsedError(err, "오디오 선택 실패");
    }
  });
  els.matchAudioBtn?.addEventListener("click", () => {
    if (!mState.audioDurationSec || !els.durationSelect) return;
    const rounded = Math.min(30, Math.max(6, Math.round(mState.audioDurationSec)));
    const opts = [...els.durationSelect.options].map((o) => Number(o.value));
    const closest = opts.reduce((a, b) => (Math.abs(b - rounded) < Math.abs(a - rounded) ? b : a), opts[0]);
    els.durationSelect.value = String(closest);
    showToast(`영상 길이를 오디오 길이 근처(${closest}초)로 맞췄습니다.`);
  });
  els.clearAudioBtn?.addEventListener("click", () => {
    mState.audioPath = null;
    mState.audioDurationSec = null;
    renderSetupAssets();
  });
  document.querySelectorAll(".motion-quick-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      if (els.topicInput) els.topicInput.value = chip.dataset.topic || "";
      if (chip.dataset.dur && els.durationSelect) {
        els.durationSelect.value = chip.dataset.dur;
      }
      if (chip.dataset.bpm && els.bpmSelect) {
        els.bpmSelect.value = chip.dataset.bpm;
      }
      if (chip.dataset.arch) {
        mState.selectedArchetypeId = chip.dataset.arch;
        renderArchetypeGrid();
      }
    });
  });

  document.querySelectorAll(".motion-refine-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      if (els.refineInput) {
        els.refineInput.value = chip.dataset.fb || "";
        els.refineInput.focus();
      }
    });
  });

  els.refineBtn?.addEventListener("click", async () => {
    if (!mState.activeProject || !isHtmlProject(mState.activeProject) || mState.busy) return;
    const fb = String(els.refineInput?.value || "").trim();
    if (!fb) {
      showToast("수정 요청 내용을 입력해 주세요.");
      els.refineInput?.focus();
      return;
    }
    const selLlm = getSelectedMotionLlm();
    if (selLlm.provider === "kie" && !bridge.isProviderConfigured?.("kie")) {
      showToast("Kie.ai API 키가 없습니다. 설정에서 먼저 등록해 주세요.");
      bridge.openSettingsModal?.({ focusKie: true });
      return;
    }
    setBusy(true, `${selLlm.model || "AI"} 모델로 수정 요청을 반영 중...`, 25, {
      id: mState.activeProject.id,
      title: mState.activeProject.title,
      business_id: mState.activeProject.business_id,
    });
    try {
      const refined = await invoke("refine_motion_project", {
        project: mState.activeProject,
        feedback: fb,
        llmProvider: selLlm.provider,
        textModel: selLlm.model,
        reasoningEffort: selLlm.effortParam,
      });
      mState.loadedIframeKey = "";
      upsertLocal(refined);
      mState.activeProject = pure.normalizeMotionProject(refined);
      mState.previewMode = "live";
      if (els.refineInput) els.refineInput.value = "";
      syncStudioUi();
      showToast(
        refined.last_llm_cost_summary
          ? `수정 완료! (${refined.last_llm_cost_summary})`
          : "수정 요청을 반영했습니다! 비트 스토리보드와 미리보기를 확인하세요."
      );
    } catch (err) {
      presentParsedError(err, "AI 모션 수정 실패");
    } finally {
      setBusy(false);
    }
  });

  els.copyHtmlBtn?.addEventListener("click", async () => {
    const code = mState.activeProject?.html_code || "";
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      showToast("HTML 소스코드를 복사했습니다.");
    } catch (_) {}
  });

  els.applyHtmlBtn?.addEventListener("click", () => {
    if (!mState.activeProject || !els.htmlEditor) return;
    const code = els.htmlEditor.value.trim();
    if (!code) {
      showToast("HTML 코드가 비어 있습니다.");
      return;
    }
    mState.activeProject.html_code = code;
    mState.activeProject.engine = "html";
    mState.activeProject.rendered_video_path = null;
    mState.loadedIframeKey = "";
    scheduleAutoSave();
    mState.previewMode = "live";
    syncStudioUi();
    showToast("HTML 코드를 미리보기에 적용했습니다.");
  });

  els.renderQuality?.addEventListener("change", () => {
    if (!mState.activeProject) return;
    const [fpsStr, sfStr] = String(els.renderQuality.value || "30_1").split("_");
    mState.activeProject.render_fps = Number(fpsStr) === 60 ? 60 : 30;
    mState.activeProject.motion_blur_subframes = Math.max(1, Math.min(4, Number(sfStr) || 1));
    scheduleAutoSave();
  });

  els.genMissingImagesBtn?.addEventListener("click", async () => {
    if (!mState.activeProject || mState.busy) return;
    const provider = els.imgProviderSelect?.value || mState.activeProject.image_provider || "deapi";
    const model = els.imgModelSelect?.value || mState.activeProject.image_model || null;
    setBusy(true, `미등록 이미지 일괄 생성 중 (${provider})...`, 20, {
      id: mState.activeProject.id,
      title: mState.activeProject.title,
      business_id: mState.activeProject.business_id,
    });
    try {
      const updated = await invoke("generate_motion_slot_image", {
        project: mState.activeProject,
        slotId: null,
        imageProvider: provider,
        imageModel: model,
      });
      upsertLocal(updated);
      mState.activeProject = pure.normalizeMotionProject(updated);
      syncStudioUi();
      showToast("미등록 이미지를 모두 생성해 반영했습니다!");
    } catch (err) {
      presentParsedError(err, "일괄 이미지 생성 실패");
    } finally {
      setBusy(false);
    }
  });

  els.blankBtn?.addEventListener("click", async () => {
    const bizId = els.businessSelect?.value || null;
    const biz = (getBusinesses?.() || []).find((b) => b.id === bizId);
    const draft = pure.buildBlankMotionProject({
      templateId: mState.selectedTemplateId,
      styleArchetype: mState.selectedArchetypeId,
      bpm: Number(els.bpmSelect?.value) || 120,
      engine: "html",
      topic: els.topicInput?.value || "",
      aspectRatio: els.aspectSelect?.value || "9:16",
      durationSec: Number(els.durationSelect?.value) || 10,
      businessId: bizId,
      brandName: biz?.name || "MY BRAND",
    });
    try {
      const saved = await invoke("save_motion_project", { project: draft });
      upsertLocal(saved);
      mState.activeProject = saved;
      mState.previewMode = "live";
      mState.curTime = 0;
      setStep("studio");
    } catch (err) {
      presentParsedError(err, "모션그래픽 생성 실패");
    }
  });

  els.planBtn?.addEventListener("click", async () => {
    const topic = String(els.topicInput?.value || "").trim();
    if (!topic) {
      showToast("프롬프트 또는 주제를 입력해 주세요.");
      els.topicInput?.focus();
      return;
    }
    const selLlm = getSelectedMotionLlm();
    if (selLlm.provider === "kie" && !bridge.isProviderConfigured?.("kie")) {
      showToast("Kie.ai API 키가 없습니다. 설정에서 먼저 등록해 주세요.");
      bridge.openSettingsModal?.({ focusKie: true });
      return;
    }
    setBusy(true, `${selLlm.model || "AI"} 모델로 Prompt Motion 모션그래픽 생성 중...`, 22, {
      id: "__pending__",
      title: topic.slice(0, 36),
      business_id: els.businessSelect?.value || null,
    });
    try {
      const planned = await invoke("plan_motion_project", {
        req: {
          topic,
          template_id: mState.selectedTemplateId,
          style_archetype: mState.selectedArchetypeId,
          bpm: Number(els.bpmSelect?.value) || 120,
          engine: "html",
          aspect_ratio: els.aspectSelect?.value || "9:16",
          duration_sec: Number(els.durationSelect?.value) || 10,
          business_id: els.businessSelect?.value || null,
          uploaded_image_paths: mState.srcImagePaths.slice(),
          audio_path: mState.audioPath || null,
          image_provider: els.imgProviderSelect?.value || "deapi",
          image_model: els.imgModelSelect?.value || null,
          llm_provider: selLlm.provider,
          text_model: selLlm.model,
          reasoning_effort: selLlm.effortParam,
        },
      });
      mState.activeProgress = null;
      upsertLocal(planned);
      mState.activeProject = pure.normalizeMotionProject(planned);
      mState.activeSceneIndex = 0;
      mState.previewMode = "live";
      mState.curTime = 0;
      setStep("studio");
      showToast(
        planned.last_llm_cost_summary
          ? `모션그래픽 생성 완료! (${planned.last_llm_cost_summary})`
          : "Prompt Motion 모션그래픽 생성이 완료되었습니다!"
      );
    } catch (err) {
      presentParsedError(err, "AI 모션 기획 실패");
    } finally {
      setBusy(false);
    }
  });

  els.cancelBtn?.addEventListener("click", () => void invoke("cancel_active_task").catch(() => {}));

  els.renderBtn?.addEventListener("click", async () => {
    if (!mState.activeProject || mState.busy) return;
    if (isHtmlProject(mState.activeProject) && els.renderQuality) {
      const [fpsStr, sfStr] = String(els.renderQuality.value || "30_1").split("_");
      mState.activeProject.render_fps = Number(fpsStr) === 60 ? 60 : 30;
      mState.activeProject.motion_blur_subframes = Math.max(1, Math.min(4, Number(sfStr) || 1));
    }
    setBusy(
      true,
      isHtmlProject(mState.activeProject)
        ? "Prompt Motion HTML(Chrome CDP + FFmpeg) 렌더링 시작 중..."
        : "리모션(Remotion) 모션그래픽 렌더링 시작 중...",
      10,
      {
        id: mState.activeProject.id,
        title: mState.activeProject.title,
        business_id: mState.activeProject.business_id,
      }
    );
    try {
      const updated = await invoke("render_motion_project", { project: mState.activeProject });
      mState.videoUrlCache.delete(updated.rendered_video_path || "");
      upsertLocal(updated);
      mState.previewMode = "rendered";
      if (els.stepStudioBadge) els.stepStudioBadge.textContent = "렌더됨";
      syncStudioUi();
      showToast("리모션 모션그래픽 MP4 렌더링 완료! (비용 0원)");
    } catch (err) {
      presentParsedError(err, "모션그래픽 렌더링 실패");
    } finally {
      setBusy(false);
    }
  });

  els.exportBtn?.addEventListener("click", async () => {
    if (!mState.activeProject) return;
    try {
      const folder = await invoke("pick_export_folder");
      if (!folder) return;
      const outPath = await invoke("export_motion_video", {
        project: mState.activeProject,
        exportDir: folder,
      });
      showToast("모션그래픽 MP4를 내보냈습니다!");
      const dir = outPath.replace(/[/\\][^/\\]+$/, "");
      if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
    } catch (err) {
      presentParsedError(err, "모션그래픽 내보내기 실패");
    }
  });

  els.openFolderBtn?.addEventListener("click", () => {
    const p = mState.activeProject?.rendered_video_path;
    if (p) {
      const dir = p.replace(/[/\\][^/\\]+$/, "");
      if (dir) void invoke("open_folder_path", { path: dir }).catch(() => {});
    } else {
      showToast("아직 렌더링된 MP4가 없습니다.");
    }
  });

  els.modeLive?.addEventListener("click", () => {
    mState.previewMode = "live";
    syncStudioUi();
  });
  els.modeRendered?.addEventListener("click", () => {
    stopPreviewLoop();
    mState.previewMode = "rendered";
    syncStudioUi();
  });
  els.playBtn?.addEventListener("click", () => {
    if (mState.playing) stopPreviewLoop();
    else startPreviewLoop();
  });
  els.scrubber?.addEventListener("input", () => {
    const dur = getProjectTotalDuration(mState.activeProject);
    mState.curTime = (Number(els.scrubber.value) / 100) * dur;
    if (els.previewAudio && mState.activeProject?.audio_path && els.previewAudio.src) {
      try { els.previewAudio.currentTime = Math.max(0, mState.curTime); } catch (_) {}
    }
    void renderPreviewFrame();
  });

  function bindPropInput(el, key, { isNum = false, reRenderFields = false, projectLevel = false } = {}) {
    el?.addEventListener(el.tagName === "SELECT" ? "change" : "input", () => {
      if (!mState.activeProject) return;
      const isMulti = Array.isArray(mState.activeProject.scenes) && mState.activeProject.scenes.length > 0;
      const tgt = projectLevel || !isMulti ? mState.activeProject : getActiveEditableTarget();
      const targetKey = !projectLevel && isMulti && key === "template_id" ? "effect_type" : key;
      tgt[targetKey] = isNum ? Number(el.value) || 3 : el.value;
      if (key === "headline") mState.activeProject.title = el.value.trim().slice(0, 40) || mState.activeProject.title;
      if (isMulti && key === "duration_sec") {
        mState.activeProject.duration_sec = Math.round(getProjectTotalDuration(mState.activeProject));
      }
      scheduleAutoSave();
      if (reRenderFields) syncStudioUi();
      else void renderPreviewFrame();
    });
  }
  bindPropInput(els.edTemplate, "template_id", { reRenderFields: true });
  bindPropInput(els.edTransition, "transition", { reRenderFields: false });
  bindPropInput(els.edBgFx, "bg_fx");
  bindPropInput(els.edTextAnim, "text_anim");
  bindPropInput(els.edCamera, "camera_motion");
  bindPropInput(els.edStatValue, "stat_value");
  bindPropInput(els.edStatLabel, "stat_label");
  bindPropInput(els.edAspect, "aspect_ratio", { reRenderFields: true, projectLevel: true });
  bindPropInput(els.edDuration, "duration_sec", { isNum: true });
  bindPropInput(els.edEyebrow, "eyebrow");
  bindPropInput(els.edBrand, "brand_name", { projectLevel: true });
  bindPropInput(els.edHeadline, "headline");
  bindPropInput(els.edSubheadline, "subheadline");
  bindPropInput(els.edCta, "cta_text");
  bindPropInput(els.edDisclaimer, "disclaimer", { projectLevel: true });
  bindPropInput(els.edPrimary, "primary_color");
  bindPropInput(els.edSecondary, "secondary_color");
  bindPropInput(els.edAccent, "accent_color");
  bindPropInput(els.edTextColor, "text_color");
  bindPropInput(els.edOrigPrice, "original_price");
  bindPropInput(els.edSalePrice, "sale_price");
  bindPropInput(els.edDiscountBadge, "discount_badge");
  bindPropInput(els.edMarquee, "marquee_text");
  els.edBeats?.addEventListener("input", () => {
    if (!mState.activeProject) return;
    const tgt = getActiveEditableTarget() || mState.activeProject;
    tgt.beat_words = els.edBeats.value
      .split(/[\n,]+/)
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 6);
    scheduleAutoSave();
    void renderPreviewFrame();
  });
  document.querySelectorAll(".motion-pal-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!mState.activeProject) return;
      const tgt = getActiveEditableTarget() || mState.activeProject;
      tgt.primary_color = btn.dataset.p;
      tgt.secondary_color = btn.dataset.s;
      tgt.accent_color = btn.dataset.a;
      tgt.text_color = btn.dataset.t;
      scheduleAutoSave();
      syncStudioUi();
    });
  });
  els.pickHeroBtn?.addEventListener("click", async () => {
    if (!mState.activeProject) return;
    try {
      const paths = await invoke("pick_images");
      if (Array.isArray(paths) && paths[0]) {
        const tgt = getActiveEditableTarget() || mState.activeProject;
        tgt.hero_image_path = paths[0];
        if (!mState.activeProject.hero_image_path) mState.activeProject.hero_image_path = paths[0];
        scheduleAutoSave();
        syncStudioUi();
      }
    } catch (_) {}
  });
  els.useBizHeroBtn?.addEventListener("click", () => {
    const p = mState.activeProject;
    if (!p) return;
    const biz = (getBusinesses?.() || []).find((b) => b.id === p.business_id);
    if (biz?.images?.[0]?.path) {
      const tgt = getActiveEditableTarget() || p;
      tgt.hero_image_path = biz.images[0].path;
      scheduleAutoSave();
      syncStudioUi();
    }
  });
  els.clearHeroBtn?.addEventListener("click", () => {
    if (!mState.activeProject) return;
    const tgt = getActiveEditableTarget() || mState.activeProject;
    tgt.hero_image_path = null;
    scheduleAutoSave();
    syncStudioUi();
  });
  els.addSlideBtn?.addEventListener("click", () => {
    const p = mState.activeProject;
    if (!p) return;
    const tgt = getActiveEditableTarget() || p;
    if (!Array.isArray(tgt.items)) tgt.items = [];
    if (tgt.items.length >= 4) {
      showToast("캐러셀 슬라이드는 최대 4개까지 추가할 수 있습니다.");
      return;
    }
    tgt.items.push({ name: `아이템 ${tgt.items.length + 1}`, tag: "NEW", price: "", bg_color: "#312E81", image_path: null });
    scheduleAutoSave();
    renderDynamicTemplateFields();
    void renderPreviewFrame();
  });

  listen("motion-progress", (event) => {
    const msg = String(event.payload || "");
    if (!msg || !mState.busy) return;
    const curW = parseFloat(els.progressFill?.style.width || "20") || 20;
    const nextPct = Math.min(95, curW + 7);
    if (els.progressFill) els.progressFill.style.width = `${nextPct}%`;
    if (els.progressStage) els.progressStage.textContent = msg;
    if (els.statusText) els.statusText.textContent = msg;
    if (mState.activeProgress) {
      mState.activeProgress = {
        ...mState.activeProgress,
        pct: nextPct,
        stageText: msg,
        shortText: msg,
      };
      updateSidebarProgressRow(mState.activeProgress);
      reportTrayProgress?.("motion", nextPct, msg);
    }
  });

  listen("motion-upload-progress", (event) => {
    const msg = String(event.payload || "");
    if (msg && els.uploadStatusText) {
      els.uploadProgressRow?.classList.remove("hidden");
      els.uploadStatusText.textContent = msg;
    }
  });

  window.MotionStudio = {
    async onActivate() {
      await initIfNeeded();
      syncBusinessSelect();
      syncMotionBrowserProfileUi();
      renderSidebar();
    },
    onSharedStateChanged() {
      if (!mState.initialized) return;
      renderMotionLlmSelectors();
      syncBusinessSelect();
      syncMotionBrowserProfileUi();
      renderSidebar();
    },
    async openProject(id) {
      await initIfNeeded();
      await loadProjects();
      if (id) selectProject(id);
    },
    openGuide: openGuideModal,
  };
})();
