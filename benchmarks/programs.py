"""The benchmark programs, one source per language, and the synthetic project.

Every version of a program does the same work the same way (same loops, same
64-bit integers, same recursion), so a table compares compilers and not
algorithms. `compare.py` refuses to time a program whose output differs.
"""

FIB = {
    "gft": """fn fib(n: i64) -> i64 {
    if n < 2 {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn main() uses io {
    print(fib(38));
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <inttypes.h>
static int64_t fib(int64_t n) { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }
int main(void) { printf("%" PRId64 "\\n", fib(38)); return 0; }
""",
    "rs": """fn fib(n: i64) -> i64 { if n < 2 { return n; } fib(n - 1) + fib(n - 2) }
fn main() { println!("{}", fib(38)); }
""",
    "go": """package main

import "fmt"

func fib(n int64) int64 {
	if n < 2 {
		return n
	}
	return fib(n-1) + fib(n-2)
}

func main() { fmt.Println(fib(38)) }
""",
    "js": """function fib(n) { if (n < 2) { return n; } return fib(n - 1) + fib(n - 2); }
console.log(fib(38));
""",
    "py": """def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

print(fib(38))
""",
}

LOOP = {
    "gft": """fn work(n: i64) -> i64 {
    let mut acc = 0;
    let mut i = 0;
    while i < n {
        acc = acc + i * i % 7 - i / 3 % 5;
        i += 1;
    }
    return acc;
}

fn main() uses io {
    print(work(400000000));
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <inttypes.h>
static int64_t work(int64_t n) {
    int64_t acc = 0;
    for (int64_t i = 0; i < n; i++) { acc = acc + i * i % 7 - (i / 3) % 5; }
    return acc;
}
int main(void) { printf("%" PRId64 "\\n", work(400000000)); return 0; }
""",
    "rs": """fn work(n: i64) -> i64 {
    let mut acc: i64 = 0;
    let mut i: i64 = 0;
    while i < n { acc = acc + i * i % 7 - (i / 3) % 5; i += 1; }
    acc
}
fn main() { println!("{}", work(400000000)); }
""",
    "go": """package main

import "fmt"

func work(n int64) int64 {
	var acc int64
	for i := int64(0); i < n; i++ {
		acc = acc + i*i%7 - (i/3)%5
	}
	return acc
}

func main() { fmt.Println(work(400000000)) }
""",
}

CALLS = {
    "gft": """fn square(x: i64) -> i64 {
    return x * x;
}

fn mix(a: i64, b: i64) -> i64 {
    return (a * 31 + b) % 1000003;
}

fn work(n: i64) -> i64 {
    let mut acc = 0;
    let mut i = 0;
    while i < n {
        acc = mix(acc, square(i % 1000));
        i += 1;
    }
    return acc;
}

fn main() uses io {
    print(work(200000000));
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <inttypes.h>
static int64_t square(int64_t x) { return x * x; }
static int64_t mix(int64_t a, int64_t b) { return (a * 31 + b) % 1000003; }
static int64_t work(int64_t n) {
    int64_t acc = 0;
    for (int64_t i = 0; i < n; i++) { acc = mix(acc, square(i % 1000)); }
    return acc;
}
int main(void) { printf("%" PRId64 "\\n", work(200000000)); return 0; }
""",
    "rs": """fn square(x: i64) -> i64 { x * x }
fn mix(a: i64, b: i64) -> i64 { (a * 31 + b) % 1000003 }
fn work(n: i64) -> i64 {
    let mut acc: i64 = 0;
    let mut i: i64 = 0;
    while i < n { acc = mix(acc, square(i % 1000)); i += 1; }
    acc
}
fn main() { println!("{}", work(200000000)); }
""",
    "go": """package main

import "fmt"

func square(x int64) int64 { return x * x }
func mix(a, b int64) int64 { return (a*31 + b) % 1000003 }
func work(n int64) int64 {
	var acc int64
	for i := int64(0); i < n; i++ {
		acc = mix(acc, square(i%1000))
	}
	return acc
}

func main() { fmt.Println(work(200000000)) }
""",
}

