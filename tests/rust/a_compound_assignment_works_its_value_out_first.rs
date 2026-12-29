struct C {
    total: i64,
    calls: i64,
    v: Vec<i64>,
    at: usize,
    f: f64,
    big: u128,
}
impl C {
    fn digit(&mut self) -> i64 {
        self.total = 100;
        self.calls += 1;
        7
    }
    fn next(&mut self) -> i64 {
        self.at += 1;
        self.v[0] = 50;
        3
    }
    fn half(&mut self) -> f64 {
        self.f = 10.0;
        0.5
    }
    fn wide(&mut self) -> u128 {
        self.big = 1000;
        5
    }
    fn run(&mut self) {
        self.total += self.digit();
        self.total -= self.digit();
        self.total *= self.digit();
        self.v[self.at] += self.next();
        self.f += self.half();
        self.f *= self.half();
        self.big += self.wide();
        self.total = self.total + 1;
        self.total |= self.digit();
        println!(
            "{} {} {:?} {} {} {}",
            self.total, self.calls, self.v, self.at, self.f, self.big
        );
    }
}
fn bump(x: &mut i64) -> i64 {
    *x += 10;
    1
}
fn main() {
    let mut c = C {
        total: 1,
        calls: 0,
        v: vec![1, 2, 3],
        at: 0,
        f: 1.0,
        big: 1,
    };
    c.run();
    let mut x = 1;
    x += bump(&mut x);
    x -= bump(&mut x);
    println!("{x}");
    let mut t = (1, 2);
    t.0 += bump(&mut t.1);
    t.1 += bump(&mut t.1);
    println!("{:?}", t);
    let mut v = vec![1, 2, 3];
    let mut i = 0;
    v[i] += {
        i += 1;
        v[2] = 30;
        5
    };
    v[i] *= {
        v.push(4);
        2
    };
    println!("{:?} {i}", v);
    let mut s = String::from("a");
    s += &s.clone();
    let mut b = true;
    b &= {
        b = false;
        true
    };
    let mut u: u8 = 3;
    u += {
        u = 100;
        5
    };
    println!("{s} {b} {u}");
    let mut grid = vec![vec![0; 2]; 2];
    let mut k = 0;
    grid[k][k] += {
        k = 1;
        9
    };
    println!("{:?}", grid);
}
