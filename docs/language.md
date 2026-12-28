# The Graft language

Everything the compiler accepts today, on one page. It is short enough to paste
into an agent's context. Every program below is compiled by `tests/docs.rs`.

## A program

```rust
// Comments stand on their own line, before the thing they describe.
fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        return a;
    }
    return gcd(b, a % b);
}

fn main() uses io {
    let mut i: i64 = 1;
    while i <= 3 {
        print(gcd(i * 12, 18));
        i = i + 1;
    }
}
```

A project is one `.gft` file or a folder of them. All files share one namespace,
there are no imports, and there must be one `fn main()`.

## Types

| Type | What it is | Where it may appear |
|---|---|---|
| `i64` | 64-bit signed integer | anywhere |
| `bool` | `true`, `false` | anywhere |
| `text` | constant text from a literal | anywhere |
| `[T; N]` | array of `i64` or `bool`, `1 <= N <= 4096` | a local variable |
| `vec` | growable array of `i64` on the heap, one owner | variables, parameters, results |
| `string` | growable bytes on the heap, one owner | variables, parameters, results |
| `struct` | named fields, copied by value | variables, parameters, results, fields |
| `&[T]`, `&mut [T]` | borrow of an array or a `vec` | a parameter |
| `&string` | read-only borrow of a `string` | a parameter |

`let` infers its type; `let x: i64 = 1;` spells it out. Variables are fixed unless
declared `let mut`. Parameters are never reassigned.

## Statements and operators

`let`, `let mut`, assignment, `if` / `else if` / `else`, `while`, `return`, and a
call on its own. `return` is always written out; a block has no value.

`||  &&  == !=  < <= > >=  + -  * / %  - !` in the usual order of precedence.
`&&` and `||` stop early. Arguments are evaluated left to right, and
an assignment evaluates its value before the index it stores to.

There is no undefined behaviour in arithmetic:

- `+ - *` wrap around at 64 bits;
- division or remainder by zero stops the program with exit code 101;
- an index outside an array, `vec`, `string` or `text` does the same.

## Effects

A function that prints, or calls one that does, says so with `uses io`. The
compiler rejects a missing declaration, so a signature without `uses` is a promise.

```rust
fn area(w: i64, h: i64) -> i64 {
    return w * h;
}

fn report(w: i64, h: i64) uses io {
    print_text("area: ");
    print(area(w, h));
}

fn main() uses io {
    report(6, 7);
}
```

## Structs

```rust
struct Point {
    x: i64,
    y: i64,
}

struct Line {
    from: Point,
    to: Point,
    name: text,
}

fn point(x: i64, y: i64) -> Point {
    return Point { x: x, y: y };
}

fn main() uses io {
    let origin = point(0, 0);
    let mut line = Line { from: origin, to: Point { x: 3, y: 4 }, name: "diagonal" };
    line.to.x = 30;
    print_text(line.name);
    print_text("\n");
    print(line.to.x + line.to.y);
}
```

Fields are `i64`, `bool`, `text` or another struct. A literal lists every field in
the order of the declaration. A call that returns a struct is bound to a variable
first; it cannot sit inside another expression.

## Arrays and borrows

```rust
fn sort(a: &mut [i64]) {
    let mut i = 1;
    while i < len(a) {
        let x = a[i];
        let mut j = i;
        while j > 0 && a[j - 1] > x {
            a[j] = a[j - 1];
            j = j - 1;
        }
        a[j] = x;
        i = i + 1;
    }
}

fn main() uses io {
    let mut xs = [5, 2, 9, -1];
    let mut seen = [false; 10];
    seen[2] = true;
    sort(&mut xs);
    print(xs[0]);
    print(len(seen));
}
```

A borrow exists only for the length of a call. It cannot be stored or returned, so
nothing can dangle and there are no lifetimes to write. Borrowing one variable twice
in a call when one of the borrows is `&mut` is an error.

## `vec` and `string`: one owner

```rust
fn squares(n: i64) -> vec {
    let mut v = vec_new();
    let mut i = 0;
    while i < n {
        v = vec_push(v, i * i);
        i = i + 1;
    }
    return v;
}

fn sum(a: &[i64]) -> i64 {
    let mut total = 0;
    let mut i = 0;
    while i < len(a) {
        total = total + a[i];
        i = i + 1;
    }
    return total;
}

fn vowels(s: &string) -> i64 {
    let mut n = 0;
    let mut i = 0;
    while i < len(s) {
        let c = byte_at(s, i);
        if c == 97 || c == 101 || c == 105 || c == 111 || c == 117 {
            n = n + 1;
        }
        i = i + 1;
    }
    return n;
}

fn main() uses io {
    let v = squares(5);
    print(sum(&v));
    let mut s = string_from("graft ");
    s = string_append(s, "a branch");
    s = string_push(s, 33);
    print_text(s);
    print_text("\n");
    print(vowels(&s));
}
```

Assigning a `vec` or `string`, passing it by name or returning it *moves* it: the old
name can no longer be used. `vec_push`, `string_push` and `string_append` take the
value and hand it back, hence `v = vec_push(v, x)`. What a function still owns when it
returns is freed there. There is no garbage collector and no reference counting.

A value must be moved on both sides of an `if` or on neither, and one that is moved in
a loop must be given a new value before the next round. The compiler says which (E0604,
E0605).

## Built-in functions

| Function | Effect | Meaning |
|---|---|---|
| `print(i64)` | `io` | the number and a newline |
| `print_text(text or string)` | `io` | the bytes, no newline |
| `len(x) -> i64` | | length of an array, `vec`, `string` or `text` |
| `byte_at(text or string, i64) -> i64` | | one byte, 0 to 255 |
| `vec_new() -> vec` | | an empty `vec` |
| `vec_push(vec, i64) -> vec` | | the same `vec`, one longer |
| `string_new() -> string` | | an empty `string` |
| `string_from(text) -> string` | | a copy on the heap |
| `string_push(string, i64) -> string` | | adds the low 8 bits as a byte |
| `string_append(string, text or string) -> string` | | adds all the bytes |
| `heap_live() -> i64` | | heap blocks alive now; 0 means nothing leaked |

## Recursion

`return f(...)` inside `f` itself becomes a jump, so it can go on for any number of
rounds. Any other recursion uses the stack, which is 16 MiB.

## Not in the language yet

Floating point, integers of other sizes, generics, enums and `match`, closures,
modules and packages, `for`, `break`, a `vec` or `string` inside a struct or an array,
reading files or input, threads.
