//! Recall: the passages of past sessions that answer a question, for an agent
//! to read mid-task.
//!
//! cctop's search answers a person looking for a *session* — which row, which
//! afternoon. An agent halfway through a task asks something else: "was this
//! already decided, and why", "what did we find last time this broke". It wants
//! the paragraph that says so, from whichever harness it was said in, and it
//! wants it ranked, because it will read the first few and stop.
//!
//! So this returns passages rather than sessions, and finds them in two steps.
//!
//! It lives in core because the agent is not the only one asking: `cctop
//! recall` and the MCP tools in the binary, and the dashboard's recall view
//! (`H`) in the UI, all call [`recall_with`], so a person and an agent asking
//! the same question get the same passages in the same order.
//!
//! **Which sessions.** Both of the tiers search already has: the literal scan
//! ([`crate::session::search`]), which finds a name or an error string however
//! far apart its words are, and the topical index ([`crate::embed`]), which
//! finds the conversation that was *about* the question when none of its words
//! were used. Either is enough to make a session a candidate.
//!
//! **Which passages.** Every candidate's conversation is cut into the same
//! chunks the topical index embeds, and each chunk is ranked twice: by how many
//! of the query's words it contains, and by how close its meaning is. The two
//! rankings are fused by reciprocal rank — `Σ 1/(k + rank)` — rather than by
//! adding the scores, because a count of matched words and a cosine are on
//! scales nobody can honestly weigh against each other, while a rank is a rank.
//! A passage near the top of both lists beats one at the top of only one.
//!
//! Nothing here calls a model over the network or writes anything but the
//! topical index cctop already keeps. Without the search model fetched it is
//! the literal half alone, and says so.
//!
//! ponytail: passages come from the harnesses whose transcripts are files the
//! topical index can read (see [`crate::embed::index::chunks_of`]). A session
//! that only the literal scan can read — one kept in a database — still turns
//! up, but as its one matching line rather than a passage.

use crate::embed::index::chunks_of;
use crate::session::Session;
use crate::session::lookup::{Lookup, lookup, short};
use crate::session::search::{Query, Target};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// How many passages an answer carries when not told.
///
/// An agent reads these inside its own context, where every one costs it
/// tokens; eight is enough to cover a decision and its context without turning
/// the answer into a second transcript.
pub const DEFAULT_LIMIT: usize = 8;

/// At most this many passages from one session.
///
/// The best session usually has several good chunks, and without a cap it
/// would crowd out the one other session that has the actual answer.
const PER_SESSION: usize = 2;

/// The longest passage returned, in characters — about 300 tokens.
const PASSAGE_CHARS: usize = 1200;

/// The most sessions whose passages are read and ranked.
///
/// Literal hits come newest first, so this keeps the recent ones; a question
/// that matches more sessions than this is a common word, and its answer is
/// in the recent ones anyway. Topical hits have their places first: the index
/// already ranked those, so an old one is not there by accident.
const MAX_CANDIDATES: usize = 40;

/// How many sessions are scanned for the query's words at a time, newest
/// first, before checking whether there are [`MAX_CANDIDATES`] already.
const SCAN_BATCH: usize = 64;

/// Same floor and session limit as the dashboard's topical tier, so the agent
/// and the person get the same idea of what a session is about.
const TOPICAL_FLOOR: f32 = 0.22;
const TOPICAL_SESSIONS: usize = 10;

/// The `k` in reciprocal-rank fusion. 60 is the value the method was published
/// with and the one everyone uses; it flattens the difference between first
/// and fifth place enough that a passage strong in both lists wins.
const RRF_K: f32 = 60.0;

/// One passage, and where it came from.
#[derive(Debug, Clone, Serialize)]
pub struct Passage {
    pub session_id: String,
    pub harness: String,
    pub provider: String,
    pub directory: String,
    pub title: Option<String>,
    pub last_active: String,
    /// Which chunk of the session this is, for `read_passage` to open it with
    /// its neighbours. `None` for a session only the literal scan can read.
    pub passage: Option<usize>,
    pub text: String,
    /// `words`, `topic` or `both`: which ranking put this here.
    pub matched: &'static str,
}

