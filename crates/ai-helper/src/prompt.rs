//! Chat messages to a Qwen ChatML prompt, the way the models' own chat templates write it.
//! Every model in Dossier's registry is a Qwen model; other families are refused at load.

use dossier_ai_proto::Message;
use serde_json::Value;

/// The image marker mtmd replaces with the image tokens (it adds `<|vision_start|>` and
/// `<|vision_end|>` itself for Qwen-VL projectors).
pub const MEDIA: &str = "<__media__>";

/// How a model writes tool calls, read from its chat template.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToolStyle {
    /// `<tool_call>{"name": ..., "arguments": {...}}</tool_call>` (Qwen3, Qwen3-VL).
    Json,
    /// `<tool_call><function=name><parameter=p>v</parameter></function></tool_call>` (Qwen3.5+).
    Xml,
}

#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub tools: ToolStyle,
    /// Hybrid thinking models (Qwen3.5+): an empty think block turns thinking off.
    pub thinks: bool,
}

impl Style {
    pub fn from_template(t: &str) -> Style {
        Style { tools: if t.contains("<function=") { ToolStyle::Xml } else { ToolStyle::Json }, thinks: t.contains("<think>") }
    }
}

fn tools_block(tools: &Value, style: ToolStyle) -> String {
    let list: String = tools.as_array().into_iter().flatten().map(|t| format!("\n{}", serde_json::to_string(t).unwrap_or_default())).collect();
    match style {
        ToolStyle::Json => format!(
            "# Tools\n\nYou may call one or more functions to assist with the user query.\n\nYou are provided with function signatures within <tools></tools> XML tags:\n<tools>{list}\n</tools>\n\nFor each function call, return a json object with function name and arguments within <tool_call></tool_call> XML tags:\n<tool_call>\n{{\"name\": <function-name>, \"arguments\": <args-json-object>}}\n</tool_call>"
        ),
        ToolStyle::Xml => format!(
            "# Tools\n\nYou have access to the following functions:\n\n<tools>{list}\n</tools>\n\nIf you choose to call a function ONLY reply in the following format with NO suffix:\n\n<tool_call>\n<function=example_function_name>\n<parameter=example_parameter_1>\nvalue_1\n</parameter>\n<parameter=example_parameter_2>\nThis is the value for the second parameter\nthat can span\nmultiple lines\n</parameter>\n</function>\n</tool_call>\n\n<IMPORTANT>\nReminder:\n- Function calls MUST follow the specified format: an inner <function=...></function> block must be nested within <tool_call></tool_call> XML tags\n- Required parameters MUST be specified\n- You may provide optional reasoning for your function call in natural language BEFORE the function call, but NOT after\n- If there is no function call available, answer the question like normal with your current knowledge and do not tell the user about function calls\n</IMPORTANT>"
        ),
    }
}

fn calls_text(m: &Message, style: ToolStyle) -> String {
    let mut s = String::new();
    for c in &m.tool_calls {
        match style {
            ToolStyle::Json => s.push_str(&format!("\n<tool_call>\n{}\n</tool_call>", serde_json::json!({ "name": c.name, "arguments": c.arguments }))),
            ToolStyle::Xml => {
                s.push_str(&format!("\n<tool_call>\n<function={}>\n", c.name));
                for (k, v) in c.arguments.as_object().into_iter().flatten() {
                    let v = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
                    s.push_str(&format!("<parameter={k}>\n{v}\n</parameter>\n"));
                }
                s.push_str("</function>\n</tool_call>");
            }
        }
    }
    s
}

