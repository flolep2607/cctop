//! The tree view: sessions grouped by repository, then by checkout — and,
//! when root is watching more than one user, by user above both.
//!
//! htop's `F5` for agents. A flat table answers "what is running"; with a dozen
//! agents across three repositories and their worktrees, the question is as
//! often "what is running *in this repository*", and the flat table makes that
//! a matter of reading every PROJECT cell.
//!
//! Drawn inside the existing table rather than with `tui-tree-widget`. That
//! crate renders a tree of one-line labels; the rows here are the table's own,
//! with a dozen aligned columns, per-cell colour, click-to-sort headers, query
//! highlighting and a cursor that everything from the bottom panels to the row
//! menu already follows through [`App::visible`]. Adopting the widget would mean
//! either giving all that up or rebuilding it inside a widget that owns its own
//! selection state — two cursors to keep in agreement. The tree only needs a
//! few more rows in `visible` and a prefix of `├─` glyphs on the label, so that
//! is all it adds.
//!
//! Only what is known is nested. A repository is known from its git common
//! directory, which is what makes every worktree of one repository land under
//! one heading; a checkout is the directory holding the `.git`. Subagents nest
//! under their session exactly as they do in the flat table. No harness records
//! that one *session* started another — a Claude resume or a Codex fork keeps
//! only the id it came from, not a live parent — so sessions are never nested
//! under each other.
//!
//! The user level exists for root's view of a shared machine, where the first
//! question is whose agents these are. It is added only when the rows on screen
//! belong to more than one user, the same way a repository seen through one
//! checkout gets no checkout level: a heading that every row sits under says
//! nothing. Two users in one repository get a heading each, and fold
//! separately, because to them it is two pieces of work rather than one.

use super::*;
use cctop_core::session::ActivityState;
use std::path::{Path, PathBuf};

/// One heading in the tree: a repository, or one checkout of it.
///
/// The aggregates are over the sessions *shown* beneath it, after filtering, so
/// the heading always adds up to the rows it folds — a total that included
/// sessions the filter had hidden would be a number with nothing on screen to
/// check it against.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    /// Stable across refreshes, and what the fold state is remembered under.
    pub key: String,
    pub label: String,
    /// 0 for the outermost level shown and one more for each level in: a
    /// repository and its checkouts, under a user when there is a user level.
    pub depth: usize,
    pub collapsed: bool,
    pub sessions: usize,
    pub running: usize,
    /// Running and waiting on you, whether for a reply or an answer.
    pub waiting: usize,
    /// Blocked on a question, the loudest of the waiting states.
    pub asking: usize,
    /// Sum of the priced sessions; `None` when not one of them has a price.
    pub cost: Option<f64>,
    /// The most recent activity among the members.
    pub last_active: String,
    /// The branch a checkout has out, for its heading's BRANCH cell. A
    /// repository has several, so it has none.
    pub branch: Option<String>,
}

impl Group {
    fn add(&mut self, s: &Session) {
        self.sessions += 1;
        if s.counts_as_live() {
            self.running += 1;
            match s.activity_state {
                ActivityState::Asking => {
                    self.waiting += 1;
                    self.asking += 1;
                }
                ActivityState::WaitingForInput => self.waiting += 1,
                _ => {}
            }
        }
        if s.cost_available
            && !s.cost_is_free
            && let Some(c) = s.total_cost
        {
            self.cost = Some(self.cost.unwrap_or(0.0) + c);
        }
        let newer = match (
            cctop_core::util::parse_ts(&s.last_active),
            cctop_core::util::parse_ts(&self.last_active),
        ) {
            (Some(a), Some(b)) => a > b,
            (Some(_), None) => true,
            _ => false,
        };
        if newer {
            self.last_active = s.last_active.clone();
        }
    }
}

/// The table's rows in tree order, the headings they reference, and the glyphs
/// leading each row's label.
pub(super) struct Tree {
    pub groups: Vec<Group>,
    pub rows: Vec<Row>,
    pub indent: Vec<String>,
}

/// Where a session's directory sits: a repository and a checkout of it.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    repo: String,
    repo_label: String,
    /// What makes separate clones one repository ([`cctop_core::worktree::Repo::key`]);
    /// empty where `repo` alone says it.
    ident: String,
    /// `None` outside a repository, where there is no second level to show.
    checkout: Option<(String, String)>,
}

/// The tree, the launcher's directory list and `F` resolve a `.git` one way,
/// through core's cache, so they cannot answer differently about a worktree.
pub(super) use cctop_core::worktree::{locate_cached, repo_dir};

fn place(s: &Session) -> Place {
    let dir = s.label_source.as_str();
    // A remote row's directory is a path on another machine, so looking it up
    // here would read whatever lives at the same path locally. It is grouped by
    // host and directory, which is all this side can say about it.
    if let Some(r) = &s.remote {
        return Place {
            repo: format!("host:{}:{dir}", r.host),
            repo_label: format!("{}:{dir}", r.host),
            ident: String::new(),
            checkout: None,
        };
    }
    match cctop_core::worktree::repo_cached(dir) {
        Some(cctop_core::worktree::Repo { common, root, key }) => {
            let home = repo_dir(&common);
            let checkout_label = if root == home {
                // The main checkout is the one the repository is named after,
                // so its heading says which of the checkouts that is.
                format!("{} (main)", file_name(&root))
            } else {
                match root.strip_prefix(&home) {
                    Ok(inside) => inside.to_string_lossy().into_owned(),
                    Err(_) => cctop_core::util::tildify(&root.to_string_lossy()),
                }
            };
            Place {
                repo: format!("repo:{}", common.display()),
                repo_label: cctop_core::util::tildify(&home.to_string_lossy()),
                ident: key,
                checkout: Some((format!("wt:{}", root.display()), checkout_label)),
            }
        }
        // Outside a repository the directory is its own group, the same
        // fallback the conflict check makes: one shared "no repository" bucket
        // would put every such session under one heading that means nothing.
        None if dir.is_empty() => Place {
            repo: "dir:".into(),
            repo_label: "(no directory)".into(),
            ident: String::new(),
            checkout: None,
        },
        None => Place {
            repo: format!("dir:{dir}"),
            repo_label: cctop_core::util::tildify(dir),
            ident: String::new(),
            checkout: None,
        },
    }
}

