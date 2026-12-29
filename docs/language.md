# The Graft language

The whole language on one page, so that it can be pasted into an agent's context. `tests/docs.rs`
compiles and runs every program below. A much shorter page, [guide.md](guide.md), is enough for who
knows Rust and wants to write a program. How to work with the compiler from a program, with patches
and a session that stays open, is described in [protocol.md](protocol.md).

## A program

```rust
// A comment stands above the thing it describes.
const LIMIT: i64 = 3;

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn main() {
    for i in 1..=LIMIT { print("gcd of {i * 12} and 18 is {gcd(i * 12, 18)}"); }
}
```

A project is one `.gft` file or a folder of them, and it needs one `fn main()`. Statements run from
top to bottom, and the last expression of a function is what it returns.

Graft reads most of what Rust writes. `println!("{}", x)`, `let mut v: Vec<usize> = Vec::new();`,
`v.iter().map(|x| x * 2).collect::<Vec<_>>()`, `impl Point { fn new() -> Self { .. } }` and
`use std::collections::HashMap;` are understood, with the meaning they have there. There is one way
to write a program down, though, the one `graft fmt` produces, and it leaves out what the compiler
can work out by itself: imports, borrows of values that are only looked at, `.iter()` and
`.collect()`, `pub`, `#[derive(..)]`, bounds, lifetimes and the `*` in front of a borrowed variable.
The programs on this page are in that form.

What is plain is read as it is meant. When a `mut` is missing, when a value has to be copied because
it is used again later, or when a function that prints doesn't say so, `graft` goes on and names the
line in a note. `graft fix` writes it into the file.

## Types

| Type | Values |
|---|---|
| `i64` | 64-bit integers: `42`, `1_000_000`, `0xff`, `0b101` |
| `f64` | floating-point numbers: `1.5`, `2e10` |
| `bool` | `true`, `false` |
| `char` | one character: `'a'`, `'é'`, `'\n'`; it can stand wherever a number can |
| `string` | bytes, normally UTF-8: `"text"`, with `\n \r \t \0 \\ \" \x41 \u{1F600}`; `r"C:\new"` as it is |
| `vec<T>` | a list that can grow: `[1, 2, 3]`, `[]` |
| `(A, B)` | a tuple of two to eight values: `(1, "one")`, with `t.0` and `t.1` |
| `map<K, V>` | values found by key, in the order they were added: `new_map()` |
| `set<T>` | every value once: `new_set()` |
| `deque<T>` | a list that grows at both ends: `new_deque()` |
| `heap<T>` | gives its least value first: `new_heap()` |
| `option<T>` | `some(x)` or `none` |
| `result<T, E>` | `ok(x)` or `err(e)` |
| `error` | an error of any kind: its text and what caused it |
| `iter<T>` | values that come one by one, as the result of a function |
| `range` | `a..b` without `b`, `a..=b` with it |
| `big` | an integer of any size: `big(1)` |
| `[T; N]` | an array of fixed size on the stack: `let a: [i64; 100] = [0; 100];` |
| `struct`, `enum` | types of your own, see below |
| `fn(A, B) -> C` | a function, given to another one by its name or as a lambda |

`u8`, `u16`, `u32`, `u64` (also as `usize`), `i8`, `i16` and `i32` are integers that are kept in 64
bits like an `i64` and go together with it. The type says what is different: `>>`, `/`, `%` and `<`
of a `u64` know no sign, `x as u8` keeps 8 bits, and `wrapping_add`, `checked_sub`,
`saturating_sub`, `leading_zeros` and the like go by the size of the type. `BTreeMap` and `BTreeSet`
keep their keys in order, and `BinaryHeap` gives its greatest value first. The first and the last key
and the ones next to a given key are found without a look at the others: `m.keys().first()`,
`m.last()`, `m.range(key..).first()`, `m.range(..key).last()`.

