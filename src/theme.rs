//! Design system "orcux". Each status color has one meaning and always goes with its glyph and a word.
//! Surfaces are soft fills and gaps, not lines: the only outlines are the rounded dialogs.

use crate::*;
use std::sync::OnceLock;

pub const ABYSS: u32 = 0x0f1114; // ink on badges; the ground of the sidebar, gaps and status bar is the terminal's own
pub const HULL: u32 = 0x181b20; // cards: terminal, PR rail, dialogs
pub const WAKE: u32 = 0x2a2f36; // selection, the pending half of a progress bar
pub const LINE: u32 = 0x4a525c; // tree branches, dialog outlines
pub const FOAM: u32 = 0xe8eaed; // text
pub const MUTED: u32 = 0x9aa1a9; // secondary text
pub const CURRENT: u32 = 0x8ab8f5; // working
pub const SIGNAL: u32 = 0xe0b060; // waiting for the user
pub const CORAL: u32 = 0xf08a78; // failed
pub const KELP: u32 = 0xa3d39c; // done
pub const DEEP: u32 = 0x24528c; // start of the logo's gradient: no meaning
/// Repo badges: only identity, no meaning.
pub const BADGES: [u32; 4] = [0x7f9cc4, 0x84ad8d, 0xa59bd0, 0x78b3b5];

/// Colors that `orcux color` gives to the repos of a folder: only identity too, so none is like one with a meaning.
/// With each one, the badge that looks like it (0: none does).
pub const ACCENTS: [(&str, u32, u32); 3] = [("violet", 0xb78af7, BADGES[2]), ("teal", 0x4fc3c0, BADGES[3]), ("pink", 0xe58fc4, 0)];

pub fn accents() -> String {
    ACCENTS.map(|a| a.0).join(", ")
}

/// The folders with a color (`colors` in the state: the color, a tab and the folder).
#[derive(Default)]
pub struct Colors(Vec<(PathBuf, (&'static str, u32, u32))>);

impl Colors {
    pub fn read() -> Colors {
        Colors::parse(&fs::read_to_string(state_dir().join("colors")).unwrap_or_default())
    }

    fn parse(text: &str) -> Colors {
        let line = |l: &str| l.split_once('\t').and_then(|(c, dir)| Some((PathBuf::from(dir), ACCENTS.into_iter().find(|a| a.0 == c)?)));
        Colors(text.lines().filter_map(line).collect())
    }

    /// The color of a repo: that of the closest folder around it.
    fn of(&self, repo: &Path) -> Option<u32> {
        self.0.iter().filter(|c| repo.starts_with(&c.0)).max_by_key(|c| c.0.components().count()).map(|c| c.1.1)
    }

    /// The color of the frame and the bar of its worktrees.
    pub fn accent(&self, repo: &Path) -> u32 {
        self.of(repo).unwrap_or(CURRENT)
    }

    /// The color of its badge. Without a color of its own, one by its name that is not like those in use.
    pub fn badge(&self, repo: &Path, hash: usize) -> u32 {
        let own = BADGES[hash % BADGES.len()];
        self.of(repo).unwrap_or(if self.0.iter().any(|c| c.1.2 == own) { BADGES[hash / BADGES.len() % 2] } else { own })
    }

    /// Each folder, its color and how many of these repos are in it.
    pub fn list(&self, repos: &[PathBuf]) -> Vec<(&Path, &'static str, usize)> {
        self.0.iter().map(|(dir, c)| (dir.as_path(), c.0, repos.iter().filter(|r| r.starts_with(dir)).count())).collect()
    }
}

/// Gives a color to the repos of a folder (or to one repo), or takes it away with `none`.
pub fn set_color(dir: &str, which: &str) -> Res<PathBuf> {
    if which != "none" && !ACCENTS.iter().any(|a| a.0 == which) {
        return Err((tr().color_bad)(which, &accents()));
    }
    let path = expand(dir);
    // as git names the repos: whole and without links. One that is gone can still lose its color
    let path = match path.canonicalize() {
        Err(e) if which != "none" => return Err(format!("{dir}: {e}")),
        p => p.unwrap_or(path),
    };
    let _lock = lock();
    let mut all = Colors::parse(&read_state("colors")?).0;
    all.retain(|c| c.0 != path);
    let mut text: String = all.iter().map(|(p, c)| format!("{}\t{}\n", c.0, p.display())).collect();
    if which != "none" {
        text += &format!("{which}\t{}\n", path.display());
    }
    write_state("colors", &text)?;
    Ok(path)
}

/// The color of a worktree, by its id.
pub fn accent_of(id: &str) -> u32 {
    let colors = Colors::read();
    if colors.0.is_empty() {
        return CURRENT;
    }
    load().iter().find(|w| w.id() == id).map_or(CURRENT, |w| colors.accent(&w.repo))
}

/// The color of the worktree on screen. tmux is asked only if some folder has a color.
pub fn accent_on_screen() -> u32 {
    if Colors::read().0.is_empty() {
        return CURRENT;
    }
    terminal_pane().map_or(CURRENT, |p| accent_of(&p.1))
}

/// Left and right ends of a badge: rounded if the user said that their terminal has a Nerd Font, else plain
/// fills. Half blocks do not work: many fonts draw them shorter than the cell.
pub fn caps() -> Option<(&'static str, &'static str)> {
    static NERD: OnceLock<bool> = OnceLock::new();
    NERD.get_or_init(|| icons() == "nerd").then_some(("\u{e0b6}", "\u{e0b4}"))
}

pub const ICONS: [&str; 2] = ["plain", "nerd"];

pub fn icons() -> &'static str {
    let saved = fs::read_to_string(state_dir().join("icons")).unwrap_or_default();
    ICONS.into_iter().find(|i| *i == saved.trim()).unwrap_or(ICONS[0])
}

pub fn set_icons(which: &str) -> Res<()> {
    fs::write(state_dir().join("icons"), which).map_err(|e| e.to_string())
}

/// For tmux styles.
pub fn hex(c: u32) -> String {
    format!("#{c:06x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_folder_gives_the_color() {
        let c = Colors::parse("violet\t/r/personal\nteal\t/r/personal/b\nnope\t/r/x\n");
        let [violet, teal, _] = ACCENTS.map(|a| a.1);
        assert_eq!(c.accent(Path::new("/r/personal/a")), violet);
        assert_eq!(c.accent(Path::new("/r/personal/b")), teal);
        // a name that only starts the same, and a color that does not exist
        assert_eq!(c.accent(Path::new("/r/personal-not")), CURRENT);
        assert_eq!(c.accent(Path::new("/r/x")), CURRENT);
        assert_eq!(c.list(&["/r/personal/a".into(), "/r/personal/b".into(), "/r/x".into()])[0].2, 2);
    }

    #[test]
    fn a_badge_is_not_taken_for_a_color_in_use() {
        let other = Path::new("/work/a");
        // nothing chosen: as always
        assert!((0..16).all(|h| Colors::default().badge(other, h) == BADGES[h % 4]));
        let c = Colors::parse("violet\t/r/personal\n");
        assert!((0..16).all(|h| c.badge(other, h) != BADGES[2] && c.badge(Path::new("/r/personal/a"), h) == ACCENTS[0].1));
        assert_eq!(c.badge(other, 3), BADGES[3]);
    }
}
