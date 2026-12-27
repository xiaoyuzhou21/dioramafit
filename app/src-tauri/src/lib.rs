//! dioramafit desktop shell.
//!
//! The actual generation is done by the bundled `dioramafit` CLI sidecar
//! (the same zero-dependency binary as the command-line release). This
//! crate only validates input, runs the sidecar, and hands the resulting
//! GLB/PNG paths back to the frontend. Nothing here touches the network.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

const THEMES: [&str; 5] = ["harbor-night", "forest-day", "desert", "snow", "autumn"];
const MIN_SIZE: u32 = 7;
const MAX_SIZE: u32 = 21;

#[derive(Serialize)]
struct GenerateResult {
    glb_path: String,
    png_path: String,
    output_dir: String,
    /// The CLI's `--json` manifest, passed through untouched so the UI
    /// can show box/triangle/house counts without re-deriving them.
    manifest: serde_json::Value,
}

fn sidecar_name() -> &'static str {
    if cfg!(windows) {
        "dioramafit.exe"
    } else {
        "dioramafit"
    }
}

/// Locate the generator binary.
///
/// Order: `DIORAMAFIT_CLI` override (debugging), then the sidecar that
/// Tauri places next to the app executable in packaged builds, then the
/// repository's own release build for `tauri dev` from a checkout
/// (`app/src-tauri` -> `../../target/release/dioramafit`).
fn sidecar_path() -> Result<PathBuf, String> {
    if let Ok(raw) = std::env::var("DIORAMAFIT_CLI") {
        let path = PathBuf::from(raw.trim());
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "环境变量 DIORAMAFIT_CLI 指向的文件不存在：{}",
            path.display()
        ));
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join(sidecar_name());
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/release")
        .join(sidecar_name());
    if dev.is_file() {
        return Ok(dev);
    }

    Err(
        "找不到打包的 dioramafit 生成器。开发时请先在仓库根目录跑 cargo build --release，\
         或把 CLI 复制到 app/src-tauri/binaries/ 并按 dioramafit-<target-triple> 命名。"
            .to_string(),
    )
}

fn resolve_default_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let downloads = app
        .path()
        .download_dir()
        .map_err(|e| format!("找不到系统的下载目录：{e}"))?;
    Ok(downloads.join("dioramafit"))
}

/// The folder generation writes to when the user has not picked one:
/// `~/Downloads/dioramafit` (platform equivalent).
#[tauri::command]
fn default_output_dir(app: AppHandle) -> Result<String, String> {
    Ok(resolve_default_dir(&app)?.to_string_lossy().into_owned())
}

fn run_generate(
    cli: PathBuf,
    seed: u64,
    theme: String,
    size: u32,
    output_dir: PathBuf,
) -> Result<GenerateResult, String> {
    std::fs::create_dir_all(&output_dir)
        .map_err(|e| format!("建不了输出文件夹 {}：{e}", output_dir.display()))?;

    let stem = format!("seed-{seed}-{theme}");
    let glb_path = output_dir.join(format!("{stem}.glb"));
    let png_path = output_dir.join(format!("{stem}.png"));

    let output = Command::new(&cli)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--theme")
        .arg(&theme)
        .arg("--size")
        .arg(size.to_string())
        .arg("-o")
        .arg(&glb_path)
        .arg("--preview")
        .arg(&png_path)
        .arg("--json")
        .output()
        .map_err(|e| format!("启动生成器失败（{}）：{e}", cli.display()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("退出码 {:?}", output.status.code())
        } else {
            stderr
        };
        return Err(format!("生成失败：{detail}"));
    }

    // Never report success on the sidecar's word alone: both files must
    // exist and be non-empty before the UI shows a preview.
    for path in [&glb_path, &png_path] {
        match std::fs::metadata(path) {
            Ok(meta) if meta.len() > 0 => {}
            Ok(_) => return Err(format!("生成器说成功了，但文件是空的：{}", path.display())),
            Err(e) => {
                return Err(format!(
                    "生成器说成功了，但找不到文件 {}：{e}",
                    path.display()
                ))
            }
        }
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let manifest: serde_json::Value = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("生成器输出的 JSON 看不懂：{e}"))?;

    Ok(GenerateResult {
        glb_path: glb_path.to_string_lossy().into_owned(),
        png_path: png_path.to_string_lossy().into_owned(),
        output_dir: output_dir.to_string_lossy().into_owned(),
        manifest,
    })
}

/// Generate one island. `seed` arrives as a string so the full u64 range
/// survives the trip through JavaScript numbers. `output_dir` is the
/// folder the user picked in the dialog, or `None` for the default
/// `~/Downloads/dioramafit`.
#[tauri::command]
async fn generate(
    app: AppHandle,
    seed: String,
    theme: String,
    size: u32,
    output_dir: Option<String>,
) -> Result<GenerateResult, String> {
    let seed_raw = seed.trim();
    if seed_raw.is_empty() || !seed_raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err("种子得是一串数字（非负整数），比如 42。".to_string());
    }
    let seed: u64 = seed_raw
        .parse()
        .map_err(|_| "这个种子太大了，超出了 64 位整数的范围。".to_string())?;

    if !THEMES.contains(&theme.as_str()) {
        return Err(format!(
            "没这个主题：{theme}（可选：{}）",
            THEMES.join("、")
        ));
    }
    if !(MIN_SIZE..=MAX_SIZE).contains(&size) {
        return Err(format!(
            "大小得在 {MIN_SIZE} 到 {MAX_SIZE} 之间，现在是 {size}。"
        ));
    }

    let output_dir = match output_dir.filter(|s| !s.trim().is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => resolve_default_dir(&app)?,
    };
    let cli = sidecar_path()?;

    // The static asset-protocol scope in tauri.conf.json only covers
    // ~/Downloads/dioramafit, so the preview image can be shown without
    // opening the whole disk to the webview. If the user picked a custom
    // folder, grant that one directory at runtime instead of widening
    // the static scope for everybody.
    let _ = app
        .asset_protocol_scope()
        .allow_directory(&output_dir, true);

    tauri::async_runtime::spawn_blocking(move || run_generate(cli, seed, theme, size, output_dir))
        .await
        .map_err(|e| format!("生成任务意外中断：{e}"))?
}

/// Open the output folder in Finder / Explorer / the Linux file manager.
#[tauri::command]
fn open_folder(app: AppHandle, path: String) -> Result<(), String> {
    let dir = PathBuf::from(&path);
    if !dir.is_dir() {
        return Err(format!("这个文件夹不存在了：{}", dir.display()));
    }
    app.opener()
        .open_path(dir.to_string_lossy().as_ref(), None::<&str>)
        .map_err(|e| format!("打开文件夹失败：{e}"))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            generate,
            open_folder,
            default_output_dir
        ])
        .run(tauri::generate_context!())
        .expect("error while running dioramafit app");
}