A variable gets its type from its value, or from what happens to it later in the function: `let mut v
= [];` is a list of whatever is put into it. `let v: vec<string> = [];` spells it out where nothing says
it. Variables stay as they are unless they are declared with `let mut`. An
integer literal is also accepted where an `f64` is wanted. Other conversions are written out:
`to_f64(n)`, `to_i64(x)`, `to_string(x)`, or `x as f64`. `to_i64` rounds towards zero.

A list literal is a `vec`. `[value; count]` has the same value `count` times. `[T; N]` in a struct, a
parameter or a result is a `vec` too, since an array stays in the function that declares it. An array has to be
declared with its type. It holds plain values such as numbers, up to 4,096 of them, can't be
assigned as a whole, and is handed to functions as `&[T]` or `&mut [T]`, as a `vec` can be.

## Statements and expressions

`let`, assignment (`=`, `+=`, `-=`, ...), `if`, `match`, `while`, `for`, `loop`, `break`,
`continue` and `return`. `if`, `match`, `loop` with `break value`, and a block in braces can also be
used as a value. An expression that does nothing but give a value can't stand alone: `trim(s);` is
an error, and `let _ = f();` says that the value isn't needed.

`for i in 0..n` counts up to but not including `n`, and `0..=n` includes it. `for x in list`,
`for i, x in list`, `for key, value in map` and `for byte in string` go through what is there. To
change the elements in place, write `for x in &mut list`. A loop can have a name for `break` and
`continue` to say which one they mean: `'rows: for row in grid { .. continue 'rows; .. }`.

`let (a, b) = pair;` and `let [a, b] = list;` take a value apart, and `(a, b) = (b, a + b);` gives
several places new values at once. `if let some(x) = value { .. } else { .. }`, `while let` and
`let some(x) = value else { return; };` are short for a `match`, also with several values, as in
`let (some(a), some(b)) = (x, y) else { .. };`. `let [a, b] = list else { .. };` is for a list that may
have another length. A name in a pattern or a loop with `mut` before it is a variable of its own that
can change: `some(mut x)`, `for mut line in lines`.

The operators, from the loosest to the tightest: `||`, `&&`, `== !=`, `< <= > >=`, `|`, `^`, `&`,
`<< >>`, `+ -`, `* / %`, `- !`. Two values of the same type can be compared, except functions: lists
element by element, structs field by field, and enums by the order of their variants. `+` also joins
strings. Arguments are evaluated from left to right, and `&&` and `||` stop early. `place = value`
works out the value before the place, and `place += value` the place first. `f64::NAN` is equal to
nothing, not even itself, so it can't be found in a list or a map, and a list with one in it is
sorted in no particular way.

Integers wrap around when they overflow, `/` rounds towards zero, and shifts use the count
modulo 64. When a program does something that has no answer, such as dividing by zero or reading
beyond the end of a list, it stops with exit code 101 and says where:

```text
error: index 6 is out of range for length 2
  at main.gft:12 in average
```

Running out of stack, because calls go too deep, ends it in the same way.

## Lists, ranges and lambdas

Lists have the functions that iterators have elsewhere, and each of them gives a list or a value at
once. Ranges, sets, deques, heaps and maps have them as well.

```rust
fn main() {
    let words = "the cat and the hat and the mat".words();
    let long = words.map(|w| w.to_upper()).filter(|w| w.len() > 2);
    print(long.join(" "));
    let squares = (1..=5).map(|n| n * n);
    print(squares.sum(), squares.max(), squares.rev());
    print(words.counts().entries().sorted_by_key(|(_, n)| -n)[0]);
    let mut total = 0;
    squares.for_each(|n| { total += n; });
    print("{total} {squares[1..3]} {squares.find(|n| n > 10):?}");
}
```

`|a, b| value` is a function without a name. It sees the variables around it and can change them;
as long as it is still used, nothing else can. It can be kept in a variable and handed to a
function, but not returned or stored, if it uses something from around it.

## Values one by one

