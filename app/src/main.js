// dioramafit 桌面 App 前端：纯 HTML/CSS/JS，没有构建步骤。
// 真正的生成在 Rust 侧 command 里（调用打包的 CLI sidecar），
// 这里只负责收参数、显示预览和路径。
"use strict";

const tauri = window.__TAURI__ || null;
const invoke = tauri && tauri.core ? tauri.core.invoke : null;
const convertFileSrc =
  tauri && tauri.core ? tauri.core.convertFileSrc : null;

const $ = (id) => document.getElementById(id);
const seedInput = $("seed");
const sizeInput = $("size");
const sizeOut = $("size-out");
const outdirEl = $("outdir");
const statusEl = $("status");
const errorEl = $("error");
const generateBtn = $("generate");
const resultEl = $("result");

let customDir = null; // 用户自己选的文件夹；null = 默认下载目录/dioramafit
let lastOutputDir = null;

function setStatus(text) {
  statusEl.textContent = text || "";
}

function setError(text) {
  if (text) {
    errorEl.textContent = text;
    errorEl.hidden = false;
  } else {
    errorEl.textContent = "";
    errorEl.hidden = true;
  }
}

function formatBytes(n) {
  if (typeof n !== "number" || !isFinite(n)) return "";
  if (n < 1024) return n + " B";
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + " KB";
  return (n / 1024 / 1024).toFixed(2) + " MB";
}

function randomSeed() {
  const buf = new Uint32Array(1);
  crypto.getRandomValues(buf);
  seedInput.value = String(buf[0]);
  seedInput.focus();
  seedInput.select();
}

async function refreshDefaultDir() {
  if (!invoke) return;
  try {
    const dir = await invoke("default_output_dir");
    if (!customDir) {
      outdirEl.textContent = dir;
      outdirEl.title = dir;
    }
  } catch (e) {
    // 拿不到就保留占位文案，生成时 Rust 侧会再报具体的错。
    console.warn("default_output_dir failed", e);
  }
}

async function pickDir() {
  if (!invoke) return;
  try {
    // 直接调 dialog 插件的 command，省掉前端 npm 依赖。
    const picked = await invoke("plugin:dialog|open", {
      options: {
        directory: true,
        multiple: false,
        title: "选个放岛屿的文件夹",
      },
    });
    const dir = Array.isArray(picked) ? picked[0] : picked;
    if (dir) {
      customDir = dir;
      outdirEl.textContent = dir;
      outdirEl.title = dir;
      $("reset-dir").hidden = false;
      setStatus("好，之后生成的岛都放这儿。");
    }
  } catch (e) {
    setError("选文件夹失败：" + String(e));
  }
}

function resetDir() {
  customDir = null;
  $("reset-dir").hidden = true;
  refreshDefaultDir();
  setStatus("用回默认位置了。");
}

async function generate() {
  setError("");
  if (!invoke) {
    setError("这是在浏览器里预览界面，真生成得在桌面 App 里点。");
    return;
  }
  const seed = seedInput.value.trim();
  if (!/^\d+$/.test(seed)) {
    setError("种子得是一串数字，比如 42。拿不准就点「随机来一个」。");
    seedInput.focus();
    return;
  }
  const themeEl = document.querySelector('input[name="theme"]:checked');
  const theme = themeEl ? themeEl.value : "harbor-night";
  const size = Number(sizeInput.value);

  generateBtn.disabled = true;
  generateBtn.textContent = "正在长岛……";
  setStatus("生成中，一般一眨眼就好。");
  try {
    const result = await invoke("generate", {
      seed: seed,
      theme: theme,
      size: size,
      outputDir: customDir,
    });
    lastOutputDir = result.output_dir;
    $("glb-path").textContent = result.glb_path;
    $("png-path").textContent = result.png_path;

    const m = result.manifest || {};
    const bits = [];
    if (m.houses != null) bits.push(m.houses + " 栋房子");
    if (m.trees != null) bits.push(m.trees + " 棵树");
    if (m.boxes != null) bits.push(m.boxes + " 个方块");
    if (m.triangles != null) bits.push(m.triangles + " 个三角形");
    if (m.glb_bytes != null) bits.push("GLB " + formatBytes(m.glb_bytes));
    if (m.preview_bytes != null) bits.push("预览图 " + formatBytes(m.preview_bytes));
    $("stats").textContent =
      "种子 " + seed + " · " + theme + " · 大小 " + size +
      (bits.length ? " —— " + bits.join("、") : "");

    const img = $("preview");
    if (convertFileSrc) {
      // 加个时间戳防缓存：同一种子重新生成时文件名不变，
      // 不加的话 webview 可能还显示上一张。
      img.src = convertFileSrc(result.png_path) + "?v=" + Date.now();
    }
    resultEl.hidden = false;
    setStatus("好了，岛长出来了。文件已经写到下面这个位置。");
    resultEl.scrollIntoView({ behavior: "smooth", block: "nearest" });
  } catch (e) {
    setStatus("");
    setError(String(e));
  } finally {
    generateBtn.disabled = false;
    generateBtn.textContent = "生成这座岛";
  }
}

async function openFolder() {
  if (!invoke || !lastOutputDir) return;
  try {
    await invoke("open_folder", { path: lastOutputDir });
  } catch (e) {
    setError(String(e));
  }
}

async function copyPath(btn) {
  const target = $(btn.dataset.target);
  const text = target ? target.textContent : "";
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    btn.textContent = "复制好了";
  } catch (e) {
    btn.textContent = "复制失败，手动选吧";
  }
  setTimeout(() => { btn.textContent = "复制路径"; }, 1600);
}

sizeInput.addEventListener("input", () => {
  sizeOut.textContent = sizeInput.value;
});
$("random").addEventListener("click", randomSeed);
$("pick-dir").addEventListener("click", pickDir);
$("reset-dir").addEventListener("click", resetDir);
generateBtn.addEventListener("click", generate);
$("open-folder").addEventListener("click", openFolder);
document.querySelectorAll(".copy").forEach((btn) => {
  btn.addEventListener("click", () => copyPath(btn));
});
seedInput.addEventListener("keydown", (ev) => {
  if (ev.key === "Enter") generate();
});

if (!invoke) {
  $("not-tauri").hidden = false;
} else {
  refreshDefaultDir();
}
