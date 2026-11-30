//! The built-in conflict resolution view (an xagit addition): the A/B/both
//! part of Emacs Ediff's three-way merge session.  `e` (ediff dwim) opens it
//! when there are unmerged conflicts; the WHOLE file is shown — unchanged
//! lines as context in both columns, each conflict with its A (ours) and B
//! (theirs) versions side by side.  a/b/d/u decide the whole conflict; `*`
//! refines it so a/b/d decide ONE side-by-side line at a time (Ediff's
//! refine), with n/p moving between lines.  SPC/DEL and arrows scroll the
//! page, C-c C-c writes the file back and stages it, C-c C-k cancels
//! without touching the file.
//!
//! C-x o opens a page chooser: the three-pane frame stays (the A/B columns
//! and the C window, with their titles), but each pane shows only its number
//! (1, 2, 3) instead of file content.  Pressing one of them selects page A,
//! B or C (the merge result) and brings the file contents back with that
//! page in focus; C-g cancels.  A and B get
//! a line cursor to copy lines from (M-m mark, M-w copy); C becomes an
//! editable text buffer (typing, C-y yanks the copied lines) whose text is
//! what C-c C-c writes.

use super::*;
use crate::ui::commit_msg::Message;
use crate::ui::resolve::{Choice, ResolveFile};

mod vim;

/// The page selected from the C-x o chooser: A and B are the two versions,
/// C the merge result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvePage {
    A,
    B,
    C,
}

impl ResolvePage {
    pub fn name(self) -> &'static str {
        match self {
            ResolvePage::A => "A",
            ResolvePage::B => "B",
            ResolvePage::C => "C",
        }
    }
}

/// The state of the conflict resolution view.
#[derive(Debug, Clone)]
pub struct ResolveEdit {
    pub file: ResolveFile,
    /// index of the conflict the cursor is on
    pub cursor: usize,
    /// `*` refine: a/b/d decide the current LINE instead of the conflict
    pub refine: bool,
    /// index of the current side-by-side row inside the current conflict
    pub row: usize,
    /// first display row shown (free vertical scrolling)
    pub top: usize,
    /// C-c was typed
    pub cc: bool,
    /// any decision changed
    pub modified: bool,
    /// the names of the two versions: A (upper, the HEAD side) and B
    /// (lower, the side being merged / picked / rebased)
    pub a_name: String,
    pub b_name: String,
    /// the page selected from the C-x o chooser (None: the plain overview)
    pub page: Option<ResolvePage>,
    /// C-x o is in front: the three panes keep their frame but show only
    /// 1 / 2 / 3 until a page is selected or the chooser is cancelled
    pub chooser: bool,
    /// the display row of the line cursor on page A / B
    pub pcur: usize,
    /// the display row where M-m set the mark on page A / B
    pub mark: Option<usize>,
    /// the editable merge result (C), made when C is first selected
    pub c: Option<Message>,
    /// the lines of C as they were made: C is "edited" when they differ
    pub c_base: Vec<String>,
    /// the lines copied with M-w, yanked into C with C-y
    pub kill: String,
    /// the first line of C shown in the C window (usize::MAX: not placed
    /// yet, the point is put a third of the way down on the next draw)
    pub c_top: usize,
    /// Vim keys (xagit-resolve-vim-keys / XAGIT_VIM_KEYS, C-c v toggles)
    pub vim: bool,
    /// Vim: page C is in Insert mode (else Normal)
    pub vim_insert: bool,
    /// Vim: the prefix typed so far (g, ], [, Z, d, y, c, r, C-w)
    pub vim_pending: String,
    /// Vim: the count typed before a command (0: none)
    pub vim_count: usize,
}

impl ResolveEdit {
    /// Whether C was changed by hand.
    pub fn c_edited(&self) -> bool {
        self.c.as_ref().is_some_and(|m| m.lines != self.c_base)
    }

    /// Make the editable C from the current decisions, with the point on
    /// the current conflict.  Does nothing when C exists.
    fn c_open(&mut self) {
        if self.c.is_some() {
            return;
        }
        let mut lines: Vec<String> = Vec::new();
        let mut row = None;
        for (text, conflict, empty) in self.file.result_lines() {
            if row.is_none() && conflict == Some(self.cursor) {
                row = Some(lines.len());
            }
            if !empty {
                lines.push(text);
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        let mut m = Message::new("", '\0');
        m.row = row.unwrap_or(0).min(lines.len() - 1);
        m.col = 0;
        self.c_base = lines.clone();
        m.lines = lines;
        self.c = Some(m);
        self.c_top = usize::MAX;
    }

    /// The first line of C shown in a window of H rows: the remembered one,
    /// moved only as far as needed to keep the point SCROLLOFF lines away
    /// from the edges (like Vim's 'scrolloff'), so the point no longer sits
    /// on the last row.
    pub fn c_scroll(&self, h: usize) -> usize {
        let Some(m) = self.c.as_ref() else { return 0 };
        let h = h.max(1);
        let so = 2.min(h.saturating_sub(1) / 2);
        let len = m.lines.len();
        let mut top = if self.c_top == usize::MAX { m.row.saturating_sub(h / 3) } else { self.c_top };
        if m.row < top + so {
            top = m.row.saturating_sub(so);
        }
        if m.row + so >= top + h {
            top = m.row + so + 1 - h;
        }
        top.min(len.saturating_sub(h.saturating_sub(so).max(1)))
    }

    /// The bytes C-c C-c writes: the hand-edited C, else the decisions.
    fn bytes(&self) -> Vec<u8> {
        let Some(m) = self.c.as_ref().filter(|_| self.c_edited()) else { return self.file.resolved() };
        let eol = if self.file.original.windows(2).any(|w| w == b"\r\n") { "\r\n" } else { "\n" };
        let mut text = m.lines.join(eol);
        let ends_nl = self.file.original.last().is_none_or(|&b| b == b'\n');
        if ends_nl && !text.is_empty() {
            text.push_str(eol);
        }
        text.into_bytes()
    }

    /// The text of display row DI on the page PAGE (A or B), if it has any.
    fn page_text(&self, di: usize, page: ResolvePage) -> Option<String> {
        use crate::ui::resolve::ViewLine;
        match self.file.view().into_iter().nth(di)? {
            ViewLine::Context(s) => Some(s),
            ViewLine::Pair(_, a, b, _) => if page == ResolvePage::A { a } else { b },
            _ => None,
        }
    }
}

const HELP: &str = "\
Resolve conflicts — Ediff merge-session keys (smerge-ediff / magit-ediff-resolve-rest)

*        refine: toggle LINE-wise decisions (one choice per side-by-side row)
n / p    next / previous difference; with refine, next / previous LINE
j        jump to difference N (with a numeric prefix, e.g. C-u 3 j); else the first
a        copy A (upper, the HEAD side) into the merge result
b        copy B (lower, the side merged / picked / rebased) into the result
+        combine A and B (ediff-combine-diffs; d is an alias)
r        restore the difference: leave its conflict markers (u is an alias)
With refine, a/b/+/r decide the current line only and the gutter between
the columns shows A / B / + / ? for each line. A partly decided conflict
keeps its markers until every line has a decision.
B        keep the base version (diff3 conflicts only; whole conflict)
!        recompute the differences from the file on disk
The rebase / cherry-pick / revert / am sequence stays in the status buffer;
this view shows only the A and B columns and the C merge result.
The bottom window (C) shows the merge result as it will be saved: the
current difference is highlighted, undecided ones still show their markers.

SPC/DEL  page down / up (also C-v / M-v, PgDn / PgUp)
up/down  scroll one line
M-</M->  first / last line of the page

Pages (C-x o): C-x o keeps the three-pane frame (the A/B columns with
their titles and the C window) but each pane shows only its number:
1, 2, 3.  Press 1 for page A, 2 for page B, 3 for page C: the file
contents come back with that page in focus.  C-g (or q) leaves the
chooser without changing the page.  C-x 0 and C-x C-o do not select
pages.
On page A / B a line cursor appears: C-n/C-p (up/down, PgDn/PgUp) move it,
M-m (Alt-m) sets the mark, C-g clears it, M-w (or w) copies the marked
lines (else the line at the cursor) of that page; n/p, a/b/+/r keep
working.  C-SPC and C-m do not set a mark here.  Page C is the merge
result as an editable buffer, opened with the point on the current
difference: type, RET, DEL, C-d, C-k, C-a/C-e/C-b/C-f, C-n/C-p, C-/ undo,
C-y yanks the copied lines.  Whatever C holds is what C-c C-c saves (the
mode line shows the page).  a/b/+/r/B/! after hand edits ask before they
discard them.
q        quit: \"Conflict resolution finished; save FILE?\" (yes saves and,
         when no conflict markers remain, stages the file)
C-c C-c  save without asking; C-c C-k cancel without saving
(on page C, q is typed too: leave with C-c C-c / C-c C-k, or C-x o 1/2)
?        show this help (C-h on page C, where ? is typed)

Not supported in this single view: ## / #h / #f (skip regions),
| (toggle split), $$ (show only conflicts), other window and buffer commands.
Files without text conflict markers need E t (git mergetool).";

impl App {
    /// `e` (magit-ediff-dwim) with conflicts: pick the unmerged file at
    /// point, else the first one, and open the resolution view.  Returns
    /// false when there are no conflicts (the caller shows a text diff).
    pub(super) fn resolve_open(&mut self) -> Result<bool> {
        let unmerged = self.git.unmerged_files();
        if unmerged.is_empty() {
            return Ok(false);
        }
        let file = self
            .current_line()
            .and_then(|l| match &l.kind {
                LineKind::File { path, .. } => unmerged.iter().find(|f| *f == path).cloned(),
                _ => None,
            })
            .or_else(|| unmerged.first().cloned())
            .unwrap();
        self.resolve_open_file(&file)
    }