A type of the program with a function `next` that gives an `option` gives its values one by one,
and there need not be an end to them. A loop goes through it, and so do the functions above, which
then ask for no more values than they need. `a..` is such a source as well, and `from_fn(f)`,
`successors(first, f)`, `repeat(x)`, `repeat_with(f)` and `list.cycle()` are others; those four are
written with `std::iter::` before them. `scan`, `inspect`, `peekable` with `peek` and `next_if`, and
`by_ref`, which leaves the rest for later, are there for them too.

```rust
struct Fibonacci { a: i64, b: i64 }

fn Fibonacci::next(self: &mut Fibonacci) -> option<i64> {
    let now = self.a;
    self.a = self.b;
    self.b += now;
    some(now)
}

fn primes() -> iter<i64> { (2..).filter(|n| (2..n).all(|d| n % d != 0)) }

fn main() {
    let fibonacci = Fibonacci { a: 0, b: 1 };
    for i, x in fibonacci { if i == 5 { break; } else { print_text("{x} "); } }
    print(primes().take_while(|p| p < 20).to_vec());
    let mut even = Fibonacci { a: 0, b: 1 }.filter(|x| x % 2 == 0);
    print(even.next().unwrap(), even.next().unwrap(), even.take(3).to_vec());
}
```

`to_vec` makes a list of the values. Such a chain is no value: it can be used where it is made or get
a name with `let`, and a function can end in one, whose result is an `iter<T>`. It can't be kept in a
struct or handed to a function, which take a list or the type with the function `next`. A loop over a
type that has a function `into_iter` goes through what that gives.

When the functions in a chain for a list do something besides giving a value, such as printing, they
are called value by value as well, in the order Rust has.

## Printing

A string literal is a template: `"{name}"` and `"{a + b}"` hold the value itself, and every `{}`
stands for one of the values that follow, as in `print("{} of {}", a, b)`. After a colon comes how
to write it. `{:8}` makes the value at least 8 characters wide, `{:<8}`, `{:>8}` and `{:^8}` choose
the side, `{:*>8}` fills up with `*`, `{:08}` with zeros, `{:.2}` rounds to two digits, `{:>10.2}`
does both, `{:+}` shows the sign, and `{:x}`, `{:X}`, `{:b}` and `{:o}` write an integer in another
base. A width can come from a variable: `{x:>w$}`. `{:?}` puts strings and characters in quotes.
Braces that are part of the text are written `\{` and `\}`, or doubled in a template.

Any value can be printed, including lists, maps, structs and enums. `print(a, b, c)` puts a space
between its values. An `f64` prints as `7` or `7.5`, and inside of another value as `7.0`.

```rust
struct Point { x: i64, y: i64 }

fn main() {
    let p = Point { x: 3, y: -4 };
    print("{p:?} has x = {p.x:>4} and {2.0 / 3.0:.2}");
    print("{} text {}", [1.5, 2.0], 'c');
    let line = format("{:<6}|{:04}|{:x}", "ab", 42, 255);
    print(line);
}
```

`print` ends the line. `print_text(s)` writes one string and doesn't. `eprint` works like `print`
and writes to the error output. A program whose output can't be written, because the disk is full or
nobody reads it any more, ends with exit code 1.

## Effects

A function that prints, reads, looks at the clock or calls a function that does says so with
`uses io`. The compiler insists on it, so a signature without `uses` is a promise. `panic` and
`assert` are not effects, and `main` may always do it.

```rust
fn area(w: i64, h: i64) -> i64 { w * h }

fn report(w: i64, h: i64) uses io { print("area: {area(w, h)}"); }

fn main() { report(6, 7); }
```

## Structs, enums and `match`

