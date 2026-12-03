mod auto;
mod parse;
mod render;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

const HELP: &str = "\
cuecard: turn markdown speaker notes into a keyboard-stepped HTML prompter

USAGE:
    cuecard <notes.md> [options]
    cuecard - -o talk.html          read from stdin

OPTIONS:
    -o, --output <file>   Write here (default: input path with .html)
        --stdout          Print the HTML instead of writing a file
        --open            Open the result in the default browser
        --auto            Choose line and step breaks for plain paragraphs
        --emit-md         Print the cuecard markdown (after --auto) and stop
        --theme <name>    dark, light or auto (overrides frontmatter)
        --scale <n>       Text size multiplier, e.g. 1.2 or 120% (overrides frontmatter)
    -q, --quiet           No warnings or status output
    -h, --help            Show this help
    -V, --version         Show version

FORMAT:
    ---                   optional frontmatter
    title: My talk
    timer: 1:30           target time (90, 90s, 2m, 1:30); orange at 85%, red at 100%
    warn: 75              optional: when to turn orange
    theme: light          dark (default), light, or auto (follows the system)
    scale: 1.2            text size multiplier (0.5 to 3)
    ---

    ## Section label      shown small at the top of each step that follows
    One phrase per line,
    with **bold** words to stress.
    > note to self        shown small, not read aloud
                          a blank line starts the next step
    Next step.

IN THE BROWSER:
    space / right / PageDown   next        left / PageUp   back
    S start timer   T reset timer   Home restart + reset timer   End last step
    L light/dark    + / - text size   0 reset size
";

fn main() {
    if let Err(e) = run() {
        eprintln!("cuecard: {e}");
        process::exit(1);
    }
}

struct Opts {
    input: String,
    output: Option<PathBuf>,
    open: bool,
    stdout: bool,
    quiet: bool,
    auto: bool,
    emit_md: bool,
    theme: Option<String>,
    scale: Option<f32>,
}

fn parse_args() -> Result<Option<Opts>, String> {
    let mut input = None;
    let mut o = Opts {
        input: String::new(),
        output: None,
        open: false,
        stdout: false,
        quiet: false,
        auto: false,
        emit_md: false,
        theme: None,
        scale: None,
    };
    let mut args = env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = |flag: &str| args.next().ok_or_else(|| format!("{flag} needs a value"));
        match a.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("cuecard {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "-o" | "--output" => o.output = Some(PathBuf::from(value("-o")?)),
            "--open" => o.open = true,
            "--stdout" => o.stdout = true,
            "-q" | "--quiet" => o.quiet = true,
            "--auto" => o.auto = true,
            "--emit-md" => o.emit_md = true,
            "--theme" => o.theme = Some(parse::parse_theme(&value("--theme")?)?),
            "--scale" => o.scale = Some(parse::parse_scale(&value("--scale")?)?),
            s if s.starts_with('-') && s != "-" => {
                return Err(format!("unknown option {s} (see --help)"))
            }
            _ => {
                if input.is_some() {
                    return Err("only one input file at a time".into());
                }
                input = Some(a);
            }
        }
    }
    o.input = input.ok_or("missing input file (see --help)")?;
    Ok(Some(o))
}

fn run() -> Result<(), String> {
    let Some(o) = parse_args()? else {
        return Ok(());
    };

    let mut src = if o.input == "-" {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| format!("can't read stdin: {e}"))?;
        s
    } else {
        fs::read_to_string(&o.input).map_err(|e| format!("can't read {}: {e}", o.input))?
    };
    if o.auto {
        src = auto::reflow(&src)?;
    }
    if o.emit_md {
        if !src.ends_with('\n') {
            src.push('\n');
        }
        return write_stdout(&src);
    }

    let (mut deck, warnings) = parse::parse(&src)?;
    if !o.quiet {
        let after = if o.auto {
            " (line numbers are after --auto; see --emit-md)"
        } else {
            ""
        };
        for w in &warnings {
            eprintln!("{}:{}: warning: {}{after}", o.input, w.line, w.message);
        }
    }
    if o.theme.is_some() {
        deck.theme = o.theme;
    }
    if o.scale.is_some() {
        deck.scale = o.scale;
    }
    let html = render::render(&deck);

    if o.stdout {
        return write_stdout(&html);
    }
    let out = match o.output {
        Some(p) => p,
        None if o.input == "-" => return Err("reading stdin needs -o <file> or --stdout".into()),
        None => PathBuf::from(&o.input).with_extension("html"),
    };
    fs::write(&out, &html).map_err(|e| format!("can't write {}: {e}", out.display()))?;
    if !o.quiet {
        eprintln!("wrote {} ({} steps)", out.display(), deck.steps.len());
    }
    if o.open {
        open_in_browser(&out)?;
    }
    Ok(())
}

/// Writes to stdout, treating a closed pipe (`cuecard … | head`) as a normal exit.
fn write_stdout(s: &str) -> Result<(), String> {
    use std::io::Write;
    match std::io::stdout().lock().write_all(s.as_bytes()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("can't write output: {e}"))
        }
        _ => Ok(()),
    }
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
        .and_then(|s| {
            if s.success() {
                Ok(())
            } else {
                Err("browser opener exited with an error".into())
            }
        })
}
