//! Parses cuecard markdown into a deck of steps.
//!
//! Format:
//! - optional frontmatter between `---` lines (`title`, `timer`, `warn`, `theme`, `scale`)
//! - `# Title` sets the title if frontmatter didn't
//! - `## Section` sets the label for the steps that follow
//! - a blank line (or a lone `---`) ends a step
//! - each line inside a step is one phrase line on screen
//! - `> note` is a note to self: shown small, not meant to be read aloud
//! - `**bold**` marks words to stress
//! - `<!-- comments -->` are ignored
//! - leading `- ` / `* ` bullet markers are stripped

#[derive(Debug, Default, PartialEq)]
pub struct Deck {
    pub title: Option<String>,
    pub timer: Option<u32>,
    pub warn: Option<u32>,
    pub theme: Option<String>,
    pub scale: Option<f32>,
    pub steps: Vec<Step>,
}

#[derive(Debug, PartialEq)]
pub struct Step {
    pub section: String,
    pub lines: Vec<Line>,
}

#[derive(Debug, PartialEq)]
pub struct Line {
    pub text: String,
    /// A note to self, rendered small and never read aloud.
    pub note: bool,
}

#[derive(Debug, PartialEq)]
pub struct Warning {
    pub line: usize,
    pub message: String,
}

/// Lines longer than this are hard to read at a glance.
pub const MAX_LINE_CHARS: usize = 60;
/// Steps with more spoken lines than this tend to overflow a small window.
pub const MAX_STEP_LINES: usize = 6;
pub const THEMES: &[&str] = &["dark", "light", "auto"];
pub const SCALE_RANGE: (f32, f32) = (0.5, 3.0);

pub fn parse(src: &str) -> Result<(Deck, Vec<Warning>), String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut deck = Deck::default();
    let mut warnings = Vec::new();
    let mut idx = 0;

    if let Some(end) = frontmatter_end(&lines)? {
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
            let at = |e: String| format!("line {n}: {e}");
            match k.trim() {
                "title" => deck.title = Some(unquote(v).to_string()),
                "timer" => deck.timer = Some(parse_duration(first_word(v)).map_err(at)?),
                "warn" => deck.warn = Some(parse_duration(first_word(v)).map_err(at)?),
                "theme" => deck.theme = Some(parse_theme(first_word(v)).map_err(at)?),
                "scale" => deck.scale = Some(parse_scale(first_word(v)).map_err(at)?),
                other => warnings.push(Warning {
                    line: n,
                    message: format!("unknown frontmatter key `{other}` ignored"),
                }),
            }
        }
        idx = end + 1;
    }

    let mut section = String::new();
    let mut cur: Vec<Line> = Vec::new();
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
            flush(
                &mut cur,
                &section,
                cur_start,
                &mut deck.steps,
                &mut warnings,
            );
            continue;
        }
        if let Some(h) = t.strip_prefix("## ") {
            flush(
                &mut cur,
                &section,
                cur_start,
                &mut deck.steps,
                &mut warnings,
            );
            section = h.trim().to_string();
            continue;
        }
        if let Some(h) = t.strip_prefix("# ") {
            flush(
                &mut cur,
                &section,
                cur_start,
                &mut deck.steps,
                &mut warnings,
            );
            if deck.title.is_none() {
                deck.title = Some(h.trim().to_string());
            }
            continue;
        }
        if cur.is_empty() {
            cur_start = n;
        }
        if let Some(note) = t.strip_prefix('>') {
            cur.push(Line {
                text: note.trim().to_string(),
                note: true,
            });
            continue;
        }

        let line = strip_bullet(t);
        let len = line.replace("**", "").chars().count();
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
        cur.push(Line {
            text: line.to_string(),
            note: false,
        });
    }
    flush(
        &mut cur,
        &section,
        cur_start,
        &mut deck.steps,
        &mut warnings,
    );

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

/// Index of the closing `---` if the source opens with frontmatter.
pub fn frontmatter_end(lines: &[&str]) -> Result<Option<usize>, String> {
    if lines.first().map(|l| l.trim()) != Some("---") {
        return Ok(None);
    }
    lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, l)| l.trim() == "---")
        .map(|(j, _)| Some(j))
        .ok_or_else(|| "frontmatter opens with `---` on line 1 but is never closed".to_string())
}

pub fn strip_bullet(t: &str) -> &str {
    t.strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t)
        .trim()
}

