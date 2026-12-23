//! Codex session discovery and rollout extraction.

use super::codex_line::{self, Line, Payload, TokenUsage};
use super::extract;
use super::lenient::{Lenient, Object, Str};
use super::{
    CodexRates, ContextUsage, Costs, Metrics, ModelBreakdown, Session, SessionData, Subagent,
    SubagentStatus, Tokens,
};
use crate::config::CODEX_DEFAULT_CTX;
use crate::pricing;
use crate::util;
// Finding the rollouts is cctop-discovery's; reading their turns is here.
use cctop_discovery::session::codex as found;
use rayon::prelude::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// A Codex `exec` wrapper delegates to a concrete nested tool.  The rollout
/// records the wrapper as the call name, but showing that in the activity pane
/// obscures whether the agent read, edited, or ran a command.
fn unwrap_exec(source: &str) -> Option<(String, Value)> {
    // The source can contain a patch or shell command mentioning `tools.`.
    // Only a real invocation is the tool delegated by the wrapper.
    let start = tool_call_start(source)?;
    parse_tool_call(source, start).map(|(name, args, _)| (name, args))
}

/// Every `tools.*` call in an `exec` payload, in source order.
///
/// One entry can delegate to several tools at once — the agent batches them as
/// `await Promise.all([tools.a(…), tools.b(…)])` — and each element is a real
/// call that belongs in the activity pane. Returning only the first undercounted
/// tool use and hid whichever commands came after it.
///
// ponytail: counts calls written in the source. A runtime fan-out such as
// `ids.map(id => tools.write_stdin({session_id: id}))` is one call textually but
// many at execution, so it still counts once. Reading the matching
// `function_call_output` entries would recover the real number, if it matters.
fn unwrap_exec_all(source: &str) -> Vec<(String, Value)> {
    let mut calls = Vec::new();
    let mut from = 0;
    while let Some(offset) = find_outside_strings(&source[from..], b"tools.") {
        // `find_outside_strings` reports the offset *after* the match, so `start`
        // always advances and the loop cannot spin on an unparseable call.
        let start = from + offset;
        match parse_tool_call(source, start) {
            Some((name, args, end)) => {
                calls.push((name, args));
                from = end;
            }
            None => from = start,
        }
    }
    calls
}

/// Parse one `tools.<name>(<args>)` call whose name begins at `start`, returning
/// the name, its arguments, and the offset just past the closing parenthesis.
fn parse_tool_call(source: &str, start: usize) -> Option<(String, Value, usize)> {
    let name_end =
        source[start..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))? + start;
    let name = &source[start..name_end];
    let open = source[name_end..].find('(')? + name_end;
    let body = parenthesized(source, open)?;
    let trimmed = body.trim();
    let args = serde_json::from_str(trimmed)
        .or_else(|_| serde_json::from_str(&quote_bare_keys(trimmed)))
        .unwrap_or_else(|_| bound_json_string(source, open, trimmed).unwrap_or(Value::Null));
    // `parenthesized` yields `open + 1 .. open + offset`, so the closing paren
    // sits at `open + offset` and the call ends one byte past it.
    let end = open + body.len() + 2;
    Some((name.to_string(), args, end))
}

/// Byte offset immediately after `tools.` in executable JavaScript, not inside
/// a quoted patch/string argument.
///
/// A directly awaited call is the most reliable signal, so it wins. But the
/// agent also batches tools inside a wrapper — `await Promise.all([tools.a(…),
/// tools.b(…)])` — where nothing is awaited directly and requiring `await
/// tools.` left the raw JavaScript on screen. Fall back to the first call there.
///
/// This picks a single representative call, for callers that want one name.
/// Extraction records every call via `unwrap_exec_all`.
fn tool_call_start(source: &str) -> Option<usize> {
    find_outside_strings(source, b"await tools.")
        .or_else(|| find_outside_strings(source, b"tools."))
}

/// Byte offset immediately after `needle`, skipping string literals.
fn find_outside_strings(source: &str, needle: &[u8]) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut quote = None;
    let mut escaped = false;
    for (index, &byte) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == q {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'\"' | b'`' => quote = Some(byte),
            _ if bytes[index..].starts_with(needle) => return Some(index + needle.len()),
            _ => {}
        }
    }
    None
}

/// Quote bare object keys so a JavaScript object literal parses as JSON.
///
/// `exec` is handed JavaScript, so payloads are literals like `{cmd:"ls"}`
/// rather than JSON. Left unparsed, roughly two thirds of Codex tool calls
/// reached the activity pane with no arguments, losing the command or file
/// that makes the entry worth reading.
///
/// Only keys are rewritten. Values that are JavaScript expressions rather than
/// literals still will not parse, and fall through to `bound_json_string`.
fn quote_bare_keys(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len() + 16);
    let mut quote = None;
    let mut escaped = false;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == q {
                quote = None;
            }
            out.push(byte);
            index += 1;
            continue;
        }
        if matches!(byte, b'\'' | b'\"' | b'`') {
            quote = Some(byte);
            out.push(byte);
            index += 1;
            continue;
        }
        // A key can only start right after the object opens or a comma.
        if matches!(byte, b'{' | b',') {
            let key_start = index + 1 + count_spaces(&bytes[index + 1..]);
            let key_end = key_start
                + bytes[key_start..]
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
                    .count();
            let colon = key_end + count_spaces(&bytes[key_end..]);
            if key_end > key_start && bytes.get(colon) == Some(&b':') {
                out.push(byte);
                out.extend_from_slice(&bytes[index + 1..key_start]);
                out.push(b'"');
                out.extend_from_slice(&bytes[key_start..key_end]);
                out.push(b'"');
                // Leave the spacing and the colon to the normal path.
                index = key_end;
                continue;
            }
        }
        out.push(byte);
        index += 1;
    }
    // Only ASCII quotes were inserted, at ASCII boundaries.
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

fn count_spaces(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_whitespace()).count()
}

/// Whether a tool's recorded output reports a failure.
///
/// Codex has no `is_error` flag. What it does record is the sandbox's own
/// summary line — `Script completed` on success against `Script failed` or
/// `Script error:` — and, for the structured form, a process exit code. Both are
/// checked; anything unrecognised counts as success, so an unfamiliar output
/// shape leaves the call unmarked rather than falsely flagged.
fn output_failed(output: Option<&Value>) -> bool {
    let Some(output) = output else {
        return false;
    };
    match output {
        // `[{type, text}]` content blocks, or a bare string.
        Value::Array(items) => items.iter().any(|item| {
            item.get("text")
                .and_then(Value::as_str)
                .is_some_and(text_reports_failure)
        }),
        Value::String(text) => {
            // The structured form arrives as JSON inside the string.
            if let Ok(parsed) = serde_json::from_str::<Value>(text)
                && let Some(code) = parsed.get("metadata").and_then(|m| m.get("exit_code"))
            {
                return code.as_i64().is_some_and(|c| c != 0);
            }
            text_reports_failure(text)
        }
        _ => false,
    }
}

