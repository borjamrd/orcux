//! What the terminals serve: the TCP ports that their programs, and the programs those start, listen on. For the
//! rail, which looks again only after a terminal printed something, at most every few seconds.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug)]
pub struct Port {
    /// the worktree whose terminal started it
    pub wt: String,
    pub port: u16,
    pub program: String,
}

/// The ports, kept between looks. Asking the system for sockets costs a process (lsof), so it is asked only while
/// the processes of the terminals changed lately: a server listens some seconds after it starts.
pub struct Ports {
    pub list: Vec<Port>,
    pids: Vec<u32>,
    /// how many more looks ask for sockets with the same processes
    left: u8,
    at: Instant,
    asked: Instant,
}

const EVERY: Duration = Duration::from_secs(4);

/// Where the ports that the system hands out begin (IANA, and macOS). ponytail: Linux begins at 32768, so some
/// of those still show there.
const DYNAMIC: u16 = 49152;

impl Ports {
    pub fn new() -> Ports {
        let long_ago = Instant::now() - Duration::from_secs(600);
        Ports { list: vec![], pids: vec![], left: 0, at: long_ago, asked: long_ago }
    }

    /// Whether it is time for another look.
    pub fn due(&self) -> bool {
        self.at.elapsed() >= EVERY
    }

    /// Looks again; true if the list changed.
    pub fn look(&mut self) -> bool {
        self.at = Instant::now();
        let owner = processes();
        let mut pids: Vec<u32> = owner.keys().copied().collect();
        pids.sort_unstable();
        if pids != self.pids {
            (self.pids, self.left) = (pids, 3);
        }
        // the same processes: their sockets now and then, in case one that was busy starting listens now
        if self.left == 0 && self.asked.elapsed() < Duration::from_secs(60) {
            return false;
        }
        self.left = self.left.saturating_sub(1);
        self.asked = Instant::now();
        let mut list: Vec<Port> = sockets(&self.pids)
            .into_iter()
            // a port the system chose (bind to 0) is one a program uses inside, as agents do, not one to open
            .filter(|s| s.1 < DYNAMIC)
            .filter_map(|(pid, port, program)| Some(Port { wt: owner.get(&pid)?.clone(), port, program }))
            .collect();
        list.sort_by(|a, b| (&a.wt, a.port).cmp(&(&b.wt, b.port)));
        // the same port on IPv4 and IPv6 is one
        list.dedup_by(|a, b| a.wt == b.wt && a.port == b.port);
        let changed = list != self.list;
        self.list = list;
        changed
    }
}

/// Every process of a terminal of orcux, and its worktree: the shells and everything they started.
fn processes() -> HashMap<u32, String> {
    let roots = crate::tmux(&["list-panes", "-a", "-F", "#{pane_pid}\t#{@orcux}"]).unwrap_or_default();
    let mut owner = HashMap::new();
    let mut todo: Vec<(u32, String)> = roots
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(_, wt)| !wt.is_empty() && !wt.starts_with("__"))
        .filter_map(|(pid, wt)| Some((pid.parse().ok()?, wt.to_string())))
        .collect();
    let tree = Tree::read();
    while let Some((pid, wt)) = todo.pop() {
        if owner.insert(pid, wt.clone()).is_none() {
            todo.extend(tree.children(pid).into_iter().map(|c| (c, wt.clone())));
        }
    }
    owner
}

/// Who started whom. On a Mac the kernel is asked for the children of each process, which costs no process.
#[cfg_attr(target_os = "macos", allow(dead_code))]
struct Tree(HashMap<u32, Vec<u32>>);

impl Tree {
    #[cfg(target_os = "macos")]
    fn read() -> Tree {
        Tree(HashMap::new())
    }

    #[cfg(target_os = "macos")]
    fn children(&self, pid: u32) -> Vec<u32> {
        let mut buf = vec![0 as libc::pid_t; 512];
        let size = (buf.len() * std::mem::size_of::<libc::pid_t>()) as libc::c_int;
        // it answers how many there are
        let n = unsafe { libc::proc_listchildpids(pid as libc::pid_t, buf.as_mut_ptr().cast(), size) };
        buf.truncate(n.max(0) as usize);
        buf.into_iter().filter(|p| *p > 0).map(|p| p as u32).collect()
    }

