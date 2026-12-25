//! Answering a question with choices — Claude Code's AskUserQuestion — from the
//! page.
//!
//! The question comes from the transcript, where Claude Code writes the whole
//! call before it draws the menu, and the answer goes in as the keys a person
//! would press. A digit does different things by the kind of question: it picks
//! and moves on where one answer is wanted, and ticks a box where several are.
//! What comes after the last one differs too — one question is sent by its last
//! key, a form of several ends in a review step — and has changed between
//! releases.
//!
//! So nothing is pressed blind. Every key waits for the menu to show what it was
//! meant to do, and a menu that does something else stops the answer there with
//! the rest left to the terminal. That needs a screen to read, which an agent in
//! a cctop tab or under `cctop run` has; one that is only reachable through the
//! kernel is refused.
//!
//! The keys and the menus were read off Claude Code 2.1.358, driven against a
//! made-up API.

use crate::actions::{Done, Failed};
use crate::inject::Key;
use crate::session::Session;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Question {
    pub question: String,
    #[serde(default)]
    pub header: String,
    #[serde(default, rename = "multiSelect")]
    pub multi_select: bool,
    pub options: Vec<Choice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// One question's answer as the page sends it. By its words, not its numbers:
/// a page showing an earlier question then matches nothing, where a `2` would
/// have picked whatever is second now.
#[derive(Debug, Clone, Deserialize)]
pub struct Answer {
    pub question: String,
    #[serde(default)]
    pub picks: Vec<String>,
    #[serde(default)]
    pub other: String,
}

/// How far back the open question can sit: Claude Code writes a few lines of
/// its own bookkeeping after the call, and nothing else until it is answered.
const TAIL: usize = 60;

/// The longest answer typed in the person's own words.
const MAX_OTHER: usize = 1000;

/// The questions `session` is holding, or none.
pub fn pending(session: &Session) -> Vec<Question> {
    if session.provider != crate::pricing::Provider::Claude || !session.asking_question {
        return Vec::new();
    }
    session
        .data_file
        .as_deref()
        .map(|file| open_in(&crate::session::extract::read_last_lines(file, TAIL)))
        .unwrap_or_default()
}

/// The newest question in `lines` (newest first) that has no result yet.
fn open_in(lines: &[serde_json::Value]) -> Vec<Question> {
    let mut answered = Vec::new();
    for line in lines {
        // The transcript also keeps copies of what went to the API, old calls
        // among them.
        if !matches!(line["type"].as_str(), Some("assistant" | "user")) {
            continue;
        }
        let blocks = line["message"]["content"].as_array();
        for block in blocks.into_iter().flatten() {
            match block["type"].as_str() {
                Some("tool_result") => answered.extend(block["tool_use_id"].as_str()),
                Some("tool_use") if block["name"] == "AskUserQuestion" => {
                    if block["id"]
                        .as_str()
                        .is_some_and(|id| answered.contains(&id))
                    {
                        return Vec::new();
                    }
                    return serde_json::from_value(block["input"]["questions"].clone())
                        .unwrap_or_default();
                }
                _ => {}
            }
        }
    }
    Vec::new()
}

/// What to do at one question: the options to pick, from 0, and the words to
/// type.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    picks: Vec<usize>,
    other: String,
}

/// `answers` against the questions really being asked. Everything a person can
/// get wrong is refused here, before a key is pressed.
fn plan(questions: &[Question], answers: &[Answer]) -> Result<Vec<Plan>, Failed> {
    let stale = || {
        (
            409,
            "it is asking something else now — look again".to_string(),
        )
    };
    if questions.len() != answers.len() {
        return Err(stale());
    }
    questions
        .iter()
        .zip(answers)
        .map(|(q, a)| {
            if q.question != a.question {
                return Err(stale());
            }
            let mut picks = a
                .picks
                .iter()
                .map(|label| q.options.iter().position(|o| o.label == *label))
                .collect::<Option<Vec<_>>>()
                .ok_or_else(stale)?;
            picks.sort_unstable();
            picks.dedup();
            let other = a.other.trim().to_string();
            if other.chars().any(char::is_control) {
                return Err((400, "an answer is one line".into()));
            }
            if other.chars().count() > MAX_OTHER {
                return Err((413, format!("an answer is at most {MAX_OTHER} characters")));
            }
            let given = picks.len() + usize::from(!other.is_empty());
            if given == 0 {
                return Err((400, format!("no answer to “{}”", q.question)));
            }
            if given > 1 && !q.multi_select {
                return Err((400, format!("“{}” takes one answer", q.question)));
            }
            // One digit on its own is a key to the ticked list, not a word.
            if q.multi_select && other.len() == 1 && other.as_bytes()[0].is_ascii_digit() {
                return Err((400, "write a little more than one digit".into()));
            }
            Ok(Plan { picks, other })
        })
        .collect()
}

