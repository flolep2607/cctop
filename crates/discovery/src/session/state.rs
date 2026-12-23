//! What a session is doing now, read off the newest records of its transcript
//! (or its database, for the agents that keep no log to tail).

use super::{Discovered, devin, opencode, read_tail, vibe};
use crate::{ActivityState, Permission, Provider};

/// What the newest events say about a session: what it is doing, and how much
/// it asks before it acts.
///
/// Both come off the same tail, so they are read together — a second pass over
/// the last 64KB of every transcript, on every refresh, to answer one more
/// question would be the kind of per-tick waste `proc` was just relieved of.
///
/// The permission mode is only carried by Claude Code, on each `user` record,
/// and the newest one wins: it is a setting the user can change mid-session.
pub fn live_state(session: &Discovered) -> (ActivityState, Option<Permission>) {
    let Some(file) = session.data_file.as_ref() else {
        return (ActivityState::Working, None);
    };
    if session.provider == Provider::OpenCode {
        return (opencode::activity_state_at(file, &session.session_id), None);
    }
    // Devin's transcript is one JSON document, not a line-delimited log — the
    // per-line tail walk below would never parse a record out of it. The
    // conversation's newest node in the database says the same thing faster.
    if session.provider == Provider::Devin {
        return devin::live_state(session);
    }
    // Vibe's state is in its journal or its last message, either way a read
    // of its own rather than this walk.
    if session.provider == Provider::Vibe {
        return vibe::live_state(session);
    }
    // In the archive, where nobody is in it and its end is a long way in.
    if !file.exists() {
        return (ActivityState::Working, None);
    }
    let Some(text) = read_tail(file, 65_536) else {
        return (ActivityState::Working, None);
    };

    // Found on the way to the state, which is why the walk is not cut short the
    // moment the state is known: the newest record that names a mode may be
    // older than the newest record that names a state.
    let mut permission = None;
    let mut state = None;
    for line in text.lines().rev() {
        let Ok(item) = serde_json::from_str::<serde_json::Value>(line.trim()) else {
            continue;
        };
        if permission.is_none() {
            permission = item
                .get("permissionMode")
                .and_then(|v| v.as_str())
                .and_then(Permission::parse);
        }
        if state.is_some() {
            if permission.is_some() {
                break;
            }
            continue;
        }
        state = activity_of(session.provider, &item);
    }
    (state.unwrap_or(ActivityState::Working), permission)
}

/// What one record says about the session's state, or `None` if it says nothing
/// and the walk should carry on past it.
fn activity_of(provider: Provider, item: &serde_json::Value) -> Option<ActivityState> {
    if let Some(state) = turn_ended(item) {
        return Some(state);
    }
    // How Codex records a turn that was interrupted: over, and yours again.
    if item.pointer("/payload/type").and_then(|t| t.as_str()) == Some("turn_aborted") {
        return Some(ActivityState::WaitingForInput);
    }
    if is_api_error_event(item) {
        return Some(ActivityState::ApiError);
    }
    if provider == Provider::Antigravity {
        let field = |key: &str| item.get(key).and_then(serde_json::Value::as_str);
        match (field("type"), field("status")) {
            // Newest in the file, so nothing was retried after it.
            (Some("ERROR_MESSAGE"), _) | (Some("PLANNER_RESPONSE"), Some("ERROR")) => {
                return Some(ActivityState::ApiError);
            }
            // The person stopped the turn.
            (Some("PLANNER_RESPONSE"), Some("CANCELED")) => {
                return Some(ActivityState::WaitingForInput);
            }
            _ => {}
        }
    }
    if is_waiting_for_input_event(provider, item) {
        return Some(ActivityState::WaitingForInput);
    }
    if is_passive_event(item) {
        return None;
    }
    // The newest meaningful event was ordinary progress (a tool call, result,
    // or stream event), so do not let an older completed answer make the row
    // look like it is awaiting input.
    Some(ActivityState::Working)
}

/// Token counters and turn metadata are often appended after the event that
/// actually describes the agent's state.  Ignore them while walking backwards
/// so a finished response is still shown as waiting for the user.
fn is_passive_event(item: &serde_json::Value) -> bool {
    let kind = item
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if matches!(kind, "session_meta" | "turn_context") {
        return true;
    }
    kind == "event_msg"
        && item
            .get("payload")
            .and_then(|p| p.get("type"))
            .and_then(serde_json::Value::as_str)
            == Some("token_count")
}

