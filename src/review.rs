//! The diff of one file, to read and comment line by line (`f`, then Enter). The comments go to the agent of its
//! worktree as one prompt, left in its input without Enter: the person reads it before sending.
use crate::{i18n::tr, theme, *};
use ratatui::{
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind},
        execute,
    },
    prelude::*,
    widgets::Paragraph,
};
use std::{collections::BTreeMap, path::Path, process::Command};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Head,
    Hunk,
    Add,
    Del,
    Same,
}

/// A line of the diff, and its number in the file: the new one, or the old one for a removed line.
#[derive(Debug, PartialEq)]
pub struct Row {
    pub kind: Kind,
    pub text: String,
    pub line: Option<u32>,
}

/// A unified diff, line by line. A file without changes is all of it, as context.
pub fn rows(diff: &str) -> Vec<Row> {
    let (mut old, mut new, mut body) = (0, 0, false);
    diff.lines().map(|l| {
        if let Some(h) = l.strip_prefix("@@ ") {
            // "@@ -3,4 +5,6 @@ fn x"
            let start = |sign: char| h.split(' ').find_map(|w| w.strip_prefix(sign)).and_then(|w| w.split(',').next()?.parse().ok()).unwrap_or(1);
            (old, new, body) = (start('-'), start('+'), true);
            return Row { kind: Kind::Hunk, text: l.into(), line: None };
        }
        let (kind, line) = match l.chars().next() {
            _ if !body => (Kind::Head, None),
            Some('+') => { new += 1; (Kind::Add, Some(new - 1)) }
            Some('-') => { old += 1; (Kind::Del, Some(old - 1)) }
            Some(' ') => { (old, new) = (old + 1, new + 1); (Kind::Same, Some(new - 1)) }
            _ => (Kind::Head, None), // "\\ No newline at end of file"
        };
        let text = if matches!(kind, Kind::Head) { l.to_string() } else { l.get(1..).unwrap_or("").to_string() };
        Row { kind, text, line }
    }).collect()
}

/// A file's text, the first 2 MiB of it: a log of gigabytes would hang the dialog.
// ponytail: nothing says the rest is cut; such a file is not read line by line anyway
fn text_of(path: &Path) -> String {
    use std::io::Read;
    let mut b = vec![];
    if let Ok(f) = std::fs::File::open(path) {
        f.take(2 << 20).read_to_end(&mut b).ok();
    }
    String::from_utf8_lossy(&b).into_owned()
}

fn whole(text: &str) -> Vec<Row> {
    text.lines().enumerate().map(|(i, l)| Row { kind: Kind::Same, text: l.into(), line: Some(i as u32 + 1) }).collect()
}

/// What changed in a file against the last commit; a new file is all added. A file that git does not follow, one
/// that it ignores or that is outside the repo (a link in a terminal can name any), is shown as it is.
fn read(dir: &Path, path: &str) -> Vec<Row> {
    let out = |args: &[&str]| Command::new("git").args(args).current_dir(dir).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    let tracked = out(&["ls-files", "--error-unmatch", "--", path]).is_some();
    let new = !tracked && out(&["ls-files", "--others", "--exclude-standard", "--", path]).is_some_and(|l| !l.trim().is_empty());
    let diff = if tracked {
        out(&["diff", "--no-color", "HEAD", "--", path])
    } else if new {
        // exit 1 means "they differ": the text is what matters
        Command::new("git").args(["diff", "--no-color", "--no-index", "--", "/dev/null", path]).current_dir(dir).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string())
    } else {
        None
    }
    .unwrap_or_default();
    if diff.trim().is_empty() {
        return whole(&text_of(&dir.join(path)));
    }
    // the lines of git before the first change say what the title says
    rows(&diff).into_iter().skip_while(|r| r.kind == Kind::Head).collect()
}

