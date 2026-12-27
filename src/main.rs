//! dioramafit: seeded miniature island dioramas from one command.
//!
//! Zero dependencies, no unsafe code. See `--help` for usage, `SKILL.md`
//! for agent integration, and the `mcp` subcommand for the MCP server.
//! Interface language: `--lang zh|en` anywhere, else the locale
//! (`LC_ALL` > `LC_MESSAGES` > `LANG`); JSON field names stay English.

#![forbid(unsafe_code)]

mod app;
mod glb;
mod i18n;
mod json;
mod mcp;
mod png;
mod render;
mod scene;

use std::path::PathBuf;
use std::process::ExitCode;

use app::{run, AppError, Request};
use i18n::{t, Lang};
use json::Value;
use scene::{theme_names, DEFAULT_SEED, DEFAULT_SIZE, DEFAULT_THEME, MAX_SIZE, MIN_SIZE, THEMES};

const HELP_EN: &str = "\
dioramafit — seeded miniature island dioramas: GLB + isometric PNG + JSON manifest

USAGE:
    dioramafit [OPTIONS]
    dioramafit themes [--json]
    dioramafit mcp

OPTIONS:
    --seed <N>        Deterministic seed, unsigned 64-bit integer (default: 42)
    --theme <NAME>    Visual theme (default: harbor-night; see `dioramafit themes`)
    --size <N>        Island grid size, 7..=21 (default: 11)
    -o, --out <PATH>  GLB model to write (default: diorama.glb)
    --preview <PATH>  Isometric PNG preview, 1024x768
                      (default: the --out path with a .png extension)
    --no-preview      Do not write a preview PNG
    --manifest <PATH> Also write the JSON manifest to this file
    --json            Print the JSON manifest to stdout instead of a summary
    --lang <zh|en>    Interface language (default: follow the locale —
                      LC_ALL > LC_MESSAGES > LANG, containing zh means
                      Chinese; JSON field names stay English either way)
    -h, --help        Show this help
    -V, --version     Show the version

SUBCOMMANDS:
    themes            List the available themes
    mcp               Serve the Model Context Protocol over stdio
                      (one tool: diorama_generate)

EXAMPLES:
    dioramafit --seed 42 --theme harbor-night --size 11 -o city.glb --preview city.png
    dioramafit --seed 7 --theme snow -o village.glb --json
    dioramafit themes

The same seed/theme/size always produces byte-identical files.
Invalid parameters exit with code 2 and write nothing; I/O failures exit 1.
";

const HELP_ZH: &str = "\
dioramafit — 种子微缩岛屿：GLB 模型 + 等距 PNG 预览 + JSON 清单

用法：
    dioramafit [选项]
    dioramafit themes [--json]
    dioramafit mcp

选项：
    --seed <N>        确定性种子，无符号 64 位整数（默认：42）
    --theme <名称>    视觉主题（默认：harbor-night；见 `dioramafit themes`）
    --size <N>        岛屿网格尺寸，7..=21（默认：11）
    -o, --out <路径>  要写出的 GLB 模型（默认：diorama.glb）
    --preview <路径>  等距 PNG 预览图，1024x768
                      （默认：--out 路径换成 .png 后缀）
    --no-preview      不写 PNG 预览图
    --manifest <路径> 同时把 JSON 清单写到这个文件
    --json            把 JSON 清单输出到 stdout（代替文字摘要）
    --lang <zh|en>    界面语言（默认跟随 locale：LC_ALL > LC_MESSAGES > LANG，
                      含 zh 即中文；JSON 字段名两种语言下都保持英文）
    -h, --help        显示本帮助
    -V, --version     显示版本号

子命令：
    themes            列出可用主题
    mcp               通过 stdio 提供 MCP（Model Context Protocol）服务
                      （一个工具：diorama_generate）

示例：
    dioramafit --seed 42 --theme harbor-night --size 11 -o city.glb --preview city.png
    dioramafit --seed 7 --theme snow -o village.glb --json
    dioramafit themes

相同的种子/主题/尺寸永远生成逐字节相同的文件。
参数无效时退出码为 2 且不写任何文件；I/O 失败退出码为 1。
";

fn help(lang: Lang) -> &'static str {
    t(lang, HELP_ZH, HELP_EN)
}

