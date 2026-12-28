# The Graft language

The whole language on one page, so that it can be pasted into an agent's context. `tests/docs.rs`
compiles and runs every program below. How to work with the compiler from a program, with patches
and a session that stays open, is described in [protocol.md](protocol.md).

## A program

```rust
// A comment stands above the thing it describes.
const LIMIT: i64 = 3;

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        return a;
    }
    return gcd(b, a % b);
}

fn main() uses io {
    for i in 1..=LIMIT {
        print("gcd of {} and 18 is {}", i * 12, gcd(i * 12, 18));
    }
}
```

A project is one `.gft` file or a folder of them, and it needs one `fn main()`. The syntax is
close to Rust's. Where the two differ, the compiler usually recognises the Rust spelling (and
often the one from Python, Go or C) and answers with the Graft one as a fix.

There is one way to write down a program, the one `graft fmt` produces. A few other forms are
read as well and mean the same: the last expression of a function without `return`, `loop` for
`while true`, `{name}` and `{a + b}` inside a template, `if let`, `while let` and `let .. else` for
a `match`, and `x as f64` for `to_f64(x)`. Comments can stand anywhere, also as `/* .. */`; they
are moved above the statement they are in. What Rust asks for and Graft does not need is left out:
`pub`, `#[derive(..)]`, bounds such as `<T: Ord>`, and the `*` in front of a borrowed variable.

## Types

| Type | Values |
|---|---|
| `i64` | 64-bit integers: `42`, `1_000_000`, `0xff`, `0b101`, and `'a'`, which is 97 |
| `f64` | floating-point numbers: `1.5`, `2e10` |
| `bool` | `true`, `false` |
| `string` | bytes, normally UTF-8: `"text"`, with `\n \r \t \0 \\ \" \x41 \u{1F600}` |
| `vec<T>` | a list that can grow: `[1, 2, 3]`, `[]` |
| `map<K, V>` | values found by key, in the order they were added: `new_map()` |
| `option<T>` | `some(x)` or `none` |
| `result<T, E>` | `ok(x)` or `err(e)` |
| `[T; N]` | an array of fixed size on the stack: `let a: [i64; 100] = [0; 100];` |
| `struct`, `enum` | types of your own, see below |
| `fn(A, B) -> C` | the name of a function without effects, given to another function |

A variable gets its type from its value, and `let v: vec<string> = [];` spells it out where the
value doesn't say enough. Variables stay as they are unless they are declared with `let mut`. An
integer literal is also accepted where an `f64` is wanted. Other conversions are written out:
`to_f64(n)`, `to_i64(x)`, `to_string(x)`, `s.parse_i64()`, `s.parse_f64()`. `to_i64` rounds towards
zero, and gives `i64::MIN` for a number that does not fit.

A list literal is a `vec`. `[value; count]` has the same value `count` times. An array has to be
declared with its type. It holds plain values such as numbers, up to 4,096 of them, can't be
assigned as a whole, and is handed to functions as `&[T]` or `&mut [T]`, as a `vec` can be.

## Statements and expressions

`let`, assignment (`=`, `+=`, `-=`, ...), `if`, `match`, `while`, `for`, `loop`, `break`,
`continue` and `return`. `if` and `match` can also be used as a value. An expression that does
nothing but give a value can't stand alone: `trim(s);` is an error, and `let _ = f();` says that
the value isn't needed.

`for i in 0..n` counts up to but not including `n`, and `0..=n` includes it. `for x in list`,
`for i, x in list`, `for key, value in map` and `for byte in string` go through what is there. To
change the elements in place, write `for x in &mut list`.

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

## Printing

A string literal is a template when it is the first argument of `print`, `eprint`, `format` or
`panic`, the second of `assert`, or the third of `assert_eq`. Every `{}` in it stands for one of the
values that follow, and `{name}` or `{a + b}` holds the value itself. `{:8}` makes the value
at least 8 characters wide, `{:<8}` and `{:>8}` choose the side, `{:08}` fills up with zeros,
`{:.2}` rounds to two digits, `{:>10.2}` does both, and `{:x}` is hexadecimal. Braces themselves
are written `{{` and `}}`, but only in a template: in any other string they are ordinary
characters, and `{name}` there is an error if there is such a variable, because it would not be
filled in. Any value can be printed, including lists, maps, structs and enums. An `f64` always
shows a point, as in `7.0`.