fn text_reports_failure(text: &str) -> bool {
    let head = text.trim_start();
    if head.starts_with("Script failed")
        || head.starts_with("Script error")
        || head.starts_with("apply_patch verification failed")
    {
        return true;
    }
    // The shell's plain-text form: a few header lines, then `Output:` and
    // whatever the command printed. Only the header is read, so a program that
    // prints "Process exited with code 1" itself cannot flag its own call.
    // Unread, a failing `cargo test` counted as a success, and every Codex
    // session reported no tool errors at all.
    head.lines()
        .take_while(|l| !l.starts_with("Output:"))
        .filter_map(|l| {
            l.strip_prefix("Process exited with code ")
                .or_else(|| l.strip_prefix("Exit code: "))
        })
        .any(|code| code.trim().parse::<i64>().is_ok_and(|c| c != 0))
}

/// Resolve the common `const patch = "..."; tools.apply_patch(patch)` shape.
/// `exec` receives JavaScript source rather than structured arguments, so a
/// bare identifier otherwise loses the patch text needed for file and delta
/// extraction. Intentionally only JSON double-quoted strings are resolved.
fn bound_json_string(source: &str, before: usize, identifier: &str) -> Option<Value> {
    if identifier.is_empty()
        || !identifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    let prefix = format!("const {identifier} =");
    let start = source[..before].rfind(&prefix)? + prefix.len();
    let value = source[start..].trim_start();
    if !value.starts_with('"') {
        return None;
    }

    let mut escaped = false;
    for (offset, byte) in value.as_bytes().iter().enumerate().skip(1) {
        if escaped {
            escaped = false;
        } else if *byte == b'\\' {
            escaped = true;
        } else if *byte == b'"' {
            return serde_json::from_str(&value[..=offset]).ok();
        }
    }
    None
}

