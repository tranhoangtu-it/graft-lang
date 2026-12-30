//! Functions that return a place in what they were lent, and variables that stand for one
//! place after the other: what is refused because the place could be gone, or could change
//! behind the back of who looks at it.

mod common;

use common::{diag_codes, project_from};
use graft::check::check_project;

const HEAD: &str = "struct Item { id: i64, tags: vec<string>, next: option<Item> }

struct Shop { items: vec<Item>, count: i64 }

fn find(s: &mut Shop, id: i64) -> option<&mut Item> {
    for item in &mut s.items { if item.id == id { return some(item); } }
    none
}

fn first(s: &mut Shop) -> &mut Item { &mut s.items[0] }

fn either(a: &mut i64, b: &mut i64) -> &mut i64 { if a > b { a } else { b } }
";

fn codes(body: &str) -> Vec<String> {
    diag_codes(&format!("{HEAD}\n{body}"))
}

#[test]
fn a_place_in_a_parameter_that_is_lent_can_be_returned() {
    for fine in [
        "fn f(s: &mut Shop) -> &mut i64 { &mut s.count }",
        "fn f(s: &mut Shop) -> &mut vec<string> { &mut first(s).tags }",
        "fn f(s: &mut Shop) -> option<&mut vec<string>> { find(s, 1).map(|i| &mut i.tags) }",
        "fn f(s: &mut Shop) -> result<&mut Item, string> { find(s, 1).ok_or(\"none\") }",
        "fn f(s: &mut Shop) -> option<&mut Item> { let i = find(s, 1)?; some(i) }",
        "fn f(i: &mut Item) -> &mut Item { match i.next { some(n) => f(n), none => i } }",
        "fn f(s: &mut Shop) -> option<&mut Item> { s.items.last_mut() }",
    ] {
        assert_eq!(codes(fine), Vec::<String>::new(), "{fine}");
    }
}

#[test]
fn a_place_that_is_gone_when_the_function_returns_is_refused() {
    for wrong in [
        "fn f() -> &mut i64 { let mut n = 1; &mut n }",
        "fn f(n: i64) -> &mut i64 { let mut m = n; let x = &mut m; x }",
        "fn f(s: Shop) -> option<&mut Item> { let mut own = s; find(&mut own, 1) }",
        "fn f(s: &mut Shop) -> &mut i64 { let mut n = 1; either(&mut s.count, &mut n) }",
        "fn f(s: &mut Shop) -> option<&mut Item> { let mut own = Shop { items: [], count: 0 }; own.items.get_mut(0) }",
        "fn f(s: &mut Shop) -> option<&mut i64> { let mut n = 1; find(s, 1).map(|i| &mut n) }",
    ] {
        assert!(!codes(wrong).is_empty(), "accepted: {wrong}");
    }
}

#[test]
fn what_is_lent_to_a_call_stays_lent_as_long_as_its_result_is_used() {
    let refused = [
        "let i = first(&mut s); s.items.clear(); i.id = 1;",
        "let i = first(&mut s); print(s.count); i.id = 1;",
        "let i = first(&mut s); let j = first(&mut s); i.id = 1; j.id = 2;",
        "if let some(i) = find(&mut s, 1) { s.items.clear(); i.id = 2; }",
        "let i = find(&mut s, 1); s.items.clear(); if let some(x) = i { x.id = 2; }",
        "let i = find(&mut s, 1).unwrap(); s = Shop { items: [], count: 0 }; print(i.id);",
        "let mut n = 1; let x = either(&mut n, &mut s.count); s.count = 3; x += 1;",
        "let t = &mut first(&mut s).tags; s.items.pop(); t.push(\"x\");",
    ];
    for body in refused {
        let got = codes(&format!(
            "fn main() {{ let mut s = Shop {{ items: [], count: 0 }}; {body} }}"
        ));
        assert!(got.contains(&"E0404".to_string()), "{got:?} for {body}");
    }
    let accepted = [
        "let i = first(&mut s); i.id = 1; s.items.clear();",
        "if let some(i) = find(&mut s, 1) { i.id = 2; } s.items.clear();",
        "match find(&mut s, 1) { some(i) => { i.id = 2; } none => { s.items.clear(); } }",
        "first(&mut s).id = 3; first(&mut s).tags.push(\"x\"); s.count += 1;",
        "let mut n = 1; let x = either(&mut n, &mut s.count); x += 1; s.count = 3; print(n);",
    ];
    for body in accepted {
        let got = codes(&format!(
            "fn main() {{ let mut s = Shop {{ items: [], count: 0 }}; {body} }}"
        ));
        assert_eq!(got, Vec::<String>::new(), "{body}");
    }
}

