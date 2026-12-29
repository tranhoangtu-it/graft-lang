use std::io::*;

type Point = (f64, f64);

#[derive(Clone, Copy)]
struct Circle {
    c: Point,
    r: f64,
}

fn dist(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn outside(o: Circle, p: Point) -> bool {
    dist(o.c, p) > o.r + 1e-9
}

fn diametral(a: Point, b: Point) -> Circle {
    Circle { c: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), r: dist(a, b) / 2.0 }
}

fn circum(a: Point, b: Point, c: Point) -> Circle {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (cx, cy) = (c.0 - a.0, c.1 - a.1);
    let d = 2.0 * (bx * cy - by * cx);
    let scale = (bx * bx + by * by).max(cx * cx + cy * cy);
    if d.abs() <= 1e-13 * scale {
        // collinear: the two farthest apart decide
        let mut best = diametral(a, b);
        for o in [diametral(a, c), diametral(b, c)] {
            if o.r > best.r {
                best = o;
            }
        }
        return best;
    }
    let b2 = bx * bx + by * by;
    let c2 = cx * cx + cy * cy;
    let ux = (cy * b2 - by * c2) / d;
    let uy = (bx * c2 - cx * b2) / d;
    let o = (a.0 + ux, a.1 + uy);
    Circle { c: o, r: dist(o, a).max(dist(o, b)).max(dist(o, c)) }
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace();
    let n: usize = it.next().unwrap().parse().unwrap();
    let mut p: Vec<Point> = Vec::new();
    for _ in 0..n {
        let x: f64 = it.next().unwrap().parse().unwrap();
        let y: f64 = it.next().unwrap().parse().unwrap();
        p.push((x, y));
    }
    let mut seed = 88172645463325252u64;
    for i in (1..n).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        p.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    let mut o = Circle { c: p[0], r: 0.0 };
    for i in 1..n {
        if !outside(o, p[i]) {
            continue;
        }
        o = Circle { c: p[i], r: 0.0 };
        for j in 0..i {
            if !outside(o, p[j]) {
                continue;
            }
            o = diametral(p[i], p[j]);
            for k in 0..j {
                if outside(o, p[k]) {
                    o = circum(p[i], p[j], p[k]);
                }
            }
        }
    }
    println!("{:.6}", o.r);
}