    /// The resolution view of the unmerged FILE (also `E m` / `E M`).
    pub(super) fn resolve_open_file(&mut self, file: &str) -> Result<bool> {
        let file = file.to_string();
        let abs = self.git.toplevel.join(&file);
        let text = std::fs::read(&abs).map_err(|e| anyhow::anyhow!("Cannot read {file}: {e}"))?;
        let mut parsed = ResolveFile::parse(&file, &text);
        if parsed.regions.is_empty() {
            self.set_echo(&format!("No conflict markers in {file} (use E t for git mergetool)"));
            return Ok(false);
        }
        let (mut a_name, mut b_name) = self.resolve_side_names(&parsed);
        // During a rebase, git writes the onto (target) branch as the upper
        // side of the conflict.  Show the target on the RIGHT, like Ediff's
        // "B = the newer version": swap the columns and their names once.
        if self.git.rebase_in_progress() {
            parsed.swap_sides();
            std::mem::swap(&mut a_name, &mut b_name);
        }
        self.resolve = Some(ResolveEdit {
            file: parsed,
            cursor: 0,
            row: 0,
            refine: false,
            top: 0,
            cc: false,
            modified: false,
            a_name,
            b_name,
            page: None,
            chooser: false,
            pcur: 0,
            mark: None,
            c: None,
            c_base: Vec::new(),
            kill: String::new(),
            c_top: usize::MAX,
            vim: self.options.resolve_vim_keys,
            vim_insert: false,
            vim_pending: String::new(),
            vim_count: 0,
        });
        self.setup_buffer(BufferMode::Resolve, Vec::new());
        self.set_echo(if self.options.resolve_vim_keys {
            "Vim keys: ]c/[c conflict, j/k scroll, a/b/+ choose, C-w h/l/j page, :w save, :q! cancel, ? help"
        } else {
            "Type ? for help (n/p move, a/b/+ choose, * for line-wise, q to finish)"
        });
        Ok(true)
    }

    /// The names of the two sides of the conflicts, from the operation in
    /// progress (the conflict marker labels are the fallback):
    /// rebase: A = the branch rebased onto, B = the branch being rebased;
    /// merge: A = the current branch, B = the merged branch;
    /// cherry-pick / revert: A = the current branch, B = the commit.
    fn resolve_side_names(&self, file: &ResolveFile) -> (String, String) {
        use crate::ui::view::{file_line, shortname};
        let g = &self.git;
        let abbrev = |rev: &str| -> String {
            g.git_string(&["log", "-1", "--no-walk", "--format=%h %s", rev, "--"])
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| g.rev_short(rev))
        };
        let head_branch = || g.current_branch().unwrap_or_else(|| "HEAD".to_string());
        let marker = |upper: bool| {
            file.regions
                .first()
                .map(|r| if upper { r.upper_label.clone() } else { r.lower_label.clone() })
                .filter(|l| !l.is_empty())
                .unwrap_or_else(|| (if upper { "A" } else { "B" }).to_string())
        };
        if g.rebase_in_progress() {
            let dir = if g.gitdir.join("rebase-merge").is_dir() { "rebase-merge" } else { "rebase-apply" };
            let onto = file_line(g, &format!("{dir}/onto")).map(|o| shortname(g, &o)).unwrap_or_else(|| marker(true));
            let branch = file_line(g, &format!("{dir}/head-name"))
                .map(|h| h.strip_prefix("refs/heads/").unwrap_or(&h).to_string())
                .unwrap_or_else(|| "HEAD".to_string());
            let stop = file_line(g, "rebase-merge/stopped-sha")
                .or_else(|| file_line(g, "rebase-apply/original-commit"))
                .or_else(|| file_line(g, "REBASE_HEAD"));
            let b = match stop {
                Some(s) => format!("{branch} ({})", abbrev(&s)),
                None => branch,
            };
            return (onto, b);
        }
        if g.merge_in_progress() {
            let b = file_line(g, "MERGE_HEAD").map(|h| shortname(g, &h)).unwrap_or_else(|| marker(false));
            return (head_branch(), b);
        }
        if g.cherry_in_progress() {
            let b = file_line(g, "CHERRY_PICK_HEAD").map(|h| abbrev(&h)).unwrap_or_else(|| marker(false));
            return (head_branch(), b);
        }
        if g.revert_in_progress() {
            let b = file_line(g, "REVERT_HEAD").map(|h| format!("revert {}", abbrev(&h))).unwrap_or_else(|| marker(false));
            return (head_branch(), b);
        }
        (marker(true), marker(false))
    }

    /// The names of the two sides (tests).
    pub fn resolve_side_names_shown(&self) -> Option<(String, String)> {
        self.resolve.as_ref().map(|e| (e.a_name.clone(), e.b_name.clone()))
    }

    /// The decisions of the conflicts being edited (tests).
    pub fn resolve_choices(&self) -> Option<Vec<Choice>> {
        self.resolve.as_ref().map(|e| e.file.regions.iter().map(|r| r.choice).collect())
    }

    pub fn resolve_cursor(&self) -> Option<usize> {
        self.resolve.as_ref().map(|e| e.cursor)
    }

    /// Whether line-wise decisions are active (tests).
    pub fn resolve_refine(&self) -> Option<bool> {
        self.resolve.as_ref().map(|e| e.refine)
    }

