import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import http from "node:http";
import { spawn } from "node:child_process";
import { once } from "node:events";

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

function placeholderSvgDataUri(label = "IMAGE") {
  const safe = String(label).replace(/[<>&"]/g, "");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="960" viewBox="0 0 960 960"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#1e293b"/><stop offset="100%" stop-color="#0f172a"/></linearGradient></defs><rect width="960" height="960" fill="url(#g)"/><rect x="64" y="64" width="832" height="832" rx="40" fill="none" stroke="#ffffff" stroke-opacity="0.14" stroke-width="2"/><text x="480" y="490" text-anchor="middle" fill="#ffffff" fill-opacity="0.45" font-family="sans-serif" font-size="36" font-weight="700" letter-spacing="4">${safe}</text></svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function mimeForExt(ext) {
  const map = {
    ".png": "image/png",
    ".jpg": "image/jpeg",
    ".jpeg": "image/jpeg",
    ".webp": "image/webp",
    ".gif": "image/gif",
    ".svg": "image/svg+xml",
    ".avif": "image/avif",
    ".mp3": "audio/mpeg",
    ".wav": "audio/wav",
    ".m4a": "audio/mp4",
    ".aac": "audio/aac",
    ".ogg": "audio/ogg",
    ".mp4": "video/mp4",
    ".webm": "video/webm",
  };
  return map[ext.toLowerCase()] || "application/octet-stream";
}

function findExecutable(explicitPath, candidates) {
  if (explicitPath && fs.existsSync(explicitPath)) return explicitPath;
  for (const c of candidates) {
    if (c && fs.existsSync(c)) return c;
  }
  return null;
}

function findChromeBin(explicitPath) {
  const candidates =
    process.platform === "darwin"
      ? [
          "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
          "/Applications/Chromium.app/Contents/MacOS/Chromium",
          "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
          "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        ]
      : process.platform === "win32"
        ? [
            "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
            "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
            "C:\\Program Files\\Microsoft\\Edge\\Application\\msedge.exe",
          ]
        : [
            "/usr/bin/google-chrome",
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
          ];
  return findExecutable(explicitPath, candidates);
}

function findFfmpegBin(explicitPath) {
  const candidates = [
    "/opt/homebrew/bin/ffmpeg",
    "/usr/local/bin/ffmpeg",
    "/usr/bin/ffmpeg",
    "C:\\ffmpeg\\bin\\ffmpeg.exe",
  ];
  // Check bundled Remotion compositor ffmpeg as fallback.
  const searchRoots = [
    path.join(process.cwd(), "node_modules", "@remotion"),
    path.join(process.cwd(), "..", "node_modules", "@remotion"),
  ];
  for (const root of searchRoots) {
    if (!fs.existsSync(root)) continue;
    try {
      for (const entry of fs.readdirSync(root)) {
        if (!entry.startsWith("compositor-")) continue;
        const bin = path.join(root, entry, process.platform === "win32" ? "ffmpeg.exe" : "ffmpeg");
        if (fs.existsSync(bin)) candidates.push(bin);
      }
    } catch (_) {}
  }
  return findExecutable(explicitPath, candidates) || "ffmpeg";
}

function injectBridgeAndAssets(htmlCode, assetUrlMap, width, height) {
  let out = String(htmlCode || "");
  out = out.replace(/\{\{\s*(IMG_\d+)\s*\}\}/g, (_m, slot) => {
    return assetUrlMap.get(slot) || placeholderSvgDataUri(slot);
  });
  const bridgeScript = `<script>
(function(){
  if (typeof window.seek !== "function" && typeof seek === "function") {
    window.seek = seek;
  }
  if (typeof window.seek !== "function") {
    window.seek = function(){};
  }
  try {
    document.documentElement.style.margin = "0";
    document.documentElement.style.padding = "0";
    document.documentElement.style.overflow = "hidden";
    document.documentElement.style.width = "${width}px";
    document.documentElement.style.height = "${height}px";
    if (document.body) {
      document.body.style.margin = "0";
      document.body.style.padding = "0";
      document.body.style.overflow = "hidden";
      document.body.style.width = "${width}px";
      document.body.style.height = "${height}px";
    }
  } catch (_) {}
})();
</script>`;
  if (/<\/body>/i.test(out)) {
    out = out.replace(/<\/body>/i, `${bridgeScript}\n</body>`);
  } else {
    out += `\n${bridgeScript}`;
  }
  return out;
}

function startLocalServer(htmlContent, fileMap) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const url = new URL(req.url || "/", "http://127.0.0.1");
      if (url.pathname === "/scene.html" || url.pathname === "/") {
        const buf = Buffer.from(htmlContent, "utf8");
        res.statusCode = 200;
        res.setHeader("Content-Type", "text/html; charset=utf-8");
        res.setHeader("Content-Length", String(buf.length));
        res.setHeader("Cache-Control", "no-store");
        res.end(buf);
        return;
      }
      const filePath = fileMap.get(url.pathname);
      if (!filePath || !fs.existsSync(filePath)) {
        res.statusCode = 404;
        res.end("Not found");
        return;
      }
      const stat = fs.statSync(filePath);
      const mime = mimeForExt(path.extname(filePath));
      res.setHeader("Accept-Ranges", "bytes");
      res.setHeader("Content-Type", mime);
      res.setHeader("Access-Control-Allow-Origin", "*");
      const range = req.headers.range;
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
      resolve({ server, port: server.address().port });
    });
  });
}