```rust
enum Shape { Dot, Circle(f64), Box { width: f64, height: f64 } }

struct Meters(f64);

fn Shape::area(self: &Shape) -> f64 {
    match self {
        Shape::Dot => 0.0,
        Shape::Circle(r) => f64::PI * r * r,
        Shape::Box { width, height } => width * height,
    }
}

fn name(sides: i64) -> string {
    match sides {
        3 => "triangle",
        4 | 5 => "a few",
        n if n % 2 == 0 => "{n}, an even number",
        6..=20 => "many",
        _ => "other",
    }
}

fn main() {
    let shapes = [Shape::Dot, Shape::Circle(1), Shape::Box { width: 2, height: 3 }];
    for s in shapes { print("{s:?}: {s.area():.2}"); }
    print(name(5), name(8), name(7));
    print(Meters(2.5).0);
    if let some(Shape::Box { height, .. }) = shapes.last() { print(height); }
}
```

A struct literal gives every field a value, in any order, and `width` alone means `width: width`.
`..other` takes the remaining fields from another value. The fields of `struct Meters(f64);` are
numbered. A function that belongs to a type is written `fn Shape::area(self: &Shape)`, or inside of
`impl Shape { .. }` with `&self`.

A pattern is a variant, a struct, a tuple, a number, a character, a range such as `'a'..='z'`, a
string such as `"yes"` or a constant, and what is inside of a value is a pattern again. `_` fits
everything, and so does any other name, which then stands for the value. Several patterns are joined
by `|`, and `if` adds a condition. A `match` has to cover every case. An arm is an expression, a
statement such as `return x`, or a block.

A type may contain itself, directly or inside a list, as in
`enum Tree { Leaf, Node(Tree, i64, Tree) }`.

Some functions of a type have a meaning for the language. `to_string` is what `{}` prints, `cmp` is
the order for `<`, `sort` and heaps, `eq` decides about `==`, and `add`, `sub`, `mul`, `div`, `rem`
and `neg` are the operators. `impl Display for Point`, `impl Ord for Point` and
`impl Add for Point` are read as these. What is written for a trait of your own belongs to the type
in the same way.

## Ownership

Numbers, `bool`s and structs made of them are copied. A `string`, `vec` or `map`, and anything
that contains one, belongs to one variable, field or element at a time. Assigning it, returning
it or passing it to a parameter that takes it *moves* it. When its owner goes out of scope, it is
freed. `clone(x)` makes a copy, and where a value is needed again after it was moved, the compiler
adds one.

A parameter of type `&T` only looks at a value, and one of type `&mut T` may change it in place.
`&[T]` looks at a list or an array.

```rust
fn longest(words: &[string]) -> string {
    let mut best = "";
    for w in words { if w.len() > best.len() { best = w.clone(); } }
    best
}

fn add_twice(words: &mut vec<string>, word: string) {
    words.push(word.clone());
    words.push(word);
}

fn main() {
    let mut words: vec<string> = ["graft", "branch"];
    add_twice(&mut words, "blossom");
    words[0].push('s');
    words[1] = "twig";
    print(words);
    print(longest(words));
    let moved = words;
    print(moved.len());
}
```

At a call, `x` is lent by itself where the parameter is `&T`. A change is always visible: a
`&mut T` parameter is given `&mut x`, except that a method call `x.push(1)` needs no mark. Any
function can be called as a method of its first argument, so `push(&mut v, 1)` and `v.push(1)` are
the same. A method is also looked for in the module where the type of the value is declared, so
`shape.area()` finds `shapes::area`.

A variable can be another name for a place: after `let item = &mut shelf.items[i];`, a change of
`item.count` changes the list. Up to the last mention of `item`, the list can't be used in any
other way. With `&` instead of `&mut` it can be read but not changed. One that is declared with
`let mut` can stand for one place after the other: `at = &mut node.next;` moves it on, and
`*at = none;` changes what it stands for.

A function can return a place in what it was lent to change, as `&mut T`, `option<&mut T>` or
`result<&mut T, E>`, and `get_mut`, `first_mut`, `last_mut` and `find_mut` of lists, `get_mut` and
`or_insert` of maps and `as_mut` of an `option` do. As long as the result is used, what was lent
for it is not free. A `&T` that is returned is a copy. A borrow can't be kept in a struct, a list
or a map, so there are no lifetimes to write.

