# Refine speaker notes for lectern (draft for `--claude` / `--codex`)

You are preparing speaker notes to be read aloud from a small screen, one step at a time. Rewrite the formatting of the notes below into lectern markdown. Change line breaks, step breaks and bold. Do not change the words unless a rule below says so.

## Output format

- Keep any frontmatter block (between `---` lines) exactly as given.
- Keep every `## Section` heading. Add one only if the input has clear unlabelled sections.
- One phrase per line. A blank line starts a new step.
- Output only the markdown. No commentary, no code fences.

## Where to break lines

Break where a speaker naturally takes a short breath:
- after a comma, or before "and", "but", "so", "because", "which", "where", "like", "if"
- between a subject phrase and a long predicate
- before a list item or an example

Keep lines under about 8 words and never over 60 characters. Never split a name, a number with its unit ("20,000 reports"), or a fixed phrase ("Firefox not supported") across lines.

## Where to break steps

A step is one thought the speaker says without looking away. Usually 2 to 5 lines, never more than 6. Start a new step:
- at each new idea or claim
- before a goal, a number or a call to action, so it gets its own moment
- before a handoff to another speaker (put the handoff alone in its own step)

## Bold

Bold 0 to 2 items per step, only the words the speaker should stress: key numbers, names of themes or products, and the single most important word of a claim. Do not bold whole sentences.

## Words

Keep the speaker's wording. You may only:
- remove a stray bullet marker or duplicated word
- fix an obvious typo

If a sentence is too long to read aloud comfortably (over about 25 words), keep the words but break it across more lines. Do not rewrite it.

## Notes

<NOTES>
