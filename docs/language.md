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
| `i64` | 64-bit integers: `42`, `1_000_000`, `0xff`, `0b101`, `0o17` |
| `f64` | floating-point numbers: `1.5`, `2e10` |
| `f32` | the same with half as many bits, rounded after every step: `let x: f32 = 0.1;` |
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
| `u128`, `i128` | integers of 128 bits: `let id: u128 = 1 << 100;` |
| `big` | an integer of any size: `big(1)` |
| `[T; N]` | an array of fixed size on the stack: `let a: [i64; 100] = [0; 100];` |
| `struct`, `enum` | types of your own, see below |
| `fn(A, B) -> C` | a function, given to another one by its name or as a lambda |
| `dyn Shape` | a value of any type that has the trait `Shape`, see [Traits](#traits) |

`u8`, `u16`, `u32`, `u64` (also as `usize`), `i8`, `i16` and `i32` are integers that are kept in 64
bits like an `i64` and go together with it, so `+`, `-` and `*` don't stop at the size of the type: `250 + 10`
is 260 for a `u8` as well, where Rust ends the program or, in a release build, gives 4. The type says what is different: `>>`, `/`, `%` and `<`
of a `u64` know no sign, `x as u8` keeps 8 bits, and `wrapping_add`, `checked_sub`,
`saturating_sub`, `leading_zeros` and the like go by the size of the type.

A length, a position or a count calculates like an `i64`, so `len(v) - 5` can be below 0 and
`len(v) - 1 >= 0` asks what it says. Only what would leave its range answers as for a `usize` in Rust: of a
list of three elements, `len(v).checked_sub(5)` is `none` and `len(v).saturating_sub(5)` is 0. The numbers of a
range are of the type of its ends. `b'a'` and the `bytes()` of a text are of the type `u8`, while a byte that is
taken out by its position, `s[i]`, is an `i64`; those of `let b = s.as_bytes();` are `u8` by position too.

A number written without a type gets its kind from what it meets later in the function: what it is
compared or calculated with, or the parameter, the field, the result or the element it goes to. One that is used as a position or
beside a length is a length. So `let mut crc = 0xFFFFFFFF;` in a function that ends with `!crc` and returns
a `u32` is a `u32`, and after `let mut h = 0; for b in s.bytes() { h = (h << 5) + b; }` `h` is a `u8`, whose `<<`
keeps 8 bits. Where such a number then goes to a place with another type written, as the result of a function `-> i64`,
no kind fits both and it is an `i64` from the start, and so is one of which nothing says the kind. A literal that
has no room in the type written for it, `300i8` or `let x: u8 = 256;`, is an error.

What a function of a number gives has the kind it has in Rust: `count_ones`, `leading_zeros`, `ilog2` and
`to_digit` a `u32`, `unsigned_abs` and `abs_diff` a number without a sign, `x.to_bits()` of an `f64` a `u64`. So does what is
read from a text for one of them: an exponent of `powi` is read as an `i32`, one of `pow`, a base and a count of bits as a `u32`.

`u128` and `i128` are two words that are copied like an `i64`, and they have its operators and
functions. They go together with no other numbers, so `x as u128` or `to_u128(x)` stands where one of
64 bits meets them; a literal is of whatever type its place calls for. `let mut sum = 0;` to which a
`u128` is added later is one from the start. Such numbers wrap around at their own size, and a
shift counts modulo 128. For numbers that have no end there is `big`.

```rust
fn main() {
    let mut letters: u128 = 0;
    for byte in "hello world" { letters |= 1 << byte; }
    print(letters.count_ones(), letters >> 'w' & 1);
    let (a, b) = (0xffffffffffff, 0xfffffffffff1);
    print(to_u128(a) * to_u128(b) % 1000000007);
    print("{letters:x}");
}
```

`BTreeMap` and `BTreeSet`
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
strings. Arguments are evaluated from left to right, and `&&` and `||` stop early, while `&`, `|`
and `^` between two `bool`s work out both sides. `place = value` works out the value before the
place, and so does `place += value` when the place holds a number; with a string or a list on the
left the place comes first. `f64::NAN` is equal to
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
as long as it is still used, nothing else can. One that is returned, or put into a struct, a list or
a map, takes copies along of what it uses. If it changes something, it needs a `move` before it, and
changes the copy. These copies stay in memory until the program ends, so where a program counts the
owners of something (`Rc::strong_count`, `upgrade`), a lambda that is kept can't have one of them.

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

The functions of a chain for a list are called value by value as well, in the order Rust has.
`v.iter().map(f).find(g)` calls `f` only until `g` says yes, `rev` calls the functions for the last value
first, and what a function of a chain is given, as in `skip(n())`, is worked out before the first value is asked for.
Where nobody can tell the difference, the compiler makes a list for each step, which is as fast. `.len()` asks
the list and calls nothing, while `.count()` calls the functions for every value.

## Printing

A string literal is a template: `"{name}"` and `"{a + b}"` hold the value itself, and every `{}`
stands for one of the values that follow, as in `print("{} of {}", a, b)`. After a colon comes how
to write it. `{:8}` makes the value at least 8 characters wide, `{:<8}`, `{:>8}` and `{:^8}` choose
the side, `{:*>8}` fills up with `*`, `{:08}` puts zeros before the digits of a number, `{:.2}` rounds to
two digits, `{:>10.2}` does both, `{:+}` shows the sign, and `{:x}`, `{:X}`, `{:b}` and `{:o}` write an integer in another
base. A width can come from a variable: `{x:>w$}`. `{:?}` puts strings and characters in quotes, and
`{:#?}` writes a value over several lines, a line for each part. In `{:.2?}`, `{:4?}` and `{:02x?}` the
rest is for every number inside of the value. `{:.3}` of a text is its first three characters, `{:e}`
writes a number as `1.5e3` and `{:E}` as `1.5E3`, and `{:.2e}` keeps two digits after the point of an `f64`.
Braces that are part of the text are written `\{` and `\}`, or doubled in a template. `{1} {0}` takes the values that
follow by their numbers. Beside a type with an `impl Display` of its own, a width, digits, `+` and `#` are for that
function: `f.pad(text)` keeps to them, and `f.width()`, `f.precision()`, `f.fill()`, `f.sign_plus()` and `f.alternate()` say what
they are. A function that doesn't ask writes its text as it is, whatever the width.

An `impl Debug` says how `{:?}` and `{:#?}` write a type, also inside of lists, options, maps and other types.
`f.debug_struct("Name").field("x", &self.x).finish()`, `debug_tuple`, `debug_list`, `debug_set`, `debug_map`,
`finish_non_exhaustive`, `write!` and `x.fmt(f)` are there for it. In Graft's own words it is the function
`Name::debug_text(self: &Name) -> string`.

The values of a template are worked out in the order in which they are written, each once, however often the text has them.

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
by `|`, and `if` adds a condition. A `match` has to cover every case, and one over numbers needs a `_`. A range of
numbers has both ends, written as numbers or as `i32::MIN` and the like. An arm is an expression, a
statement such as `return x`, or a block.

The elements of a list stand in brackets in a pattern: `[]`, `["add", x, y]`, and with `..` for those in
between, `[first, .., last]`. `rest @ ..` gives them a name, for a list of its own. Such patterns stand
in `match`, `if let`, `while let` and `let .. else`, and a `match` has to cover every length.

```rust
fn sum(list: &[i64]) -> i64 {
    match list {
        [] => 0,
        [first, rest @ ..] => first + sum(rest),
    }
}

fn main() {
    for line in ["add 2 40", "say hello world", "quit", "add 1"] {
        match line.words() {
            ["quit"] => print("bye"),
            ["add", a, b] => print(sum([to_i64(a), to_i64(b)])),
            ["say", words @ ..] => print(words.join(" ")),
            [name, ..] => print("`{name}` needs something else"),
            [] => {}
        }
    }
}
```

The variants of an enum without values can have numbers, `enum Level { Low = 1, High = 5 }`, and `x as i64`
gives the number of one, or its place if it has none. `graft fmt` writes the numbers as a function
`discriminant` of the type.

A type may contain itself, directly or inside a list, as in
`enum Tree { Leaf, Node(Tree, i64, Tree) }`.

Some functions of a type have a meaning for the language. `to_string` is what `{}` prints, `cmp` is
the order for `<`, `sort` and heaps, `eq` decides about `==`, and `add`, `sub`, `mul`, `div`, `rem`
and `neg` are the operators. `impl Display for Point`, `impl Ord for Point` and
`impl Add for Point` are read as these. What is written for a trait of your own belongs to the type
in the same way. `index` and `index_mut` are what `x[i]` calls, `add_assign` and the like `x += y`,
`from_iter` what `collect()` makes of a list, and `sum` what the sum of a list is. For another type on
the right side of an operator the name of the type follows, as in `mul_f64`, and what `2.0 * x` is
belongs to `f64`.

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
`*at = none;` changes what it stands for. A parameter `mut x: &mut T`, as Rust writes it, is such a variable of the
function: `x = other;` leaves the caller's value alone, while without the `mut` it writes there.
`std::mem::swap(&mut a, &mut b)` and `(a, b) = (b, a)` exchange what two such variables stand for,
`std::mem::swap(a, b)` the values. A `&` variable can look at one part of a text or a list after the other,
`rest = &rest[1..];`. Up to its last mention the list stays lent, and while something found in one part is still
used, the variable can't go on to the next. Each step writes the part down again, so
a walk to the end of a very long list is faster with an index.

A part of a list can get a name in the same way. After `let row = &mut grid[y * w..(y + 1) * w];`,
`row` is a list of those elements where they are: `row[0] = 1`, `row.sort()` and a function that takes
a `&mut [T]` change the list itself, and nothing is copied. Up to the last statement that mentions
`row`, `grid` can't be used. `for part in list.chunks_mut(n)` gives one part after the other.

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
A type needs no `clone` of its own. One that is written for it may only copy the value part by part, as
`#[derive(Clone)]` does, since a list or a struct around the value is copied without it; a function that
does more gets another name.

## Values with several owners

A value has one owner, and most programs need no more: who shares a value that nobody changes may
as well have a copy. Where a change has to be seen by all, the value lies in an `arc` with a
`refcell` inside. `clone` makes one more owner of the same value, `borrow` looks at it and
`borrow_mut` changes it. Both hold it until the end of the statement or of the variable they are
given to, and a use that doesn't go together with one that is held ends the program. `cell` is for a
value that is only read and replaced as a whole, with `get` and `set`.

```rust
struct Account { owner: string, cents: i64 }

fn main() {
    let ann = arc::new(refcell::new(Account { owner: "ann", cents: 100 }));
    let accounts = [ann.clone(), arc::new(refcell::new(Account { owner: "bob", cents: 5 }))];
    ann.borrow_mut().cents += 20;
    for a in accounts { print(a.borrow().owner, a.borrow().cents); }
    print(arc::strong_count(&ann));
}
```

`Rc`, `RefCell`, `Cell` and `Weak` are read as these. In a file that has none of the last three and
doesn't ask who shares a value, as with `Rc::ptr_eq`, nor has a type with a `drop`, an `Rc<T>` is just
a `T`.

A type can have a function `drop`, as with `impl Drop for Name` in Rust. It runs when the value goes
away: at the end of the scope of its owner, in the opposite order of the declarations, or where a
new value takes its place. `drop(x)` lets a value go before that. Such a value has one owner for
good, so the compiler never adds a copy of it. What `drop` does isn't in the signatures of the
functions in which a value goes away.

What is made on the way goes when Rust lets it go: the arguments of `print`, `format` and `assert` when those are done,
what a statement makes when the statement ends, and what the last call of a block without `;` makes after the variables of
the block. `first`, `last`, `get`, `find`, `filter`, `enumerate`, `rev`, `skip`, `take`, `values`, `max_by_key` and the like
only look at the elements of a list and leave them where they are, so the list can't change as long as what they gave is used.
A loop that takes over a list, a map or a set lets each value go with its round.

```rust
struct Step { name: string }

fn Step::drop(self: &mut Step) uses io { print("{self.name} is over"); }

fn main() {
    let first = Step { name: "first" };
    let second = Step { name: "second" };
    print("{first.name} and {second.name}");
}
```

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

`text.parse()`, like `n.try_into()`, gives the value its place calls for: a number, a `bool`, a `char`, or a type with a
function `from_str`. What can go wrong with it is a `ParseIntError`, a `ParseFloatError`, a
`ParseBoolError` or a `ParseCharError`, with the texts these have in Rust, and `n.try_into()` gives a
`TryFromIntError` for a number that does not fit. A number beside it, as in `unwrap_or(0)`, says nothing about
its type: `let port: u16 = "70000".parse().unwrap_or(8080);` is 8080. Where nothing says it, a whole number that
is read is an `i32`, as in Rust, so write `let n: i64 = ..` for one that can be larger. One whose kind only the
name in a `match` or a loop carries needs its type written before a function of a trait is called on it that exists
for several kinds.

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

Type parameters need no bounds for what every value can do. A value of type `T` can be compared,
cloned, printed and used as a key of a map, whatever `T` turns out to be, and a function is checked
with only that in mind. What else a `T` has to have is said with a trait, as in `T: Shape`, see
[Traits](#traits). The types are hardly ever written at a call: they follow from the arguments and
from what is expected.

With `T: number` a function calculates with whatever type of number it is called with; `T: Add<Output = T>`
and the like are read as that. A type parameter with `const` stands for a number, which is written among the
types and is a value in the function:

```rust
struct Ring<T, const N: u64> { items: vec<T>, next: u64 }

fn Ring::new<T, const N: u64>() -> Ring<T, N> { Ring { items: [], next: 0 } }

fn Ring::push<T, const N: u64>(self: &mut Ring<T, N>, x: T) {
    if self.items.len() < N { self.items.push(x); } else { self.items[self.next] = x; }
    self.next = (self.next + 1) % N;
}

fn total<T: number>(list: &[T]) -> T {
    let mut sum = T::default();
    for x in list { sum += x; }
    sum
}

fn main() {
    let mut last: Ring<string, 2> = Ring::new();
    for word in ["ash", "birch", "alder"] { last.push(word); }
    print("{last.items:?}");
    print(total([1, 2, 3]), total([0.5, 0.25]));
}
```

The number can also be a constant of the program that is a plain number. A list doesn't carry its length in
its type, so of `fn sum<const N: usize>(a: [i32; N])` in Rust the function keeps `let N = a.len();`.

## Traits

```rust
trait Shape: Display {
    fn area(self: &Self) -> f64;
    fn grow(self: &mut Self, by: f64);
}

struct Circle { r: f64 }

struct Label { text: string, wide: f64 }

fn Circle::area(self: &Circle) -> f64 { f64::PI * self.r * self.r }

fn Circle::grow(self: &mut Circle, by: f64) { self.r += by; }

fn Circle::to_string(self: &Circle) -> string { "circle of {self.r}" }

fn Label::area(self: &Label) -> f64 { self.wide }

fn Label::grow(self: &mut Label, by: f64) { self.wide += by; }

fn Label::to_string(self: &Label) -> string { self.text.clone() }

fn grow_twice(shape: &mut dyn Shape) {
    shape.grow(0.5);
    shape.grow(0.5);
}

fn largest<T: Shape>(shapes: &[T]) -> f64 { shapes.map(|s| s.area()).max() }

fn main() {
    let mut shapes: vec<dyn Shape> = [Circle { r: 1 }, Label { text: "hello", wide: 5 }];
    shapes.push(Circle { r: 0.5 });
    for s in &mut shapes { s.grow(1); }
    for s in shapes { print("{s} has {s.area():.2}"); }
    let mut one = Circle { r: 2 };
    grow_twice(&mut one);
    print("{one} {largest([one]):.1}");
}
```

A trait names functions that a type can have, and a type has the trait when it has these functions:
`impl Shape for Circle { .. }` is read as the functions of `Circle` that are in it. A function that
stands with a body in the trait belongs to every type whose `impl`, in the same file, leaves it out. An
`impl` can also
be for a type of the library, as in `impl Shape for i64`, or with `impl<T> Shape for T` for all.

`dyn Shape` is the type of a value of which only that is known. It can be kept anywhere, in a list, a
map or a field, and has one owner like a `string`. A value of a type with the trait becomes one where
a `dyn Shape` is called for, or with `x as dyn Shape`. `Box<dyn Shape>` and `Rc<dyn Shape>` are the
same. A parameter `&dyn Shape` or `&mut dyn Shape` takes a borrow of any value whose type has the
trait. Since such a borrow can be of a `Circle`, a `Label` can't be put in its place.

Which function a call means is found when the program runs. So it can be any that takes `self`, but
none with type parameters of its own, and none that takes or gives another `Self`. Two values of type
`dyn Shape` can't be compared, and they can be printed if the trait says so: with `{}` after
`trait Shape: Display`, with `{:?}` after `trait Shape: Debug`. After the `:` can also stand other
traits of the program, whose functions the type has to have as well. `trait Handler<E>` has type
parameters like a struct, and `dyn Handler<Click>` names them.

`T: Shape` after the name of a function lets it call the functions of the trait on a `T`, and
`T::new(..)` and `T::NAME` are the function and the constant that the type has. This is worked out
when the program is built, so nothing has to be found when it runs. Where nothing else says what `T`
is, it is written at the call: `make::<Circle>()`. With `type Out;` a trait leaves a type to those that have
it: its functions name it as `Self::Out`, a function for a `T: Shape` as `T::Out`, and what it is follows from the
functions of the type. A function that prints says so with `uses io` in
the trait as well, because whoever calls it there can't see which one it will be.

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

## JSON

`to_json(x)` and `x.to_json_pretty()` write a value of any type as a text, and `from_json` reads one
back as the type that is wanted, which follows from where the value goes or is written as
`from_json::<Person>(text)`. Nothing has to be derived or declared for a type. The text is the one
`serde_json` writes: a struct is an object with its fields, a variant without values is its name and
one with values an object with the name as the key, `none` is `null`, and a map is an object. The
result of reading is a `result` that says what is wrong and where.

`parse_json(text)` gives a `Value` for any text. `v["user"]["name"]` and `v[0]` look inside, and give
`null` where there is nothing. `as_i64`, `as_u64`, `as_f64`, `as_bool`, `as_str`, `as_array`,
`as_object` and `get(key)` give an `option`; `str`, `int`, `float`, `bool` and `list` give the value
itself, or something empty where it is of another kind. A `Value` prints as its text. Its variants
are `Null`, `Bool`, `Int`, `Uint` for a whole number that only a `u64` has room for, `Float`,
`String`, `Array` and `Object`, and the keys of an object keep their order. A program with a type of
its own called `Value` keeps its own.

```rust
struct User { name: string, age: u8, mail: option<string> }

fn main() {
    let users: result<vec<User>, string> = from_json("[{\"name\":\"Ada\",\"age\":36}]");
    match users {
        ok(users) => print(to_json(users)),
        err(why) => print(why),
    }
    let wrong: result<User, string> = from_json("{\"name\":\"Ada\",\"age\":300}");
    print("{wrong:?}");
    let mut v = parse_json("{\"items\":[{\"n\":1},{\"n\":2}]}").unwrap();
    for item in v["items"].list() { print(item["n"].int()); }
    v["total"] = Value::Int(2);
    print(v);
}
```

What Rust programs write for `serde_json` is read as this: `serde_json::from_str`, `to_string`,
`to_string_pretty`, `to_value`, `from_value` and `serde_json::Value`, and
`#[derive(Serialize, Deserialize)]`.

## Other programs and the environment

`Command` starts another program, as in Rust: `arg`, `args`, `current_dir`, `env`, `env_remove`,
`env_clear`, `stdin`, `stdout` and `stderr` say how, and `output()`, `status()` or `spawn()` start it.
Arguments reach the program as they are written, and never go through a shell. A child has
`stdin`, `stdout` and `stderr` if they were `piped`, and `wait`, `try_wait`, `kill`,
`wait_with_output` and `id`. `wait` closes the pipe into the child first.

```rust
fn main() {
    let mut git = Command::new("git");
    git.args(["log", "--oneline", "-1"]);
    match git.output() {
        ok(done) => print(done.status.success() || done.status.code().is_some()),
        err(_) => print(true),
    }
}
```

`env::args`, `env::var`, `env::set_var`, `env::remove_var`, `env::vars`, `env::current_dir`,
`env::set_current_dir`, `env::current_exe`, `process::id` and `process::exit` are there as well, and
`String::from_utf8_lossy` and `String::from_utf8` turn what a program wrote into a text.

## Files, folders and paths

`File::open`, `File::create` and `OpenOptions` open files, and a file is closed where its owner
ends. `read_line`, `read_to_string`, `read_to_end`, `lines`, `write_all`, `writeln!`, `flush`,
`sync_all`, `set_len`, `seek_to(at)` and `metadata` work on one. A `for` over `lines()` of a file,
of the input or of the pipe of a child reads one line at a time, so a file of any size can be gone
through. `BufWriter::new` collects what is written until the file is flushed or closed.

`std::fs` is there under the names of Rust: `read_to_string`, `read`, `write`, `read_dir`,
`create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `remove_dir_all`, `rename`, `copy`,
`metadata` and `symlink_metadata`. Without `fs::` the names are `read_file`, `read_bytes`,
`write_file`, `write_bytes`, `append_file` and `copy_file`. `Path` and `PathBuf` are one type here,
with `join`, `push`, `pop`, `parent`, `file_name`, `file_stem`, `extension`, `with_extension`,
`set_extension`, `starts_with`, `ends_with`, `exists`, `is_file`, `is_dir` and `display`. Beyond
Rust there are `walk(folder)` for everything below a folder, `create_temp_file()`,
`create_temp_dir()` and `temp_dir()`. `remove_dir_all` removes a link and leaves what it leads to.

```rust
fn main() {
    let folder = create_temp_dir().unwrap();
    let path = folder.join("numbers.txt");
    let mut file = File::create(&path).unwrap().buffered();
    for i in 1..=100 { file.write_line("{i}"); }
    file.flush();
    let mut sum = 0;
    for line in File::open(&path).unwrap().lines() { sum += to_i64(line.unwrap()); }
    print(sum, path.file_name(), path.extension());
    folder.remove_dir_all().unwrap();
}
```

### Whatever can be read or written to

A function can leave open what it reads from and writes to. `io::Write` is what can be written to: a
`File`, `Stdout`, `Stderr`, the pipe into a child, a `TcpStream` or a `vec<u8>`. `io::Read` is what can be
read, and `io::BufRead` what can be read line by line: a `File`, `Stdin`, the pipes out of a child, a
`TcpStream` or a `Cursor` around a text or bytes. They stand after a type parameter, as in `W: io::Write`, or
after `dyn`. A type of your own is one of them by its function `write` with `flush`, or by `read`, and
`ReadAhead::new(x)`, which is what `BufReader::new` is read as then, reads lines from it.

```rust
struct Shout<W> { inner: W, count: i64 }

fn Shout::write<W: io::Write>(self: &mut Shout<W>, data: &[u8]) -> result<u64, io::Error> uses io {
    self.count += data.len();
    self.inner.write_all(data.map(|b| b.to_ascii_uppercase()))?;
    ok(data.len())
}

fn Shout::flush<W: io::Write>(self: &mut Shout<W>) -> result<unit, io::Error> uses io {
    self.inner.flush_all()
}

fn number_lines<R: io::BufRead>(from: &mut R, to: &mut dyn io::Write) -> result<i64, io::Error> uses io {
    let mut count = 0;
    while let some(line) = from.next_line() {
        let line = line?;
        count += 1;
        to.write_line("{count} {line}");
    }
    ok(count)
}

fn main() {
    let mut out = Shout { inner: stdout(), count: 0 };
    let lines = number_lines(&mut Cursor::new("ash\nbirch"), &mut out).unwrap();
    let mut bytes: vec<u8> = [];
    number_lines(&mut Cursor::new("alder"), &mut bytes).unwrap();
    print(lines, out.count, from_utf8_lossy(&bytes).trim());
}
```

What is handed to a function for this is lent with `&mut`, unless the function keeps it. What is kept
is kept as a value: a struct can't hold the `&mut` of a `vec` that others look at, so it gives the `vec` back
when it is done. In a file with `impl Write for` a type, `write!` and `flush` give a `result` for everything
that is written to. The `write` of your own type gets the whole text of a `write!` at once, where Rust calls it
for each piece of it.
## Time

`Duration`, `Instant`, `SystemTime` and `UNIX_EPOCH` are those of Rust, and `thread::sleep` waits.
`as_millis()`, `as_micros()` and `as_nanos()` give a `u128`, `as_secs()` a `u64`. For dates there is
`DateTime`, with the fields `year`, `month`, `day`, `hour`, `minute`, `second`, `nanos` and
`offset`, the minutes east of UTC. `DateTime::now()` is in UTC and `DateTime::local_now()` in the
time zone of the system; `parse` and `{}` read and write ISO 8601. There are `new`,
`from_timestamp`, `timestamp`, `weekday` from 1 for Monday, `day_of_year`, `days_in_month`,
`add_days`, `add_seconds`, `seconds_since`, `days_since`, `to_utc`, `to_local` and `with_offset`,
and two of them compare by the moment they stand for. On Linux the time zone is the file
`/etc/localtime`; `TZ` is not looked at.

```rust
fn main() {
    let d = Duration::from_millis(1500) + Duration::from_secs(1);
    print("{d:?} {d.as_millis()}");
    let date = DateTime::parse("2026-12-29T15:04:05+07:00").unwrap();
    print(date.add_days(3), date.weekday(), date.to_utc());
}
```

## Threads

Rust programs with threads work as they are. `thread::spawn` starts a thread with a function, `join()`
waits for its end and gives what the function gave, and what several threads need lies in an `Arc`,
behind a `Mutex` if it changes. `graft fmt` writes these with small letters, like the other types of
the library.

```rust
fn main() {
    let found = arc::new(mutex::new([]));
    let mut threads = [];
    for part in 0..4 {
        let found = found.clone();
        threads.push(thread::spawn(|| {
            let mine = (part * 25..part * 25 + 25).filter(|n| is_prime(*n));
            let count = mine.len();
            found.lock().unwrap().append(mine);
            count
        }));
    }
    let counts = threads.map(|t| t.join().unwrap());
    print(counts, found.lock().unwrap().len());
    let (to, from) = mpsc::channel();
    for word in ["ash", "birch", "alder"] {
        let to = to.clone();
        thread::spawn(|| to.send(word.len()).unwrap());
    }
    drop(to);
    print(from.sum());
}
```
For the most common case there is a short form. `list.par_map(f)` is `map` on all cores: it hands out
the elements to threads, waits for all of them and gives the results in the order of the list. `f` can
look at everything around it, but it can't change any of it.

```rust
fn main() {
    let limits = [10, 100, 1000, 10000];
    print(limits.par_map(|n| primes(n).len()));
}
```

A thread that is started with `spawn` can go on longer than the function that starts it, so its
function takes along what it uses: numbers are copied, and everything else moves there. What is only
lent to the function around it can't go along, nor can a lock that is held; the error says what to
write instead. In `thread::scope(|s| ..)` the threads started with `s.spawn` end before the scope does.
They can look at what was there before the scope, and one of them at a time can change a part of it.
So two threads can never get at the same value while one of them changes it, unless there is a lock
or an atomic number in between.

The library has `Arc` and `Weak`, `Mutex`, `RwLock`, `Condvar`, `Barrier`, `AtomicBool` and the atomic
numbers, `mpsc::channel` and `mpsc::sync_channel` with `send`, `try_send`, `recv`, `try_recv`, `recv_timeout`,
`iter` and `try_iter`, and `thread::sleep`, `thread::yield_now` and `thread::available_parallelism`. They have
the names and the functions of Rust. The `Ordering` of an atomic step can be left out; all steps are
as strict as with `SeqCst`. A thread has a stack of 16 MiB.

What the whole program shares can be a `static`. A `static` whose value has to be worked out by a
function gets it when somebody first asks for it, and keeps it until the program ends. It can't be
assigned to, so one that changes holds a lock or an atomic number:

```rust
static NEXT: AtomicU64 = AtomicU64::new(1);
static WORDS: LazyLock<Vec<String>> = LazyLock::new(|| read_words("words.txt"));
static SEEN: Mutex<HashSet<String>> = Mutex::new(HashSet::new());
```

`OnceLock` is there as well, for a value that is only known later. A thread that asks while another one
is still at work on the value waits for it. When the code of a running program is replaced, each
`static` keeps what it has.

What one call of `print` or `println!` writes stays together. When `main` returns, the program ends, also
if other threads are still at work. A runtime error in any thread ends the whole program with the usual
message and exit code 101, where Rust would end only that thread. So `join()` and `lock()` never give an
error, and no lock is ever poisoned.

A program without threads has nothing of all this in it, and is as small and as fast as before.

## Modules

In a folder, `main.gft` holds the root of the project and every other file beside it is a module
with the name of the file: what `shapes.gft` defines is used elsewhere as `shapes::area(..)` and
`shapes::Shape`. A folder inside it is one module made of all its files, so what `draw/svg.gft` and
`draw/png.gft` define belongs to `draw`. A name without a module is looked for in the module where
it is used, then at the root, then in the library. There is nothing to import and nothing to
declare. The code of another file is used with its module: `let s = shapes::Shape::Dot;`. The name of
a module starts with a small letter.

A folder with a `main.rs`, or a `src/main.rs`, and no `.gft` file is a program in Rust. `graft run`, `check`,
`build` and `test` take it as it is, as long as it needs no crates, and never write to a `.rs` file.

What Rust programs say about modules is read as well: `mod shapes;` says nothing new, and after
`use crate::shapes::{Shape, area};` the short names mean those of the module. A module with braces
after its name goes into a file of its own, unless it holds tests.

## Projects and packages

`graft new hello` makes a project: a folder with `graft.toml`, its sources in `src/`, a
`.gitignore` and an `AGENTS.md` for an AI agent. `graft new --lib name` makes a package for others
to use, and `graft init` makes a project of the folder it is run in. In a project, and in any
folder below it, `graft build`, `run`, `check`, `test`, `fmt`, `fix` and `ide` need no path.

```toml
[package]
name = "hello"
version = "0.1.0"

[dependencies]
shapes = { path = "../shapes" }
json = { git = "https://example.com/json.git", tag = "v1.0.0" }
```

Only this much of TOML is read: the two sections, strings and one-line tables. A dependency is a
folder, or a repository with a `tag`, a `branch`, a `rev` (a commit) or none of them. `graft add
../shapes` and `graft add <url> --tag v1.0.0` write the line, `graft remove shapes` takes it out,
and both leave the files as they were when the result would not do.

A package is a module of the program with its name. What its `src/lib.gft` declares is
`shapes::area(..)`, and what its `src/json.gft` declares is `shapes::json::parse(..)`. Its
`main.gft` and its tests stay its own. It offers everything whose name doesn't start with `_`, and
it sees itself, other packages and the library, but nothing of the program that uses it. Inside of
a package the names are written as if it stood alone.

`use shapes::Shape;` and `use shapes::{area, Point};` are read where they stand, also for the
modules of a folder: `Shape` means `shapes::Shape` in that file, which is what `graft fmt` writes
in place of the import. `use shapes::*;` is not read, and a name that the file also uses for a
variable or a function of its own is refused.

```console
$ graft new app
$ cd app
$ graft add ../shapes
$ graft run
```

`graft.lock` holds the commit of every repository and a SHA-256 hash of the files a build takes.
Keep it with the sources. A build uses what is locked, also when the tag or the branch has moved
since; `graft update` looks again. A folder of the cache whose content doesn't have the locked
hash is refused. Folders given by `path` are not locked.

Repositories are fetched by the `git` on the PATH, over `https` or `ssh` or from a folder, into
`GRAFT_HOME`, or else `%LOCALAPPDATA%\graft` or `~/.cache/graft`. Nothing of a package runs while
it is fetched or built: no hooks, no submodules, no build scripts. The program that results runs
the code of its packages with all the rights it has itself, so take only what you trust.

A program has one package of each name. Two that ask for a third one get it if they mean the same
commit or the same folder, and an error otherwise. So do dependencies that go in a circle, and a
package with the name of a file or a folder of the project. `graft fmt`, `graft fix`, `--fix` and
patches change only the files of the project.

## Tests

Every function whose name starts with `test_` is a test. `graft test <file or folder>` runs them
all, each in a process of its own. A test fails if it panics, if an `assert` or `assert_eq(got,
wanted)` doesn't hold, or if it returns an error. The functions marked with `#[test]` in a
`#[cfg(test)] mod tests` of Rust are tests as well, called `test_..`.

```rust
fn double(n: i64) -> i64 { n * 2 }

fn main() { print(double(21)); }

fn test_double() {
    assert_eq(double(4), 8);
    assert(double(-1) < 0, "the sign must stay");
}
```

## Building

`graft build program.gft` makes an executable within a few milliseconds, and `graft run` starts it as
well. With `--release` the compiler takes up to twice as long and looks at the program as a whole:
small functions and lambdas become part of the code that calls them, numbers stay in registers, and
what is the same in every round of a loop is worked out once. A loop, a calculation or a sort then
often takes a half to a quarter of the time. What a program prints, how it ends and what it says about
an error, with the line and the function, is the same in both.

An executable that was just made is signed by nobody and known to nobody. A virus scanner that goes by such signs can hold
one back on a rare occasion; signing what you give to others, as for a program of any other compiler, is the way out.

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
`trailing_zeros`, and `wrapping_`, `checked_`, `saturating_` and `overflowing_` before `add`, `sub`,
`mul`; `random(n)` (*io*) from 0 to `n - 1`; `i64::MAX`, `i64::MIN`. `u128` and `i128` have these too,
but for the prime numbers, and `to_le_bytes`, `from_le_bytes` and `from_str_radix`. Whole numbers of
every size have `abs_diff`, `rotate_left`, `rotate_right`, `leading_ones`, `trailing_ones`, `ilog2` and `ilog10`,
those without a sign `is_power_of_two` and `next_power_of_two`, and `neg`, `pow`, `div`, `rem`, `shl` and
`shr` can come after `checked_` and `wrapping_`; each gives at the ends of its type what it gives in Rust.
A `big` has `abs`, `pow`, `gcd`, `isqrt` and `pow_mod`, and goes together with an `i64` in `+ - * / %` and comparisons.

**`f64`**: `abs`, `sqrt`, `cbrt`, `hypot(y)`, `floor`, `ceil`, `round`, `trunc`, `fract`, `exp`, `ln`,
`log2`, `log10`, `log(base)`, `exp2`, `exp_m1`, `ln_1p`, `pow`, `powi`, `sin`, `cos`, `tan`, `sin_cos`,
`asin`, `acos`, `atan`, `atan2(y, x)`, `sinh`, `cosh`, `tanh`, `asinh`, `acosh`, `atanh`, `mul_add(y, z)`,
`copysign(sign)`, `rem_euclid(m)`, `div_euclid(m)`, `to_radians`, `to_degrees`, `is_nan`, `is_finite`,
`to_bits`, `f64::from_bits`; `f64::PI`, `f64::E`, and likewise `MAX`, `MIN`, `MIN_POSITIVE`, `EPSILON`,
`INFINITY` and `NAN`. An `f32` has them too. These functions are part of the library and not of the
system, so a program prints the same digits on Windows and on Linux. Nearly every result is the closest
number there is, and else the one beside it; `hypot` can be a little further off, and `powi` and `log(base)`
work in steps that each round, as they do in Rust. Rust asks the system for most of them, so its last
digit can differ between two systems, and from the one here.

**`char`**: `is_letter`, `is_digit`, `is_alphanumeric`, `is_space`, `is_upper`, `is_lower`, `to_upper`,
`to_lower`, `to_digit(base) -> option<i64>`; `to_char(code)` and `to_i64(c)`. `is_digit` and `is_space`
know the digits 0 to 9 and the white space of ASCII. What Rust asks about a character means what it
means there, for all of Unicode: `is_numeric`, `is_whitespace`, `is_uppercase`, `is_lowercase`,
`is_control`, and the ones for ASCII alone such as `is_ascii_digit` and `to_ascii_uppercase`.

**`string`**: `s[i]` is a byte, a number from 0 to 255, and `len` counts bytes. A slice can't
begin or end inside of a character; that is a runtime error. `push(c)` adds a
character, `pop`, `append(more)`, `clear`, `is_empty`, `slice(from, to)` or `s[a..b]`, `starts_with`,
`ends_with`, `contains`, `index_of(part) -> option<i64>`, `rfind`, `trim`, `trim_start`, `trim_end`,
`replace(old, new)`, `repeat(count)`, `rev`, `pad_start(width)`, `pad_end(width)`, `to_upper`,
`to_lower`, `parse_i64 -> option<i64>`, `parse_f64 -> option<f64>`, `split_once(at)`,
`strip_prefix(part)`, `strip_suffix(part)`. `split(at)`, `lines`, `words`, `chars`, `char_indices` and
`bytes` give lists, and `ints` and `floats` the numbers of a text. So do `splitn(count, at)`,
`split_inclusive`, `split_terminator`, `matches` and `match_indices`, and each that Rust has with an `r`
before its name, such as `rsplit` and `rmatches`, goes from the end. What to look for is a string, a
character, a list of characters, or a function that says so: `s.split(|c| c.is_space())`. A line ends
with `\n` or `\r\n`; a `\r` alone belongs to it. `trim` and
`words` take away white space of any kind, also a no-break space. `to_upper` and `to_lower` of a text
follow Unicode as Rust does: `ß` becomes `SS`, and a capital sigma at the end of a word gets the
form it has there.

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
order; of equal elements, `min` gives the first and `max` the last. An `f64` that is no number stands in
no order to any other: `<`, `<=`, `>` and `>=` are all `false` for it, as they are for two tuples, lists or
structs whose first difference is such a number, and `partial_cmp` gives `none`.

**`map`**: `m[key]`, `m[key] = value`, `insert(key, value)`, `get(key) -> option<V>`,
`get_or(key, other)`, `contains(key)`, `remove(key) -> option<V>`, `retain`, `keys`, `values`,
`entries -> vec<(K, V)>`, `extend(pairs)`, `drain`, `clear`, `is_empty`. `m.entry(key)` can be matched as
`Entry::Occupied(e)`, with `get`, `get_mut`, `into_mut`, `insert`, `remove` and `key`, or `Entry::Vacant(e)`, with `insert` and
`key`; the map is lent as long as the entry is used. A `BTreeMap` also has `first_entry`, `last_entry`, `pop_first`,
`pop_last`, `split_off(key)` and `range`, which takes `a..b` or a pair of `Included(a)`, `Excluded(b)` and `Unbounded`.

**`set`, `deque`, `heap`**: `insert(x)`, which says whether it is new, `contains`, `get(x)`, `take(x)`,
`remove`, `union`, `intersection`, `difference`, `is_subset`; `push_back`, `push_front`, `pop_back`, `pop_front`,
`front`, `back` and `d[i]`; `push`, `pop` and `peek`. `&a | &b`, `&a & &b`, `&a - &b` and `&a ^ &b` make a new set of two.
A `LinkedList` is a `deque` under another name. A `BinaryHeap` has `iter`, `into_vec`, `into_sorted_vec`, `drain`, `retain` and
`append`, and gives its elements in the order in which it keeps them.

**`option` and `result`**: `is_some`, `is_none`, `is_ok`, `is_err`, `unwrap`, `expect(why)`,
`unwrap_or(other)`, `unwrap_or_else(f)`, `unwrap_err`, `map(f)`, `map_err(f)`, `map_or(other, f)`,
`and_then(f)`, `or(other)`, `or_else(f)`, `ok_or(error)`, `ok_value`, `transpose`, `zip(other)`, `xor(other)`, `unzip`,
`is_some_and(f)`, `is_ok_and(f)`, `inspect(f)`, `inspect_err(f)`, `take`, `take_if(f)`, `replace(x)`, `insert(x)` and `get_or_insert_with(f)`.

**Files and the system** (*io*): `args() -> vec<string>` without the name of the program, `env(name)
-> option<string>`, `exists(path)`, `is_dir(path)`, `now_ms()`, `clock_ns()`, and `exit(code)`, which
doesn't return. These give a `result` whose error is a message that already names the path:
`read_file(path) -> result<string, string>`, `list_dir(path) -> result<vec<string>, string>`, and
with nothing but success to report `write_file(path, text)`, `append_file(path, text)`,
`create_dir(path)` and `remove_file(path)`, which are `result<unit, string>`. `heap_live()` is the
number of heap blocks in use; it has no effect.

A path is text in UTF-8 on Windows and any bytes on Linux. `/` works in paths on both.

A program may define a function with the same name as one of the library's. Its own comes first, but
after a dot the library's does if it has one for that kind of value: `s.trim()` is always the library's,
and so is what is called by its path, as in `std::cmp::max(a, b)`.
The names `print`, `print_text`, `eprint`, `format`, `panic`, `assert`, `assert_eq`, `clone`,
`to_f64`, `to_i64` and the other conversions, `exit`, `some`, `none`, `ok` and `err` can't be defined
again. `len` and `to_string` can, for a type of the program: `fn len(s: &Stack) -> i64`. A file that writes
`Some`, `None`, `Ok` or `Err` with a capital letter, as Rust does, may use the small words as names of its own,
such as `|err|` or `let none = 5;`; the canonical form then says the variants by their whole names, `option::none`
or `result::ok(x)`.

## Network

Sockets have the names they have in Rust: `TcpListener::bind`, `incoming`, `accept`, `local_addr`,
`TcpStream::connect` and `connect_timeout`, `read`, `read_exact`, `read_to_end`, `read_to_string`,
`write`, `write_all`, `flush`, `shutdown`, `peer_addr`, `set_read_timeout`, `set_write_timeout`,
`set_nonblocking`, `set_nodelay`, `try_clone` and `UdpSocket`. A socket is closed when its variable
goes out of scope. Everything that can fail gives a `result` with a text that says why, and `e.kind()`
tells the `ErrorKind`, such as `ErrorKind::WouldBlock`. A stream reads lines itself, so
`BufReader::new(stream)` is the stream. In a file that uses sockets, `write!`, `writeln!` and
`write_all` give a `result`, and `write_all(text.as_bytes())` is written `write_string(text)`.

A stream has no `lines()` that collects them, since a connection may stay open for ever. A `for`
loop over `reader.lines()` or `listener.incoming()` takes one at a time, as do `lines().next()` and
`lines().map(..).take_while(..)`.

```rust
fn main() -> result<unit, string> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut client = TcpStream::connect(listener.local_addr()?)?;
    client.write_string("one\ntwo\n")?;
    client.shutdown(Shutdown::Write)?;
    let (stream, _) = listener.accept()?;
    while let some(line) = stream.next_line() { print("got {}", line?); }
    ok()
}
```

### An HTTP server

`serve(address, handler)` answers HTTP/1.1 until the program is ended. The handler is a function
from a `Request` to a `Response`, usually a lambda, which may print and change the variables around
it.

```rust
fn main() {
    match args().first() {
        some(address) => serve(address, |req| match (req.method, req.path) {
            ("GET", "/") => text("hello"),
            ("POST", "/echo") => text(req.body).with_status(201),
            ("GET", path) if path.starts_with("/files/") => serve_file(
                "public",
                &path[7..path.len()],
            ),
            _ => not_found(),
        }),
        none => print("give an address, such as 127.0.0.1:8080"),
    }
}
```

A `Request` has `method`, `path` (with `%20` and the like decoded), `query` (what follows the `?`),
`headers`, `body` and `peer`, and the functions `header(name)` and `query_param(name)`, which give
an `option<string>`. A `Response` has `status`, `headers` and `body`, and is made by `text(s)`,
`html(s)`, `json(s)`, `respond(status, s)`, `not_found()`, `redirect(address)` and
`serve_file(folder, path)`, which reaches nothing outside of the folder and no name that starts with
a dot. `with_status` and
`with_header` change one. `HEAD` is answered like `GET`, without the body.

The server is one thread that goes from connection to connection, so a slow client holds up nobody,
but a handler that takes long holds up everybody, and one that panics ends the program. A request
may have 16 KiB of headers and 1 MiB of body, has to arrive within 30 seconds, and an idle
connection is closed after 60; at 1,000 connections the one that has waited longest makes room.
To answer on several cores, start threads that each call `serve_on` with a `try_clone()` of one
listener. `serve_on(listener, handler)` takes a socket that listens already, and
`serve_with(listener, limits, handler)` other limits as well: `http_limits()` gives the usual ones,
with the fields `max_head`, `max_body`, `max_connections`, `request_timeout_ms`, `idle_timeout_ms`
and `write_timeout_ms`.

### An HTTP client

`http_get(url)` and `http_post(url, body)` give a `result<Response, string>`, and so does
`http_request(method, url, headers, body, timeout_ms)`, where `headers` is a list of pairs such as
`[("Accept", "text/html")]`. Any status is an answer; an error says that none arrived. Redirects are
followed, at most ten. The first two give up after 30 seconds, and no answer may be larger than
64 MiB.

`https://` works on Windows, where the system does the encryption and checks the certificate of the
server. A program for Linux has no TLS and gets an error that says so. A server speaks plain HTTP;
for TLS, put a proxy in front of it.

## Changing a program while it runs

`graft run --hot <file|dir>` runs a program and watches its files. When one of them is saved, the
changed code goes to the running program, usually within a tenth of a second, and the program keeps
its variables, its open files and whatever it has done so far.

```graft
fn describe(tick: i64) -> string {
    "tick {tick}"
}

fn main() {
    let mut tick = 0;
    while tick < 1000 {
        tick += 1;
        print(describe(tick));
        sleep_ms(100);
    }
}
```

While this runs, change the text in `describe`, save, and the next line is printed in the new way.
Change what the loop in `main` does, and the loop goes on in the new code from its next round, with
`tick` as it was. After each change a line on the standard error output says what became of it:

```text
[hot] describe from now on (3 ms)
```

A changed function counts from its next call on. A loop that is running moves to the new code at the
end of a round, provided that the variables around it have the same names and types as before. If they
do not, for example because a new variable was declared before the loop, the loop goes on as it was,
the line says so, and the rest of the change still counts. A lambda that was handed over before, such
as the one a web server calls for every request, gets its new code too if it uses the same variables
around it. The same holds for structs: code that is running with values of the old shape is never
mixed with code for the new one. A loop over values that are made one by one goes on as it was, since
only the old code knows how far they are. A program with errors changes nothing; the errors are shown,
and the program goes on as it was until they are gone.

To look into a program that is running, put `dbg!(..)` around a value and save: from then on the value
is written to the standard error output each time it is worked out, with its place and its text, as in
`[main.gft:9] tick = 41`. `dbg!` gives the value back, so it can stand anywhere, and no function has to
say `uses io` for it.

With `--json` each line is an object, with `"hot"` saying what happened (`applied`, `errors` or
`failed`) and the names of the functions in `live`, `waiting`, `kept`, `inside` (their
lambdas are live) and `unused`. The browser editor
does the same with its button "Live", without saving first. Programs that run like this are a little
slower, because every call looks up where the newest code is.

The threads of a program take part in this in the same way. Only a change that starts the first thread
of a program, or takes away the last one, waits for the next start.

## Documentation without a network

The compiler carries its documentation, so what it prints fits the version that prints it.
`graft guide` prints the short page for who knows Rust, `graft guide list` the names of the topics on
this page and `graft guide <topic>` one of them, such as `graft guide ownership`. `graft guide examples`
lists complete programs for common tasks, and `graft guide examples word-count` prints the source of
one, ready to be saved to a file and changed.

## Editors

`graft lsp` is a language server for any editor that can use one, and there is an extension for VS
Code. How to set them up is in [editors/README.md](../editors/README.md). The server works on the
text the editor holds, saved or not, and reports what `graft check --json` reports for it. A folder
with a `main.gft` is checked as one project.

The server shows every error of `graft check`, also the plain ones that `graft run` reads as meant,
such as a missing `mut`; each of those has a quick fix, and one command fixes all of them.

Renaming changes a name everywhere it means the same thing, and only if the program means the same
afterwards. Otherwise it says why it cannot, for instance because the new name is taken, the file
has a syntax error, or the name belongs to the library. A function that an operator or `{}` calls,
such as `add` or `to_string`, keeps its name. Some names in code that is written as in Rust and read
in another way, such as a variable bound from `last_mut`, cannot be renamed either.

## Limits

`return f(..)` inside `f` itself becomes a jump, so it can go on for any number of rounds, unless
something that belongs to one round is lent to the next. Other recursion uses the stack, which is
64 MiB, and 16 MiB in a thread. A value of a struct takes at most 512 KiB, and the variables of one function
4 MiB; what a `vec`, a `map` or a `string` holds doesn't count.

A `dyn` can't be asked what type it is of (`dyn Any`), nor can an `error` (`downcast_ref`), and
`&mut dyn` can't be given a new value as a whole. A `dyn` of a trait with a type of its own (`type Out;`) can't say
which one that is.

A type parameter with `T: number` stands for a number, not for a type of your own with functions `add` or
`mul`, and what a type parameter with `const` stands for can't be worked out, as in `Ring<T, { N + 1 }>`. A loop with
`&mut` goes through the types of the library, not through a type with a function `into_iter`. What
`iter_mut()` gives can be changed in a loop or be one element that is looked for, as with `find` or
`min_by_key`, but not kept in a list, and a list can't be lent in two parts (`split_at_mut`). As a value,
a part such as `v[a..b]` is a copy, and so is what `rev`, `skip`, `filter`, `first`, `get`, `find` and `values` give:
a `Cell`, a `RefCell` or a lock that lies in an element itself can be changed in a loop over a list, a deque, a map or
`map.values()`, through `list[i]`, `for_each` and the first function after `iter()`, and elsewhere such a change is refused
(E0408). Keep such values in an `Rc`. `(*rc).clone()` gives another owner and no copy of what is behind the `Rc`.
`Rc::strong_count` counts the copies that `first`, `get` and `find` make, and a value ends at its last use, so a count
that is printed can be one more or less than in Rust.

The entries of a map that change are found by their key: `for (key, value) in map.iter_mut()` goes through all,
also with `enumerate`, and `map.get_mut(&key)` finds one, while `skip`, `filter`, `rev` or `take` after
`map.iter_mut()` are refused (E0407). A part of a list is meant by its ends, `v[r.start..r.end]`, not by a range that is
kept in `r`. A range or an iterator that was asked with `next()` can't be shown with `{:?}`.

A character has one character in the other case: for the hundred or so whose upper case is several, such
as `ß`, `c.to_uppercase()` gives the character itself, while a text gets all of them. `{:?}` writes
the characters that can't be seen by their number, as Rust does, but not the ones that have no meaning yet
nor the marks of every script.

The functions of what a type leads to with `impl Deref` are called on that itself, `names.0.len()` and not
`names.len()`. A width beside a `dyn` needs its text first:
`{:>8}` of `x.to_string()`. An integer without a type is an `i64`, so
`{:x}` of a negative one has 16 digits. `{:x?}` is not for lists and tuples. There is no `peek_mut` of a heap and no range
without a start as a value, `..5`.

A range of `u128` that is no loop by itself, as in `(1..=n).map(..)`, is a list of all its numbers, so it
takes 16 bytes for each. A `u128` is read from JSON only if a `u64` has room for it.

When a program ends with a runtime error or with `exit`, no function `drop` runs any more; Rust runs
them for a panic. There is no `static mut`; a `static` that changes holds a lock or an atomic number. A value that
only one can own, such as a `Mutex` or a `Receiver`, can't be copied out of a list; use `into_iter`, `pop`
or `remove`. `s.spawn` can't be called in a thread of the scope `s`, the parts of a list that
`chunks_mut` gives can't go to threads, and there is no `Arc::get_mut`, `Arc::make_mut` or `thread::current`.

What Rust hands on as an `impl Iterator` is a list here, worked out at once. A function can take values from it, by
`mut it: impl Iterator<Item = T>` or `it: &mut impl Iterator<Item = T>`, and the caller goes on where it stopped. A chain whose
lambdas print or change something can't be kept, handed on or returned like that, since it would happen at another time.

A variable that gives its values one by one without an end, such as `v.iter().cycle()` or `(1..).map(f)`,
answers `next()` and `by_ref()`. A question that stops at the first answer, such as `any`, `find`,
`position` or `nth`, is for one that ends. When the second side of a `zip` is the shorter one, the first
side has been asked for one more value, as in Rust, except where it is a list that `into_iter()` takes over.
The functions of a chain can't be called again for `cycle` when a `move` lambda changes something of its own there, `cmp` can't
compare two chains whose functions print, and neither can `peekable` look ahead in one: E0408 says so, and
`let all: Vec<_> = .. .collect();` before it is the answer.

There are no macros of your own, and there is no TLS of Graft's own, see Network.
There is no registry of packages and no choosing between versions of one. A trait stays in the file
that declares it, also in a package.

A batch file of Windows is not started by its name, since a shell would read its arguments as
commands. At most 16 pipes into children can be open at once. Writing to a file or a pipe with
`writeln!` ends the program if it fails, and what `BufWriter` holds is lost when the program ends
with `exit` or a panic. `lines()` gives one line at a time only directly after `for .. in`.

JSON is read down to 127 lists and objects inside of each other, as in `serde_json`. There is no
`json!`, no `#[serde(..)]`, and `{:?}` does not write a `Value`. Of a key that is there twice, the
last value counts, also when a struct is read, where `serde` would refuse it.

The language server does not open the sources of the library and does not highlight by meaning.

These words can't be names: `as`, `async`, `await`, `break`, `const`, `continue`, `else`,
`enum`, `false`, `fn`, `for`, `if`, `in`, `let`, `loop`, `match`, `mut`, `return`, `self`, `struct`,
`true`, `while`, `yield`.