/// The fold key of a heading that holds several clones of one origin.
fn origin_key(ident: &str) -> String {
    format!("origin:{ident}")
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// A checkout's `(key, label)`, or `None` outside a repository, with the
/// sessions in it.
type Checkout = (Option<(String, String)>, Vec<usize>);

/// The fold key of a user's heading, and the prefix of every heading under it.
fn user_key(s: &Session) -> String {
    format!(
        "user:{}",
        cctop_core::config::user_label(s.owner.as_deref())
    )
}

/// A heading's fold key under `scope` — empty without a user level, so a
/// single-user tree remembers its folds under the keys it always had.
fn scoped(scope: &str, key: String) -> String {
    match scope.is_empty() {
        true => key,
        false => format!("{scope}/{key}"),
    }
}

/// Lay `ordered` out as a tree.
///
/// `ordered` is the filtered sessions already sorted, and the tree keeps that
/// order for the sessions within a checkout. Groups are ranked by what the
/// sort column says about the group as a whole. For a column that adds up
/// ([`summand`]) that is the group's total, so a cost sort leads with the
/// repository that has cost the most rather than the one holding the single
/// dearest session: ten $5 agents outrank one $20 one, which is the answer to
/// "where is the money going". For every other column a group's aggregate
/// *is* its best-placed member (the newest activity, the fullest context; a
/// model name has no sum), so first-seen order already ranks it. Either way a
/// group is never split to honour the sort.
///
/// `sort` is the column and direction `ordered` was sorted by.
///
/// `children` is how many subagent rows follow a session, which is the flat
/// table's business (whether it is expanded) and is asked rather than decided
/// here.
pub(super) fn build(
    sessions: &[Session],
    ordered: &[usize],
    collapsed: &HashSet<String>,
    sort: (ColumnId, bool),
    children: impl Fn(usize) -> usize,
) -> Tree {
    let mut tree = Tree {
        groups: Vec::new(),
        rows: Vec::new(),
        indent: Vec::new(),
    };
    let ordered_sessions = ordered.iter().map(|&i| &sessions[i]);
    if columns::users_in_view(ordered_sessions) < 2 {
        repos(
            &mut tree, sessions, ordered, collapsed, sort, &children, None,
        );
        return tree;
    }

    // (user key, members), in first-seen order, for the same reason the
    // repositories below are.
    let mut users: Vec<(String, Vec<usize>)> = Vec::new();
    for &i in ordered {
        let key = user_key(&sessions[i]);
        match users.iter_mut().find(|(k, _)| *k == key) {
            Some((_, members)) => members.push(i),
            None => users.push((key, vec![i])),
        }
    }
    rank(&mut users, |(_, m)| m.clone(), sessions, sort);
    for (key, members) in users {
        let label =
            cctop_core::config::user_label(sessions[members[0]].owner.as_deref()).to_string();
        tree.indent.push(String::new());
        let mut g = Group {
            collapsed: collapsed.contains(&key),
            key: key.clone(),
            label,
            depth: 0,
            ..Group::default()
        };
        for &i in &members {
            g.add(&sessions[i]);
        }
        let folded = g.collapsed;
        tree.groups.push(g);
        tree.rows.push(Row::Group(tree.groups.len() - 1));
        if !folded {
            repos(
                &mut tree,
                sessions,
                &members,
                collapsed,
                sort,
                &children,
                Some(&key),
            );
        }
    }
    tree
}

/// Whether sort column `col` adds up across sessions, so that a group can be
/// ranked by its total.
///
/// Only what sums to something meaningful: the money, the burn rates, the
/// tokens, the tool calls and the machine the agents hold between them. A
/// context percentage or an error *rate* summed over unrelated agents is a
/// number that describes none of them, so a group sorted by one is ranked by
/// its best member instead.
fn adds_up(col: ColumnId) -> bool {
    matches!(
        col,
        ColumnId::Cost
            | ColumnId::CostHour
            | ColumnId::CostToday
            | ColumnId::TokenTotal
            | ColumnId::TokenRate
            | ColumnId::Tools
            | ColumnId::Cpu
            | ColumnId::Memory
    )
}

/// One session's share of its group's total under a column that [`adds_up`].
fn summand(col: ColumnId, s: &Session) -> f64 {
    let cpu = s.process.as_ref().map_or(0.0, |p| p.cpu as f64);
    let memory = s.process.as_ref().map_or(0.0, |p| p.memory as f64);
    match col {
        // An unpriced session adds nothing here, as it adds nothing to the
        // heading's cost.
        ColumnId::Cost if s.cost_available && !s.cost_is_free => s.total_cost.unwrap_or(0.0),
        ColumnId::CostHour => s.cost_hour,
        ColumnId::CostToday => s.cost_today,
        ColumnId::TokenTotal => (s.input_tokens + s.output_tokens) as f64,
        ColumnId::TokenRate => s.tokens_per_min,
        ColumnId::Tools => s.tool_count as f64,
        ColumnId::Cpu => cpu,
        ColumnId::Memory => memory,
        _ => 0.0,
    }
}

/// Reorder `groups` by the total of their members under `sort` when the
/// column [`adds_up`], and otherwise leave them in first-seen order, which is
/// already the order of their best-placed members.
///
/// Stable, so groups that tie keep the order the session sort gave them.
fn rank<T>(
    groups: &mut Vec<T>,
    members: impl Fn(&T) -> Vec<usize>,
    sessions: &[Session],
    (col, asc): (ColumnId, bool),
) {
    if !adds_up(col) {
        return;
    }
    let mut keyed: Vec<(f64, T)> = std::mem::take(groups)
        .into_iter()
        .map(|g| {
            let total = members(&g)
                .iter()
                .map(|&i| summand(col, &sessions[i]))
                .sum();
            (total, g)
        })
        .collect();
    keyed.sort_by(|a, b| {
        let ord = a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal);
        if asc { ord } else { ord.reverse() }
    });
    groups.extend(keyed.into_iter().map(|(_, g)| g));
}