```rust
struct Point {
    x: i64,
    y: i64,
}

fn main() uses io {
    let p = Point { x: 3, y: -4 };
    print("{} has x = {:>4} and {:.2}", p, p.x, 2.0 / 3.0);
    print([1.5, 2.0]);
    let line = format("{:<6}|{:04}|{:x}", "ab", 42, 255);
    print(line);
}
```

`print` ends the line. `print_text(s)` writes one string as it is, without a template and without
ending the line. `eprint` works like `print` and writes to the error output. A program whose output
can't be written, because the disk is full or nobody reads it any more, ends with exit code 1.

## Effects

A function that prints, reads, looks at the clock or calls a function that does says so with
`uses io`. The compiler insists on it, so a signature without `uses` is a promise. `panic` and
`assert` are not effects.

```rust
fn area(w: i64, h: i64) -> i64 {
    return w * h;
}

fn report(w: i64, h: i64) uses io {
    print("area: {}", area(w, h));
}

fn main() uses io {
    report(6, 7);
}
```

## Structs, enums and `match`

```rust
enum Shape {
    Dot,
    Circle(f64),
    Box(Size),
}

struct Size {
    width: f64,
    height: f64,
}

fn area(shape: &Shape) -> f64 {
    return match shape {
        Shape::Dot => 0.0,
        Shape::Circle(r) => f64::PI * r * r,
        Shape::Box(size) => size.width * size.height,
    };
}

fn name(sides: i64) -> string {
    return match sides {
        3 => "triangle",
        4 | 5 => "a few",
        6..=20 => "many",
        _ => "other",
    };
}

fn main() uses io {
    let width = 2.0;
    let shapes = [Shape::Dot, Shape::Circle(1), Shape::Box(Size { width, height: 3 })];
    for s in shapes {
        print("{}: {:.2}", s, area(s));
    }
    print(name(5));
    match shapes[2] {
        Shape::Box(size) => print(size.height),
        _ => {}
    }
}
```

A struct literal gives every field a value, in any order, and `width` alone means `width: width`.
Variants are always written with the name of their enum. The values of a variant have no names; if
there are several that need explaining, give the variant one struct. A pattern is a variant, a
number, a character, a range such as `'a'..='z'`, a string such as `"yes"` or a constant. `_` fits
everything, and so does any other name, which then stands for the value: `other => print(other)`.
Several patterns are joined by `|`. A `match` has to cover every case. An arm is an expression, a
statement such as `return x`, or a block.

A type may contain itself, directly or inside a list, as in `enum Tree { Leaf, Node(Tree, i64, Tree)
}`.

## Ownership

Numbers, `bool`s and structs made of them are copied. A `string`, `vec` or `map`, and anything
that contains one, belongs to one variable, field or element at a time. Assigning it, returning
it or passing it to a parameter that takes it *moves* it, and the old name can't be used any
more. When its owner goes out of scope, it is freed. `clone(x)` makes a copy.

A parameter of type `&T` only looks at a value, and one of type `&mut T` may change it in place.
`&[T]` looks at a list or an array.

```rust
fn longest(words: &[string]) -> string {
    let mut best = "";
    for w in words {
        if len(w) > len(best) {
            best = clone(w);
        }
    }
    return best;
}

fn add_twice(words: &mut vec<string>, word: string) {
    push(words, clone(word));
    push(words, word);
}

fn main() uses io {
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
other way. With `&` instead of `&mut` it can be read but not changed. A borrow can't be stored in
another value or returned, so there are no lifetimes to write.

`for x in list` and `match value` leave the list and the value in place if they are used again
later. Then `x` is only looked at, and to keep it you write `clone(x)`. If nothing uses them again,
`x` is yours to move on: `for x in list { out.push(x); }` copies nothing. A list can't be changed
while a loop goes through it. In an arm of a `match`, the matched variable can be changed as soon
as what the pattern found isn't mentioned any more. Other fields of the same struct can be used
and changed all the time.

A value can't be moved out of an element of a list. Use `clone`, `remove`, `pop` or
`replace(&mut place, new)`, which gives back the old value.

## Errors

A function that can fail returns a `result`, or an `option` if there is nothing to explain. `?`
takes the value out, or returns early with the error. A `result` that nobody looks at is an
error, like any other value that is worked out for nothing.

```rust
struct Date {
    year: i64,
    month: i64,
}

fn number(text: &string) -> result<i64, string> {
    return match parse_i64(text) {
        some(n) => ok(n),
        none => err(format("`{}` is not a number", text)),
    };
}

fn parse(text: &string) -> result<Date, string> {
    let parts = split(text, "-");
    if len(parts) != 2 {
        return err("a date is written year-month");
    }
    let month = number(parts[1])?;
    if month < 1 || month > 12 {
        return err(format("there is no month {}", month));
    }
    return ok(Date { year: number(parts[0])?, month });
}

