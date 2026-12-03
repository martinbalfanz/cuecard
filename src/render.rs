//! Renders a parsed deck into a single self-contained HTML file.

use crate::parse::{escape_html, inline, Deck};

const TEMPLATE: &str = include_str!("template.html");
const DATA_SLOT: &str = "/*__DATA__*/null";
const TITLE_SLOT: &str = "__TITLE__";

/// Share of the timer target at which the clock turns orange, if `warn` isn't set.
const DEFAULT_WARN_RATIO: f64 = 0.85;

pub fn render(deck: &Deck) -> String {
    let title = deck.title.clone().unwrap_or_else(|| "Speaker Notes".to_string());
    let warn = deck
        .timer
        .map(|t| deck.warn.unwrap_or((t as f64 * DEFAULT_WARN_RATIO).round() as u32));

    let mut json = String::from("{\"title\":");
    json += &js_str(&title);
    json += ",\"timer\":";
    json += &opt_num(deck.timer);
    json += ",\"warn\":";
    json += &opt_num(warn);
    json += ",\"steps\":[";
    for (k, s) in deck.steps.iter().enumerate() {
        if k > 0 {
            json.push(',');
        }
        let html = s.lines.iter().map(|l| inline(l)).collect::<Vec<_>>().join("<br>");
        json += &format!("{{\"section\":{},\"html\":{}}}", js_str(&s.section), js_str(&html));
    }
    json += "]}";

    TEMPLATE
        .replace(TITLE_SLOT, &escape_html(&title))
        .replace(DATA_SLOT, &json)
}

fn opt_num(n: Option<u32>) -> String {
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
        let (d, _) = parse("---\ntitle: A <b> & \"c\"\ntimer: 100\n---\n## S\n**hi** </script>\n").unwrap();
        let html = render(&d);
        assert!(!html.contains(DATA_SLOT));
        assert!(html.contains("<title>A &lt;b&gt; &amp; &quot;c&quot;</title>"));
        assert!(html.contains("\"timer\":100,\"warn\":85"));
        assert!(!html.contains("</script> "), "script close must be escaped");
        assert!(html.contains("\\u003cb>hi\\u003c/b>"));
    }

    #[test]
    fn no_timer_means_null() {
        let (d, _) = parse("hello").unwrap();
        assert!(render(&d).contains("\"timer\":null,\"warn\":null"));
    }
}
