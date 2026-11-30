//! The built-in conflict resolution view: `e` (ediff dwim) with unmerged
//! conflicts opens a view where a/b/d choose A(ours)/B(theirs)/both, u
//! undecides, n/p move, and C-c C-c writes the file back and stages it.

mod common;

use common::*;
use xagit_lib::prelude::*;
use xagit_lib::ui::app::{App, BufferMode};
use xagit_lib::ui::resolve::Choice;
use xagit_lib::ui::theme::{Face, Style, Theme};

fn git(g: &Git, args: &[&str]) {
    g.git_interactive(args).unwrap();
}

fn press(app: &mut App, keys: &[&str]) {
    for k in keys {
        app.press(k).unwrap();
    }
}

/// A repository with a real merge conflict: master and topic both changed
/// the same lines of f.txt, then `git rebase master` on topic.
fn conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    git(&g, &["config", "merge.conflictStyle", "merge"]);
    write(&g, "f.txt", "top\nbase line\nmid\nbottom\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "topic"]);
    write(&g, "f.txt", "top\nTOPIC line\nmid\nbottom\n");
    git(&g, &["commit", "-q", "-am", "topic"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "top\nMASTER line\nmid\nbottom\n");
    git(&g, &["commit", "-q", "-am", "master"]);
    git(&g, &["checkout", "-q", "topic"]);
    // rebase topic onto master conflicts in f.txt
    let _ = g.git_string(&["rebase", "master"]);
    (td, g)
}

fn open(app: &mut App) {
    app.press("e").unwrap();
    assert_eq!(app.mode(), &BufferMode::Resolve, "{}", app.message());
}

#[test]
fn e_opens_only_with_conflicts() {
    let (_td, g) = conflict_repo();
    assert!(!g.unmerged_files().is_empty(), "expected a conflict");
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_choices().unwrap().len(), 1);
    // without conflicts `e` does not open the view
    git(&g, &["rebase", "--abort"]);
    let mut clean = App::new(g);
    clean.press("e").unwrap();
    assert_ne!(clean.mode(), &BufferMode::Resolve);
}

