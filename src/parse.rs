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
//! - `- `, `* `, `+ `, `• ` and `1. ` / `1) ` lines are bullets; indentation nests them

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
    /// Set when the line is a list item.
    pub bullet: Option<Bullet>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct Bullet {
    /// Nesting depth, 0 for top level (capped at `MAX_BULLET_LEVEL`).
    pub level: u8,
    /// `Some("1.")` for a numbered item, `None` for an unordered one.
    pub number: Option<String>,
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
/// Bullets wrap with a hanging indent, so they can run longer than a phrase line.
pub const MAX_BULLET_CHARS: usize = 90;
/// Bullet slides hold more lines than a breath; the page shrinks text to fit.
pub const MAX_STEP_BULLETS: usize = 10;
pub const MAX_BULLET_LEVEL: u8 = 3;
pub const THEMES: &[&str] = &["dark", "light", "auto"];
pub const SCALE_RANGE: (f32, f32) = (0.5, 3.0);

pub fn parse(src: &str) -> Result<(Deck, Vec<Warning>), String> {
    let lines: Vec<&str> = src.lines().collect();
    let mut deck = Deck::default();
    let mut warnings = Vec::new();
    let mut idx = 0;

    if let Some(end) = frontmatter_end(&lines)? {
        let mut warn_line = 0;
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
                "warn" => {
                    deck.warn = Some(parse_duration(first_word(v)).map_err(at)?);
                    warn_line = n;
                }
                "theme" => deck.theme = Some(parse_theme(first_word(v)).map_err(at)?),
                "scale" => deck.scale = Some(parse_scale(first_word(v)).map_err(at)?),
                other => warnings.push(Warning {
                    line: n,
                    message: format!("unknown frontmatter key `{other}` ignored"),
                }),
            }
        }
        match (deck.warn, deck.timer) {
            (Some(w), Some(t)) if w >= t => warnings.push(Warning {
                line: warn_line,
                message: "`warn` is at or after `timer`, so the clock goes straight to red".into(),
            }),
            (Some(_), None) => warnings.push(Warning {
                line: warn_line,
                message: "`warn` has no effect without `timer`".into(),
            }),
            _ => {}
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
                bullet: None,
            });
            continue;
        }

        let (bullet, line) = match parse_bullet(raw) {
            Some((b, text)) => (Some(b), text),
            None => (None, t),
        };
        let max = if bullet.is_some() {
            MAX_BULLET_CHARS
        } else {
            MAX_LINE_CHARS
        };
        let len = line.replace("**", "").chars().count();
        if len > max {
            warnings.push(Warning {
                line: n,
                message: format!("line is {len} characters; consider breaking it (over {max} is hard to read at a glance)"),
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
            bullet,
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

/// Recognises a list item. Indentation (2 spaces or a tab per level) sets the
/// nesting level. Returns the bullet and the item text without its marker.
pub fn parse_bullet(raw: &str) -> Option<(Bullet, &str)> {
    let t = raw.trim_start();
    let indent: usize = raw[..raw.len() - t.len()]
        .chars()
        .map(|c| if c == '\t' { 2 } else { 1 })
        .sum();
    let level = (indent / 2).min(MAX_BULLET_LEVEL as usize) as u8;

    for m in ["- ", "* ", "+ ", "• "] {
        if let Some(rest) = t.strip_prefix(m) {
            return Some((
                Bullet {
                    level,
                    number: None,
                },
                rest.trim(),
            ));
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=3).contains(&digits) {
        let after = &t[digits..];
        for sep in [". ", ") "] {
            if let Some(rest) = after.strip_prefix(sep) {
                let number = format!("{}{}", &t[..digits], &sep[..1]);
                return Some((
                    Bullet {
                        level,
                        number: Some(number),
                    },
                    rest.trim(),
                ));
            }
        }
    }
    None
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
    let bullets = cur.iter().filter(|l| l.bullet.is_some()).count();
    let prose = cur.iter().filter(|l| !l.note && l.bullet.is_none()).count();
    if prose > MAX_STEP_LINES {
        warnings.push(Warning {
            line: start,
            message: format!(
                "step has {prose} lines; consider splitting it (over {MAX_STEP_LINES} may not fit)"
            ),
        });
    }
    if bullets > MAX_STEP_BULLETS {
        warnings.push(Warning {
            line: start,
            message: format!("step has {bullets} bullets; consider splitting it (over {MAX_STEP_BULLETS} gets small)"),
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
    let minutes = |m: u32| m.checked_mul(60).ok_or_else(err);
    if let Some((m, s)) = v.split_once(':') {
        let m: u32 = m.parse().map_err(|_| err())?;
        let s: u32 = s.parse().map_err(|_| err())?;
        if s >= 60 {
            return Err(err());
        }
        return minutes(m)?.checked_add(s).ok_or_else(err);
    }
    if let Some(m) = v.strip_suffix('m') {
        return minutes(m.trim().parse::<u32>().map_err(|_| err())?);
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
    fn warn_must_come_before_timer() {
        let (_, w) = parse("---\ntimer: 60\nwarn: 90\n---\nhi").unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
        assert_eq!(w[0].line, 3);
        let (_, w) = parse("---\nwarn: 30\n---\nhi").unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
        let (_, w) = parse("---\ntimer: 60\nwarn: 45\n---\nhi").unwrap();
        assert!(w.is_empty(), "{w:?}");
    }

    #[test]
    fn huge_indent_caps_instead_of_wrapping() {
        let (d, _) = parse(&format!("{}- deep", " ".repeat(512))).unwrap();
        assert_eq!(
            d.steps[0].lines[0].bullet.as_ref().unwrap().level,
            MAX_BULLET_LEVEL
        );
    }

    #[test]
    fn bullets_levels_numbers_and_markers() {
        let b = |level, number: Option<&str>| {
            Some(Bullet {
                level,
                number: number.map(String::from),
            })
        };
        let (d, w) =
            parse("- top\n  - sub\n\t- tabbed\n      - deep\n• pasted\n+ plus\n1. one\n12) twelve\n2027. a year, not a list").unwrap();
        assert!(w.is_empty(), "{w:?}");
        let got: Vec<_> = d.steps[0]
            .lines
            .iter()
            .map(|l| (l.text.as_str(), l.bullet.clone()))
            .collect();
        assert_eq!(
            got,
            vec![
                ("top", b(0, None)),
                ("sub", b(1, None)),
                ("tabbed", b(1, None)),
                ("deep", b(3, None)),
                ("pasted", b(0, None)),
                ("plus", b(0, None)),
                ("one", b(0, Some("1."))),
                ("twelve", b(0, Some("12)"))),
                ("2027. a year, not a list", None),
            ]
        );
    }

    #[test]
    fn bullet_limits_are_looser_than_prose() {
        let long = format!("- {}", "x".repeat(MAX_LINE_CHARS + 10));
        let many = (0..MAX_STEP_BULLETS)
            .map(|i| format!("- b{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let (_, w) = parse(&format!("{long}\n\n{many}")).unwrap();
        assert!(w.is_empty(), "{w:?}");
        let (_, w) = parse(&format!("{many}\n- one too many")).unwrap();
        assert_eq!(w.len(), 1, "{w:?}");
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
        assert!(
            parse_duration("99999999m").is_err(),
            "overflow must not wrap"
        );
        assert!(
            parse_duration("71582788:59").is_err(),
            "overflow must not wrap"
        );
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