    /// The current side-by-side row inside the current conflict (tests).
    pub fn resolve_row(&self) -> Option<usize> {
        self.resolve.as_ref().map(|e| e.row)
    }

    /// The per-line choices of the current conflict (tests).
    pub fn resolve_line_choices(&self) -> Option<Vec<Choice>> {
        self.resolve.as_ref().map(|e| e.file.regions[e.cursor].line_choices())
    }

    /// The number of side-by-side rows of the current conflict (tests).
    pub fn resolve_line_count(&self) -> Option<usize> {
        self.resolve.as_ref().map(|e| e.file.regions[e.cursor].line_count())
    }

    /// The resolved file bytes without writing (tests).
    pub fn resolve_result(&self) -> Option<String> {
        self.resolve.as_ref().map(|e| String::from_utf8_lossy(&e.file.resolved()).into_owned())
    }

    /// The rendered rows of the resolution view as (text, spans with their
    /// styles) for tests.  W is the simulated terminal width.
    pub fn resolve_view(&self, body: usize, w: usize) -> Vec<(String, Vec<(String, Style)>)> {
        let (rows, _) = self.resolve_rows(body, w);
        rows.into_iter()
            .map(|r| {
                let text = r.plain();
                let spans = r.spans.into_iter().map(|s| (s.text, s.style)).collect();
                (text, spans)
            })
            .collect()
    }