/// An answer, with what it could and could not do.
#[derive(Debug, Serialize)]
pub struct Recall {
    pub query: String,
    pub passages: Vec<Passage>,
    /// Whether meaning-based matching took part. False means the search model
    /// was not fetched, and only literal words were matched.
    pub topical: bool,
    pub sessions_matched: usize,
    /// Sessions that hold the query's words, but not together in anything that
    /// was said: usually in tool output, or in a subagent's transcript. None of
    /// them is a passage.
    pub elsewhere: usize,
}

/// A chunk of one candidate session, with both of its scores.
struct Scored {
    session: usize,
    chunk: usize,
    text: String,
    words: usize,
    topic: Option<f32>,
}

/// The query's words, as a chunk would contain them.
///
/// Filler stripped by the same rule the topical tier uses, so "how did we
/// decide the cache layout" scores chunks on `decide`, `cache` and `layout`
/// rather than on `how` and `the`.
pub fn words_of(query: &str) -> Vec<String> {
    crate::embed::topic_of(query)
        .split_whitespace()
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() >= 2)
        .collect()
}

/// Where `word` first starts a word of `lower`, as a byte offset.
///
/// At the start of a word, not anywhere in one: a plain substring test let
/// "rent" match "current" and "different", which put a table of widget crates
/// second for a question about renting GPUs. A prefix still lets "gpu" match
/// "gpus" and "decide" match "decided". Punctuation starts a new word, so
/// "backoff" is found in `retry_backoff` and "limit" in `--limit`.
fn word_at(lower: &str, word: &str) -> Option<usize> {
    lower
        .match_indices(word)
        .map(|(at, _)| at)
        .find(|&at| !lower[..at].ends_with(char::is_alphanumeric))
}

/// How many of `words` start a word somewhere in `text`.
fn word_hits(text: &str, words: &[String]) -> usize {
    let lower = text.to_lowercase();
    words
        .iter()
        .filter(|w| word_at(&lower, w).is_some())
        .count()
}

/// How many of a query's words a passage must contain to count as matching
/// on words at all.
///
/// One, for a query of one or two words — a name is a name. Half, past that:
/// "the afternoon I was pricing GPUs to rent" ranked a table of widget crates
/// second because it said "pricing" once, and one word of four is not evidence
/// of anything. A passage below the bar can still come back on its meaning.
fn enough_words(n: usize) -> usize {
    match n {
        0..=2 => 1,
        n => n.div_ceil(2),
    }
}

/// The part of a chunk worth reading: a window around its first matched word,
/// or its opening when nothing literal matched.
fn excerpt(text: &str, words: &[String]) -> String {
    let lower = text.to_lowercase();
    // Byte offsets in `lower` match `text` only for ASCII case changes, so the
    // window is placed by character count, which both spellings share.
    let first = words
        .iter()
        .filter_map(|w| word_at(&lower, w))
        .min()
        .map(|byte| lower[..byte].chars().count())
        .unwrap_or(0);
    let start = first.saturating_sub(PASSAGE_CHARS / 5);
    let total = text.chars().count();
    let body: String = text.chars().skip(start).take(PASSAGE_CHARS).collect();
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.push_str(body.trim());
    if start + PASSAGE_CHARS < total {
        out.push('…');
    }
    out
}

/// Rank positions, best first, for the chunks `score` says anything about.
fn ranks(scored: &[Scored], score: impl Fn(&Scored) -> Option<f32>) -> HashMap<usize, usize> {
    let mut order: Vec<(usize, f32)> = scored
        .iter()
        .enumerate()
        .filter_map(|(i, s)| score(s).map(|v| (i, v)))
        .collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));
    order
        .into_iter()
        .enumerate()
        .map(|(rank, (i, _))| (i, rank))
        .collect()
}

