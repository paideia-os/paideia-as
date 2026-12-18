//! Every diagnostic code the workspace builds from a fixed number lies in its
//! category's range. `DiagnosticCode::new` only finds out at run time, where an
//! out-of-range code panics or vanishes (paideia-as#1622, #1623).
//!
//! Covers `DiagnosticCode::new(Category::X, _, n)` and single-category helpers
//! `fn x_code(n: u16) -> DiagnosticCode`, with `n` a literal or a same-file
//! `const N: u16`. Calls written to fail (`unwrap_err`, `is_err`, `catch_unwind`,
//! `#[should_panic]`) are skipped. `new_const` needs no scan: rustc checks it.

use paideia_as_diagnostics::Category;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const NEW: &str = "DiagnosticCode::new(";

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let (path, Ok(ty)) = (entry.path(), entry.file_type()) else { continue };
        if ty.is_dir() && entry.file_name() != "target" {
            rust_files(&path, out);
        } else if ty.is_file() && path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Top-level arguments of the call whose `(` ends at `open`, and the offset past its `)`.
fn call_args(s: &str, open: usize) -> Option<(Vec<&str>, usize)> {
    let (mut depth, mut start, mut args) = (0usize, open, Vec::new());
    for (i, c) in s[open..].char_indices().map(|(i, c)| (open + i, c)) {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth > 0 => depth -= 1,
            ')' | ',' if depth == 0 => {
                args.push(s[start..i].trim());
                start = i + 1;
                if c == ')' {
                    args.retain(|a| !a.is_empty());
                    return Some((args, i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

fn is_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn u16_consts(s: &str) -> HashMap<&str, u16> {
    let mut consts = HashMap::new();
    for (at, _) in s.match_indices("const ") {
        let rest = &s[at + "const ".len()..];
        if let Some((name, rest)) = rest.split_once(':')
            && let Some((ty, rest)) = rest.split_once('=')
            && let Some((value, _)) = rest.split_once(';')
            && is_ident(name.trim())
            && ty.trim() == "u16"
            && let Ok(v) = value.trim().parse()
        {
            consts.insert(name.trim(), v);
        }
    }
    consts
}

fn number(arg: &str, consts: &HashMap<&str, u16>) -> Option<u16> {
    let digits = arg.trim_end_matches("u16").trim_end_matches('_');
    digits.parse().ok().or_else(|| consts.get(arg).copied())
}

/// `fn NAME(param: u16) -> DiagnosticCode` enclosing `at`, if its parameter is `param`.
fn helper_name<'a>(s: &'a str, at: usize, param: &str) -> Option<&'a str> {
    let header = &s[s[..at].rfind("fn ")? + "fn ".len()..at];
    let (name, rest) = header.split_once('(')?;
    let (params, ret) = rest.split_once(')')?;
    let (p, ty) = params.split_once(':')?;
    (p.trim() == param && ty.trim() == "u16" && ret.trim_start().starts_with("-> DiagnosticCode"))
        .then_some(name.trim())
}

fn expects_failure(s: &str, at: usize, end: usize) -> bool {
    let tail = s[end..].trim_start();
    let line = &s[s[..at].rfind('\n').map_or(0, |i| i + 1)..at];
    let in_should_panic = s[..at].rfind("fn ").is_some_and(|f| {
        s[s[..f].rfind('}').map_or(0, |i| i + 1)..f].contains("#[should_panic")
    });
    tail.starts_with(".unwrap_err()")
        || tail.starts_with(".is_err()")
        || line.contains("catch_unwind")
        || in_should_panic
}

/// Appends a violation per out-of-range code in `s`; returns how many codes it checked.
fn scan(path: &Path, s: &str, violations: &mut Vec<String>) -> usize {
    let consts = u16_consts(s);
    let mut helpers: HashMap<&str, Category> = HashMap::new();
    let mut checked = 0;
    let mut check = |cat: Category, n: u16, at: usize| {
        checked += 1;
        let range = cat.range();
        if !range.contains(&n) {
            let line = s[..at].matches('\n').count() + 1;
            violations.push(format!("{}:{line}: {}{n:04} outside {range:?}", path.display(), cat.letter()));
        }
    };

    for (at, _) in s.match_indices(NEW) {
        let Some((args, end)) = call_args(s, at + NEW.len()) else { continue };
        let [cat, _, arg] = args[..] else { continue };
        let Some(cat) = cat
            .rsplit_once("Category::")
            .and_then(|(_, l)| l.chars().next())
            .and_then(Category::from_letter)
        else {
            continue;
        };
        if expects_failure(s, at, end) {
            continue;
        }
        match number(arg, &consts) {
            Some(n) => check(cat, n, at),
            None if is_ident(arg) => {
                if let Some(name) = helper_name(s, at, arg) {
                    helpers.insert(name, cat);
                }
            }
            None => {}
        }
    }

    for (name, cat) in helpers {
        let call = format!("{name}(");
        for (at, _) in s.match_indices(&call) {
            let before = s[..at].chars().next_back();
            if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
                || s[..at].ends_with("fn ")
            {
                continue;
            }
            let Some((args, end)) = call_args(s, at + call.len()) else { continue };
            if let [arg] = args[..]
                && let Some(n) = number(arg, &consts)
                && !expects_failure(s, at, end)
            {
                check(cat, n, at);
            }
        }
    }
    checked
}

#[test]
fn every_fixed_diagnostic_code_is_in_its_category_range() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates", "tests"] {
        rust_files(&root.join(dir), &mut files);
    }
    let (mut violations, mut checked) = (Vec::new(), 0);
    for path in &files {
        let Ok(s) = std::fs::read_to_string(path) else { continue };
        checked += scan(path.strip_prefix(&root).unwrap_or(path), &s, &mut violations);
    }
    // A floor, so a scanner that silently stops matching fails too.
    assert!(checked > 400, "scanner checked only {checked} codes");
    assert!(violations.is_empty(), "codes outside their category's range:\n{}", violations.join("\n"));
}
