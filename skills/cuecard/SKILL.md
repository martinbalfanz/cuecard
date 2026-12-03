---
name: cuecard
description: Speaker notes for a talk, structured and paced as a cuecard prompter page stepped through with the keyboard. Use when someone wants a finished transcript or script laid out as speaker notes, checked against a time limit, or re-paced after a timed rehearsal run.
---

# cuecard

Lay out a speaker's finished script as cuecard markdown (line breaks at breaths, one thought per step) and render it as a page they read aloud from, one step at a time. This skill owns **structure and pacing only**: the speaker's words pass through **verbatim**. Content editing (cutting, rewording, tone) belongs to the speaker, before or after this skill; when the script needs it, say so and leave the words to them.

## 1. Make sure `cuecard` runs

Run `cuecard --version`. If it's missing, **ask the speaker before installing**: the installer downloads and runs a script from GitHub, puts `cuecard` in `~/.cargo/bin`, and adds a line to their shell profile so it's on the `PATH`. With their go-ahead, run:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/martinbalfanz/cuecard/releases/latest/download/cuecard-installer.sh | sh
```

If that fails and `cargo` exists, fall back to `cargo install --git https://github.com/martinbalfanz/cuecard`. On Windows use the PowerShell installer from the README. If they decline, stop here: the skill needs `cuecard` to render.

If it is installed, check it is current, since this skill may rely on features newer than the speaker's copy:

```sh
local=$(cuecard --version | awk '{print $2}')
latest=$(curl -fsSI https://github.com/martinbalfanz/cuecard/releases/latest |
  awk -F/ 'tolower($0) ~ /^location:/ {print $NF}' | tr -d '\r' | sed 's/^v//')
[ -n "$latest" ] && [ "$(printf '%s\n%s\n' "$local" "$latest" | sort -V | tail -1)" != "$local" ] &&
  echo "outdated: $local -> $latest"
```

When it prints `outdated`, tell the speaker both versions and **ask before updating**. With their go-ahead, run `cuecard-update` if it exists, otherwise re-run the install command above (or `cargo install --git https://github.com/martinbalfanz/cuecard --force` for a cargo install). If they decline, or the check can't reach GitHub, carry on with the installed version.

Done when `cuecard --version` prints a version the speaker has agreed to use. Read `cuecard --help` once: it is the authority on the markdown format and keys.

## 2. Intake

Find out, asking only for what the material doesn't already say:

- **The script**: the exact text to be spoken, as a file or pasted.
- **Time limit**, and the speaker's share of it when the slot is shared.
- **Speaking pace**, if they know it. Otherwise assume 130 words per minute, or 115 if they say they speak slowly or are presenting in a second language.

Done when you have the script and either a time limit or the speaker's word that there is none.

## 3. Lay out the script

Write `<name>.md` next to the script (or where the speaker says). Frontmatter: a short `title`, and `timer` set to the speaker's share of the time. Then place the structure:

- **Lines are breaths.** Break after a comma, or before "and", "so", "because", "which", "like", "if". Keep lines to about 8 words, never over 60 characters. Keep a name, a number with its noun ("20,000 reports") and a fixed phrase on one line.
- **Steps are thoughts.** One idea per step, usually 2 to 5 lines. A goal, a key number or a call to action gets its own step. A handoff to another speaker stands alone as the last step of the part.
- **Sections** (`##`) mark the parts of the talk, so the speaker knows where they are at a glance. Use headings the script already has; otherwise name each part in two or three words.
- **Bold** 0 to 2 stress words per step: key numbers, names, the one word that carries the claim.
- **Notes** (`> ...`) only for delivery cues the speaker gives you ("pause after this", "slide 3").

**Bullet input** (pointers per slide, outlines, lists pasted from a doc) stays bullets unless the speaker asks for sentences. A speaker glances at pointers and talks around them, so the breath rules above don't apply:

- Keep every bullet as written: its marker (`-`, `*`, `•`, `1.`), its nesting (indentation), and its line. Never re-break or merge bullets.
- One step per slide or group of pointers, under a `##` section named after the slide. Split a group only when it runs past 10 bullets.
- Bold and notes work as above; prose lines between bullets stay prose.

The words stay **verbatim**: same words, same order, same punctuation. Only line breaks, blank lines, headings, `**` and notes are added.

## 4. Verify

Run `cuecard <name>.md` and fix every warning by breaking the line or splitting the step.

Then prove the words are untouched. Compare the spoken words of the source with those of the output, ignoring layout and markup:

```sh
spoken() {  # words a speaker reads: no frontmatter, headings, notes, comments or markup
  awk 'NR==1 && /^---$/ {fm=1; next} fm && /^---$/ {fm=0; next} !fm' "$1" |
  grep -vE '^[[:space:]]*(#|>|<!--)' | sed -E 's/^[[:space:]]*[-*] //; s/\*\*//g' |
  tr -s '[:space:]' '\n' | grep -v '^$'
}
diff <(spoken script.txt) <(spoken talk.md) && echo "verbatim"
```

Done when `cuecard` reports zero warnings and the diff prints `verbatim`. If the source contains headings or markup that aren't meant to be spoken, compare against a copy with those removed, and say so.

## 5. Report pacing and present

Count the spoken words and estimate the time: words ÷ pace. Compare it with the speaker's share of the time and state the gap in seconds and in words ("about 20 seconds over, roughly 45 words"). When it runs over, point to the steps that carry the least weight as candidates, and leave the cutting to the speaker.

Open the page with `cuecard <name>.md --open` and tell the speaker the keys: space or → to advance, ← back, S starts the timer, Home restarts, L switches light and dark, + and − change size.

## 6. Re-pace after a rehearsal

Invite a timed read-through: the speaker reads the page aloud, dictates or records it, and shares the transcript and the time it took. For each run:

1. **Measure pace** as script words ÷ run time, and use it for every estimate from now on.
2. **Report the gap** against the time limit, as in step 5.
3. **Fix structure where they stumbled.** A restart or broken sentence usually means a line is too long or breaks in the wrong place: move the break to where they paused, or split the step.
4. **Report, don't apply,** everything that is about words: lines they ad-libbed around, facts they hedged on ("top 100 or top 1,000"), lines they skipped. These are signals for the speaker's own edit.
5. Re-render and re-run the verbatim check.

When the speaker edits their script, start again from step 3 with the new text.