/// The search model and its index, when the model has been fetched.
///
/// Loading is best effort for the same reason as the dashboard's: recall must
/// keep answering with words alone on a machine that never fetched the model,
/// or whose cached copy is damaged.
fn topical(targets: &[Target]) -> Option<(crate::embed::Model, crate::embed::index::Index)> {
    if !crate::embed::fetch::present() {
        return None;
    }
    let model = crate::embed::Model::load(&crate::embed::fetch::model_dir()).ok()?;
    let mut index =
        crate::embed::index::Index::load(&crate::config::EMBEDDING_INDEX_FILE).unwrap_or_default();
    if index.refresh(&model, targets) > 0 {
        let _ = index.save(&crate::config::EMBEDDING_INDEX_FILE);
    }
    Some((model, index))
}

/// The passages of `sessions` that best answer `query`.
///
/// `exclude` drops one session by id — the caller's own, whose conversation
/// contains the question being asked and would otherwise be its first answer.
///
/// Loads the search model and brings its index up to date first, which is
/// right for a process that asks once — `cctop recall`, one MCP call. One that
/// asks again with every query typed keeps them loaded and calls
/// [`recall_with`].
pub fn recall(sessions: &[Session], query: &str, limit: usize, exclude: Option<&str>) -> Recall {
    let targets: Vec<Target> = sessions.iter().map(Target::of).collect();
    let topics = topical(&targets);
    recall_with(
        sessions,
        query,
        limit,
        exclude,
        topics.as_ref().map(|(model, index)| (model, index)),
    )
}

