# Graft

Graft reads ordinary Rust, traits, closures, threads and the names of `std` included (but no crates
and no macros of your own), and lets you leave out most of what Rust asks for: `use`, `&` and `*`,
`mut`, `.clone()`, `.iter()`, `.collect()`, types of variables, `unwrap` of input. What you know of Rust
holds here, so nothing has to be tried out first. Write the shortest thing that is clear.

```rust
fn dist(a: &[f64], b: &[f64]) -> f64 { (a[0] - b[0]).hypot(a[1] - b[1]) }

fn main() {
    let [n, m] = read_ints(2);
    let grid = (0..n).map(|_| read_ints(m));
    let points = (0..n).map(|_| read_floats(2));
    let far = points.map(|p| dist(p, points[0])).max();
    let mut count = new_map();
    for w in read_word().split(",") { count[w] += 1; }
    for (w, k) in count.entries().sorted() { print("{w:>3} {k}"); }
    print(n, grid[0].sum(), grid[n - 1][1..], "{far:.2}");
    let mut f = big(1);
    for i in 2..=n { f *= i; }
    print(f, f.to_string().len());
}
```

Lists and ranges have what iterators have and give lists at once. `max min` give the value, `first last
pop find position read_line` an option. To change an entry a map lacks adds it: `count[w] += 1` starts
from 0, `groups[k].push(x)` from `[]`. To read one that may be missing use `get`. There are `new_set()
new_deque() new_heap()` too, a heap with the least first. A whole number is an `i64`, `big` has no end.
`let n: i64 = s.parse();` reads a number. `print` puts spaces between its values, and shows a list as
`[1, 2]`. `s[i]` is a byte, `s[a..b]` a copy. `write_file(path, text)` and `read_file(path)` give a
`result`.

Built with optimisation, a billion plain steps take about a second, and a million insertions into a
map, a `BTreeMap` or a heap, or sorting a million values, about half a second or less.

Any type goes to JSON and back without a derive, and a server, other programs and dates need no crate:

```rust
struct Task { id: i64, title: String }

fn main() -> Result<(), String> {
    let mut tasks: Vec<Task> = read_file("tasks.json").map_err(|e| e.to_string()).and_then(|t| from_json(t)).unwrap_or([]);
    let done = Command::new("git").args(["log", "-1"]).output()?;
    print(String::from_utf8_lossy(&done.stdout), DateTime::now().year, args().len());
    serve("127.0.0.1:8080", |req| match (req.method, req.path) {
        ("GET", "/tasks") => json(to_json(tasks)),
        ("POST", "/tasks") => {
            let title = parse_json(req.body).unwrap_or(Value::Null)["title"].str();
            tasks.push(Task { id: tasks.len() + 1, title });
            write_file("tasks.json", to_json(tasks)).unwrap();
            text("added").with_status(201)
        }
        _ => not_found(),
    });
    Ok(())
}
```

`http_get(url)?.body` fetches, `walk(folder)?` lists all files below, `list.par_map(f)` is `map` on all
cores. `graft guide examples` lists ready programs.

More functions: `read_int read_float read_input lines words ints(text) chars digits sorted
sort_by_key unique counts to_set to_map to_heap join combinations(k) permutations lower_bound(x)
random(n) shuffle gcd lcm isqrt pow_mod(b, e, m) mul_mod(a, b, m) is_prime primes(n) divisors`, and
`factors` as `[(prime, exponent)]`.
