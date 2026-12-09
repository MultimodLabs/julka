use serde_json::Value;

use crate::agent::AgentEvent;
use crate::providers::DecodeError;

use super::json::{content_blocks, input_or_empty, required};

pub(super) fn assistant_events(message: &Value) -> Result<Vec<AgentEvent>, DecodeError> {
    if message["is_api_error_message"] == true {
        return Ok(vec![]);
    }
    content_blocks(message)
        .filter_map(|block| assistant_event(block).transpose())
        .collect()
}

pub(super) fn tool_results(message: &Value) -> Result<Vec<AgentEvent>, DecodeError> {
    content_blocks(message)
        .filter_map(|block| tool_result(block).transpose())
        .collect()
}

fn assistant_event(block: &Value) -> Result<Option<AgentEvent>, DecodeError> {
    match block["type"].as_str() {
        Some("text") => Ok(Some(AgentEvent::AssistantText {
            text: required(block, "text", "text")?,
        })),
        Some("tool_use") => Ok(Some(AgentEvent::ToolCall {
            id: required(block, "id", "tool call")?,
            name: required(block, "name", "tool call")?,
            input: input_or_empty(&block["input"]),
        })),
        _ => Ok(None),
    }
}

fn tool_result(block: &Value) -> Result<Option<AgentEvent>, DecodeError> {
    if block["type"] != "tool_result" {
        return Ok(None);
    }
    Ok(Some(AgentEvent::ToolResult {
        tool_call_id: required(block, "tool_use_id", "tool result")?,
        output: tool_output(&block["content"]),
        is_error: block["is_error"].as_bool().unwrap_or(false),
    }))
}

fn tool_output(content: &Value) -> String {
    match content {
        Value::Array(blocks) => blocks
            .iter()
            .map(output_block)
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Object(_) => output_block(content),
        other => other.as_str().unwrap_or_default().to_owned(),
    }
}

fn output_block(block: &Value) -> String {
    match block["text"].as_str() {
        Some(text) => text.to_owned(),
        None => format!("[{}]", block["type"].as_str().unwrap_or("content")),
    }
}

#[cfg(test)]
mod tests {
    use crate::agent::AgentEvent;
    use crate::providers::claude::ClaudeStreamDecoder;
    use crate::providers::claude::decoder::test_support::missing;

    #[test]
    fn assistant_text_is_decoded() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done."}]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::AssistantText {
                text: "Done.".into()
            }])
        );
    }

    #[test]
    fn tool_call_is_decoded_with_its_input() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"a.txt"}}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolCall {
                id: "t1".into(),
                name: "Read".into(),
                input: serde_json::json!({"file_path": "a.txt"}),
            }])
        );
    }

    #[test]
    fn tool_result_is_decoded() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"t1","content":"hello"}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "hello".into(),
                is_error: false,
            }])
        );
    }

    #[test]
    fn failed_tool_result_is_marked_as_error() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"t2","is_error":true,"content":"no such file"}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t2".into(),
                output: "no such file".into(),
                is_error: true,
            }])
        );
    }

    #[test]
    fn tool_result_text_blocks_are_joined_by_lines() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"t2",
             "content":[{"type":"text","text":"first"},{"type":"text","text":"second"}]}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t2".into(),
                output: "first\nsecond".into(),
                is_error: false,
            }])
        );
    }

    #[test]
    fn non_text_tool_output_is_shown_as_a_placeholder() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"t3",
             "content":[{"type":"text","text":"screenshot:"},{"type":"image","source":{}}]}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t3".into(),
                output: "screenshot:\n[image]".into(),
                is_error: false,
            }])
        );
    }

    #[test]
    fn tool_call_without_input_gets_an_empty_input() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read"}]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolCall {
                id: "t1".into(),
                name: "Read".into(),
                input: serde_json::json!({}),
            }])
        );
    }

    #[test]
    fn assistant_blocks_keep_their_order() {
        let line = r#"{"type":"assistant","message":{"content":[
            {"type":"text","text":"Reading it."},
            {"type":"tool_use","id":"t1","name":"Read","input":{}}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![
                AgentEvent::AssistantText {
                    text: "Reading it.".into()
                },
                AgentEvent::ToolCall {
                    id: "t1".into(),
                    name: "Read".into(),
                    input: serde_json::json!({}),
                },
            ])
        );
    }

    #[test]
    fn assistant_thinking_block_is_ignored() {
        let line =
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"hmm"}]}}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn user_text_block_is_ignored() {
        let line = r#"{"type":"user","message":{"content":[{"type":"text","text":"hi"}]}}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn text_block_without_text_is_malformed() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"text"}]}}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), missing("text", "text"));
    }

    #[test]
    fn tool_call_without_id_is_malformed() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{}}]}}"#;
        assert_eq!(ClaudeStreamDecoder.decode(line), missing("tool call", "id"));
    }

    #[test]
    fn tool_call_without_name_is_malformed() {
        let line = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","input":{}}]}}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("tool call", "name")
        );
    }

    #[test]
    fn tool_result_without_tool_use_id_is_malformed() {
        let line =
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"x"}]}}"#;
        assert_eq!(
            ClaudeStreamDecoder.decode(line),
            missing("tool result", "tool_use_id")
        );
    }

    #[test]
    fn tool_result_without_content_has_an_empty_output() {
        let line =
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1"}]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: String::new(),
                is_error: false,
            }])
        );
    }

    #[test]
    fn tool_output_block_without_type_is_shown_as_content() {
        let line = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{}]}]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "[content]".into(),
                is_error: false,
            }])
        );
    }

    #[test]
    fn api_error_message_is_not_shown_as_agent_text() {
        let line = r#"{"type":"assistant","is_api_error_message":true,"error":"authentication_failed",
            "message":{"content":[{"type":"text","text":"Not logged in · Please run /login"}]}}"#;

        assert_eq!(ClaudeStreamDecoder.decode(line), Ok(vec![]));
    }

    #[test]
    fn tool_output_given_as_a_single_block_is_kept() {
        let line = r#"{"type":"user","message":{"content":[
            {"type":"tool_result","tool_use_id":"t1","content":{"type":"text","text":"done"}}
        ]}}"#;

        let events = ClaudeStreamDecoder.decode(line);

        assert_eq!(
            events,
            Ok(vec![AgentEvent::ToolResult {
                tool_call_id: "t1".into(),
                output: "done".into(),
                is_error: false,
            }])
        );
    }
}
