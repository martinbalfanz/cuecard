//! Parses lectern markdown into a deck of steps.
//!
//! Format:
//! - optional frontmatter between `---` lines (`title`, `timer`, `warn`)
//! - `# Title` sets the title if frontmatter didn't
//! - `## Section` sets the label for the steps that follow
//! - a blank line (or a lone `---`) ends a step
//! - each line inside a step is one phrase line on screen
//! - `**bold**` marks words to stress
//! - `<!-- comments -->` are ignored
//! - leading `- ` / `* ` bullet markers are stripped

#[derive(Debug, Default, PartialEq)]
pub struct Deck {
    pub title: Option<String>,
    pub timer: Option<u32>,
    pub warn: Option<u32>,
    pub steps: Vec<Step>,
}

#[derive(Debug, PartialEq)]
pub struct Step {
    pub section: String,
    pub lines: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub struct Warning {
    pub line: usize,
    pub message: String,
}

/// Lines longer than this are hard to read at a glance.
pub const MAX_LINE_CHARS: usize = 60;
/// Steps with more lines than this tend to overflow a small window.
pub const MAX_STEP_LINES: usize = 6;

pub fn parse(src: &str) -> Result<(Deck, Vec<Warning>), String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut deck = Deck::default();
    let mut warnings = Vec::new();
    let mut idx = 0;

    // Frontmatter
    if lines.first().map(|l| l.trim()) == Some("---") {
        let end = lines
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, l)| l.trim() == "---")
            .map(|(j, _)| j)
            .ok_or("frontmatter opens with `---` on line 1 but is never closed")?;
        for (j, raw) in lines[1..end].iter().enumerate() {
            let n = j + 2;
            let l = raw.trim();
            if l.is_empty() || l.starts_with('#') {
                continue;
            }
            let (k, v) = l
                .split_once(':')
                .ok_or_else(|| format!("line {n}: expected `key: value` in frontmatter"))?;
            let v = v.trim();
            match k.trim() {
                "title" => deck.title = Some(unquote(v).to_string()),
                "timer" => deck.timer = Some(parse_duration(first_word(v)).map_err(|e| format!("line {n}: {e}"))?),
                "warn" => deck.warn = Some(parse_duration(first_word(v)).map_err(|e| format!("line {n}: {e}"))?),
                other => warnings.push(Warning {
                    line: n,
                    message: format!("unknown frontmatter key `{other}` ignored"),
                }),
            }
        }
        idx = end + 1;
    }

    let mut section = String::new();
    let mut cur: Vec<String> = Vec::new();
    let mut cur_start = 0;
    let mut in_comment = false;

    for (j, raw) in lines.iter().enumerate().skip(idx) {
        let n = j + 1;
        let t = raw.trim();

        if in_comment {
            if t.contains("-->") {
                in_comment = false;
            }
            continue;
        }
        if t.starts_with("<!--") {
            if !t.contains("-->") {
                in_comment = true;
            }
            continue;
        }
        if t.is_empty() || t == "---" {
            flush(&mut cur, &section, cur_start, &mut deck.steps, &mut warnings);
            continue;
        }
        if let Some(h) = t.strip_prefix("## ") {
            flush(&mut cur, &section, cur_start, &mut deck.steps, &mut warnings);
            section = h.trim().to_string();
            continue;
        }
        if let Some(h) = t.strip_prefix("# ") {
            flush(&mut cur, &section, cur_start, &mut deck.steps, &mut warnings);
            if deck.title.is_none() {
                deck.title = Some(h.trim().to_string());
            }
            continue;
        }

        let line = t
            .strip_prefix("- ")
            .or_else(|| t.strip_prefix("* "))
            .unwrap_or(t)
            .trim();
        if cur.is_empty() {
            cur_start = n;
        }
        let visible = line.replace("**", "");
        let len = visible.chars().count();
        if len > MAX_LINE_CHARS {
            warnings.push(Warning {
                line: n,
                message: format!("line is {len} characters; consider breaking it (over {MAX_LINE_CHARS} is hard to read at a glance)"),
            });
        }
        if line.matches("**").count() % 2 == 1 {
            warnings.push(Warning {
                line: n,
                message: "unmatched `**`; bold runs to the end of the line".into(),
            });
        }
        cur.push(line.to_string());
    }
    flush(&mut cur, &section, cur_start, &mut deck.steps, &mut warnings);

    if in_comment {
        warnings.push(Warning {
            line: lines.len(),
            message: "comment `<!--` never closed; everything after it was skipped".into(),
        });
    }
    if deck.steps.is_empty() {
        return Err("no steps found (write some text, separating steps with blank lines)".into());
    }
    Ok((deck, warnings))
}