```rust
struct Account { name: string, cents: i64 }

struct Node { value: i64, next: option<Node> }

fn account(all: &mut vec<Account>, name: &string) -> &mut Account {
    if all.position(|a| a.name == name).is_none() {
        all.push(Account { name: name.clone(), cents: 0 });
    }
    all.find_mut(|a| a.name == name).unwrap()
}

fn add_last(list: &mut option<Node>, value: i64) {
    let mut at = &mut list;
    while let some(node) = at { at = &mut node.next; }
    *at = some(Node { value, next: none });
}

fn main() {
    let mut all: vec<Account> = [];
    account(&mut all, "ann").cents += 250;
    let bob = account(&mut all, "bob");
    bob.cents -= 50;
    account(&mut all, "ann").cents *= 2;
    for a in all { print(a.name, a.cents); }
    let mut list = none;
    for i in 1..=3 { add_last(&mut list, i * i); }
    print(list.unwrap().next.unwrap().value);
}
```

`for x in list` and `match value` leave the list and the value in place if they are used again
later. Then `x` is only looked at, and to keep it you write `clone(x)`. If nothing uses them again,
`x` is yours to move on: `for x in list { out.push(x); }` copies nothing. A list can't be changed
while a loop goes through it. In an arm of a `match`, the matched variable can be changed as soon
as what the pattern found isn't mentioned any more. Other fields of the same struct can be used
and changed all the time.

A value can't be moved out of an element of a list. Use `clone`, `remove`, `pop`, `take(&mut place)`,
which leaves something empty behind, or `replace(&mut place, new)`; both give back the old value.

## Errors

A function that can fail returns a `result`, or an `option` if there is nothing to explain. `?`
takes the value out, or returns early with the error. A `result` that nobody looks at is an
error, like any other value that is worked out for nothing.

```rust
struct Date { year: i64, month: i64 }

fn number(text: &string) -> result<i64, string> {
    text.parse_i64().ok_or("`{text}` is not a number")
}

fn date(text: &string) -> result<Date, string> {
    let some((year, month)) = text.split_once("-") else {
        return err("a date is written year-month");
    };
    let month = number(month)?;
    if month < 1 || month > 12 { return err("there is no month {month}"); }
    ok(Date { year: number(year)?, month })
}

fn main() {
    for text in ["2026-12", "2026-13", "2026-x"] {
        match date(text) {
            ok(date) => print("{date:?}"),
            err(why) => print("error: {why}"),
        }
    }
}
```

`?` also turns an error into the kind the function returns. A function of that type whose name is
`from` or starts with `from_`, and that takes the other error, says how; `impl From<A> for B` is
read as such a function. `Report::from(x)` and `x.into()` find it in the same way, by the type of `x`.
Where an `error` is called for, any value will do: it keeps the text of the value for `{}` and the one
for `{:?}`, and what the function `source` of its type gives. `Box<dyn Error>` is read as `error`.

```rust
enum Trouble { Number(ParseIntError), Range(i64) }

fn Trouble::to_string(self: &Trouble) -> string {
    match self {
        Trouble::Number(why) => "no number: {why}",
        Trouble::Range(n) => "{n} is not a percentage",
    }
}

fn Trouble::from(why: ParseIntError) -> Trouble { Trouble::Number(why) }

fn percentage(text: &string) -> result<i64, Trouble> {
    let n: i64 = text.trim().parse()?;
    if n > 100 { err(Trouble::Range(n)) } else { ok(n) }
}

fn total(texts: &[string]) -> result<i64, error> {
    if texts.is_empty() { return err("nothing to add"); }
    let mut sum = 0;
    for t in texts { sum += percentage(t)?; }
    ok(sum)
}

fn main() {
    for texts in [["20", " 30"], ["7", "x"], ["101"], []] {
        match total(texts) {
            ok(n) => print(n),
            err(why) => print("{why}, or {why:?}"),
        }
    }
}
```

