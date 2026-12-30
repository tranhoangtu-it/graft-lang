mod work {
    pub fn solve(n: i32) -> i32 {
        fn go(n: i32) -> i32 {
            if n <= 0 {
                0
            } else {
                n + go(n - 1)
            }
        }
        const BASE: i32 = 10;
        struct S {
            v: i32,
        }
        let s = S { v: go(n) };
        s.v + BASE
    }
    pub fn other(n: i32) -> i32 {
        fn go(n: i32) -> i32 {
            n * 2
        }
        const BASE: i32 = 20;
        struct S {
            v: i32,
            w: i32,
        }
        let s = S { v: go(n), w: 1 };
        s.v + s.w + BASE
    }
}
fn go(n: i32) -> i32 {
    n - 1
}
fn solve(n: i32) -> i32 {
    fn go(n: i32) -> i32 {
        n * 100
    }
    go(n)
}
fn main() {
    println!(
        "{} {} {} {}",
        work::solve(4),
        work::other(4),
        go(4),
        solve(4)
    );
}
