//! End-to-end tests driving the compiled binary: CLI contract, exit
//! codes, no-half-finished-output guarantees, file formats, and the
//! MCP stdio protocol.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_dioramafit")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "dioramafit-test-{}-{label}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir(path)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.0)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str], cwd: &Path) -> Output {
    run_env(args, cwd, &[])
}

/// Run with a pinned English locale plus any extra environment, so the
/// interface language never depends on the test machine's locale.
fn run_env(args: &[&str], cwd: &Path, env: &[(&str, &str)]) -> Output {
    let mut cmd = Command::new(binary());
    cmd.args(args)
        .current_dir(cwd)
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "en_US.UTF-8");
    for (key, value) in env {
        cmd.env(key, value);
    }
    cmd.output().unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn generates_glb_preview_and_manifest() {
    let dir = TempDir::new("basic");
    let out = run(
        &[
            "--seed",
            "42",
            "--theme",
            "harbor-night",
            "--size",
            "11",
            "-o",
            "city.glb",
            "--preview",
            "city.png",
            "--json",
        ],
        &dir.0,
    );
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let manifest = stdout(&out);
    for needle in [
        "\"seed\":42",
        "\"theme\":\"harbor-night\"",
        "\"size\":11",
        "\"boxes\":",
        "\"triangles\":",
        "\"colors\":",
        "\"glb_bytes\":",
        "\"preview_bytes\":",
        "\"files\":[\"city.glb\",\"city.png\"]",
    ] {
        assert!(
            manifest.contains(needle),
            "manifest missing {needle}: {manifest}"
        );
    }
    assert_eq!(dir.entries(), ["city.glb", "city.png"]);

    let glb = fs::read(dir.path("city.glb")).unwrap();
    assert_eq!(&glb[0..4], b"glTF");
    assert_eq!(
        u32::from_le_bytes(glb[8..12].try_into().unwrap()) as usize,
        glb.len()
    );

    let png = fs::read(dir.path("city.png")).unwrap();
    assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");
    // Walk chunks, verify every CRC, collect the facts we care about.
    let mut pos = 8;
    let mut palette_colors = 0;
    let mut texts = Vec::new();
    let mut saw_idat = false;
    while pos < png.len() {
        let len = u32::from_be_bytes(png[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &png[pos + 4..pos + 8];
        let data = &png[pos + 8..pos + 8 + len];
        let stored = u32::from_be_bytes(png[pos + 8 + len..pos + 12 + len].try_into().unwrap());
        assert_eq!(
            crc32_bitwise(&[kind, data].concat()),
            stored,
            "CRC in {kind:?}"
        );
        match kind {
            b"IHDR" => {
                assert_eq!(u32::from_be_bytes(data[0..4].try_into().unwrap()), 1024);
                assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()), 768);
                assert_eq!(data[9], 3, "indexed colour type");
            }
            b"PLTE" => palette_colors = data.len() / 3,
            b"tEXt" => texts.push(String::from_utf8(data.to_vec()).unwrap()),
            b"IDAT" => saw_idat = true,
            _ => {}
        }
        pos += 12 + len;
    }
    assert!(palette_colors > 0 && palette_colors <= 256);
    assert!(saw_idat);
    assert!(texts
        .iter()
        .any(|t| t == "Seed\0" || t.starts_with("Seed\0") && t.ends_with("42")));
    assert!(texts.iter().any(|t| t == "Theme\0harbor-night"));
}

fn crc32_bitwise(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xffff_ffff
}

