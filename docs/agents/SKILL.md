---
name: graft
description: Write, check, test and run programs in Graft (.gft), a small compiled language that reads ordinary Rust and builds native executables for Windows and Linux. Use it when a project has .gft files, or when asked to write a program in Graft.
---

# Writing programs in Graft

## Install

`graft --version` says whether the compiler is there. These instructions are for version 1.0 and
later. If it is missing or older, install it with one of these, or build it from source with Rust.

```powershell
irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
```

```sh
curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
```

```sh
cargo install --git https://github.com/tranhoangtu-it/graft-lang
```

Ask the person you work for before you install anything on their machine.

## The loop

Write the program, then repeat these three commands until the output is what was asked for.

```sh
graft check --fix main.gft   # applies the fixes the compiler is sure of and lists what is left
graft test main.gft          # runs every function whose name starts with test_
graft run main.gft args      # builds and runs; the exit code is the program's
```

`main.gft` may also be a folder of `.gft` files. `graft build main.gft --release -o tool.exe`
writes the executable, and `--target linux` or `--target windows` says for which system.

Without a network, `graft guide` prints the page below, `graft guide list` the topics of the
language reference, `graft guide <topic>` one of them, and `graft guide examples` some forty
complete programs to start from, of which `graft guide examples <name>` prints one.

## How errors look

A compile error says what, where and, when the compiler knows, what to write instead. The exit
code is 1.

```text
error[E0101]: unknown variable `totl`
  --> totals.gft:5:11
  maybe: did you mean `total`?
```

A line with `maybe:` is a guess, which `--fix` leaves to you. With `--json` every error comes as an
object with its code, its place and, where there is one, a patch that `graft patch` applies.

A program that fails while it runs stops with exit code 101 and names the line.

```text
error: index 6 is out of range for length 2
  at oob.gft:3 in main
```

A failed test looks like this, and the exit code of `graft test` is 1.

```text
FAILED test_double
    error: left is 12, right is 8
      at tt.gft:5 in test_double
0 passed, 1 failed
```

## The language in one page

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
