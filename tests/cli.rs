//! End-to-end tests: run the real `cuecard` binary against files on disk.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_cuecard");

/// A fresh, empty directory per test, removed again when the guard drops.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cuecard-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
    fn file(&self, name: &str, contents: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::write(&p, contents).unwrap();
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(s) = stdin {
        child.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    }
    drop(child.stdin.take());
    child.wait_with_output().unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn writes_html_next_to_the_input() {
    let d = TempDir::new("next-to");
    let md = d.file("talk.md", "## Intro\nHello there.\n");
    let o = run(&[md.to_str().unwrap()], None);
    assert!(o.status.success(), "{}", stderr(&o));
    let html = fs::read_to_string(d.0.join("talk.html")).unwrap();
    assert!(html.contains("Hello there."));
    assert!(stderr(&o).contains("(1 steps)"));
}

#[test]
fn refuses_to_overwrite_its_input() {
    let d = TempDir::new("overwrite");
    let page = d.file("keep.html", "Original content.\n");
    let o = run(&[page.to_str().unwrap()], None);
    assert!(!o.status.success());
    assert!(
        stderr(&o).contains("would overwrite the input"),
        "{}",
        stderr(&o)
    );
    assert_eq!(fs::read_to_string(&page).unwrap(), "Original content.\n");

    // Pointing -o at the input is refused too.
    let md = d.file("talk.md", "Hi.\n");
    let o = run(&[md.to_str().unwrap(), "-o", md.to_str().unwrap()], None);
    assert!(!o.status.success());
    assert_eq!(fs::read_to_string(&md).unwrap(), "Hi.\n");
}

#[test]
fn byte_order_mark_does_not_hide_frontmatter() {
    let o = run(
        &["-", "--stdout", "-q"],
        Some("\u{feff}---\ntitle: BOM talk\n---\nHello.\n"),
    );
    assert!(o.status.success(), "{}", stderr(&o));
    let html = String::from_utf8(o.stdout).unwrap();
    assert!(html.contains("<title>BOM talk</title>"));
    assert!(
        !html.contains("title: BOM talk"),
        "frontmatter leaked into the steps"
    );
}

#[test]
fn stdin_needs_an_output() {
    let o = run(&["-"], Some("Hi.\n"));
    assert!(!o.status.success());
    assert!(stderr(&o).contains("needs -o"), "{}", stderr(&o));
}

#[test]
fn emit_md_prints_the_reflowed_markdown() {
    let o = run(
        &["-", "--auto", "--emit-md"],
        Some("We can't fix everything, so we pick our battles.\n"),
    );
    assert!(o.status.success(), "{}", stderr(&o));
    assert_eq!(
        String::from_utf8(o.stdout).unwrap(),
        "We can't fix everything,\nso we pick our battles.\n"
    );
}

#[test]
fn warnings_go_to_stderr_and_quiet_silences_them() {
    let long = format!("{}\n", "word ".repeat(20));
    let o = run(&["-", "--stdout"], Some(&long));
    assert!(o.status.success());
    assert!(stderr(&o).contains("warning: line is"), "{}", stderr(&o));
    let o = run(&["-", "--stdout", "-q"], Some(&long));
    assert!(stderr(&o).is_empty(), "{}", stderr(&o));
}

#[test]
fn bad_options_fail_clearly() {
    let o = run(&["--nope"], None);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("unknown option --nope"));
    let o = run(&["x.md", "--theme", "neon"], None);
    assert!(!o.status.success());
    assert!(stderr(&o).contains("isn't one of dark, light, auto"));
}