/// [`recall`], with the search model and an index already brought up to date
/// for `sessions` — or `None` to match on words alone.
///
/// The ranking is this one function whoever asks, so the person searching from
/// the dashboard and the agent asking over MCP get the same passages in the
/// same order.
pub fn recall_with(
    sessions: &[Session],
    query: &str,
    limit: usize,
    exclude: Option<&str>,
    topics: Option<(&crate::embed::Model, &crate::embed::index::Index)>,
) -> Recall {
    let mut pool: Vec<&Session> = sessions
        .iter()
        .filter(|s| exclude != Some(s.session_id.as_str()))
        .collect();
    pool.sort_by(|a, b| b.last_active.cmp(&a.last_active));
    let targets: Vec<Target> = pool.iter().map(|s| Target::of(s)).collect();

    let words = words_of(query);
    let enough = enough_words(words.len());
    let chunks_at = |i: usize| -> Vec<String> {
        let file = targets[i].data_file.as_deref();
        file.map(chunks_of).unwrap_or_default()
    };

    // Which sessions: the literal tier, in parallel, newest first. It reads raw
    // lines, and tool output holds nearly any word, so a hit takes one of the
    // MAX_CANDIDATES places only if the conversation says it too — otherwise
    // forty recent sessions that ran a noisy command hide the one that knows.
    let parsed = Query::parse(query);
    let mut said: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut unreadable: Vec<(usize, String)> = Vec::new();
    let mut elsewhere = 0;
    if !parsed.is_empty() {
        for (b, batch) in targets.chunks(SCAN_BATCH).enumerate() {
            let hits: Vec<(usize, String, Vec<String>)> = batch
                .par_iter()
                .enumerate()
                .filter_map(|(n, t)| {
                    let hit = crate::session::search::find_query(t, &parsed)?;
                    let i = b * SCAN_BATCH + n;
                    Some((i, hit.snippet, chunks_at(i)))
                })
                .collect();
            for (i, snippet, chunks) in hits {
                if chunks.is_empty() {
                    unreadable.push((i, snippet));
                } else if chunks.iter().any(|c| word_hits(c, &words) >= enough) {
                    said.insert(i, chunks);
                } else {
                    elsewhere += 1;
                }
            }
            // Older ones would be dropped below, after a full read of each.
            if said.len() >= MAX_CANDIDATES {
                break;
            }
        }
    }
    let query_vec = topics.map(|(model, _)| model.embed(&crate::embed::topic_of(query)));
    let mut candidates: Vec<(usize, Vec<String>)> = Vec::new();
    if let (Some((_, index)), Some(qv)) = (topics, &query_vec) {
        for (key, _, _) in index.search(qv, TOPICAL_FLOOR, TOPICAL_SESSIONS) {
            if let Some(i) = targets.iter().position(|t| t.key == key) {
                candidates.push((i, said.remove(&i).unwrap_or_else(|| chunks_at(i))));
            }
        }
    }
    candidates.extend(said.into_iter().take(MAX_CANDIDATES - candidates.len()));
    let sessions_matched = candidates.len() + unreadable.len();

    // Which passages: every candidate's chunks, scored both ways.
    let model = topics.map(|(m, _)| m);
    let qv = query_vec.as_ref();
    let mut scored: Vec<Scored> = candidates
        .into_par_iter()
        .flat_map_iter(|(i, chunks)| {
            let words = &words;
            chunks.into_iter().enumerate().map(move |(n, text)| Scored {
                session: i,
                chunk: n,
                words: word_hits(&text, words),
                topic: match (model, qv) {
                    (Some(m), Some(qv)) => Some(crate::embed::cosine(qv, &m.embed(&text))),
                    _ => None,
                },
                text,
            })
        })
        .collect();
    scored.retain(|s| s.words >= enough || s.topic.is_some_and(|t| t >= TOPICAL_FLOOR));

    let by_words = ranks(&scored, |s| (s.words >= enough).then_some(s.words as f32));
    let by_topic = ranks(&scored, |s| s.topic.filter(|t| *t >= TOPICAL_FLOOR));
    let fused = |i: usize| -> f32 {
        let part = |r: Option<&usize>| r.map_or(0.0, |r| 1.0 / (RRF_K + *r as f32));
        part(by_words.get(&i)) + part(by_topic.get(&i))
    };
    let mut order: Vec<usize> = (0..scored.len()).collect();
    // Ties — common when only one ranking exists — go to the newer session,
    // which is the lower index because the pool is sorted newest first.
    order.sort_by(|&a, &b| {
        fused(b)
            .total_cmp(&fused(a))
            .then(scored[a].session.cmp(&scored[b].session))
            .then(scored[a].chunk.cmp(&scored[b].chunk))
    });

    let describe = |i: usize, passage: Option<usize>, text: String, matched| {
        let s = pool[i];
        Passage {
            session_id: s.session_id.clone(),
            harness: s.harness.clone(),
            provider: s.provider.as_str().to_string(),
            directory: s.label_source.clone(),
            title: s.title.clone(),
            last_active: s.last_active.clone(),
            passage,
            text,
            matched,
        }
    };
    let mut taken: HashMap<usize, usize> = HashMap::new();
    let mut passages: Vec<Passage> = Vec::new();
    for i in order {
        if passages.len() >= limit {
            break;
        }
        let s = &scored[i];
        let count = taken.entry(s.session).or_default();
        if *count >= PER_SESSION {
            continue;
        }
        *count += 1;
        let matched = match (by_words.contains_key(&i), by_topic.contains_key(&i)) {
            (true, true) => "both",
            (true, false) => "words",
            _ => "topic",
        };
        passages.push(describe(
            s.session,
            Some(s.chunk),
            excerpt(&s.text, &words),
            matched,
        ));
    }

    // A literal hit whose transcript has no readable chunks still answers,
    // as the line it matched on, after every real passage.
    let room = limit.saturating_sub(passages.len());
    for (i, snippet) in unreadable.into_iter().take(room) {
        passages.push(describe(i, None, snippet, "words"));
    }

    Recall {
        query: query.to_string(),
        passages,
        topical: topics.is_some(),
        sessions_matched,
        elsewhere,
    }
}

