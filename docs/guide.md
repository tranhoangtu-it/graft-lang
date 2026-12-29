# Graft for those who know Rust

Write what you would write in Rust, only shorter. There are no traits, `impl` blocks, macros,
lifetimes or integers of other sizes, and nothing needs `*` or `.iter()`.

```rust
struct Point { x: i64, y: i64 }

enum Shape { Dot, Circle(f64), Box(f64, f64) }

fn area(s: &Shape) -> f64 {
    match s {
        Shape::Dot => 0.0,
        Shape::Circle(r) => f64::PI * r * r,
        Shape::Box(w, h) => w * h,
    }
}

fn number(s: &string) -> result<i64, string> {
    let some(n) = s.parse_i64() else { return err("no number: " + s); };
    ok(n)
}

fn show(names: &[string]) uses io { print(names.len(), names.join(", ")); }

fn main() {
    let mut count = new_map();
    for w in read_input().words() { count[w] += 1; }
    let mut pairs = count.entries();
    pairs.sort_by_key(|(w, n)| (-n, w.clone()));
    for i, (w, n) in pairs { print("{i:>3} {w} {to_f64(n) / 2.0:.1}%"); }
    let odd = (1..=9).filter(|i| i % 2 == 1).map(|i| i * i);
    print(odd.sum(), odd.max(), odd[1..3], area(Shape::Box(2.0, 3.0)));
    let (mut a, mut b) = (84, 36);
    while b != 0 { (a, b) = (b, a % b); }
    let mut near: map<(i64, i64), vec<i64>> = new_map();
    near[(a, 1)].push(7);
    let mut next = [(3, "c"), (1, "a")].to_heap();
    next.push((2, "b"));
    while let some((d, name)) = next.pop() { print(d, name); }
    match number("x1") {
        ok(n) => print(n),
        err(why) => print(why),
    }
}
```

- **Types**: `i64` (wraps around), `f64`, `bool`, `string`, `vec<T>`, `map<K, V>`, `set<T>`,
  `heap<T>`, `deque<T>`, `option<T>`, `result<T, E>`, tuples, `fn(A) -> B`. `[1, 2]`, `[0; n]` and
  `[]` are lists. `'a'` is the number 97 and `s[i]` a byte of a string. Conversions: `to_f64(n)`,
  `to_i64(x)`, `to_string(x)`, also `"12".to_i64()`.
- **Functions**: `f(x)` and `x.f()` are the same. Every type can be compared, ordered, hashed, cloned
  and printed, also in a generic function `fn f<T>(x: &T)` without bounds. Functions other than `main`
  that print or read say `uses io`.
- **Lending**: a parameter `&T` looks at a value (pass `x`), `&mut T` changes it (pass `&mut x`, or
  call `x.f()`), and `T` takes it over; `clone(x)` makes a copy. Lists are lent as `&[T]`. A borrow is
  never returned or stored.
- **Lambdas** are written where a function is called, and only look at the variables around them. To
  add something up, use a `for` loop or `fold`.
- **`match`** looks one level deep and has no `if` guards: `some((a, b))`, `1 | 2`, `'a'..='z'`, `_`.
- `m[key]` stops the program if the key is missing, unless it is being changed. `m.get(key)` gives an
  `option`, `m.get_or(key, 0)` a value. `print` puts spaces between values. `"{x}"` is filled in by
  `print`, `format`, `panic` and `assert` only. `print_text(s)` does not end the line.

**Input**: `read_input()`, `read_line() -> option`, `s.ints()`, `s.floats()`, `args()`.
**Lists**: `push pop insert remove append truncate clear swap reverse sort sort_by(|a, b| a < b)
sort_by_key sorted rev first last contains index_of slice map filter filter_map flat_map fold any all
count find position sum product min max min_by_key max_by_key zip enumerate chunks windows flatten
dedup retain partition join to_set to_map to_heap`; `first last pop find position` give an `option`,
`min max` the value.
**Ranges** `(a..b)`: `rev step_by map filter fold any all count find sum product to_vec`.
**Strings**: `split lines words chars codes trim replace repeat starts_with ends_with contains
index_of push push_char append to_upper to_lower rev count pad_start pad_end parse_i64 parse_f64`.
**Maps** (`new_map()`): `keys values entries get get_or contains insert remove`. **Sets** (`new_set()`):
`insert contains remove to_vec union intersection difference`. **Heaps** (`new_heap()`, the least
first): `push pop peek`. **Deques** (`new_deque()`): `push_back push_front pop_back pop_front front back
to_vec`. All of them have `len is_empty clear`.
**Numbers**: `abs min max clamp pow gcd lcm pow_mod(b, e, m) mul_mod(a, b, m) is_prime isqrt
rem_euclid digits count_ones trailing_zeros i64::MAX`; `sqrt floor ceil round sin cos atan2 exp ln
f64::PI`.
