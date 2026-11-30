//! Vim keys of the conflict resolution view (xagit-resolve-vim-keys t,
//! XAGIT_VIM_KEYS=1, C-c v toggles).

mod common;

use common::*;
use xagit_lib::prelude::*;
use xagit_lib::ui::app::{App, BufferMode};
use xagit_lib::ui::options::Options;
use xagit_lib::ui::resolve::Choice;

fn git(g: &Git, args: &[&str]) {
    g.git_interactive(args).unwrap();
}

fn press(app: &mut App, keys: &[&str]) {
    for k in keys {
        app.press(k).unwrap();
    }
}

/// Two conflicts (lines 1 and 9) during `git rebase master` on topic.
fn two_conflict_repo() -> (TempDir, Git) {
    let (td, g) = scratch_repo();
    git(&g, &["config", "user.name", "t"]);
    git(&g, &["config", "user.email", "t@t"]);
    git(&g, &["config", "merge.conflictStyle", "merge"]);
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

fn vim_app(g: &Git) -> App {
    let mut app = App::new(g.clone());
    let (o, e) = Options::parse("xagit-resolve-vim-keys t");
    assert!(e.is_empty(), "{e:?}");
    app.set_options(o);
    app.press("e").unwrap();
    assert_eq!(app.mode(), &BufferMode::Resolve, "{}", app.message());
    app
}

#[test]
fn option_parses_and_defaults_off() {
    assert!(!Options::default().resolve_vim_keys);
    let (o, e) = Options::parse("xagit-resolve-vim-keys t");
    assert!(e.is_empty() && o.resolve_vim_keys);
    let (o, _) = Options::parse("xagit-resolve-vim-keys nil");
    assert!(!o.resolve_vim_keys);
}

#[test]
fn bracket_c_moves_between_conflicts_and_choices_still_work() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    assert_eq!(app.resolve_cursor(), Some(0));
    press(&mut app, &["]", "c"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    press(&mut app, &["[", "c"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    // a count: 2]c stops at the last one
    press(&mut app, &["2", "]", "c"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    // NG jumps to conflict N, gg to the first line
    press(&mut app, &["1", "G"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    // a/b/+ keep their Ediff meaning
    press(&mut app, &["a", "]", "c", "b"]);
    assert_eq!(app.resolve_choices().unwrap(), [Choice::A, Choice::B]);
    // the Ediff n/p still work too
    press(&mut app, &["p"]);
    assert_eq!(app.resolve_cursor(), Some(0));
    assert!(app.resolve_position_text().unwrap().contains("VIM"), "{}", app.resolve_position_text().unwrap());
}

#[test]
fn j_k_scroll_and_c_d_c_u_half_page_without_universal_argument() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    assert_eq!(app.resolve_top(), Some(0));
    press(&mut app, &["j", "j"]);
    assert_eq!(app.resolve_top(), Some(2));
    press(&mut app, &["k"]);
    assert_eq!(app.resolve_top(), Some(1));
    press(&mut app, &["3", "j"]);
    assert_eq!(app.resolve_top(), Some(4));
    // C-u is Vim's half page up here, not universal-argument
    press(&mut app, &["C-d"]);
    let down = app.resolve_top().unwrap();
    assert!(down > 4, "C-d: {down}");
    press(&mut app, &["C-u"]);
    assert_eq!(app.resolve_top(), Some(4), "{}", app.message());
    assert_eq!(app.current_prefix_arg(), None);
    press(&mut app, &["G"]);
    assert!(app.resolve_top().unwrap() > 4);
    press(&mut app, &["g", "g"]);
    assert_eq!(app.resolve_top(), Some(0));
}

#[test]
fn c_w_pages_visual_yank_and_modal_page_c() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    // C-w h: page A; its line cursor starts at the current conflict header
    press(&mut app, &["C-w", "h"]);
    assert_eq!(app.resolve_page(), Some("A"));
    let start = app.resolve_page_cursor().unwrap();
    // j moves the line cursor onto the first content row; V/y yanks lines
    // the column-title row is pinned on top: j steps over it
    press(&mut app, &["j", "y"]);
    assert_eq!(app.resolve_page_cursor(), Some(start + 2));
    assert_eq!(app.resolve_kill().as_deref(), Some("TOPIC-1\n"), "{}", app.message());
    press(&mut app, &["C-w", "l", "y"]);
    assert_eq!(app.resolve_page(), Some("B"));
    assert_eq!(app.resolve_kill().as_deref(), Some("MASTER-1\n"));

    // C-w j: page C in Normal mode; typing does not insert
    press(&mut app, &["C-w", "j"]);
    assert_eq!(app.resolve_page(), Some("C"));
    let before = app.resolve_c_text().unwrap();
    assert!(before.starts_with("<<<<<<<"), "{before}");
    press(&mut app, &["x"]);
    assert_ne!(app.resolve_c_text().unwrap(), before);
    press(&mut app, &["u"]);
    assert_eq!(app.resolve_c_text().unwrap(), before);
    // 5dd removes the first conflict (markers + both sides), p puts B's line
    press(&mut app, &["5", "d", "d"]);
    assert!(app.resolve_c_text().unwrap().starts_with("2\n3\n"), "{}", app.resolve_c_text().unwrap());
    // the dd replaced the register: yank B's line again from page B
    press(&mut app, &["C-w", "l", "y", "C-w", "j", "P"]);
    assert!(app.resolve_c_text().unwrap().starts_with("MASTER-1\n2\n"), "{}", app.resolve_c_text().unwrap());
    // o opens a line below in Insert mode; Esc goes back to Normal
    press(&mut app, &["o", "n", "e", "w"]);
    assert!(app.resolve_position_text().unwrap().contains("-- INSERT --"), "{}", app.resolve_position_text().unwrap());
    press(&mut app, &["esc"]);
    assert!(!app.resolve_position_text().unwrap().contains("-- INSERT --"));
    assert!(app.resolve_c_text().unwrap().starts_with("MASTER-1\nnew\n2\n"), "{}", app.resolve_c_text().unwrap());
    // A appends at the line end; cw changes the word under the cursor
    press(&mut app, &["A", "!", "esc", "0", "c", "w", "N", "E", "W", "esc"]);
    assert!(app.resolve_c_text().unwrap().starts_with("MASTER-1\nNEW!\n2\n"), "{}", app.resolve_c_text().unwrap());
    // like Vim, cw put the changed word in the register; C-r in Insert
    // mode puts it
    assert_eq!(app.resolve_kill().as_deref(), Some("new"));
    press(&mut app, &["G", "o", "C-r", "x", "esc"]);
    assert!(app.resolve_c_text().unwrap().ends_with("\nnew"), "{:?}", app.resolve_c_text().unwrap());
}

#[test]
fn colon_w_saves_and_colon_q_refuses_when_modified() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    press(&mut app, &["a", "]", "c", "a"]);
    // :q with changes: E37, the view stays
    app.script_answers(&["q"]);
    press(&mut app, &[":"]);
    assert_eq!(app.mode(), &BufferMode::Resolve);
    assert!(app.message().starts_with("E37"), "{}", app.message());
    // :w saves and stages
    app.script_answers(&["w"]);
    press(&mut app, &[":"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    let body = read(&g, "f.txt");
    assert!(body.contains("TOPIC-1") && body.contains("TOPIC-9") && !body.contains("<<<<<<<"), "{body}");
    assert!(g.unmerged_files().is_empty(), "{}", app.message());
}

#[test]
fn colon_q_bang_cancels_and_zz_saves() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    press(&mut app, &["b"]);
    app.script_answers(&["q!"]);
    press(&mut app, &[":"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    assert!(read(&g, "f.txt").contains("<<<<<<<"), "q! must not write");

    let mut app = vim_app(&g);
    press(&mut app, &["b", "]", "c", "b", "Z", "Z"]);
    assert_ne!(app.mode(), &BufferMode::Resolve);
    let body = read(&g, "f.txt");
    assert!(body.contains("MASTER-1") && !body.contains("<<<<<<<"), "{body}");
}

#[test]
fn c_c_v_toggles_back_to_the_ediff_keys() {
    let (_td, g) = two_conflict_repo();
    let mut app = vim_app(&g);
    press(&mut app, &["C-c", "v"]);
    assert!(!app.resolve_position_text().unwrap().contains("VIM"), "{}", app.resolve_position_text().unwrap());
    // Ediff: C-x o 3 and typing inserts text on page C
    press(&mut app, &["C-x", "o", "3", "x"]);
    assert!(app.resolve_c_text().unwrap().starts_with("x<<<<<<<"), "{}", app.resolve_c_text().unwrap());
    // and back: Normal mode, x deletes
    press(&mut app, &["C-c", "v", "0", "x"]);
    assert!(app.resolve_c_text().unwrap().starts_with("<<<<<<<"), "{}", app.resolve_c_text().unwrap());
}

#[test]
fn ediff_keys_are_unchanged_by_default() {
    let (_td, g) = two_conflict_repo();
    let mut app = App::new(g.clone());
    app.press("e").unwrap();
    // C-u is universal-argument again: C-u 2 j jumps to difference 2
    press(&mut app, &["C-u", "2", "j"]);
    assert_eq!(app.resolve_cursor(), Some(1));
    assert!(!app.resolve_position_text().unwrap().contains("VIM"));
}