    /// The page selected from the C-x o chooser (tests).
    pub fn resolve_page(&self) -> Option<&'static str> {
        self.resolve.as_ref().and_then(|e| e.page).map(ResolvePage::name)
    }

    /// Whether the C-x o chooser is in front (tests).
    pub fn resolve_chooser(&self) -> Option<bool> {
        self.resolve.as_ref().map(|e| e.chooser)
    }

    /// The text of C, the editable merge result, once it was opened (tests).
    pub fn resolve_c_text(&self) -> Option<String> {
        self.resolve.as_ref().and_then(|e| e.c.as_ref()).map(|m| m.lines.join("\n"))
    }

    /// The point (row, col) in C (tests).
    pub fn resolve_c_point(&self) -> Option<(usize, usize)> {
        self.resolve.as_ref().and_then(|e| e.c.as_ref()).map(|m| (m.row, m.col))
    }

    /// The line cursor on page A / B (tests).
    pub fn resolve_page_cursor(&self) -> Option<usize> {
        self.resolve.as_ref().map(|e| e.pcur)
    }

    /// The row where M-m set the mark on page A / B (tests).
    pub fn resolve_mark(&self) -> Option<usize> {
        self.resolve.as_ref().and_then(|e| e.mark)
    }

    /// The text copied with M-w (tests).
    pub fn resolve_kill(&self) -> Option<String> {
        self.resolve.as_ref().map(|e| e.kill.clone())
    }

    /// The view's current scroll position (tests).
    /// The mode line's position text of the view (with the Vim mode tag).
    pub fn resolve_position_text(&self) -> Option<String> {
        let ed = self.resolve.as_ref()?;
        let n = ed.file.regions.len();
        Some(Self::resolve_position(ed, format!("{}/{}", (ed.cursor + 1).min(n), n)))
    }

    pub fn resolve_top(&self) -> Option<usize> {
        self.resolve.as_ref().map(|e| e.top)
    }

    fn resolve_close(&mut self) -> Option<ResolveEdit> {
        let ed = self.resolve.take();
        if self.mode == BufferMode::Resolve {
            self.kill_buffer();
        }
        ed
    }

    /// Write the merge result back to the file and, like the quit hook of
    /// magit-ediff-resolve-all, stage it when no line starts with
    /// "<<<<<<< " any more.
    fn resolve_finish(&mut self) -> Result<()> {
        let Some(ed) = self.resolve_close() else { return Ok(()) };
        let bytes = ed.bytes();
        let path = ed.file.path.clone();
        let abs = self.git.toplevel.join(&path);
        std::fs::write(&abs, &bytes).map_err(|e| anyhow::anyhow!("Cannot write {path}: {e}"))?;
        let markers = bytes.split(|&b| b == b'\n').any(|l| l.starts_with(b"<<<<<<< "));
        if markers {
            let remaining: usize = if ed.c_edited() {
                bytes.split(|&b| b == b'\n').filter(|l| l.starts_with(b"<<<<<<< ")).count()
            } else {
                ed.file.regions.iter().map(|r| r.unresolved_units()).sum()
            };
            self.set_echo(&format!("Wrote {path}: {remaining} line(s)/conflict(s) still unresolved"));
        } else {
            self.git.stage(&path)?;
            let hint = self.resolve_continue_hint();
            self.set_echo(&format!("Resolved and staged {path} ({hint})"));
        }
        self.refresh();
        Ok(())
    }

    /// The keys that resume the operation whose conflicts were just
    /// resolved. Every operation has its own sequencer suffixes, so the
    /// hint must not be hard-coded to rebase's `r r`.
    fn resolve_continue_hint(&self) -> &'static str {
        if self.git.rebase_in_progress() {
            "r r to continue"
        } else if self.git.revert_in_progress() {
            "V V to continue"
        } else if self.git.cherry_in_progress() {
            "A A to continue"
        } else if self.git.pick_or_revert_in_progress() {
            "A A / V V to continue"
        } else if self.git.am_in_progress() {
            "w w to continue"
        } else if self.git.merge_in_progress() {
            "m m to commit, m a to abort"
        } else {
            "stage or commit when ready"
        }
    }

    /// q (ediff-quit in a merge job started by smerge-ediff /
    /// magit-ediff-resolve-rest): "Conflict resolution finished; save
    /// FILE?" — yes writes the result back, no leaves the file alone.
    fn resolve_quit(&mut self) -> Result<()> {
        let path = self.resolve.as_ref().map(|e| e.file.path.clone()).unwrap_or_default();
        if self.yes_or_no_p(&format!("Conflict resolution finished; save {path}? "))? {
            self.resolve_finish()
        } else {
            self.resolve_close();
            self.set_echo(&format!("{path} not saved"));
            self.refresh();
            Ok(())
        }
    }

    /// ! (ediff-update-diffs): parse the file again from disk.
    fn resolve_reload(&mut self) -> Result<()> {
        let Some(ed) = self.resolve.as_ref() else { return Ok(()) };
        let path = ed.file.path.clone();
        let text = std::fs::read(self.git.toplevel.join(&path)).map_err(|e| anyhow::anyhow!("Cannot read {path}: {e}"))?;
        let mut parsed = ResolveFile::parse(&path, &text);
        if parsed.regions.is_empty() {
            self.set_echo(&format!("No conflict markers left in {path}"));
            return Ok(());
        }
        // keep the rebase column order (target on the right) on a recompute
        if self.git.rebase_in_progress() {
            parsed.swap_sides();
        }
        let n = parsed.regions.len();
        let ed = self.resolve.as_mut().unwrap();
        ed.file = parsed;
        ed.cursor = ed.cursor.min(n - 1);
        ed.row = 0;
        ed.top = Self::resolve_conflict_row(ed, ed.cursor);
        ed.modified = false;
        ed.c = None;
        ed.c_base.clear();
        ed.mark = None;
        ed.pcur = ed.top;
        self.set_echo(&format!("{n} difference(s) recomputed"));
        Ok(())
    }

    /// j (ediff-jump-to-difference): to difference N given as a numeric
    /// prefix argument, else to the first one.
    fn resolve_jump(&mut self) {
        let n = self.prefix_arg.map(|p| p.numeric()).unwrap_or(1);
        let Some(ed) = self.resolve.as_mut() else { return };
        let count = ed.file.regions.len();
        if n < 1 || n as usize > count {
            self.set_echo(&format!("Bad difference number, {n}. Valid numbers are 1 to {count}"));
            return;
        }
        ed.cursor = n as usize - 1;
        ed.top = Self::resolve_conflict_row(ed, ed.cursor);
        ed.pcur = ed.top;
    }

    fn resolve_cancel(&mut self) -> Result<()> {
        let modified = self.resolve.as_ref().is_some_and(|e| e.modified || e.c_edited());
        if modified && !self.confirm_noabort("abort-resolve", "Discard conflict choices")? {
            return Ok(());
        }
        self.resolve_close();
        self.set_echo("Conflict resolution cancelled");
        self.refresh();
        Ok(())
    }

    /// A key in the resolution view. True if handled.  Afterwards the C
    /// window keeps following the point with a margin.
    pub(super) fn resolve_key(&mut self, key: &Key) -> Result<bool> {
        let r = self.resolve_key_1(key);
        let h = self.resolve_c_height().max(1) as usize;
        if let Some(ed) = self.resolve.as_mut() {
            if ed.c.is_some() {
                ed.c_top = ed.c_scroll(h);
            }
            let view = ed.file.view();
            let last = view.len() as isize - 1;
            let mut p = ed.pcur as isize;
            while Self::resolve_pinned_row(&view, p) && p < last {
                p += 1;
            }
            while Self::resolve_pinned_row(&view, p) && p > 0 {
                p -= 1;
            }
            ed.pcur = p.max(0) as usize;
            if let Some(m) = ed.mark {
                let mut q = m as isize;
                while Self::resolve_pinned_row(&view, q) && q < last {
                    q += 1;
                }
                ed.mark = Some(q.max(0) as usize);
            }
        }
        r
    }

    fn resolve_key_1(&mut self, key: &Key) -> Result<bool> {
        if self.mode != BufferMode::Resolve || self.view_text.is_some() || self.resolve.is_none() {
            return Ok(false);
        }
        // C-x o: the chooser is in front until a number is selected or it
        // is cancelled.  It takes precedence over every other key, also
        // over the text keys of page C.
        if self.resolve.as_ref().unwrap().chooser {
            self.resolve_chooser_key(key);
            return Ok(true);
        }
        if self.cx_prefix {
            if !key.ctrl && key.code == "o" {
                self.cx_prefix = false;
                self.resolve.as_mut().unwrap().chooser = true;
                self.set_echo("Select a page: 1 A, 2 B, 3 C (C-g cancels)");
                return Ok(true);
            }
            return Ok(false);
        }
        if key.ctrl && key.code == "x" {
            return Ok(false);
        }
        if std::mem::take(&mut self.resolve.as_mut().unwrap().cc) {
            match (key.ctrl, key.code.as_str()) {
                (true, "c") => self.resolve_finish()?,
                (true, "k") => self.resolve_cancel()?,
                // C-c v: switch between the Vim and the Emacs/Ediff keys
                (false, "v") => self.resolve_toggle_vim(),
                _ => self.set_echo(&format!("C-c {} is undefined", key.label())),
            }
            return Ok(true);
        }
        if key.ctrl && key.code == "c" {
            self.resolve.as_mut().unwrap().cc = true;
            self.set_echo("C-c-");
            return Ok(true);
        }
        // the Vim layer: page C entirely, other pages fall back to the
        // Ediff keys below for what it does not bind (a/b/+/r, n/p, ...)
        if self.resolve.as_ref().unwrap().vim && self.resolve_vim_key(key)? {
            return Ok(true);
        }
        let page = self.resolve.as_ref().unwrap().page;
        if page == Some(ResolvePage::C) {
            return self.resolve_c_key(key);
        }
        let ab = page.is_some();
        // a decision replaces C: ask before dropping hand edits
        if !key.ctrl && matches!(key.code.as_str(), "a" | "b" | "+" | "d" | "B" | "r" | "u" | "!") && !self.resolve_drop_c()? {
            return Ok(true);
        }
        match (key.ctrl, key.code.as_str()) {
            // the line cursor of page A / B
            (true, "n") | (false, "down") if ab => self.resolve_page_move(1),
            (true, "p") | (false, "up") if ab => self.resolve_page_move(-1),
            (false, "pgdn") | (true, "v") if ab => self.resolve_page_move(self.view_body_h()),
            (false, "pgup") | (false, "M-v") if ab => self.resolve_page_move(-self.view_body_h()),
            // M-m (Alt-m) sets the mark on page A / B; C-SPC keeps its
            // usual meaning in the Magit buffers, not in this view.
            (false, "M-m") if ab => {
                let ed = self.resolve.as_mut().unwrap();
                ed.mark = Some(ed.pcur);
                self.set_echo("Mark set");
            }
            (false, "M-w" | "w") if ab => self.resolve_page_copy(),
            (true, "g") if ab && self.resolve.as_ref().unwrap().mark.is_some() => {
                self.resolve.as_mut().unwrap().mark = None;
                self.set_echo("Quit");
            }
            // movement between conflicts (scrolls the new block into view)
            (false, "n") | (true, "n") => self.resolve_move(1),
            (false, "p") | (true, "p") => self.resolve_move(-1),
            // free vertical scrolling of the whole page
            (false, " ") => self.resolve_scroll(self.view_body_h(), true),
            (false, "backspace" | "DEL") => self.resolve_scroll(self.view_body_h(), false),
            (false, "pgdn") | (true, "v") => self.resolve_scroll(self.view_body_h(), true),
            (false, "pgup") | (false, "M-v") => self.resolve_scroll(self.view_body_h(), false),
            (false, "down") => self.resolve_scroll(1, true),
            (false, "up") => self.resolve_scroll(1, false),
            (false, "j") => self.resolve_jump(),
            // * (ediff-toggle-refine): decide one line at a time
            (false, "*") => self.resolve_toggle_refine(),
            // decisions (ediff-merge keys): the current line when refined
            (false, "a") => self.resolve_choose(Choice::A),
            (false, "b") => self.resolve_choose(Choice::B),
            (false, "+" | "d") => self.resolve_choose(Choice::Both),
            (false, "B") => self.resolve_set(Choice::Base),
            (false, "r" | "u") => self.resolve_choose(Choice::Undecided),
            (false, "!") => self.resolve_reload()?,
            (false, "?") | (true, "h") => self.resolve_show_help(),
            (false, "q") => self.resolve_quit()?,
            _ => self.set_echo(&format!("{} is undefined", key.label())),
        }
        Ok(true)
    }

    /// A key while the C-x o chooser is in front: 1 / 2 / 3 select page
    /// A / B / C and bring the three-pane view back.  C-g / q cancel, any
    /// other key leaves the chooser in front with a hint.
    fn resolve_chooser_key(&mut self, key: &Key) {
        let page = match (key.ctrl, key.code.as_str()) {
            (false, "1") => ResolvePage::A,
            (false, "2") => ResolvePage::B,
            (false, "3") => ResolvePage::C,
            (true, "g") | (false, "q" | "esc") => {
                self.resolve.as_mut().unwrap().chooser = false;
                return self.set_echo("Quit");
            }
            _ => return self.set_echo(&format!("{} is undefined (use 1, 2 or 3; C-g cancels)", key.label())),
        };
        if let Some(ed) = self.resolve.as_mut() {
            ed.chooser = false;
        }
        self.resolve_select_page(page);
    }

    /// Bring PAGE to the front (the C-x o chooser, Vim's C-w h/l/j).
    fn resolve_select_page(&mut self, page: ResolvePage) {
        let Some(ed) = self.resolve.as_mut() else { return };
        let first = ed.page.is_none();
        ed.page = Some(page);
        ed.vim_insert = false;
        let msg = match page {
            ResolvePage::C => {
                ed.mark = None;
                ed.c_open();
                if ed.vim {
                    if let Some(m) = ed.c.as_mut() {
                        vim::normal_clamp(m);
                    }
                    "Page C (Normal): i/a/o insert, Esc normal, dd/yy/p, u undo, :w saves, C-w h/l back".to_string()
                } else {
                    "Page C: edit the merge result (C-y yanks copied lines, C-c C-c saves, C-x o 1/2 back)".to_string()
                }
            }
            _ => {
                if first {
                    ed.pcur = Self::resolve_conflict_row(ed, ed.cursor);
                }
                if ed.vim {
                    format!("Page {}: j/k move, V mark, y yank, C-w j edit C", page.name())
                } else {
                    format!("Page {}: C-n/C-p move, M-m mark, M-w copy, C-x o 3 edit C", page.name())
                }
            }
        };
        self.set_echo(&msg);
    }

    /// ? (C-h on page C): the keys of the view, the Vim ones first when on.
    fn resolve_show_help(&mut self) {
        let vim = self.resolve.as_ref().is_some_and(|e| e.vim);
        let text = if vim { format!("{}\n\n{HELP}", vim::VIM_HELP) } else { HELP.to_string() };
        self.view_text = Some(("Resolve conflicts".into(), text));
        self.view_scroll = 0;
    }

    /// Before a decision rebuilds C: hand edits are only dropped after a
    /// yes.  False when the user said no.
    fn resolve_drop_c(&mut self) -> Result<bool> {
        if self.resolve.as_ref().is_some_and(|e| e.c_edited())
            && !self.yes_or_no_p("C has manual edits; discard them? ")?
        {
            self.set_echo("C kept");
            return Ok(false);
        }
        if let Some(ed) = self.resolve.as_mut() {
            ed.c = None;
            ed.c_base.clear();
        }
        Ok(true)
    }

    /// C-n / C-p on page A / B: the line cursor moves by D display rows
    /// and the page scrolls to keep it in view.
    fn resolve_page_move(&mut self, d: isize) {
        let h = self.view_body_h().max(1) as usize;
        let Some(ed) = self.resolve.as_mut() else { return };
        let view = ed.file.view();
        let total = view.len();
        let last = (total as isize - 1).max(0);
        let mut p = (ed.pcur as isize + d).clamp(0, last);
        // the conflict headers and column titles are pinned on top, not
        // in the content: the line cursor steps over them (back the other
        // way at an edge of the file)
        let step = if d >= 0 { 1 } else { -1 };
        let mut guard = 0;
        while Self::resolve_pinned_row(&view, p) && guard < 4 {
            p = if (0..=last).contains(&(p + step)) { p + step } else { p - step };
            guard += 1;
        }
        ed.pcur = p.clamp(0, last) as usize;
        if ed.pcur < ed.top {
            ed.top = ed.pcur;
        } else if ed.pcur >= ed.top + h {
            ed.top = ed.pcur + 1 - h;
        }
    }

    /// Whether display row P is drawn in the pinned rows instead of the
    /// content (a conflict header or the column titles).
    fn resolve_pinned_row(view: &[crate::ui::resolve::ViewLine], p: isize) -> bool {
        use crate::ui::resolve::ViewLine;
        p >= 0 && matches!(view.get(p as usize), Some(ViewLine::Header(_) | ViewLine::Columns))
    }

    /// M-w on page A / B: copy the marked lines (else the line at the
    /// cursor) of that page; C-y yanks them into C.
    fn resolve_page_copy(&mut self) {
        let msg = {
            let Some(ed) = self.resolve.as_mut() else { return };
            let Some(page) = ed.page else { return };
            let (lo, hi) = match ed.mark {
                Some(m) => (m.min(ed.pcur), m.max(ed.pcur)),
                None => (ed.pcur, ed.pcur),
            };
            let lines: Vec<String> = (lo..=hi).filter_map(|di| ed.page_text(di, page)).collect();
            ed.mark = None;
            if lines.is_empty() {
                "Nothing to copy here (a conflict header or a blank row)".to_string()
            } else {
                let n = lines.len();
                ed.kill = format!("{}\n", lines.join("\n"));
                format!("Copied {n} line(s) from page {} (C-x o 3, then C-y yanks into C)", page.name())
            }
        };
        self.set_echo(&msg);
    }

    /// Number of rows of the C window (tests have no terminal: 24 rows).
    fn resolve_c_height(&self) -> isize {
        let (_, h) = crossterm::terminal::size().unwrap_or((80, 24));
        let body = (h as usize).saturating_sub(3).max(1);
        Self::resolve_split(body).1.max(1) as isize
    }

    /// A key on page C: the merge result is an ordinary text buffer.
    fn resolve_c_key(&mut self, key: &Key) -> Result<bool> {
        let h = self.resolve_c_height();
        let mut msg: Option<String> = None;
        let mut help = false;
        let Some(ed) = self.resolve.as_mut() else { return Ok(false) };
        ed.c_open();
        let kill = ed.kill.clone();
        let Some(m) = ed.c.as_mut() else { return Ok(false) };
        match (key.ctrl, key.code.as_str()) {
            (true, "n") | (false, "down") => m.move_line(1),
            (true, "p") | (false, "up") => m.move_line(-1),
            (false, "pgdn") | (true, "v") => m.move_line(h),
            (false, "pgup") | (false, "M-v") => m.move_line(-h),
            (true, "a") | (false, "home") => m.home(),
            (true, "e") | (false, "end") => m.end(),
            (true, "b") | (false, "left") => m.move_col(-1),
            (true, "f") | (false, "right") => m.move_col(1),
            (true, "d") => m.delete_forward(),
            (true, "k") => m.kill_line(),
            (true, "y") => {
                if kill.is_empty() {
                    msg = Some("Nothing copied yet (M-w on page A / B)".into());
                } else {
                    m.insert_text(&kill);
                }
            }
            (true, "/" | "_") => {
                msg = Some(if m.undo() { "Undo" } else { "No further undo information" }.into());
            }
            (true, "g") => msg = Some("Quit".into()),
            (true, "h") => help = true,
            (false, "enter") => m.newline(),
            (false, "backspace" | "DEL") => {
                m.delete_backward();
            }
            (false, "tab") => m.insert('\t'),
            (false, c) if c.chars().count() == 1 => m.insert(c.chars().next().unwrap()),
            _ => msg = Some(format!("{} is undefined", key.label())),
        }
        ed.modified |= ed.c_edited();
        if help {
            self.resolve_show_help();
        }
        if let Some(msg) = msg {
            self.set_echo(&msg);
        }
        Ok(true)
    }

    /// Number of body rows available for scrolling a page.
    fn view_body_h(&self) -> isize {
        let (_, h) = crossterm::terminal::size().unwrap_or((80, 24));
        let body = (h as usize).saturating_sub(3).max(1);
        let top_h = Self::resolve_split(body).0;
        // two rows are pinned: the conflict header and the A/B titles
        top_h.saturating_sub(2).max(1) as isize
    }

    /// Free vertical scroll by DELTA display rows (down when DOWN).
    fn resolve_scroll(&mut self, delta: isize, down: bool) {
        let Some(ed) = self.resolve.as_mut() else { return };
        let total = Self::resolve_display_len(&ed.file) as isize;
        let d = if down { delta } else { -delta };
        ed.top = (ed.top as isize + d).clamp(0, (total - 1).max(0)) as usize;
    }

    /// M-< / M->: scroll the resolve page to its first / last display row.
    /// The A/B line cursor follows; on page C the point of the editable
    /// merge result moves to the first / last line as well.
    pub(super) fn resolve_goto_edge(&mut self, end: bool) {
        let Some(ed) = self.resolve.as_mut() else { return };
        let last = Self::resolve_display_len(&ed.file).saturating_sub(1);
        ed.top = if end { last } else { 0 };
        ed.pcur = if end { last } else { 0 };
        ed.mark = None;
        if ed.page == Some(ResolvePage::C) {
            if let Some(m) = ed.c.as_mut() {
                m.goto_edge(end);
            }
        }
    }

    /// Total number of display rows of the whole view (including context).
    fn resolve_display_len(file: &ResolveFile) -> usize {
        file.view().len()
    }

    /// The display-row index of a conflict's header.
    fn resolve_conflict_row(ed: &ResolveEdit, idx: usize) -> usize {
        ed.file
            .view()
            .iter()
            .position(|l| *l == crate::ui::resolve::ViewLine::Header(idx))
            .unwrap_or(0)
    }

    /// The display-row index of line ROW of conflict IDX.
    fn resolve_line_row(ed: &ResolveEdit, idx: usize, row: usize) -> usize {
        use crate::ui::resolve::ViewLine;
        let mut seen = 0usize;
        for (i, vl) in ed.file.view().iter().enumerate() {
            if let ViewLine::Pair(id, ..) = vl {
                if *id == idx {
                    if seen == row {
                        return i;
                    }
                    seen += 1;
                }
            }
        }
        Self::resolve_conflict_row(ed, idx)
    }

    /// n/p: the next conflict, or the next line when refined.
    fn resolve_move(&mut self, d: isize) {
        if self.resolve.as_ref().is_some_and(|e| e.refine) {
            self.resolve_move_line(d);
            return;
        }
        let Some(ed) = self.resolve.as_mut() else { return };
        let n = ed.file.regions.len() as isize;
        ed.cursor = (ed.cursor as isize + d).clamp(0, n - 1).max(0) as usize;
        let row = Self::resolve_conflict_row(ed, ed.cursor);
        ed.top = row;
        ed.pcur = row;
    }

    /// Move between side-by-side rows, crossing conflict boundaries.
    fn resolve_move_line(&mut self, d: isize) {
        let Some(ed) = self.resolve.as_mut() else { return };
        let count = ed.file.regions.len();
        let mut cur = ed.cursor as isize;
        let mut row = ed.row as isize + d;
        loop {
            let n = ed.file.regions[cur as usize].line_count() as isize;
            if row < 0 {
                if cur > 0 {
                    cur -= 1;
                    row = ed.file.regions[cur as usize].line_count() as isize - 1;
                    continue;
                }
                row = 0;
            } else if row >= n {
                if cur + 1 < count as isize {
                    cur += 1;
                    row = 0;
                    continue;
                }
                row = (n - 1).max(0);
            }
            break;
        }
        ed.cursor = cur as usize;
        ed.row = row.max(0) as usize;
        let (cursor, line) = (ed.cursor, ed.row);
        let top = Self::resolve_line_row(ed, cursor, line);
        ed.top = top;
        ed.pcur = top;
    }

    /// `*`: toggle Ediff's refine (one decision per side-by-side row).
    fn resolve_toggle_refine(&mut self) {
        let refine = {
            let Some(ed) = self.resolve.as_mut() else { return };
            ed.refine = !ed.refine;
            ed.row = 0;
            let (cursor, row) = (ed.cursor, ed.row);
            let top = if ed.refine {
                Self::resolve_line_row(ed, cursor, row)
            } else {
                Self::resolve_conflict_row(ed, cursor)
            };
            ed.top = top;
            ed.refine
        };
        self.set_echo(if refine {
            "Line-wise: a/b/d choose this line (n/p next line, * whole conflict)"
        } else {
            "Whole conflict: a/b/d choose the block (* for line-wise)"
        });
    }

    /// a/b/d/r: the current line when refined, else the whole conflict.
    fn resolve_choose(&mut self, choice: Choice) {
        let refine = self.resolve.as_ref().is_some_and(|e| e.refine);
        if refine {
            self.resolve_set_line(choice);
        } else {
            self.resolve_set(choice);
        }
    }

    /// Decide the current side-by-side row.
    fn resolve_set_line(&mut self, choice: Choice) {
        let msg = {
            let Some(ed) = self.resolve.as_mut() else { return };
            if choice == Choice::Base {
                "Base is a whole-conflict choice".to_string()
            } else {
                let (idx, row) = (ed.cursor, ed.row);
                if ed.file.regions[idx].set_line(row, choice) {
                    ed.modified = true;
                    let text = Self::choice_text(ed, choice);
                    format!("Conflict {} line {}: {text}", idx + 1, row + 1)
                } else {
                    "No line at point".to_string()
                }
            }
        };
        self.set_echo(&msg);
    }

    fn resolve_set(&mut self, choice: Choice) {
        let Some(ed) = self.resolve.as_mut() else { return };
        if choice == Choice::Base && ed.file.regions[ed.cursor].base.is_none() {
            self.set_echo("No base version (not a diff3 conflict)");
            return;
        }
        // like ediff-copy-A/B-to-C and ediff-combine-diffs, point stays on
        // the current difference (n moves on)
        if choice == Choice::Undecided {
            ed.file.regions[ed.cursor].lines.clear();
        }
        ed.file.regions[ed.cursor].choice = choice;
        ed.modified = true;
        let n = ed.cursor + 1;
        let text = Self::choice_text(ed, choice);
        self.set_echo(&format!("Difference {n}: {text}"));
    }

    /// How a decision is shown, with the names of the sides.
    fn choice_text(ed: &ResolveEdit, choice: Choice) -> String {
        match choice {
            Choice::A => format!("A: {}", ed.a_name),
            Choice::B => format!("B: {}", ed.b_name),
            Choice::Both => format!("A+B: {} + {}", ed.a_name, ed.b_name),
            Choice::Base => "base".into(),
            Choice::Undecided => "undecided".into(),
        }
    }

    /// The heights of the A/B window and of the merge-result window (C)
    /// for a body of BODY rows (one row is the C title).
    fn resolve_split(body: usize) -> (usize, usize) {
        if body < 8 {
            return (body, 0);
        }
        let top = (body - 1) * 3 / 5;
        (top, body - 1 - top)
    }

    /// The rows of the resolution view: the WHOLE file is shown.  Ordinary
    /// (non-conflict) lines appear in both columns alike as context; each
    /// conflict is a header, a column-title row, its A/B pairs (diff-highlit
    /// on changed lines) and a blank separator.  The page scrolls freely
    /// via `ed.top`.  W is the terminal width.
    pub(super) fn resolve_rows(&self, body: usize, w: usize) -> (Vec<Row>, String) {
        use crate::ui::resolve::ViewLine;
        let t = &self.theme;
        let Some(ed) = &self.resolve else { return (Vec::new(), String::new()) };
        let col = (w.saturating_sub(3)) / 2; // two columns plus " │ "
        let col = col.max(8);
        let fit = |s: &str| -> String {
            let tw = crate::ui::width::str_width(s);
            if tw <= col {
                format!("{s}{}", " ".repeat(col - tw))
            } else {
                let cut = crate::ui::width::truncate(s, col.saturating_sub(1)).to_string();
                let cw = crate::ui::width::str_width(&cut);
                format!("{cut}…{}", " ".repeat(col.saturating_sub(cw + 1)))
            }
        };
        let columns = |lead: char, a: &str, b: &str, a_style: Style, b_style: Style, sep: String, base: Style| -> Row {
            let mut row = Row::new(base);
            row.push(format!("{lead} "), t.style(Face::Gutter).over(base));
            row.push(fit(a), a_style);
            row.push(sep, t.style(Face::Gutter).over(base));
            row.push(fit(b), b_style);
            row
        };
        // C-x o: the chooser KEEPS the three-pane frame — the A/B columns
        // with their titles and separator, and the C window with its rule —
        // but each pane shows only its number (1 / 2 / 3) instead of file
        // content.  A digit or C-g brings the contents back.
        if ed.chooser {
            // On a short terminal the normal view drops the C window; the
            // chooser still has to show all three numbers, so keep a small
            // C window whenever there is room for its title and one row.
            let (top_h, c_h) = match Self::resolve_split(body) {
                (_, 0) if body >= 4 => (body - 3, 2),
                split => split,
            };
            let focus = ed.page.filter(|p| *p != ResolvePage::C);
            let star = |p: ResolvePage| if focus == Some(p) { "*" } else { "" };
            let key = t.style(Face::PopupKey);
            let heading = t.style(Face::SectionHeading);
            let mut titles = Row::new(heading);
            titles.push(format!("  {}", fit(&format!("A{}: {}", star(ResolvePage::A), ed.a_name))), heading);
            titles.push(" │ ", t.style(Face::Gutter));
            titles.push(fit(&format!("B{}: {}", star(ResolvePage::B), ed.b_name)), heading);
            let mut chooser = vec![titles, columns(' ', "1", "2", key, key, " │ ".to_string(), Style::default())];
            while chooser.len() < top_h {
                chooser.push(Row::text(String::new(), Style::default()));
            }
            if c_h > 0 {
                let on_c = ed.page == Some(ResolvePage::C);
                let label = format!(
                    "  C{}: merge result — {}{} ",
                    if on_c { "*" } else { "" },
                    ed.file.path,
                    if ed.c_edited() { " [edited]" } else { "" }
                );
                let mut title = Row::new(t.style(Face::HunkHeading));
                title.push(label.clone(), t.style(Face::HunkHeading));
                let used = crate::ui::width::str_width(&label);
                title.push(t.glyphs.rule.to_string().repeat(w.saturating_sub(used).max(1)), t.style(Face::Gutter));
                chooser.push(title);
                let mut c = Row::new(Style::default());
                c.push("  ", t.style(Face::Gutter));
                c.push("3", key);
                chooser.push(c);
            }
            let n = ed.file.regions.len();
            return (chooser, Self::resolve_position(ed, format!("{}/{}", (ed.cursor + 1).min(n), n)));
        }
        let mut rows: Vec<Row> = Vec::new();
        let mut pair_row = 0usize;
        // page A / B: the line cursor (point row) and the marked region
        let focus = ed.page.filter(|p| *p != ResolvePage::C);
        let (lo, hi) = match ed.mark {
            Some(m) => (m.min(ed.pcur), m.max(ed.pcur)),
            None => (ed.pcur, ed.pcur),
        };
        let on_row = |di: usize| -> Option<Style> {
            focus?;
            if di == ed.pcur {
                Some(t.style(Face::CursorLine))
            } else if ed.mark.is_some() && di >= lo && di <= hi {
                Some(t.style(Face::Region))
            } else {
                None
            }
        };
        // a style on the highlighted background of the focused page
        let lit = |s: Style, hl: Option<Style>| -> Style {
            match hl {
                Some(b) => Style { bg: b.bg.or(s.bg), ..s.over(b) },
                None => s,
            }
        };
        for (di, vl) in ed.file.view().into_iter().enumerate() {
            let hl = on_row(di);
            let lead = if hl.is_some() && di == ed.pcur { t.glyphs.cursor } else { ' ' };
            let (hl_a, hl_b) = (hl.filter(|_| focus == Some(ResolvePage::A)), hl.filter(|_| focus == Some(ResolvePage::B)));
            match vl {
                ViewLine::Context(s) => {
                    // the same text in both columns; no diff highlight
                    rows.push(columns(
                        lead,
                        &s,
                        &s,
                        lit(t.style(Face::Context), hl_a),
                        lit(t.style(Face::Context), hl_b),
                        " │ ".to_string(),
                        Style::default(),
                    ));
                }
                ViewLine::Header(i) => {
                    pair_row = 0;
                    let current = i == ed.cursor;
                    let head_base = if current { t.style(Face::CursorLine) } else { Style::default() };
                    let on = |f: Face| {
                        let s = t.style(f).over(head_base);
                        Style { bg: head_base.bg.or(s.bg), ..s }
                    };
                    let gutter = if current || lead != ' ' { t.glyphs.cursor } else { ' ' };
                    let mut head = Row::new(head_base);
                    head.push(format!("{gutter} "), on(Face::Gutter));
                    head.push(format!("Conflict {} ", i + 1), on(Face::Label));
                    let r = &ed.file.regions[i];
                    let resolved = r.unresolved_units() == 0;
                    let label = if ed.refine {
                        let n = r.line_count();
                        let done = if r.refined() { n - r.undecided_lines() } else { 0 };
                        format!("[line {}/{} · {}/{} decided]", ed.row + 1, n, done, n)
                    } else {
                        format!("[{}]", Self::choice_text(ed, r.choice))
                    };
                    head.push(label, on(if resolved { Face::Keyword } else { Face::Dim }));
                    rows.push(head);
                }
                ViewLine::Columns => {
                    let mut titles = Row::new(t.style(Face::SectionHeading));
                    // the selected page is starred: "A*: topic"
                    let star = |p: ResolvePage| if focus == Some(p) { "*" } else { "" };
                    titles.push(format!("  {}", fit(&format!("A{}: {}", star(ResolvePage::A), ed.a_name))), t.style(Face::SectionHeading));
                    titles.push(" │ ", t.style(Face::Gutter));
                    titles.push(fit(&format!("B{}: {}", star(ResolvePage::B), ed.b_name)), t.style(Face::SectionHeading));
                    rows.push(titles);
                }
                ViewLine::Pair(idx, a, b, changed) => {
                    let a_text = a.as_deref().unwrap_or("");
                    let b_text = b.as_deref().unwrap_or("");
                    let a_face = if changed && a.is_some() { Face::Added } else if a.is_none() { Face::Dim } else { Face::Context };
                    let b_face = if changed && b.is_some() { Face::Removed } else if b.is_none() { Face::Dim } else { Face::Context };
                    let current = ed.refine && idx == ed.cursor && pair_row == ed.row;
                    let (sep, base, a_style, b_style) = if ed.refine {
                        let c = ed.file.regions[idx].line_choices().get(pair_row).copied().unwrap_or(Choice::Undecided);
                        let ch = match c {
                            Choice::A => 'A',
                            Choice::B => 'B',
                            Choice::Both => '+',
                            Choice::Base => 'b',
                            Choice::Undecided => '?',
                        };
                        let base = if current { t.style(Face::CursorLine) } else { Style::default() };
                        let (a_style, b_style) = if current {
                            (t.style(a_face).over(base), t.style(b_face).over(base))
                        } else {
                            (t.style(a_face), t.style(b_face))
                        };
                        (format!(" {ch} "), base, a_style, b_style)
                    } else {
                        (" │ ".to_string(), Style::default(), t.style(a_face), t.style(b_face))
                    };
                    let (a_style, b_style) = (lit(a_style, hl_a), lit(b_style, hl_b));
                    rows.push(columns(lead, a_text, b_text, a_style, b_style, sep, base));
                    pair_row += 1;
                }
                ViewLine::Blank => rows.push(Row::text(lead.to_string().trim().to_string(), t.style(Face::Gutter))),
            }
        }
        let (top_h, c_h) = Self::resolve_split(body);
        let total = rows.len();
        let top = ed.top.min(total.saturating_sub(1));
        // the "A: … │ B: …" titles are pinned on the first row; the
        // per-conflict title rows are not drawn in the content, so they
        // never show up a second time while the page scrolls
        let view = ed.file.view();
        // two pinned rows: "Conflict N [choice]" of the current conflict
        // and the column titles (one when the window is tiny)
        let pinned = if top_h > 3 { 2 } else if top_h > 1 { 1 } else { 0 };
        let pin = pinned > 0;
        let mut visible: Vec<Row> = Vec::new();
        if pinned == 2 && !ed.file.regions.is_empty() {
            let i = ed.cursor.min(ed.file.regions.len() - 1);
            let head_base = t.style(Face::CursorLine);
            let on = |f: Face| {
                let s = t.style(f).over(head_base);
                Style { bg: head_base.bg.or(s.bg), ..s }
            };
            let mut head = Row::new(head_base);
            head.push(format!("{} ", t.glyphs.cursor), on(Face::Gutter));
            head.push(format!("Conflict {}/{} ", i + 1, ed.file.regions.len()), on(Face::Label));
            let r = &ed.file.regions[i];
            let resolved = r.unresolved_units() == 0;
            let label = if ed.refine {
                let n = r.line_count();
                let done = if r.refined() { n - r.undecided_lines() } else { 0 };
                format!("[line {}/{} · {}/{} decided]", ed.row + 1, n, done, n)
            } else {
                format!("[{}]", Self::choice_text(ed, r.choice))
            };
            head.push(label, on(if resolved { Face::Keyword } else { Face::Dim }));
            visible.push(head);
        }
        if pin {
            let star = |p: ResolvePage| if focus == Some(p) { "*" } else { "" };
            let heading = t.style(Face::SectionHeading);
            let mut titles = Row::new(heading);
            titles.push(format!("  {}", fit(&format!("A{}: {}", star(ResolvePage::A), ed.a_name))), heading);
            titles.push(" │ ", t.style(Face::Gutter));
            titles.push(fit(&format!("B{}: {}", star(ResolvePage::B), ed.b_name)), heading);
            visible.push(titles);
        }
        visible.extend(
            rows.into_iter()
                .enumerate()
                .skip(top)
                .filter(|(i, _)| match view.get(*i) {
                    Some(ViewLine::Columns) => !pin,
                    Some(ViewLine::Header(_)) => pinned < 2,
                    _ => true,
                })
                .map(|(_, r)| r)
                .take(top_h.saturating_sub(visible.len())),
        );
        if c_h > 0 {
            while visible.len() < top_h {
                visible.push(Row::text(String::new(), Style::default()));
            }
            // the C window: the merge result as it would be saved
            let mut title = Row::new(t.style(Face::HunkHeading));
            let on_c = ed.page == Some(ResolvePage::C);
            let label = format!(
                "  C{}: merge result — {}{} ",
                if on_c { "*" } else { "" },
                ed.file.path,
                if ed.c_edited() { " [edited]" } else { "" }
            );
            title.push(label.clone(), t.style(Face::HunkHeading));
            let used = crate::ui::width::str_width(&label);
            title.push(t.glyphs.rule.to_string().repeat(w.saturating_sub(used).max(1)), t.style(Face::Gutter));
            visible.push(title);
            // page C (or hand edits) show the editable buffer with its point
            if let Some(m) = ed.c.as_ref().filter(|_| on_c || ed.c_edited()) {
                let scroll = ed.c_scroll(c_h);
                let room = w.saturating_sub(3);
                for i in scroll..m.lines.len().min(scroll + c_h) {
                    let line = &m.lines[i];
                    let at_point = on_c && i == m.row;
                    let base = if at_point { t.style(Face::CursorLine) } else { Style::default() };
                    let text = t.style(Face::Context).over(base);
                    let mut row = Row::new(base);
                    let gutter = if at_point { t.glyphs.cursor } else { ' ' };
                    row.push(format!("{gutter} "), t.style(Face::Gutter).over(base));
                    match if at_point { super::render::point_parts(line, m.col, room) } else { None } {
                        Some((before, at, after)) => {
                            row.push(before, text).push(at, t.style(Face::Point).over(base)).push(after, text);
                        }
                        None => {
                            row.push(crate::ui::width::truncate(line, room).to_string(), text);
                        }
                    }
                    visible.push(row);
                }
                let n = ed.file.regions.len();
                let pos = if on_c { m.position() } else { format!("{}/{}", (ed.cursor + 1).min(n), n) };
                return (visible, Self::resolve_position(ed, pos));
            }
            let result = ed.file.result_lines();
            // keep the current difference near the top of the C window
            let first = result.iter().position(|(_, c, _)| *c == Some(ed.cursor)).unwrap_or(0);
            let c_top = first.saturating_sub(2).min(result.len().saturating_sub(c_h));
            let cw = w.saturating_sub(2);
            for (text, conflict, empty) in result.into_iter().skip(c_top).take(c_h) {
                let current = conflict == Some(ed.cursor);
                let base = if current { t.style(Face::CursorLine) } else { Style::default() };
                let undecided = conflict.is_some_and(|i| ed.file.regions[i].choice == Choice::Undecided);
                let face = if empty {
                    Face::Dim
                } else if undecided {
                    Face::Conflict
                } else if conflict.is_some() {
                    Face::Keyword
                } else {
                    Face::Context
                };
                let shown = if empty { "(empty)".to_string() } else { text };
                let shown = if crate::ui::width::str_width(&shown) > cw {
                    format!("{}…", crate::ui::width::truncate(&shown, cw.saturating_sub(1)))
                } else {
                    shown
                };
                let mut row = Row::new(base);
                let gutter = if conflict.is_some() { t.glyphs.region } else { ' ' };
                row.push(format!("{gutter} "), t.style(Face::Gutter).over(base));
                row.push(shown, t.style(face).over(base));
                visible.push(row);
            }
        }
        let n = ed.file.regions.len();
        (visible, Self::resolve_position(ed, format!("{}/{}", (ed.cursor + 1).min(n), n)))
    }

    /// The mode line's position: POS, with the selected page in front.
    fn resolve_position(ed: &ResolveEdit, pos: String) -> String {
        let pos = match ed.page {
            Some(p) => format!("{} {pos}", p.name()),
            None => pos,
        };
        if !ed.vim {
            return pos;
        }
        // Vim's showmode / showcmd
        let tag = if ed.page == Some(ResolvePage::C) && ed.vim_insert {
            "-- INSERT --".to_string()
        } else if ed.mark.is_some() {
            "-- VISUAL LINE --".to_string()
        } else if ed.vim_count > 0 || !ed.vim_pending.is_empty() {
            format!("{}{}", if ed.vim_count > 0 { ed.vim_count.to_string() } else { String::new() }, ed.vim_pending)
        } else {
            "VIM".to_string()
        };
        format!("{tag} {pos}")
    }
}
