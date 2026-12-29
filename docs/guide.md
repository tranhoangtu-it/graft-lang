# Graft for those who know Rust

Write it as in Rust, only shorter: no traits, `impl`, macros, lifetimes, `*`, `.iter()` or other integers
than `i64`. A block with one statement stands on one line. Operators, `loop`, `while let`, `let .. else`
and `..=` are as you know them.

```rust
enum Shape { Dot, Circle(f64), Box(f64, f64) }

struct Node { name: string, next: vec<i64> }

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

fn add(nodes: &mut vec<Node>, name: string) { nodes.push(Node { name, next: [] }); }

fn main() {
    let [n, m] = read_ints(2);
    let grid = (0..n).map(|_| read_ints(m));
    print(n, m, grid.map(|row| row.sum()).max());
    let mut count = new_map();
    for w in "b a b".words() { count[w] += 1; }
    for i, (w, k) in count.entries().sorted() { print("{i}: {w:>3} {k}"); }
    print(360.factors().map(|(p, e)| if e > 1 { "{p}^{e}" } else { "{p}" }).join(" * "));
    let mut f = big(1);
    for i in (2..=n).rev() { f *= i; }
    let mut todo = [(3, "c"), (1, "a")].to_heap();
    todo.push((2, "b"));
    while let some((d, name)) = todo.pop() { print(d, name); }
    let mut near: map<(i64, i64), vec<i64>> = new_map();
    near[(n, 1)].push(7);
    let (mut a, mut b) = (84, 36);
    while b != 0 { (a, b) = (b, a % b); }
    if let err(why) = number("x1") { print("{why} {f} {area(Shape::Circle(1.0)):.3}"); }
}
```

- `f(x)` is `x.f()`. A parameter `&T` looks, `&mut T` changes (pass `&mut x`), `T` takes over: `x.clone()`.
  Lists are lent as `&[T]`. Nothing borrowed is returned or stored.
- `[1, 2]`, `[0; n]`, `[]` are `vec`s, and `v[a..b]` copies. `'a'` is 97, `s[i]` a byte: both are `i64`.
- `m[k]` stops on a missing key, but `m[k] += 1` and `m[k].push(x)` start it from 0, `""`, `[]`.
- Lambdas only look at what is around them. `match` has no guards and looks one level deep.
- Functions other than `main` that print or read say `uses io` after the result.
- Every type can be compared, sorted, hashed, cloned and printed, also a `T` without bounds.

Lists have what Rust has for them and its iterators, and `sort_by(|a, b| a < b) sorted sum min max join
counts to_set to_map to_heap combinations(k) permutations lower_bound(x) shuffle`. `min max` are values;
`first last pop find position` give an `option`. Ranges: `map filter fold any all count sum rev step_by
to_vec`. Strings: `split lines words chars ints floats trim replace rev count index_of parse_i64 to_i64`.
`new_map() new_set() new_heap() new_deque()`: `keys values entries get get_or(k, 0) contains insert remove
push pop push_back pop_front`. Numbers: `to_f64 to_i64 abs pow min gcd lcm isqrt pow_mod(b, e, m)
mul_mod(a, b, m) rem_euclid is_prime primes(n) factors divisors digits random(n) big sqrt`. Input:
`read_int read_float read_word read_ints(n) read_floats(n) read_input() -> string`, `read_line() ->
option<string>`.
