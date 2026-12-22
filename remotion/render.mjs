import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import crypto from "node:crypto";
import { fileURLToPath } from "node:url";
import { bundle } from "@remotion/bundler";
import { renderMedia, selectComposition } from "@remotion/renderer";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith("--") && i + 1 < argv.length) {
      out[a.slice(2)] = argv[++i];
    }
  }
  return out;
}

function hashSourceDir(srcDir) {
  const hash = crypto.createHash("sha256");
  const files = fs.readdirSync(srcDir).sort();
  for (const name of files) {
    const full = path.join(srcDir, name);
    if (fs.statSync(full).isFile()) {
      hash.update(name);
      hash.update(fs.readFileSync(full));
    }
  }
  return hash.digest("hex").slice(0, 12);
}

function startLocalMediaServer(fileMap) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const reqUrl = new URL(req.url || "/", "http://127.0.0.1");
      const filePath = fileMap.get(reqUrl.pathname);
      if (!filePath || !fs.existsSync(filePath)) {
        res.statusCode = 404;
        res.end("Not found");
        return;
      }
      const stat = fs.statSync(filePath);
      const ext = path.extname(filePath).toLowerCase();
      const mimeMap = {
        ".webm": "video/webm",
        ".mov": "video/quicktime",
        ".png": "image/png",
        ".jpg": "image/jpeg",
        ".jpeg": "image/jpeg",
        ".webp": "image/webp",
        ".gif": "image/gif",
        ".svg": "image/svg+xml",
        ".mp3": "audio/mpeg",
        ".wav": "audio/wav",
        ".m4a": "audio/mp4",
        ".aac": "audio/aac",
        ".ogg": "audio/ogg",
      };
      const mime = mimeMap[ext] || "video/mp4";
      const range = req.headers.range;
      res.setHeader("Accept-Ranges", "bytes");
      res.setHeader("Content-Type", mime);
      res.setHeader("Access-Control-Allow-Origin", "*");

      if (range) {
        const m = /^bytes=(\d+)-(\d*)$/.exec(range);
        if (!m) {
          res.statusCode = 416;
          res.end();
          return;
        }
        const start = Number(m[1]);
        const end = m[2] ? Math.min(Number(m[2]), stat.size - 1) : stat.size - 1;
        if (start >= stat.size || end < start) {
          res.statusCode = 416;
          res.end();
          return;
        }
        res.statusCode = 206;
        res.setHeader("Content-Range", `bytes ${start}-${end}/${stat.size}`);
        res.setHeader("Content-Length", String(end - start + 1));
        fs.createReadStream(filePath, { start, end }).pipe(res);
      } else {
        res.statusCode = 200;
        res.setHeader("Content-Length", String(stat.size));
        fs.createReadStream(filePath).pipe(res);
      }
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, port: addr.port });
    });
  });
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const specPath = args.spec;
  const outPath = args.out;
  const browserExecutable = args.browser || undefined;
  const cacheBase = args["cache-dir"] || path.join(__dirname, ".cache");

  if (!specPath || !outPath) {
    console.error("Usage: node render.mjs --spec <spec.json> --out <output.mp4> [--composition <id>] [--browser <chrome>] [--cache-dir <dir>]");
    process.exit(1);
  }

  const spec = JSON.parse(fs.readFileSync(specPath, "utf8"));
  const compositionId = args.composition || spec.compositionId || "ShortsEditor";
  const fileMap = new Map();
  let buildInputProps = (baseUrl) => ({});

  if (compositionId === "MotionStudio") {
    let heroKey = "";
    if (spec.heroImagePath && fs.existsSync(spec.heroImagePath)) {
      heroKey = `/img_hero${path.extname(spec.heroImagePath) || ".png"}`;
      fileMap.set(heroKey, spec.heroImagePath);
    }
    let audioKey = "";
    if (spec.audioPath && fs.existsSync(spec.audioPath)) {
      audioKey = `/audio_main${path.extname(spec.audioPath) || ".mp3"}`;
      fileMap.set(audioKey, spec.audioPath);
    }
    const items = (Array.isArray(spec.items) ? spec.items : []).map((it, idx) => {
      let itemKey = "";
      if (it.imagePath && fs.existsSync(it.imagePath)) {
        itemKey = `/img_item_${idx}${path.extname(it.imagePath) || ".png"}`;
        fileMap.set(itemKey, it.imagePath);
      }
      return {
        name: String(it.name || ""),
        tag: String(it.tag || ""),
        price: String(it.price || ""),
        bg_color: String(it.bg_color || "#1E293B"),
        _key: itemKey,
      };
    });
    const scenesSpec = (Array.isArray(spec.scenes) ? spec.scenes : []).map((sc, sIdx) => {
      let scHeroKey = "";
      if (sc.heroImagePath && fs.existsSync(sc.heroImagePath)) {
        scHeroKey = `/img_sc_${sIdx}${path.extname(sc.heroImagePath) || ".png"}`;
        fileMap.set(scHeroKey, sc.heroImagePath);
      }
      const scItems = (Array.isArray(sc.items) ? sc.items : []).map((it, iIdx) => {
        let ik = "";
        if (it.imagePath && fs.existsSync(it.imagePath)) {
          ik = `/img_sc_${sIdx}_${iIdx}${path.extname(it.imagePath) || ".png"}`;
          fileMap.set(ik, it.imagePath);
        }
        return {
          name: String(it.name || ""),
          tag: String(it.tag || ""),
          price: String(it.price || ""),
          bg_color: String(it.bg_color || "#1E293B"),
          _key: ik,
        };
      });
      return {
        id: String(sc.id || `sc_${sIdx}`),
        effectType: String(sc.effectType || sc.effect_type || "hero_reveal"),
        durationSec: Number(sc.durationSec ?? sc.duration_sec) || 3,
        transition: String(sc.transition || "crossfade"),
        bgFx: String(sc.bgFx || sc.bg_fx || "auto"),
        overlayFx: Array.isArray(sc.overlayFx ?? sc.overlay_fx) ? (sc.overlayFx ?? sc.overlay_fx).map(String) : [],
        textAnim: String(sc.textAnim || sc.text_anim || "spring_up"),
        cameraMotion: String(sc.cameraMotion || sc.camera_motion || "none"),
        statValue: String(sc.statValue ?? sc.stat_value ?? ""),
        statLabel: String(sc.statLabel ?? sc.stat_label ?? ""),
        eyebrow: String(sc.eyebrow || ""),
        headline: String(sc.headline || ""),
        subheadline: String(sc.subheadline || ""),
        ctaText: String(sc.ctaText ?? sc.cta_text ?? ""),
        primaryColor: sc.primaryColor || sc.primary_color || undefined,
        secondaryColor: sc.secondaryColor || sc.secondary_color || undefined,
        accentColor: sc.accentColor || sc.accent_color || undefined,
        textColor: sc.textColor || sc.text_color || undefined,
        _heroKey: scHeroKey,
        beatWords: Array.isArray(sc.beatWords ?? sc.beat_words) ? (sc.beatWords ?? sc.beat_words).map(String) : [],
        callouts: Array.isArray(sc.callouts) ? sc.callouts : [],
        originalPrice: String(sc.originalPrice ?? sc.original_price ?? ""),
        salePrice: String(sc.salePrice ?? sc.sale_price ?? ""),
        discountBadge: String(sc.discountBadge ?? sc.discount_badge ?? ""),
        marqueeText: String(sc.marqueeText ?? sc.marquee_text ?? ""),
        _items: scItems,
      };
    });
    buildInputProps = (baseUrl) => ({
      templateId: spec.templateId || "hero_reveal",
      aspectRatio: spec.aspectRatio || "9:16",
      durationSec: Number(spec.durationSec) || 6,
      fps: Number(spec.fps) || 30,
      bgFx: String(spec.bgFx || spec.bg_fx || "auto"),
      overlayFx: Array.isArray(spec.overlayFx ?? spec.overlay_fx) ? (spec.overlayFx ?? spec.overlay_fx).map(String) : [],
      textAnim: String(spec.textAnim || spec.text_anim || "spring_up"),
      cameraMotion: String(spec.cameraMotion || spec.camera_motion || "none"),
      statValue: String(spec.statValue ?? spec.stat_value ?? ""),
      statLabel: String(spec.statLabel ?? spec.stat_label ?? ""),
      headline: String(spec.headline || ""),
      subheadline: String(spec.subheadline || ""),
      eyebrow: String(spec.eyebrow || ""),
      ctaText: String(spec.ctaText || ""),
      brandName: String(spec.brandName || ""),
      disclaimer: String(spec.disclaimer || ""),
      primaryColor: String(spec.primaryColor || "#1E293B"),
      secondaryColor: String(spec.secondaryColor || "#0F172A"),
      accentColor: String(spec.accentColor || "#F59E0B"),
      textColor: String(spec.textColor || "#FFFFFF"),
      heroImageUrl: heroKey ? `${baseUrl}${heroKey}` : "",
      audioUrl: audioKey ? `${baseUrl}${audioKey}` : "",
      audioVolume: Number(spec.audioVolume ?? 1),
      beatWords: Array.isArray(spec.beatWords) ? spec.beatWords.map(String) : [],
      callouts: Array.isArray(spec.callouts) ? spec.callouts : [],
      originalPrice: String(spec.originalPrice || ""),
      salePrice: String(spec.salePrice || ""),
      discountBadge: String(spec.discountBadge || ""),
      marqueeText: String(spec.marqueeText || ""),
      items: items.map(({ _key, ...rest }) => ({
        ...rest,
        imageUrl: _key ? `${baseUrl}${_key}` : "",
      })),
      scenes: scenesSpec.length
        ? scenesSpec.map(({ _heroKey, _items, ...rest }) => ({
            ...rest,
            heroImageUrl: _heroKey ? `${baseUrl}${_heroKey}` : "",
            items: _items.map(({ _key, ...it }) => ({
              ...it,
              imageUrl: _key ? `${baseUrl}${_key}` : "",
            })),
          }))
        : undefined,
    });
  } else {
    const scenesInput = [];
    (spec.scenes || []).forEach((sc, idx) => {
      const key = `/scene_${idx}${path.extname(sc.videoPath || ".mp4") || ".mp4"}`;
      if (sc.videoPath && fs.existsSync(sc.videoPath)) {
        fileMap.set(key, sc.videoPath);
      }
      scenesInput.push({
        videoUrl: fileMap.has(key) ? key : "",
        durationSec: Number(sc.durationSec) || 5,
        subtitleText: String(sc.subtitleText || ""),
        hookText: String(sc.hookText || ""),
        trimStartSec: Number(sc.trimStartSec) || 0,
        trimEndSec: Number(sc.trimEndSec) || 0,
        subtitleCues: Array.isArray(sc.subtitleCues) ? sc.subtitleCues : [],
      });
    });
    buildInputProps = (baseUrl) => ({
      aspectRatio: spec.aspectRatio || "9:16",
      fps: Number(spec.fps) || 30,
      scenes: scenesInput.map((sc) => ({
        ...sc,
        videoUrl: sc.videoUrl ? `${baseUrl}${sc.videoUrl}` : "",
      })),
      config: spec.config || {},
    });
  }

  const { server, port } = await startLocalMediaServer(fileMap);
  try {
    const baseUrl = `http://127.0.0.1:${port}`;
    const inputProps = buildInputProps(baseUrl);

    const srcDir = path.join(__dirname, "src");
    const entryPoint = path.join(srcDir, "index.ts");
    const srcHash = hashSourceDir(srcDir);
    const bundleDir = path.join(cacheBase, `bundle-${srcHash}`);

    let serveUrl = bundleDir;
    if (!fs.existsSync(path.join(bundleDir, "index.html"))) {
      console.log("PROGRESS:5:리모션 번들 준비 중...");
      fs.mkdirSync(cacheBase, { recursive: true });
      serveUrl = await bundle({
        entryPoint,
        outDir: bundleDir,
        onProgress: (p) => {
          const pct = Math.min(25, 5 + Math.round(p * 0.2));
          console.log(`PROGRESS:${pct}:리모션 번들 준비 중... (${p}%)`);
        },
      });
    } else {
      console.log("PROGRESS:20:캐시된 리모션 번들 로드 완료");
    }

    const composition = await selectComposition({
      serveUrl,
      id: compositionId,
      inputProps,
      browserExecutable,
    });

    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    let lastPct = -1;
    await renderMedia({
      composition,
      serveUrl,
      codec: "h264",
      audioCodec: "aac",
      pixelFormat: "yuv420p",
      outputLocation: outPath,
      inputProps,
      browserExecutable,
      onProgress: ({ progress }) => {
        const pct = 25 + Math.round(progress * 74);
        if (pct !== lastPct) {
          lastPct = pct;
          console.log(`PROGRESS:${pct}:리모션 렌더링 중... (${Math.round(progress * 100)}%)`);
        }
      },
    });
    console.log("PROGRESS:100:리모션 렌더링 완료!");
  } finally {
    server.close();
  }
}

main().catch((err) => {
  console.error("REMOTION_RENDER_ERROR:", err?.stack || err?.message || String(err));
  process.exit(1);
});
