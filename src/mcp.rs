//! MCP (Model Context Protocol) server over stdio: newline-delimited
//! JSON-RPC 2.0, hand-written on top of [`crate::json`].
//!
//! One tool, `diorama_generate`. It only ever writes to paths the caller
//! explicitly passes (`out`, and `preview` when given) — no defaults are
//! invented for output locations. Notifications (messages without an
//! `id`) are never answered, per JSON-RPC.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use crate::app::{run, Request};
use crate::i18n::{t, Lang};
use crate::json::{parse, Value};
use crate::obj;
use crate::scene::{theme_names, DEFAULT_SEED, DEFAULT_SIZE, DEFAULT_THEME, MAX_SIZE, MIN_SIZE};

/// Protocol revisions this server actually speaks. Per the MCP
/// lifecycle spec, `initialize` answers with the client's version when
/// supported and with the latest supported version otherwise — never
/// echo an unknown revision back as if it were agreed.
const SUPPORTED_PROTOCOLS: [&str; 2] = ["2024-11-05", "2025-03-26"];
const LATEST_PROTOCOL: &str = SUPPORTED_PROTOCOLS[1];

/// Upper bound on one newline-delimited message. Tool arguments are a
/// handful of short fields, so 1 MiB is generous; the cap keeps a
/// broken or hostile client from growing the read buffer without
/// limit by never sending a newline.
const MAX_MESSAGE_BYTES: usize = 1024 * 1024;

fn tool_definition(lang: Lang) -> Value {
    obj! {
        "name" => Value::str("diorama_generate"),
        "description" => Value::str(t(
            lang,
            "生成种子微缩岛屿：把 GLB 模型（给了 `preview` 时还有等距 PNG 预览图）\
             写到调用方指定的确切路径。相同的种子/主题/尺寸永远生成逐字节相同的文件。\
             返回 JSON 清单，含种子、主题、尺寸、盒体/三角形/颜色计数、字节大小与写出的文件。",
            "Generate a seeded miniature island diorama: writes a GLB model \
             (and an isometric PNG preview when `preview` is given) to the \
             exact paths provided. Same seed/theme/size always produces \
             byte-identical files. Returns a JSON manifest with seed, \
             theme, size, box/triangle/colour counts, byte sizes, and the \
             files written.",
        )),
        "inputSchema" => obj! {
            "type" => Value::str("object"),
            "properties" => obj! {
                "seed" => obj! {
                    "type" => Value::str("integer"),
                    "minimum" => Value::u64(0),
                    "description" => Value::str(t(lang, "确定性种子（默认 42）。", "Deterministic seed (default 42).")),
                },
                "theme" => obj! {
                    "type" => Value::str("string"),
                    "enum" => Value::Arr(theme_names().iter().map(|n| Value::str(*n)).collect()),
                    "description" => Value::str(t(lang, "视觉主题（默认 harbor-night）。", "Visual theme (default harbor-night).")),
                },
                "size" => obj! {
                    "type" => Value::str("integer"),
                    "minimum" => Value::u64(u64::from(MIN_SIZE)),
                    "maximum" => Value::u64(u64::from(MAX_SIZE)),
                    "description" => Value::str(t(lang, "岛屿网格尺寸（默认 11）。", "Island grid size (default 11).")),
                },
                "out" => obj! {
                    "type" => Value::str("string"),
                    "description" => Value::str(t(lang, "GLB 模型写入路径（必填）。父目录必须存在。", "Path to write the GLB model to (required). Parent directory must exist.")),
                },
                "preview" => obj! {
                    "type" => Value::str("string"),
                    "description" => Value::str(t(lang, "可选：1024x768 等距 PNG 预览图写入路径。", "Optional path to write a 1024x768 isometric PNG preview to.")),
                },
            },
            "required" => Value::Arr(vec![Value::str("out")]),
            "additionalProperties" => Value::Bool(false),
        },
    }
}

fn result_response(id: Value, result: Value) -> Value {
    obj! {
        "jsonrpc" => Value::str("2.0"),
        "id" => id,
        "result" => result,
    }
}

fn error_response(id: Value, code: i64, message: impl Into<String>) -> Value {
    obj! {
        "jsonrpc" => Value::str("2.0"),
        "id" => id,
        "error" => obj! {
            "code" => Value::i64(code),
            "message" => Value::str(message.into()),
        },
    }
}