#[test]
fn double_run_is_byte_identical() {
    let dir = TempDir::new("deterministic");
    for stem in ["a", "b"] {
        let out = run(
            &[
                "--seed",
                "123456789",
                "--theme",
                "snow",
                "--size",
                "13",
                "-o",
                &format!("{stem}.glb"),
                "--preview",
                &format!("{stem}.png"),
            ],
            &dir.0,
        );
        assert!(out.status.success());
    }
    assert_eq!(
        fs::read(dir.path("a.glb")).unwrap(),
        fs::read(dir.path("b.glb")).unwrap()
    );
    assert_eq!(
        fs::read(dir.path("a.png")).unwrap(),
        fs::read(dir.path("b.png")).unwrap()
    );

    // A different seed must produce a different island.
    let out = run(
        &[
            "--seed",
            "987654321",
            "--theme",
            "snow",
            "--size",
            "13",
            "-o",
            "c.glb",
            "--no-preview",
        ],
        &dir.0,
    );
    assert!(out.status.success());
    assert_ne!(
        fs::read(dir.path("a.glb")).unwrap(),
        fs::read(dir.path("c.glb")).unwrap()
    );
}

#[test]
fn defaults_and_manifest_file() {
    let dir = TempDir::new("defaults");
    // No arguments: diorama.glb + derived diorama.png.
    let out = run(&[], &dir.0);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(dir.entries(), ["diorama.glb", "diorama.png"]);
    assert!(stdout(&out).contains("harbor-night seed 42"));

    // --no-preview writes only the GLB; --manifest writes the JSON file.
    let out = run(
        &[
            "--seed=7",
            "--theme=desert",
            "-o",
            "oasis.glb",
            "--no-preview",
            "--manifest",
            "oasis.json",
            "--json",
        ],
        &dir.0,
    );
    assert!(out.status.success());
    assert!(dir.path("oasis.glb").exists());
    assert!(!dir.path("oasis.png").exists());
    let manifest_file = fs::read_to_string(dir.path("oasis.json")).unwrap();
    assert_eq!(manifest_file.trim_end(), stdout(&out).trim_end());
    assert!(manifest_file.contains("\"preview_bytes\":null"));
}

