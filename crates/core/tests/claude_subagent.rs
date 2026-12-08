use julka_core::agent::AgentEvent;
use julka_core::providers::claude::ClaudeStreamDecoder;

const CAPTURE: &str = include_str!("fixtures/claude_subagent.jsonl");

fn decode_capture() -> Vec<AgentEvent> {
    CAPTURE
        .lines()
        .flat_map(|line| ClaudeStreamDecoder.decode(line).unwrap())
        .collect()
}

fn agent_tool_call_id(events: &[AgentEvent]) -> String {
    events
        .iter()
        .find_map(|event| match event {
            AgentEvent::ToolCall { id, name, .. } if name == "Agent" => Some(id.clone()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_subagent_tool_calls_stay_attached_to_the_agent_tool_call() {
    let events = decode_capture();
    let parent = agent_tool_call_id(&events);

    let subagent_tools: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            AgentEvent::FromSubagent {
                parent_tool_call_id,
                event,
            } if *parent_tool_call_id == parent => match event.as_ref() {
                AgentEvent::ToolCall { name, .. } => Some(name.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();

    assert_eq!(subagent_tools, vec!["Read"]);
}

#[test]
fn the_main_conversation_only_shows_the_agent_tool_call() {
    let main_tools: Vec<String> = decode_capture()
        .into_iter()
        .filter_map(|event| match event {
            AgentEvent::ToolCall { name, .. } => Some(name),
            _ => None,
        })
        .collect();

    assert_eq!(main_tools, vec!["Agent"]);
}

#[test]
fn the_subagent_result_comes_back_to_the_main_conversation_as_text() {
    let events = decode_capture();
    let parent = agent_tool_call_id(&events);

    let main_result = events.iter().find_map(|event| match event {
        AgentEvent::ToolResult {
            tool_call_id,
            output,
            ..
        } if *tool_call_id == parent => Some(output.clone()),
        _ => None,
    });

    assert!(main_result.is_some_and(|output| output.contains("hello")));
}

#[test]
fn the_subagent_tool_result_stays_attached_to_the_subagent() {
    let events = decode_capture();
    let parent = agent_tool_call_id(&events);

    let subagent_results = events
        .iter()
        .filter(|event| {
            matches!(event, AgentEvent::FromSubagent { parent_tool_call_id, event }
                if *parent_tool_call_id == parent
                    && matches!(event.as_ref(), AgentEvent::ToolResult { .. }))
        })
        .count();

    assert_eq!(subagent_results, 1);
}