/// The comments as one prompt for the agent, in the order of the file.
pub fn prompt(path: &str, rows: &[Row], notes: &BTreeMap<usize, String>) -> String {
    let mut s = (tr().review_intro)(path);
    for (i, note) in notes {
        let Some(r) = rows.get(*i) else { continue };
        let code = r.text.trim();
        let at = match (r.kind, r.line) {
            (Kind::Del, Some(n)) => (tr().review_removed)(n),
            (_, Some(n)) => (tr().review_line)(n),
            _ => String::new(),
        };
        let code = if code.is_empty() { String::new() } else { format!(" `{}`", code.chars().take(80).collect::<String>()) };
        s += &format!("\n- {at}{code}: {note}");
    }
    s
}

/// Which chars of row `i`, of `len`, a selection from `a` to `b` (row, char) covers: [from, to).
fn part(a: (usize, usize), b: (usize, usize), i: usize, len: usize) -> Option<(usize, usize)> {
    let (from, to) = if a <= b { (a, b) } else { (b, a) };
    if i < from.0 || i > to.0 {
        return None;
    }
    let s = if i == from.0 { from.1.min(len) } else { 0 };
    let e = if i == to.0 { (to.1 + 1).min(len) } else { len };
    Some((s, e.max(s)))
}

/// The text of a selection, as the file has it: no line numbers, no signs.
fn clip(rows: &[Row], a: (usize, usize), b: (usize, usize)) -> String {
    let (from, to) = if a <= b { (a, b) } else { (b, a) };
    (from.0..=to.0).filter_map(|i| {
        let chars: Vec<char> = rows.get(i)?.text.chars().collect();
        let (s, e) = part(a, b, i, chars.len())?;
        Some(chars[s..e].iter().collect::<String>())
    }).collect::<Vec<_>>().join("\n")
}

enum Input {
    Key(KeyCode),
    Mouse(MouseEventKind, u16, u16),
    Other,
}

/// The next key press or mouse action. Ctrl-C and Meta keys count as Esc.
fn input() -> Res<Input> {
    Ok(match event::read().map_err(|e| e.to_string())? {
        Event::Key(k) if k.kind == KeyEventKind::Press => {
            Input::Key(if k.modifiers.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) { KeyCode::Esc } else { k.code })
        }
        Event::Mouse(m) => Input::Mouse(m.kind, m.column, m.row),
        _ => Input::Other,
    })
}

