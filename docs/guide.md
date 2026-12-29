# Graft for those who know Rust

Write Rust, only shorter: no traits, `impl`, macros, lifetimes, `*`, `.iter()` or `.collect()`, and the only
integer is `i64`. What this page does not mention is as in Rust. A block with one statement stands on
one line. The compiler takes milliseconds and says what is wrong, so write everything first and then
check all of it at once.

```rust
enum Shape { Dot, Circle(f64), Box(f64, f64) }

fn area(s: &Shape) -> f64 {
    match s {
        Shape::Dot => 0.0,
        Shape::Circle(r) => f64::PI * r * r,
        Shape::Box(w, h) => w * h,
    }
}

fn number(s: &string) -> result<i64, string> {
    let some(n) = s.parse_i64() else { return err("{s} is no number"); };
    ok(n)
}

fn main() {
    let [n, m] = read_ints(2);
    let grid = (0..n).map(|_| read_ints(m));
    let mut count = new_map();
    for w in "b a b".words() { count[w] += 1; }
    for i, (w, k) in count.entries().sorted() { print("{i}: {w:>3} {k}"); }
    let mut f = big(1);
    for i in 2..=n { f *= i; }
    let mut todo = [(3, "c"), (1, "a")].to_heap();
    todo.push((2, "b"));
    while let some((d, name)) = todo.pop() { print(d, name, grid[0][1..], f); }
    if let err(why) = number("x1") { print("{why} {area(Shape::Box(1.0, 2.0)):.2}"); }
}
```

- `f(x)` is `x.f()`. A parameter `&T` looks, `&mut T` changes (pass `&mut x`), `T` takes over: `x.clone()`.
  Lists are lent as `&[T]`. Nothing borrowed is returned or stored.
- `[1, 2]`, `[0; n]`, `[]` are `vec`s; `v[a..b]` copies. `'a'` is 97 and `s[i]` a byte, both `i64`.
- `m[k]` stops on a missing key, but `m[k] += 1` and `m[k].push(x)` start it from 0, `""`, `[]`.
- Lambdas only look at what is around them. `match` has no guards and looks one level deep.
- Functions other than `main` that print or read say `uses io` after the result.
- Every type can be compared, sorted, hashed, cloned and printed.

Lists have the functions of Rust's lists and iterators, and give lists: `v.map(f).filter(g)`. Others:
`sort_by(|a, b| a < b) sorted sum min max join counts to_set to_map to_heap combinations(k)
permutations lower_bound(x) shuffle`; `min max` are values, `first last pop find position` options.
Ranges, strings, `new_map() new_set() new_heap() new_deque()` likewise: `ints words lines chars trim
to_i64`, `keys values entries get get_or(k, 0) contains insert remove`. Numbers: `to_f64 to_i64 abs pow
gcd lcm isqrt pow_mod(b, e, m) mul_mod(a, b, m) rem_euclid is_prime primes(n) divisors digits random(n)
big`, `factors` as `[(prime, exponent)]`. Input: `read_int read_float read_word read_ints(n)
read_floats(n) read_input() -> string`, `read_line() -> option<string>`.
