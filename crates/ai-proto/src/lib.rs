//! The protocol between Dossier (`dossier-core`) and its local AI helper process (`dossier-ai`).
//!
//! One JSON object per line. The app writes [`Request`]s to the helper's stdin; the helper writes
//! one [`Response`] per request to its stdout, in any order (embeddings run beside generation),
//! matched by `id`. The helper never sees vault keys: only the text and images of the job.
//! It has no network code. It exits when its stdin closes (the app quit or crashed).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What the app asks for.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub op: Op,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Load a generation model now (generate also loads on demand).
    Load { llm: LlmSpec },
    /// One chat turn. Images (in user messages) need a model with an `mmproj`: that is the
    /// vision call. `schema` constrains the answer to JSON of that schema; `tools` are
    /// OpenAI-style function definitions, and calls come back in `tool_calls`.
    Generate {
        llm: LlmSpec,
        messages: Vec<Message>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tools: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        schema: Option<Value>,
        max_tokens: u32,
        temperature: f32,
    },
    /// Embedding vectors, one per text, L2-normalized.
    Embed { embed: EmbedSpec, texts: Vec<String> },
    /// Stop the generation with this id at its next token.
    Cancel { target: u64 },
    Status,
    /// Free every model (memory and GPU).
    Unload,
}

/// A generation model: GGUF files on this PC.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LlmSpec {
    pub model: String,
    /// The vision projector, for models that read images.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mmproj: Option<String>,
    pub n_ctx: u32,
    /// Layers on the GPU (`None`: all that fit, i.e. 999).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_layers: Option<u32>,
    /// Mixture-of-experts models: keep the expert weights of the first N layers in system RAM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_moe: Option<u32>,
    /// The most tokens one image may become (vision models): bounds the projector's memory and
    /// the time per image. `None`: the model's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_max_tokens: Option<u32>,
}

/// The start of the error a load gives when the model and its context do not fit in GPU
/// memory. The app answers by starting a new helper with fewer layers on the GPU.
pub const GPU_MEMORY: &str = "not enough GPU memory";

/// An embedding model: a Qwen3 GGUF and the original model's `tokenizer.json`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct EmbedSpec {
    pub gguf: String,
    pub tokenizer: String,
    pub max_tokens: usize,
    /// Which runtime embeds: [`EMBED_LLAMA`] (llama.cpp, on the GPU when the helper has one) or
    /// [`EMBED_CANDLE`] (candle, CPU; also when empty). Vectors of the two are close but not
    /// equal, so the app keys stored vectors by runtime too.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub engine: String,
    /// llama.cpp only: layers on the GPU (`None`: all).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_layers: Option<u32>,
}

pub const EMBED_LLAMA: &str = "llama";
pub const EMBED_CANDLE: &str = "candle";

/// A compute device the helper's llama.cpp sees (`dossier-ai --devices`, one JSON array).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Device {
    /// `CUDA0`, `Vulkan0`, `Metal`, `CPU`.
    pub name: String,
    /// The GPU's own name, e.g. `NVIDIA GeForce RTX 3060`.
    pub description: String,
    pub backend: String,
    pub memory_total: u64,
    pub memory_free: u64,
    /// `gpu`, `integratedgpu`, `cpu`, `accelerator` or `unknown`.
    pub kind: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Message {
    /// `system`, `user`, `assistant` or `tool`.
    pub role: String,
    #[serde(default)]
    pub content: String,
    /// Base64 image files (JPEG or PNG), user messages only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    /// Earlier calls of an assistant message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Response {
    pub id: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vectors: Vec<Vec<f32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<Stats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
}

