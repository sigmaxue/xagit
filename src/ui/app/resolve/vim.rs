//! Vim keys for the conflict resolution view (`xagit-resolve-vim-keys t`,
//! or `XAGIT_VIM_KEYS=1`, which the Vim/Neovim plugin sets).  `C-c v`
//! switches between these and the Ediff/Emacs keys at run time.
//!
//! The overview and pages A / B get Vim motions (j/k, C-d/C-u, gg/G, ]c/[c,
//! V/y, C-w h/l/j, :w/:q); the keys Vim does not bind there (a/b/+/r, n/p,
//! `*`, q, ?) keep their Ediff meaning.  Page C, the editable merge result,
//! becomes a small modal editor: Normal mode (hjkl w/b/e 0^$ gg/G x dd D dw
//! yy p/P J r ~ u, i/a/I/A/o/O/s/S/C/cw/cc) and Insert mode (Esc leaves).
//! Lines copied on page A / B (y) land in the same register that p puts.

use super::*;

pub(super) const VIM_HELP: &str = "\
Vim keys (xagit-resolve-vim-keys t / XAGIT_VIM_KEYS=1; C-c v switches to the Ediff keys)

Overview and pages A / B
]c / [c       next / previous conflict (with a count: that many)
j / k         scroll one line (on page A / B: move the line cursor)
C-e / C-y     scroll one line;  C-d / C-u half a page;  C-f / C-b a page
gg / G        first / last line;  NG: conflict N
a / b / +     choose A / B / both;  r restores the markers;  * line-wise
V             (page A / B) start / stop marking lines;  y yanks them (or the line)
Esc           clear the mark and a pending count / command
C-w h / l     page A / page B;  C-w j page C (edit the result);  C-w w next page
:w  :wq  :x  ZZ    save the result and close (stages it when no markers remain)
:q            close when nothing changed (else E37);  :q!  :cq  ZQ  cancel unsaved
:N            conflict N (on page C: line N)

Page C (the merge result) is modal; the mode line shows -- INSERT --
Normal  h j k l, w b e, 0 ^ $, gg G, C-d C-u C-f C-b    motions (counts work)
        x X, dd dj dk D d$ d0 dw, yy Y yj yk, p P, J, r{c}, ~, u (undo)
        i a I A o O  s S cc C c$ cw    enter Insert mode
Insert  type, RET, DEL / C-h, C-w (word), C-u (to line start), C-r {any} puts
        the register (the lines yanked on page A / B), Esc back to Normal";

fn class(c: char) -> u8 {
    if c.is_whitespace() {
        0
    } else if c.is_alphanumeric() || c == '_' {
        1
    } else {
        2
    }
}

/// Normal mode: the cursor sits on a character, never past the last one.
pub(super) fn normal_clamp(m: &mut Message) {
    m.row = m.row.min(m.lines.len().saturating_sub(1));
    let n = m.lines[m.row].chars().count();
    m.col = m.col.min(n.saturating_sub(1));
}

fn set_pos(m: &mut Message, row: usize, col: usize) {
    m.row = row.min(m.lines.len().saturating_sub(1));
    m.col = col;
    // resets the undo grouping of typing and clamps to the line
    m.move_col(0);
}

fn first_nonblank(m: &Message, row: usize) -> usize {
    m.lines[row].chars().position(|c| !c.is_whitespace()).unwrap_or(0)
}

/// Every character of the buffer with its position; a newline between
/// two lines is a whitespace character at the end of the first.
fn flat(m: &Message) -> Vec<(usize, usize, char)> {
    let n = m.lines.len();
    let mut v = Vec::new();
    for (r, line) in m.lines.iter().enumerate() {
        let mut len = 0;
        for (c, ch) in line.chars().enumerate() {
            v.push((r, c, ch));
            len = c + 1;
        }
        if r + 1 < n {
            v.push((r, len, '\n'));
        }
    }
    v
}

fn flat_index(f: &[(usize, usize, char)], m: &Message) -> usize {
    f.iter()
        .position(|&(r, c, _)| r > m.row || (r == m.row && c >= m.col))
        .unwrap_or(f.len().saturating_sub(1))
}

/// w / e / b on the flattened buffer.
fn word_motion(m: &mut Message, motion: char) {
    let f = flat(m);
    let n = f.len();
    if n == 0 {
        return;
    }
    let cl = |i: usize| class(f[i].2);
    let idx = flat_index(&f, m);
    let i = match motion {
        'w' => {
            let mut i = idx;
            let start = cl(i);
            if start != 0 {
                while i < n && cl(i) == start {
                    i += 1;
                }
            }
            while i < n && cl(i) == 0 {
                i += 1;
            }
            i.min(n - 1)
        }
        'e' => {
            let mut i = idx + 1;
            while i < n && cl(i) == 0 {
                i += 1;
            }
            if i >= n {
                n - 1
            } else {
                let c0 = cl(i);
                while i + 1 < n && cl(i + 1) == c0 {
                    i += 1;
                }
                i
            }
        }
        _ => {
            if idx == 0 {
                return;
            }
            let mut i = idx - 1;
            while i > 0 && cl(i) == 0 {
                i -= 1;
            }
            let c0 = cl(i);
            while i > 0 && cl(i - 1) == c0 {
                i -= 1;
            }
            i
        }
    };
    let (r, c, _) = f[i];
    set_pos(m, r, c);
    normal_clamp(m);
}

/// Remove the characters FROM..TO (columns) of the line at point.
fn cut_chars(m: &mut Message, from: usize, to: usize) -> String {
    let chars: Vec<char> = m.lines[m.row].chars().collect();
    let to = to.min(chars.len());
    let from = from.min(to);
    let cut: String = chars[from..to].iter().collect();
    m.lines[m.row] = chars[..from].iter().chain(chars[to..].iter()).collect();
    m.col = from;
    cut
}

/// Remove COUNT lines from START (at least one line stays): the register
/// holds them line-wise ("…\n").
fn cut_lines(m: &mut Message, start: usize, count: usize) -> String {
    let start = start.min(m.lines.len() - 1);
    let end = (start + count.max(1)).min(m.lines.len());
    let cut: Vec<String> = m.lines.drain(start..end).collect();
    if m.lines.is_empty() {
        m.lines.push(String::new());
    }
    m.row = start.min(m.lines.len() - 1);
    m.col = first_nonblank(m, m.row);
    format!("{}\n", cut.join("\n"))
}

/// p / P: a register ending in a newline is put as whole lines below /
/// above the line at point, else as characters after / before the cursor.
fn put(m: &mut Message, reg: &str, after: bool) {
    if let Some(body) = reg.strip_suffix('\n') {
        m.checkpoint();
        let at = if after { m.row + 1 } else { m.row };
        for (k, l) in body.split('\n').enumerate() {
            m.lines.insert(at + k, l.to_string());
        }
        m.row = at;
        m.col = first_nonblank(m, at);
        m.move_col(0);
    } else {
        if after && !m.lines[m.row].is_empty() {
            m.col += 1;
        }
        m.insert_text(reg);
        m.move_col(-1);
    }
}

impl App {
    /// C-c v: switch between the Vim keys and the Ediff/Emacs keys.
    pub(in crate::ui::app) fn resolve_toggle_vim(&mut self) {
        let Some(ed) = self.resolve.as_mut() else { return };
        ed.vim = !ed.vim;
        ed.vim_insert = false;
        ed.vim_pending.clear();
        ed.vim_count = 0;
        if ed.vim && ed.page == Some(ResolvePage::C) {
            if let Some(m) = ed.c.as_mut() {
                normal_clamp(m);
            }
        }
        let on = ed.vim;
        self.set_echo(if on {
            "Vim keys on (]c/[c conflict, C-w h/l/j page, :w save; C-c v for the Ediff keys)"
        } else {
            "Ediff keys on (n/p conflict, C-x o page, C-c C-c save; C-c v for the Vim keys)"
        });
    }

    /// Whether C-u is Vim's half-page-up here rather than universal-argument.
    pub(in crate::ui::app) fn resolve_vim_active(&self) -> bool {
        self.mode == BufferMode::Resolve
            && self.view_text.is_none()
            && self.stack.is_empty()
            && !self.cc_prefix
            && !self.cx_prefix
            && self.resolve.as_ref().is_some_and(|e| e.vim && !e.chooser && !e.cc)
    }

    /// A key with the Vim keys on.  True if handled; false lets the Ediff
    /// keys take it (never on page C, which is all Vim).
    pub(in crate::ui::app) fn resolve_vim_key(&mut self, key: &Key) -> Result<bool> {
        let page = self.resolve.as_ref().unwrap().page;
        if page == Some(ResolvePage::C) {
            if self.resolve.as_ref().unwrap().vim_insert {
                self.resolve_vim_insert(key);
            } else {
                self.resolve_vim_c_normal(key)?;
            }
            return Ok(true);
        }
        self.resolve_vim_overview(key)
    }

    fn vim_take(&mut self) -> (String, usize) {
        let ed = self.resolve.as_mut().unwrap();
        (std::mem::take(&mut ed.vim_pending), std::mem::take(&mut ed.vim_count))
    }

    /// A digit of a count, or a key completing a prefix.  Returns true when
    /// the key only extended the count / started a prefix.
    fn vim_count_or_prefix(&mut self, key: &Key, prefixes: &[&str]) -> bool {
        let ed = self.resolve.as_mut().unwrap();
        if !key.ctrl && ed.vim_pending.is_empty() {
            if let [d @ b'0'..=b'9'] = key.code.as_bytes() {
                if *d != b'0' || ed.vim_count > 0 {
                    ed.vim_count = (ed.vim_count * 10 + usize::from(d - b'0')).min(99_999);
                    return true;
                }
            }
        }
        let label = if key.ctrl { format!("C-{}", key.code) } else { key.code.clone() };
        if ed.vim_pending.is_empty() && prefixes.contains(&label.as_str()) {
            ed.vim_pending = label;
            return true;
        }
        false
    }

    /// The pages: C-w h / k → A, l → B, j → C, w → the next one.
    fn vim_window(&mut self, k: &str) {
        let cur = self.resolve.as_ref().and_then(|e| e.page);
        let page = match k {
            "h" | "k" | "C-h" | "C-k" => ResolvePage::A,
            "l" | "C-l" => ResolvePage::B,
            "j" | "C-j" => ResolvePage::C,
            "w" | "C-w" => match cur {
                None | Some(ResolvePage::C) => ResolvePage::A,
                Some(ResolvePage::A) => ResolvePage::B,
                Some(ResolvePage::B) => ResolvePage::C,
            },
            _ => return self.set_echo(&format!("C-w {k} is undefined (h/l/j/k/w)")),
        };
        self.resolve_select_page(page);
    }

    /// `:` — a command line like Vim's.
    fn vim_ex(&mut self) -> Result<()> {
        let Some(cmd) = self.read_line_hist(":", None, Hist::Minibuffer, None)? else {
            return Ok(());
        };
        let cmd = cmd.trim();
        let modified = self.resolve.as_ref().is_some_and(|e| e.modified || e.c_edited());
        match cmd {
            "" => {}
            "w" | "w!" | "wq" | "wq!" | "x" | "x!" | "up" | "update" => self.resolve_finish()?,
            "q" | "quit" if modified => {
                self.set_echo("E37: No write since last change (add ! to override)");
            }
            "q" | "quit" | "q!" | "quit!" | "cq" | "cq!" | "qa!" => {
                let path = self.resolve.as_ref().map(|e| e.file.path.clone()).unwrap_or_default();
                self.resolve_close();
                self.set_echo(&format!("{path} not saved"));
                self.refresh();
            }
            "h" | "help" => self.resolve_show_help(),
            n if n.parse::<usize>().is_ok() => {
                let n = n.parse::<usize>().unwrap();
                let on_c = self.resolve.as_ref().is_some_and(|e| e.page == Some(ResolvePage::C));
                if on_c {
                    let ed = self.resolve.as_mut().unwrap();
                    if let Some(m) = ed.c.as_mut() {
                        let row = n.saturating_sub(1);
                        set_pos(m, row, 0);
                        let col = first_nonblank(m, m.row);
                        set_pos(m, m.row, col);
                        normal_clamp(m);
                    }
                } else {
                    self.vim_goto_conflict(n);
                }
            }
            other => self.set_echo(&format!("E492: Not an editor command: {other}")),
        }
        Ok(())
    }

    fn vim_goto_conflict(&mut self, n: usize) {
        let Some(ed) = self.resolve.as_mut() else { return };
        let count = ed.file.regions.len();
        if n < 1 || n > count {
            self.set_echo(&format!("Bad difference number, {n}. Valid numbers are 1 to {count}"));
            return;
        }
        ed.cursor = n - 1;
        ed.row = 0;
        ed.top = Self::resolve_conflict_row(ed, ed.cursor);
        ed.pcur = ed.top;
    }

    /// The overview and pages A / B.
    fn resolve_vim_overview(&mut self, key: &Key) -> Result<bool> {
        if self.vim_count_or_prefix(key, &["g", "]", "[", "Z", "C-w"]) {
            return Ok(true);
        }
        let (pending, count) = self.vim_take();
        let n = count.max(1) as isize;
        let ab = self.resolve.as_ref().unwrap().page.is_some();
        let h = self.view_body_h().max(1);
        let k = if key.ctrl { format!("C-{}", key.code) } else { key.code.clone() };
        match (pending.as_str(), k.as_str()) {
            ("g", "g") => {
                self.resolve_goto_edge(false);
                if count > 0 {
                    self.vim_goto_conflict(count);
                }
            }
            ("]", "c") => self.resolve_move(n),
            ("[", "c") => self.resolve_move(-n),
            ("Z", "Z") => self.resolve_finish()?,
            ("Z", "Q") => {
                let path = self.resolve.as_ref().map(|e| e.file.path.clone()).unwrap_or_default();
                self.resolve_close();
                self.set_echo(&format!("{path} not saved"));
                self.refresh();
            }
            ("C-w", w) => self.vim_window(w),
            (p, _) if !p.is_empty() => self.set_echo(&format!("{p} {} is undefined", key.label())),
            ("", "G") if count > 0 => self.vim_goto_conflict(count),
            ("", "G") => self.resolve_goto_edge(true),
            ("", "j" | "down") if ab => self.resolve_page_move(n),
            ("", "k" | "up") if ab => self.resolve_page_move(-n),
            ("", "j" | "down" | "C-e") => self.resolve_scroll(n, true),
            ("", "k" | "up" | "C-y") => self.resolve_scroll(n, false),
            ("", "C-d") if ab => self.resolve_page_move(h / 2),
            ("", "C-u") if ab => self.resolve_page_move(-(h / 2)),
            ("", "C-f") if ab => self.resolve_page_move(h),
            ("", "C-b") if ab => self.resolve_page_move(-h),
            ("", "C-d") => self.resolve_scroll(h / 2, true),
            ("", "C-u") => self.resolve_scroll(h / 2, false),
            ("", "C-f") => self.resolve_scroll(h, true),
            ("", "C-b") => self.resolve_scroll(h, false),
            ("", "V" | "v") if ab => {
                let ed = self.resolve.as_mut().unwrap();
                if ed.mark.take().is_none() {
                    ed.mark = Some(ed.pcur);
                    self.set_echo("-- VISUAL LINE -- (j/k extend, y yank, Esc cancel)");
                } else {
                    self.set_echo("");
                }
            }
            ("", "y" | "Y") if ab => self.resolve_page_copy(),
            ("", "esc") => {
                self.resolve.as_mut().unwrap().mark = None;
                self.set_echo("");
            }
            ("", ":") => self.vim_ex()?,
            // everything else: the Ediff keys (a/b/+/r/B/!, n/p, *, q, ?)
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Page C in Insert mode.
    fn resolve_vim_insert(&mut self, key: &Key) {
        let ed = self.resolve.as_mut().unwrap();
        ed.c_open();
        let reg = ed.kill.clone();
        let pending = std::mem::take(&mut ed.vim_pending);
        let Some(m) = ed.c.as_mut() else { return };
        let mut msg = None;
        if pending == "C-r" {
            if reg.is_empty() {
                msg = Some("Nothing yanked yet (y on page A / B, yy on C)".to_string());
            } else {
                m.insert_text(&reg);
            }
        } else {
            match (key.ctrl, key.code.as_str()) {
                (false, "esc") | (true, "[") => {
                    ed.vim_insert = false;
                    m.move_col(-1);
                    normal_clamp(m);
                }
                (false, "enter") | (true, "j" | "m") => m.newline(),
                (false, "backspace" | "DEL") | (true, "h") => {
                    m.delete_backward();
                }
                (false, "tab") | (true, "i") => m.insert('\t'),
                (true, "w") => {
                    let chars: Vec<char> = m.lines[m.row].chars().collect();
                    let mut from = m.col.min(chars.len());
                    while from > 0 && chars[from - 1].is_whitespace() {
                        from -= 1;
                    }
                    if from > 0 {
                        let c0 = class(chars[from - 1]);
                        while from > 0 && class(chars[from - 1]) == c0 {
                            from -= 1;
                        }
                    }
                    if from < m.col {
                        m.checkpoint();
                        let to = m.col;
                        cut_chars(m, from, to);
                    } else {
                        m.delete_backward();
                    }
                }
                (true, "u") => {
                    if m.col > 0 {
                        m.checkpoint();
                        let to = m.col;
                        cut_chars(m, 0, to);
                    }
                }
                (true, "r") => ed.vim_pending = "C-r".into(),
                (false, "left") => m.move_col(-1),
                (false, "right") => m.move_col(1),
                (false, "up") => m.move_line(-1),
                (false, "down") => m.move_line(1),
                (false, "home") => m.home(),
                (false, "end") => m.end(),
                (false, c) if c.chars().count() == 1 => m.insert(c.chars().next().unwrap()),
                _ => msg = Some(format!("{} is undefined in Insert mode (Esc for Normal)", key.label())),
            }
        }
        ed.modified |= ed.c_edited();
        if let Some(msg) = msg {
            self.set_echo(&msg);
        }
    }

    /// Page C in Normal mode.
    fn resolve_vim_c_normal(&mut self, key: &Key) -> Result<()> {
        if self.vim_count_or_prefix(key, &["g", "d", "y", "c", "r", "Z", "C-w"]) {
            return Ok(());
        }
        let (pending, count) = self.vim_take();
        let n = count.max(1);
        let k = if key.ctrl { format!("C-{}", key.code) } else { key.code.clone() };
        // the keys that leave the buffer alone
        match (pending.as_str(), k.as_str()) {
            ("C-w", w) => {
                self.vim_window(w);
                return Ok(());
            }
            ("Z", "Z") => return self.resolve_finish(),
            ("Z", "Q") => {
                let path = self.resolve.as_ref().map(|e| e.file.path.clone()).unwrap_or_default();
                self.resolve_close();
                self.set_echo(&format!("{path} not saved"));
                self.refresh();
                return Ok(());
            }
            ("", ":") => return self.vim_ex(),
            ("", "?") | ("", "C-h") => {
                self.resolve_show_help();
                return Ok(());
            }
            _ => {}
        }
        let h = self.resolve_c_height().max(1);
        let ed = self.resolve.as_mut().unwrap();
        ed.c_open();
        let reg = ed.kill.clone();
        let Some(m) = ed.c.as_mut() else { return Ok(()) };
        let mut msg: Option<String> = None;
        let mut new_reg: Option<String> = None;
        let mut insert = false;
        let len = |m: &Message| m.lines[m.row].chars().count();
        match (pending.as_str(), k.as_str()) {
            ("r", c) if c.chars().count() == 1 && !key.ctrl => {
                if len(m) > 0 {
                    m.checkpoint();
                    let ch = c.chars().next().unwrap();
                    let mut chars: Vec<char> = m.lines[m.row].chars().collect();
                    let end = (m.col + n).min(chars.len());
                    for x in &mut chars[m.col..end] {
                        *x = ch;
                    }
                    m.lines[m.row] = chars.into_iter().collect();
                    m.col = end - 1;
                }
            }
            ("g", "g") => {
                let row = if count > 0 { count - 1 } else { 0 };
                set_pos(m, row, 0);
                let col = first_nonblank(m, m.row);
                set_pos(m, m.row, col);
            }
            ("d", "d") => {
                m.checkpoint();
                new_reg = Some(cut_lines(m, m.row, n));
            }
            ("d", "j" | "down") => {
                m.checkpoint();
                new_reg = Some(cut_lines(m, m.row, n + 1));
            }
            ("d", "k" | "up") => {
                m.checkpoint();
                let start = m.row.saturating_sub(n);
                let cnt = m.row - start + 1;
                new_reg = Some(cut_lines(m, start, cnt));
            }
            ("d", "$") | ("", "D") => {
                m.checkpoint();
                let (from, to) = (m.col, len(m));
                new_reg = Some(cut_chars(m, from, to));
            }
            ("d", "0") => {
                m.checkpoint();
                let to = m.col;
                new_reg = Some(cut_chars(m, 0, to));
            }
            ("d", "w") => {
                m.checkpoint();
                let (row, from) = (m.row, m.col);
                for _ in 0..n {
                    word_motion(m, 'w');
                }
                let to = if m.row != row || (m.col == from) { usize::MAX } else { m.col };
                m.row = row;
                m.col = from;
                new_reg = Some(cut_chars(m, from, to));
            }
            ("y", "y") | ("", "Y") => {
                let end = (m.row + n).min(m.lines.len());
                new_reg = Some(format!("{}\n", m.lines[m.row..end].join("\n")));
                msg = Some(format!("{} line(s) yanked", end - m.row));
            }
            ("y", "j" | "down") => {
                let end = (m.row + n + 1).min(m.lines.len());
                new_reg = Some(format!("{}\n", m.lines[m.row..end].join("\n")));
                msg = Some(format!("{} line(s) yanked", end - m.row));
            }
            ("y", "k" | "up") => {
                let start = m.row.saturating_sub(n);
                new_reg = Some(format!("{}\n", m.lines[start..=m.row].join("\n")));
                msg = Some(format!("{} line(s) yanked", m.row + 1 - start));
                set_pos(m, start, m.col);
            }
            ("c", "c") | ("", "S") => {
                m.checkpoint();
                let to = len(m);
                new_reg = Some(cut_chars(m, 0, to));
                insert = true;
            }
            ("c", "$") | ("", "C") => {
                m.checkpoint();
                let (from, to) = (m.col, len(m));
                new_reg = Some(cut_chars(m, from, to));
                insert = true;
            }
            ("c", "w" | "e") => {
                m.checkpoint();
                let chars: Vec<char> = m.lines[m.row].chars().collect();
                let mut to = m.col;
                for _ in 0..n {
                    if to < chars.len() {
                        let c0 = class(chars[to]);
                        while to < chars.len() && class(chars[to]) == c0 {
                            to += 1;
                        }
                    }
                }
                let from = m.col;
                new_reg = Some(cut_chars(m, from, to));
                insert = true;
            }
            (p, _) if !p.is_empty() => msg = Some(format!("{p} {} is undefined", key.label())),
            // motions
            ("", "h" | "left" | "backspace" | "DEL") => {
                m.move_col(-(n as isize));
            }
            ("", "l" | "right" | " ") => {
                m.move_col(n as isize);
            }
            ("", "j" | "down" | "C-n" | "+" | "enter" | "C-j" | "C-m") => {
                m.move_line(n as isize);
                if matches!(k.as_str(), "+" | "enter" | "C-j" | "C-m") {
                    let col = first_nonblank(m, m.row);
                    set_pos(m, m.row, col);
                }
            }
            ("", "k" | "up" | "C-p" | "-") => {
                m.move_line(-(n as isize));
                if k == "-" {
                    let col = first_nonblank(m, m.row);
                    set_pos(m, m.row, col);
                }
            }
            ("", "0" | "home") => m.home(),
            ("", "^") => {
                let col = first_nonblank(m, m.row);
                set_pos(m, m.row, col);
            }
            ("", "$" | "end") => m.end(),
            ("", "w" | "b" | "e") => {
                let c = k.chars().next().unwrap();
                for _ in 0..n {
                    word_motion(m, c);
                }
            }
            ("", "G") => {
                let row = if count > 0 { count - 1 } else { m.lines.len() - 1 };
                set_pos(m, row, 0);
                let col = first_nonblank(m, m.row);
                set_pos(m, m.row, col);
            }
            ("", "C-d") => m.move_line(h / 2),
            ("", "C-u") => m.move_line(-(h / 2)),
            ("", "C-f") => m.move_line(h),
            ("", "C-b") => m.move_line(-h),
            // edits
            ("", "x") => {
                if len(m) > 0 {
                    m.checkpoint();
                    let from = m.col;
                    new_reg = Some(cut_chars(m, from, from + n));
                }
            }
            ("", "X") => {
                if m.col > 0 {
                    m.checkpoint();
                    let to = m.col;
                    new_reg = Some(cut_chars(m, to.saturating_sub(n), to));
                }
            }
            ("", "p") | ("", "P") => {
                if reg.is_empty() {
                    msg = Some("Nothing yanked yet (y on page A / B, yy on C)".into());
                } else {
                    for _ in 0..n {
                        put(m, &reg, k == "p");
                    }
                }
            }
            ("", "J") => {
                for _ in 0..n.max(1) {
                    if m.row + 1 < m.lines.len() {
                        m.checkpoint();
                        let next = m.lines.remove(m.row + 1);
                        let next = next.trim_start();
                        let cur = m.lines[m.row].trim_end().to_string();
                        let at = cur.chars().count();
                        m.lines[m.row] = if next.is_empty() || cur.is_empty() {
                            format!("{cur}{next}")
                        } else {
                            format!("{cur} {next}")
                        };
                        m.col = at;
                    }
                }
            }
            ("", "~") => {
                if len(m) > 0 {
                    m.checkpoint();
                    let mut chars: Vec<char> = m.lines[m.row].chars().collect();
                    let end = (m.col + n).min(chars.len());
                    for x in &mut chars[m.col..end] {
                        *x = if x.is_uppercase() { x.to_lowercase().next().unwrap_or(*x) } else { x.to_uppercase().next().unwrap_or(*x) };
                    }
                    m.lines[m.row] = chars.into_iter().collect();
                    m.col = end;
                }
            }
            ("", "u") => {
                let mut undone = false;
                for _ in 0..n {
                    undone |= m.undo();
                }
                msg = Some(if undone { "Undo" } else { "Already at oldest change" }.into());
            }
            ("", "C-r") => msg = Some("Redo is not supported (u undoes)".into()),
            // Insert mode
            ("", "i") => insert = true,
            ("", "a") => {
                if len(m) > 0 {
                    m.col += 1;
                }
                insert = true;
            }
            ("", "I") => {
                let col = first_nonblank(m, m.row);
                set_pos(m, m.row, col);
                insert = true;
            }
            ("", "A") => {
                m.end();
                insert = true;
            }
            ("", "o") => {
                m.end();
                m.newline();
                insert = true;
            }
            ("", "O") => {
                m.home();
                m.newline();
                m.move_line(-1);
                insert = true;
            }
            ("", "s") => {
                m.checkpoint();
                if len(m) > 0 {
                    let from = m.col;
                    new_reg = Some(cut_chars(m, from, from + n));
                }
                insert = true;
            }
            ("", "esc") => msg = Some(String::new()),
            ("", "C-g") => msg = Some(format!("line {} of {} (C-c C-c or :w saves)", m.row + 1, m.lines.len())),
            _ => msg = Some(format!("{} is undefined in Normal mode", key.label())),
        }
        if insert {
            ed.vim_insert = true;
        } else {
            normal_clamp(m);
        }
        if let Some(r) = new_reg.filter(|r| !r.is_empty()) {
            ed.kill = r;
        }
        ed.modified |= ed.c_edited();
        if let Some(msg) = msg {
            self.set_echo(&msg);
        }
        Ok(())
    }
}