# A growable array of 5,000,000 numbers, then a sieve over it: memory and
# bounds checks, where the two loops above only touch registers. C has no
# growable array, so it grows one by doubling, like the others do inside.
SIEVE = {
    "gft": """fn ones(n: i64) -> vec<i64> {
    let mut v: vec<i64> = [];
    let mut i = 0;
    while i < n {
        v.push(1);
        i += 1;
    }
    return v;
}

fn sieve(v: &mut [i64]) -> i64 {
    let n = len(v);
    let mut count = 0;
    let mut i = 2;
    while i < n {
        if v[i] == 1 {
            count += 1;
            let mut j = i * i;
            while j < n {
                v[j] = 0;
                j += i;
            }
        }
        i += 1;
    }
    return count;
}

fn main() uses io {
    let mut v = ones(5000000);
    print(sieve(&mut v));
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>
static int64_t *ones(int64_t n) {
    int64_t cap = 4, len = 0;
    int64_t *v = malloc(cap * sizeof *v);
    for (int64_t i = 0; i < n; i++) {
        if (len == cap) { cap *= 2; v = realloc(v, cap * sizeof *v); }
        if (!v) { abort(); }
        v[len++] = 1;
    }
    return v;
}
static int64_t sieve(int64_t *v, int64_t n) {
    int64_t count = 0;
    for (int64_t i = 2; i < n; i++) {
        if (v[i] == 1) {
            count++;
            for (int64_t j = i * i; j < n; j += i) { v[j] = 0; }
        }
    }
    return count;
}
int main(void) {
    int64_t n = 5000000;
    int64_t *v = ones(n);
    printf("%" PRId64 "\\n", sieve(v, n));
    free(v);
    return 0;
}
""",
    "rs": """fn ones(n: i64) -> Vec<i64> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < n { v.push(1); i += 1; }
    v
}
fn sieve(v: &mut [i64]) -> i64 {
    let n = v.len();
    let mut count = 0;
    let mut i = 2;
    while i < n {
        if v[i] == 1 {
            count += 1;
            let mut j = i * i;
            while j < n { v[j] = 0; j += i; }
        }
        i += 1;
    }
    count
}
fn main() { let mut v = ones(5000000); println!("{}", sieve(&mut v)); }
""",
    "go": """package main

import "fmt"

func ones(n int64) []int64 {
	var v []int64
	for i := int64(0); i < n; i++ {
		v = append(v, 1)
	}
	return v
}

func sieve(v []int64) int64 {
	n := int64(len(v))
	var count int64
	for i := int64(2); i < n; i++ {
		if v[i] == 1 {
			count++
			for j := i * i; j < n; j += i {
				v[j] = 0
			}
		}
	}
	return count
}

func main() { v := ones(5000000); fmt.Println(sieve(v)) }
""",
}

