# Claude Code captures

Real `stream-json` output of Claude Code 2.1.337, cleaned up: paths replaced by `/repo`, session ids fixed, hook and MCP details removed, thinking signatures emptied.

| File | Command |
|---|---|
| `claude_stream.jsonl` | `claude -p --model haiku --output-format stream-json --verbose "Read note.txt and tell me its content in one word."` |
| `claude_permission.jsonl` | `claude -p --model haiku --input-format stream-json --output-format stream-json --verbose --permission-mode default --permission-prompt-tool stdio`, prompt sent on stdin, permission answered with a `control_response` (`behavior: allow`) |
| `claude_failure.jsonl` | same with `--input-format stream-json --max-turns 1 --permission-mode bypassPermissions` |
| `claude_subagent.jsonl` | same with `--input-format stream-json --permission-mode bypassPermissions`, prompt asking for a subagent |
| `claude_not_logged_in.jsonl` | `CLAUDE_CONFIG_DIR=<empty dir> claude -p --model haiku --output-format stream-json --verbose -- "hi"` |

Prompts and permission answers are sent on stdin as one JSON object per line:

```json
{"type":"user","message":{"role":"user","content":"…"}}
{"type":"control_response","response":{"subtype":"success","request_id":"…","response":{"behavior":"allow","updatedInput":{}}}}
```
