use std::io::Read;

#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[derive(Clone, Copy)]
struct Circle {
    center: Point,
    r: f64,
}

fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn inside(c: Circle, p: Point) -> bool {
    dist(c.center, p) <= c.r + 1e-9
}

fn diameter(a: Point, b: Point) -> Circle {
    let center = Point { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 };
    Circle { center, r: dist(a, b) / 2.0 }
}

fn circumcircle(a: Point, b: Point, c: Point) -> Circle {
    let (bx, by) = (b.x - a.x, b.y - a.y);
    let (cx, cy) = (c.x - a.x, c.y - a.y);
    let d = 2.0 * (bx * cy - by * cx);
    if d.abs() <= 1e-12 * (bx.hypot(by) * cx.hypot(cy)) {
        // on one line: the two farthest points decide
        let mut best = diameter(a, b);
        for cand in [diameter(a, c), diameter(b, c)] {
            if cand.r > best.r {
                best = cand;
            }
        }
        return best;
    }
    let b2 = bx * bx + by * by;
    let c2 = cx * cx + cy * cy;
    let ux = (cy * b2 - by * c2) / d;
    let uy = (bx * c2 - cx * b2) / d;
    let center = Point { x: a.x + ux, y: a.y + uy };
    let r = dist(center, a).max(dist(center, b)).max(dist(center, c));
    Circle { center, r }
}

fn main() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mut it = s.split_whitespace();
    let n: usize = it.next().unwrap().parse().unwrap();
    let mut pts = Vec::with_capacity(n);
    for _ in 0..n {
        let x: f64 = it.next().unwrap().parse().unwrap();
        let y: f64 = it.next().unwrap().parse().unwrap();
        pts.push(Point { x, y });
    }
    let mut seed = 0x9E3779B97F4A7C15u64;
    for i in (1..n).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        pts.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    let mut c = Circle { center: pts[0], r: 0.0 };
    for i in 1..n {
        if inside(c, pts[i]) {
            continue;
        }
        c = Circle { center: pts[i], r: 0.0 };
        for j in 0..i {
            if inside(c, pts[j]) {
                continue;
            }
            c = diameter(pts[i], pts[j]);
            for k in 0..j {
                if !inside(c, pts[k]) {
                    c = circumcircle(pts[i], pts[j], pts[k]);
                }
            }
        }
    }
    println!("{:.6}", c.r);
}