`text.parse()` gives the value its place calls for: a number, a `bool`, a `char`, or a type with a
function `from_str`. What can go wrong with it is a `ParseIntError`, a `ParseFloatError`, a
`ParseBoolError` or a `ParseCharError`, with the texts these have in Rust, and `n.try_into()` gives a
`TryFromIntError` for a number that does not fit.

`main` may be `fn main() -> result<unit, string>` and end with `ok()`. An error then goes to the
error output, with `error: ` before it, and the exit code is 1. For things that can only go wrong
because the program is wrong, there are `panic("..")`, `assert(condition, "..")`, `x.unwrap()` and
`x.expect("..")`.

## Generic functions and types

```rust
struct Pair<A, B> { first: A, second: B }

fn largest<T>(list: &[T]) -> option<T> {
    let mut best = list.first()?;
    for x in list { if x > best { best = clone(x); } }
    some(best)
}

fn keep<T>(list: &[T], wanted: fn(&T) -> bool) -> vec<T> {
    let mut out: vec<T> = [];
    for x in list { if wanted(x) { out.push(clone(x)); } }
    out
}

fn main() {
    let best = largest(["pear", "plum", "fig"]);
    print("{best:?}");
    print(keep([1, 2, 3, 4], |n| n % 2 == 0));
    let pair = Pair { first: 1, second: "one" };
    print("{pair:?} {pair.first}");
}
```

Type parameters need no bounds. A value of type `T` can be compared, cloned, printed and used as a
key of a map, whatever `T` turns out to be, and a function is checked with only that in mind. The
types are never written at a call: they follow from the arguments and from what is expected.

## Maps

```rust
fn main() {
    let mut seen: map<string, i64> = new_map();
    for word in "the cat and the hat".words() { seen[word] += 1; }
    print(seen);
    print(seen["the"], seen.get_or("dog", 0));
    for (word, count) in seen.entries().sorted() { print_text("{word}{count} "); }
    print("");
    let mut lines_of: map<string, vec<i64>> = new_map();
    lines_of["cat"].push(12);
    print(lines_of);
}
```

Reading a key that isn't there with `m[key]` stops the program, `m.get(key)` gives an `option`. What
is changed by `m[key] += 1` or `m[key].push(x)` starts from 0, `""` or an empty list. A key can be of
any type. The entries keep the order in which they were added, except that `remove` puts the last
entry in the place of the one that goes.

## Modules

In a folder, `main.gft` holds the root of the project and every other file beside it is a module
with the name of the file: what `shapes.gft` defines is used elsewhere as `shapes::area(..)` and
`shapes::Shape`. A folder inside it is one module made of all its files, so what `draw/svg.gft` and
`draw/png.gft` define belongs to `draw`. A name without a module is looked for in the module where
it is used, then at the root, then in the library. There is nothing to import and nothing to
declare. The code of another file is used with its module: `let s = shapes::Shape::Dot;`. The name of
a module starts with a small letter.

## Tests

Every function whose name starts with `test_` is a test. `graft test <file or folder>` runs them
all, each in a process of its own. A test fails if it panics, if an `assert` or `assert_eq(got,
wanted)` doesn't hold, or if it returns an error.

```rust
fn double(n: i64) -> i64 { n * 2 }

fn main() { print(double(21)); }

fn test_double() {
    assert_eq(double(4), 8);
    assert(double(-1) < 0, "the sign must stay");
}
```

## The library

All of these can be called as functions or as methods. Where a name exists for several types, the
first argument decides. Those marked *io* need `uses io`. What a function gives is written behind
it unless it is plain. The names that Rust has for them work as well: `push_str`, `contains_key`,
`split_whitespace`, `to_uppercase`, `sort_unstable`.