#[derive(Default)]
struct Cli {
    seed: Option<u64>,
    theme: Option<String>,
    size: Option<u32>,
    out: Option<PathBuf>,
    preview: Option<PathBuf>,
    no_preview: bool,
    manifest: Option<PathBuf>,
    json: bool,
}

enum Action {
    Generate(Cli),
    Themes { json: bool },
    Mcp,
    Help,
    Version,
}

/// Pull `--lang zh|en` / `--lang=zh` out of the argument list wherever
/// it appears, so it works alongside `--help`, errors and subcommands
/// (`themes --lang zh`, `--lang zh mcp`, …). The last one wins.
/// Returns the explicit language (if any) and the remaining arguments;
/// on error, the offending value (`None` when the value is missing).
fn extract_lang(args: &[String]) -> Result<(Option<Lang>, Vec<String>), Option<String>> {
    let mut lang = None;
    let mut rest = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--lang" {
            i += 1;
            match args.get(i) {
                Some(value) => match Lang::parse(value) {
                    Some(parsed) => lang = Some(parsed),
                    None => return Err(Some(value.clone())),
                },
                None => return Err(None),
            }
        } else if let Some(value) = arg.strip_prefix("--lang=") {
            match Lang::parse(value) {
                Some(parsed) => lang = Some(parsed),
                None => return Err(Some(value.to_string())),
            }
        } else {
            rest.push(arg.clone());
        }
        i += 1;
    }
    Ok((lang, rest))
}

fn parse_seed(raw: &str, lang: Lang) -> Result<u64, String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "{} {raw:?}: {}",
            t(lang, "种子无效", "invalid seed"),
            t(
                lang,
                "应为无符号 64 位整数",
                "expected an unsigned 64-bit integer"
            )
        ));
    }
    raw.parse::<u64>().map_err(|_| {
        format!(
            "{} {raw:?}{}{}",
            t(lang, "种子无效", "invalid seed"),
            t(lang, "：", ": "),
            t(lang, "超出 u64 范围", "out of range for u64")
        )
    })
}

fn parse_size(raw: &str, lang: Lang) -> Result<u32, String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(if lang.is_zh() {
            format!("尺寸无效 {raw:?}：应为 {MIN_SIZE} 到 {MAX_SIZE} 之间的整数")
        } else {
            format!("invalid size {raw:?}: expected an integer between {MIN_SIZE} and {MAX_SIZE}")
        });
    }
    let size: u32 = raw.parse().map_err(|_| {
        format!(
            "{} {raw:?}{}{}",
            t(lang, "尺寸无效", "invalid size"),
            t(lang, "：", ": "),
            t(lang, "超出范围", "out of range")
        )
    })?;
    if !(MIN_SIZE..=MAX_SIZE).contains(&size) {
        return Err(if lang.is_zh() {
            format!("尺寸无效 {size}：必须在 {MIN_SIZE} 到 {MAX_SIZE} 之间")
        } else {
            format!("invalid size {size}: must be between {MIN_SIZE} and {MAX_SIZE}")
        });
    }
    Ok(size)
}

fn parse_args(args: &[String], lang: Lang) -> Result<Action, String> {
    if let Some(first) = args.first() {
        match first.as_str() {
            "themes" => {
                return match &args[1..] {
                    [] => Ok(Action::Themes { json: false }),
                    [flag] if flag == "--json" => Ok(Action::Themes { json: true }),
                    _ => Err(t(
                        lang,
                        "用法：dioramafit themes [--json]",
                        "usage: dioramafit themes [--json]",
                    )
                    .to_string()),
                };
            }
            "mcp" => {
                return if args.len() == 1 {
                    Ok(Action::Mcp)
                } else {
                    Err(t(
                        lang,
                        "用法：dioramafit mcp（不接受参数）",
                        "usage: dioramafit mcp (takes no arguments)",
                    )
                    .to_string())
                };
            }
            "help" => return Ok(Action::Help),
            "generate" => return parse_generate(&args[1..], lang),
            _ => {}
        }
    }
    parse_generate(args, lang)
}