#[test]
fn places_are_not_kept_anywhere() {
    for wrong in [
        "struct Keeps { item: &mut Item }",
        "fn f(s: &mut Shop) -> vec<&mut Item> { [] }",
        "fn f(s: &mut Shop) { let all = [first(s)]; }",
        "fn f(s: &mut Shop) { let mut all = []; all.push(first(s)); }",
        "fn f(s: &mut Shop) { let mut m = new_map(); m[1] = first(s); }",
    ] {
        assert!(!codes(wrong).is_empty(), "accepted: {wrong}");
    }
}

#[test]
fn a_variable_moves_on_only_within_what_it_started_with() {
    let list = "struct Node { value: i64, next: option<Node> }\n";
    let accepted = [
        "fn f(head: &option<Node>) -> i64 { let mut at = &head; let mut n = 0; while let some(x) = at { n += x.value; at = &x.next; } n }",
        "fn f(head: &mut option<Node>) { let mut at = &mut head; while let some(x) = at { at = &mut x.next; } *at = some(Node { value: 1, next: none }); }",
        "fn f(a: &option<Node>, b: &option<Node>) -> bool { let mut at = &a; if a.is_none() { at = &b; } at.is_some() }",
    ];
    for fine in accepted {
        assert_eq!(
            diag_codes(&format!("{list}{fine}")),
            Vec::<String>::new(),
            "{fine}"
        );
    }
    let refused = [
        "fn f(a: &option<Node>) -> bool { let mut at = &a; if a.is_none() { let b: option<Node> = none; at = &b; } at.is_some() }",
        "fn main() { let mut a: vec<Node> = []; let b: vec<Node> = []; let mut at = &b; for _ in 0..2 { a.push(Node { value: 1, next: none }); print(at.len()); at = &a; } }",
        "fn main() { let mut a = [\"x\", \"y\"]; let mut at = &mut a[0]; at = &mut a[1]; a.clear(); at.push('z'); }",
    ];
    for wrong in refused {
        assert!(
            !diag_codes(&format!("{list}{wrong}")).is_empty(),
            "accepted: {wrong}"
        );
    }
}

#[test]
fn a_variable_is_in_the_way_only_of_what_it_has_come_to() {
    let start = "let mut a = [1]; let mut b = [[2], [3]]; let mut at = &mut a;";
    for fine in [
        "b.push([4]); at = &mut b[0]; at.push(1);",
        "for part in &mut b { at = &mut part; } at.push(1);",
        "let mut to = &mut b[0]; std::mem::swap(&mut at, &mut to); at.push(1); to.push(2); at.push(3);",
    ] {
        let src = format!("fn main() {{ {start} {fine} print(a, b); }}");
        assert_eq!(diag_codes(&src), Vec::<String>::new(), "{fine}");
    }
    for wrong in [
        "at = &mut b[0]; b.push([4]); at.push(1);",
        "for i in 0..3 { b.push([4]); at.push(i); at = &mut b[0]; }",
        "let mut to = &mut b[0]; std::mem::swap(&mut at, &mut to); b.push([4]); at.push(1);",
    ] {
        let src = format!("fn main() {{ {start} {wrong} print(a, b); }}");
        assert_eq!(diag_codes(&src), ["E0404"], "{wrong}");
    }
    // What another variable came to stand in counts as well.
    let through = "let mut to = &mut b[0]; to = &mut c[0]; at = &mut to; c.push([6]); at.push(1);";
    let before = format!("fn main() {{ let mut c = [[5]]; {start} {through} print(a, b); }}");
    assert_eq!(diag_codes(&before), ["E0404"]);
    let after = format!("fn main() {{ {start} let mut c = [[5]]; {through} print(a, b); }}");
    assert_eq!(diag_codes(&after), ["E0403"]);
}

