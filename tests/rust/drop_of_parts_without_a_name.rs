// Compare with rustc: when a value with a function `drop` goes away.
#![allow(unused)]
struct Noisy(&'static str);

impl Drop for Noisy {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn tuple_underscore() {
    let pair = (Noisy("a2"), Noisy("a1"));
    let (first, _) = pair;
    println!("first {}", first.0);
    let (_, second) = (Noisy("b1"), Noisy("b2"));
    println!("second {}", second.0);
    println!("end");
}

struct Pair {
    a: Noisy,
    b: Noisy,
    c: Noisy,
}
fn struct_rest() {
    let two = Pair { a: Noisy("p-a"), b: Noisy("p-b"), c: Noisy("p-c") };
    let Pair { a, .. } = two;
    println!("field {}", a.0);
    let three = Pair { a: Noisy("q-a"), b: Noisy("q-b"), c: Noisy("q-c") };
    let Pair { b, c: _, .. } = three;
    println!("field {}", b.0);
    println!("end");
}

fn if_let_while_let() {
    let o = Some((Noisy("i1"), Noisy("i2")));
    if let Some((a, _)) = o {
        println!("if let {}", a.0);
    }
    println!("after if let");
    let mut stack = vec![(Noisy("w1"), Noisy("w2")), (Noisy("w3"), Noisy("w4"))];
    while let Some((_, b)) = stack.pop() {
        println!("while let {}", b.0);
    }
    println!("end");
}

fn loop_patterns() {
    let v = vec![(Noisy("a1"), Noisy("a2")), (Noisy("b1"), Noisy("b2")), (Noisy("c1"), Noisy("c2"))];
    for (x, _) in v {
        println!("x {}", x.0);
        if x.0 == "b1" {
            break;
        }
    }
    println!("after");
    let w = vec![(1, Noisy("w1")), (2, Noisy("w2"))];
    for (i, _) in w {
        println!("i {}", i);
    }
    for _ in vec![Noisy("u1"), Noisy("u2")] {
        println!("nothing of it");
    }
    println!("end");
}

fn nested_option() {
    let o: Option<Option<(Noisy, Noisy)>> = Some(Some((Noisy("1"), Noisy("2"))));
    if let Some(Some((a, _))) = o {
        println!("a {}", a.0);
    }
    println!("mid");
    let r: Result<(Noisy, i32), (i32, Noisy)> = Err((3, Noisy("err")));
    match r {
        Ok((n, _)) => println!("ok {}", n.0),
        Err((k, _)) => println!("err {}", k),
    }
    println!("end");
}

fn value_match() {
    let p = (Noisy("a"), Noisy("b"));
    let kept = match p {
        (a, _) => a,
    };
    println!("kept {}", kept.0);
    let q = (Noisy("c"), Noisy("d"));
    let n = {
        let (_, d) = q;
        d
    };
    println!("n {}", n.0);
}

fn take(n: Noisy) {
    println!("took {}", n.0);
}
fn move_in_branch() {
    for k in 0..2 {
        let p = (Noisy("a"), Noisy("b"));
        if k == 0 {
            let (x, _) = p;
            take(x);
        } else {
            let (_, y) = p;
            take(y);
        }
        println!("end of round {}", k);
    }
}

fn array_pattern() {
    let arr = [Noisy("1"), Noisy("2"), Noisy("3")];
    let [a, _, c] = arr;
    println!("a {} c {}", a.0, c.0);
}

struct P {
    a: Noisy,
    b: Noisy,
}
fn ref_patterns() {
    let t = (Noisy("t1"), Noisy("t2"));
    match t {
        (ref a, _) => println!("ref {}", a.0),
    }
    println!("after ref");
    let p = P { a: Noisy("pa"), b: Noisy("pb") };
    let P { ref a, .. } = p;
    println!("a {}", a.0);
    let o = Some(Noisy("o"));
    if let Some(ref n) = o {
        println!("n {}", n.0);
    }
    println!("after if let");
    let mut m = Some(Noisy("m"));
    if let Some(ref mut n) = m {
        n.0 = "m changed";
    }
    println!("after change");
    let (ref x, _) = t;
    println!("x {}", x.0);
}

enum Tree {
    Leaf(Noisy),
    Node(Box<Tree>, Noisy, Box<Tree>),
}
fn left(t: Tree) -> Noisy {
    match t {
        Tree::Leaf(n) => n,
        Tree::Node(l, _, _) => {
            println!("going left");
            left(*l)
        }
    }
}
fn box_patterns() {
    let t = Tree::Node(
        Box::new(Tree::Node(Box::new(Tree::Leaf(Noisy("ll"))), Noisy("l"), Box::new(Tree::Leaf(Noisy("lr"))))),
        Noisy("root"),
        Box::new(Tree::Leaf(Noisy("r"))),
    );
    let n = left(t);
    println!("found {}", n.0);
}

fn main() {
    println!("-- tuple underscore");
    tuple_underscore();
    println!("-- struct rest");
    struct_rest();
    println!("-- if let while let");
    if_let_while_let();
    println!("-- loop patterns");
    loop_patterns();
    println!("-- nested option");
    nested_option();
    println!("-- value match");
    value_match();
    println!("-- move in branch");
    move_in_branch();
    println!("-- array pattern");
    array_pattern();
    println!("-- ref patterns");
    ref_patterns();
    println!("-- box patterns");
    box_patterns();
}