/// Lay out `ordered` as repositories and their checkouts.
///
/// `user` is the heading these hang under, when there is a user level: the
/// repositories then become its children, drawn with the same `├─` rails a
/// checkout is, and every key is scoped to it.
fn repos(
    tree: &mut Tree,
    sessions: &[Session],
    ordered: &[usize],
    collapsed: &HashSet<String>,
    sort: (ColumnId, bool),
    children: &impl Fn(usize) -> usize,
    user: Option<&str>,
) {
    let scope = user.unwrap_or_default();
    let depth = usize::from(user.is_some());
    // (repo place, [(checkout, members)]), in first-seen order. Linear lookup:
    // a table holds tens of repositories, not thousands.
    let mut repos: Vec<(Place, Vec<Checkout>)> = Vec::new();
    // Clones whose checkouts went under another clone's heading.
    let mut merged: HashSet<String> = HashSet::new();
    for &i in ordered {
        let p = place(&sessions[i]);
        let same = |r: &Place| r.repo == p.repo || (!p.ident.is_empty() && r.ident == p.ident);
        let at = match repos.iter().position(|(r, _)| same(r)) {
            Some(at) => at,
            None => {
                repos.push((p.clone(), Vec::new()));
                repos.len() - 1
            }
        };
        let (heading, checkouts) = &mut repos[at];
        if heading.repo != p.repo {
            merged.insert(p.ident.clone());
            // Separate clones of one origin share a heading, keyed and named
            // by the origin rather than by any one clone, so its fold stays put
            // whichever clones are on screen. A repository seen through one
            // clone keeps the key it always had.
            heading.repo = origin_key(&p.ident);
            heading.repo_label = cctop_core::util::tildify(&p.ident);
        }
        match checkouts.iter_mut().find(|(c, _)| *c == p.checkout) {
            Some((_, members)) => members.push(i),
            None => checkouts.push((p.checkout.clone(), vec![i])),
        }
    }
    // Under several clones, `cctop (main)` could be any of them: each
    // checkout is named by where it is instead.
    for (heading, checkouts) in &mut repos {
        if merged.contains(&heading.ident) {
            for (key, label) in checkouts.iter_mut().filter_map(|(c, _)| c.as_mut()) {
                *label = cctop_core::util::tildify(key.trim_start_matches("wt:"));
            }
        }
    }
    // A repository is ranked by the same total its heading shows, which is
    // its checkouts' together.
    rank(
        &mut repos,
        |(_, checkouts)| checkouts.iter().flat_map(|(_, m)| m.clone()).collect(),
        sessions,
        sort,
    );
    for (_, checkouts) in &mut repos {
        rank(checkouts, |(_, m)| m.clone(), sessions, sort);
    }

    let heading = |tree: &mut Tree, key: String, label: String, depth, members: &[usize]| {
        let key = scoped(scope, key);
        let mut g = Group {
            collapsed: collapsed.contains(&key),
            key,
            label,
            depth,
            ..Group::default()
        };
        for &i in members {
            g.add(&sessions[i]);
        }
        let folded = g.collapsed;
        tree.groups.push(g);
        tree.rows.push(Row::Group(tree.groups.len() - 1));
        folded
    };
    let leaves = |tree: &mut Tree, members: &[usize], cont: &str| {
        for (k, &i) in members.iter().enumerate() {
            let last = k + 1 == members.len();
            tree.rows.push(Row::Session(i));
            tree.indent
                .push(format!("{cont}{}", if last { "└─ " } else { "├─ " }));
            // A subagent's own cell already draws its `├─`; it only needs the
            // rails of everything above it.
            let rail = format!("{cont}{}", if last { "   " } else { "│  " });
            for index in 0..children(i) {
                tree.rows.push(Row::Subagent { parent: i, index });
                tree.indent.push(rail.clone());
            }
        }
    };

    let r_count = repos.len();
    for (r, (repo, checkouts)) in repos.into_iter().enumerate() {
        // Under a user, a repository is a child like any other and carries the
        // rails for everything beneath it; at the top it needs none.
        let (glyph, rail) = match (user.is_some(), r + 1 == r_count) {
            (false, _) => ("", ""),
            (true, false) => ("├─ ", "│  "),
            (true, true) => ("└─ ", "   "),
        };
        let all: Vec<usize> = checkouts.iter().flat_map(|(_, m)| m.clone()).collect();
        tree.indent.push(glyph.to_string());
        if heading(tree, repo.repo, repo.repo_label, depth, &all) {
            continue;
        }
        // A repository seen through one checkout has nothing for a second level
        // to distinguish, and a heading per level would only push the sessions
        // further right.
        if checkouts.len() == 1 {
            leaves(tree, &all, rail);
            continue;
        }
        let n = checkouts.len();
        for (c, (checkout, members)) in checkouts.into_iter().enumerate() {
            let last = c + 1 == n;
            let (key, label) = checkout.unwrap_or_default();
            tree.indent
                .push(format!("{rail}{}", if last { "└─ " } else { "├─ " }));
            let folded = heading(tree, key, label, depth + 1, &members);
            if let Some(g) = tree.groups.last_mut() {
                g.branch = cctop_core::branch::branch_of(&sessions[members[0]]);
            }
            if !folded {
                leaves(
                    tree,
                    &members,
                    &format!("{rail}{}", if last { "   " } else { "│  " }),
                );
            }
        }
    }
}