Most of them only look at their arguments, so nothing has to be cloned for them. They take over
what is put somewhere: what you `push` or `insert`, the key and the value of a new entry in a map,
and the `other` of `get_or`. What they give back is a value of its own; `m.get(key)` and `v.first()`,
for example, give a copy.

**Any value**: `print`, `eprint`, `print_text` (*io*), `format`, `to_string`, `clone`, `len`, `min`,
`max`, `clamp(x, low, high)`, `cmp`, `hash`, `take(&mut place)`, `replace(&mut place, new)`,
`exchange(&mut a, &mut b)`, `assert`, `assert_eq`, `panic`. Equal values have the same `hash`, but
only within one run: the next one starts from another number.

**Input** (*io*): `read_int`, `read_float`, `read_word`, `read_ints(n)`, `read_floats(n)` take what
comes next, whatever white space is between; `read_line() -> option<string>` without the line break,
`read_input() -> string` for all that is left.

**Integers**: `abs`, `signum`, `pow(base, exponent)`, `gcd`, `lcm`, `isqrt`, `rem_euclid(m)`,
`div_euclid(m)`, `mul_mod(a, b, m)`, `pow_mod(base, exponent, m)`, `is_prime`, `primes(n)` up to `n`,
`factors -> vec<(i64, i64)>` with the exponents, `divisors`, `digits`, `count_ones`, `leading_zeros`,
`trailing_zeros`, and `wrapping_`, `checked_` and `saturating_` before `add`, `sub`, `mul`; `random(n)`
(*io*) from 0 to `n - 1`; `i64::MAX`, `i64::MIN`. A `big` has `abs`, `pow`, `gcd`, `isqrt` and
`pow_mod`, and goes together with an `i64` in `+ - * / %` and comparisons.