/// `orcux dialog diff <dir> <path> [line]`: on that line if it is given, else on the first change.
pub fn show(dir: &Path, path: &str, at: Option<u32>) -> Res<()> {
    let rows = read(dir, path);
    let (fg, muted, add, del, hunk, note, selected) = (
        Color::from_u32(theme::FOAM), Color::from_u32(theme::MUTED), Color::from_u32(theme::KELP), Color::from_u32(theme::CORAL),
        Color::from_u32(theme::CURRENT), Color::from_u32(theme::SIGNAL), Color::from_u32(theme::WAKE),
    );
    let mut sel = at
        .and_then(|n| rows.iter().position(|r| r.line == Some(n) && r.kind != Kind::Del))
        .or_else(|| rows.iter().position(|r| matches!(r.kind, Kind::Add | Kind::Del)))
        .unwrap_or(0);
    let (mut top, mut notes, mut typing) = (0usize, BTreeMap::<usize, String>::new(), None::<String>);
    // what the mouse selects: from where to where, as (row, char of its text); what is on each line of the body now
    let (mut drag, mut dragged, mut copied) = (None::<((usize, usize), (usize, usize))>, false, None::<usize>);
    let mut lay = (Rect::default(), Vec::<Option<usize>>::new());
    tui::dialog(|term| {
        execute!(std::io::stdout(), EnableMouseCapture).ok();
        loop {
            term.draw(|f| {
                let [head, body, foot] = Layout::vertical([Constraint::Length(2), Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
                let count = if notes.is_empty() { String::new() } else { format!("  {}", (tr().review_count)(notes.len())) };
                f.render_widget(Line::from(vec![Span::raw(" "), Span::styled(path.to_string(), Style::new().fg(fg).bold()), Span::styled(count, Style::new().fg(note))]), head);
                // what fits from `top`, a comment under its line; the selected line always in view
                let height = body.height as usize;
                let shown = |top: usize| {
                    let mut out = vec![];
                    for (i, _) in rows.iter().enumerate().skip(top) {
                        out.push((i, false));
                        if notes.contains_key(&i) || (i == sel && typing.is_some()) { out.push((i, true)); }
                        if out.len() >= height { break; }
                    }
                    out.truncate(height);
                    out
                };
                if sel < top { top = sel; }
                while top < sel && !shown(top).iter().any(|(i, n)| *i == sel && (!*n || typing.is_none())) { top += 1; }
                let slots = shown(top);
                lay = (body, slots.iter().map(|(i, n)| (!*n).then_some(*i)).collect());
                let lines: Vec<Line> = slots.into_iter().map(|(i, is_note)| {
                    let r = &rows[i];
                    if is_note {
                        let text = if i == sel && let Some(t) = &typing { format!("{t}▏") } else { notes.get(&i).cloned().unwrap_or_default() };
                        return Line::from(vec![Span::raw("        ✎ "), Span::styled(text, Style::new().fg(note))]);
                    }
                    let (sign, color) = match r.kind {
                        Kind::Add => ("+", add),
                        Kind::Del => ("-", del),
                        Kind::Hunk => ("", hunk),
                        Kind::Head => ("", muted),
                        Kind::Same => (" ", fg),
                    };
                    let num = r.line.map(|n| format!("{n:>6} ")).unwrap_or_else(|| " ".repeat(7));
                    let mark = if notes.contains_key(&i) { "✎" } else { " " };
                    let (text, st) = (&r.text, Style::new().fg(color));
                    let mut l = Line::from(vec![Span::styled(num, Style::new().fg(muted)), Span::styled(mark, Style::new().fg(note))]);
                    match drag.and_then(|(a, b)| part(a, b, i, text.chars().count())) {
                        Some((s, e)) => {
                            let c: Vec<char> = text.chars().collect();
                            l.push_span(Span::styled(format!("{sign}{}", c[..s].iter().collect::<String>()), st));
                            l.push_span(Span::styled(c[s..e].iter().collect::<String>(), st.add_modifier(Modifier::REVERSED)));
                            l.push_span(Span::styled(c[e..].iter().collect::<String>(), st));
                        }
                        None => l.push_span(Span::styled(format!("{sign}{text}"), st)),
                    }
                    if i == sel { l = l.bg(selected); }
                    l
                }).collect();
                f.render_widget(Paragraph::new(lines), body);
                let hint = match (&typing, copied) {
                    (Some(_), _) => tr().review_typing.to_string(),
                    (None, Some(n)) => (tr().review_copied)(n),
                    _ => tr().review_keys.to_string(),
                };
                f.render_widget(Line::from(Span::styled(format!(" {hint}"), Style::new().fg(muted))), foot);
            }).map_err(|e| e.to_string())?;
            let last = rows.len().saturating_sub(1);
            let k = match input()? {
                Input::Key(k) => {
                    copied = None;
                    k
                }
                Input::Mouse(kind, col, row) => {
                    if typing.is_some() {
                        continue;
                    }
                    let (body, slots) = &lay;
                    let height = body.height as usize;
                    // the row and the char under the mouse; above or below the body, its first or last line
                    let at = |col: u16, row: u16| -> Option<(usize, usize)> {
                        let line = ((row.max(body.y) - body.y) as usize).min(slots.len().saturating_sub(1));
                        let i = slots.get(..=line)?.iter().rev().find_map(|s| *s)?;
                        let gutter = if matches!(rows[i].kind, Kind::Hunk | Kind::Head) { 8 } else { 9 }; // number, mark, sign
                        Some((i, (col.saturating_sub(body.x + gutter) as usize).min(rows[i].text.chars().count())))
                    };
                    // the view moves, and the selected line stays in it
                    let mut scroll = |by: isize| {
                        top = top.saturating_add_signed(by).min(last);
                        sel = sel.clamp(top, (top + height.saturating_sub(1)).min(last));
                    };
                    match kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            drag = at(col, row).map(|p| (p, p));
                            dragged = false;
                            if let Some((p, _)) = drag {
                                sel = p.0;
                            }
                        }
                        MouseEventKind::Drag(MouseButton::Left) => {
                            if row <= body.y { scroll(-1) } else if row + 1 >= body.bottom() { scroll(1) }
                            if let (Some((a, _)), Some(p)) = (drag, at(col, row)) {
                                (drag, dragged) = (Some((a, p)), true);
                            }
                        }
                        MouseEventKind::Up(MouseButton::Left) => {
                            if dragged && let Some((a, b)) = drag {
                                let text = clip(&rows, a, b);
                                crate::window::copy(&text);
                                copied = Some(text.lines().count());
                            } else {
                                drag = None;
                            }
                            dragged = false;
                        }
                        MouseEventKind::ScrollDown => scroll(3),
                        MouseEventKind::ScrollUp => scroll(-3),
                        _ => {}
                    }
                    continue;
                }
                Input::Other => continue,
            };
            if let Some(t) = &mut typing {
                match k {
                    KeyCode::Enter => {
                        let t = t.trim().to_string();
                        if t.is_empty() { notes.remove(&sel); } else { notes.insert(sel, t); }
                        typing = None;
                    }
                    KeyCode::Esc => typing = None,
                    KeyCode::Backspace => { t.pop(); }
                    KeyCode::Char(c) => t.push(c),
                    _ => {}
                }
                continue;
            }
            let page = term.size().map(|s| s.height as usize).unwrap_or(20).saturating_sub(4);
            match k {
                KeyCode::Down | KeyCode::Char('j') => sel = (sel + 1).min(last),
                KeyCode::Up | KeyCode::Char('k') => sel = sel.saturating_sub(1),
                KeyCode::PageDown | KeyCode::Char(' ') => sel = (sel + page).min(last),
                KeyCode::PageUp => sel = sel.saturating_sub(page),
                KeyCode::Char('g') => sel = 0,
                KeyCode::Char('G') => sel = last,
                // the next and the previous change
                KeyCode::Char('n') => sel = (sel + 1..rows.len()).find(|i| rows[*i].kind == Kind::Hunk).unwrap_or(sel),
                KeyCode::Char('N') => sel = (0..sel).rev().find(|i| rows[*i].kind == Kind::Hunk).unwrap_or(sel),
                KeyCode::Char('c') | KeyCode::Enter if rows[sel].line.is_some() => typing = Some(notes.get(&sel).cloned().unwrap_or_default()),
                KeyCode::Esc | KeyCode::Char('q') => break,
                _ => {}
            }
        }
        execute!(std::io::stdout(), DisableMouseCapture).ok();
        if notes.is_empty() {
            return Ok(());
        }
        send(term, dir, &prompt(path, &rows, &notes), notes.len())
    })
}