/// Passage `n` of one session with `around` neighbours either side, for
/// reading a hit in context.
///
/// `session` may be a prefix of the id, as long as only one session has it.
pub fn read(
    sessions: &[Session],
    session: &str,
    n: usize,
    around: usize,
) -> Result<String, String> {
    let s = match lookup(sessions, session) {
        Lookup::Found(one) => one,
        Lookup::None => return Err(format!("no session starts with {session}")),
        Lookup::Ambiguous(many) => {
            return Err(format!(
                "{} sessions start with {session}; give more of the id",
                many.len()
            ));
        }
    };
    let chunks = s.data_file.as_deref().map(chunks_of).unwrap_or_default();
    if chunks.is_empty() {
        return Err(format!(
            "session {} has no readable conversation",
            s.session_id
        ));
    }
    if n >= chunks.len() {
        return Err(format!(
            "session {} has {} passages; {n} is past the end",
            s.session_id,
            chunks.len()
        ));
    }
    let from = n.saturating_sub(around);
    let to = (n + around).min(chunks.len() - 1);
    let mut out = format!(
        "{} · {} · {} · {}\n",
        s.harness,
        s.label_source,
        s.last_active,
        s.title.as_deref().unwrap_or("untitled")
    );
    for (k, chunk) in chunks.iter().enumerate().take(to + 1).skip(from) {
        out.push_str(&format!("\n[passage {k} of {}]\n{chunk}\n", chunks.len()));
    }
    Ok(out)
}

/// The session the calling process belongs to, when cctop can tell.
///
/// An agent spawns its MCP servers as children, so the server's parent is the
/// agent itself, and cctop already knows which process each session runs in.
/// ponytail: a harness that launches MCP servers through a wrapper process has
/// a parent cctop does not recognise, and then nothing is excluded — the
/// caller's own session can come back among the answers.
pub fn caller(sessions: &[Session]) -> Option<String> {
    let parent = std::os::unix::process::parent_id();
    sessions
        .iter()
        .find(|s| {
            s.process
                .as_ref()
                .is_some_and(|p| p.process_list.iter().any(|e| e.pid == parent))
        })
        .map(|s| s.session_id.clone())
}