fn main() uses io {
    for text in ["2026-12", "2026-13", "2026-x"] {
        match parse(text) {
            ok(date) => print(date),
            err(why) => print("error: {}", why),
        }
    }
}
```

`main` may be `fn main() -> result<unit, string> uses io` and end with `return ok();`. An error then
goes to the error output, with `error: ` before it, and the exit code is 1. For things that can only
go wrong because the program is wrong, there are `panic("..")`, `assert(condition, "..")`,
`x.unwrap()` and `x.expect("..")`.

## Generic functions and types

```rust
struct Pair<A, B> {
    first: A,
    second: B,
}

fn largest<T>(list: &[T]) -> option<T> {
    let mut best = first(list)?;
    for x in list {
        if x > best {
            best = clone(x);
        }
    }
    return some(best);
}

fn keep<T>(list: &[T], wanted: fn(&T) -> bool) -> vec<T> {
    let mut out: vec<T> = [];
    for x in list {
        if wanted(x) {
            push(&mut out, clone(x));
        }
    }
    return out;
}

fn is_even(n: &i64) -> bool {
    return n % 2 == 0;
}

fn main() uses io {
    print(largest(["pear", "plum", "fig"]));
    print(keep([1, 2, 3, 4], is_even));
    print(Pair { first: 1, second: "one" });
}
```

Type parameters need no bounds. A value of type `T` can be compared, cloned, printed and used as a
key of a map, whatever `T` turns out to be, and a function is checked with only that in mind. The
types are never written at a call: they follow from the arguments and from what is expected.

There are no closures. A function that takes a function is given the name of one.

## Maps

```rust
fn main() uses io {
    let mut seen: map<string, i64> = new_map();
    for word in words("the cat and the hat") {
        seen[word] = seen.get_or(word, 0) + 1;
    }
    print(seen);
    print(seen["the"]);
    print(seen.get("dog"));
    let mut names = seen.keys();
    names.sort();
    for name in names {
        print_text(name + " ");
    }
    print("");
}
```

Reading a key that isn't there with `m[key]` stops the program, `m.get(key)` gives an `option`.
A key can be of any type. A set is a `map<T, bool>`. The entries keep the order in which they were
added, except that `remove` puts the last entry in the place of the one that goes.

## Modules

In a folder, `main.gft` holds the root of the project and every other file beside it is a module
with the name of the file: what `shapes.gft` defines is used elsewhere as `shapes::area(..)` and
`shapes::Shape`. A folder inside it is one module made of all its files, so what `draw/svg.gft` and
`draw/png.gft` define belongs to `draw`. A name without a module is looked for in the module where
it is used, then at the root, then in the library. There is nothing to import and nothing to
declare. The code of another file is used with its module: `let s = shapes::Shape::Dot;`.

## Tests

Every function whose name starts with `test_` is a test. `graft test <file or folder>` runs them
all, each in a process of its own. A test fails if it panics, if an `assert` or `assert_eq(got,
wanted)` doesn't hold, or if it returns an error.

```rust
fn double(n: i64) -> i64 {
    return n * 2;
}

fn main() uses io {
    print(double(21));
}