/// Asks, starting on yes (nothing is sent: it is left in the agent's input), and pastes it into the agent of the
/// worktree of that folder.
fn send(term: &mut ratatui::DefaultTerminal, dir: &Path, text: &str, n: usize) -> Res<()> {
    let w = find_at(dir);
    let pane = w.as_ref().and_then(|w| agent_tab(w).map(|p| p.pane));
    let mut yes = true;
    loop {
        let mut lines = vec![Line::from((tr().review_ask)(n, &w.as_ref().map(Wt::id).unwrap_or_default())), Line::from(tr().review_kept).fg(Color::from_u32(theme::MUTED)), Line::default()];
        lines.extend(text.lines().take(12).map(|l| Line::from(l.to_string()).fg(Color::from_u32(theme::FOAM))));
        if pane.is_none() {
            lines = vec![Line::from(tr().review_no_agent).fg(Color::from_u32(theme::CORAL))];
            tui::draw_dialog(term, lines, tr().hint_any)?;
            tui::key()?;
            return Ok(());
        }
        tui::draw_choice(term, lines, yes, "")?;
        match tui::key()?.and_then(|k| tui::chosen(k, &mut yes)) {
            None => {}
            Some(false) => return Ok(()),
            Some(true) => return paste_into(pane.as_deref().unwrap_or_default(), text),
        }
    }
}