# Which points stay near zero: nothing but numbers with a point.
MANDEL = {
    "gft": """fn escape(cx: f64, cy: f64) -> i64 {
    let mut x: f64 = 0.0;
    let mut y: f64 = 0.0;
    let mut i = 0;
    while i < 200 {
        let xx = x * x;
        let yy = y * y;
        if xx + yy > 4.0 {
            return i;
        }
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
        i += 1;
    }
    return i;
}

fn main() uses io {
    let mut sum = 0;
    let mut j = 0;
    while j < 1000 {
        let mut i = 0;
        while i < 1000 {
            sum += escape(to_f64(i) / 400.0 - 2.0, to_f64(j) / 400.0 - 1.25);
            i += 1;
        }
        j += 1;
    }
    print(sum);
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <inttypes.h>
static int64_t escape(double cx, double cy) {
    double x = 0.0, y = 0.0;
    int64_t i = 0;
    while (i < 200) {
        double xx = x * x, yy = y * y;
        if (xx + yy > 4.0) { return i; }
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
        i++;
    }
    return i;
}
int main(void) {
    int64_t sum = 0;
    for (int64_t j = 0; j < 1000; j++)
        for (int64_t i = 0; i < 1000; i++)
            sum += escape((double)i / 400.0 - 2.0, (double)j / 400.0 - 1.25);
    printf("%" PRId64 "\\n", sum);
    return 0;
}
""",
    "rs": """fn escape(cx: f64, cy: f64) -> i64 {
    let (mut x, mut y) = (0.0f64, 0.0f64);
    let mut i = 0i64;
    while i < 200 {
        let (xx, yy) = (x * x, y * y);
        if xx + yy > 4.0 { return i; }
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
        i += 1;
    }
    i
}
fn main() {
    let mut sum = 0i64;
    for j in 0..1000i64 { for i in 0..1000i64 { sum += escape(i as f64 / 400.0 - 2.0, j as f64 / 400.0 - 1.25); } }
    println!("{}", sum);
}
""",
    "go": """package main

import "fmt"

func escape(cx, cy float64) int64 {
	x, y := 0.0, 0.0
	i := int64(0)
	for i < 200 {
		xx, yy := x*x, y*y
		if xx+yy > 4.0 {
			return i
		}
		y = 2.0*x*y + cy
		x = xx - yy + cx
		i++
	}
	return i
}

func main() {
	var sum int64
	for j := int64(0); j < 1000; j++ {
		for i := int64(0); i < 1000; i++ {
			sum += escape(float64(i)/400.0-2.0, float64(j)/400.0-1.25)
		}
	}
	fmt.Println(sum)
}
""",
}

# Two million numbers in a list are sorted and counted in a map. C has neither in its
# library, so it is left out here.
SORTED = {
    "gft": """fn main() uses io {
    let mut v: vec<i64> = [];
    let mut x = 12345;
    for i in 0..2000000 {
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF;
        v.push(x);
    }
    v.sort();
    let mut m: map<i64, i64> = new_map();
    for n in v {
        let k = n % 100000;
        m[k] = m.get_or(k, 0) + 1;
    }
    print("{} {} {}", v[0], v[1000000], len(m));
}
""",
    "rs": """use std::collections::HashMap;
fn main() {
    let mut v: Vec<i64> = Vec::new();
    let mut x: i64 = 12345;
    for _ in 0..2000000 {
        x = x.wrapping_mul(1103515245).wrapping_add(12345) & 0x7FFFFFFF;
        v.push(x);
    }
    v.sort();
    let mut m: HashMap<i64, i64> = HashMap::new();
    for n in &v { *m.entry(n % 100000).or_insert(0) += 1; }
    println!("{} {} {}", v[0], v[1000000], m.len());
}
""",
    "go": """package main

import (
	"fmt"
	"slices"
)

func main() {
	var v []int64
	x := int64(12345)
	for i := 0; i < 2000000; i++ {
		x = (x*1103515245 + 12345) & 0x7FFFFFFF
		v = append(v, x)
	}
	slices.Sort(v)
	m := map[int64]int64{}
	for _, n := range v {
		m[n%100000]++
	}
	fmt.Println(v[0], v[1000000], len(m))
}
""",
}

PROGRAMS = {"fib": FIB, "loop": LOOP, "calls": CALLS, "sieve": SIEVE, "mandel": MANDEL, "sorted": SORTED}

FUNCTIONS_PER_FILE = 500
# Each function can call the one before it, in chains of this length. `main` calls
# the head of every chain, so no compiler may skip a function as unreachable.
CHAIN = 50