function launchChrome(chromeBin, userDataDir, width, height) {
  return new Promise((resolve, reject) => {
    const args = [
      "--headless=new",
      "--remote-debugging-port=0",
      `--user-data-dir=${userDataDir}`,
      "--no-first-run",
      "--no-default-browser-check",
      "--hide-scrollbars",
      "--mute-audio",
      "--disable-background-timer-throttling",
      "--disable-renderer-backgrounding",
      "--disable-backgrounding-occluded-windows",
      "--autoplay-policy=no-user-gesture-required",
      "--disable-gpu-sandbox",
      "--enable-webgl",
      "--ignore-gpu-blocklist",
      `--window-size=${width},${height}`,
      "about:blank",
    ];
    const child = spawn(chromeBin, args, { stdio: ["ignore", "ignore", "pipe"] });
    let stderrBuf = "";
    let settled = false;
    const timer = setTimeout(() => {
      if (settled) return;
      settled = true;
      try { child.kill("SIGKILL"); } catch (_) {}
      reject(new Error(`Chrome DevTools 시작 시간 초과 (15초). stderr: ${stderrBuf.slice(0, 400)}`));
    }, 15000);

    child.on("error", (err) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      reject(err);
    });
    child.on("exit", (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      reject(new Error(`Chrome 조기 종료 (code=${code}). stderr: ${stderrBuf.slice(0, 400)}`));
    });
    child.stderr.setEncoding("utf8");
    child.stderr.on("data", (chunk) => {
      stderrBuf += chunk;
      const m = /DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)\//.exec(stderrBuf);
      if (m && !settled) {
        settled = true;
        clearTimeout(timer);
        resolve({ child, port: Number(m[1]) });
      }
    });
  });
}

