//! Shared generation pipeline used by both the CLI and the MCP server.
//!
//! Order of operations is a hard rule: validate everything first, build
//! every output byte in memory, then write via temporary files renamed
//! into place. A bad parameter or a failed write never leaves a
//! half-finished diorama behind.

use std::fmt;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::glb::write_glb;
use crate::i18n::{t, Lang};
use crate::json::Value;
use crate::obj;
use crate::render::{render_preview, PREVIEW_HEIGHT, PREVIEW_WIDTH};
use crate::scene::{generate, theme_by_name, theme_names, ALGO_VERSION, MAX_SIZE, MIN_SIZE};

#[derive(Debug)]
pub enum AppError {
    /// Bad parameters: CLI exit code 2.
    Usage(String),
    /// I/O or other runtime failure: CLI exit code 1.
    Runtime(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Usage(msg) | AppError::Runtime(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for AppError {}

fn usage(msg: impl Into<String>) -> AppError {
    AppError::Usage(msg.into())
}

#[derive(Clone, Debug)]
pub struct Request {
    pub lang: Lang,
    pub seed: u64,
    pub theme: String,
    pub size: u32,
    pub out: PathBuf,
    pub preview: Option<PathBuf>,
    pub manifest: Option<PathBuf>,
}

#[derive(Debug)]
pub struct Outcome {
    pub manifest: Value,
    pub boxes: usize,
    pub triangles: u64,
    pub colors: usize,
    pub houses: u32,
    pub trees: u32,
    pub glb_bytes: usize,
    pub preview_bytes: Option<usize>,
}

/// Lexically absolute form of a path (parent canonicalised, final
/// component kept as-is) for distinctness checks.
fn normalised(path: &Path, lang: Lang) -> Result<PathBuf, AppError> {
    let file_name = path.file_name().ok_or_else(|| {
        usage(format!(
            "{}{}",
            t(lang, "输出路径无效：", "invalid output path: "),
            path.display()
        ))
    })?;
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let parent = fs::canonicalize(&parent).map_err(|_| {
        usage(format!(
            "{}{}",
            t(
                lang,
                "输出目录不存在：",
                "output directory does not exist: "
            ),
            parent.display()
        ))
    })?;
    if !parent.is_dir() {
        return Err(usage(format!(
            "{}{}",
            t(
                lang,
                "输出目录不是目录：",
                "output directory is not a directory: "
            ),
            parent.display()
        )));
    }
    Ok(parent.join(file_name))
}

fn validate_output_path(path: &Path, lang: Lang) -> Result<PathBuf, AppError> {
    let normalised = normalised(path, lang)?;
    if let Ok(meta) = fs::metadata(path) {
        if meta.is_dir() {
            return Err(usage(format!(
                "{}{}",
                t(lang, "输出路径是目录：", "output path is a directory: "),
                path.display()
            )));
        }
    }
    Ok(normalised)
}

/// Write every file via a temporary sibling, then rename them all into
/// place. On any failure the temporaries are removed and no target is
/// touched (renames happen only after every temporary is complete).
fn write_all_atomic(files: &[(PathBuf, Vec<u8>)], lang: Lang) -> Result<(), AppError> {
    let pid = std::process::id();
    let mut temps: Vec<PathBuf> = Vec::new();
    let cleanup = |temps: &[PathBuf]| {
        for temp in temps {
            let _ = fs::remove_file(temp);
        }
    };

    for (index, (target, bytes)) in files.iter().enumerate() {
        let parent = target.parent().unwrap_or_else(|| Path::new("."));
        let name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "diorama".to_string());
        let mut attempt = 0;
        let (temp_path, mut file) = loop {
            let candidate = parent.join(format!(".{name}.dioramafit-tmp-{pid}-{index}-{attempt}"));
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&candidate)
            {
                Ok(file) => break (candidate, file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 100 => {
                    attempt += 1;
                }
                Err(e) => {
                    cleanup(&temps);
                    return Err(AppError::Runtime(format!(
                        "{} {}: {e}",
                        t(
                            lang,
                            "无法在以下目录创建临时文件",
                            "cannot create temporary file in"
                        ),
                        parent.display()
                    )));
                }
            }
        };
        temps.push(temp_path.clone());
        if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
            cleanup(&temps);
            return Err(AppError::Runtime(format!(
                "{} {}: {e}",
                t(lang, "无法写入", "cannot write"),
                target.display()
            )));
        }
        drop(file);
    }

    for (temp, (target, _)) in temps.iter().zip(files.iter()) {
        if let Err(e) = fs::rename(temp, target) {
            cleanup(&temps);
            return Err(AppError::Runtime(format!(
                "{} {}: {e}",
                t(lang, "无法把输出移动到", "cannot move output into place at"),
                target.display()
            )));
        }
    }
    Ok(())
}

pub fn run(request: &Request) -> Result<Outcome, AppError> {
    let lang = request.lang;
    // ---- Validate everything before generating or writing anything. ----
    let theme = theme_by_name(&request.theme).ok_or_else(|| {
        usage(format!(
            "{} {:?}{}",
            t(lang, "未知主题", "unknown theme"),
            request.theme,
            if lang.is_zh() {
                format!("（可用主题：{}）", theme_names().join(", "))
            } else {
                format!(" (available: {})", theme_names().join(", "))
            }
        ))
    })?;
    if !(MIN_SIZE..=MAX_SIZE).contains(&request.size) {
        return Err(usage(if lang.is_zh() {
            format!(
                "尺寸必须在 {MIN_SIZE} 到 {MAX_SIZE} 之间，收到 {}",
                request.size
            )
        } else {
            format!(
                "size must be between {MIN_SIZE} and {MAX_SIZE}, got {}",
                request.size
            )
        }));
    }
    let mut targets: Vec<(&str, &PathBuf, PathBuf)> = vec![(
        t(lang, "输出文件", "output"),
        &request.out,
        validate_output_path(&request.out, lang)?,
    )];
    if let Some(preview) = &request.preview {
        targets.push((
            t(lang, "预览图", "preview"),
            preview,
            validate_output_path(preview, lang)?,
        ));
    }
    if let Some(manifest) = &request.manifest {
        targets.push((
            t(lang, "JSON 清单", "manifest"),
            manifest,
            validate_output_path(manifest, lang)?,
        ));
    }
    for a in 0..targets.len() {
        for b in a + 1..targets.len() {
            if targets[a].2 == targets[b].2 {
                return Err(usage(if lang.is_zh() {
                    format!(
                        "{}与{}路径必须是不同文件：{}",
                        targets[a].0,
                        targets[b].0,
                        targets[a].1.display()
                    )
                } else {
                    format!(
                        "{} and {} paths must be different files: {}",
                        targets[a].0,
                        targets[b].0,
                        targets[a].1.display()
                    )
                }));
            }
        }
    }

    // ---- Generate all bytes in memory. ----
    let scene = generate(request.seed, theme, request.size);
    let glb = write_glb(&scene);
    let preview = request
        .preview
        .as_ref()
        .map(|_| render_preview(&scene, PREVIEW_WIDTH, PREVIEW_HEIGHT));
    let colors = preview
        .as_ref()
        .map(|p| p.colors)
        .unwrap_or_else(|| scene.shaded_color_count());

    let mut file_list = vec![Value::str(request.out.to_string_lossy().into_owned())];
    if let Some(path) = &request.preview {
        file_list.push(Value::str(path.to_string_lossy().into_owned()));
    }
    if let Some(path) = &request.manifest {
        file_list.push(Value::str(path.to_string_lossy().into_owned()));
    }

    let manifest = obj! {
        "seed" => Value::u64(request.seed),
        "theme" => Value::str(theme.name),
        "size" => Value::u64(u64::from(request.size)),
        "algo_version" => Value::u64(u64::from(ALGO_VERSION)),
        "generator" => Value::str(concat!("dioramafit ", env!("CARGO_PKG_VERSION"))),
        "boxes" => Value::u64(scene.boxes.len() as u64),
        "triangles" => Value::u64(scene.triangles()),
        "colors" => Value::u64(colors as u64),
        "houses" => Value::u64(u64::from(scene.houses)),
        "trees" => Value::u64(u64::from(scene.trees)),
        "glb_bytes" => Value::u64(glb.len() as u64),
        "preview_bytes" => match &preview {
            Some(p) => Value::u64(p.png.len() as u64),
            None => Value::Null,
        },
        "preview_width" => match &preview {
            Some(p) => Value::u64(u64::from(p.width)),
            None => Value::Null,
        },
        "preview_height" => match &preview {
            Some(p) => Value::u64(u64::from(p.height)),
            None => Value::Null,
        },
        "files" => Value::Arr(file_list),
    };

    // ---- Write atomically. ----
    let glb_bytes = glb.len();
    let preview_bytes = preview.as_ref().map(|p| p.png.len());
    let mut files: Vec<(PathBuf, Vec<u8>)> = vec![(request.out.clone(), glb)];
    if let (Some(path), Some(p)) = (&request.preview, preview) {
        files.push((path.clone(), p.png));
    }
    if let Some(path) = &request.manifest {
        let mut text = manifest.to_json();
        text.push('\n');
        files.push((path.clone(), text.into_bytes()));
    }
    write_all_atomic(&files, lang)?;

    Ok(Outcome {
        manifest,
        boxes: scene.boxes.len(),
        triangles: scene.triangles(),
        colors,
        houses: scene.houses,
        trees: scene.trees,
        glb_bytes,
        preview_bytes,
    })
}