/// Cursor's `{"type":"turn_ended","status":…}` line, the one transcript record
/// that says outright a turn is over — so unlike the other harnesses, a
/// finished Cursor turn is visible on disk without a hook.
///
/// Cursor files a user's own Stop under `status: "error"` too ("User aborted
/// request", "Canceled"), and on real transcripts that is 41 of every 42
/// errors. Read as an API error, nearly every interrupted turn would draw red,
/// so an error whose text says it was aborted or cancelled is the user's move
/// like any other ended turn, and only the rest is an API error.
fn turn_ended(item: &serde_json::Value) -> Option<ActivityState> {
    if item.get("type").and_then(serde_json::Value::as_str) != Some("turn_ended") {
        return None;
    }
    if item.get("status").and_then(serde_json::Value::as_str) != Some("error") {
        return Some(ActivityState::WaitingForInput);
    }
    let error = item
        .get("error")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    Some(if error.contains("abort") || error.contains("cancel") {
        ActivityState::WaitingForInput
    } else {
        ActivityState::ApiError
    })
}

fn is_api_error_event(item: &serde_json::Value) -> bool {
    let kind = item
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let subtype = item
        .get("subtype")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if matches!(kind, "error" | "api_error") || matches!(subtype, "api_error" | "error") {
        return true;
    }
    // Claude Code writes a refused turn — a spent weekly or session limit, an
    // unreachable API, an expired login — as an ordinary assistant text
    // message from model `<synthetic>`, flagged only by this. Unread, the
    // text block made it a finished answer: the user's turn, not an error.
    if item["isApiErrorMessage"] == true {
        return true;
    }
    let payload = item.get("payload").unwrap_or(item);
    matches!(
        payload.get("type").and_then(serde_json::Value::as_str),
        Some("error" | "api_error" | "stream_error")
    )
}

fn is_waiting_for_input_event(provider: Provider, item: &serde_json::Value) -> bool {
    match provider {
        Provider::Claude | Provider::Cursor => {
            // The same message shape, except that Claude Code says whose turn
            // it is in `type` and Cursor in `role`.
            let speaker = if provider == Provider::Cursor {
                "role"
            } else {
                "type"
            };
            if item.get(speaker).and_then(serde_json::Value::as_str) != Some("assistant") {
                return false;
            }
            let Some(blocks) = item
                .get("message")
                .and_then(|m| m.get("content"))
                .and_then(serde_json::Value::as_array)
            else {
                return false;
            };
            blocks.iter().any(|b| {
                matches!(
                    b.get("type").and_then(serde_json::Value::as_str),
                    Some("tool_use" | "toolCall")
                ) && b
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(is_input_request_tool)
            })
        }
        Provider::Codex => {
            let payload = item.get("payload").unwrap_or(item);
            matches!(
                item.get("type").and_then(serde_json::Value::as_str),
                Some("function_call" | "custom_tool_call" | "response_item")
            ) && payload
                .get("name")
                .and_then(serde_json::Value::as_str)
                .is_some_and(is_input_request_tool)
        }
        Provider::Pi => {
            item.get("type").and_then(serde_json::Value::as_str) == Some("message")
                && item
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|blocks| {
                        blocks.iter().any(|b| {
                            b.get("type").and_then(serde_json::Value::as_str) == Some("toolCall")
                                && b.get("name")
                                    .and_then(serde_json::Value::as_str)
                                    .is_some_and(is_input_request_tool)
                        })
                    })
        }
        Provider::Gemini => {
            item.get("type").and_then(serde_json::Value::as_str) == Some("gemini")
                && item
                    .get("toolCalls")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|calls| {
                        calls.iter().any(|call| {
                            call.get("name")
                                .and_then(serde_json::Value::as_str)
                                .is_some_and(is_input_request_tool)
                        })
                    })
        }
        // OpenCode keeps no transcript to tail, and Windsurf's conversation blob
        // is one SQLite value rewritten wholesale rather than a growing log, so
        // neither has a "newest event" this walk could read. Devin never gets
        // here — live_state hands it to its own database read first, as it
        // does Vibe to its journal.
        Provider::OpenCode | Provider::Devin | Provider::Vibe | Provider::Windsurf => false,
        // ponytail: a question only. A turn that ended with no tool call is
        // not proof `agy` is waiting — about half are followed by a background
        // task or subagent reporting back — so a finished turn is left to the
        // `Stop` hook, whose `fullyIdle` says which it was.
        Provider::Antigravity => {
            item.get("type").and_then(serde_json::Value::as_str) == Some("PLANNER_RESPONSE")
                && item
                    .get("tool_calls")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|calls| {
                        calls.iter().any(|call| {
                            call.get("name")
                                .and_then(serde_json::Value::as_str)
                                .is_some_and(is_input_request_tool)
                        })
                    })
        }
    }
}