/// Answer the question `session` is holding.
pub fn answer(session: &Session, answers: &[Answer]) -> Result<Done, Failed> {
    crate::actions::yours(session)?;
    // One at a time: two pages answering at once would press into each other.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());

    let questions = pending(session);
    if questions.is_empty() {
        return Err((409, "this session is not asking anything right now".into()));
    }
    let plans = plan(&questions, answers)?;
    let Some(pid) = session.root_pid() else {
        return Err((
            409,
            "nothing is running this session — resume it first".into(),
        ));
    };
    let mut peek = crate::peek::Peek::new();
    Menu {
        rows: &mut || peek.rows(pid),
        press: &mut |key| crate::inject::press(pid, key),
        write: &mut |text| crate::inject::type_text(pid, text),
        patience: Duration::from_secs(3),
    }
    .fill(&questions, &plans)
    .map_err(|why| (409, why))?;
    // As an answered permission prompt does: until the agent's next event the
    // row would go on asking, and a new question would flicker in and out.
    crate::hook::announce_answer(&session.session_id, true);
    Ok(Done {
        message: "Answered".into(),
        rmux: None,
    })
}

/// The menu on an agent's screen, and the keyboard in front of it.
struct Menu<'a> {
    rows: &'a mut dyn FnMut() -> Option<Vec<String>>,
    press: &'a mut dyn FnMut(Key) -> Result<(), String>,
    write: &'a mut dyn FnMut(&str) -> Result<(), String>,
    /// How long one key may take to show.
    patience: Duration,
}