#[test]
fn choose_a_b_both_and_save() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    // conflict markers are still in the worktree file until C-c C-c
    assert!(read(&g, "f.txt").contains("<<<<<<<"));

    // rebase: the target (master) is the RIGHT column (B); the left (A)
    // is the branch being rebased (topic)
    // a: keep A = topic
    press(&mut app, &["a"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("TOPIC line") && !out.contains("MASTER line"), "a: {out:?}");

    // r (restore) then b: keep B = the target master
    press(&mut app, &["r"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::Undecided]);
    press(&mut app, &["b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::B]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("MASTER line") && !out.contains("TOPIC line"), "b: {out:?}");

    // + (ediff-combine-diffs): keep both
    press(&mut app, &["+"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::Both]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("MASTER line") && out.contains("TOPIC line"), "+: {out:?}");

    // C-c C-c writes back and stages the file
    press(&mut app, &["C-c", "C-c"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    let body = read(&g, "f.txt");
    assert!(!body.contains("<<<<<<<") && !body.contains("=======") && !body.contains(">>>>>>>"), "markers left: {body:?}");
    assert!(body.contains("MASTER line") && body.contains("TOPIC line"), "both: {body:?}");
    assert!(g.unmerged_files().is_empty(), "file should be staged/resolved: {}", app.message());
}

/// A rebase conflict stopped at a commit with a long subject: the side
/// names then hold the whole subject, like branch names in real repos.
fn long_subject_conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    git(&g, &["config", "merge.conflictStyle", "merge"]);
    write(&g, "f.txt", "top\nbase line\nmid\nbottom\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "topic"]);
    let subject = format!("FLV first audio PTS before I frame: {}", "x".repeat(240));
    write(&g, "f.txt", "top\nTOPIC line\nmid\nbottom\n");
    git(&g, &["commit", "-q", "-am", &subject]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "top\nMASTER line\nmid\nbottom\n");
    git(&g, &["commit", "-q", "-am", "master"]);
    git(&g, &["checkout", "-q", "topic"]);
    let _ = g.git_string(&["rebase", "master"]);
    (td, g)
}

#[test]
fn long_side_names_do_not_disable_the_resolve_keys() {
    let (_td, g) = long_subject_conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    let names = app.resolve_side_names_shown().unwrap();
    assert!(names.0.chars().count() > 200 || names.1.chars().count() > 200, "{names:?}");
    press(&mut app, &["a"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A]);
    assert!(app.message().contains("A:"), "{}", app.message());
    assert!(app.text_view().is_none(), "a opened a text view: {:?}", app.text_view());
    // the keymap must still be in front: b is the next decision
    press(&mut app, &["b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::B]);
    assert!(app.message().contains("B:"), "{}", app.message());
    assert!(app.text_view().is_none(), "b opened a text view: {:?}", app.text_view());
    // line-wise decisions use the same long side names
    press(&mut app, &["*", "a"]);
    assert!(app.text_view().is_none(), "refine opened a text view: {:?}", app.text_view());
    assert_eq!(app.mode(), &BufferMode::Resolve);
}

#[test]
fn multiple_conflicts_and_movement() {
    let (_td, g) = two_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_choices().unwrap().len(), 2);
    assert_eq!(app.resolve_cursor(), Some(0));
    press(&mut app, &["a"]);
    // like ediff-copy-A-to-C, point stays on the difference; n moves on
    assert_eq!(app.resolve_cursor(), Some(0));
    press(&mut app, &["n", "b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A, Choice::B]);
    // n/p move between conflicts
    press(&mut app, &["p"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    press(&mut app, &["n"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    press(&mut app, &["C-c", "C-c"]);
    let body = read(&g, "f.txt");
    assert!(!body.contains("<<<<<<<"), "{body:?}");
}

/// Two distant conflicting lines in the same file.
fn two_conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    write(&g, "f.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "topic"]);
    write(&g, "f.txt", "TOPIC-1\n2\n3\n4\n5\n6\n7\n8\nTOPIC-9\n");
    git(&g, &["commit", "-q", "-am", "topic"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "MASTER-1\n2\n3\n4\n5\n6\n7\n8\nMASTER-9\n");
    git(&g, &["commit", "-q", "-am", "master"]);
    git(&g, &["checkout", "-q", "topic"]);
    let _ = g.git_string(&["rebase", "master"]);
    (td, g)
}

#[test]
fn two_columns_with_diff_highlight() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    // render all rows at a wide width
    let view = app.resolve_view(40, 80);
    let theme = Theme::default();
    // the target (master) is on the RIGHT (B); topic is on the LEFT (A)
    let pair = view.iter().find(|(text, _)| text.contains("MASTER line") && text.contains("│"));
    assert!(pair.is_some(), "no side-by-side row: {:?}", view.iter().map(|(t, _)| t).collect::<Vec<_>>());
    assert!(view.iter().any(|(t, _)| t.contains("A: topic") && t.contains("B: master")), "{:?}", view.iter().map(|(t, _)| t).collect::<Vec<_>>());
    // A's line (topic) uses Added, B's (master) uses Removed
    let (_, spans) = pair.unwrap();
    let added = theme.style(Face::Added);
    let removed = theme.style(Face::Removed);
    let has_added = spans.iter().any(|(s, st)| s.contains("TOPIC line") && *st == added);
    let has_removed = spans.iter().any(|(s, st)| s.contains("MASTER line") && *st == removed);
    assert!(has_added, "A line not highlighted: {spans:?}");
    assert!(has_removed, "B line not highlighted: {spans:?}");
    // common (unchanged) lines, when present, carry the Context style
    let _ = Style::default();
}

#[test]
fn shows_undifferenced_context_lines() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    // render the whole file (body large enough for all display lines)
    let view = app.resolve_view(100, 80);
    let theme = Theme::default();
    let context_style = theme.style(Face::Context);
    // "top", "mid", "bottom" are unchanged lines outside the conflict:
    // they must appear identically in BOTH columns, without diff highlight
    for text in ["top", "mid", "bottom"] {
        let row = view.iter().find(|(t, spans)| {
            t.contains("│")
                && spans.len() >= 3
                && spans.iter().any(|(s, _)| s.trim() == text)
                && spans.iter().filter(|(s, _)| s.trim() == text).count() >= 2
        });
        assert!(row.is_some(), "context line {text:?} not shown in both columns: {:?}", view.iter().map(|(t, _)| t).collect::<Vec<_>>());
        // both column spans carry the plain Context style (no Added/Removed)
        let (_, spans) = row.unwrap();
        let col_spans: Vec<_> = spans.iter().filter(|(s, _)| s.trim() == text || s.starts_with(text)).collect();
        assert!(col_spans.iter().all(|(_, st)| *st == context_style), "context {text:?} highlighted: {col_spans:?}");
    }
    // the conflict's two different lines are still highlighted
    assert!(view.iter().any(|(t, _)| t.contains("MASTER line") && t.contains("│")));
    assert!(view.iter().any(|(t, _)| t.contains("TOPIC line") && t.contains("│")));
}

#[test]
fn free_page_scrolling() {
    let (_td, g) = two_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_top(), Some(0));
    // arrows scroll a single line
    app.press("down").unwrap();
    assert_eq!(app.resolve_top(), Some(1));
    app.press("down").unwrap();
    assert_eq!(app.resolve_top(), Some(2));
    app.press("up").unwrap();
    assert_eq!(app.resolve_top(), Some(1));
    // SPC pages down, DEL pages back (a page is the A/B window's height,
    // so it returns to where it was unless SPC hit the bottom)
    app.press("SPC").unwrap();
    let after_page = app.resolve_top().unwrap();
    assert!(after_page > 1, "SPC did not scroll");
    app.press("DEL").unwrap();
    assert!(app.resolve_top().unwrap() <= 1, "{:?}", app.resolve_top());
    app.press("DEL").unwrap();
    assert_eq!(app.resolve_top(), Some(0));
    // n jumps to the next conflict and scrolls its header to the top
    press(&mut app, &["n"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    assert!(app.resolve_top().unwrap() > 0);
}

#[test]
fn cancel_leaves_file_untouched() {
    let (_td, g) = conflict_repo();
    let before = read(&g, "f.txt");
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["+"]);
    // declining the confirm keeps editing
    app.script_answers(&["n"]);
    press(&mut app, &["C-c", "C-k"]);
    assert_eq!(app.mode(), &BufferMode::Resolve);
    // confirming cancels without writing
    app.script_answers(&["y"]);
    press(&mut app, &["C-c", "C-k"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    assert_eq!(read(&g, "f.txt"), before);
    assert!(!g.unmerged_files().is_empty());
}

#[test]
fn undecided_keeps_markers() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["a", "r"]); // decide then restore
    assert_eq!(app.resolve_choices().unwrap(), [Choice::Undecided]);
    press(&mut app, &["C-c", "C-c"]);
    // markers are retained, file stays unresolved
    assert!(read(&g, "f.txt").contains("<<<<<<<"));
    assert!(!g.unmerged_files().is_empty());
    assert!(app.message().contains("unresolved"), "{}", app.message());
}

/// q: "Conflict resolution finished; save FILE?" (smerge-ediff quit hook).
#[test]
fn q_asks_to_save() {
    let (_td, g) = conflict_repo();
    let before = read(&g, "f.txt");
    // no: the file stays as it was
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["a"]);
    app.script_answers(&["no"]);
    press(&mut app, &["q"]);
    assert!(app.prompts().last().unwrap().starts_with("Conflict resolution finished; save f.txt?"), "{:?}", app.prompts());
    assert_ne!(app.mode(), &BufferMode::Resolve);
    assert_eq!(read(&g, "f.txt"), before);
    assert!(!g.unmerged_files().is_empty());
    // yes: saved, and staged because no conflict markers remain
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["b"]);
    app.script_answers(&["yes"]);
    press(&mut app, &["q"]);
    let body = read(&g, "f.txt");
    assert!(body.contains("MASTER line") && !body.contains("<<<<<<< "), "{body:?}");
    assert!(g.unmerged_files().is_empty(), "{}", app.message());
}

/// j jumps to difference N (numeric prefix), ! recomputes from disk.
#[test]
fn jump_and_recompute() {
    let (_td, g) = two_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["C-u", "2", "j"]);
    assert_eq!(app.resolve_cursor(), Some(1), "{}", app.message());
    press(&mut app, &["j"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    // the file is changed behind the view: ! picks up the new conflicts
    press(&mut app, &["a"]);
    let text = read(&g, "f.txt");
    let first_end = text.find(">>>>>>>").unwrap();
    let line_end = first_end + text[first_end..].find('\n').unwrap() + 1;
    let start = text.find("<<<<<<<").unwrap();
    write(&g, "f.txt", &format!("{}MASTER-1\n{}", &text[..start], &text[line_end..]));
    press(&mut app, &["!"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::Undecided]);
    assert!(app.message().contains("1 difference"), "{}", app.message());
}

/// r r refuses with unresolved conflicts (unstaged changes), like
/// magit-rebase-continue.
#[test]
fn rebase_continue_refuses_with_conflicts() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    press(&mut app, &["r", "r"]);
    assert_eq!(app.message(), "Cannot continue rebase with unstaged changes");
    assert!(g.rebase_in_progress());
    // resolved and staged: r r continues
    open(&mut app);
    press(&mut app, &["b", "C-c", "C-c"]);
    git(&g, &["config", "core.editor", "true"]);
    press(&mut app, &["r", "r"]);
    assert!(!g.rebase_in_progress(), "{}", app.message());
    // no rebase: No rebase in progress
    let mut app = App::new(g.clone());
    press(&mut app, &["r", "r"]);
    assert_ne!(app.message(), "rebase continued");
}

/// The sides are named after the branches, and a third window (C) shows
/// the merge result as it will be saved.
#[test]
fn branch_names_and_result_window() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    // rebase topic onto master: the target master is on the RIGHT (B),
    // the branch being rebased (topic) is on the LEFT (A)
    let (a, b) = app.resolve_side_names_shown().unwrap();
    assert!(a.starts_with("topic (") && a.contains("topic"), "{a}");
    assert_eq!(b, "master");
    let texts = |app: &App| app.resolve_view(30, 100).into_iter().map(|(t, _)| t).collect::<Vec<_>>();
    let v = texts(&app);
    let c = v.iter().position(|t| t.contains("C: merge result")).expect("C window");
    // undecided: C still shows the conflict markers
    assert!(v[c..].iter().any(|t| t.contains("<<<<<<<")), "{v:?}");
    // a: C shows A's (topic) line in place of the conflict, with context
    press(&mut app, &["a"]);
    let v = texts(&app);
    let c = v.iter().position(|t| t.contains("C: merge result")).unwrap();
    let below = &v[c + 1..];
    assert!(below.iter().any(|t| t.contains("TOPIC line")), "{v:?}");
    assert!(!below.iter().any(|t| t.contains("MASTER line") || t.contains("<<<<<<<")), "{v:?}");
    assert!(below.iter().any(|t| t.trim() == "top") && below.iter().any(|t| t.trim() == "bottom"), "{v:?}");
    // the header and message name the chosen branch
    assert!(v.iter().any(|t| t.contains("Conflict 1") && t.contains("A: topic")), "{v:?}");
    assert!(app.message().contains("A: topic"), "{}", app.message());
    // +: both, in order
    press(&mut app, &["+"]);
    let v = texts(&app);
    let c = v.iter().position(|t| t.contains("C: merge result")).unwrap();
    let below: Vec<&String> = v[c + 1..].iter().collect();
    // both: A (topic, left) comes before B (master, right)
    let tp = below.iter().position(|t| t.contains("TOPIC line")).expect("A in C");
    let m = below.iter().position(|t| t.contains("MASTER line")).expect("B in C");
    assert!(tp < m, "{below:?}");
}

/// A merge names its sides after the current and the merged branch.
#[test]
fn merge_side_names() {
    let (_td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    write(&g, "f.txt", "x\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "feature"]);
    write(&g, "f.txt", "feature\n");
    git(&g, &["commit", "-q", "-am", "feature"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "main\n");
    git(&g, &["commit", "-q", "-am", "main"]);
    let _ = g.git_string(&["merge", "feature"]);
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_side_names_shown().unwrap(), ("master".to_string(), "feature".to_string()));
}

/// A rebase conflict whose block has two side-by-side rows on both sides.
fn multiline_conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    git(&g, &["config", "merge.conflictStyle", "merge"]);
    write(&g, "f.txt", "top\none\ntwo\nbottom\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "topic"]);
    write(&g, "f.txt", "top\nTOPIC-1\nTOPIC-2\nbottom\n");
    git(&g, &["commit", "-q", "-am", "topic"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "top\nMASTER-1\nMASTER-2\nbottom\n");
    git(&g, &["commit", "-q", "-am", "master"]);
    git(&g, &["checkout", "-q", "topic"]);
    let _ = g.git_string(&["rebase", "master"]);
    (td, g)
}

#[test]
fn refine_chooses_lines_individually() {
    let (_td, g) = multiline_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_refine(), Some(false));
    assert_eq!(app.resolve_line_count(), Some(2));

    // * enters line-wise mode; a decides only the first row
    press(&mut app, &["*"]);
    assert_eq!(app.resolve_refine(), Some(true));
    assert_eq!(app.resolve_row(), Some(0));
    press(&mut app, &["a"]);
    assert_eq!(app.resolve_line_choices().unwrap(), [Choice::A, Choice::Undecided]);
    // a partly decided conflict keeps the markers (and both sides)
    assert!(app.resolve_result().unwrap().contains("<<<<<<<"));
    let view: Vec<String> = app.resolve_view(40, 80).into_iter().map(|(t, _)| t).collect();
    assert!(view.iter().any(|t| t.contains("TOPIC-1") && t.contains(" A ")), "{view:?}");
    assert!(view.iter().any(|t| t.contains("TOPIC-2") && t.contains(" ? ")), "{view:?}");

    // n moves to the next LINE, not the next conflict
    press(&mut app, &["n"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    assert_eq!(app.resolve_row(), Some(1));
    press(&mut app, &["b"]);
    assert_eq!(app.resolve_line_choices().unwrap(), [Choice::A, Choice::B]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("TOPIC-1") && out.contains("MASTER-2"), "{out:?}");
    assert!(!out.contains("MASTER-1") && !out.contains("TOPIC-2") && !out.contains("<<<<<<<"), "{out:?}");

    // d combines both sides of the current line
    press(&mut app, &["d"]);
    assert_eq!(app.resolve_line_choices().unwrap(), [Choice::A, Choice::Both]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("TOPIC-2") && out.contains("MASTER-2"), "{out:?}");

    // r restores the current line only
    press(&mut app, &["r"]);
    assert_eq!(app.resolve_line_choices().unwrap(), [Choice::A, Choice::Undecided]);
    assert!(app.resolve_result().unwrap().contains("<<<<<<<"));

    // * back to whole-conflict; a decides the whole block again
    press(&mut app, &["*"]);
    assert_eq!(app.resolve_refine(), Some(false));
    press(&mut app, &["a"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A]);
    let out = app.resolve_result().unwrap();
    assert!(out.contains("TOPIC-1") && out.contains("TOPIC-2") && !out.contains("<<<<<<<"), "{out:?}");
}

#[test]
fn refine_moves_across_conflicts_and_saves() {
    let (_td, g) = two_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    assert_eq!(app.resolve_line_count(), Some(1));
    press(&mut app, &["*", "a"]);
    press(&mut app, &["n"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    assert_eq!(app.resolve_row(), Some(0));
    press(&mut app, &["b"]);
    press(&mut app, &["C-c", "C-c"]);
    let body = read(&g, "f.txt");
    assert!(!body.contains("<<<<<<<"), "{body:?}");
    assert!(body.contains("TOPIC-1") && body.contains("MASTER-9"), "{body:?}");
    assert!(!body.contains("MASTER-1") && !body.contains("TOPIC-9"), "{body:?}");
    assert!(g.unmerged_files().is_empty(), "{}", app.message());
}

#[test]
fn partly_decided_conflict_keeps_markers() {
    let (_td, g) = multiline_conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["*", "a"]);
    press(&mut app, &["C-c", "C-c"]);
    let body = read(&g, "f.txt");
    assert!(body.contains("<<<<<<<"), "{body:?}");
    assert!(body.contains("TOPIC-1") && body.contains("MASTER-1"), "both sides survive: {body:?}");
    assert!(app.message().contains("unresolved"), "{}", app.message());
    assert!(!g.unmerged_files().is_empty());
}

#[test]
fn finish_hints_the_operation_specific_continue_key() {
    // a rebase conflict resumes with `r r`
    let (_td1, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["a", "C-c", "C-c"]);
    assert!(app.message().contains("r r to continue"), "{}", app.message());

    // a merge conflict has no `r r`: commit or abort the merge
    let (_td2, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    write(&g, "f.txt", "x\n");
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "feature"]);
    write(&g, "f.txt", "feature\n");
    git(&g, &["commit", "-q", "-am", "feature"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", "main\n");
    git(&g, &["commit", "-q", "-am", "main"]);
    let _ = g.git_string(&["merge", "feature"]);
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["a", "C-c", "C-c"]);
    assert!(app.message().contains("m m to commit"), "{}", app.message());
    assert!(!app.message().contains("r r"), "{}", app.message());
}

// ---- C-x o: the 1/2/3 page chooser; C is an editable merge result ----

/// The rows of the view as plain text.
fn view_texts(app: &App) -> Vec<String> {
    app.resolve_view(40, 80).into_iter().map(|(t, _)| t).collect()
}

/// The chooser at several body heights: the three-pane frame stays, but each
/// pane holds only its number instead of file content.
fn assert_chooser_panes(app: &App) {
    for body in [5usize, 12, 24, 40] {
        let view: Vec<String> = app.resolve_view(body, 80).into_iter().map(|(t, _)| t).collect();
        // the A/B columns (titles + separator) and the C window stay
        assert!(view.iter().any(|l| l.contains("A: ") && l.contains("B: ") && l.contains('│')), "body {body}: {view:?}");
        let c = view.iter().position(|l| l.contains("C: merge result")).unwrap_or_else(|| panic!("no C window at body {body}: {view:?}"));
        // 1 and 2 sit at the start of the A and B columns, 3 in the C window
        let pair = view
            .iter()
            .find(|l| l.split_once('│').is_some_and(|(a, b)| a.trim_start().starts_with('1') && b.trim_start().starts_with('2')))
            .unwrap_or_else(|| panic!("no 1 / 2 in the columns at body {body}: {view:?}"));
        assert!(pair.contains('│'), "{pair:?}");
        assert!(view[c + 1..].iter().any(|l| l.trim() == "3"), "body {body}: {view:?}");
        // not a vertical list of bare numbers, and no file content
        assert!(!view.iter().any(|l| l.trim() == "1" || l.trim() == "2"), "body {body}: {view:?}");
        assert!(!view.iter().any(|l| ["TOPIC line", "MASTER line", "<<<<<<<", "Conflict 1"].iter().any(|s| l.contains(s))), "body {body}: {view:?}");
    }
}

#[test]
fn c_x_o_shows_the_three_panes_and_selects_the_page() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    assert_eq!(app.resolve_page(), None);
    assert_eq!(app.resolve_chooser(), Some(false));
    // the normal view has the A/B columns and the C result window
    let view = view_texts(&app);
    assert!(view.iter().any(|l| l.contains('│')), "{view:?}");
    assert!(view.iter().any(|l| l.contains("C: merge result")), "{view:?}");

    // C-x o keeps the frame but replaces each pane's content with a number
    press(&mut app, &["C-x", "o"]);
    assert_eq!(app.resolve_chooser(), Some(true));
    assert_chooser_panes(&app);
    assert_eq!(app.resolve_page(), None);

    // a digit selects the page and brings the file contents back
    press(&mut app, &["2"]);
    assert_eq!(app.resolve_chooser(), Some(false));
    assert_eq!(app.resolve_page(), Some("B"));
    let view = view_texts(&app);
    assert!(view.iter().any(|l| l.contains("B*: ")), "{view:?}");
    assert!(view.iter().any(|l| l.contains("C: merge result")), "{view:?}");

    press(&mut app, &["C-x", "o", "3"]);
    assert_eq!(app.resolve_page(), Some("C"));
    assert_eq!(app.resolve_chooser(), Some(false));
    press(&mut app, &["C-x", "o", "1"]);
    assert_eq!(app.resolve_page(), Some("A"));
    assert_eq!(app.resolve_chooser(), Some(false));
    let view = view_texts(&app);
    assert!(view.iter().any(|l| l.contains("A*: ")), "{view:?}");
    // the other C-x keys still work after a page was selected
    press(&mut app, &["C-x", "C-g"]);
    assert_eq!(app.mode(), &BufferMode::Resolve);
}

#[test]
fn the_chooser_cancels_and_refuses_other_keys() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    press(&mut app, &["C-x", "o", "9"]);
    // an invalid key leaves the chooser in front, with a hint
    assert_eq!(app.resolve_chooser(), Some(true));
    assert!(app.message().contains("is undefined"), "{}", app.message());
    assert_chooser_panes(&app);
    assert_eq!(app.resolve_page(), None);
    // C-g cancels: the file content is back, the page did not change
    press(&mut app, &["C-g"]);
    assert_eq!(app.resolve_chooser(), Some(false));
    assert_eq!(app.resolve_page(), None);
    assert_eq!(app.mode(), &BufferMode::Resolve);
    assert!(view_texts(&app).iter().any(|l| l.contains('│')));
    // q cancels as well
    press(&mut app, &["C-x", "o", "q"]);
    assert_eq!(app.resolve_chooser(), Some(false));
    assert_eq!(app.resolve_page(), None);
    assert_eq!(app.mode(), &BufferMode::Resolve);
    // C-x 0 and C-x C-o are NOT the chooser key
    press(&mut app, &["C-x", "0", "2"]);
    assert_eq!(app.resolve_page(), None, "{}", app.message());
    press(&mut app, &["C-x", "C-o", "2"]);
    assert_eq!(app.resolve_page(), None, "{}", app.message());
    assert_eq!(app.resolve_chooser(), Some(false));
}

#[test]
fn the_chooser_works_from_page_c_without_typing_the_digit() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    press(&mut app, &["C-x", "o", "3"]);
    let text = app.resolve_c_text().unwrap();
    // on page C digits are normally text, but the chooser owns them
    press(&mut app, &["C-x", "o", "1"]);
    assert_eq!(app.resolve_page(), Some("A"));
    assert_eq!(app.resolve_c_text().unwrap(), text, "the digit was typed into C");
    assert!(view_texts(&app).iter().any(|l| l.contains("A*: ")));
}

#[test]
fn page_a_and_b_copy_their_own_lines() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    // rebase: A (left) = topic, B (right) = master. Rows: 0 top, 1 header,
    // 2 titles, 3 the pair, 4 blank, 5 mid, 6 bottom.  The header and the
    // titles are pinned on top, so the line cursor starts on the pair and
    // steps over rows 1 and 2.
    press(&mut app, &["C-x", "o", "1"]);
    assert_eq!(app.resolve_page_cursor(), Some(3));
    press(&mut app, &["M-w"]);
    assert_eq!(app.resolve_page_cursor(), Some(3));
    assert_eq!(app.resolve_kill().as_deref(), Some("TOPIC line\n"));
    // page B at the same row copies the other side
    press(&mut app, &["C-x", "o", "2", "w"]);
    assert_eq!(app.resolve_kill().as_deref(), Some("MASTER line\n"));
    // a marked region copies the text rows of the page (header and titles have none)
    press(&mut app, &["C-x", "o", "1", "C-p", "M-m", "C-n", "C-n", "M-w"]);
    assert_eq!(app.resolve_page_cursor(), Some(4));
    assert_eq!(app.resolve_kill().as_deref(), Some("top\nTOPIC line\n"));
    // the cursor on the blank separator has nothing to copy
    press(&mut app, &["M-w"]);
    assert!(app.message().starts_with("Nothing to copy"), "{}", app.message());
    // the files and the decisions are untouched
    assert_eq!(app.resolve_choices().unwrap(), [Choice::Undecided]);
}

#[test]
fn m_m_sets_the_mark_and_the_old_keys_do_not() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    press(&mut app, &["C-x", "o", "1"]);
    assert_eq!(app.resolve_page_cursor(), Some(3));
    assert_eq!(app.resolve_mark(), None);
    // neither C-SPC nor C-m / RET set a mark in this view
    for key in ["C-SPC", "C-m", "RET"] {
        press(&mut app, &[key]);
        assert_eq!(app.resolve_mark(), None, "{key}: {}", app.message());
        assert!(app.message().contains("is undefined"), "{key}: {}", app.message());
    }
    // M-m (Alt-m) sets the mark at the line cursor
    press(&mut app, &["M-m"]);
    assert_eq!(app.resolve_mark(), Some(3), "{}", app.message());
    assert!(app.message().contains("Mark set"), "{}", app.message());
    // C-g clears it
    press(&mut app, &["C-g"]);
    assert_eq!(app.resolve_mark(), None);
    // page C has no line cursor: M-m is not a mark key there
    press(&mut app, &["C-x", "o", "3", "M-m"]);
    assert_eq!(app.resolve_mark(), None);
    assert_eq!(app.mode(), &BufferMode::Resolve);
}

#[test]
fn page_c_edits_and_takes_the_copied_lines() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["C-x", "o", "1", "M-w", "C-x", "o", "3"]);
    assert_eq!(app.resolve_page(), Some("C"));
    // C starts as the merge result (markers of the undecided conflict),
    // the point on the first line of the current conflict
    let text = app.resolve_c_text().unwrap();
    assert!(text.starts_with("top\n<<<<<<<"), "{text}");
    assert_eq!(app.resolve_c_point(), Some((1, 0)));

    // remove the 5 conflict lines (markers and both sides), yank topic's line
    press(&mut app, &["C-k", "C-k", "C-k", "C-k", "C-k"]);
    assert_eq!(app.resolve_c_text().unwrap(), "top\nmid\nbottom");
    press(&mut app, &["C-y"]);
    assert_eq!(app.resolve_c_text().unwrap(), "top\nTOPIC line\nmid\nbottom");
    assert_eq!(app.resolve_c_point(), Some((2, 0)));
    // typing is typing: q and ? are text on page C
    press(&mut app, &["x", "q", "?", "RET"]);
    assert_eq!(app.resolve_c_text().unwrap(), "top\nTOPIC line\nxq?\nmid\nbottom");
    // one undo takes back the whole typed run, the next one the newline
    press(&mut app, &["C-/", "C-/"]);
    assert_eq!(app.resolve_c_text().unwrap(), "top\nTOPIC line\nmid\nbottom");
    assert_eq!(app.mode(), &BufferMode::Resolve);

    // the view shows the buffer, edited
    let view = view_texts(&app);
    assert!(view.iter().any(|l| l.contains("C*: merge result") && l.contains("[edited]")), "{view:?}");
    assert!(view.iter().any(|l| l.contains("TOPIC line") && !l.contains("MASTER")), "{view:?}");

    // C-c C-c writes the edited C and stages the file
    press(&mut app, &["C-c", "C-c"]);
    assert_eq!(read(&g, "f.txt"), "top\nTOPIC line\nmid\nbottom\n");
    assert!(app.message().starts_with("Resolved and staged f.txt"), "{}", app.message());
    assert!(g.unmerged_files().is_empty());
}

#[test]
fn c_slash_from_a_terminal_undoes_on_page_c() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    press(&mut app, &["C-x", "o", "3"]);
    let before = app.resolve_c_text().unwrap();
    press(&mut app, &["x"]);
    assert_ne!(app.resolve_c_text().unwrap(), before);
    // A terminal sends C-/ as 0x1F ("C-7" in Emacs notation).  It must
    // undo, not be swallowed as a C-7 digit argument.
    press(&mut app, &["C-7"]);
    assert_eq!(app.resolve_c_text().unwrap(), before, "{}", app.message());
    assert!(app.message().contains("Undo"), "{}", app.message());
    assert_eq!(app.mode(), &BufferMode::Resolve);
}

#[test]
fn leftover_markers_in_c_are_not_staged() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    press(&mut app, &["C-x", "o", "3", "C-p", "z", "C-c", "C-c"]);
    let text = read(&g, "f.txt");
    assert!(text.starts_with("ztop\n<<<<<<<"), "{text}");
    assert!(app.message().contains("still unresolved"), "{}", app.message());
    assert!(!g.unmerged_files().is_empty());
}

#[test]
fn decisions_ask_before_dropping_hand_edits() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    // C opened but not edited: a decision just rebuilds it
    press(&mut app, &["C-x", "o", "3", "C-x", "o", "1", "a"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A]);
    press(&mut app, &["C-x", "o", "3"]);
    assert!(!app.resolve_c_text().unwrap().contains("<<<<<<<"));

    // hand edits are only dropped after a yes
    press(&mut app, &["x"]);
    let edited = app.resolve_c_text().unwrap();
    assert!(edited.contains('x'), "{edited}");
    press(&mut app, &["C-x", "o", "1"]);
    app.script_answers(&["no"]);
    press(&mut app, &["b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A]);
    assert_eq!(app.resolve_c_text().unwrap(), edited);
    app.script_answers(&["yes"]);
    press(&mut app, &["b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::B]);
    assert_eq!(app.resolve_c_text(), None);
}

#[test]
fn cancelling_asks_about_hand_edits() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g.clone());
    open(&mut app);
    let before = read(&g, "f.txt");
    press(&mut app, &["C-x", "o", "3", "x"]);
    app.script_answers(&["n"]);
    press(&mut app, &["C-c", "C-k"]);
    assert_eq!(app.mode(), &BufferMode::Resolve);
    app.script_answers(&["y"]);
    press(&mut app, &["C-c", "C-k"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    assert_eq!(read(&g, "f.txt"), before);
}

// ---- the resolution view shows only the A / B / C pages ----

#[test]
fn the_resolve_view_shows_only_the_three_pages() {
    let (_td, g) = conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    // the rebase sequence belongs to the status buffer, at any height
    for body in [3usize, 12, 24, 40, 100] {
        let view: Vec<String> = app.resolve_view(body, 100).into_iter().map(|(t, _)| t).collect();
        assert!(!view.iter().any(|l| l.contains("Rebasing")), "body {body}: {view:?}");
        assert!(!view.iter().any(|l| l.trim_start().starts_with("pick ")), "body {body}: {view:?}");
        assert!(!view.iter().any(|l| l.trim_start().starts_with("join ")), "body {body}: {view:?}");
        assert!(!view.iter().any(|l| l.trim_start().starts_with("onto ")), "body {body}: {view:?}");
    }
    // the A/B columns and the C window are still rendered
    let view: Vec<String> = app.resolve_view(40, 100).into_iter().map(|(t, _)| t).collect();
    assert!(view.iter().any(|l| l.contains('│')), "{view:?}");
    assert!(view.iter().any(|l| l.contains("C: merge result")), "{view:?}");
}

/// A long file with a conflict in the middle (line 40 of 80).
fn long_conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    git(&g, &["config", "merge.conflictStyle", "merge"]);
    let body = |mid: &str| (1..=80).map(|i| if i == 40 { mid.to_string() } else { format!("line {i}") }).collect::<Vec<_>>().join("\n") + "\n";
    write(&g, "f.txt", &body("base"));
    git(&g, &["add", "."]);
    git(&g, &["commit", "-q", "-m", "base"]);
    git(&g, &["checkout", "-q", "-b", "topic"]);
    write(&g, "f.txt", &body("TOPIC"));
    git(&g, &["commit", "-q", "-am", "topic"]);
    git(&g, &["checkout", "-q", "master"]);
    write(&g, "f.txt", &body("MASTER"));
    git(&g, &["commit", "-q", "-am", "master"]);
    git(&g, &["checkout", "-q", "topic"]);
    let _ = g.git_string(&["rebase", "master"]);
    (td, g)
}

/// The rows of the C window (after its "C…: merge result" title).
fn c_window(app: &App) -> Vec<String> {
    let view: Vec<String> = app.resolve_view(30, 100).into_iter().map(|(t, _)| t).collect();
    let at = view.iter().position(|l| l.contains("merge result")).expect("C title");
    view[at + 1..].to_vec()
}

#[test]
fn page_c_keeps_the_point_away_from_the_last_row() {
    let (_td, g) = long_conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    press(&mut app, &["C-x", "o", "3"]);
    let rows = c_window(&app);
    let point = rows.iter().position(|l| l.contains("<<<<<<<")).expect("point row");
    assert!(point > 0 && point + 1 < rows.len(), "point at {point} of {}: {rows:?}", rows.len());
    // moving down keeps a margin below the point instead of pinning it
    // to the last row
    for _ in 0..20 {
        press(&mut app, &["C-n"]);
    }
    let rows = c_window(&app);
    let (row, _) = app.resolve_c_point().unwrap();
    let text = app.resolve_c_text().unwrap();
    let line = text.lines().nth(row).unwrap().to_string();
    let at = rows.iter().position(|l| l.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '<').starts_with(&line)).expect("point visible");
    assert!(at + 2 < rows.len(), "point on row {at} of {}", rows.len());
    // and moving back up does not jump the window
    press(&mut app, &["C-p"]);
    let rows2 = c_window(&app);
    assert_eq!(rows[0], rows2[0], "the window scrolled on a small move");
}

#[test]
fn the_a_b_titles_stay_on_top_while_scrolling() {
    let (_td, g) = long_conflict_repo();
    let mut app = App::new(g);
    open(&mut app);
    for _ in 0..10 {
        press(&mut app, &["down"]);
    }
    // row 0: the current conflict, row 1: the column titles
    let view: Vec<String> = app.resolve_view(30, 100).into_iter().map(|(t, _)| t).collect();
    assert!(view[0].contains("Conflict 1/1 [undecided]"), "{view:?}");
    assert!(view[1].contains("A: ") && view[1].contains("B: "), "{view:?}");
    // also on page A with the line cursor moving up past the conflict
    press(&mut app, &["C-x", "o", "1"]);
    for _ in 0..30 {
        press(&mut app, &["C-p"]);
    }
    let view: Vec<String> = app.resolve_view(30, 100).into_iter().map(|(t, _)| t).collect();
    assert!(view[0].contains("Conflict 1/1") && view[1].contains("A*: ") && view[1].contains("B: "), "{view:?}");
    // moving up and down across the conflict the titles are only ever on
    // the first row, never a second time inside the content
    for k in ["C-n", "C-p"] {
        for _ in 0..60 {
            press(&mut app, &[k]);
            let view: Vec<String> = app.resolve_view(30, 100).into_iter().map(|(t, _)| t).collect();
            let titles: Vec<usize> = view.iter().enumerate().filter(|(_, l)| l.contains("A*: ")).map(|(i, _)| i).collect();
            assert_eq!(titles, [1], "{k}: {view:?}");
            let heads: Vec<usize> = view.iter().enumerate().filter(|(_, l)| l.contains("Conflict 1")).map(|(i, _)| i).collect();
            assert_eq!(heads, [0], "{k}: {view:?}");
        }
    }
}
