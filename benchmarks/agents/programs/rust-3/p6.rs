use std::io::*;

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
struct Circle {
    center: Point,
    radius: f64,
}

fn distance(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn contains(c: Circle, p: Point) -> bool {
    distance(c.center, p) <= c.radius + 1e-8
}

fn across(a: Point, b: Point) -> Circle {
    let center = Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 };
    Circle { center, radius: distance(a, b) / 2.0 }
}

fn through(a: Point, b: Point, c: Point) -> Circle {
    let (bx, by, cx, cy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
    let d = 2.0 * (bx * cy - by * cx);
    let longest = distance(a, b).max(distance(a, c)).max(distance(b, c));
    if d.abs() <= 1e-12 * longest * longest {
        let mut best = across(a, b);
        for other in [across(a, c), across(b, c)] {
            if other.radius > best.radius {
                best = other;
            }
        }
        return best;
    }
    let (bb, cc) = (bx * bx + by * by, cx * cx + cy * cy);
    let ux = (cy * bb - by * cc) / d;
    let uy = (bx * cc - cx * bb) / d;
    Circle { center: Point { x: a.x + ux, y: a.y + uy }, radius: ux.hypot(uy) }
}

fn main() {
    let mut s = String::new();
    stdin().read_to_string(&mut s).unwrap();
    let mut words = s.split_whitespace();
    let n: usize = words.next().unwrap().parse().unwrap();
    let mut number = || -> f64 { words.next().unwrap().parse().unwrap() };
    let mut p = Vec::with_capacity(n);
    for _ in 0..n {
        let x = number();
        let y = number();
        p.push(Point { x, y });
    }
    let mut seed = 0x9E3779B97F4A7C15u64;
    for i in (1..n).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        p.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    let mut c = Circle { center: p[0], radius: 0.0 };
    for i in 1..n {
        if contains(c, p[i]) {
            continue;
        }
        c = Circle { center: p[i], radius: 0.0 };
        for j in 0..i {
            if contains(c, p[j]) {
                continue;
            }
            c = across(p[i], p[j]);
            for k in 0..j {
                if !contains(c, p[k]) {
                    c = through(p[i], p[j], p[k]);
                }
            }
        }
    }
    println!("{:.6}", c.radius);
}
