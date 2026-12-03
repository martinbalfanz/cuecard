mod parse;
mod render;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

const HELP: &str = "\
lectern: turn markdown speaker notes into a keyboard-stepped HTML prompter

USAGE:
    lectern <notes.md> [options]
    lectern - -o talk.html          read from stdin

OPTIONS:
    -o, --output <file>   Write here (default: input path with .html)
        --stdout          Print the HTML instead of writing a file
        --open            Open the result in the default browser
    -q, --quiet           No warnings or status output
    -h, --help            Show this help
    -V, --version         Show version

FORMAT:
    ---                   optional frontmatter
    title: My talk
    timer: 1:30           target time (90, 90s, 2m, 1:30); orange at 85%, red at 100%
    warn: 75              optional: when to turn orange
    ---

    ## Section label      shown small at the top of each step that follows
    One phrase per line,
    with **bold** words to stress.
                          a blank line starts the next step
    Next step.

IN THE BROWSER:
    space / right / PageDown   next        left / PageUp   back
    S start timer   T reset timer   Home restart + reset timer   End last step
";

fn main() {
    if let Err(e) = run() {
        eprintln!("lectern: {e}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut input: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let (mut open, mut stdout, mut quiet) = (false, false, false);

    let mut args = env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            "-V" | "--version" => {
                println!("lectern {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "-o" | "--output" => output = Some(PathBuf::from(args.next().ok_or("-o needs a file path")?)),
            "--open" => open = true,
            "--stdout" => stdout = true,
            "-q" | "--quiet" => quiet = true,
            "--auto" | "--claude" | "--codex" => return Err(format!("{a} is planned but not in v1 yet")),
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option {s} (see --help)")),
            _ => {
                if input.is_some() {
                    return Err("only one input file at a time".into());
                }
                input = Some(a);
            }
        }
    }

    let input = input.ok_or("missing input file (see --help)")?;
    let src = if input == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| format!("can't read stdin: {e}"))?;
        s
    } else {
        fs::read_to_string(&input).map_err(|e| format!("can't read {input}: {e}"))?
    };

    let (deck, warnings) = parse::parse(&src)?;
    if !quiet {
        for w in &warnings {
            eprintln!("{input}:{}: warning: {}", w.line, w.message);
        }
    }
    let html = render::render(&deck);

    if stdout {
        print!("{html}");
        return Ok(());
    }
    let out = match output {
        Some(p) => p,
        None if input == "-" => return Err("reading stdin needs -o <file> or --stdout".into()),
        None => PathBuf::from(&input).with_extension("html"),
    };
    fs::write(&out, &html).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    if !quiet {
        eprintln!("wrote {} ({} steps)", out.display(), deck.steps.len());
    }
    if open {
        open_in_browser(&out)?;
    }
    Ok(())
}

fn open_in_browser(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut cmd = process::Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = process::Command::new("xdg-open");

    cmd.arg(path)
        .status()
        .map_err(|e| format!("couldn't open browser: {e}"))
        .and_then(|s| if s.success() { Ok(()) } else { Err("browser opener exited with an error".into()) })
}
