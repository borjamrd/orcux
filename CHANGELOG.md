# Changelog

## Unreleased

- In the viewer of a file (`f` and Enter, or a click on a path), dragging the mouse selects text and copies it to the clipboard, without line numbers or signs. The wheel scrolls it.
- Removing a worktree while another one is being made no longer fails with git's "failed to read .git/worktrees/x/commondir".
- `/` among the files of a worktree (`f`) searches them by name or folder.
- `CONTRIBUTING.md`.
- In `orcux window`, a click on a file path in a terminal shows it in the viewer of the files (`src/a.rs:12` on its line), with its comments for the agent. A file that git ignores, or outside the repo, is shown as it is. A name that is a file is underlined while the mouse is over it.
- Removing an imported worktree can delete its folder too: tick the box with space in the dialog of `d`, or `orcux rm <wt> --folder`. git deletes it, says no while it has changes (`D` forces), and keeps the branch.

## 0.5.1

- The keys at the foot of the sidebar come in two groups: those of the selected worktree (new, child, rename, files, delete) and the general ones (switch, commands, add a project).

## 0.5.0

- In `orcux window`, drag the line beside the sidebar or the right panel to make it wider or narrower; the width is kept.
- The right panel lists, at its foot, the ports that the programs of your terminals listen on (`localhost:3000` and the worktree that serves it); a click opens it.
- Tabs show what their agent calls the conversation, not only "claude"; a right click on one gives it a name of your own (`orcux tab rename`).
- The first steps offer to import the worktrees you already had in your repos, made by hand or by another tool (`i`, or `orcux import --found`); nothing is moved.

## 0.4.0

- `compose = docker-compose.yml` in `.orcux`: several worktrees run the same Docker Compose file at once, each on ports of its own; `PORT_<SERVICE>_<PORT>` tells where each one went.
- `orcux ssh <machine>`: orcux on another machine, installed there if it is missing; its agents go on when the connection drops. Over SSH a click on an address copies it.
- `.worktreeinclude` takes patterns as in `.gitignore` (`*.env`, `!keep.env`), not only paths.
- The first steps go away as soon as `x` hides them.
- The README in Spanish, and why macOS may ask for permissions in the name of orcux, in the guide.

## 0.3.0

- Homebrew: `brew trust --formula borjamrd/tap/orcux && brew install borjamrd/tap/orcux`.
- The first time, `orcux` inside a repo adds it, and the empty screen lists the first steps: project, agent, skill for every agent, first worktree.
- `a`: the agent that `orcux run` starts; `e` edits its command (an alias or a wrapper of yours), and another one can be added. Antigravity is one of those it knows.
- After a restart, Antigravity goes on with its conversation too, and Codex and Gemini CLI with the last one of their folder.
- Web addresses that a terminal prints are underlined in `orcux window`, and a click opens them.
- The worktree of a pull request is fetched as the GitHub account that sees it: with several accounts, a work repo was "not found".
- The line under the cursor is shown in the diff; a shell tab stays idle when it is left for another.
- Several `orcux rm` and `orcux new` at once no longer leave a worktree behind.
- A test or a cleanup run from inside a terminal of orcux cannot reach its own server through `TMUX_TMPDIR` any more.
- A web page (GitHub Pages), a logo, and the README demos recorded from a script.

## 0.2.0

- What agents without hooks do, read from their screen: Antigravity, Cursor, Codex and others now tell when they work, ask or need permission. The tabs of `orcux window` show it too.
- Opt+r: with one agent waiting, straight to it; with more, or with pull requests of yours, a list of what waits for you, oldest first.
- `P` on a worktree, or `orcux pr`: push its branch and open its pull request, after a yes that starts on no.
- The diff of a file (`f`, then Enter) is drawn by orcux: comment lines with `c`, and the comments go to the agent of the worktree as one prompt, without sending it.
- `e` or `orcux rename`: rename a worktree, with its folder and, if it was never pushed, its branch.
- Opt+↑ / Opt+↓, or K / J: move a worktree, repo or folder in the sidebar.
- `orcux skill install`: the skill for every agent, not only Claude Code, in `~/.agents/skills`.
- The sidebar shows the branch of the selected worktree; the README has a line to paste into a coding agent to install orcux, and compares its speed with another TUI and another app.
- After `orcux lang`, the sidebar and the PR panel come back as themselves.

## 0.1.0

- orcux keeps the terminals itself: tmux is not needed. Installs that already used tmux go on with it; `orcux engine` changes it.
- Install with one line: `curl … | sh`, which checks the checksum.

- Worktrees with a branch, a folder, a terminal and 100 ports of their own; nested and imported ones.
- Tabs per worktree, and a switcher by name or pull request.
- What agents do: work, ask, need permission, fail, are done. Claude Code and OpenCode by plugins, Gemini CLI and Codex by their title.
- `orcux run` hands a task to an agent in a worktree of its own, `wait` waits for it, `ls --json` tells how all are, and a skill tells agents about it.
- Notifications, and Opt+r to go to the agent that waits.
- `.orcux`: setup, teardown, shared folders, named ports and variables per repo, used once approved.
- `orcux merge` and `orcux conflicts`. Nothing is pushed.
- After a restart, terminals and conversations come back.
- `f` in the sidebar: the files of a worktree and what changed in each, with its diff.
- Click in the sidebar to select a worktree.
- The logo waves in the commands dialog.
- The interface drawn by orcux itself, with a full frame, clickable tabs, history with the wheel and copy with the mouse.
- Opt+o: every command from any pane. Opt+w shows which worktrees have an agent open.
- Your pull requests, read-only, with what blocks each one.
- A CLI to create worktrees and to type into and read their terminals, safe to run several times at once.
- `orcux doctor`.
- English and Spanish.
