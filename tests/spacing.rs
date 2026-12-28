//! Spacing and comments never change a program, and no comment is lost.

mod common;

use common::random_program::{program, Rng};
use graft::ast::{Node, EMPTY_LINE};
use graft::lexer::lex;
use graft::parser::parse_file;
use graft::printer::print_file;

/// Every comment, without the empty lines around those above items.
fn all_comments(items: &[Node], end: &[String]) -> Vec<String> {
    fn walk(n: &Node, out: &mut Vec<String>) {
        out.extend(n.comments.iter().cloned());
        for k in &n.kids {
            walk(k, out);
        }
        out.extend(n.end_comments.iter().cloned());
    }
    let mut out = Vec::new();
    for i in items {
        walk(i, &mut out);
    }
    out.extend(end.iter().cloned());
    out.retain(|c| c != EMPTY_LINE);
    out
}

fn without_empty_lines(text: &str) -> String {
    let lines = text.lines().filter(|l| !l.is_empty());
    lines.collect::<Vec<_>>().join("\n")
}

/// The same tokens with other spaces between them, and with new comments anywhere.
fn respaced(src: &str, r: &mut Rng, comments: usize) -> (String, usize) {
    let toks = lex(src).expect("lexes");
    let mut out = String::new();
    let mut made = 0;
    let mut last_end = 0usize;
    for t in &toks {
        let (s, e) = (t.start as usize, t.end as usize);
        let had_space = s > last_end;
        for c in &t.comments {
            out.push_str(if c.trails { " // " } else { "\n// " });
            out.push_str(&c.text);
            out.push_str(if c.spaced { "\n\n" } else { "\n" });
        }
        if r.below(1000) < comments {
            out.push_str(&format!("\n// note {made}\n"));
            made += 1;
        }
        if had_space || r.pct(20) {
            out.push_str(
                ["", " ", "\n", "\t", "\r\n", "   ", "\n\n\n"][if had_space {
                    1 + r.below(6)
                } else {
                    r.below(7)
                }],
            );
        }
        out.push_str(&src[s..e]);
        last_end = e;
    }
    (out, made)
}

fn sources() -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut pending = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))];
    while let Some(d) = pending.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() && !p.ends_with("target") {
                pending.push(p);
            } else if p.extension().is_some_and(|x| x == "gft") {
                out.push((p.display().to_string(), std::fs::read_to_string(p).unwrap()));
            }
        }
    }
    out
}

#[test]
fn spaces_and_comments_change_nothing_and_none_is_lost() {
    let mut all = sources();
    for seed in 0..20 {
        all.push((format!("seed {seed}"), program(seed)));
    }
    for (name, src) in &all {
        let first = parse_file(src, 0).expect("parses");
        let printed = print_file(&first.items, &first.end_comments);
        for round in 0..4u64 {
            let mut r = Rng::new(round * 7919 + 17 + src.len() as u64);
            let (text, made) = respaced(src, &mut r, if round < 1 { 0 } else { 20 });
            let p = match parse_file(&text, 0) {
                Ok(p) => p,
                Err(e) => panic!("{name} round {round}: {} {}\n{text}", e.code, e.msg),
            };
            let same = p.items.len() == first.items.len()
                && (p.items.iter().zip(&first.items)).all(|(a, b)| a.hash() == b.hash());
            assert!(same, "{name} round {round}: another tree\n{text}");
            let out = print_file(&p.items, &p.end_comments);
            let notes = out.lines().map(str::trim_start);
            let kept = notes.filter(|l| l.starts_with("// note ")).count();
            assert_eq!(
                kept, made,
                "{name} round {round}: comments lost\n{text}\n=>\n{out}"
            );
            let back = parse_file(&out, 0).expect("parses");
            assert_eq!(
                all_comments(&back.items, &back.end_comments),
                all_comments(&p.items, &p.end_comments),
                "{name}"
            );
            assert_eq!(print_file(&back.items, &back.end_comments), out, "{name}");
            if made == 0 {
                let (now, before) = (without_empty_lines(&out), without_empty_lines(&printed));
                assert_eq!(now, before, "{name} round {round}: spaces changed the text");
            }
        }
    }
}