fn parse_generate(args: &[String], lang: Lang) -> Result<Action, String> {
    let mut cli = Cli::default();
    let mut i = 0;

    // Fetch the value for a flag: `--flag value`, `--flag=value`, or
    // `-o value` / `-ovalue` for the short form.
    macro_rules! value {
        ($flag:expr, $inline:expr) => {
            match $inline {
                Some(v) => v.to_string(),
                None => {
                    i += 1;
                    match args.get(i) {
                        Some(v) if !v.starts_with('-') || v == "-" => v.clone(),
                        _ => {
                            return Err(format!(
                                "{} {}",
                                $flag,
                                t(lang, "需要一个值", "requires a value")
                            ))
                        }
                    }
                }
            }
        };
    }
    macro_rules! set_once {
        ($field:expr, $flag:expr, $value:expr) => {
            if $field.is_some() {
                return Err(format!(
                    "{} {}",
                    $flag,
                    t(lang, "重复给出", "given more than once")
                ));
            } else {
                $field = Some($value);
            }
        };
    }

    while i < args.len() {
        let arg = &args[i];
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f, Some(v)),
            _ => (arg.as_str(), None),
        };
        match flag {
            "-h" | "--help" => return Ok(Action::Help),
            "-V" | "--version" => return Ok(Action::Version),
            "--json" if inline.is_none() => {
                if cli.json {
                    return Err(format!(
                        "--json {}",
                        t(lang, "重复给出", "given more than once")
                    ));
                }
                cli.json = true;
            }
            "--no-preview" if inline.is_none() => {
                if cli.no_preview {
                    return Err(format!(
                        "--no-preview {}",
                        t(lang, "重复给出", "given more than once")
                    ));
                }
                cli.no_preview = true;
            }
            "--seed" => {
                let raw = value!("--seed", inline);
                set_once!(cli.seed, "--seed", parse_seed(&raw, lang)?);
            }
            "--theme" => {
                let raw = value!("--theme", inline);
                if !theme_names().contains(&raw.as_str()) {
                    return Err(if lang.is_zh() {
                        format!("未知主题 {raw:?}（可用主题：{}）", theme_names().join(", "))
                    } else {
                        format!(
                            "unknown theme {raw:?} (available: {})",
                            theme_names().join(", ")
                        )
                    });
                }
                set_once!(cli.theme, "--theme", raw);
            }
            "--size" => {
                let raw = value!("--size", inline);
                set_once!(cli.size, "--size", parse_size(&raw, lang)?);
            }
            "-o" | "--out" => {
                let raw = value!("--out", inline);
                set_once!(cli.out, "--out", PathBuf::from(raw));
            }
            "--preview" => {
                let raw = value!("--preview", inline);
                set_once!(cli.preview, "--preview", PathBuf::from(raw));
            }
            "--manifest" => {
                let raw = value!("--manifest", inline);
                set_once!(cli.manifest, "--manifest", PathBuf::from(raw));
            }
            _ if flag.starts_with("-o") && flag.len() > 2 && inline.is_none() => {
                let raw = flag[2..].to_string();
                set_once!(cli.out, "--out", PathBuf::from(raw));
            }
            _ => {
                return Err(format!(
                    "{} {arg:?} ({})",
                    t(lang, "未知参数", "unknown argument"),
                    t(lang, "试试 `dioramafit --help`", "try `dioramafit --help`")
                ));
            }
        }
        i += 1;
    }

    if cli.no_preview && cli.preview.is_some() {
        return Err(t(
            lang,
            "--preview 与 --no-preview 不能同时使用",
            "--preview and --no-preview cannot be combined",
        )
        .to_string());
    }
    Ok(Action::Generate(cli))
}

fn print_themes(json: bool, lang: Lang) {
    if json {
        let themes = Value::Arr(
            THEMES
                .iter()
                .map(|theme| {
                    obj! {
                        "name" => Value::str(theme.name),
                        "description" => Value::str(t(lang, theme.description_zh, theme.description)),
                    }
                })
                .collect(),
        );
        println!("{}", themes.to_json());
    } else {
        for theme in &THEMES {
            println!(
                "{:<14} {}",
                theme.name,
                t(lang, theme.description_zh, theme.description)
            );
        }
    }
}

