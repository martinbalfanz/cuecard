//! `--auto`: turn plain paragraphs into cuecard markdown by choosing
//! line breaks (breath points) and step breaks (one thought each).
//!
//! The output is ordinary cuecard markdown, so it can be printed with
//! `--emit-md`, hand-tuned, and kept.
//!
//! Rules:
//! - frontmatter, headings and comments pass through unchanged
//! - a paragraph containing bullets is a slide of pointers: it passes through
//!   exactly as written, as one step
//! - `> notes` pass through and stay with the text that follows them
//! - a paragraph (blank-line separated) always starts a new step
//! - every sentence starts a new line
//! - inside a sentence, break after `,` `;` `:` (once the line has a few words),
//!   before a joining word such as "and", "so", "because", or when the line gets long
//! - never break inside `**bold**`, or between a number and the word after it
//! - group whole sentences into steps of at most `MAX_STEP_LINES` lines

use crate::parse::{frontmatter_end, parse_bullet};

/// Words a speaker naturally pauses before.
const BREAK_BEFORE: &[&str] = &[
    "and", "but", "so", "because", "which", "where", "like", "if", "or", "when", "while",
    "although", "though", "unless", "until", "before", "after",
];
/// When a line runs long, it is split before the last of these instead of mid-phrase.
const PREPOSITIONS: &[&str] = &[
    "in", "on", "at", "for", "to", "with", "from", "of", "by", "about", "into", "than", "through",
    "across", "over", "under", "without", "within",
];
/// A line is broken before it would grow past this many characters.
pub const MAX_CHARS: usize = 48;
/// ...or past this many words.
pub const MAX_WORDS: usize = 9;
/// Minimum words on a line before breaking after a comma.
const MIN_WORDS_CLAUSE: usize = 3;
/// Minimum words on a line before breaking ahead of a joining word.
const MIN_WORDS_JOIN: usize = 4;
/// Spoken lines per step.
pub const MAX_STEP_LINES: usize = 5;

pub fn reflow(src: &str) -> Result<String, String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut out = String::new();
    let mut i = 0;

    if let Some(end) = frontmatter_end(&lines)? {
        for l in &lines[..=end] {
            out.push_str(l);
            out.push('\n');
        }
        out.push('\n');
        i = end + 1;
    }

    let mut block: Vec<&str> = Vec::new();
    let mut in_comment = false;
    while i < lines.len() {
        let raw = lines[i];
        let t = raw.trim();
        i += 1;
        if in_comment {
            out.push_str(raw);
            out.push('\n');
            if t.contains("-->") {
                in_comment = false;
                out.push('\n');
            }
            continue;
        }
        if t.starts_with("<!--") {
            flush_block(&mut block, &mut out);
            out.push_str(raw);
            out.push('\n');
            if t.contains("-->") {
                out.push('\n');
            } else {
                in_comment = true;
            }
            continue;
        }
        if t.is_empty() || t == "---" {
            flush_block(&mut block, &mut out);
            continue;
        }
        if t.starts_with("# ") || t.starts_with("## ") {
            flush_block(&mut block, &mut out);
            out.push_str(t);
            out.push_str("\n\n");
            continue;
        }
        // Keep indentation: it carries bullet nesting.
        block.push(raw.trim_end());
    }
    flush_block(&mut block, &mut out);

    while out.ends_with("\n\n") {
        out.pop();
    }
    Ok(out)
}

enum Unit {
    Text(String),
    Note(String),
}

/// Turns one paragraph into one or more steps of broken lines.
fn flush_block(block: &mut Vec<&str>, out: &mut String) {
    if block.is_empty() {
        return;
    }
    let block = std::mem::take(block);

    // Pointers are glanced at, not read word for word: leave the slide as written.
    if block.iter().any(|l| parse_bullet(l).is_some()) {
        for l in block {
            out.push_str(l);
            out.push('\n');
        }
        out.push('\n');
        return;
    }

    let mut units = Vec::new();
    let mut text = String::new();
    for l in block.iter().map(|l| l.trim()) {
        if l.starts_with('>') {
            if !text.is_empty() {
                units.push(Unit::Text(std::mem::take(&mut text)));
            }
            units.push(Unit::Note(l.to_string()));
        } else {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(l);
        }
    }
    if !text.is_empty() {
        units.push(Unit::Text(text));
    }

    let mut steps: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut spoken = 0;
    let mut pending_notes: Vec<String> = Vec::new();
    for u in units {
        match u {
            Unit::Note(n) => pending_notes.push(n),
            Unit::Text(t) => {
                for sentence in break_text(&t) {
                    for chunk in sentence.chunks(MAX_STEP_LINES) {
                        if spoken > 0 && spoken + chunk.len() > MAX_STEP_LINES {
                            steps.push(std::mem::take(&mut cur));
                            spoken = 0;
                        }
                        cur.append(&mut pending_notes);
                        cur.extend(chunk.iter().cloned());
                        spoken += chunk.len();
                    }
                }
            }
        }
    }
    cur.append(&mut pending_notes);
    if !cur.is_empty() {
        steps.push(cur);
    }
    for s in steps {
        for l in s {
            out.push_str(&l);
            out.push('\n');
        }
        out.push('\n');
    }
}