fn flush(cur: &mut Vec<String>, section: &str, start: usize, steps: &mut Vec<Step>, warnings: &mut Vec<Warning>) {
    if cur.is_empty() {
        return;
    }
    if cur.len() > MAX_STEP_LINES {
        warnings.push(Warning {
            line: start,
            message: format!("step has {} lines; consider splitting it (over {MAX_STEP_LINES} may not fit)", cur.len()),
        });
    }
    steps.push(Step {
        section: section.to_string(),
        lines: std::mem::take(cur),
    });
}

fn first_word(v: &str) -> &str {
    v.split_whitespace().next().unwrap_or("")
}

fn unquote(v: &str) -> &str {
    for q in ['"', '\''] {
        if v.len() >= 2 && v.starts_with(q) && v.ends_with(q) {
            return &v[1..v.len() - 1];
        }
    }
    v
}

/// Accepts `90`, `90s`, `2m`, or `1:30`. Returns seconds.
pub fn parse_duration(v: &str) -> Result<u32, String> {
    let v = v.trim();
    let err = || format!("can't read `{v}` as a duration (try 90, 90s, 2m or 1:30)");
    if let Some((m, s)) = v.split_once(':') {
        let m: u32 = m.parse().map_err(|_| err())?;
        let s: u32 = s.parse().map_err(|_| err())?;
        if s >= 60 {
            return Err(err());
        }
        return Ok(m * 60 + s);
    }
    if let Some(m) = v.strip_suffix('m') {
        return m.trim().parse::<u32>().map(|m| m * 60).map_err(|_| err());
    }
    v.strip_suffix('s').unwrap_or(v).trim().parse().map_err(|_| err())
}

pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Escapes a line and turns `**x**` into `<b>x</b>`.
pub fn inline(s: &str) -> String {
    let esc = escape_html(s);
    let mut out = String::with_capacity(esc.len() + 8);
    let mut open = false;
    let mut rest = esc.as_str();
    while let Some(p) = rest.find("**") {
        out.push_str(&rest[..p]);
        out.push_str(if open { "</b>" } else { "<b>" });
        open = !open;
        rest = &rest[p + 2..];
    }
    out.push_str(rest);
    if open {
        out.push_str("</b>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_sections_and_steps() {
        let src = "---\ntitle: \"My talk\"\ntimer: 1:30\nwarn: 75s\n---\n\n## Opening\nHi, I'm Martin,\nproduct manager.\n\nSecond step.\n\n## Goal\n**99%** of sites\n";
        let (d, w) = parse(src).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(d.title.as_deref(), Some("My talk"));
        assert_eq!(d.timer, Some(90));
        assert_eq!(d.warn, Some(75));
        assert_eq!(d.steps.len(), 3);
        assert_eq!(d.steps[0].section, "Opening");
        assert_eq!(d.steps[0].lines, vec!["Hi, I'm Martin,", "product manager."]);
        assert_eq!(d.steps[1].section, "Opening");
        assert_eq!(d.steps[2].section, "Goal");
    }

    #[test]
    fn h1_title_comments_bullets_and_rule_breaks() {
        let src = "# Talk\n<!-- note\nto self -->\n- one\n* two\n---\nthree\n<!-- inline -->\n";
        let (d, _) = parse(src).unwrap();
        assert_eq!(d.title.as_deref(), Some("Talk"));
        assert_eq!(d.steps.len(), 2);
        assert_eq!(d.steps[0].lines, vec!["one", "two"]);
        assert_eq!(d.steps[1].lines, vec!["three"]);
    }

    #[test]
    fn warnings_for_long_lines_big_steps_and_bold() {
        let long = "x".repeat(MAX_LINE_CHARS + 1);
        let big = (0..=MAX_STEP_LINES).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
        let src = format!("{long}\n\n{big}\n\n**open\n");
        let (_, w) = parse(&src).unwrap();
        assert_eq!(w.len(), 3, "{w:?}");
        assert_eq!(w[0].line, 1);
        assert_eq!(w[1].line, 3);
    }

    #[test]
    fn errors() {
        assert!(parse("").is_err());
        assert!(parse("---\ntitle: x\n").is_err());
        assert!(parse("---\ntimer: soon\n---\nhi").is_err());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("90"), Ok(90));
        assert_eq!(parse_duration("90s"), Ok(90));
        assert_eq!(parse_duration("2m"), Ok(120));
        assert_eq!(parse_duration("1:30"), Ok(90));
        assert!(parse_duration("1:75").is_err());
    }

    #[test]
    fn inline_bold_and_escaping() {
        assert_eq!(inline("a **b** <c>"), "a <b>b</b> &lt;c&gt;");
        assert_eq!(inline("**open"), "<b>open</b>");
    }
}