impl Response {
    pub fn fail(id: u64, error: impl Into<String>) -> Response {
        Response { id, ok: false, error: Some(error.into()), ..Default::default() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub prompt_tokens: u32,
    pub gen_tokens: u32,
    /// Model load time of this call (0 when it was already loaded).
    pub load_ms: u64,
    pub prompt_ms: u64,
    pub gen_ms: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Status {
    /// The generation model loaded now, if any.
    pub llm: Option<String>,
    pub vision: bool,
    pub embed: Option<String>,
    /// `cuda`, `vulkan`, `metal` or `cpu`: what this helper was built with.
    pub backend: String,
    pub version: String,
}

/// Parse tool calls out of a generated answer. Qwen models write either JSON
/// (`<tool_call>{"name": ..., "arguments": {...}}</tool_call>`, Qwen3 / Qwen3-VL) or XML
/// (`<tool_call><function=name><parameter=p>v</parameter></function></tool_call>`, Qwen3.5+).
/// Returns the text outside the calls and the calls.
pub fn parse_tool_calls(text: &str) -> (String, Vec<ToolCall>) {
    let mut calls = Vec::new();
    let mut rest = String::new();
    let mut s = text;
    while let Some(start) = s.find("<tool_call>") {
        rest.push_str(&s[..start]);
        let after = &s[start + "<tool_call>".len()..];
        let (body, next) = match after.find("</tool_call>") {
            Some(end) => (&after[..end], &after[end + "</tool_call>".len()..]),
            None => (after, ""),
        };
        if let Some(c) = parse_one_call(body.trim()) {
            calls.push(c);
        }
        s = next;
    }
    rest.push_str(s);
    (rest.trim().to_string(), calls)
}

fn parse_one_call(body: &str) -> Option<ToolCall> {
    if body.starts_with('{') {
        let v: Value = serde_json::from_str(body).ok()?;
        let name = v.get("name")?.as_str()?.to_string();
        let mut arguments = v.get("arguments").cloned().unwrap_or(Value::Object(Default::default()));
        if let Some(s) = arguments.as_str() {
            arguments = serde_json::from_str(s).unwrap_or(Value::Object(Default::default()));
        }
        return Some(ToolCall { name, arguments });
    }
    let f = body.strip_prefix("<function=")?;
    let (name, mut params) = f.split_once('>')?;
    let mut args = serde_json::Map::new();
    while let Some(p) = params.find("<parameter=") {
        let after = &params[p + "<parameter=".len()..];
        let (key, after) = after.split_once('>')?;
        let (value, next) = after.split_once("</parameter>").unwrap_or((after, ""));
        let value = value.strip_prefix('\n').unwrap_or(value);
        let value = value.strip_suffix('\n').unwrap_or(value);
        // Numbers, booleans and objects come as JSON; everything else is a string.
        let v = serde_json::from_str::<Value>(value).ok().filter(|v| !v.is_string()).unwrap_or_else(|| Value::String(value.to_string()));
        args.insert(key.trim().to_string(), v);
        params = next;
    }
    Some(ToolCall { name: name.trim().to_string(), arguments: Value::Object(args) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn requests_are_one_flat_json_object() {
        let r = Request { id: 7, op: Op::Cancel { target: 3 } };
        let s = serde_json::to_string(&r).unwrap();
        assert_eq!(s, r#"{"id":7,"op":"cancel","target":3}"#);
        assert_eq!(serde_json::from_str::<Request>(&s).unwrap(), r);
        let s = serde_json::to_string(&Request { id: 1, op: Op::Status }).unwrap();
        assert_eq!(s, r#"{"id":1,"op":"status"}"#);
    }

    #[test]
    fn json_and_xml_tool_calls_parse_the_same() {
        let (text, calls) = parse_tool_calls("Let me look.\n<tool_call>\n{\"name\": \"search_documents\", \"arguments\": {\"query\": \"passport\"}}\n</tool_call>");
        assert_eq!(text, "Let me look.");
        assert_eq!(calls, vec![ToolCall { name: "search_documents".into(), arguments: json!({ "query": "passport" }) }]);
        let (text, calls) = parse_tool_calls("<tool_call>\n<function=list_expiring>\n<parameter=days>\n90\n</parameter>\n</function>\n</tool_call>\n<tool_call>\n<function=search_documents>\n<parameter=query>\nproof of address\n</parameter>\n</function>\n</tool_call>");
        assert_eq!(text, "");
        assert_eq!(calls[0], ToolCall { name: "list_expiring".into(), arguments: json!({ "days": 90 }) });
        assert_eq!(calls[1], ToolCall { name: "search_documents".into(), arguments: json!({ "query": "proof of address" }) });
        // Arguments given as a JSON string, and a call cut off by the token limit.
        let (_, calls) = parse_tool_calls(r#"<tool_call>{"name":"get_document","arguments":"{\"ref\":\"abc\"}"}</tool_call><tool_call>{"name":"#);
        assert_eq!(calls, vec![ToolCall { name: "get_document".into(), arguments: json!({ "ref": "abc" }) }]);
        assert_eq!(parse_tool_calls("No tools needed.").1, vec![]);
    }
}
