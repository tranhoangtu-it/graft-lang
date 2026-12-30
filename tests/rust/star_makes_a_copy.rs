// `*x` where a value goes is a copy, whatever the type: what `x` stands for stays as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Board {
    cells: [i32; 3],
    k: i32,
}

#[derive(Clone, Copy, Debug)]
struct Named {
    name: &'static str,
    n: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Square {
    Empty,
    One(u8),
    Two([u8; 2]),
}

struct Dropped(i32);

impl Drop for Dropped {
    fn drop(&mut self) {
        println!("drop {}", self.0);
    }
}

fn elements() {
    let mut g = vec![[1, 2, 3], [4, 5, 6]];
    for row in g.iter_mut() {
        let mut t = *row;
        t.reverse();
        println!("{:?} {:?}", t, row);
    }
    for row in g.iter_mut() {
        let old = *row;
        for i in 0..3 {
            row[i] = old[(i + 1) % 3];
        }
    }
    println!("{:?}", g);
    let mut boards = vec![Board { cells: [0; 3], k: 1 }; 2];
    for b in &mut boards {
        let mut next = *b;
        next.cells[0] = 5;
        next.k += 1;
        b.cells[1] = next.k;
        println!("{:?} {:?} {}", next, b, next == *b);
    }
    let mut names = vec![Named { name: "a", n: 1 }, Named { name: "b", n: 2 }];
    for x in names.iter_mut() {
        let mut y = *x;
        y.name = "changed";
        y.n *= 100;
        println!("{:?} {:?}", x, y);
    }
    println!("{:?}", names);
}

fn in_other_values() {
    let mut a = [1, 2, 3];
    let r = &mut a;
    let mut last = Some(*r);
    let mut pair = (*r, 1);
    let mut list = [*r, [0; 3]];
    let mut history = vec![*r];
    r[0] = 9;
    history.push(*r);
    let mut other = Vec::new();
    other.push(*r);
    r[1] = 8;
    if let Some(x) = last.as_mut() {
        x[2] = 7;
    }
    pair.0[2] = 6;
    list[0][2] = 5;
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", last, pair, list, history, other, r);
    let mut chosen = if r[0] > 0 { *r } else { [0; 3] };
    chosen[0] = 0;
    let kept = {
        let mut c = *r;
        c.sort();
        c
    };
    let first = loop {
        r[0] += 1;
        if r[0] > 11 {
            break *r;
        }
    };
    r[0] = 0;
    println!("{:?} {:?} {:?} {:?}", chosen, kept, first, a);
}

fn found_in_options() {
    let mut a = Some([1, 2, 3]);
    if let Some(b) = a.as_mut() {
        let mut c = *b;
        c[2] = 0;
        b[0] = 3;
        println!("{:?} {:?}", b, c);
    }
    let mut t = match a.as_mut() {
        Some(r) => *r,
        None => [0; 3],
    };
    t[0] = 9;
    println!("{:?} {:?}", t, a);
    let mut v = vec![Some([1, 2]), None];
    for o in v.iter_mut() {
        let mut c = *o;
        if let Some(x) = c.as_mut() {
            x[0] = 9;
        }
        println!("{:?} {:?}", c, o);
        *o = None;
        println!("{:?} {:?}", c, o);
    }
}

fn through_moving_references() {
    let mut v = vec![[1, 2], [3, 4]];
    let mut p = &mut v[0];
    let a = Some(*p);
    let b = [*p; 2];
    p[0] = 8;
    let c = *p;
    let mut d = c;
    d[1] = 0;
    p = &mut v[1];
    p[1] = 0;
    let e = if a.is_some() { *p } else { d };
    p[0] = 6;
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", a, b, c, d, e, v);
    let mut q = &v[0];
    let mut f = *q;
    f[0] = 9;
    q = &v[1];
    let mut g = *q;
    g[0] = 7;
    f = *q;
    f[1] = 1;
    println!("{:?} {:?} {:?} {:?}", f, g, q, v);
}

fn tried(b: &mut Board, depth: i32) -> i32 {
    if depth == 0 {
        return b.cells.iter().sum::<i32>() + b.k;
    }
    let mut best = 0;
    for i in 0..3 {
        let saved = *b;
        b.cells[i] += depth;
        b.k -= i as i32;
        best = best.max(tried(b, depth - 1));
        *b = saved;
    }
    best
}

fn swapped<T: Copy>(x: &mut T, y: T) -> (T, T) {
    let old = *x;
    *x = y;
    (old, *x)
}

fn changed_cells() {
    let mut g = vec![vec![Square::Empty; 2]; 2];
    for _ in 0..2 {
        for row in g.iter_mut() {
            for c in row.iter_mut() {
                let was = *c;
                *c = match was {
                    Square::Empty => Square::One(1),
                    Square::One(n) => Square::Two([n, n]),
                    other => other,
                };
                print!("{:?}>{:?} ", was, c);
            }
        }
    }
    println!();
}

// What is in a box is not copied: it moves out, and its end comes once.
fn out_of_boxes() {
    let d = *Box::new(Dropped(1));
    let b = Box::new(Dropped(2));
    let e = *b;
    for x in vec![Box::new(Dropped(3)), Box::new(Dropped(4))] {
        let y = *x;
        println!("in {}", y.0);
    }
    println!("{} {}", d.0, e.0);
}

fn main() {
    elements();
    in_other_values();
    found_in_options();
    through_moving_references();
    let mut b = Board { cells: [1, 0, 2], k: 3 };
    println!("{} {:?}", tried(&mut b, 3), b);
    let mut a = [1, 2];
    println!("{:?} {:?}", swapped(&mut a, [3, 4]), a);
    let mut s = "x";
    println!("{:?} {}", swapped(&mut s, "y"), s);
    changed_cells();
    out_of_boxes();
}
