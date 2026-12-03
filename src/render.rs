//! Renders a parsed deck into a single self-contained HTML file.

use crate::parse::{escape_html, inline, Deck, Line};

const TEMPLATE: &str = include_str!("template.html");
const DATA_SLOT: &str = "/*__DATA__*/null";
const TITLE_SLOT: &str = "__TITLE__";

/// Share of the timer target at which the clock turns orange, if `warn` isn't set.
const DEFAULT_WARN_RATIO: f64 = 0.85;

pub fn render(deck: &Deck) -> String {
    let title = deck
        .title
        .clone()
        .unwrap_or_else(|| "Speaker Notes".to_string());
    let warn = deck.timer.map(|t| {
        deck.warn
            .unwrap_or((t as f64 * DEFAULT_WARN_RATIO).round() as u32)
    });

    let mut json = String::from("{\"title\":");
    json += &js_str(&title);
    json += ",\"timer\":";
    json += &opt(deck.timer);
    json += ",\"warn\":";
    json += &opt(warn);
    json += ",\"theme\":";
    json += &js_str(deck.theme.as_deref().unwrap_or("dark"));
    json += ",\"scale\":";
    json += &deck.scale.unwrap_or(1.0).to_string();
    json += ",\"steps\":[";
    for (k, s) in deck.steps.iter().enumerate() {
        if k > 0 {
            json.push(',');
        }
        json += &format!(
            "{{\"section\":{},\"html\":{}}}",
            js_str(&s.section),
            js_str(&step_html(&s.lines))
        );
    }
    json += "]}";

    TEMPLATE
        .replace(TITLE_SLOT, &escape_html(&title))
        .replace(DATA_SLOT, &json)
}

/// Unordered markers by nesting level.
const BULLET_MARKS: [&str; 4] = ["•", "◦", "▪", "–"];

/// Spoken lines are separated by `<br>`; notes and bullets are block elements of their own.
/// Bullets carry their level as a class, so the stylesheet can indent and hang the marker.
fn step_html(lines: &[Line]) -> String {
    let mut out = String::new();
    let mut prev_spoken = false;
    for l in lines {
        if l.note {
            out += &format!("<span class=\"note\">{}</span>", inline(&l.text));
            prev_spoken = false;
        } else if let Some(b) = &l.bullet {
            let (cls, mark) = match &b.number {
                Some(n) => (" num", escape_html(n)),
                None => ("", BULLET_MARKS[b.level as usize].to_string()),
            };
            out += &format!(
                "<span class=\"li l{}{cls}\"><span class=\"mk\">{mark}</span>{}</span>",
                b.level,
                inline(&l.text)
            );
            prev_spoken = false;
        } else {
            if prev_spoken {
                out += "<br>";
            }
            out += &inline(&l.text);
            prev_spoken = true;
        }
    }
    out
}

fn opt(n: Option<u32>) -> String {
    n.map(|n| n.to_string()).unwrap_or_else(|| "null".into())
}

/// A JSON/JS string literal that is also safe inside a <script> element.
fn js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse;

    #[test]
    fn renders_data_and_title() {
        let (d, _) = parse("---\ntitle: A <b> & \"c\"\ntimer: 100\ntheme: light\nscale: 1.25\n---\n## S\n**hi** </script>\n").unwrap();
        let html = render(&d);
        assert!(!html.contains(DATA_SLOT));
        assert!(html.contains("<title>A &lt;b&gt; &amp; &quot;c&quot;</title>"));
        assert!(html.contains("\"timer\":100,\"warn\":85,\"theme\":\"light\",\"scale\":1.25"));
        assert!(!html.contains("</script> "), "script close must be escaped");
        assert!(html.contains("\\u003cb>hi\\u003c/b>"));
    }

    #[test]
    fn defaults() {
        let (d, _) = parse("hello").unwrap();
        assert!(render(&d).contains("\"timer\":null,\"warn\":null,\"theme\":\"dark\",\"scale\":1,"));
    }

    #[test]
    fn notes_render_as_blocks() {
        let (d, _) = parse("> look up\none\ntwo\n> pause\nthree").unwrap();
        assert_eq!(
            step_html(&d.steps[0].lines),
            "<span class=\"note\">look up</span>one<br>two<span class=\"note\">pause</span>three"
        );
    }

    #[test]
    fn bullets_render_with_markers_levels_and_numbers() {
        let (d, _) = parse("Intro line\n- top\n  - sub\n1. first").unwrap();
        assert_eq!(
            step_html(&d.steps[0].lines),
            "Intro line\
             <span class=\"li l0\"><span class=\"mk\">•</span>top</span>\
             <span class=\"li l1\"><span class=\"mk\">◦</span>sub</span>\
             <span class=\"li l0 num\"><span class=\"mk\">1.</span>first</span>"
        );
    }
}