/// The full prompt, ending with the open assistant turn. Images become [`MEDIA`] markers at the
/// start of their user message, in order.
pub fn render(messages: &[Message], tools: Option<&Value>, style: Style) -> String {
    let mut out = String::new();
    let mut rest = messages;
    let system = messages.first().filter(|m| m.role == "system").map(|m| m.content.trim().to_string());
    if system.is_some() {
        rest = &messages[1..];
    }
    match (tools.filter(|t| t.as_array().is_some_and(|a| !a.is_empty())), system) {
        (Some(t), sys) => {
            let block = tools_block(t, style.tools);
            let text = match (style.tools, sys) {
                (ToolStyle::Json, Some(s)) => format!("{s}\n\n{block}"),
                (ToolStyle::Xml, Some(s)) => format!("{block}\n\n{s}"),
                (_, None) => block,
            };
            out.push_str(&format!("<|im_start|>system\n{text}<|im_end|>\n"));
        }
        (None, Some(s)) => out.push_str(&format!("<|im_start|>system\n{s}<|im_end|>\n")),
        (None, None) => {}
    }
    let mut i = 0;
    while i < rest.len() {
        let m = &rest[i];
        match m.role.as_str() {
            "tool" => {
                out.push_str("<|im_start|>user");
                while i < rest.len() && rest[i].role == "tool" {
                    out.push_str(&format!("\n<tool_response>\n{}\n</tool_response>", rest[i].content.trim()));
                    i += 1;
                }
                out.push_str("<|im_end|>\n");
                continue;
            }
            "assistant" => {
                let text = m.content.trim();
                let calls = calls_text(m, style.tools);
                let calls = if text.is_empty() { calls.trim_start().to_string() } else { calls };
                out.push_str(&format!("<|im_start|>assistant\n{text}{calls}<|im_end|>\n"));
            }
            role => {
                let media: String = m.images.iter().map(|_| format!("{MEDIA}\n")).collect();
                out.push_str(&format!("<|im_start|>{role}\n{media}{}<|im_end|>\n", m.content.trim()));
            }
        }
        i += 1;
    }
    out.push_str("<|im_start|>assistant\n");
    if style.thinks {
        out.push_str("<think>\n\n</think>\n\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use dossier_ai_proto::ToolCall;
    use serde_json::json;

    fn msg(role: &str, content: &str) -> Message {
        Message { role: role.into(), content: content.into(), ..Default::default() }
    }

    #[test]
    fn plain_chat_and_images() {
        let mut u = msg("user", "Read this.");
        u.images = vec!["AAAA".into()];
        let p = render(&[msg("system", "Be brief."), u], None, Style { tools: ToolStyle::Json, thinks: false });
        assert_eq!(p, "<|im_start|>system\nBe brief.<|im_end|>\n<|im_start|>user\n<__media__>\nRead this.<|im_end|>\n<|im_start|>assistant\n");
        let p = render(&[msg("user", "Hi")], None, Style { tools: ToolStyle::Xml, thinks: true });
        assert!(p.ends_with("<|im_start|>assistant\n<think>\n\n</think>\n\n"));
    }

    #[test]
    fn tool_turns_follow_the_qwen_templates() {
        let tools = json!([{ "type": "function", "function": { "name": "search_documents", "parameters": {} } }]);
        let mut a = msg("assistant", "");
        a.tool_calls = vec![ToolCall { name: "search_documents".into(), arguments: json!({ "query": "passport" }) }];
        let msgs = [msg("system", "You are Dossier."), msg("user", "Passport?"), a, msg("tool", "{\"results\":[]}"), msg("tool", "{}")];
        let p = render(&msgs, Some(&tools), Style { tools: ToolStyle::Json, thinks: false });
        assert!(p.starts_with("<|im_start|>system\nYou are Dossier.\n\n# Tools\n"));
        assert!(p.contains("<|im_start|>assistant\n<tool_call>\n{\"arguments\":{\"query\":\"passport\"},\"name\":\"search_documents\"}\n</tool_call><|im_end|>\n"));
        assert!(p.contains("<|im_start|>user\n<tool_response>\n{\"results\":[]}\n</tool_response>\n<tool_response>\n{}\n</tool_response><|im_end|>\n"));
        let p = render(&msgs, Some(&tools), Style { tools: ToolStyle::Xml, thinks: true });
        assert!(p.starts_with("<|im_start|>system\n# Tools\n\nYou have access"));
        assert!(p.contains("</IMPORTANT>\n\nYou are Dossier.<|im_end|>"));
        assert!(p.contains("<tool_call>\n<function=search_documents>\n<parameter=query>\npassport\n</parameter>\n</function>\n</tool_call><|im_end|>"));
    }
}