/// The worktree whose folder this is.
fn find_at(dir: &Path) -> Option<Wt> {
    let dir = dir.canonicalize().ok()?;
    load().into_iter().find(|w| w.path().canonicalize().is_ok_and(|p| p == dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_git_does_not_follow_is_shown_as_it_is() {
        let base = std::env::temp_dir().join(format!("orcux-review-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        let (repo, elsewhere) = (base.join("repo"), base.join("elsewhere.md"));
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(&elsewhere, "one\ntwo\n").unwrap();
        let sh = |cmd: &str| assert!(Command::new("sh").args(["-c", cmd]).current_dir(&repo).status().unwrap().success(), "{cmd}");
        sh("git init -q && echo tmp/ > .gitignore && mkdir tmp && printf 'a\\nb\\n' > tmp/log.md && printf 'n\\n' > new.md && printf 't\\n' > t.md && git add .gitignore t.md && git -c user.name=t -c user.email=t@t commit -qm i && printf 'u\\n' > t.md");
        let kinds = |p: &str| read(&repo, p).iter().map(|r| r.kind).collect::<Vec<_>>();
        assert_eq!(kinds("tmp/log.md"), [Kind::Same, Kind::Same]); // ignored: as it is
        assert_eq!(kinds(&elsewhere.to_string_lossy()), [Kind::Same, Kind::Same]); // outside the repo
        assert_eq!(kinds("new.md"), [Kind::Hunk, Kind::Add]); // new for git: all added
        assert_eq!(kinds("t.md"), [Kind::Hunk, Kind::Del, Kind::Add]); // changed
        assert_eq!(read(&repo, "tmp/log.md").iter().map(|r| r.line).collect::<Vec<_>>(), [Some(1), Some(2)]);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn a_selection_is_the_text_and_nothing_else() {
        let r = whole("one two\nthree\nfour five");
        assert_eq!(clip(&r, (0, 4), (2, 3)), "two\nthree\nfour");
        assert_eq!(clip(&r, (0, 0), (0, 2)), "one");
        assert_eq!(clip(&r, (2, 3), (0, 4)), "two\nthree\nfour"); // dragged upwards
        assert_eq!(clip(&r, (1, 2), (1, 99)), "ree"); // past the end of the line
        assert_eq!(part((0, 4), (2, 3), 1, 5), Some((0, 5)));
        assert_eq!(part((0, 4), (2, 3), 3, 5), None);
    }

    #[test]
    fn diffs_by_line() {
        let d = "diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -3,3 +3,4 @@ fn x\n same\n-gone\n+new\n+more\n tail\n\\ No newline at end of file";
        let r = rows(d);
        let got: Vec<(Kind, Option<u32>, &str)> = r.iter().map(|r| (r.kind, r.line, r.text.as_str())).collect();
        assert_eq!(got[3..], [(Kind::Hunk, None, "@@ -3,3 +3,4 @@ fn x"), (Kind::Same, Some(3), "same"), (Kind::Del, Some(4), "gone"),
            (Kind::Add, Some(4), "new"), (Kind::Add, Some(5), "more"), (Kind::Same, Some(6), "tail"), (Kind::Head, None, "\\ No newline at end of file")]);
        assert!(r[..3].iter().all(|r| r.kind == Kind::Head));
        let notes = BTreeMap::from([(6, "why two?".to_string()), (5, "keep it".to_string())]);
        let p = prompt("src/x.rs", &r, &notes);
        assert!(p.starts_with(&(tr().review_intro)("src/x.rs")), "{p}");
        assert!(p.contains(&format!("- {} `gone`: keep it", (tr().review_removed)(4))) && p.ends_with(&format!("- {} `new`: why two?", (tr().review_line)(4))), "{p}");
    }
}