impl App {
    /// The heading under the cursor, when it is on one.
    pub fn selected_group(&self) -> Option<&Group> {
        match self.selected_row()? {
            Row::Group(g) => self.groups.get(g),
            _ => None,
        }
    }

    pub fn on_group(&self) -> bool {
        self.selected_group().is_some()
    }

    /// Where `F` would fork from: the checkout root the new branch starts at,
    /// and the main repository whose `.claude/worktrees/` it goes in.
    ///
    /// A heading is read back from its fold key rather than from one of its
    /// sessions, because a repository heading stands for the main checkout
    /// even when every session under it is in some other worktree. Forking
    /// from a linked worktree still lands beside the others, under the main
    /// one — a worktree nested in a worktree is one nobody finds again.
    pub(super) fn fork_point(&self) -> Result<(PathBuf, PathBuf), &'static str> {
        let dir = match self.selected_row() {
            Some(Row::Group(g)) => {
                let key = self.groups.get(g).map_or("", |g| g.key.as_str());
                // Under a user level every key is `user:<name>/<key>`.
                let key = key
                    .strip_prefix("user:")
                    .and_then(|rest| rest.split_once('/'))
                    .map_or(key, |(_, key)| key);
                if let Some(common) = key.strip_prefix("repo:") {
                    repo_dir(Path::new(common))
                } else if let Some(root) = key.strip_prefix("wt:") {
                    PathBuf::from(root)
                } else if let Some(ident) = key.strip_prefix("origin:") {
                    // A heading over several clones forks from one of them:
                    // the least by directory, so the same one every time.
                    self.sessions
                        .iter()
                        .filter_map(cctop_core::worktree::repo_of)
                        .filter(|r| r.key == ident)
                        .map(|r| repo_dir(&r.common))
                        .min()
                        .ok_or("Not in a git repository")?
                } else if key.starts_with("host:") {
                    return Err("That repository is on another machine");
                } else {
                    return Err("Not in a git repository");
                }
            }
            _ => {
                let s = self.selected_session().ok_or("Nothing selected")?;
                if s.remote.is_some() {
                    return Err("That session is on another machine");
                }
                PathBuf::from(&s.label_source)
            }
        };
        let (common, root) =
            locate_cached(&dir.to_string_lossy()).ok_or("Not in a git repository")?;
        Ok((root, repo_dir(&common)))
    }

    /// Switch between the flat table and the tree.
    ///
    /// The cursor keeps its session across the switch, the way it keeps it
    /// across a resort: `refilter` anchors on the row's key.
    pub(super) fn toggle_tree(&mut self) {
        self.tree = !self.tree;
        self.refilter();
        self.save_prefs();
        self.set_status(if self.tree {
            "Tree view: grouped by repository and checkout"
        } else {
            "Flat view"
        });
    }

    /// Fold or unfold the heading under the cursor. The cursor stays on the
    /// heading either way, since it is the one row certain to still be there.
    pub(super) fn toggle_group(&mut self) {
        let Some(key) = self.selected_group().map(|g| g.key.clone()) else {
            return;
        };
        if !self.collapsed.remove(&key) {
            self.collapsed.insert(key);
        }
        self.refilter();
        self.save_prefs();
    }

    /// Unfold whatever is hiding a session, so a jump to it has a row to land
    /// on. A bell from a folded repository is still a bell.
    pub(super) fn reveal(&mut self, key: &str) {
        if !self.tree {
            return;
        }
        let Some(s) = self.sessions.iter().find(|s| s.key() == key) else {
            return;
        };
        let p = place(s);
        // Every key the session could be folded under, with a user level and
        // without: whether there is one depends on who else is on screen, which
        // is not this session's to say.
        let user = user_key(s);
        let mut changed = self.collapsed.remove(&user);
        let mut keys = vec![p.repo];
        // The heading it shares with other clones, if any are on screen.
        if !p.ident.is_empty() {
            keys.push(origin_key(&p.ident));
        }
        keys.extend(p.checkout.map(|(checkout, _)| checkout));
        for key in keys {
            changed |= self.collapsed.remove(&scoped(&user, key.clone()));
            changed |= self.collapsed.remove(&key);
        }
        if changed {
            self.refilter();
            self.save_prefs();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{session, test_app};

    /// A scratch tree of directories, removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let root = std::env::temp_dir().join(format!(
                "cctop-tree-{}-{name}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("scratch directory");
            Scratch(root)
        }

        /// A repository with its main checkout at `rel`.
        fn repo(&self, rel: &str) -> String {
            let dir = self.0.join(rel);
            std::fs::create_dir_all(dir.join(".git")).expect("repo");
            std::fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").expect("HEAD");
            dir.to_string_lossy().into_owned()
        }

        /// A linked worktree of the repository at `repo`, laid out as `git
        /// worktree add` does it: a `.git` file, and a private git dir whose
        /// `commondir` points back at the shared one.
        fn worktree(&self, repo: &str, rel: &str, name: &str) -> String {
            let gitdir = Path::new(repo).join(".git/worktrees").join(name);
            std::fs::create_dir_all(&gitdir).expect("gitdir");
            std::fs::write(gitdir.join("commondir"), "../..\n").expect("commondir");
            std::fs::write(gitdir.join("HEAD"), format!("ref: refs/heads/{name}\n")).expect("HEAD");
            let dir = self.0.join(rel);
            std::fs::create_dir_all(&dir).expect("worktree");
            std::fs::write(dir.join(".git"), format!("gitdir: {}\n", gitdir.display()))
                .expect(".git file");
            dir.to_string_lossy().into_owned()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn groups_of(app: &App) -> Vec<(usize, String)> {
        app.visible
            .iter()
            .filter_map(|r| match r {
                Row::Group(g) => Some((app.groups[*g].depth, app.groups[*g].label.clone())),
                _ => None,
            })
            .collect()
    }

    fn position(app: &App, id: &str) -> usize {
        app.visible
            .iter()
            .position(|r| {
                matches!(r, Row::Session(_))
                    && r.session().map(|i| app.sessions[i].session_id.as_str()) == Some(id)
            })
            .expect("session row")
    }

    /// The point of grouping by the common directory rather than the checkout
    /// root: every worktree of one repository lands under one heading, each
    /// worktree its own checkout beneath it.
    #[test]
    fn worktrees_of_one_repository_share_a_heading() {
        let fx = Scratch::new("worktrees");
        let repo = fx.repo("cctop");
        let wt = fx.worktree(&repo, "cctop/.claude/worktrees/agent-1", "agent-1");
        let deep = format!("{repo}/src");
        std::fs::create_dir_all(&deep).unwrap();
        let other = fx.repo("elsewhere");

        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![
            session("main", true, &repo),
            session("sub", true, &deep),
            session("wt", true, &wt),
            session("other", false, &other),
        ];
        app.refilter();

        let groups = groups_of(&app);
        let repos: Vec<_> = groups.iter().filter(|g| g.0 == 0).collect();
        assert_eq!(repos.len(), 2, "two repositories: {groups:?}");
        let checkouts: Vec<&str> = groups
            .iter()
            .filter(|g| g.0 == 1)
            .map(|g| g.1.as_str())
            .collect();
        assert_eq!(checkouts.len(), 2, "cctop has two checkouts: {groups:?}");
        assert!(checkouts.contains(&"cctop (main)"));
        assert!(checkouts.contains(&".claude/worktrees/agent-1"));

        // A subdirectory is the same checkout as its root.
        let cctop = app
            .groups
            .iter()
            .find(|g| g.depth == 0 && g.label.ends_with("cctop"))
            .expect("cctop heading");
        assert_eq!(cctop.sessions, 3);
        let main = app
            .groups
            .iter()
            .find(|g| g.label == "cctop (main)")
            .unwrap();
        assert_eq!(main.sessions, 2);
        assert_eq!(main.branch.as_deref(), Some("main"));

        // A repository seen through one checkout gets no second level.
        let at = app
            .visible
            .iter()
            .position(|r| matches!(r, Row::Group(g) if app.groups[*g].label.ends_with("elsewhere")))
            .unwrap();
        assert_eq!(app.visible[at + 1], Row::Session(3));
        assert_eq!(app.indent[at + 1], "└─ ");
    }

    /// Two clones of one origin share nothing on disk, and are still one
    /// repository: one heading named by the origin, each clone a checkout
    /// named by its path. A search for the repository finds both.
    #[test]
    fn clones_of_one_origin_share_a_heading() {
        let fx = Scratch::new("clones");
        let origin = |dir: &str, url: &str| {
            std::fs::write(
                Path::new(dir).join(".git/config"),
                format!("[remote \"origin\"]\n\turl = {url}\n"),
            )
            .expect("config");
        };
        let a = fx.repo("work/proj");
        origin(&a, "git@github.com:o/shared.git");
        let b = fx.repo("other/proj");
        origin(&b, "https://github.com/o/shared");
        let other = fx.repo("unrelated");

        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![
            session("a", true, &a),
            session("b", true, &b),
            session("c", true, &other),
        ];
        app.refilter();

        let groups = groups_of(&app);
        let top: Vec<&str> = groups
            .iter()
            .filter(|g| g.0 == 0)
            .map(|g| g.1.as_str())
            .collect();
        assert_eq!(top.len(), 2, "{groups:?}");
        assert!(top.contains(&"github.com/o/shared"), "{groups:?}");
        let checkouts: Vec<&str> = groups
            .iter()
            .filter(|g| g.0 == 1)
            .map(|g| g.1.as_str())
            .collect();
        assert_eq!(checkouts.len(), 2, "{groups:?}");
        assert!(
            checkouts.iter().all(|c| !c.ends_with("(main)")),
            "{groups:?}"
        );

        app.search = "o/shared".into();
        app.refilter();
        let found: Vec<usize> = app.visible.iter().filter_map(|r| r.session()).collect();
        assert_eq!(found.len(), 2, "both clones match: {found:?}");

        // The host is not the repository: `github` is every repository there.
        app.search = "github".into();
        app.refilter();
        assert!(
            !app.visible.iter().any(|r| r.session().is_some()),
            "{:?}",
            app.visible
        );
    }

    /// The heading adds up exactly the rows beneath it.
    #[test]
    fn a_heading_totals_its_sessions() {
        let fx = Scratch::new("totals");
        let repo = fx.repo("r");
        let mut app = test_app();
        app.tree = true;
        let mut a = session("a", true, &repo);
        a.cost_available = true;
        a.total_cost = Some(1.5);
        a.activity_state = ActivityState::WaitingForInput;
        let mut b = session("b", true, &repo);
        b.cost_available = true;
        b.total_cost = Some(2.0);
        b.activity_state = ActivityState::Asking;
        let mut c = session("c", false, &repo);
        // Waiting on nobody: a stopped session's last state is history.
        c.activity_state = ActivityState::WaitingForInput;
        app.sessions = vec![a, b.clone(), c];
        app.refilter();

        let g = &app.groups[0];
        assert_eq!(g.sessions, 3);
        assert_eq!(g.running, 2);
        assert_eq!(g.waiting, 2);
        assert_eq!(g.asking, 1);
        assert_eq!(g.cost, Some(3.5));
        assert_eq!(app.matched, 3);

        // On a machine nobody has read for a while, as the header counts it.
        b.remote = Some(cctop_core::session::Remote {
            host: "box".into(),
            unread_secs: Some(600),
            ..Default::default()
        });
        app.sessions = vec![b];
        app.refilter();
        let g = &app.groups[0];
        assert_eq!((g.sessions, g.running, g.waiting, g.asking), (1, 0, 0, 0));
        assert_eq!(g.cost, Some(2.0));
    }

    /// Folding hides the members and keeps the cursor on the heading; unfolding
    /// brings them back. The fold outlives a refresh, since it is keyed.
    #[test]
    fn folding_a_heading_hides_its_sessions() {
        let fx = Scratch::new("fold");
        let repo = fx.repo("r");
        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![session("a", true, &repo), session("b", true, &repo)];
        app.refilter();
        assert_eq!(app.visible.len(), 3);
        app.selected = 0;
        assert!(app.on_group());
        assert!(app.selected_session().is_none(), "a heading is no session");

        app.toggle_group();
        assert_eq!(app.visible, vec![Row::Group(0)]);
        assert!(app.groups[0].collapsed);
        assert_eq!(app.groups[0].sessions, 2, "the folded total still counts");
        app.refilter();
        assert_eq!(app.visible.len(), 1, "the fold survives a refresh");

        app.toggle_group();
        assert_eq!(app.visible.len(), 3);
        assert_eq!(app.selected, 0);
    }

    /// Sorting reorders inside a group and orders groups by their best member,
    /// but never splits one.
    #[test]
    fn the_sort_applies_within_each_group() {
        let fx = Scratch::new("sort");
        let (x, y) = (fx.repo("x"), fx.repo("y"));
        let mut app = test_app();
        app.tree = true;
        let priced = |id: &str, dir: &str, cost: f64| {
            let mut s = session(id, true, dir);
            s.cost_available = true;
            s.total_cost = Some(cost);
            s
        };
        app.sessions = vec![
            priced("x-cheap", &x, 1.0),
            priced("y-mid", &y, 5.0),
            priced("x-dear", &x, 9.0),
        ];
        app.sort_col = ColumnId::Cost;
        app.sort_asc = false;
        app.refilter();

        // x holds the dearest session, so it leads, with both of its own
        // sessions beneath it before y begins.
        assert!(position(&app, "x-dear") < position(&app, "x-cheap"));
        assert!(position(&app, "x-cheap") < position(&app, "y-mid"));
        assert_eq!(app.indent[position(&app, "x-dear")], "├─ ");
        assert_eq!(app.indent[position(&app, "x-cheap")], "└─ ");
    }

    /// Under a column that adds up, a group is ranked by its total, not its
    /// best member: three $4 agents have cost more than one $9 one. Under one
    /// that does not, the best member still decides, and ascending turns
    /// either order around.
    #[test]
    fn groups_rank_by_their_total_when_the_column_adds_up() {
        let fx = Scratch::new("rank");
        let (many, one) = (fx.repo("many"), fx.repo("one"));
        let mut app = test_app();
        app.tree = true;
        let priced = |id: &str, dir: &str, cost: f64| {
            let mut s = session(id, true, dir);
            s.cost_available = true;
            s.total_cost = Some(cost);
            s
        };
        app.sessions = vec![
            priced("m1", &many, 4.0),
            priced("m2", &many, 4.0),
            priced("m3", &many, 4.0),
            priced("o1", &one, 9.0),
        ];
        let first_repo = |app: &App| {
            app.groups
                .iter()
                .find(|g| g.depth == 0)
                .map(|g| g.label.clone())
                .unwrap()
        };

        app.sort_col = ColumnId::Cost;
        app.sort_asc = false;
        app.refilter();
        assert!(first_repo(&app).ends_with("many"), "{:?}", groups_of(&app));
        // The group is still whole: every one of its sessions before `one`.
        assert!(position(&app, "m3") < position(&app, "o1"));
        assert!(position(&app, "m1") < position(&app, "o1"));

        app.sort_asc = true;
        app.refilter();
        assert!(first_repo(&app).ends_with("one"), "{:?}", groups_of(&app));

        // Context does not add up, so the fullest session's group leads.
        app.sessions[3].context = Some(cctop_core::session::ContextUsage {
            used: 150_000,
            max: 200_000,
            compacted: false,
        });
        app.sort_col = ColumnId::Context;
        app.sort_asc = false;
        app.refilter();
        assert!(first_repo(&app).ends_with("one"), "{:?}", groups_of(&app));
    }

    /// A filtered tree shows the matches with the headings they sit under, and
    /// nothing else — a heading with no match beneath it is gone.
    #[test]
    fn filtering_keeps_a_match_and_its_ancestors() {
        let fx = Scratch::new("filter");
        let (x, y) = (fx.repo("x"), fx.repo("y"));
        let mut app = test_app();
        app.tree = true;
        let mut hit = session("hit", true, &x);
        hit.title = Some("kingfisher".into());
        app.sessions = vec![hit, session("miss", true, &x), session("far", true, &y)];
        app.search = "kingfisher".into();
        app.refilter();

        assert_eq!(app.visible.len(), 2, "{:?}", app.visible);
        assert!(matches!(app.visible[0], Row::Group(_)));
        assert_eq!(app.visible[1], Row::Session(0));
        assert_eq!(app.groups[0].sessions, 1);
        assert_eq!(app.matched, 1);
    }

    /// Subagents nest one level further in, under their session's own rail.
    #[test]
    fn subagents_hang_under_their_session_in_the_tree() {
        let fx = Scratch::new("subagents");
        let repo = fx.repo("r");
        let mut app = test_app();
        app.tree = true;
        let mut parent = session("p", true, &repo);
        parent.subagents = vec![cctop_core::session::Subagent {
            agent_id: "agent-1".into(),
            agent_type: "general-purpose".into(),
            description: "look".into(),
            model: "claude-opus-5".into(),
            started_at: None,
            last_active: None,
            duration_ms: 0,
            status: cctop_core::session::SubagentStatus::Running,
            cost: 0.0,
            tool_count: 0,
            turns: 0,
            tokens: 0,
            last_text: None,
            tool_use_id: None,
            context: None,
            ghost: false,
        }];
        // Older, so the newest-first sort puts it below `p` whatever the clock
        // did between the two fixtures.
        let mut older = session("q", true, &repo);
        older.last_active = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
        app.sessions = vec![parent, older];
        app.expanded.insert(app.sessions[0].key());
        app.refilter();

        let at = position(&app, "p");
        assert_eq!(
            app.visible[at + 1],
            Row::Subagent {
                parent: 0,
                index: 0
            }
        );
        // `p` is not the last session, so its children carry the rail down.
        assert_eq!(app.indent[at], "├─ ");
        assert_eq!(app.indent[at + 1], "│  ");
    }

    /// Switching views keeps the cursor on the session it was on, and the
    /// flat table has no headings or glyphs left over.
    #[test]
    fn toggling_the_tree_keeps_the_cursor_on_its_session() {
        let fx = Scratch::new("toggle");
        let (x, y) = (fx.repo("x"), fx.repo("y"));
        let mut app = test_app();
        app.sessions = vec![session("a", true, &x), session("b", true, &y)];
        app.refilter();
        app.selected = position(&app, "b");

        app.toggle_tree();
        assert!(app.tree);
        assert_eq!(app.selected_session().unwrap().session_id, "b");
        assert_eq!(app.visible.len(), 4);

        app.toggle_tree();
        assert!(!app.tree);
        assert_eq!(app.selected_session().unwrap().session_id, "b");
        assert_eq!(app.visible.len(), 2);
        assert!(app.groups.is_empty() && app.indent.is_empty());
    }

    /// The keys as pressed: `T` switches the view, and on a heading Enter and
    /// Space fold it rather than opening a menu or marking — while ←/→ still
    /// move the bottom panels, heading or not.
    #[test]
    fn the_keys_fold_a_heading_and_leave_the_panels_alone() {
        use crate::tests::key;
        use ratatui::crossterm::event::KeyCode;
        let fx = Scratch::new("keys");
        let repo = fx.repo("r");
        let mut app = test_app();
        app.sessions = vec![session("a", true, &repo)];
        app.refilter();

        app.on_key(key(KeyCode::Char('T')));
        assert!(app.tree);
        app.selected = 0;
        assert!(app.on_group());

        app.on_key(key(KeyCode::Enter));
        assert_eq!(app.mode, Mode::List, "no row menu for a heading");
        assert_eq!(app.visible.len(), 1, "Enter folded it");
        app.on_key(key(KeyCode::Char(' ')));
        assert_eq!(app.visible.len(), 2, "Space unfolded it");
        assert!(app.marked.is_empty(), "and marked nothing");

        let tab = app.bottom_tab;
        app.on_key(key(KeyCode::Right));
        assert_ne!(app.bottom_tab, tab, "→ still moves the panels");
        assert_eq!(app.visible.len(), 2);
    }

    /// `F` forks from the checkout under the cursor but always into the main
    /// repository's `.claude/worktrees/`, and refuses a directory that is not
    /// a repository at all.
    #[test]
    fn f_resolves_where_a_worktree_forks_from() {
        use crate::tests::key;
        use ratatui::crossterm::event::KeyCode;
        let fx = Scratch::new("fork");
        let repo = fx.repo("r");
        let wt = fx.worktree(&repo, "wt", "side");
        let plain = fx.0.join("plain");
        std::fs::create_dir_all(&plain).expect("plain dir");
        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![
            session("a", true, &repo),
            session("b", true, &wt),
            session("c", true, &plain.to_string_lossy()),
        ];
        app.refilter();

        let heading = |app: &App, prefix: &str| {
            app.visible
                .iter()
                .position(|r| matches!(r, Row::Group(g) if app.groups[*g].key.starts_with(prefix)))
                .expect(prefix)
        };
        app.selected = heading(&app, "repo:");
        app.on_key(key(KeyCode::Char('F')));
        assert_eq!(app.mode, Mode::NewWorktree);
        assert_eq!(app.worktree_base, Path::new(&repo));
        assert_eq!(app.worktree_repo, Path::new(&repo));

        app.mode = Mode::List;
        app.selected = heading(&app, "wt:");
        app.on_key(key(KeyCode::Char('F')));
        assert_eq!(app.worktree_base, Path::new(&wt), "forks from the worktree");
        assert_eq!(
            app.worktree_repo,
            Path::new(&repo),
            "but lands in the main repo"
        );

        app.mode = Mode::List;
        app.selected = heading(&app, "dir:");
        app.on_key(key(KeyCode::Char('F')));
        assert_eq!(app.mode, Mode::List, "no repository, no prompt");
    }

    /// A session in a folded group is unfolded to, not silently unreachable.
    #[test]
    fn revealing_a_session_unfolds_its_group() {
        let fx = Scratch::new("reveal");
        let repo = fx.repo("r");
        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![session("a", true, &repo)];
        app.refilter();
        app.selected = 0;
        app.toggle_group();
        assert_eq!(app.visible.len(), 1);

        let key = app.sessions[0].key();
        app.reveal(&key);
        assert_eq!(app.visible.len(), 2);
    }

    /// A heading shared by two clones is folded under the origin, not under
    /// either clone, so revealing a session in either one must unfold it —
    /// and the fold must outlive the clone that happened to sort first.
    #[test]
    fn revealing_a_session_unfolds_a_heading_shared_by_clones() {
        let fx = Scratch::new("reveal-clones");
        let (a, b) = (fx.repo("a/proj"), fx.repo("b/proj"));
        for dir in [&a, &b] {
            std::fs::write(
                Path::new(dir).join(".git/config"),
                "[remote \"origin\"]\n\turl = git@github.com:o/shared.git\n",
            )
            .expect("config");
        }
        let mut app = test_app();
        app.tree = true;
        app.sessions = vec![session("a", true, &a), session("b", true, &b)];
        app.refilter();
        app.selected = 0;
        assert_eq!(
            app.selected_group().map(|g| g.key.as_str()),
            Some("origin:github.com/o/shared")
        );
        app.toggle_group();
        assert_eq!(app.visible.len(), 1, "folded");

        let key = app.sessions[1].key();
        app.reveal(&key);
        assert!(
            app.visible.contains(&Row::Session(1)),
            "unfolded: {:?}",
            app.visible
        );
        assert!(
            app.fork_point()
                .is_ok_and(|(_, home)| home == Path::new(&a)),
            "the heading forks from the least clone"
        );
    }

    /// With a second user on screen, each user heads their own subtree and the
    /// repositories hang beneath them, railed like checkouts — so two people
    /// in the same repository are two headings, folded separately.
    #[test]
    fn a_second_user_adds_a_level_above_the_repositories() {
        let fx = Scratch::new("users");
        let (x, y) = (fx.repo("x"), fx.repo("y"));
        let mut app = test_app();
        app.tree = true;
        let mut ana_x = session("ana-x", true, &x);
        ana_x.owner = Some("ana".into());
        let mut ana_y = session("ana-y", true, &y);
        ana_y.owner = Some("ana".into());
        ana_y.last_active = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
        let mut mine = session("mine", true, &x);
        mine.last_active = (chrono::Utc::now() - chrono::Duration::hours(2)).to_rfc3339();
        app.sessions = vec![ana_x, ana_y, mine];
        app.refilter();

        let groups = groups_of(&app);
        let users: Vec<&str> = groups
            .iter()
            .filter(|g| g.0 == 0)
            .map(|g| g.1.as_str())
            .collect();
        assert_eq!(
            users,
            ["ana", cctop_core::config::MY_USER.as_str()],
            "{groups:?}"
        );
        assert_eq!(
            groups.iter().filter(|g| g.0 == 1).count(),
            3,
            "x and y under ana, x again under me: {groups:?}"
        );
        // ana's two repositories are railed as her children, their sessions
        // one level further in.
        let at = position(&app, "ana-x");
        assert_eq!(app.indent[at - 1], "├─ ");
        assert_eq!(app.indent[at], "│  └─ ");
        assert_eq!(app.indent[position(&app, "ana-y")], "   └─ ");

        // Folding ana's x leaves my x open: the keys are scoped per user.
        app.selected = at - 1;
        app.toggle_group();
        let _ = position(&app, "mine");
        assert!(
            app.visible.iter().all(|r| r.session() != Some(0)),
            "ana-x is folded away"
        );

        // A filter down to one user drops the level again.
        app.search = "user:ana".into();
        app.refilter();
        assert!(
            groups_of(&app).iter().all(|g| g.1 != "ana"),
            "{:?}",
            groups_of(&app)
        );
    }

    /// A relative directory must not be looked up against cctop's own working
    /// directory, which is itself a checkout when the tests run.
    #[test]
    fn a_relative_directory_is_its_own_group() {
        assert_eq!(cctop_core::worktree::locate(Path::new("src")), None);
        let s = session("a", false, "src");
        assert_eq!(place(&s).repo, "dir:src");
    }
}