fn tool_error(id: Value, message: String) -> Value {
    result_response(
        id,
        obj! {
            "content" => Value::Arr(vec![obj! {
                "type" => Value::str("text"),
                "text" => Value::str(message),
            }]),
            "isError" => Value::Bool(true),
        },
    )
}

/// Validate tool arguments strictly and run the generation.
/// Errors are returned as text for an `isError` tool result.
fn call_generate(args: &Value, lang: Lang) -> Result<Value, String> {
    let pairs = match args {
        Value::Obj(pairs) => pairs,
        _ => {
            return Err(t(lang, "arguments 必须是对象", "arguments must be an object").to_string())
        }
    };
    for (key, _) in pairs {
        if !matches!(key.as_str(), "seed" | "theme" | "size" | "out" | "preview") {
            return Err(format!(
                "{}: {key}",
                t(lang, "未知参数", "unknown argument")
            ));
        }
    }

    let seed = match args.get("seed") {
        None => DEFAULT_SEED,
        Some(v) => v.as_u64().ok_or_else(|| {
            t(
                lang,
                "seed 必须是非负整数",
                "seed must be a non-negative integer",
            )
            .to_string()
        })?,
    };
    let theme = match args.get("theme") {
        None => DEFAULT_THEME.to_string(),
        Some(v) => v
            .as_str()
            .ok_or_else(|| t(lang, "theme 必须是字符串", "theme must be a string").to_string())?
            .to_string(),
    };
    let size = match args.get("size") {
        None => DEFAULT_SIZE,
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                t(
                    lang,
                    "size 必须是非负整数",
                    "size must be a non-negative integer",
                )
                .to_string()
            })?;
            u32::try_from(n).map_err(|_| t(lang, "size 太大", "size is too large").to_string())?
        }
    };
    let out = match args.get("out") {
        None => {
            return Err(t(
                lang,
                "out 必填：GLB 写入路径",
                "out is required: the GLB path to write",
            )
            .to_string())
        }
        Some(v) => v
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                t(
                    lang,
                    "out 必须是非空字符串路径",
                    "out must be a non-empty string path",
                )
                .to_string()
            })?
            .to_string(),
    };
    let preview = match args.get("preview") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    t(
                        lang,
                        "preview 必须是非空字符串路径",
                        "preview must be a non-empty string path",
                    )
                    .to_string()
                })?
                .to_string(),
        ),
    };

    let request = Request {
        lang,
        seed,
        theme,
        size,
        out: PathBuf::from(out),
        preview: preview.map(PathBuf::from),
        manifest: None,
    };
    let outcome = run(&request).map_err(|e| e.to_string())?;
    Ok(outcome.manifest)
}

/// Handle one JSON-RPC message. Returns `None` for notifications, which
/// must not be answered.
fn handle(message: &Value, lang: Lang) -> Option<Value> {
    if !matches!(message, Value::Obj(_)) {
        // Includes JSON-RPC batch arrays, which MCP no longer uses:
        // answer with an error instead of silently dropping them.
        return Some(error_response(
            Value::Null,
            -32600,
            t(
                lang,
                "请求无效：消息必须是对象",
                "invalid request: message must be an object",
            ),
        ));
    }
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str);

    let Some(id) = id else {
        return None; // notification: never reply
    };
    let Some(method) = method else {
        return Some(error_response(
            id,
            -32600,
            t(
                lang,
                "请求无效：缺少 method",
                "invalid request: missing method",
            ),
        ));
    };

    match method {
        "initialize" => {
            let requested = message
                .get("params")
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str);
            let protocol = match requested {
                Some(v) if SUPPORTED_PROTOCOLS.contains(&v) => v,
                _ => LATEST_PROTOCOL,
            }
            .to_string();
            Some(result_response(
                id,
                obj! {
                    "protocolVersion" => Value::str(protocol),
                    "capabilities" => obj! {
                        "tools" => obj! { "listChanged" => Value::Bool(false) },
                    },
                    "serverInfo" => obj! {
                        "name" => Value::str("dioramafit"),
                        "version" => Value::str(env!("CARGO_PKG_VERSION")),
                    },
                },
            ))
        }
        "ping" => Some(result_response(id, obj! {})),
        "tools/list" => Some(result_response(
            id,
            obj! { "tools" => Value::Arr(vec![tool_definition(lang)]) },
        )),
        "tools/call" => {
            let params = message.get("params").cloned().unwrap_or(Value::Null);
            let name = params.get("name").and_then(Value::as_str);
            match name {
                Some("diorama_generate") => {
                    let args = params.get("arguments").cloned().unwrap_or(obj! {});
                    match call_generate(&args, lang) {
                        Ok(manifest) => Some(result_response(
                            id,
                            obj! {
                                "content" => Value::Arr(vec![obj! {
                                    "type" => Value::str("text"),
                                    "text" => Value::str(manifest.to_json()),
                                }]),
                                "structuredContent" => manifest,
                                "isError" => Value::Bool(false),
                            },
                        )),
                        Err(message) => Some(tool_error(id, message)),
                    }
                }
                Some(other) => Some(error_response(
                    id,
                    -32602,
                    format!("{}: {other}", t(lang, "未知工具", "unknown tool")),
                )),
                None => Some(error_response(
                    id,
                    -32602,
                    t(lang, "缺少工具名", "missing tool name"),
                )),
            }
        }
        _ => Some(error_response(
            id,
            -32601,
            format!("{}: {method}", t(lang, "方法不存在", "method not found")),
        )),
    }
}