async function connectCdp(port) {
  let wsUrl = "";
  for (let i = 0; i < 20; i++) {
    try {
      const resp = await fetch(`http://127.0.0.1:${port}/json/list`);
      const list = await resp.json();
      const page = Array.isArray(list) ? list.find((t) => t.type === "page" && t.webSocketDebuggerUrl) : null;
      if (page) {
        wsUrl = page.webSocketDebuggerUrl;
        break;
      }
      const created = await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" });
      if (created.ok) {
        const obj = await created.json();
        if (obj.webSocketDebuggerUrl) {
          wsUrl = obj.webSocketDebuggerUrl;
          break;
        }
      }
    } catch (_) {}
    await new Promise((r) => setTimeout(r, 150));
  }
  if (!wsUrl) {
    throw new Error("Chrome CDP 페이지 WebSocket URL을 찾지 못했습니다.");
  }

  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", (ev) => reject(new Error(`CDP WebSocket 오류: ${ev.message || "unknown"}`)), { once: true });
  });

  let nextId = 1;
  const pending = new Map();
  const listeners = new Map();

  ws.addEventListener("message", (ev) => {
    const data = typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString("utf8");
    const msg = JSON.parse(data);
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(`CDP ${msg.error.code || ""}: ${msg.error.message || JSON.stringify(msg.error)}`));
      else resolve(msg.result);
    } else if (msg.method && listeners.has(msg.method)) {
      for (const fn of listeners.get(msg.method)) fn(msg.params);
    }
  });

  function send(method, params = {}) {
    const id = nextId++;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  }

  function onceEvent(method, timeoutMs = 15000) {
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        off();
        reject(new Error(`CDP 이벤트 대기 시간 초과: ${method}`));
      }, timeoutMs);
      const handler = (params) => {
        clearTimeout(timer);
        off();
        resolve(params);
      };
      const off = () => {
        const arr = listeners.get(method) || [];
        const idx = arr.indexOf(handler);
        if (idx >= 0) arr.splice(idx, 1);
      };
      if (!listeners.has(method)) listeners.set(method, []);
      listeners.get(method).push(handler);
    });
  }

  function close() {
    try { ws.close(); } catch (_) {}
  }

  return { send, onceEvent, close };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  const specPath = args.spec;
  const outPath = args.out;
  if (!specPath || !outPath) {
    console.error("Usage: node render-html.mjs --spec <spec.json> --out <output.mp4> [--chrome <path>] [--ffmpeg <path>]");
    process.exit(1);
  }

  const spec = JSON.parse(fs.readFileSync(specPath, "utf8"));
  const htmlCode = String(spec.htmlCode || "");
  if (!htmlCode.trim()) {
    throw new Error("htmlCode가 비어 있습니다.");
  }

  const width = Math.max(320, Math.min(3840, Number(spec.width) || 1080));
  const height = Math.max(320, Math.min(3840, Number(spec.height) || 1920));
  const durationSec = Math.max(1, Math.min(60, Number(spec.durationSec) || 8));
  const fps = Number(spec.fps) === 60 ? 60 : 30;
  const subframes = Math.max(1, Math.min(4, Math.round(Number(spec.motionBlurSubframes) || 1)));
  const audioVolume = Math.max(0, Math.min(1.5, Number(spec.audioVolume ?? 1)));

  const chromeBin = findChromeBin(args.chrome);
  if (!chromeBin) {
    throw new Error("Chrome 실행 파일을 찾을 수 없습니다. Chrome을 설치하거나 --chrome 경로를 지정해 주세요.");
  }
  const ffmpegBin = findFfmpegBin(args.ffmpeg);

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "bp-html-motion-"));
  let server = null;
  let chrome = null;
  let cdp = null;
  let ffmpeg = null;

  try {
    console.log("PROGRESS:5:로컬 자산 서버 준비 중...");
    const fileMap = new Map();
    const assets = Array.isArray(spec.assets) ? spec.assets : [];

    const preparedAssets = assets
      .filter((a) => a && a.slot && a.path && fs.existsSync(a.path))
      .map((a) => {
        const ext = path.extname(a.path) || ".png";
        const key = `/asset_${String(a.slot).replace(/[^A-Za-z0-9_-]/g, "")}${ext}`;
        fileMap.set(key, a.path);
        return { slot: a.slot, key };
      });

    // Dynamic host replacement using actual bound port.
    let currentPort = 0;
    const htmlWithTokens = injectBridgeAndAssets(
      htmlCode,
      new Map(preparedAssets.map((a) => [a.slot, `__BP_HOST__${a.key}`])),
      width,
      height
    );
    const finalHtmlServer = http.createServer((req, res) => {
      const url = new URL(req.url || "/", "http://127.0.0.1");
      if (url.pathname === "/scene.html" || url.pathname === "/") {
        const renderedHtml = htmlWithTokens.replaceAll("__BP_HOST__", `http://127.0.0.1:${currentPort}`);
        const buf = Buffer.from(renderedHtml, "utf8");
        res.statusCode = 200;
        res.setHeader("Content-Type", "text/html; charset=utf-8");
        res.setHeader("Content-Length", String(buf.length));
        res.setHeader("Cache-Control", "no-store");
        res.end(buf);
        return;
      }
      const fp = fileMap.get(url.pathname);
      if (!fp || !fs.existsSync(fp)) {
        res.statusCode = 404;
        res.end("Not found");
        return;
      }
      const stat = fs.statSync(fp);
      res.statusCode = 200;
      res.setHeader("Content-Type", mimeForExt(path.extname(fp)));
      res.setHeader("Content-Length", String(stat.size));
      res.setHeader("Access-Control-Allow-Origin", "*");
      fs.createReadStream(fp).pipe(res);
    });
    await new Promise((resolve, reject) => {
      finalHtmlServer.on("error", reject);
      finalHtmlServer.listen(0, "127.0.0.1", resolve);
    });
    server = finalHtmlServer;
    currentPort = server.address().port;
    const sceneUrl = `http://127.0.0.1:${currentPort}/scene.html`;

    console.log("PROGRESS:12:헤드리스 Chrome 실행 중...");
    const launched = await launchChrome(chromeBin, path.join(tmpDir, "chrome-profile"), width, height);
    chrome = launched.child;
    cdp = await connectCdp(launched.port);

    await cdp.send("Page.enable");
    await cdp.send("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });

    const loadedPromise = cdp.onceEvent("Page.loadEventFired", 15000);
    await cdp.send("Page.navigate", { url: sceneUrl });
    await loadedPromise;

    console.log("PROGRESS:18:폰트·이미지 디코딩 대기 중...");
    await cdp.send("Runtime.evaluate", {
      expression: `(async () => {
        const timeout = (ms) => new Promise((r) => setTimeout(r, ms));
        const waitFonts = (document.fonts && document.fonts.ready) ? document.fonts.ready.catch(() => {}) : Promise.resolve();
        const imgs = Array.from(document.querySelectorAll("img"));
        const waitImgs = Promise.all(imgs.map((img) => {
          if (img.complete && img.naturalWidth > 0) return img.decode ? img.decode().catch(() => {}) : Promise.resolve();
          return new Promise((res) => {
            img.addEventListener("load", () => (img.decode ? img.decode().catch(() => {}).then(res) : res()), { once: true });
            img.addEventListener("error", res, { once: true });
          });
        }));
        await Promise.race([Promise.all([waitFonts, waitImgs]), timeout(6000)]);
        if (typeof window.seek === "function") await Promise.resolve(window.seek(0));
        return true;
      })()`,
      awaitPromise: true,
      returnByValue: true,
    });

    let audioFile = null;
    if (spec.audioPath && fs.existsSync(spec.audioPath)) {
      audioFile = spec.audioPath;
    } else {
      console.log("PROGRESS:22:내장 사운드트랙 확인 중...");
      try {
        const audioRes = await cdp.send("Runtime.evaluate", {
          expression: `(async () => {
            if (typeof window.renderAudioWav !== "function") return null;
            try {
              const out = await Promise.resolve(window.renderAudioWav(${durationSec.toFixed(3)}));
              if (!out || typeof out !== "string") return null;
              return out;
            } catch (_) { return null; }
          })()`,
          awaitPromise: true,
          returnByValue: true,
        });
        const val = audioRes?.result?.value;
        if (typeof val === "string" && val.length > 100) {
          const b64 = val.includes("base64,") ? val.split("base64,")[1] : val;
          const wavPath = path.join(tmpDir, "synth.wav");
          fs.writeFileSync(wavPath, Buffer.from(b64, "base64"));
          if (fs.statSync(wavPath).size > 200) audioFile = wavPath;
        }
      } catch (_) {}
    }

    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    const ffArgs = [
      "-y",
      "-loglevel", "error",
      "-f", "image2pipe",
      "-vcodec", "png",
      "-framerate", String(fps * subframes),
      "-i", "pipe:0",
    ];
    if (audioFile) {
      ffArgs.push("-i", audioFile);
    }
    if (subframes > 1) {
      const weights = Array(subframes).fill(1).join(" ");
      ffArgs.push(
        "-vf",
        `tmix=frames=${subframes}:weights=${weights},select='not(mod(n-${subframes - 1},${subframes}))',setpts=N/(${fps}*TB)`
      );
    }
    ffArgs.push("-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "17", "-preset", "medium", "-r", String(fps));
    if (audioFile) {
      const af = `loudnorm=I=-14:TP=-1:LRA=11,volume=${audioVolume.toFixed(3)}`;
      ffArgs.push("-map", "0:v:0", "-map", "1:a:0", "-c:a", "aac", "-b:a", "192k", "-af", af, "-t", durationSec.toFixed(3), "-shortest");
    }
    ffArgs.push("-movflags", "+faststart", outPath);

    ffmpeg = spawn(ffmpegBin, ffArgs, { stdio: ["pipe", "ignore", "pipe"] });
    let ffStderr = "";
    ffmpeg.stderr.setEncoding("utf8");
    ffmpeg.stderr.on("data", (chunk) => {
      if (ffStderr.length < 4000) ffStderr += chunk;
    });
    const ffExitPromise = new Promise((resolve, reject) => {
      ffmpeg.on("error", reject);
      ffmpeg.on("exit", (code) => {
        if (code === 0) resolve();
        else reject(new Error(`FFmpeg 종료 오류 (code=${code}): ${ffStderr.trim()}`));
      });
    });

    const totalFrames = Math.max(1, Math.round(durationSec * fps));
    const reportStep = Math.max(1, Math.floor(totalFrames / 40));

    for (let f = 0; f < totalFrames; f++) {
      for (let s = 0; s < subframes; s++) {
        const subOffset = subframes === 1 ? 0 : (s / subframes) * 0.65;
        const t = Math.min(durationSec, Math.max(0, (f + subOffset) / fps));
        await cdp.send("Runtime.evaluate", {
          expression: `Promise.resolve(window.seek(${t.toFixed(6)})).then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))))`,
          awaitPromise: true,
        });
        const shot = await cdp.send("Page.captureScreenshot", {
          format: "png",
          fromSurface: true,
        });
        const buf = Buffer.from(shot.data, "base64");
        if (!ffmpeg.stdin.write(buf)) {
          await once(ffmpeg.stdin, "drain");
        }
      }
      if (f === 0 || (f + 1) % reportStep === 0 || f === totalFrames - 1) {
        const pct = 25 + Math.round(((f + 1) / totalFrames) * 73);
        console.log(`PROGRESS:${pct}:프레임 렌더링 중... (${f + 1}/${totalFrames}${subframes > 1 ? ` · ${subframes}x 모션블러` : ""})`);
      }
    }

    ffmpeg.stdin.end();
    await ffExitPromise;
    console.log("PROGRESS:100:MP4 렌더링 완료!");
  } finally {
    if (cdp) cdp.close();
    if (chrome) {
      try { chrome.kill("SIGKILL"); } catch (_) {}
    }
    if (server) {
      try { server.close(); } catch (_) {}
    }
    try { fs.rmSync(tmpDir, { recursive: true, force: true }); } catch (_) {}
  }
}

main().catch((err) => {
  console.error("HTML_RENDER_ERROR:", err?.stack || err?.message || String(err));
  process.exit(1);
});