/// Splits text into sentences, each a list of phrase lines.
pub fn break_text(t: &str) -> Vec<Vec<String>> {
    let words: Vec<&str> = t.split_whitespace().collect();
    let mut sentences = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut line: Vec<&str> = Vec::new();
    let mut in_bold = false;

    // An odd number of `**` means a bold span is never closed; then bold can't be
    // trusted to mark a phrase, and breaking proceeds as if there were none.
    let bold_balanced = t.matches("**").count().is_multiple_of(2);

    for (k, w) in words.iter().enumerate() {
        line.push(w);
        if bold_balanced && w.matches("**").count() % 2 == 1 {
            in_bold = !in_bold;
        }
        let next = words.get(k + 1);
        let end_sentence = ends_sentence(w);

        // A sentence end always breaks, even inside bold, so a missing closing
        // `**` can't swallow the rest of the paragraph into one line.
        if end_sentence {
            in_bold = false;
        }
        let brk = match next {
            None => true,
            Some(_) if end_sentence => true,
            Some(_) if in_bold => false,
            Some(_) if is_number(w) => false,
            Some(n) => {
                let soft = (line.len() >= MIN_WORDS_CLAUSE && ends_clause(w))
                    || (line.len() >= MIN_WORDS_JOIN
                        && BREAK_BEFORE.contains(&bare_lower(n).as_str()));
                let len = line.iter().map(|w| visible_len(w) + 1).sum::<usize>() + visible_len(n);
                if soft {
                    true
                } else if len > MAX_CHARS || line.len() >= MAX_WORDS {
                    // Too long. If the next word starts a phrase, break cleanly here.
                    // Otherwise prefer splitting before a preposition already on the line,
                    // carrying the tail forward, over cutting mid-phrase.
                    let nb = bare_lower(n);
                    if PREPOSITIONS.contains(&nb.as_str()) || BREAK_BEFORE.contains(&nb.as_str()) {
                        true
                    } else {
                        match backtrack_point(&line) {
                            Some(j) => {
                                let carry = line.split_off(j);
                                lines.push(line.join(" "));
                                line = carry;
                                false
                            }
                            None => true,
                        }
                    }
                } else {
                    false
                }
            }
        };
        if brk {
            lines.push(line.join(" "));
            line.clear();
            if end_sentence || next.is_none() {
                sentences.push(std::mem::take(&mut lines));
            }
        }
    }
    sentences
}

/// Index of the last preposition a long line can be split before. The first part keeps
/// at least half the words (so we don't strand "Today, a lot"), and bold is never split.
fn backtrack_point(line: &[&str]) -> Option<usize> {
    let min = MIN_WORDS_CLAUSE.max(line.len().div_ceil(2));
    (min..line.len()).rev().find(|&j| {
        PREPOSITIONS.contains(&bare_lower(line[j]).as_str())
            && !is_number(line[j - 1])
            && line[..j]
                .iter()
                .map(|w| w.matches("**").count())
                .sum::<usize>()
                % 2
                == 0
    })
}

fn trim_closers(w: &str) -> &str {
    w.trim_end_matches(['*', '"', '\'', '”', '’', ')', ']'])
}

fn ends_sentence(w: &str) -> bool {
    trim_closers(w).ends_with(['.', '!', '?', '…'])
}

fn ends_clause(w: &str) -> bool {
    trim_closers(w).ends_with([',', ';', ':'])
}