pub fn is_input_request_tool(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "askuserquestion"
            | "ask_user_question"
            | "ask_question"
            | "ask_user"
            | "askuser"
            | "askquestion"
            | "question"
            | "request_user_input"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifies_completed_assistant_responses_as_waiting() {
        let claude = json!({
            "type": "assistant",
            "message": {"content": [{"type": "tool_use", "name": "AskUserQuestion"}]}
        });
        assert!(is_waiting_for_input_event(Provider::Claude, &claude));

        let codex = json!({
            "type": "function_call",
            "payload": {"name": "request_user_input"}
        });
        assert!(is_waiting_for_input_event(Provider::Codex, &codex));
    }

    #[test]
    fn an_agy_question_and_a_failed_turn_are_not_work_in_progress() {
        let state = |item| activity_of(Provider::Antigravity, &item);
        let call = |tool: &str| json!({"type": "PLANNER_RESPONSE", "status": "DONE", "tool_calls": [{"name": tool}]});
        assert_eq!(
            state(call("ask_question")),
            Some(ActivityState::WaitingForInput)
        );
        assert_eq!(state(call("run_command")), Some(ActivityState::Working));
        assert_eq!(
            state(json!({"type": "PLANNER_RESPONSE", "status": "DONE"})),
            Some(ActivityState::Working),
            "a turn's end may only be a pause for background work"
        );
        assert_eq!(
            state(json!({"type": "PLANNER_RESPONSE", "status": "CANCELED"})),
            Some(ActivityState::WaitingForInput)
        );
        for failed in [
            json!({"type": "ERROR_MESSAGE", "status": "DONE", "error": "503"}),
            json!({"type": "PLANNER_RESPONSE", "status": "ERROR"}),
        ] {
            assert_eq!(state(failed), Some(ActivityState::ApiError));
        }
    }

    #[test]
    fn keeps_tool_turns_and_api_errors_distinct() {
        let tool_turn = json!({
            "type": "assistant",
            "message": {"content": [{"type": "tool_use", "name": "Read"}]}
        });
        assert!(!is_waiting_for_input_event(Provider::Claude, &tool_turn));

        let error = json!({"type": "system", "subtype": "api_error"});
        assert!(is_api_error_event(&error));

        // The shape Claude Code writes for a spent limit, as found on disk.
        let limit = json!({
            "type": "assistant",
            "isApiErrorMessage": true,
            "error": "rate_limit",
            "message": {"model": "<synthetic>", "role": "assistant", "content": [
                {"type": "text", "text": "You've hit your weekly limit · resets Nov 1, 6am (Pacific/Auckland)"}
            ]}
        });
        assert_eq!(
            activity_of(Provider::Claude, &limit),
            Some(ActivityState::ApiError)
        );
    }

    /// An interrupted Codex turn read as an API error drew the row red, and
    /// counted towards a provider outage nobody was having.
    #[test]
    fn an_interrupted_codex_turn_is_the_users_move() {
        let aborted = json!({
            "type": "event_msg",
            "payload": {"type": "turn_aborted", "reason": "interrupted"}
        });
        assert_eq!(
            activity_of(Provider::Codex, &aborted),
            Some(ActivityState::WaitingForInput)
        );
    }

    #[test]
    fn ignores_codex_token_bookkeeping_when_finding_last_state() {
        let item = json!({
            "type": "event_msg",
            "payload": {"type": "token_count"}
        });
        assert!(is_passive_event(&item));
    }
}