/// The text form, for `cctop recall` and the MCP tool alike.
pub fn render(r: &Recall) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    if r.passages.is_empty() {
        let _ = match r.elsewhere {
            0 => writeln!(out, "Nothing in past sessions matches \"{}\".", r.query),
            // Not the same as nothing: an error string may only ever have
            // been in a command's output, which cctop's search does find.
            n => writeln!(
                out,
                "No passage of past sessions matches \"{}\". Its words, or close spellings, are \
                 in {n} of them, but not together in the conversation as typed: usually in tool \
                 output. A session search finds those.",
                r.query
            ),
        };
    }
    for (k, p) in r.passages.iter().enumerate() {
        let day = p.last_active.get(..10).unwrap_or(&p.last_active);
        let _ = writeln!(
            out,
            "[{}] {} · {} · {} · {}{}",
            k + 1,
            p.harness,
            crate::util::tildify(&p.directory),
            day,
            p.title.as_deref().unwrap_or("untitled"),
            match p.passage {
                Some(n) => format!(
                    "  (session {} passage {n}, by {})",
                    short(&p.session_id),
                    p.matched
                ),
                None => format!("  (session {}, one matching line)", short(&p.session_id)),
            }
        );
        for line in p.text.lines() {
            let _ = writeln!(out, "    {line}");
        }
        out.push('\n');
    }
    if !r.topical {
        let _ = writeln!(
            out,
            "Matched on words only: the search model is not fetched (`cctop --fetch-search-model`)."
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rankings fused by rank, not by score: a passage that is good on
    /// both beats one that tops only one of them.
    #[test]
    fn a_passage_strong_both_ways_outranks_one_strong_one_way() {
        let chunk = |session, words, topic| Scored {
            session,
            chunk: 0,
            text: String::new(),
            words,
            topic: Some(topic),
        };
        let scored = vec![
            chunk(0, 3, 0.10), // most words, no meaning
            chunk(1, 0, 0.60), // best meaning, no words
            chunk(2, 2, 0.45), // second on both
        ];
        let w = ranks(&scored, |s| (s.words > 0).then_some(s.words as f32));
        let t = ranks(&scored, |s| s.topic.filter(|v| *v >= TOPICAL_FLOOR));
        let fused = |i: usize| {
            let part = |r: Option<&usize>| r.map_or(0.0, |r| 1.0 / (RRF_K + *r as f32));
            part(w.get(&i)) + part(t.get(&i))
        };
        assert!(fused(2) > fused(0));
        assert!(fused(2) > fused(1));
    }

    /// The window lands on the match, so the passage shows why it came back.
    #[test]
    fn an_excerpt_is_centred_on_the_first_match() {
        let text = format!(
            "{}the cache layout was decided here{}",
            "x".repeat(3000),
            "y".repeat(3000)
        );
        let words = vec!["layout".to_string()];
        let out = excerpt(&text, &words);
        assert!(out.contains("cache layout"), "{out}");
        assert!(out.starts_with('…') && out.ends_with('…'));
        assert!(out.chars().count() <= PASSAGE_CHARS + 2);

        let short = excerpt("no match at all", &words);
        assert_eq!(short, "no match at all");
    }

    #[test]
    fn a_long_question_needs_more_than_one_of_its_words() {
        assert_eq!(enough_words(1), 1);
        assert_eq!(enough_words(2), 1);
        assert_eq!(enough_words(3), 2);
        assert_eq!(enough_words(4), 2);
        assert_eq!(enough_words(5), 3);
    }

    /// Filler does not count as a matched word — "how did we" is in everything.
    #[test]
    fn filler_is_not_a_word_worth_matching() {
        let words = words_of("how did we decide the cache layout");
        assert!(words.contains(&"cache".to_string()));
        assert!(!words.contains(&"the".to_string()));
        assert!(!words.contains(&"how".to_string()));
        assert_eq!(word_hits("The Cache LAYOUT", &words), 2);

        // A word inside another word is not that word.
        let rent = words_of("renting GPUs");
        assert_eq!(
            word_hits("the current and different", &["rent".to_string()]),
            0
        );
        assert_eq!(
            word_hits("we priced gpus to rent", &rent),
            1,
            "gpus, by prefix"
        );
    }

    fn session_with(dir: &std::path::Path, id: &str, lines: &[&str]) -> Session {
        let path = dir.join(format!("{id}.jsonl"));
        let body: String = lines
            .iter()
            .map(|text| {
                serde_json::json!({"type": "user", "message": {"role": "user", "content": text}})
                    .to_string()
                    + "\n"
            })
            .collect();
        std::fs::write(&path, body).unwrap();
        let mut s = Session::new(crate::pricing::Provider::Claude, id.into());
        s.data_file = Some(path);
        s.last_active = "2026-10-01T10:00:00Z".into();
        s
    }

    /// A session the topical index ranked keeps its place however many newer
    /// ones hold the query's words.
    #[test]
    fn an_old_topical_hit_survives_a_crowd_of_newer_literal_ones() {
        let dir = std::env::temp_dir().join(format!("cctop-recall-old-{}", std::process::id()));
        crate::embed::tests::tiny(&dir, true);
        let model = crate::embed::Model::load(&dir).unwrap();
        // The query's words are "alpha" and "gamma"; the model knows alpha
        // only, and the old session is the one whose vector is all alpha.
        let mut sessions: Vec<Session> = (0..MAX_CANDIDATES + 5)
            .map(|n| {
                session_with(
                    &dir,
                    &format!("new{n}"),
                    &["beta beta beta beta alpha gamma"],
                )
            })
            .collect();
        let mut old = session_with(&dir, "old", &["alpha"]);
        old.last_active = "2020-01-01T00:00:00Z".into();
        sessions.push(old);
        let mut index = crate::embed::index::Index::default();
        let targets: Vec<Target> = sessions.iter().map(Target::of).collect();
        index.refresh(&model, &targets);

        let answer = recall_with(&sessions, "alpha gamma", 50, None, Some((&model, &index)));
        assert!(answer.passages.iter().any(|p| p.session_id == "old"));
        assert_eq!(answer.sessions_matched, MAX_CANDIDATES);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Nor do newer sessions whose tool output holds the words take the place
    /// of the older one that said them.
    #[test]
    fn tool_output_does_not_crowd_out_an_older_answer() {
        let dir = std::env::temp_dir().join(format!("cctop-recall-crowd-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tool = serde_json::json!({"type": "user", "message": {"role": "user",
            "content": [{"type": "tool_result", "content": "zebra crossing"}]}})
        .to_string();
        let mut sessions: Vec<Session> = (0..SCAN_BATCH + 1)
            .map(|n| {
                let s = session_with(&dir, &format!("noisy{n}"), &["Lunch plans."]);
                let path = s.data_file.as_deref().unwrap();
                let body = std::fs::read_to_string(path).unwrap() + &tool;
                std::fs::write(path, body).unwrap();
                s
            })
            .collect();
        let mut old = session_with(&dir, "old", &["The zebra crossing was moved."]);
        old.last_active = "2020-01-01T00:00:00Z".into();
        sessions.push(old);

        let answer = recall(&sessions, "zebra crossing", 8, None);
        let ids: Vec<&str> = answer
            .passages
            .iter()
            .map(|p| p.session_id.as_str())
            .collect();
        assert_eq!(ids, ["old"]);

        sessions.pop();
        let missed = recall(&sessions, "zebra crossing", 8, None);
        assert_eq!(
            (missed.sessions_matched, missed.elsewhere),
            (0, SCAN_BATCH + 1)
        );
        assert!(render(&missed).contains("not together in the conversation"));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A session that said the word inside a longer name, or was asked about
    /// with a full stop, is an answer and not one of the `elsewhere`.
    #[test]
    fn a_word_is_found_inside_a_name_and_past_a_full_stop() {
        let dir = std::env::temp_dir().join(format!("cctop-recall-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sessions = [session_with(
            &dir,
            "said",
            &["Set retry_backoff, pass --limit, then the cache layout. Unrelated: current."],
        )];
        for query in ["backoff", "limit", "the cache."] {
            let answer = recall(&sessions, query, 8, None);
            assert_eq!((answer.passages.len(), answer.elsewhere), (1, 0), "{query}");
            assert!(answer.passages[0].passage.is_some(), "{query}");
        }
        assert!(recall(&sessions, "rent", 8, None).passages.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// End to end on real transcript files: the session that discussed the
    /// thing comes back as a passage, the caller's own session does not, and
    /// a passage can be opened by number.
    ///
    /// Words alone: under test the model directory is a fresh temporary one,
    /// so the topical tier is absent, and the index it would have saved goes
    /// nowhere near the developer's `~/.cache/cctop`.
    #[test]
    fn recall_finds_the_passage_and_skips_the_caller() {
        assert!(!crate::embed::fetch::present());
        let dir = std::env::temp_dir().join(format!("cctop-recall-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let long = "filler words about nothing in particular ".repeat(20);
        let sessions = vec![
            session_with(
                &dir,
                "past",
                &[
                    &long,
                    "We chose a sharded cache because the single file grew past 120 MB.",
                ],
            ),
            session_with(&dir, "other", &["Lunch plans and nothing else."]),
            session_with(
                &dir,
                "me",
                &["Why is the cache sharded? I am asking right now."],
            ),
        ];
        let answer = recall(&sessions, "sharded cache", 8, Some("me"));
        assert!(!answer.passages.is_empty());
        assert_eq!(answer.passages[0].session_id, "past");
        assert!(answer.passages[0].text.contains("120 MB"));
        assert!(answer.passages.iter().all(|p| p.session_id != "me"));
        assert!(answer.passages.iter().all(|p| p.session_id != "other"));

        let n = answer.passages[0].passage.unwrap();
        let opened = read(&sessions, "pa", n, 1).unwrap();
        assert!(opened.contains("120 MB"));
        assert!(read(&sessions, "nope", 0, 1).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