#[test]
fn a_reference_is_not_taken_out_of_its_variable() {
    let src = "fn main() { let mut a = 1; let mut b = 2; let mut p = &mut a; let q = std::mem::replace(&mut p, &mut b); *q += 1; print(a, b); }";
    assert_eq!(diag_codes(src), ["E0002"]);
    let src = "fn main() { let mut p = some((1, 2)); if let some((mut a, mut b)) = &mut p { std::mem::swap(&mut a, &mut b); *a += 1; } print(p); }";
    assert_eq!(diag_codes(src), ["E0403", "E0403"]);
}

#[test]
fn a_change_of_a_copy_that_was_meant_for_the_place_is_not_repaired_silently() {
    let src = "fn f(n: &mut option<i64>) { let x = match n { some(v) => v, none => { return; } }; x += 1; }\n\nfn main() { let mut n = some(1); f(&mut n); print(n); }\n";
    let project = project_from(src).expect("it parses");
    let found = check_project(&project);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].fix.is_none() && found[0].message.contains("copy"),
        "{found:?}"
    );
}

#[test]
fn a_part_of_a_list_is_looked_at_as_long_as_its_variable_is_used() {
    let start = "let mut v = [\"a\".to_string(), \"b\".to_string(), \"c\".to_string()];";
    let main = |body: &str| format!("fn main() {{ {start} {body} }}");
    for fine in [
        "let mut r = &v; r = &r[1..]; print(r); v.push(\"d\".to_string()); print(v);",
        "let mut r = &v[1..]; let n = r[0].len(); r = &r[1..]; print(n, r);",
        "let mut r = &v; let mut q = &v; q = &r[1..]; r = &r[2..]; print(q, r);",
        "let w = [\"x\".to_string()]; let mut r = &v; r = &w[1..]; print(r);",
        // What is gone before the variable is copied.
        "let mut r = &v; if v.len() > 1 { let w = [\"x\".to_string()]; r = &w[1..]; } print(r);",
        "let mut r = &v; r = if r.len() > 1 { &r[1..] } else { r }; print(r); v.push(\"d\".to_string()); print(v);",
        "let mut r = &[]; v.push(\"d\".to_string()); r = &v[1..]; print(r); v.pop(); print(v);",
    ] {
        assert_eq!(diag_codes(&main(fine)), Vec::<String>::new(), "{fine}");
    }
    for wrong in [
        "let mut r = &v; r = &r[1..]; v.push(\"d\".to_string()); print(r);",
        "let mut r = &v; r = &r[1..]; drop(v); print(r);",
        "let mut r = &v; for i in 0..2 { v.pop(); r = &r[1..]; print(i, r); }",
        "let mut r = &v; let x = &r[0]; r = &r[1..]; print(x, r);",
        "let mut r = &v; for x in r { r = &r[1..]; print(x); }",
        "let mut r = &v; r = if r.len() > 1 { &r[1..] } else { r }; v.pop(); print(r);",
        "let mut r = if v.len() > 1 { &v[1..] } else { &v }; v.pop(); r = &r[1..]; print(r);",
        "let mut r = &[]; r = &v[1..]; v.pop(); print(r);",
        "let mut r = &v; let x = &r[0]; r = match r.len() { 0 => r, _ => &r[1..] }; print(x, r);",
    ] {
        assert_eq!(diag_codes(&main(wrong)), ["E0404"], "{wrong}");
    }
}