/// Contents of a balanced call argument list, excluding the outer parens.
/// Tool payloads are JSON, so handling quoted strings and escapes is enough
/// to avoid mistaking parentheses inside shell commands for the call boundary.
fn parenthesized(source: &str, open: usize) -> Option<&str> {
    let bytes = source.as_bytes();
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (offset, &byte) in bytes[open..].iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == q {
                quote = None;
            }
            continue;
        }
        match byte {
            b'\'' | b'\"' | b'`' => quote = Some(byte),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return source.get(open + 1..open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Convert the functions used inside Codex's `exec` wrapper into the common
/// tool names and argument shapes understood by the activity renderer.
fn normalise_exec_tool(name: String, mut args: Value) -> (String, Value) {
    match name.as_str() {
        "exec_command" => {
            if let Some(object) = args.as_object_mut()
                && let Some(cmd) = object.remove("cmd")
            {
                object.insert("command".to_string(), cmd);
            }
            ("Bash".to_string(), args)
        }
        "view_image" => {
            if let Some(object) = args.as_object_mut()
                && let Some(path) = object.remove("path")
            {
                object.insert("file_path".to_string(), path);
            }
            ("Read".to_string(), args)
        }
        "read_mcp_resource" => {
            if let Some(object) = args.as_object_mut()
                && let Some(uri) = object.remove("uri")
            {
                object.insert("file_path".to_string(), uri);
            }
            ("Read".to_string(), args)
        }
        _ => (name, args),
    }
}

/// All Codex rollout sessions, newest file first.
pub fn list_sessions() -> Vec<Session> {
    // In parallel, which is why core asks per file rather than calling
    // `found::list`: discovery itself carries no thread pool.
    let files = found::rollouts();
    // Every head before any row, since a subagent's says which row it is part
    // of; the reads are kept, so this is where the parallelism is worth most.
    files.par_iter().for_each(|f| {
        found::collect_static(f);
    });
    found::without_subagents(files)
        .into_par_iter()
        .map(|path| {
            let mut s = Session::from_found(found::discover(path));
            // A session cctop wrote as a handoff into Codex says where it came
            // from. Codex has no room for a record type of its own — an
            // unrecognised one is dropped on read — so the marker rides inside
            // the session metadata, which is the first line either way.
            if let Some(path) = &s.found.data_file {
                s.converted_from = crate::convert::provenance_of_codex(path);
            }
            s
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

/// Raw token counts per time bucket, priced once the model is known.
#[derive(Default, Clone, Copy)]
struct RawBucket {
    input: u64,
    cached_input: u64,
    output: u64,
}

/// Parse a Codex session into cost, token, and activity data, its subagents'
/// rollouts folded in: they have no rows of their own to be counted on.
pub fn extract(path: &Path) -> SessionData {
    let mut data = extract_one(path);
    if data.error.is_none() {
        for file in &super::transcript_files(path)[1..] {
            fold_subagent(&mut data, file);
        }
    }
    data
}

/// Add the subagent whose rollout is `file` to its session's figures and list.
/// Its tool calls carry its id as their origin, as they do for Claude.
///
/// One that will not read costs its own figures, not the session's.
fn fold_subagent(data: &mut SessionData, file: &Path) {
    let child = extract_one(file);
    if child.error.is_some() {
        return;
    }
    add_usage(
        &mut data.tokens,
        &mut data.costs,
        &child.tokens,
        &child.costs,
    );
    for theirs in child.model_breakdown {
        match data
            .model_breakdown
            .iter_mut()
            .find(|m| m.model == theirs.model)
        {
            Some(ours) => {
                add_usage(
                    &mut ours.tokens,
                    &mut ours.costs,
                    &theirs.tokens,
                    &theirs.costs,
                );
                ours.total += theirs.total;
            }
            None => data.model_breakdown.push(theirs),
        }
    }
    for model in child.models {
        if !data.models.contains(&model) {
            data.models.push(model);
        }
    }
    for (ours, theirs) in [
        (&mut data.costs_by_day, &child.costs_by_day),
        (&mut data.costs_by_hour, &child.costs_by_hour),
    ] {
        let ours = Arc::make_mut(ours);
        for (key, models) in theirs.iter() {
            for (model, cost) in models {
                *ours
                    .entry(key.clone())
                    .or_default()
                    .entry(model.clone())
                    .or_default() += cost;
            }
        }
    }
    for (ours, theirs) in [
        (&mut data.tokens_by_day, child.tokens_by_day),
        (&mut data.tokens_by_hour, child.tokens_by_hour),
    ] {
        for (key, models) in theirs {
            for (model, tokens) in models {
                *ours
                    .entry(key.clone())
                    .or_default()
                    .entry(model)
                    .or_default() += tokens;
            }
        }
    }
    for (minute, cost) in child.costs_by_minute {
        *data.costs_by_minute.entry(minute).or_default() += cost;
    }
    data.rates = data.rates.take().or(child.rates);

    let head = found::collect_static(file);
    let touched = crate::config::file_mtime_ms(file) as i64;
    let quiet_at = touched + super::claude::SUBAGENT_QUIET_MS;
    let running = util::now_ms() < quiet_at;
    if running {
        // Nothing is written when it stops, so the clock has to ask again.
        data.recheck_at_ms = Some(data.recheck_at_ms.map_or(quiet_at, |at| at.min(quiet_at)));
    }
    let tool_count = child.metrics.tool_count;
    add_calls(&mut data.metrics, child.metrics, &head.session_id);
    data.subagents.push(Subagent {
        agent_id: head.session_id,
        agent_type: head.agent_nickname,
        description: head
            .agent_path
            .strip_prefix("/root/")
            .unwrap_or(&head.agent_path)
            .to_string(),
        model: child.last_model,
        duration_ms: util::parse_ts(&head.started_at)
            .map_or(0, |t| (touched - t.timestamp_millis()).max(0)),
        started_at: Some(head.started_at).filter(|t| !t.is_empty()),
        last_active: Some(util::ms_to_rfc3339(touched)),
        status: match running {
            true => SubagentStatus::Running,
            false => SubagentStatus::Done,
        },
        cost: child.costs.total,
        tool_count,
        tokens: child.tokens.all_input() + child.tokens.output,
        ..Default::default()
    });
}

/// Add a subagent's calls to its session's. Without them no row would say which
/// files it wrote, and a collision over one would go unseen.
fn add_calls(ours: &mut Metrics, theirs: Metrics, agent_id: &str) {
    ours.tool_count += theirs.tool_count;
    ours.tool_errors += theirs.tool_errors;
    ours.lines_added += theirs.lines_added;
    ours.lines_removed += theirs.lines_removed;
    ours.mcp_tool_count += theirs.mcp_tool_count;
    for (name, count) in theirs.tools {
        *ours.tools.entry(name).or_default() += count;
    }
    for name in theirs.mcp_tools {
        if !ours.mcp_tools.contains(&name) {
            ours.mcp_tools.push(name);
        }
    }
    let mut seen = ours.web_searches.iter().cloned().collect();
    for query in &theirs.web_searches {
        extract::note_web(
            &mut ours.web_searches,
            &mut ours.web_search_count,
            &mut seen,
            query,
        );
    }
    for (name, mut calls) in theirs.tool_details {
        for call in &mut calls {
            call.origin = Some(agent_id.to_string());
        }
        let list = ours.tool_details.entry(name).or_default();
        list.append(&mut calls);
        // By time before the cap, which keeps the tail as the newest.
        list.sort_by(|a, b| a.ts.cmp(&b.ts));
        let excess = list.len().saturating_sub(crate::config::MAX_TOOL_DETAILS);
        list.drain(..excess);
    }
}

fn add_usage(tokens: &mut Tokens, costs: &mut Costs, t: &Tokens, c: &Costs) {
    tokens.input += t.input;
    tokens.input_total += t.input_total;
    tokens.cached_input += t.cached_input;
    tokens.output += t.output;
    tokens.reasoning_output += t.reasoning_output;
    tokens.total += t.total;
    costs.input += c.input;
    costs.cached_input += c.cached_input;
    costs.output += c.output;
    costs.total += c.total;
}

/// Parse one rollout, and nothing it spawned.
fn extract_one(path: &Path) -> SessionData {
    let mut model = String::new();
    let mut reasoning_effort: Option<String> = None;
    let mut totals = Tokens::default();
    let mut saw_usage = false;
    // The running total of the last `token_count` counted. Codex re-emits the
    // event unchanged — a rate-limit refresh carries the previous turn's usage
    // again — so one whose total has not moved describes no new tokens.
    let mut counted_total: Option<Value> = None;
    let mut by_day: HashMap<String, RawBucket> = HashMap::new();
    let mut by_hour: HashMap<String, RawBucket> = HashMap::new();
    // Not through `super::record_cost` like the other providers: Codex names
    // its model after the usage it bills, so every bucket is priced at the end.
    let mut by_minute: BTreeMap<i64, RawBucket> = BTreeMap::new();
    let mut metrics = Metrics::default();
    let mut seen_call_ids: HashSet<String> = HashSet::new();
    let mut seen_queries: HashSet<String> = HashSet::new();
    // call_id -> when its output arrived, so calls can be timed.
    let mut result_ts: HashMap<String, String> = HashMap::new();
    let mut failed_calls: HashSet<String> = HashSet::new();
    let mut ultracode_at: Option<String> = None;
    let mut compactions = 0;

    let read = codex_line::for_each(path, |item| {
        let item_type = item.kind.or_empty();
        let payload = item.payload.get();
        let ts = item.timestamp.or_empty();

        // What the person typed. `user_message` is the event Codex raises for
        // it; a rollout without one still carries the prompt as a user
        // message, beside the environment and instructions Codex injects in
        // the same role, which are all tagged blocks starting with `<`.
        let typed: Vec<&str> = match (item_type, payload.and_then(|p| p.kind.get())) {
            ("event_msg", Some("user_message")) => {
                payload.and_then(|p| p.message.get()).into_iter().collect()
            }
            ("response_item", Some("message")) if payload.is_some_and(|p| p.role.is("user")) => {
                payload
                    .into_iter()
                    .flat_map(Payload::texts)
                    .filter(|t| !t.trim_start().starts_with('<'))
                    .collect()
            }
            _ => Vec::new(),
        };
        if typed.iter().any(|t| super::says_ultracode(t)) {
            super::latest(&mut ultracode_at, ts);
        }

        // Not the `context_compacted` event beside it, which some versions
        // leave out.
        if item_type == "compacted" {
            compactions += 1;
        }

        if item_type == "turn_context"
            && let Some(m) = payload.and_then(|p| p.model.get())
        {
            model = m.to_string();
        }
        if item_type == "turn_context"
            && let Some(effort) =
                payload.and_then(|p| p.effort.get().or_else(|| p.reasoning_effort.get()))
        {
            reasoning_effort = Some(effort.to_string());
        }

        let info = payload
            .filter(|p| p.kind.is("token_count"))
            .and_then(|p| p.info.get());
        if item_type == "event_msg"
            && let Some(info) = info
            && let Some(last) = info.last_token_usage.read::<Object<TokenUsage>>()
            && let Some(last) = last.0
            && {
                // Compared as values, as before, so two spellings of one
                // total are still the same total.
                let total = info
                    .total_token_usage
                    .0
                    .map(|_| info.total_token_usage.value());
                let repeat = total.is_some() && total == counted_total;
                counted_total = total;
                !repeat
            }
        {
            saw_usage = true;
            let g = |n: &Lenient<u64>| n.value().unwrap_or(0);
            let (inp, cached, out) = (
                g(&last.input_tokens),
                g(&last.cached_input_tokens),
                g(&last.output_tokens),
            );
            totals.input_total = totals.input_total.saturating_add(inp);
            totals.cached_input = totals.cached_input.saturating_add(cached);
            totals.output = totals.output.saturating_add(out);
            totals.reasoning_output = totals
                .reasoning_output
                .saturating_add(g(&last.reasoning_output_tokens));
            totals.total = totals.total.saturating_add(g(&last.total_tokens));

            if let Some(dt) = util::parse_ts(ts) {
                for (map, key) in [
                    (&mut by_day, util::local_date_key(&dt)),
                    (&mut by_hour, util::local_hour_key(&dt)),
                ] {
                    let b = map.entry(key).or_default();
                    b.input = b.input.saturating_add(inp);
                    b.cached_input = b.cached_input.saturating_add(cached);
                    b.output = b.output.saturating_add(out);
                }
                let b = by_minute.entry(super::unix_minute(&dt)).or_default();
                b.input = b.input.saturating_add(inp);
                b.cached_input = b.cached_input.saturating_add(cached);
                b.output = b.output.saturating_add(out);
            }
        }

        // Function calls appear either at the top level or wrapped in a
        // `response_item`; in both cases the details live under `payload`.
        let effective_type = item.effective_kind();
        let Some(p) = payload else { return };

        match effective_type {
            "function_call" | "custom_tool_call" => {
                if let Some(call_id) = p.call_id.get()
                    && !seen_call_ids.insert(call_id.to_string())
                {
                    return;
                }
                // `arguments` is usually a JSON-encoded string, but some tools
                // (notably `apply_patch`) pass a raw payload instead.
                // `function_call` carries `arguments`; `custom_tool_call` (which
                // is how `apply_patch` arrives) carries `input` instead.
                let (raw_args, mut args) = p.call_args();
                let raw_args = raw_args.as_ref().and_then(Str::get);
                let outer_name = p.name.get().unwrap_or("unknown");
                // An `exec` entry can delegate to more than one tool, so collect
                // every delegated call and record each of them. Anything that
                // resolves to nothing stays attributed to the wrapper itself.
                let calls: Vec<(String, Value)> = if outer_name == "exec" {
                    let nested: Vec<(String, Value)> = raw_args
                        .map(unwrap_exec_all)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(nested_name, nested_args)| {
                            normalise_exec_tool(nested_name, nested_args)
                        })
                        .collect();
                    if nested.is_empty() {
                        vec![(outer_name.to_string(), std::mem::take(&mut args))]
                    } else {
                        nested
                    }
                } else {
                    vec![(outer_name.to_string(), std::mem::take(&mut args))]
                };

                for (name, args) in calls {
                    if effective_type == "custom_tool_call" {
                        metrics.mcp_tool_count += 1;
                        if !metrics.mcp_tools.iter().any(|t| t == &name) {
                            metrics.mcp_tools.push(name.clone());
                        }
                    }
                    *metrics.tools.entry(name.clone()).or_insert(0) += 1;
                    metrics.tool_count += 1;

                    let mut delta = None;
                    let (short, full) = if name == "apply_patch"
                        && let Some(raw) = args.as_str().or(raw_args.filter(|_| args.is_null()))
                    {
                        let (summary, d) = extract::parse_apply_patch(raw);
                        delta = Some(d);
                        (summary, Some(raw.to_string()))
                    } else if args.is_null()
                        && let Some(raw) = raw_args.filter(|r| !r.is_empty())
                    {
                        // Non-JSON arguments are still worth showing verbatim.
                        (extract::flatten_public(raw, 300), Some(raw.to_string()))
                    } else {
                        extract::tool_detail(&name, &args)
                    };

                    // Batched calls share the entry's `call_id`, so they also
                    // share its measured duration. They ran concurrently, so a
                    // common window is the honest reading.
                    extract::push_tool_detail(
                        &mut metrics.tool_details,
                        &name,
                        short,
                        full,
                        ts.to_string(),
                        p.call_id.get().map(str::to_string),
                        None,
                    );
                    if let Some(d) = delta
                        && let Some(list) = metrics.tool_details.get_mut(&name)
                        && let Some(last) = list.last_mut()
                    {
                        metrics.lines_added += d.added as u64;
                        metrics.lines_removed += d.removed as u64;
                        last.delta = Some(d);
                    }
                }
            }
            "function_call_output" | "custom_tool_call_output" => {
                if let Some(call_id) = p.call_id.get() {
                    if !ts.is_empty() {
                        result_ts.insert(call_id.to_string(), ts.to_string());
                    }
                    if output_failed(p.output.to_value().as_ref()) {
                        failed_calls.insert(call_id.to_string());
                    }
                }
            }
            "web_search_call" => {
                if let Some(q) = p.action.get().and_then(|a| a.query.get())
                    && !q.is_empty()
                {
                    super::extract::note_web(
                        &mut metrics.web_searches,
                        &mut metrics.web_search_count,
                        &mut seen_queries,
                        q,
                    );
                }
            }
            _ => {}
        }
    });

    // A read that failed part-way has partial totals; reporting them as the
    // session's cost writes a fabricated number straight into the cache.
    if let Err(err) = read {
        return SessionData {
            error: Some(format!(
                "Could not read Codex rollout {}: {err}",
                path.display()
            )),
            ..Default::default()
        };
    }

    // From the set rather than the details, which are capped; see the same
    // reasoning in `claude::attach_call_details`.
    metrics.tool_errors = failed_calls.len() as u64;
    // Time each call from its own entry to its output's.
    for details in metrics.tool_details.values_mut() {
        for d in details.iter_mut() {
            let Some(id) = d.id.as_deref() else { continue };
            if let Some(end) = result_ts.get(id)
                && let (Some(a), Some(b)) = (util::parse_ts(&d.ts), util::parse_ts(end))
            {
                d.dur_ms = Some((b.timestamp_millis() - a.timestamp_millis()).max(0));
            }
            d.failed = failed_calls.contains(id);
        }
    }

    if !saw_usage {
        return SessionData {
            last_model: model.clone(),
            reasoning_effort,
            ultracode_at,
            compactions,
            models: if model.is_empty() {
                vec![]
            } else {
                vec![model]
            },
            metrics,
            ..Default::default()
        };
    }

    let p = pricing::resolve_codex(&model);
    // Codex reports total input including the cached portion; only the
    // uncached remainder is billed at the full input rate.
    totals.input = totals.input_total.saturating_sub(totals.cached_input);

    let costs = Costs {
        input: util::token_cost(totals.input, p.input),
        cached_input: util::token_cost(totals.cached_input, p.cached_input),
        output: util::token_cost(totals.output, p.output),
        ..Default::default()
    };
    let total = costs.input + costs.cached_input + costs.output;

    let price = |b: &RawBucket| {
        let uncached = b.input.saturating_sub(b.cached_input);
        util::token_cost(uncached, p.input)
            + util::token_cost(b.cached_input, p.cached_input)
            + util::token_cost(b.output, p.output)
    };
    let finalize = |raw: HashMap<String, RawBucket>| -> HashMap<String, HashMap<String, f64>> {
        raw.into_iter()
            .map(|(key, b)| (key, HashMap::from([(model.clone(), price(&b))])))
            .collect()
    };

    // The token maps are the same buckets priced at nothing: `input` already
    // counts the cached portion, so everything billed is input plus output.
    let finalize_tokens = |raw: &HashMap<String, RawBucket>| {
        raw.iter()
            .map(|(key, b)| {
                (
                    key.clone(),
                    HashMap::from([(model.clone(), b.input + b.output)]),
                )
            })
            .collect::<HashMap<String, HashMap<String, u64>>>()
    };

    SessionData {
        last_model: model.clone(),
        reasoning_effort,
        ultracode_at,
        compactions,
        models: vec![model.clone()],
        model_breakdown: vec![ModelBreakdown {
            model: model.clone(),
            tokens: totals.clone(),
            costs: Costs { total, ..costs },
            total,
        }],
        tokens: totals,
        costs: Costs { total, ..costs },
        // Read for the token maps first: the cost closures take the buckets by
        // value, so the shared borrow has to happen before the moves.
        tokens_by_day: finalize_tokens(&by_day),
        tokens_by_hour: finalize_tokens(&by_hour),
        costs_by_day: Arc::new(finalize(by_day)),
        costs_by_hour: Arc::new(finalize(by_hour)),
        costs_by_minute: by_minute.iter().map(|(&m, b)| (m, price(b))).collect(),
        metrics,
        rates: Some(CodexRates {
            input: p.input,
            cached_input: p.cached_input,
            output: p.output,
        }),
        ..Default::default()
    }
}

/// Context usage from the last `token_count` event in the rollout tail.
pub fn extract_context(session: &Session) -> Option<ContextUsage> {
    let file = session.data_file.as_ref()?;
    let text = util::read_tail(file, 65_536)?;

    for line in text.lines().rev() {
        let Some(item) = Line::parse(line.trim().as_bytes()) else {
            continue;
        };
        if !item.kind.is("event_msg") {
            continue;
        }
        let Some(p) = item.payload.get() else {
            continue;
        };
        if !p.kind.is("token_count") {
            continue;
        }
        let Some(info) = p.info.get() else { continue };
        let last = match info.last_token_usage.0 {
            Some(_) => info.last_token_usage,
            None => info.total_token_usage,
        };
        // Neither usage at all: the event says nothing about the window, and
        // nor will an older one.
        last.0?;
        let used = last
            .read::<Object<TokenUsage>>()
            .and_then(|u| u.0)
            .and_then(|u| u.input_tokens.value())
            .unwrap_or(0);
        if used == 0 {
            continue;
        }
        return Some(ContextUsage {
            used,
            max: info
                .model_context_window
                .value()
                .unwrap_or(CODEX_DEFAULT_CTX),
            compacted: false,
        });
    }
    None
}

/// Name of the most recently invoked tool in the rollout tail.
pub fn extract_last_tool(session: &Session) -> String {
    let Some(file) = session.data_file.as_ref() else {
        return String::new();
    };
    let Some(text) = util::read_tail(file, 32_768) else {
        return String::new();
    };
    for line in text.lines().rev() {
        let Some(item) = Line::parse(line.trim().as_bytes()) else {
            continue;
        };
        let t = item.kind.or_empty();
        let Some(p) = item.payload.get() else {
            continue;
        };
        let is_call = matches!(t, "function_call" | "custom_tool_call")
            || (t == "response_item" && p.kind.is("function_call"));
        if is_call && let Some(name) = p.name.get() {
            if name == "exec"
                && let Some(source) = p.args_field().read::<Str>()
                && let Some(source) = source.get()
                && let Some((nested_name, nested_args)) = unwrap_exec(source)
            {
                return normalise_exec_tool(nested_name, nested_args).0;
            }
            return name.to_string();
        }
    }
    String::new()
}

/// Delete a session: its rollout, and those of the subagents its row counted,
/// which would otherwise come back as rows of their own. Codex's own delete
/// takes them too. The parent last, so a failure leaves a row to retry from.
pub fn delete(session: &Session) -> std::io::Result<()> {
    let Some(main) = &session.data_file else {
        return Ok(());
    };
    super::transcript_files(main)
        .iter()
        .rev()
        .try_for_each(std::fs::remove_file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::Provider;
    use cctop_discovery::session::codex::turn_ms;
    use serde_json::json;

    /// A session is its rollout and its subagents': their spend is in its
    /// totals, each is listed under it, and each can be opened and goes when
    /// the session does.
    #[test]
    fn a_subagents_rollout_is_part_of_its_session() {
        let dir = tempfile::tempdir().expect("temp dir");
        let parent = "0b000000-0000-4000-8000-000000000001";
        let child = "0b000000-0000-4000-8000-000000000002";
        let write = |id: &str, meta: Value| {
            let path = dir
                .path()
                .join(format!("rollout-2026-08-20T03-18-17-{id}.jsonl"));
            let lines = [
                json!({"timestamp": "2026-08-20T03:18:17Z", "type": "session_meta", "payload": meta}),
                json!({"timestamp": "2026-08-20T03:18:18Z", "type": "turn_context", "payload": {"model": "gpt-5.2"}}),
                json!({"timestamp": "2026-08-20T03:18:19Z", "type": "event_msg", "payload": {
                    "type": "token_count",
                    "info": {"last_token_usage": {"input_tokens": 1000, "output_tokens": 100, "total_tokens": 1100}},
                }}),
                json!({"timestamp": "2026-08-20T03:18:20Z", "type": "response_item", "payload": {
                    "type": "custom_tool_call", "name": "apply_patch", "call_id": "c",
                    "input": format!("*** Begin Patch\n*** Update File: {id}.rs\n+x\n*** End Patch"),
                }}),
                json!({"timestamp": "2026-08-20T03:18:21Z", "type": "response_item", "payload": {
                    "type": "custom_tool_call_output", "call_id": "c",
                    "output": json!({"output": "", "metadata": {"exit_code": 1}}).to_string(),
                }}),
                json!({"timestamp": "2026-08-20T03:18:22Z", "type": "response_item", "payload": {
                    "type": "web_search_call", "action": {"query": id},
                }}),
            ];
            std::fs::write(&path, lines.map(|l| format!("{l}\n")).concat()).expect("rollout");
            path
        };
        let main = write(parent, json!({"id": parent, "cwd": "/w"}));
        let alone = extract(&main);
        let sub = write(
            child,
            json!({"id": child, "cwd": "/w", "timestamp": "2026-08-20T03:18:17Z",
                "parent_thread_id": parent, "agent_nickname": "Hume", "agent_path": "/root/review"}),
        );
        let mut session = Session::new(Provider::Codex, parent.into());
        session.data_file = Some(main.clone());
        std::fs::File::options()
            .write(true)
            .open(&main)
            .and_then(|f| f.set_modified(std::time::UNIX_EPOCH))
            .expect("mtime");

        // What a walk does first.
        assert_eq!(
            found::without_subagents(vec![main.clone(), sub.clone()]),
            std::slice::from_ref(&main)
        );
        // The parent's own file stands still while the agent writes.
        assert_eq!(
            crate::session::effective_mtime_ms(&session),
            crate::config::file_mtime_ms(&sub)
        );
        let mut data = extract(&main);
        assert_eq!(data.tokens.total, 2 * alone.tokens.total);
        assert!(alone.costs.total > 0.0);
        assert!((data.costs.total - 2.0 * alone.costs.total).abs() < 1e-9);
        let by_day: f64 = data.costs_by_day.values().flat_map(|m| m.values()).sum();
        assert!((by_day - data.costs.total).abs() < 1e-9);
        assert_eq!(data.model_breakdown.len(), 1);
        let [agent] = data.subagents.as_slice() else {
            panic!("{:?}", data.subagents);
        };
        assert_eq!(
            (
                agent.agent_id.as_str(),
                agent.agent_type.as_str(),
                agent.description.as_str()
            ),
            (child, "Hume", "review")
        );
        // Written just now, so it is running until it goes quiet.
        assert_eq!(agent.status, SubagentStatus::Running);
        assert!(data.recheck_at_ms.is_some());

        // What it did counts too, each call credited to whoever made it.
        let (all, own) = (&data.metrics, &alone.metrics);
        assert_eq!((own.tool_errors, own.lines_added), (1, 1));
        assert_eq!(all.tool_count, 2 * own.tool_count);
        assert_eq!(all.tool_errors, 2 * own.tool_errors);
        assert_eq!(all.lines_added, 2 * own.lines_added);
        assert_eq!(all.web_searches, [parent, child]);
        let origins: Vec<_> = all.tool_details["apply_patch"]
            .iter()
            .map(|d| d.origin.as_deref())
            .collect();
        assert_eq!(origins, [None, Some(child)]);
        data.finalize();
        let theirs = format!("{child}.rs");
        assert!(
            data.recent_writes.contains(&theirs),
            "{:?}",
            data.recent_writes
        );

        // Neither file has the watcher walking for a row still to come.
        assert!(!session.accounts_for(&sub));
        session.subagents = data.subagents.clone();
        assert!(session.accounts_for(&main) && session.accounts_for(&sub));
        assert_eq!(
            session.subagent_stand_in(child).unwrap().data_file,
            Some(sub.clone())
        );
        delete(&session).expect("deleted");
        assert!(!main.exists() && !sub.exists());
    }

    /// A compaction is counted from its own record, once, whether or not the
    /// event that announces it is there too.
    #[test]
    fn a_compaction_is_counted_once() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("rollout.jsonl");
        std::fs::write(
            &path,
            concat!(
                r#"{"timestamp":"t","type":"compacted","payload":{"message":""}}"#,
                "\n",
                r#"{"timestamp":"t","type":"event_msg","payload":{"type":"context_compacted"}}"#,
                "\n",
                r#"{"timestamp":"t","type":"compacted","payload":{"message":""}}"#,
                "\n",
            ),
        )
        .expect("rollout");
        assert_eq!(extract(&path).compactions, 2);
    }

    /// "Last" is the newest message, tool call or reasoning in the rollout. The
    /// token tallies and turn contexts after it, and Codex's own `developer`
    /// instructions, are bookkeeping and do not date it.
    #[test]
    fn the_last_turn_ignores_bookkeeping_after_it() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("rollout.jsonl");
        let lines = [
            json!({"type": "session_meta", "timestamp": "2026-01-01T10:00:00Z", "payload": {"id": "x"}}),
            json!({"type": "response_item", "timestamp": "2026-01-01T10:01:00Z",
                "payload": {"type": "message", "role": "user", "content": []}}),
            json!({"type": "response_item", "timestamp": "2026-01-01T10:02:00Z",
                "payload": {"type": "function_call_output", "call_id": "c"}}),
            json!({"type": "response_item", "timestamp": "2026-01-01T10:03:00Z",
                "payload": {"type": "message", "role": "developer", "content": []}}),
            json!({"type": "event_msg", "timestamp": "2026-01-01T10:04:00Z",
                "payload": {"type": "token_count"}}),
            json!({"type": "turn_context", "timestamp": "2026-01-01T10:05:00Z", "payload": {}}),
        ];
        let body: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        std::fs::write(&path, body.join("\n")).expect("write rollout");

        let expected = util::parse_ts("2026-01-01T10:02:00Z").map(|d| d.timestamp_millis());
        assert_eq!(extract::last_entry_ms(&path, turn_ms), expected);
    }

    #[test]
    fn unwraps_exec_command_into_bash_with_its_command() {
        let source = r#"const result = await tools.exec_command({"cmd":"rg -n \"exec\" src","workdir":"/repo"});
text(result.output);"#;
        let (name, args) = unwrap_exec(source).expect("nested tool call");
        let (name, args) = normalise_exec_tool(name, args);
        assert_eq!(name, "Bash");
        assert_eq!(
            args,
            json!({"command": "rg -n \"exec\" src", "workdir": "/repo"})
        );
    }

    /// Regression: payloads are JavaScript object literals, so bare keys are
    /// the norm. Requiring strict JSON dropped the arguments — and with them
    /// the command shown in the activity pane.
    #[test]
    fn unwraps_bare_object_keys_from_javascript_literals() {
        let source = r#"const r = await tools.write_stdin({session_id:50042,chars:"",yield_time_ms:1000});
text(r.output);"#;
        let (name, args) = unwrap_exec(source).expect("nested tool call");
        assert_eq!(name, "write_stdin");
        assert_eq!(
            args,
            json!({"session_id": 50042, "chars": "", "yield_time_ms": 1000})
        );
    }

    /// Regression: batched calls are wrapped, so nothing is awaited directly
    /// and the raw JavaScript was rendered instead of the delegated tool.
    #[test]
    fn unwraps_tools_batched_inside_a_wrapper() {
        let source = r#"const results = await Promise.all([
  tools.exec_command({cmd:"sed -n '1,20p' Cargo.toml","workdir":"/repo"}),
  tools.exec_command({cmd:"ls -la","workdir":"/repo"}),
]);"#;
        let (name, args) = unwrap_exec(source).expect("nested tool call");
        let (name, args) = normalise_exec_tool(name, args);
        assert_eq!(name, "Bash");
        assert_eq!(
            args,
            json!({"command": "sed -n '1,20p' Cargo.toml", "workdir": "/repo"})
        );
    }

    /// Regression: a batched entry is several tool calls, not one. Returning
    /// only the first undercounted tool use and hid the later commands.
    #[test]
    fn collects_every_tool_in_a_batched_entry() {
        let source = r#"const results = await Promise.all([
  tools.exec_command({cmd:"ls -la","workdir":"/repo"}),
  tools.exec_command({cmd:"cat Cargo.toml","workdir":"/repo"}),
  tools.read_file({path:"src/main.rs"}),
]);"#;
        let calls = unwrap_exec_all(source);
        let names: Vec<&str> = calls.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, vec!["exec_command", "exec_command", "read_file"]);
        // Each keeps its own arguments, in source order.
        assert_eq!(calls[0].1["cmd"], json!("ls -la"));
        assert_eq!(calls[1].1["cmd"], json!("cat Cargo.toml"));
        assert_eq!(calls[2].1["path"], json!("src/main.rs"));
    }

    /// A mention inside a patch string is not a call, even when real calls
    /// surround it, and an unparseable call must not stall the scan.
    #[test]
    fn batched_scan_skips_strings_and_survives_bad_calls() {
        let source = r#"const patch = "*** Begin Patch\n+source.find(\"await tools.\")\n*** End Patch";
text(await tools.apply_patch(patch));
const r = await Promise.all([tools.exec_command({cmd:"ls"})]);"#;
        let names: Vec<String> = unwrap_exec_all(source)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, vec!["apply_patch", "exec_command"]);

        // A truncated call yields nothing but still terminates.
        assert!(unwrap_exec_all("await tools.exec_command({cmd:").is_empty());
    }

    /// Codex records no `is_error` flag, so the outcome comes from the sandbox's
    /// own summary line or the process exit code.
    #[test]
    fn tool_output_failure_is_recognised() {
        let failed = json!([{"type": "text", "text": "Script failed\nboom"}]);
        let errored = json!([{"type": "text", "text": "Script error: no such file"}]);
        let ok = json!([{"type": "text", "text": "Script completed Wall time 0.1 sec"}]);
        assert!(output_failed(Some(&failed)));
        assert!(output_failed(Some(&errored)));
        assert!(!output_failed(Some(&ok)));

        // The structured form carries a real exit code.
        let bad = json!(r#"{"output":"boom","metadata":{"exit_code":2,"duration_seconds":0.1}}"#);
        let good = json!(r#"{"output":"Success.","metadata":{"exit_code":0}}"#);
        assert!(output_failed(Some(&bad)));
        assert!(!output_failed(Some(&good)));

        // The plain-text shell form, in both spellings Codex has written, and
        // a patch that did not apply.
        let exited = |code: u8| {
            json!(format!(
                "Chunk ID: e218ea\nWall time: 2.9 seconds\nProcess exited with code {code}\n\
                 Original token count: 9\nOutput:\nerror[E0425]\n"
            ))
        };
        assert!(output_failed(Some(&exited(101))));
        assert!(!output_failed(Some(&exited(0))));
        assert!(output_failed(Some(&json!(
            "Exit code: 1\nWall time: 0.3 seconds\nOutput:\n"
        ))));
        assert!(!output_failed(Some(&json!(
            "Exit code: 0\nWall time: 0.3 seconds\nOutput:\nok"
        ))));
        assert!(output_failed(Some(&json!(
            "apply_patch verification failed: Failed to find expected lines in a.py"
        ))));
        // What the program printed is not the shell's verdict on it.
        assert!(!output_failed(Some(&json!(
            "Exit code: 0\nOutput:\nProcess exited with code 1\n"
        ))));

        // Anything unrecognised stays unflagged rather than falsely marked.
        assert!(!output_failed(Some(&json!("some plain output"))));
        assert!(!output_failed(Some(&Value::Null)));
        assert!(!output_failed(None));
    }

    /// Mixed and already-quoted keys must survive untouched, and a colon inside
    /// a string value must not be mistaken for a key separator.
    #[test]
    fn key_quoting_leaves_strings_and_arrays_alone() {
        assert_eq!(quote_bare_keys(r#"{"a":1}"#), r#"{"a":1}"#);
        assert_eq!(quote_bare_keys(r#"{a:1,"b":2}"#), r#"{"a":1,"b":2}"#);
        // Array elements are not keys.
        assert_eq!(quote_bare_keys("[78591,8570]"), "[78591,8570]");
        // A `key:` shape inside a string value is data, not syntax.
        assert_eq!(
            quote_bare_keys(r#"{cmd:"git log --format=x:y"}"#),
            r#"{"cmd":"git log --format=x:y"}"#
        );
        // Nested objects in arrays still get their keys quoted.
        assert_eq!(
            quote_bare_keys(r#"{plan:[{step:"a",status:"done"}]}"#),
            r#"{"plan":[{"step":"a","status":"done"}]}"#
        );
    }

    #[test]
    fn unwraps_raw_apply_patch_payload() {
        let source = r#"await tools.apply_patch("*** Begin Patch\n*** Update File: src/lib.rs\n*** End Patch");"#;
        let (name, args) = unwrap_exec(source).expect("nested patch call");
        assert_eq!(name, "apply_patch");
        assert_eq!(
            args.as_str(),
            Some("*** Begin Patch\n*** Update File: src/lib.rs\n*** End Patch")
        );
    }

    #[test]
    fn resolves_patch_variable_for_file_and_delta_extraction() {
        let source = r#"const patch = "*** Begin Patch\n*** Update File: src/lib.rs\n@@\n-old\n+new\n*** End Patch";
const result = await tools.apply_patch(patch);"#;
        let (name, args) = unwrap_exec(source).expect("nested patch call");
        assert_eq!(name, "apply_patch");
        let (file, delta) = extract::parse_apply_patch(args.as_str().expect("patch text"));
        assert_eq!(file, "src/lib.rs");
        assert_eq!((delta.added, delta.removed), (1, 1));
    }

    #[test]
    fn ignores_tools_mentions_inside_patch_text() {
        let source = r#"const patch = "*** Begin Patch\n*** Update File: src/lib.rs\n+metrics.tools.entry(\"Bash\")\n+source.find(\"await tools.\")\n*** End Patch";
const result = await tools.apply_patch(patch);"#;
        let (name, args) = unwrap_exec(source).expect("nested patch call");
        assert_eq!(name, "apply_patch");
        let (file, delta) = extract::parse_apply_patch(args.as_str().expect("patch text"));
        assert_eq!(file, "src/lib.rs");
        assert_eq!((delta.added, delta.removed), (2, 0));
    }

    #[test]
    fn exec_image_view_is_presented_as_a_read() {
        let (name, args) = normalise_exec_tool(
            "view_image".to_string(),
            json!({"path": "/tmp/chart.png", "detail": "high"}),
        );
        assert_eq!(name, "Read");
        assert_eq!(args["file_path"], "/tmp/chart.png");
    }

    /// Regression: Codex re-emits `token_count` with the same `info` — on a
    /// rate-limit refresh, for one — and each copy's `last_token_usage` was
    /// added again. Across 217 real rollouts that overcounted 68 of them, by
    /// up to 64%; skipping an event whose running total has not moved makes
    /// the sum agree with Codex's own total in all but one.
    #[test]
    fn a_repeated_token_count_is_counted_once() {
        let path =
            std::env::temp_dir().join(format!("cctop-codex-repeat-{}.jsonl", std::process::id()));
        let event = |input: u64, total: u64| {
            json!({
                "type": "event_msg",
                "timestamp": "2026-08-06T00:00:00Z",
                "payload": {"type": "token_count", "info": {
                    "last_token_usage": {"input_tokens": input, "output_tokens": 10},
                    "total_token_usage": {"input_tokens": total, "output_tokens": 10},
                }}
            })
        };
        let lines = [event(1000, 1000), event(1000, 1000), event(500, 1500)];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, text).expect("write rollout");

        let data = extract(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(data.tokens.input_total, 1500);
        // Priced at the end like the day buckets, so the two cannot disagree.
        let minutes: f64 = data.costs_by_minute.values().sum();
        let days: f64 = data.costs_by_day.values().flat_map(|m| m.values()).sum();
        assert!((minutes - days).abs() < 1e-12);
        assert_eq!(data.costs_by_minute.len(), 1);
    }

    /// A rollout from a Codex that has added fields, changed the type of
    /// some, and dropped others still counts what it can: each line is read
    /// for the fields that are right, and none is lost for the ones that are
    /// not.
    #[test]
    fn a_changed_schema_loses_fields_not_lines() {
        let path =
            std::env::temp_dir().join(format!("cctop-codex-schema-{}.jsonl", std::process::id()));
        let lines = [
            // A new top-level field, and a model under a new sibling.
            json!({"type": "turn_context", "timestamp": "2026-08-06T00:00:00Z", "brand_new": [1],
                   "payload": {"model": "gpt-5", "effort": 3, "reasoning_effort": "high"}}),
            // A count that became a string reads as nothing; its neighbours count.
            json!({"type": "event_msg", "timestamp": "2026-08-06T00:00:01Z",
                   "payload": {"type": "token_count", "info": {
                       "last_token_usage": {"input_tokens": 100, "output_tokens": "7", "new": {}},
                       "total_token_usage": {"input_tokens": 100}}}}),
            // A call whose id is no longer a string is still a call.
            json!({"type": "response_item", "timestamp": "2026-08-06T00:00:02Z",
                   "payload": {"type": "function_call", "name": "shell", "call_id": {"v": 2},
                               "arguments": "{\"command\":[\"ls\"]}"}}),
            // No payload at all, and a payload of the wrong type.
            json!({"type": "event_msg", "timestamp": "2026-08-06T00:00:03Z"}),
            json!({"type": "response_item", "payload": "gone"}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, text).expect("write rollout");

        let data = extract(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(data.last_model, "gpt-5");
        assert_eq!(data.reasoning_effort.as_deref(), Some("high"));
        assert_eq!(data.tokens.input_total, 100);
        assert_eq!(data.tokens.output, 0);
        assert_eq!(data.metrics.tool_count, 1);
    }

    #[test]
    fn extraction_counts_nested_exec_tool_instead_of_exec() {
        let path = std::env::temp_dir().join(format!(
            "cctop-codex-{}-{}.jsonl",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos()
        ));
        let item = json!({
            "type": "function_call",
            "timestamp": "2026-08-06T00:00:00Z",
            "payload": {
                "call_id": "call-1",
                "name": "exec",
                "arguments": "const result = await tools.exec_command({\"cmd\":\"rg --files\"});\ntext(result.output);"
            }
        });
        std::fs::write(&path, format!("{item}\n")).expect("write rollout");

        let data = extract(&path);
        let mut session = Session::new(Provider::Codex, "test".to_string());
        session.data_file = Some(path.clone());

        assert_eq!(data.metrics.tool_count, 1);
        assert_eq!(data.metrics.tools.get("Bash"), Some(&1));
        assert!(!data.metrics.tools.contains_key("exec"));
        assert_eq!(data.metrics.tool_details["Bash"][0].d, "rg --files");
        assert_eq!(extract_last_tool(&session), "Bash");
        let _ = std::fs::remove_file(&path);
    }

    /// What the person typed says `ultracode`, whichever way the rollout
    /// carries it; the context Codex injects in the user's role does not
    /// count even when it says the word.
    #[test]
    fn a_typed_ultracode_is_heard_and_injected_context_is_not() {
        let path = std::env::temp_dir().join(format!(
            "cctop-codex-ultracode-{}.jsonl",
            std::process::id()
        ));
        let lines = [
            json!({"type": "response_item", "timestamp": "2026-09-25T01:00:00.000Z",
                "payload": {"type": "message", "role": "user", "content": [
                    {"type": "input_text", "text": "<user_instructions>ultracode</user_instructions>"}]}}),
            json!({"type": "event_msg", "timestamp": "2026-09-25T02:00:00.000Z",
                "payload": {"type": "user_message", "message": "fix it, ultracode"}}),
            json!({"type": "response_item", "timestamp": "2026-09-25T02:00:00.010Z",
                "payload": {"type": "message", "role": "user", "content": [
                    {"type": "input_text", "text": "fix it, ultracode"}]}}),
            json!({"type": "event_msg", "timestamp": "2026-09-25T03:00:00.000Z",
                "payload": {"type": "user_message", "message": "thanks"}}),
        ];
        let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, text).expect("write rollout");
        let data = extract(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(
            data.ultracode_at.as_deref(),
            Some("2026-09-25T02:00:00.010Z")
        );
    }
}