**`f64`**: `abs`, `sqrt`, `cbrt`, `hypot(y)`, `floor`, `ceil`, `round`, `trunc`, `fract`, `exp`, `ln`,
`log2`, `log10`, `pow`, `powi`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)`,
`to_radians`, `to_degrees`, `is_nan`, `is_finite`, `to_bits`, `f64::from_bits`; `f64::PI`, `f64::E`,
and likewise `MAX`, `MIN`, `MIN_POSITIVE`, `EPSILON`, `INFINITY` and `NAN`.

**`char`**: `is_letter`, `is_digit`, `is_alphanumeric`, `is_space`, `is_upper`, `is_lower`, `to_upper`,
`to_lower`, `to_digit(base) -> option<i64>`; `to_char(code)` and `to_i64(c)`.

**`string`**: `s[i]` is a byte, a number from 0 to 255, and `len` counts bytes. `push(c)` adds a
character, `pop`, `append(more)`, `clear`, `is_empty`, `slice(from, to)` or `s[a..b]`, `starts_with`,
`ends_with`, `contains`, `index_of(part) -> option<i64>`, `rfind`, `trim`, `trim_start`, `trim_end`,
`replace(old, new)`, `repeat(count)`, `rev`, `pad_start(width)`, `pad_end(width)`, `to_upper`,
`to_lower`, `parse_i64 -> option<i64>`, `parse_f64 -> option<f64>`, `split_once(at)`,
`strip_prefix(part)`, `strip_suffix(part)`. `split(at)`, `lines`, `words`, `chars`, `char_indices` and
`bytes` give lists, and `ints` and `floats` the numbers of a text. What to look for is a string, a
character, a list of characters, or a function that says so: `s.split(|c| c.is_space())`.

**Lists**: `push`, `pop -> option<T>`, `insert(i, x)`, `remove(i) -> T`, `swap_remove(i) -> T`,
`truncate(count)`, `clear`, `append(more)`, `retain(wanted)`, `dedup`, `drain(a..b)`, `swap(i, j)`,
`reverse`, `fill(x)`, `rotate_left(n)`, `sort`, `sort_by(|a, b| a < b)`, `sort_by_key(key)` and
`shuffle` (*io*) change the list. `sorted`, `rev`, `unique`, `map`, `filter`, `filter_map`,
`flat_map`, `flatten`, `take(n)`, `skip(n)`, `take_while`, `skip_while`, `step_by(n)`, `chunks(n)`,
`windows(n)`, `zip(other)`, `enumerate`, `chain(other)`, `partition(wanted)`, `combinations(k)` and
`permutations` give new ones. `first`, `last`, `get(i)`, `find(wanted)`, `position(wanted)`,
`index_of(x)`, `least`, `greatest` give an `option`; `sum`, `product`, `min`, `max`, `min_by_key(key)`,
`max_by_key(key)`, `count(wanted)`, `any`, `all`, `contains(x)`, `fold(start, f)`, `join(between)`,
`is_sorted`, `lower_bound(x)`, `binary_search(x) -> result<i64, i64>` a value. `counts`, `to_map`,
`to_set`, `to_deque` and `to_heap` make another kind of collection. Sorting keeps equal elements in
order.

**`map`**: `m[key]`, `m[key] = value`, `insert(key, value)`, `get(key) -> option<V>`,
`get_or(key, other)`, `contains(key)`, `remove(key) -> option<V>`, `retain`, `keys`, `values`,
`entries -> vec<(K, V)>`, `clear`, `is_empty`.

**`set`, `deque`, `heap`**: `insert(x)`, which says whether it is new, `contains`, `remove`, `union`,
`intersection`, `difference`, `is_subset`; `push_back`, `push_front`, `pop_back`, `pop_front`,
`front`, `back` and `d[i]`; `push`, `pop` and `peek`.

**`option` and `result`**: `is_some`, `is_none`, `is_ok`, `is_err`, `unwrap`, `expect(why)`,
`unwrap_or(other)`, `unwrap_or_else(f)`, `unwrap_err`, `map(f)`, `map_err(f)`, `map_or(other, f)`,
`and_then(f)`, `or(other)`, `ok_or(error)`, `ok_value`.

**Files and the system** (*io*): `args() -> vec<string>` without the name of the program, `env(name)
-> option<string>`, `exists(path)`, `is_dir(path)`, `now_ms()`, `clock_ns()`, and `exit(code)`, which
doesn't return. These give a `result` whose error is a message that already names the path:
`read_file(path) -> result<string, string>`, `list_dir(path) -> result<vec<string>, string>`, and
with nothing but success to report `write_file(path, text)`, `append_file(path, text)`,
`create_dir(path)` and `remove_file(path)`, which are `result<unit, string>`. `heap_live()` is the
number of heap blocks in use; it has no effect.

A path is text in UTF-8 on Windows and any bytes on Linux. `/` works in paths on both.

A program may define a function with the same name as one of the library's. Its own comes first, but
after a dot the library's does if it has one for that kind of value: `s.trim()` is always the library's.
The names `print`, `print_text`, `eprint`, `format`, `panic`, `assert`, `assert_eq`, `clone`,
`to_f64`, `to_i64` and the other conversions, `exit`, `some`, `none`, `ok` and `err` can't be defined
again. `len` and `to_string` can, for a type of the program: `fn len(s: &Stack) -> i64`.

## Limits

`return f(..)` inside `f` itself becomes a jump, so it can go on for any number of rounds, unless
something that belongs to one round is lent to the next. Other recursion uses the stack, which is
64 MiB. A value of a struct takes at most 512 KiB, and the variables of one function
4 MiB; what a `vec`, a `map` or a `string` holds doesn't count.

There are no trait objects, macros of your own, threads, network functions or
packages. These words can't be names: `as`, `async`, `await`, `break`, `const`, `continue`, `else`,
`enum`, `false`, `fn`, `for`, `if`, `in`, `let`, `loop`, `match`, `mut`, `return`, `self`, `struct`,
`true`, `uses`, `while`, `yield`.