def function(lang: str, k: int, bump: int) -> str:
    """Function `k` of the synthetic project."""
    c = k + bump
    if lang == "c":
        call = f"    if (x < 0) {{ return f{k - 1}(x + 1); }}\n" if k % CHAIN else ""
        return (f"int64_t f{k}(int64_t x) {{\n{call}    int64_t a = x + {c};\n    int64_t b = a * 2;\n"
                f"    if (b > 100) {{ return b - 100; }}\n    return b + a % 7;\n}}\n")
    if lang == "rs":
        call = f"    if x < 0 {{\n        return f{k - 1}(x + 1);\n    }}\n" if k % CHAIN else ""
        return (f"pub fn f{k}(x: i64) -> i64 {{\n{call}    let a: i64 = x + {c};\n    let b: i64 = a * 2;\n"
                f"    if b > 100 {{\n        return b - 100;\n    }}\n    return b + a % 7;\n}}\n")
    if lang == "go":
        call = f"\tif x < 0 {{\n\t\treturn f{k - 1}(x + 1)\n\t}}\n" if k % CHAIN else ""
        return (f"func f{k}(x int64) int64 {{\n{call}\ta := x + {c}\n\tb := a * 2\n"
                f"\tif b > 100 {{\n\t\treturn b - 100\n\t}}\n\treturn b + a%7\n}}\n")
    call = f"    if x < 0 {{\n        return f{k - 1}(x + 1);\n    }}\n" if k % CHAIN else ""
    return (f"fn f{k}(x: i64) -> i64 {{\n{call}    let a: i64 = x + {c};\n    let b: i64 = a * 2;\n"
            f"    if b > 100 {{\n        return b - 100;\n    }}\n    return b + a % 7;\n}}\n")


def graft_name(k: int) -> str:
    """The name function `k` has outside its file, which is a module."""
    return f"m{k // FUNCTIONS_PER_FILE:05}::f{k}"


def project(lang: str, n: int, bump: int = 0) -> dict:
    """Files of a project with `n` functions, 500 to a file. `bump` changes a
    constant in the middle function only, which is what an edit does."""
    files = {}
    edited = n // 2
    heads = [min(n, lo + CHAIN) - 1 for lo in range(0, n, CHAIN)]
    calls = [f"f{k}(3)" for k in heads]
    for lo in range(0, n, FUNCTIONS_PER_FILE):
        hi = min(n, lo + FUNCTIONS_PER_FILE)
        body = "\n".join(function(lang, k, bump if k == edited else 0) for k in range(lo, hi))
        i = lo // FUNCTIONS_PER_FILE
        if lang == "c":
            files[f"m{i:05}.c"] = "#include <stdint.h>\n" + body
        elif lang == "go":
            files[f"m{i:05}.go"] = "package main\n\n" + body
        elif lang == "rs":
            files[f"m{i:05}.rs"] = ("use super::*;\n" if lo else "") + body
        else:
            files[f"m{i:05}.gft"] = body
    if lang == "c":
        files["main.c"] = ("#include <stdint.h>\n#include <inttypes.h>\n#include <stdio.h>\n"
                           + "".join(f"int64_t f{k}(int64_t x);\n" for k in heads)
                           + "int main(void) {\n    int64_t sum = 0;\n"
                           + "".join(f"    sum = sum + {c};\n" for c in calls)
                           + "    printf(\"%\" PRId64 \"\\n\", sum);\n    return 0;\n}\n")
    elif lang == "go":
        files["go.mod"] = "module bench\n\ngo 1.21\n"
        files["main.go"] = ("package main\n\nimport \"fmt\"\n\nfunc main() {\n\tvar sum int64\n"
                            + "".join(f"\tsum = sum + {c}\n" for c in calls) + "\tfmt.Println(sum)\n}\n")
    elif lang == "rs":
        mods = [name[:-3] for name in sorted(files)]
        files["main.rs"] = ("#![allow(unused_imports)]\n" + "".join(f"mod {m};\npub use {m}::*;\n" for m in mods)
                            + "fn main() {\n    let mut sum: i64 = 0;\n"
                            + "".join(f"    sum = sum + {c};\n" for c in calls)
                            + "    println!(\"{}\", sum);\n}\n")
    else:
        files["main.gft"] = ("fn main() uses io {\n    let mut sum: i64 = 0;\n"
                             + "".join(f"    sum += {graft_name(k)}(3);\n" for k in heads) + "    print(sum);\n}\n")
    return files