fn generate(cli: Cli, lang: Lang) -> Result<(), AppError> {
    let out = cli.out.unwrap_or_else(|| PathBuf::from("diorama.glb"));
    let preview = if cli.no_preview {
        None
    } else {
        Some(cli.preview.unwrap_or_else(|| out.with_extension("png")))
    };
    let request = Request {
        lang,
        seed: cli.seed.unwrap_or(DEFAULT_SEED),
        theme: cli.theme.unwrap_or_else(|| DEFAULT_THEME.to_string()),
        size: cli.size.unwrap_or(DEFAULT_SIZE),
        out: out.clone(),
        preview: preview.clone(),
        manifest: cli.manifest.clone(),
    };
    let outcome = run(&request)?;

    if cli.json {
        println!("{}", outcome.manifest.to_json());
    } else if lang.is_zh() {
        println!(
            "dioramafit：主题 {}，种子 {}，尺寸 {}",
            request.theme, request.seed, request.size
        );
        println!(
            "  {} 个盒体，{} 个三角形，{} 种颜色，{} 栋小屋，{} 棵树",
            outcome.boxes, outcome.triangles, outcome.colors, outcome.houses, outcome.trees
        );
        println!("  已写出 {}（{} 字节）", out.display(), outcome.glb_bytes);
        if let (Some(path), Some(bytes)) = (&preview, outcome.preview_bytes) {
            println!(
                "  已写出 {}（{} 字节，{}x{} 预览图）",
                path.display(),
                bytes,
                render::PREVIEW_WIDTH,
                render::PREVIEW_HEIGHT
            );
        }
        if let Some(path) = &cli.manifest {
            println!("  已写出 {}（JSON 清单）", path.display());
        }
    } else {
        println!(
            "dioramafit: {} seed {}, size {}",
            request.theme, request.seed, request.size
        );
        println!(
            "  {} boxes, {} triangles, {} colors, {} houses, {} trees",
            outcome.boxes, outcome.triangles, outcome.colors, outcome.houses, outcome.trees
        );
        println!("  wrote {} ({} bytes)", out.display(), outcome.glb_bytes);
        if let (Some(path), Some(bytes)) = (&preview, outcome.preview_bytes) {
            println!(
                "  wrote {} ({} bytes, {}x{} preview)",
                path.display(),
                bytes,
                render::PREVIEW_WIDTH,
                render::PREVIEW_HEIGHT
            );
        }
        if let Some(path) = &cli.manifest {
            println!("  wrote {} (JSON manifest)", path.display());
        }
    }
    Ok(())
}

fn error_prefix(lang: Lang) -> &'static str {
    t(lang, "错误：", "error: ")
}

fn main() -> ExitCode {
    let raw: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect::<Result<_, _>>()
    {
        Ok(args) => args,
        Err(_) => {
            let lang = Lang::from_env();
            eprintln!(
                "{}{}",
                error_prefix(lang),
                t(
                    lang,
                    "参数必须是有效的 UTF-8",
                    "arguments must be valid UTF-8"
                )
            );
            return ExitCode::from(2);
        }
    };

    let (explicit, args) = match extract_lang(&raw) {
        Ok(pair) => pair,
        Err(bad) => {
            let lang = Lang::from_env();
            match bad {
                Some(value) => eprintln!(
                    "{}--lang {} {value:?} ({})",
                    error_prefix(lang),
                    t(lang, "只接受 zh 或 en，收到", "accepts only zh or en, got"),
                    t(lang, "例：--lang zh", "e.g. --lang zh")
                ),
                None => eprintln!(
                    "{}--lang {}",
                    error_prefix(lang),
                    t(lang, "需要一个值：zh 或 en", "needs a value: zh or en")
                ),
            }
            return ExitCode::from(2);
        }
    };
    let lang = explicit.unwrap_or_else(Lang::from_env);

    let action = match parse_args(&args, lang) {
        Ok(action) => action,
        Err(message) => {
            eprintln!("{}{message}", error_prefix(lang));
            return ExitCode::from(2);
        }
    };

    match action {
        Action::Help => {
            print!("{}", help(lang));
            ExitCode::SUCCESS
        }
        Action::Version => {
            println!("dioramafit {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Action::Themes { json } => {
            print_themes(json, lang);
            ExitCode::SUCCESS
        }
        Action::Mcp => match mcp::serve_stdio(lang) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!(
                    "{}{}: {e}",
                    error_prefix(lang),
                    t(lang, "MCP 服务器失败", "mcp server failed")
                );
                ExitCode::from(1)
            }
        },
        Action::Generate(cli) => match generate(cli, lang) {
            Ok(()) => ExitCode::SUCCESS,
            Err(AppError::Usage(message)) => {
                eprintln!("{}{message}", error_prefix(lang));
                ExitCode::from(2)
            }
            Err(AppError::Runtime(message)) => {
                eprintln!("{}{message}", error_prefix(lang));
                ExitCode::from(1)
            }
        },
    }
}