impl Menu<'_> {
    fn fill(&mut self, questions: &[Question], plans: &[Plan]) -> Result<(), String> {
        let first = &questions[0];
        let view = (self.rows)()
            .map(|rows| View::of(&rows))
            .ok_or("cctop cannot see this session's screen — answer it in its terminal")?;
        // Read as it is found, without waiting: a form somebody has begun is
        // theirs, and ticking a ticked box would untick it.
        if !view.asks(first) || view.begun(first) {
            return Err("it is already being answered in its terminal — finish it there".into());
        }
        for (i, (q, plan)) in questions.iter().zip(plans).enumerate() {
            if i > 0 {
                self.until(|v| v.asks(q))?;
            }
            let other = q.options.len() + 1;
            let mut ticked = plan.picks.iter().map(|p| p + 1).collect::<Vec<_>>();
            for pick in &ticked {
                self.digit(*pick)?;
                if q.multi_select {
                    self.until(|v| v.ticked.contains(pick))?;
                }
            }
            if !plan.other.is_empty() {
                self.digit(other)?;
                match q.multi_select {
                    true => self.until(|v| v.ticked.contains(&other))?,
                    false => self.until(|v| v.cursor == Some(other))?,
                }
                (self.write)(&plan.other)?;
                // The start of it: a long one may run past its row.
                let shown: String = squeeze(&plan.other).chars().take(20).collect();
                self.until(|v| v.cursor == Some(other) && v.text.contains(&shown))?;
                ticked.push(other);
            }
            if q.multi_select {
                self.until(|v| v.ticked == ticked)?;
                (self.press)(Key::Tab)?;
                // It moves on by itself, or stops at the button that does.
                self.until(|v| !v.asks(q) || v.button)?;
                if self.view().is_some_and(|v| v.asks(q)) {
                    (self.press)(Key::Enter)?;
                }
            } else if !plan.other.is_empty() {
                (self.press)(Key::Enter)?;
            }
        }
        let last = &questions[questions.len() - 1];
        self.until(|v| !v.asks(last))?;
        if questions.len() > 1 && self.view().is_some_and(|v| v.review) {
            self.digit(1)?;
            self.until(|v| !v.review)?;
        }
        Ok(())
    }

    fn digit(&mut self, n: usize) -> Result<(), String> {
        let digit = char::from_digit(n as u32, 10).ok_or("too many options to pick by key")?;
        (self.press)(Key::Char(digit))
    }

    fn view(&mut self) -> Option<View> {
        (self.rows)().map(|rows| View::of(&rows))
    }

    /// Wait for the menu to show `seen`. The time it takes is also what keeps
    /// two keys from landing in one read, which the menu drops.
    fn until(&mut self, seen: impl Fn(&View) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + self.patience;
        loop {
            if self.view().is_some_and(|v| seen(&v)) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(
                    "the menu did not do what cctop expected — finish it in its terminal".into(),
                );
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

/// The menu at the bottom of the screen, as far as answering it needs.
#[derive(Debug, Default)]
struct View {
    /// What stands over the first option, [`squeeze`]d.
    head: String,
    /// The options and everything under them, [`squeeze`]d.
    text: String,
    /// The number the cursor is on.
    cursor: Option<usize>,
    /// The boxes that are ticked, from 1.
    ticked: Vec<usize>,
    /// Whether the cursor is on Next or Submit.
    button: bool,
    /// Whether this is the step that shows the answers and asks to send them.
    review: bool,
}

/// How many rows over the first option may belong to the question.
const HEAD: usize = 15;

impl View {
    fn of(rows: &[String]) -> View {
        let rows: Vec<&str> = rows.iter().map(|r| r.trim()).collect();
        let Some(top) = rows
            .iter()
            .rposition(|r| numbered(r).is_some_and(|n| n.0 == 1))
        else {
            return View::default();
        };
        let mut view = View {
            text: squeeze(&rows[top..].concat()),
            ..View::default()
        };
        let head = &rows[top.saturating_sub(HEAD)..top];
        let from = head.iter().rposition(|r| r.contains("────"));
        view.head = squeeze(&head[from.map_or(0, |i| i + 1)..].concat());
        for row in &rows[top..] {
            let at = row.starts_with(['❯', '›']);
            if let Some((n, rest)) = numbered(row) {
                if at {
                    view.cursor = Some(n);
                }
                let mut boxed = rest.chars();
                if boxed.next() == Some('[')
                    && boxed.next().is_some_and(|c| c != ' ')
                    && boxed.next() == Some(']')
                {
                    view.ticked.push(n);
                }
                view.review |= n == 1 && rest == "Submit answers";
            } else if at {
                let label = row.trim_start_matches(['❯', '›', ' ']);
                view.button |= matches!(label, "Submit" | "Next");
            }
        }
        view
    }

    /// Whether `q` is the question on screen, with its options where its
    /// numbers say.
    fn asks(&self, q: &Question) -> bool {
        self.head.ends_with(&squeeze(&q.question))
            && q.options.iter().enumerate().all(|(i, o)| {
                self.text
                    .contains(&squeeze(&format!("{}{}", i + 1, o.label)))
            })
    }

    /// Whether somebody has ticked a box of `q`, or stands where a digit would
    /// be typed rather than pressed.
    fn begun(&self, q: &Question) -> bool {
        !self.ticked.is_empty() || self.cursor == Some(q.options.len() + 1)
    }
}

/// `❯ 2. [✔] Logs` as its number and what follows it.
fn numbered(row: &str) -> Option<(usize, &str)> {
    let (n, rest) = row.trim_start_matches(['❯', '›', ' ']).split_once(". ")?;
    Some((n.parse().ok()?, rest.trim()))
}

/// Letters and digits only, so neither wrapping nor Markdown the menu drew
/// away can hide a match.
fn squeeze(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    fn question(text: &str, multi: bool) -> Question {
        serde_json::from_value(json!({
            "question": text, "header": "H", "multiSelect": multi,
            "options": [{"label": "Auth", "description": "login"}, {"label": "Logs"}, {"label": "Mail"}],
        }))
        .unwrap()
    }

    fn say(question: &str, picks: &[&str], other: &str) -> Answer {
        Answer {
            question: question.into(),
            picks: picks.iter().map(|p| p.to_string()).collect(),
            other: other.into(),
        }
    }

    #[test]
    fn the_open_question_is_the_one_without_a_result() {
        let call = json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "t1", "name": "AskUserQuestion",
             "input": {"questions": [question("Which?", false)]}}]}});
        let result = json!({"type": "user", "message": {"content": [
            {"type": "tool_result", "tool_use_id": "t1", "content": "ok"}]}});
        let note = json!({"type": "user", "message": {"content": "text"}});
        assert_eq!(
            open_in(&[note, call.clone()]),
            vec![question("Which?", false)]
        );
        assert!(open_in(&[result, call.clone()]).is_empty());
        let mut copy = call;
        copy["type"] = "api-request-blob".into();
        assert!(open_in(&[copy]).is_empty());
    }

    #[test]
    fn an_answer_is_checked_before_a_key_is_pressed() {
        let one = [question("One?", false)];
        let many = [question("Many?", true)];
        let status = |q: &[Question], a: Answer| plan(q, &[a]).unwrap_err().0;
        assert_eq!(status(&one, say("Older?", &["Auth"], "")), 409);
        assert_eq!(status(&one, say("One?", &["Gone"], "")), 409);
        assert_eq!(status(&one, say("One?", &[], " ")), 400);
        assert_eq!(status(&one, say("One?", &["Auth", "Logs"], "")), 400);
        assert_eq!(status(&one, say("One?", &[], "a\u{1b}[A")), 400);
        assert_eq!(status(&many, say("Many?", &[], "2")), 400);
        assert_eq!(
            plan(&many, &[say("Many?", &["Mail", "Auth", "Mail"], " x ")]).unwrap(),
            vec![Plan {
                picks: vec![0, 2],
                other: "x".into()
            }]
        );
    }

    /// Claude Code's menu, as far as it was seen to behave.
    #[derive(Default)]
    struct Fake {
        questions: Vec<Question>,
        at: usize,
        /// 0 for the button under a ticked list.
        cursor: usize,
        ticked: Vec<usize>,
        typed: String,
        sent: Vec<String>,
        done: bool,
        /// Drop every key, as a menu cctop has never seen might.
        deaf: bool,
    }

    impl Fake {
        fn new(questions: &[Question]) -> Fake {
            Fake {
                questions: questions.to_vec(),
                cursor: 1,
                ..Fake::default()
            }
        }
        fn rows(&self) -> Vec<String> {
            let mut rows = vec!["● Which features do you want?".into(), "─".repeat(20)];
            if self.done {
                rows.extend(["❯".into(), "─".repeat(20)]);
                return rows;
            }
            let Some(q) = self.questions.get(self.at) else {
                rows.extend(["  ❯ 1. Submit answers".into(), "    2. Cancel".into()]);
                return rows;
            };
            rows.extend(["  Ask · H".into(), format!("  {}", q.question)]);
            let own = match self.typed.as_str() {
                "" => "Type something else",
                typed => typed,
            };
            let labels = q.options.iter().map(|o| o.label.as_str()).chain([own]);
            for (n, label) in labels.enumerate().map(|(i, l)| (i + 1, l)) {
                let at = if self.cursor == n { "❯" } else { " " };
                let tick = match (q.multi_select, self.ticked.contains(&n)) {
                    (false, _) => "",
                    (true, true) => "[✔] ",
                    (true, false) => "[ ] ",
                };
                rows.push(format!("  {at} {n}. {tick}{label}"));
            }
            if q.multi_select {
                rows.push(format!(
                    "  {}    Next",
                    if self.cursor == 0 { "❯" } else { " " }
                ));
            }
            rows.push("  ↑/↓ to navigate · esc to cancel".into());
            rows
        }
        fn next(&mut self, said: String) {
            self.sent.push(said);
            self.at += 1;
            (self.cursor, self.ticked, self.typed) = (1, vec![], String::new());
            self.done = self.questions.len() == 1;
        }
        fn press(&mut self, key: Key) {
            if self.deaf {
                return;
            }
            let Some(q) = self.questions.get(self.at).cloned() else {
                self.done |= key == Key::Char('1');
                return;
            };
            let own = q.options.len() + 1;
            match key {
                Key::Char(c) => {
                    let n = c.to_digit(10).unwrap() as usize;
                    if q.multi_select {
                        match self.ticked.iter().position(|t| *t == n) {
                            Some(i) => drop(self.ticked.remove(i)),
                            None => self.ticked.push(n),
                        }
                        self.ticked.sort_unstable();
                    } else if n == own {
                        self.cursor = own;
                    } else {
                        self.next(q.options[n - 1].label.clone());
                    }
                }
                Key::Tab | Key::Enter if q.multi_select => {
                    if key == Key::Tab && (self.cursor == own || self.questions.len() == 1) {
                        self.cursor = 0;
                    } else {
                        self.next(format!("{:?}{}", self.ticked, self.typed));
                    }
                }
                Key::Enter => self.next(self.typed.clone()),
                _ => {}
            }
        }
    }

    fn fill(fake: Fake, answers: &[Answer]) -> (Result<(), String>, Fake) {
        let questions = fake.questions.clone();
        let plans = plan(&questions, answers).unwrap();
        let fake = RefCell::new(fake);
        let result = Menu {
            rows: &mut || Some(fake.borrow().rows()),
            press: &mut |key| {
                fake.borrow_mut().press(key);
                Ok(())
            },
            write: &mut |text| {
                let mut fake = fake.borrow_mut();
                fake.cursor = 4;
                fake.typed = text.into();
                Ok(())
            },
            patience: Duration::from_millis(100),
        }
        .fill(&questions, &plans);
        (result, fake.into_inner())
    }

    #[test]
    fn every_shape_of_form_is_filled_and_sent() {
        let (one, many) = (question("One?", false), question("Many do you want?", true));
        let cases: [(&[Question], &[Answer], &[&str]); 5] = [
            (
                std::slice::from_ref(&one),
                &[say("One?", &["Logs"], "")],
                &["Logs"],
            ),
            (
                std::slice::from_ref(&one),
                &[say("One?", &[], "2 of them")],
                &["2 of them"],
            ),
            (
                std::slice::from_ref(&many),
                &[say("Many do you want?", &["Mail", "Auth"], "")],
                &["[1, 3]"],
            ),
            (
                &[many.clone(), one.clone()],
                &[
                    say("Many do you want?", &["Auth"], "more"),
                    say("One?", &["Mail"], ""),
                ],
                &["[1, 4]more", "Mail"],
            ),
            (
                &[one.clone(), many.clone()],
                &[
                    say("One?", &[], "own"),
                    say("Many do you want?", &["Logs"], ""),
                ],
                &["own", "[2]"],
            ),
        ];
        for (questions, answers, sent) in cases {
            let (result, fake) = fill(Fake::new(questions), answers);
            assert_eq!(result, Ok(()), "{answers:?}");
            assert_eq!(fake.sent, sent);
            assert!(fake.done, "left open: {answers:?}");
        }
    }

    /// A box somebody ticked at the terminal is left alone, and a menu that
    /// does not answer to its keys is given up on rather than pressed further.
    #[test]
    fn a_menu_that_is_not_as_expected_is_left_to_the_terminal() {
        let many = question("Many?", true);
        let answers = [say("Many?", &["Auth"], "")];
        let mut begun = Fake::new(std::slice::from_ref(&many));
        begun.ticked = vec![1];
        let (result, fake) = fill(begun, &answers);
        assert!(result.unwrap_err().contains("already being answered"));
        assert_eq!(fake.ticked, vec![1]);

        let mut deaf = Fake::new(std::slice::from_ref(&many));
        deaf.deaf = true;
        let (result, fake) = fill(deaf, &answers);
        assert!(result.unwrap_err().contains("finish it"));
        assert!(fake.sent.is_empty());
    }
}