fn test_double() {
    assert_eq(double(4), 8);
    assert(double(-1) < 0, "the sign must stay");
}
```

## The library

All of these can be called as functions or as methods. Where a name exists for several types, the
first argument decides. Those marked *io* need `uses io`. What a function gives is written behind
it unless it is plain.

Most of them only look at their arguments, so nothing has to be cloned for them. They take over
what is put somewhere: what you `push` or `insert`, the key and the value of a new entry in a map,
and the `other` of `get_or`. `min`, `max`, `clamp`, and all functions of `option` and `result` except
the four that start with `is_` take their arguments over as well, because they give one of them
back. What the others give back is a value of its own; `m.get(key)` and `v.first()`, for example,
give a copy.

**Any value**: `print`, `eprint`, `print_text` (*io*), `format`, `to_string`, `clone`, `len`, `min`,
`max`, `clamp(x, low, high)`, `hash`, `replace(&mut place, new)`, `assert`, `assert_eq`, `panic`.
Equal values have the same `hash`, but only within one run: the next one starts from another number.

**`i64`**: `abs`, `pow(base, exponent)` with an exponent that isn't negative, `to_f64`; `is_letter`,
`is_digit` and `is_space` for a byte, which know ASCII only; `i64::MAX`, `i64::MIN`.

**`f64`**: `abs`, `sqrt`, `floor`, `ceil`, `round`, `trunc`, `exp`, `ln`, `log2`, `log10`, `pow`,
`sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)`, `is_nan`, `is_finite`, `to_i64`,
`to_bits`, `f64::from_bits`; `f64::PI`, `f64::E`, and likewise `MAX`, `MIN`, `MIN_POSITIVE`,
`EPSILON`, `INFINITY` and `NAN`.

**`string`**: `s[i]` is a byte, a number from 0 to 255, and `len` counts bytes. `push(byte)` adds one
of them and `push_char(code)` a whole character, so `s.push_char('é')` adds two bytes. `pop`,
`append(more)`, `clear`, `is_empty`, `slice(from, to)`, `starts_with`, `ends_with`, `contains`,
`index_of(part) -> option<i64>`, `index_of_from(part, from) -> option<i64>`, `trim`, `trim_start`,
`trim_end`, `replace(old, new)`, `repeat(count)`, `pad_start(width)` and `pad_end(width)` for
columns, `parse_i64 -> option<i64>`, `parse_f64 -> option<f64>`. `split(at)`, `lines` (without the
line breaks), `words` and `chars` give a `vec<string>`, and `codes` gives the numbers of the
characters as a `vec<i64>`. `to_upper`, `to_lower`, `is_letter` know the letters of all scripts;
`is_digit` and `is_space` ask whether the whole string is made of `0` to `9` or of white space. So
`for c in s.chars() { if c.is_letter() { .. } }` is right for any text.

**`vec`**: `push`, `pop -> option<T>`, `insert(i, x)`, `remove(i) -> T`, `swap_remove(i) -> T`,
`truncate(count)`, `clear`, `append(more)`, `slice(from, to)`, `first -> option<T>`, `last ->
option<T>`, `is_empty`, `index_of(x) -> option<i64>`, `contains(x)`, `swap(i, j)`, `reverse`,
`sort`, `sort_by(less)` with `fn less(a: &T, b: &T) -> bool`, and `join(between)` for a list of
strings. Sorting happens in place and keeps equal elements in order; structs are compared field by
field. The functions that don't change the length work on arrays as well.

**`map`**: `m[key]`, `m[key] = value`, `insert(key, value)`, `get(key) -> option<V>`,
`get_or(key, other)`, `contains(key)`, `remove(key) -> option<V>`, `keys -> vec<K>`,
`values -> vec<V>`, `clear`, `is_empty`.

**`option` and `result`**: `is_some`, `is_none`, `is_ok`, `is_err`, `unwrap`, `expect(why)`,
`unwrap_or(other)`, `unwrap_err`, `ok_or(error)`, `ok_value`.

**Files and the system** (*io*): `args() -> vec<string>` without the name of the program, `env(name)
-> option<string>`, `read_line() -> option<string>` without the line break, `read_input() -> string`
for all that is left, `exists(path)`, `is_dir(path)`, `now_ms()`, `clock_ns()`, and `exit(code)`,
which doesn't return. These give a `result` whose error is a message that already names the path:
`read_file(path) -> result<string, string>`, `list_dir(path) -> result<vec<string>, string>`, and
with nothing but success to report `write_file(path, text)`, `append_file(path, text)`,
`create_dir(path)` and `remove_file(path)`, which are `result<unit, string>`. `heap_live()` is the
number of heap blocks in use; it has no effect.

A path is text in UTF-8 on Windows and any bytes on Linux. `/` works in paths on both.

A program may define a function with the same name as one of the library's. Its own comes first.
The names `print`, `print_text`, `eprint`, `format`, `panic`, `assert`, `assert_eq`, `clone`,
`to_f64`, `to_i64`, `exit`, `some`, `none`, `ok` and `err` can't be defined again. `len` and
`to_string` can, for a type of the program: `fn len(s: &Stack) -> i64`.

## Limits

`return f(..)` inside `f` itself becomes a jump, so it can go on for any number of rounds, unless
something that belongs to one round is lent to the next. Other recursion uses the stack, which is
64 MiB. A value of a struct takes at most 512 KiB, and the variables of one function
4 MiB; what a `vec`, a `map` or a `string` holds doesn't count.

There are no tuples, closures, traits, integers of other sizes, threads, network functions or
packages. These words can't be names: `as`, `async`, `await`, `break`, `const`, `continue`, `else`,
`enum`, `false`, `fn`, `for`, `if`, `in`, `let`, `loop`, `match`, `mut`, `return`, `self`, `struct`,
`true`, `uses`, `while`, `yield`.