/// "20,000" or "99%": keep it on the same line as the word that follows.
fn is_number(w: &str) -> bool {
    let w = w.trim_matches('*');
    !w.is_empty()
        && w.chars().any(|c| c.is_ascii_digit())
        && w.chars()
            .all(|c| c.is_ascii_digit() || ",.%$€£".contains(c))
        && !w.ends_with([',', '.'])
}

fn bare_lower(w: &str) -> String {
    w.trim_start_matches(['*', '"', '“', '(']).to_lowercase()
}

fn visible_len(w: &str) -> usize {
    w.replace("**", "").chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_at_sentences_commas_and_joining_words() {
        let s = break_text("We can't fix everything, so we need to pick our battles. We start with the top sites because new users go there first.");
        assert_eq!(s.len(), 2);
        assert_eq!(
            s[0],
            vec![
                "We can't fix everything,",
                "so we need to pick our battles."
            ]
        );
        assert_eq!(
            s[1],
            vec![
                "We start with the top sites",
                "because new users go there first."
            ]
        );
    }

    #[test]
    fn keeps_bold_and_numbers_together() {
        let s = break_text("With **twenty thousand reports a week, and more** we need automation. That is **20,000 reports** weekly.");
        assert!(
            s[0][0].starts_with("With **twenty thousand reports a week, and more**"),
            "{s:?}"
        );
        assert!(s[1].iter().any(|l| l.contains("**20,000 reports**")));
        let n = break_text("We see 20,000 reports and more and more and more every single week.");
        assert!(n.iter().flatten().all(|l| !l.ends_with("20,000")));
    }

    #[test]
    fn long_lines_split_before_prepositions() {
        let s = break_text("Our mission is that the web works in the browser you choose.");
        assert_eq!(
            s[0],
            vec![
                "Our mission is that the web works",
                "in the browser you choose."
            ]
        );
        let s = break_text("If those sites break, we lose people before Firefox becomes a habit.");
        assert_eq!(
            s[0],
            vec![
                "If those sites break,",
                "we lose people before Firefox becomes a habit."
            ]
        );
    }

    #[test]
    fn long_lines_wrap() {
        let s = break_text(
            "Alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron.",
        );
        for l in s.iter().flatten() {
            assert!(l.chars().count() <= MAX_CHARS + 10, "{l}");
        }
        assert!(s[0].len() >= 2);
    }

    #[test]
    fn reflow_keeps_structure_and_groups_steps() {
        let src = "---\ntitle: t\n---\n## Intro\n> breathe\nOne. Two. Three. Four. Five. Six.\n\n- a bullet\n<!-- c -->\n## Next\nEnd.";
        let out = reflow(src).unwrap();
        assert!(out.starts_with("---\ntitle: t\n---\n\n## Intro\n\n> breathe\nOne.\n"));
        assert!(
            out.contains("Five.\n\nSix.\n\n- a bullet\n\n<!-- c -->"),
            "{out}"
        );
        assert!(out.contains("<!-- c -->\n\n## Next\n\nEnd."), "{out}");
        let (deck, _) = crate::parse::parse(&out).unwrap();
        assert_eq!(deck.steps.len(), 4);
        assert!(deck.steps[0].lines[0].note);
    }

    #[test]
    fn notes_travel_with_the_next_text() {
        let out = reflow("A. B. C. D. E.\n> slow down\nF.").unwrap();
        assert!(out.contains("E.\n\n> slow down\nF."), "{out}");
    }

    #[test]
    fn unclosed_bold_stops_at_the_sentence_end() {
        let s = break_text("We start **here and we keep going, because the bold never closes. Then a second sentence follows.");
        assert_eq!(s.len(), 2, "{s:?}");
        for l in s.iter().flatten() {
            assert!(l.chars().count() <= MAX_CHARS + 15, "{l}");
        }
    }

    #[test]
    fn bullet_slides_pass_through_verbatim() {
        let slide = "- core countries + India and Brazil, which is a long pointer that would otherwise wrap\n  - YouTube video, Google Docs\n1. rank by user impact\n2. fix the biggest first\n- six\n- seven";
        let out = reflow(&format!("## Slide 2\n{slide}\n\nA. B.")).unwrap();
        assert!(out.contains(&format!("## Slide 2\n\n{slide}\n\n")), "{out}");
        let (deck, _) = crate::parse::parse(&out).unwrap();
        assert_eq!(deck.steps[0].lines.len(), 6, "bullet slide stays one step");
    }
}