/// Read one newline-delimited message into `buf` (without the
/// newline). Returns `Ok(None)` at EOF with nothing pending, and
/// `Ok(Some(too_long))` for a message; when `too_long` is set the
/// message exceeded [`MAX_MESSAGE_BYTES`], its bytes were discarded
/// up to the newline, and `buf` must not be parsed.
fn read_message<R: BufRead>(reader: &mut R, buf: &mut Vec<u8>) -> std::io::Result<Option<bool>> {
    buf.clear();
    let mut too_long = false;
    let mut any = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            // EOF: deliver a final unterminated message, if any.
            return Ok(if any { Some(too_long) } else { None });
        }
        any = true;
        let (segment, consumed, done) = match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => (&chunk[..i], i + 1, true),
            None => (chunk, chunk.len(), false),
        };
        if !too_long {
            if buf.len() + segment.len() > MAX_MESSAGE_BYTES {
                too_long = true;
                buf.clear();
            } else {
                buf.extend_from_slice(segment);
            }
        }
        reader.consume(consumed);
        if done {
            return Ok(Some(too_long));
        }
    }
}

/// Serve MCP until EOF. Diagnostics, if any, go to stderr; the writer
/// carries only JSON-RPC messages. A malformed message (invalid
/// UTF-8, invalid JSON, oversized) gets a `-32700` parse error and
/// the server keeps serving — one bad line must not kill the session.
fn serve<R: BufRead, W: Write>(reader: &mut R, writer: &mut W, lang: Lang) -> std::io::Result<()> {
    let mut buf = Vec::new();
    while let Some(too_long) = read_message(reader, &mut buf)? {
        let response = if too_long {
            Some(error_response(
                Value::Null,
                -32700,
                format!(
                    "{} {MAX_MESSAGE_BYTES} {}",
                    t(lang, "解析错误：消息超过", "parse error: message exceeds"),
                    t(lang, "字节", "bytes")
                ),
            ))
        } else {
            let trimmed = buf.trim_ascii();
            if trimmed.is_empty() {
                continue;
            }
            match std::str::from_utf8(trimmed) {
                Err(_) => Some(error_response(
                    Value::Null,
                    -32700,
                    t(
                        lang,
                        "解析错误：消息不是有效的 UTF-8",
                        "parse error: message is not valid UTF-8",
                    ),
                )),
                Ok(text) => match parse(text) {
                    Ok(message) => handle(&message, lang),
                    Err(e) => Some(error_response(
                        Value::Null,
                        -32700,
                        format!("{}: {e}", t(lang, "解析错误", "parse error")),
                    )),
                },
            }
        };
        if let Some(response) = response {
            writer.write_all(response.to_json().as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

pub fn serve_stdio(lang: Lang) -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    serve(&mut stdin.lock(), &mut stdout.lock(), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpc(text: &str) -> Option<Value> {
        handle(&parse(text).unwrap(), Lang::En)
    }

    #[test]
    fn initialize_and_tools_list() {
        let init = rpc(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#,
        )
        .unwrap();
        let result = init.get("result").unwrap();
        assert_eq!(
            result.get("protocolVersion").unwrap().as_str(),
            Some("2025-03-26")
        );
        assert_eq!(
            result
                .get("serverInfo")
                .unwrap()
                .get("name")
                .unwrap()
                .as_str(),
            Some("dioramafit")
        );

        let list = rpc(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        let tools = match list.get("result").unwrap().get("tools").unwrap() {
            Value::Arr(items) => items.clone(),
            _ => panic!("tools must be an array"),
        };
        assert_eq!(tools.len(), 1);
        assert_eq!(
            tools[0].get("name").unwrap().as_str(),
            Some("diorama_generate")
        );
    }

    #[test]
    fn notifications_are_never_answered() {
        assert!(rpc(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert!(rpc(
            r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":9}}"#
        )
        .is_none());
        assert!(rpc(r#"{"jsonrpc":"2.0","method":"no/such/method"}"#).is_none());
    }

    #[test]
    fn unknown_method_and_tool_errors() {
        let resp = rpc(r#"{"jsonrpc":"2.0","id":"x","method":"bogus"}"#).unwrap();
        assert_eq!(
            resp.get("error").unwrap().get("code").unwrap().as_i64(),
            Some(-32601)
        );
        assert_eq!(resp.get("id").unwrap().as_str(), Some("x"));

        let resp = rpc(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
        )
        .unwrap();
        assert_eq!(
            resp.get("error").unwrap().get("code").unwrap().as_i64(),
            Some(-32602)
        );
    }

    #[test]
    fn protocol_version_is_negotiated_not_echoed() {
        for (requested, expected) in [
            ("2024-11-05", "2024-11-05"),
            ("2025-03-26", "2025-03-26"),
            ("9999-99-99", LATEST_PROTOCOL),
            ("garbage", LATEST_PROTOCOL),
        ] {
            let request = format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"{requested}"}}}}"#
            );
            let resp = rpc(&request).unwrap();
            assert_eq!(
                resp.get("result")
                    .unwrap()
                    .get("protocolVersion")
                    .unwrap()
                    .as_str(),
                Some(expected),
                "requested {requested}"
            );
        }
        // Missing protocolVersion also negotiates to the latest.
        let resp = rpc(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#).unwrap();
        assert_eq!(
            resp.get("result")
                .unwrap()
                .get("protocolVersion")
                .unwrap()
                .as_str(),
            Some(LATEST_PROTOCOL)
        );
    }

    #[test]
    fn non_object_messages_get_an_error_not_silence() {
        for text in [
            r#"[]"#,
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            "42",
        ] {
            let resp = rpc(text).unwrap();
            assert_eq!(
                resp.get("error").unwrap().get("code").unwrap().as_i64(),
                Some(-32600),
                "message {text}"
            );
        }
    }

    #[test]
    fn bad_lines_do_not_kill_the_session() {
        // Invalid UTF-8, a duplicate key, and an oversized line each
        // get a -32700; the ping after them is still answered.
        let mut input = Vec::new();
        input.extend_from_slice(b"\xff\xfe not utf-8\n");
        input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"id\":2,\"method\":\"ping\"}\n");
        input.extend(std::iter::repeat_n(b'x', MAX_MESSAGE_BYTES + 1));
        input.push(b'\n');
        input.extend_from_slice(b"{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"ping\"}\n");
        let mut reader = std::io::Cursor::new(input);
        let mut out = Vec::new();
        serve(&mut reader, &mut out, Lang::En).unwrap();
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<Value> = text.lines().map(|l| parse(l).unwrap()).collect();
        assert_eq!(lines.len(), 4, "responses: {text}");
        for line in &lines[..3] {
            assert_eq!(
                line.get("error").unwrap().get("code").unwrap().as_i64(),
                Some(-32700)
            );
        }
        assert_eq!(lines[3].get("id").unwrap().as_i64(), Some(9));
        assert!(lines[3].get("result").is_some());
    }

    #[test]
    fn bad_tool_arguments_become_is_error_results() {
        for args in [
            r#"{}"#,                                   // missing out
            r#"{"out":"/tmp/x.glb","theme":"nope"}"#,  // bad theme
            r#"{"out":"/tmp/x.glb","size":99}"#,       // size range
            r#"{"out":"/tmp/x.glb","seed":-1}"#,       // seed type
            r#"{"out":"/tmp/x.glb","surprise":true}"#, // unknown arg
            r#"{"out":"/no/such/dir/x.glb"}"#,         // parent missing
        ] {
            let request = format!(
                r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"diorama_generate","arguments":{args}}}}}"#
            );
            let resp = rpc(&request).unwrap();
            let result = resp.get("result").unwrap();
            assert_eq!(
                result.get("isError"),
                Some(&Value::Bool(true)),
                "args {args}"
            );
        }
    }
}
