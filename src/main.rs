//! dioramafit: seeded miniature island dioramas from one command.
//!
//! Zero dependencies, no unsafe code. See `--help` for usage, `SKILL.md`
//! for agent integration, and the `mcp` subcommand for the MCP server.

#![forbid(unsafe_code)]

mod app;
mod glb;
mod json;
mod mcp;
mod png;
mod render;
mod scene;

use std::path::PathBuf;
use std::process::ExitCode;

use app::{run, AppError, Request};
use json::Value;
use scene::{theme_names, DEFAULT_SEED, DEFAULT_SIZE, DEFAULT_THEME, MAX_SIZE, MIN_SIZE, THEMES};

const HELP: &str = "\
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

fn parse_seed(raw: &str) -> Result<u64, String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "invalid seed {raw:?}: expected an unsigned 64-bit integer"
        ));
    }
    raw.parse::<u64>()
        .map_err(|_| format!("invalid seed {raw:?}: out of range for u64"))
}

fn parse_size(raw: &str) -> Result<u32, String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "invalid size {raw:?}: expected an integer between {MIN_SIZE} and {MAX_SIZE}"
        ));
    }
    let size: u32 = raw
        .parse()
        .map_err(|_| format!("invalid size {raw:?}: out of range"))?;
    if !(MIN_SIZE..=MAX_SIZE).contains(&size) {
        return Err(format!(
            "invalid size {size}: must be between {MIN_SIZE} and {MAX_SIZE}"
        ));
    }
    Ok(size)
}

fn parse_args(args: &[String]) -> Result<Action, String> {
    if let Some(first) = args.first() {
        match first.as_str() {
            "themes" => {
                return match &args[1..] {
                    [] => Ok(Action::Themes { json: false }),
                    [flag] if flag == "--json" => Ok(Action::Themes { json: true }),
                    _ => Err("usage: dioramafit themes [--json]".to_string()),
                };
            }
            "mcp" => {
                return if args.len() == 1 {
                    Ok(Action::Mcp)
                } else {
                    Err("usage: dioramafit mcp (takes no arguments)".to_string())
                };
            }
            "help" => return Ok(Action::Help),
            "generate" => return parse_generate(&args[1..]),
            _ => {}
        }
    }
    parse_generate(args)
}

fn parse_generate(args: &[String]) -> Result<Action, String> {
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
                        _ => return Err(format!("{} requires a value", $flag)),
                    }
                }
            }
        };
    }
    macro_rules! set_once {
        ($field:expr, $flag:expr, $value:expr) => {
            if $field.is_some() {
                return Err(format!("{} given more than once", $flag));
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
                    return Err("--json given more than once".to_string());
                }
                cli.json = true;
            }
            "--no-preview" if inline.is_none() => {
                if cli.no_preview {
                    return Err("--no-preview given more than once".to_string());
                }
                cli.no_preview = true;
            }
            "--seed" => {
                let raw = value!("--seed", inline);
                set_once!(cli.seed, "--seed", parse_seed(&raw)?);
            }
            "--theme" => {
                let raw = value!("--theme", inline);
                if !theme_names().contains(&raw.as_str()) {
                    return Err(format!(
                        "unknown theme {raw:?} (available: {})",
                        theme_names().join(", ")
                    ));
                }
                set_once!(cli.theme, "--theme", raw);
            }
            "--size" => {
                let raw = value!("--size", inline);
                set_once!(cli.size, "--size", parse_size(&raw)?);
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
                    "unknown argument {arg:?} (try `dioramafit --help`)"
                ));
            }
        }
        i += 1;
    }

    if cli.no_preview && cli.preview.is_some() {
        return Err("--preview and --no-preview cannot be combined".to_string());
    }
    Ok(Action::Generate(cli))
}

fn print_themes(json: bool) {
    if json {
        let themes = Value::Arr(
            THEMES
                .iter()
                .map(|t| {
                    obj! {
                        "name" => Value::str(t.name),
                        "description" => Value::str(t.description),
                    }
                })
                .collect(),
        );
        println!("{}", themes.to_json());
    } else {
        for theme in &THEMES {
            println!("{:<14} {}", theme.name, theme.description);
        }
    }
}

fn generate(cli: Cli) -> Result<(), AppError> {
    let out = cli.out.unwrap_or_else(|| PathBuf::from("diorama.glb"));
    let preview = if cli.no_preview {
        None
    } else {
        Some(cli.preview.unwrap_or_else(|| out.with_extension("png")))
    };
    let request = Request {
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

fn main() -> ExitCode {
    let args: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect::<Result<_, _>>()
    {
        Ok(args) => args,
        Err(_) => {
            eprintln!("error: arguments must be valid UTF-8");
            return ExitCode::from(2);
        }
    };

    let action = match parse_args(&args) {
        Ok(action) => action,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::from(2);
        }
    };

    match action {
        Action::Help => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Action::Version => {
            println!("dioramafit {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Action::Themes { json } => {
            print_themes(json);
            ExitCode::SUCCESS
        }
        Action::Mcp => match mcp::serve_stdio() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: mcp server failed: {e}");
                ExitCode::from(1)
            }
        },
        Action::Generate(cli) => match generate(cli) {
            Ok(()) => ExitCode::SUCCESS,
            Err(AppError::Usage(message)) => {
                eprintln!("error: {message}");
                ExitCode::from(2)
            }
            Err(AppError::Runtime(message)) => {
                eprintln!("error: {message}");
                ExitCode::from(1)
            }
        },
    }
}
