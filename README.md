# cuecard

Turn markdown speaker notes into a single HTML page you step through with the keyboard, one breath-sized chunk at a time.

![Markdown notes on the left turn into a keyboard-stepped speaker prompter on the right](assets/hero.png)

Built for talks where you read from notes in a small window (a quarter of the screen next to a video call, say) and scrolling isn't an option.

```sh
cuecard talk.md --open
```

## What you get

- The current chunk in large type, with stress words highlighted
- The next chunk dimmed underneath, so you see what's coming
- A timer with an optional target: orange near the limit, red past it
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

PageUp/PageDown means most presentation clickers work out of the box.

## Format

```markdown
---
title: Platform all-hands
timer: 1:30      # target: 90, 90s, 2m or 1:30
warn: 1:15       # optional; defaults to 85% of timer
---

## Opening
Hi, I'm Martin,
product manager for Web Compatibility.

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
| `- ` / `* ` at line start | Stripped, so pasted bullets work |
| `<!-- ... -->` | Ignored, for notes to yourself |

cuecard warns (it doesn't fail) when a line runs past 60 characters or a step has more than 6 lines, since those tend not to fit a small window.

## Install

**Homebrew** (macOS, Linux):

```sh
brew install martinbalfanz/tap/cuecard
```

**Install script** (macOS, Linux):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/martinbalfanz/cuecard/releases/latest/download/cuecard-installer.sh | sh
```

**Windows** (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/martinbalfanz/cuecard/releases/latest/download/cuecard-installer.ps1 | iex"
```

Prebuilt archives for each platform are on the [releases page](https://github.com/martinbalfanz/cuecard/releases). On macOS, prefer Homebrew or the install script: the binary isn't signed, so a copy downloaded through a browser gets blocked by Gatekeeper.

**From source** (needs Rust):

```sh
cargo install --git https://github.com/martinbalfanz/cuecard
```

### Releasing

Bump `version` in `Cargo.toml`, commit, then tag and push:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

The [dist](https://opensource.axo.dev/cargo-dist/) workflow in `.github/workflows/release.yml` builds every platform, creates the GitHub release, and updates the formula in [`martinbalfanz/homebrew-tap`](https://github.com/martinbalfanz/homebrew-tap). It needs a `HOMEBREW_TAP_TOKEN` repo secret with write access to the tap.

## Usage

```
cuecard <notes.md> [-o out.html] [--stdout] [--open] [-q]
cuecard - -o talk.html                 # read from stdin
```

By default the output goes next to the input with an `.html` extension.

## Roadmap

- `--auto`: take plain paragraphs and choose line and step breaks with simple rules (punctuation, ~8 words per line, ~5 lines per step)
- `--claude` / `--codex`: send the notes through Claude Code or Codex to place breath breaks and stress words, using [`prompts/refine.md`](prompts/refine.md), then render
- Signed and notarized macOS binaries, if browser downloads become common
- Light theme and font-size override (`theme:`, `scale:` in frontmatter)
- Optional notes-to-self lines shown small and never read aloud
