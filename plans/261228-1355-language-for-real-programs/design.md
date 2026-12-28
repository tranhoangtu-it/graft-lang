# Design notes

What was decided while the language was completed, and why. The code is the authority;
`docs/language.md` describes the result for people who use it.

## Runtime

- One system stub per target: `__system(which, a..g)`. `which` is a Linux system call number or an index into the Windows import table. Everything else in the runtime is Graft source under `src/prelude/`: the common files plus one of `windows.gft` and `linux.gft`.
- The library is parsed once per process. A function in it is checked and compiled the first time something needs it: `FnCode.needs` lists the symbols a function uses that are not functions of the project (library functions, instances of generic functions, drop, clone and show code), and `closure.rs` closes the linker input over them.
- Functions of a library file belong to the module `std::<file>`. Names that start with `__` belong to no module, so inside them other library names are written in full (`f64::abs`).
- Standard output is buffered: written out when full, at exit, before a runtime error, before reading standard input, and after every line when it is a console.
- Runtime errors: cold code after the function hands over the values of the message, the line relative to the function, and the record of the function (`[first line][distance to the file name][name]`). The linker fills in the first two words, so moving a function in its file never recompiles it. Inlined code reports the line of the call. A runtime error exits with 101, an error returned by `main` with 1.
- A list is `{capacity at -8, length, elements}`. Capacity 0 marks a literal in read-only memory or an empty list, which is copied before its first change, so a string literal costs nothing.

## Types

- One string type. A literal is a `string` like any other; the read-only representation above is what made a second type unnecessary.
- Owned: `string vec map` and any struct or enum that contains one. Everything else is copied.
- A value of type `&T` or `&mut T` stands for the place it borrows. Reading it copies when `T` is copied, otherwise only a borrow of it can be taken. `&T` is the word itself when `T` takes one word, else the address; `&mut T` is always the address; a slice is the address of `{length, elements}`.
- Enums are a tag and the words of the largest variant. A type that contains itself is boxed there automatically, so there is no `box` to write.
- Integer literals adapt to `f64`. `[..]` in a `let` without a type is an array if it is not empty and its elements are copied, otherwise a `vec`; anywhere else it is a `vec`. Arrays stay in local variables (E0401).
- A frame may take 8 MiB at most (E0409). A type without values is refused (E0503).

## Generics

- `fn name<T, U>(..)`, `struct Pair<A, B> {..}`, `enum Tree<T> {..}`, without bounds: every value can be compared, cloned, hashed and shown, functions excepted where they stand alone. That covers what the containers need and leaves nothing to declare.
- A generic function is checked once; its notes mention `T`, and lowering substitutes. An instance is a function named `name<i64>`. A program that needs ever larger types is refused when it is built.
- Type arguments are never written at a call. They come from the arguments, then from the expected type.
- `drop`, `clone`, comparison, hashing and showing of structs and enums are written by the compiler; those of containers are library functions over a few raw operations (`__load`, `__store`, `__stride`, ..).

## Tree

- The shapes are listed at the top of `src/ast.rs`. `a += b`, `if let`, `while let`, `let .. else`, `a..=b` and `{name}` in a template are read and stored as the plain form (`a = a + b`, `match`, `a..b + 1`, `{}` with its value behind the template), so there is one tree for one meaning. The printer writes `a = a + b` as `a += b`.
- Hex literals and numbers with `_` keep their spelling.
- The printer breaks lines at 100 characters.

## Borrows and moves

- Only parameters, loop variables and names bound by a pattern hold borrows. One call may not use the same variable twice when one use is `&mut`, and an operand that an earlier operand only looks at must not be changed by a later one (E0404, with `clone` as the fix).
- A parameter of type `&T` takes `x` or `&x`. `&mut` is written out, except for the receiver of a method call and for a parameter that is `&mut` already. A parameter by value given `&x` is an error with a fix (E0405).
- An owned value made on the spot can be lent to a call: it is dropped when the call returns.
- `for x in v` and the arms of `match e` that bind an owned part take a local variable apart, but only provisionally. The checker records each of them as a `Taker` with the variables it binds. When the value is used again and nothing it bound was moved on for good, the taker comes to only look: the types noted for its variables become borrows, and lowering follows the notes. If something was moved on, the later use is the error (E0602). So `for x in v { print(x); } print(v);` is right, and `for x in v { out.push(x); }` copies nothing. Two agents that saw the language for the first time both stumbled over the stricter rule before.
- What a loop or a `match` looks into cannot be changed inside.
- Moving out of a field or an element is an error with the fix `clone(..)`; `replace(&mut place, value)` swaps a value out.
- A value moved on one path cannot be used after the paths meet (E0602). A `break` counts as reached in every round, so what an earlier round moved away is gone after the loop.

## Modules

- `main.gft` is the root, every file beside it a module, and every folder a module made of all its files. Items carry their full name in the tree; the printer writes the last part.
- A plain name means the module's own item, then the root's, then the library's. So a program may define its own `min`; the names the compiler itself treats specially (`print`, `len`, ..) are reserved.
- `value.f(..)` also finds `f` in the module where the type of `value` is declared.
- A misspelt or unqualified name is looked for in the other modules and offered as a fix.

## Printing

- The first literal given to `print`, `eprint`, `format`, `panic`, `assert` and `assert_eq` is a template. `{name}` in any other string that names a variable is an error with the fix `format(..)` (E0212), because it is always a slip.
- `{:.2}` rounds the exact binary value, ties to even. Numbers print as the shortest text that reads back as the same number.

## Numbers

- `exp`, `ln`, `sin` and the others are written in Graft after fdlibm and are at most one unit in the last place away from the exact answer. `tests/math.rs` checks that against answers of 60 digits. Large angles are reduced with integers.

## Tools

- `graft test` builds one program that holds all tests and runs the one named by its argument, each in its own process, side by side.
- `graft fix` applies the fixes the checker offers, one round at a time, until nothing is left to apply. Fixes can overlap, so applying a whole round of patches at once would not be safe.
- `fmt`, `tree`, `patch` and `fix` take a file or a folder and name the files they change.
