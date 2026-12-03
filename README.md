# cuecard

Turn markdown speaker notes into a single HTML page you step through with the keyboard, one breath-sized chunk at a time.

![Markdown notes on the left turn into a keyboard-stepped speaker prompter on the right](assets/hero.png)

Built for talks where you read from notes in a small window (a quarter of the screen next to a video call, say) and scrolling isn't an option.

```sh
cuecard talk.md --open            # notes you've already broken into lines
cuecard draft.md --auto --open    # plain paragraphs; cuecard picks the breaks
```

Or let your coding agent do the layout: the [cuecard skill](#agent-skill) structures a finished script and checks it against your time slot.

## Agent skill

The repo ships a skill for Claude Code and Codex that handles **structure and pacing**. Your words stay exactly as you wrote them: write and edit the script yourself (with an agent's help if you like), then hand it to the skill.

1. You give it your script and the time limit.
2. It places the breath breaks, steps, sections and stress words, renders the page, and checks that every spoken word matches your script.
3. It estimates the time from your speaking pace and tells you how far over or under you are, so you know how much to cut.
4. You do a timed read-through and share the transcript and time. It measures your real pace, moves breaks to where you actually paused, and points out lines you stumbled on, ad-libbed around or hedged, for you to edit.

**Claude Code**:

```
/plugin install cuecard --marketplace martinbalfanz/cuecard
```

On older versions: `/plugin marketplace add martinbalfanz/cuecard`, then `/plugin install cuecard@cuecard`.

**Codex**: copy [`skills/cuecard`](skills/cuecard) into your Codex skills folder (`~/.codex/skills/`).

Then ask for it in plain words, for example: "turn this transcript into speaker notes, I have 90 seconds." If the `cuecard` CLI is missing, the skill offers to install it.

## What you get

- The current chunk in large type, with stress words highlighted
- The next chunk dimmed underneath, so you see what's coming
- Notes to self (`> pause here`) shown small, so you never read them out
- A timer with an optional target: orange near the limit, red past it
- Dark and light themes, and text size you can change live
- A progress bar, a step counter, and the current section label
- Your position kept in the URL, so a reload doesn't lose your place
- One self-contained file: works offline, no login, no network

### Keys

| Key | Action |
|---|---|
| Space, →, ↓, PageDown, Enter, click | Next step (also starts the timer) |
| ←, ↑, PageUp, Backspace | Previous step |
| S | Start the timer without moving |
| T | Reset the timer |
| Home | Back to step 1 and reset the timer |
| End | Last step |
| L | Switch between light and dark |
| + / − | Bigger / smaller text |
| 0 | Reset text size |

PageUp/PageDown means most presentation clickers work out of the box. Theme and size changes are remembered per talk in that browser, so you set them once for the window you present from.

## Format

```markdown
---
title: Platform all-hands
timer: 1:30      # target: 90, 90s, 2m or 1:30
warn: 1:15       # optional; defaults to 85% of timer
theme: light     # dark (default), light, or auto (follows the system)
scale: 1.2       # text size, 0.5 to 3 (or 120%)
---

## Opening
Hi, I'm Martin,
product manager for Web Compatibility.

> look up, smile
Our mission is that the web works
in the browser you choose.

## Theme 1
We have **four themes**.
```

| Markdown | Becomes |
|---|---|
| `## Heading` | Section label for the steps that follow |
| `# Heading` | Title (if frontmatter has none) |
| A line | One phrase line on screen |
| Blank line or `---` | Next step |
| `**bold**` | Highlighted stress word |
| `> text` | Note to self: small, italic, not read aloud |
| `- `, `* `, `•`, `1.` at line start | A bullet, shown with its marker; indent 2 spaces per level to nest |
| `<!-- ... -->` | Ignored entirely (not shown) |

cuecard warns (it doesn't fail) when a spoken line runs past 60 characters or a step has more than 6 spoken lines, since those tend not to fit a small window. Notes don't count.

### Bullet slides

Not every talk is read word for word. For pointers you glance at and talk around, write one step per slide as a list:

```markdown
## Slide 2 · Top site health
- can't fix everything, pick our battles
- top 1,000 sites: where new users spend their first days
  - YouTube video, Google Docs
1. rank by **user impact**
2. fix the biggest problems first
```

Bullets wrap under their own text, sub-points indent, and numbered items keep their numbers. A slide with many points shrinks to fit the window instead of running off it. Bullets can run to 90 characters and a step to 10 bullets before cuecard warns.

## `--auto`: from paragraphs

Write or paste plain paragraphs and let cuecard choose the breaks:

```sh
cuecard draft.md --auto --emit-md > talk.md   # see and keep the result
cuecard talk.md --open                        # fine-tune by hand, then present
```

The rules, in order:

- Frontmatter, headings, comments and `> notes` are kept as they are
- A paragraph with bullets is left exactly as written, as one step
- Each paragraph starts a new step, and each sentence a new line
- Inside a sentence, it breaks after a comma, before joining words ("and", "so", "because"…), or when a line gets long, preferring a spot before a preposition ("…the web works / in the browser")
- It never breaks inside `**bold**` or between a number and its noun ("20,000 reports")
- Whole sentences are grouped into steps of up to 5 lines

It gets you most of the way. Your own breath breaks are still better, which is why `--emit-md` exists: start from the output and adjust.

## Install

**Install script** (macOS, Linux):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/martinbalfanz/cuecard/releases/latest/download/cuecard-installer.sh | sh
```

**Windows** (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/martinbalfanz/cuecard/releases/latest/download/cuecard-installer.ps1 | iex"
```

Prebuilt archives for each platform are on the [releases page](https://github.com/martinbalfanz/cuecard/releases). On macOS, prefer the install script: the binary isn't signed, so a copy downloaded through a browser gets blocked by Gatekeeper.

**From source** (needs Rust):

```sh
cargo install --git https://github.com/martinbalfanz/cuecard
```

### Updating

```sh
cuecard-update
```

The install script puts `cuecard-update` next to `cuecard` (from 0.2.1 on). It fetches the latest release and replaces the binary. On older installs, or if `cuecard-update` is missing, run the install command again: it overwrites the old version. For a cargo install, use `cargo install --git https://github.com/martinbalfanz/cuecard --force`.

The agent skill checks for a newer release each time it runs and offers to update `cuecard` for you. It asks before installing or updating anything.

### Releasing

Bump `version` in `Cargo.toml`, commit, then tag and push:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

The [dist](https://opensource.axo.dev/cargo-dist/) workflow in `.github/workflows/release.yml` builds every platform and creates the GitHub release with the installers.

## Usage

```
cuecard <notes.md> [options]
cuecard - -o talk.html            # read from stdin

-o, --output <file>   write here (default: input path with .html)
    --stdout          print the HTML instead
    --open            open the result in the browser
    --auto            choose line and step breaks for plain paragraphs
    --emit-md         print the cuecard markdown (after --auto) and stop
    --theme <name>    dark, light or auto (overrides frontmatter)
    --scale <n>       text size, e.g. 1.2 or 120% (overrides frontmatter)
-q, --quiet           no warnings or status output
```

## Roadmap

- Homebrew tap (`brew install martinbalfanz/tap/cuecard`)
- Signed and notarized macOS binaries, if browser downloads become common