#[test]
fn size_and_seed_extremes() {
    let dir = TempDir::new("extremes");
    for (seed, size) in [("0", "7"), ("18446744073709551615", "21"), ("42", "11")] {
        let out = run(
            &[
                "--seed",
                seed,
                "--size",
                size,
                "-o",
                "x.glb",
                "--preview",
                "x.png",
            ],
            &dir.0,
        );
        assert!(
            out.status.success(),
            "seed {seed} size {size}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for theme in ["harbor-night", "forest-day", "desert", "snow", "autumn"] {
        let out = run(&["--theme", theme, "-o", "t.glb", "--no-preview"], &dir.0);
        assert!(out.status.success(), "theme {theme}");
    }
}

#[test]
fn illegal_parameters_exit_2_and_write_nothing() {
    let cases: &[&[&str]] = &[
        &["--bogus"],
        &["positional"],
        &["--seed"],
        &["--seed", "abc"],
        &["--seed", "-1"],
        &["--seed", "18446744073709551616"],
        &["--seed", "4.2"],
        &["--theme", "atlantis"],
        &["--size", "6"],
        &["--size", "22"],
        &["--size", "big"],
        &["--seed", "1", "--seed", "2"],
        &["--json", "--json"],
        &["--preview", "a.png", "--no-preview"],
        &["-o", "same.bin", "--preview", "same.bin"],
        &["-o", "missing-dir/x.glb"],
        &["-o", "ok.glb", "--preview", "missing-dir/x.png"],
        &["themes", "extra"],
        &["mcp", "extra"],
        &["--out"],
        &["--seed=--json"],
    ];
    for (index, args) in cases.iter().enumerate() {
        let dir = TempDir::new(&format!("illegal-{index}"));
        let out = run(args, &dir.0);
        assert_eq!(
            out.status.code(),
            Some(2),
            "args {args:?} should exit 2, stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            dir.entries().is_empty(),
            "args {args:?} left files behind: {:?}",
            dir.entries()
        );
    }
}

#[test]
fn themes_help_and_version() {
    let dir = TempDir::new("meta");
    let out = run(&["themes"], &dir.0);
    assert!(out.status.success());
    let text = stdout(&out);
    for name in ["harbor-night", "forest-day", "desert", "snow", "autumn"] {
        assert!(text.contains(name), "themes missing {name}");
    }
    let out = run(&["themes", "--json"], &dir.0);
    assert!(out.status.success());
    assert!(stdout(&out).contains("\"name\":\"harbor-night\""));

    for flag in ["--help", "-h"] {
        let out = run(&[flag], &dir.0);
        assert!(out.status.success());
        assert!(stdout(&out).contains("USAGE"));
    }
    for flag in ["--version", "-V"] {
        let out = run(&[flag], &dir.0);
        assert!(out.status.success());
        assert!(stdout(&out).starts_with("dioramafit "));
    }
}

#[test]
fn overwrites_existing_outputs() {
    let dir = TempDir::new("overwrite");
    fs::write(dir.path("city.glb"), b"sentinel").unwrap();
    fs::write(dir.path("city.png"), b"sentinel").unwrap();
    let out = run(&["-o", "city.glb", "--preview", "city.png"], &dir.0);
    assert!(out.status.success());
    assert_eq!(&fs::read(dir.path("city.glb")).unwrap()[0..4], b"glTF");
    assert_eq!(
        dir.entries(),
        ["city.glb", "city.png"],
        "no temp files left"
    );
}

#[test]
fn mcp_stdio_smoke_test() {
    let dir = TempDir::new("mcp");
    let glb = dir.path("mcp.glb");
    let png = dir.path("mcp.png");
    let bad = dir.path("bad.glb");
    let requests = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#.to_string(),
        // Notification: must not produce a response line.
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        format!(
            r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"diorama_generate","arguments":{{"seed":42,"theme":"forest-day","size":11,"out":{},"preview":{}}}}}}}"#,
            json_string(&glb.to_string_lossy()),
            json_string(&png.to_string_lossy()),
        ),
        format!(
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"diorama_generate","arguments":{{"theme":"atlantis","out":{}}}}}}}"#,
            json_string(&bad.to_string_lossy()),
        ),
        r#"{"jsonrpc":"2.0","id":5,"method":"no/such/method"}"#.to_string(),
        "this is not json".to_string(),
    ];

    let mut child = Command::new(binary())
        .arg("mcp")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for request in &requests {
            writeln!(stdin, "{request}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    // 7 requests, one notification => exactly 6 responses.
    assert_eq!(lines.len(), 6, "responses: {text}");
    assert!(lines[0].contains("\"id\":1") && lines[0].contains("serverInfo"));
    assert!(lines[1].contains("\"id\":2") && lines[1].contains("diorama_generate"));
    assert!(lines[2].contains("\"id\":3") && lines[2].contains("structuredContent"));
    assert!(lines[2].contains("\\\"seed\\\":42") || lines[2].contains("\"seed\":42"));
    assert!(lines[2].contains("\"isError\":false"));
    assert!(lines[3].contains("\"id\":4") && lines[3].contains("\"isError\":true"));
    assert!(lines[4].contains("\"id\":5") && lines[4].contains("-32601"));
    assert!(lines[5].contains("-32700"));

    assert!(glb.exists() && png.exists());
    assert!(!bad.exists(), "failed tool call must not write files");
}

fn json_string(raw: &str) -> String {
    let mut out = String::from("\"");
    for ch in raw.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn chinese_interface_via_lang_and_locale() {
    let dir = TempDir::new("lang");

    // --lang works in any position, including with --help.
    for args in [
        &["--lang", "zh", "--help"][..],
        &["--help", "--lang=zh"][..],
        &["--lang=zh-CN", "-h"][..],
    ] {
        let out = run(args, &dir.0);
        assert!(out.status.success(), "args {args:?}");
        let text = stdout(&out);
        assert!(text.contains("用法"), "zh help missing 用法: {text}");
        assert!(text.contains("种子"), "zh help missing 种子: {text}");
        assert!(!text.contains("USAGE"), "zh help leaked English: {text}");
    }
    // English help does not regress.
    let out = run(&["--lang", "en", "--help"], &dir.0);
    assert!(stdout(&out).contains("USAGE"));
    assert!(stdout(&out).contains("--lang <zh|en>"));

    // Locale following: LANG zh -> Chinese; LC_ALL beats LANG;
    // LC_MESSAGES beats LANG; explicit --lang beats the locale.
    let out = run_env(&["--help"], &dir.0, &[("LANG", "zh_CN.UTF-8")]);
    assert!(stdout(&out).contains("用法"), "LANG=zh should be Chinese");
    let out = run_env(
        &["--help"],
        &dir.0,
        &[("LANG", "zh_CN.UTF-8"), ("LC_ALL", "en_US.UTF-8")],
    );
    assert!(stdout(&out).contains("USAGE"), "LC_ALL=en should win");
    let out = run_env(
        &["--help"],
        &dir.0,
        &[("LANG", "en_US.UTF-8"), ("LC_MESSAGES", "zh_TW.UTF-8")],
    );
    assert!(stdout(&out).contains("用法"), "LC_MESSAGES=zh should win");
    let out = run_env(
        &["--lang", "en", "--help"],
        &dir.0,
        &[("LANG", "zh_CN.UTF-8")],
    );
    assert!(stdout(&out).contains("USAGE"), "--lang en beats locale");

    // Chinese summary report; English summary unchanged.
    let out = run(&["--lang", "zh", "-o", "zh.glb", "--no-preview"], &dir.0);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("主题 harbor-night"), "zh summary: {text}");
    assert!(text.contains("已写出 zh.glb"), "zh summary: {text}");
    let out = run(&["--lang", "en", "-o", "en.glb", "--no-preview"], &dir.0);
    assert!(stdout(&out).contains("harbor-night seed 42"));
    assert!(stdout(&out).contains("wrote en.glb"));

    // Chinese errors, exit 2, nothing written.
    let out = run(&["--lang", "zh", "--bogus"], &dir.0);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("错误：未知参数"), "{}", stderr(&out));
    let out = run(&["--seed", "abc", "--lang", "zh"], &dir.0);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("种子无效"), "{}", stderr(&out));
    let out = run(&["--lang", "zh", "--theme", "atlantis"], &dir.0);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("未知主题"), "{}", stderr(&out));
    // A bad --lang value is itself an error (in the locale language).
    let out = run(&["--lang", "fr", "--help"], &dir.0);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("accepts only zh or en"));
    let out = run(&["--lang"], &dir.0);
    assert_eq!(out.status.code(), Some(2));

    // Themes list and themes JSON: descriptions follow the language,
    // JSON field names stay English.
    let out = run(&["themes", "--lang", "zh"], &dir.0);
    assert!(
        stdout(&out).contains("月光下的港湾小岛"),
        "{}",
        stdout(&out)
    );
    let out = run(&["--lang", "zh", "themes", "--json"], &dir.0);
    let text = stdout(&out);
    assert!(text.contains("\"name\":\"harbor-night\""));
    assert!(text.contains("\"description\":\"月光下的港湾小岛"));
    let out = run(&["themes"], &dir.0);
    assert!(stdout(&out).contains("Moonlit harbour island"));

    // Manifest JSON keys stay English under --lang zh.
    let out = run(
        &["--lang", "zh", "-o", "m.glb", "--no-preview", "--json"],
        &dir.0,
    );
    assert!(out.status.success());
    let text = stdout(&out);
    for needle in ["\"seed\":42", "\"theme\":\"harbor-night\"", "\"boxes\":"] {
        assert!(text.contains(needle), "manifest missing {needle}: {text}");
    }
}

#[test]
fn mcp_chinese_tool_descriptions() {
    let mut child = Command::new(binary())
        .args(["mcp", "--lang", "zh"])
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "en_US.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}}"
        )
        .unwrap();
        writeln!(
            stdin,
            "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{{\"name\":\"diorama_generate\",\"arguments\":{{}}}}}}"
        )
        .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(
        text.contains("生成种子微缩岛屿"),
        "mcp zh description: {text}"
    );
    assert!(text.contains("确定性种子"), "mcp zh param: {text}");
    assert!(text.contains("out 必填"), "mcp zh error: {text}");
    // Field names stay English.
    assert!(text.contains("\"description\""));
    assert!(text.contains("\"inputSchema\""));
}