    #[cfg(not(target_os = "macos"))]
    fn read() -> Tree {
        let out = Command::new("ps").args(["-Ao", "pid=,ppid="]).output().map(|o| o.stdout).unwrap_or_default();
        let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
        for l in String::from_utf8_lossy(&out).lines() {
            let mut w = l.split_whitespace().filter_map(|x| x.parse().ok());
            if let (Some(pid), Some(ppid)) = (w.next(), w.next()) {
                kids.entry(ppid).or_default().push(pid);
            }
        }
        Tree(kids)
    }

    #[cfg(not(target_os = "macos"))]
    fn children(&self, pid: u32) -> Vec<u32> {
        self.0.get(&pid).cloned().unwrap_or_default()
    }
}

/// The TCP ports these processes listen on: (pid, port, program). lsof, else ss (Linux without lsof).
/// ponytail: a port that Docker publishes belongs to Docker, not to the terminal, and is not listed.
fn sockets(pids: &[u32]) -> Vec<(u32, u16, String)> {
    if pids.is_empty() {
        return vec![];
    }
    let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    // it ends with 1 when one of them has none: what it printed still counts
    match Command::new("lsof").args(["-a", "-nP", "-iTCP", "-sTCP:LISTEN", "-p", &list, "-Fpcn"]).output() {
        Ok(o) => from_lsof(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => {
            let ours: HashSet<u32> = pids.iter().copied().collect();
            let out = Command::new("ss").args(["-ltnpH"]).output().map(|o| o.stdout).unwrap_or_default();
            from_ss(&String::from_utf8_lossy(&out)).into_iter().filter(|s| ours.contains(&s.0)).collect()
        }
    }
}

/// `lsof -F pcn`: a line per field, p (pid) and c (program) before the n (address) of each of its sockets.
fn from_lsof(out: &str) -> Vec<(u32, u16, String)> {
    let (mut pid, mut program, mut found) = (0, String::new(), vec![]);
    for l in out.lines() {
        let (k, v) = l.split_at(l.len().min(1));
        match k {
            "p" => pid = v.parse().unwrap_or(0),
            "c" => program = v.to_string(),
            "n" => {
                if let Some(port) = v.rsplit_once(':').and_then(|p| p.1.parse().ok()) {
                    found.push((pid, port, program.clone()));
                }
            }
            _ => {}
        }
    }
    found
}

/// `ss -ltnpH`: "LISTEN 0 511 0.0.0.0:3000 0.0.0.0:* users:(("node",pid=12,fd=20))".
fn from_ss(out: &str) -> Vec<(u32, u16, String)> {
    let mut found = vec![];
    for l in out.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        let Some(port) = f.get(3).and_then(|a| a.rsplit_once(':')).and_then(|p| p.1.parse().ok()) else { continue };
        let users = f.iter().find(|x| x.starts_with("users:")).copied().unwrap_or("");
        for u in users.split("((").skip(1).flat_map(|s| s.split("),(")) {
            let program = u.split('"').nth(1).unwrap_or("").to_string();
            if let Some(pid) = u.split("pid=").nth(1).and_then(|p| p.split(',').next()).and_then(|p| p.parse().ok()) {
                found.push((pid, port, program));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lsof_and_ss() {
        let lsof = "p501\ncnode\nf22\nn*:3000\nf23\nn[::1]:3000\np777\ncruby\nf9\nn127.0.0.1:4000\n";
        assert_eq!(from_lsof(lsof), vec![(501, 3000, "node".into()), (501, 3000, "node".into()), (777, 4000, "ruby".into())]);
        let ss = "LISTEN 0 511 0.0.0.0:3000 0.0.0.0:* users:((\"node\",pid=12,fd=20),(\"node\",pid=13,fd=20))\n\
                  LISTEN 0 4096 [::]:8080 [::]:* users:((\"java\",pid=40,fd=7))\n";
        assert_eq!(from_ss(ss), vec![(12, 3000, "node".into()), (13, 3000, "node".into()), (40, 8080, "java".into())]);
    }

    #[test]
    fn finds_the_children_of_a_process() {
        let mut child = Command::new("sleep").arg("5").spawn().unwrap();
        let kids = Tree::read().children(std::process::id());
        child.kill().ok();
        child.wait().ok();
        assert!(kids.contains(&child.id()), "{kids:?}");
    }

    #[test]
    fn finds_what_a_process_listens_on() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        if Command::new("lsof").arg("-v").output().is_err() && Command::new("ss").arg("-V").output().is_err() {
            return;
        }
        assert!(sockets(&[std::process::id()]).iter().any(|s| s.1 == port));
    }
}