fn flush(
    cur: &mut Vec<Line>,
    section: &str,
    start: usize,
    steps: &mut Vec<Step>,
    warnings: &mut Vec<Warning>,
) {
    if cur.is_empty() {
        return;
    }
    let spoken = cur.iter().filter(|l| !l.note).count();
    if spoken > MAX_STEP_LINES {
        warnings.push(Warning {
            line: start,
            message: format!("step has {spoken} lines; consider splitting it (over {MAX_STEP_LINES} may not fit)"),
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
    v.strip_suffix('s')
        .unwrap_or(v)
        .trim()
        .parse()
        .map_err(|_| err())
}

pub fn parse_theme(v: &str) -> Result<String, String> {
    let t = v.trim().to_lowercase();
    if THEMES.contains(&t.as_str()) {
        Ok(t)
    } else {
        Err(format!("theme `{v}` isn't one of dark, light, auto"))
    }
}

/// Accepts `1.2` or `120%`. Returns a multiplier.
pub fn parse_scale(v: &str) -> Result<f32, String> {
    let v = v.trim();
    let err = || {
        format!(
            "scale `{v}` should be a number between {} and {} (or a percentage)",
            SCALE_RANGE.0, SCALE_RANGE.1
        )
    };
    let n: f32 = match v.strip_suffix('%') {
        Some(p) => p.trim().parse::<f32>().map_err(|_| err())? / 100.0,
        None => v.parse().map_err(|_| err())?,
    };
    if !(SCALE_RANGE.0..=SCALE_RANGE.1).contains(&n) {
        return Err(err());
    }
    Ok(n)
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

    fn texts(s: &Step) -> Vec<&str> {
        s.lines.iter().map(|l| l.text.as_str()).collect()
    }

    #[test]
    fn frontmatter_sections_and_steps() {
        let src = "---\ntitle: \"My talk\"\ntimer: 1:30\nwarn: 75s\ntheme: Light\nscale: 120%\n---\n\n## Opening\nHi, I'm Martin,\nproduct manager.\n\nSecond step.\n\n## Goal\n**99%** of sites\n";
        let (d, w) = parse(src).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(d.title.as_deref(), Some("My talk"));
        assert_eq!(d.timer, Some(90));
        assert_eq!(d.warn, Some(75));
        assert_eq!(d.theme.as_deref(), Some("light"));
        assert_eq!(d.scale, Some(1.2));
        assert_eq!(d.steps.len(), 3);
        assert_eq!(d.steps[0].section, "Opening");
        assert_eq!(
            texts(&d.steps[0]),
            vec!["Hi, I'm Martin,", "product manager."]
        );
        assert_eq!(d.steps[1].section, "Opening");
        assert_eq!(d.steps[2].section, "Goal");
    }

    #[test]
    fn h1_title_comments_bullets_and_rule_breaks() {
        let src = "# Talk\n<!-- note\nto self -->\n- one\n* two\n---\nthree\n<!-- inline -->\n";
        let (d, _) = parse(src).unwrap();
        assert_eq!(d.title.as_deref(), Some("Talk"));
        assert_eq!(d.steps.len(), 2);
        assert_eq!(texts(&d.steps[0]), vec!["one", "two"]);
        assert_eq!(texts(&d.steps[1]), vec!["three"]);
    }

    #[test]
    fn notes_to_self() {
        let (d, w) = parse("> pause, look up\nWe have four themes.\n>slower").unwrap();
        assert!(w.is_empty());
        let l = &d.steps[0].lines;
        assert_eq!(l.len(), 3);
        assert!(l[0].note && !l[1].note && l[2].note);
        assert_eq!(l[0].text, "pause, look up");
        assert_eq!(l[2].text, "slower");
    }

    #[test]
    fn notes_do_not_count_toward_limits() {
        let mut src = vec![format!("> {}", "x".repeat(MAX_LINE_CHARS + 10))];
        src.extend((0..MAX_STEP_LINES).map(|i| format!("l{i}")));
        src.push("> another note".into());
        let (_, w) = parse(&src.join("\n")).unwrap();
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn warnings_for_long_lines_big_steps_and_bold() {
        let long = "x".repeat(MAX_LINE_CHARS + 1);
        let big = (0..=MAX_STEP_LINES)
            .map(|i| format!("l{i}"))
            .collect::<Vec<_>>()
            .join("\n");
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
        assert!(parse("---\ntheme: neon\n---\nhi").is_err());
        assert!(parse("---\nscale: 9\n---\nhi").is_err());
    }

    #[test]
    fn durations_themes_scales() {
        assert_eq!(parse_duration("90"), Ok(90));
        assert_eq!(parse_duration("90s"), Ok(90));
        assert_eq!(parse_duration("2m"), Ok(120));
        assert_eq!(parse_duration("1:30"), Ok(90));
        assert!(parse_duration("1:75").is_err());
        assert_eq!(parse_theme("AUTO"), Ok("auto".into()));
        assert_eq!(parse_scale("1.5"), Ok(1.5));
        assert_eq!(parse_scale("80%"), Ok(0.8));
        assert!(parse_scale("0.2").is_err());
    }

    #[test]
    fn inline_bold_and_escaping() {
        assert_eq!(inline("a **b** <c>"), "a <b>b</b> &lt;c&gt;");
        assert_eq!(inline("**open"), "<b>open</b>");
    }
}
