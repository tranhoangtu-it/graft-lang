"""More benchmark programs, of the kind people write: containers, texts, structs, trees.

As in `programs.py` every version does the same work the same way. A language without a
hash map in its library is left out where one is needed.
"""

# A million new keys in a hash map, then all of them looked up again.
MAP = {
    "gft": """fn main() uses io {
    let mut m: map<i64, i64> = new_map();
    let mut x = 1;
    for i in 0..1000000 {
        x = x * 6364136223846793005 + 1442695040888963407;
        m[x >> 20] = i;
    }
    let mut sum = 0;
    x = 1;
    for _ in 0..1000000 {
        x = x * 6364136223846793005 + 1442695040888963407;
        sum += m[x >> 20];
    }
    print("{} {}", len(m), sum);
}
""",
    "rs": """use std::collections::HashMap;
fn main() {
    let mut m: HashMap<i64, i64> = HashMap::new();
    let mut x: i64 = 1;
    for i in 0..1000000i64 {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        m.insert(x >> 20, i);
    }
    let mut sum = 0;
    x = 1;
    for _ in 0..1000000 {
        x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        sum += m[&(x >> 20)];
    }
    println!("{} {}", m.len(), sum);
}
""",
    "go": """package main

import "fmt"

func main() {
	m := map[int64]int64{}
	x := int64(1)
	for i := int64(0); i < 1000000; i++ {
		x = x*6364136223846793005 + 1442695040888963407
		m[x>>20] = i
	}
	var sum int64
	x = 1
	for i := 0; i < 1000000; i++ {
		x = x*6364136223846793005 + 1442695040888963407
		sum += m[x>>20]
	}
	fmt.Println(len(m), sum)
}
""",
}

# A text of 27 MB, put together from numbers and words, and one look at every byte of it.
TEXT = {
    "gft": """fn main() uses io {
    let mut s = "";
    for i in 0..3000000 {
        s.push_str(i.to_string());
        s.push_str(if i % 3 == 0 { ", " } else { " " });
    }
    let mut commas = 0;
    for b in s { if b == ',' { commas += 1; } }
    print("{} {}", len(s), commas);
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <inttypes.h>
static char *s;
static size_t len, cap;
static void add(const char *t) {
    size_t n = strlen(t);
    if (len + n > cap) {
        cap = cap * 2 > len + n ? cap * 2 : len + n;
        s = realloc(s, cap);
        if (!s) { abort(); }
    }
    memcpy(s + len, t, n);
    len += n;
}
int main(void) {
    char number[32];
    for (int64_t i = 0; i < 3000000; i++) {
        snprintf(number, sizeof number, "%" PRId64, i);
        add(number);
        add(i % 3 == 0 ? ", " : " ");
    }
    int64_t commas = 0;
    for (size_t i = 0; i < len; i++) { if (s[i] == ',') { commas++; } }
    printf("%zu %" PRId64 "\\n", len, commas);
    free(s);
    return 0;
}
""",
    "rs": """fn main() {
    let mut s = String::new();
    for i in 0..3000000i64 {
        s.push_str(&i.to_string());
        s.push_str(if i % 3 == 0 { ", " } else { " " });
    }
    let mut commas = 0;
    for b in s.bytes() { if b == b',' { commas += 1; } }
    println!("{} {}", s.len(), commas);
}
""",
    "go": """package main

import (
	"fmt"
	"strconv"
	"strings"
)

func main() {
	var b strings.Builder
	for i := 0; i < 3000000; i++ {
		b.WriteString(strconv.Itoa(i))
		if i%3 == 0 {
			b.WriteString(", ")
		} else {
			b.WriteString(" ")
		}
	}
	s := b.String()
	commas := 0
	for i := 0; i < len(s); i++ {
		if s[i] == ',' {
			commas++
		}
	}
	fmt.Println(len(s), commas)
}
""",
}

# The sun and four planets: structs of numbers in a list, changed in place.
NBODY = {
    "gft": """struct Body { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64 }

fn body(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64) -> Body {
    let year = 365.24;
    let sun = 39.47841760435743;
    Body { x, y, z, vx: vx * year, vy: vy * year, vz: vz * year, mass: mass * sun }
}

fn energy(b: &[Body]) -> f64 {
    let mut e = 0.0;
    for i in 0..len(b) {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for j in i + 1..len(b) {
            let dx = b[i].x - b[j].x;
            let dy = b[i].y - b[j].y;
            let dz = b[i].z - b[j].z;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    e
}

fn advance(b: &mut [Body], dt: f64) {
    let n = len(b);
    for i in 0..n {
        for j in i + 1..n {
            let dx = b[i].x - b[j].x;
            let dy = b[i].y - b[j].y;
            let dz = b[i].z - b[j].z;
            let d2 = dx * dx + dy * dy + dz * dz;
            let mag = dt / (d2 * sqrt(d2));
            let mi = b[i].mass * mag;
            let mj = b[j].mass * mag;
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    }
    for i in 0..n {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}

fn main() uses io {
    let mut b = [
        body(0, 0, 0, 0, 0, 0, 1),
        body(4.84143144246472090, -1.16032004402742839, -0.103622044471123109, 0.00166007664274403694, 0.00769901118419740425, -0.0000690460016972063023, 0.000954791938424326609),
        body(8.34336671824457987, 4.12479856412430479, -0.403523417114321381, -0.00276742510726411831, 0.00499852801234917238, 0.0000230417297573763929, 0.000285885980666130812),
        body(12.8943695621391310, -15.1111514016986312, -0.223307578892655734, 0.00296460137564761618, 0.00237847173959480950, -0.0000296589568540237556, 0.0000436624404335156298),
        body(15.3796971148509165, -25.9193146099879641, 0.179258772950371181, 0.00268067772490389322, 0.00162824170038242295, -0.0000951592254519715870, 0.0000515138902046611451),
    ];
    let before = energy(b);
    for _ in 0..2000000 {
        advance(&mut b, 0.01);
    }
    print("{before:.9} {energy(b):.9}");
}
""",
    "c": """#include <math.h>
#include <stdio.h>
typedef struct { double x, y, z, vx, vy, vz, mass; } Body;
#define N 5
#define YEAR 365.24
#define SUN 39.47841760435743
static Body b[N] = {
    {0, 0, 0, 0, 0, 0, SUN},
    {4.84143144246472090, -1.16032004402742839, -0.103622044471123109, 0.00166007664274403694 * YEAR, 0.00769901118419740425 * YEAR, -0.0000690460016972063023 * YEAR, 0.000954791938424326609 * SUN},
    {8.34336671824457987, 4.12479856412430479, -0.403523417114321381, -0.00276742510726411831 * YEAR, 0.00499852801234917238 * YEAR, 0.0000230417297573763929 * YEAR, 0.000285885980666130812 * SUN},
    {12.8943695621391310, -15.1111514016986312, -0.223307578892655734, 0.00296460137564761618 * YEAR, 0.00237847173959480950 * YEAR, -0.0000296589568540237556 * YEAR, 0.0000436624404335156298 * SUN},
    {15.3796971148509165, -25.9193146099879641, 0.179258772950371181, 0.00268067772490389322 * YEAR, 0.00162824170038242295 * YEAR, -0.0000951592254519715870 * YEAR, 0.0000515138902046611451 * SUN},
};
static double energy(void) {
    double e = 0;
    for (int i = 0; i < N; i++) {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for (int j = i + 1; j < N; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}
static void advance(double dt) {
    for (int i = 0; i < N; i++) {
        for (int j = i + 1; j < N; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            double mi = b[i].mass * mag, mj = b[j].mass * mag;
            b[i].vx -= dx * mj; b[i].vy -= dy * mj; b[i].vz -= dz * mj;
            b[j].vx += dx * mi; b[j].vy += dy * mi; b[j].vz += dz * mi;
        }
    }
    for (int i = 0; i < N; i++) { b[i].x += dt * b[i].vx; b[i].y += dt * b[i].vy; b[i].z += dt * b[i].vz; }
}
int main(void) {
    double before = energy();
    for (int i = 0; i < 2000000; i++) { advance(0.01); }
    printf("%.9f %.9f\\n", before, energy());
    return 0;
}
""",
    "rs": """struct Body { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64 }
fn body(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64) -> Body {
    let year = 365.24;
    let sun = 39.47841760435743;
    Body { x, y, z, vx: vx * year, vy: vy * year, vz: vz * year, mass: mass * sun }
}
fn energy(b: &[Body]) -> f64 {
    let mut e = 0.0;
    for i in 0..b.len() {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for j in i + 1..b.len() {
            let dx = b[i].x - b[j].x;
            let dy = b[i].y - b[j].y;
            let dz = b[i].z - b[j].z;
            e -= b[i].mass * b[j].mass / (dx * dx + dy * dy + dz * dz).sqrt();
        }
    }
    e
}
fn advance(b: &mut [Body], dt: f64) {
    let n = b.len();
    for i in 0..n {
        for j in i + 1..n {
            let dx = b[i].x - b[j].x;
            let dy = b[i].y - b[j].y;
            let dz = b[i].z - b[j].z;
            let d2 = dx * dx + dy * dy + dz * dz;
            let mag = dt / (d2 * d2.sqrt());
            let mi = b[i].mass * mag;
            let mj = b[j].mass * mag;
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    }
    for i in 0..n {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}
fn main() {
    let mut b = vec![
        body(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0),
        body(4.84143144246472090, -1.16032004402742839, -0.103622044471123109, 0.00166007664274403694, 0.00769901118419740425, -0.0000690460016972063023, 0.000954791938424326609),
        body(8.34336671824457987, 4.12479856412430479, -0.403523417114321381, -0.00276742510726411831, 0.00499852801234917238, 0.0000230417297573763929, 0.000285885980666130812),
        body(12.8943695621391310, -15.1111514016986312, -0.223307578892655734, 0.00296460137564761618, 0.00237847173959480950, -0.0000296589568540237556, 0.0000436624404335156298),
        body(15.3796971148509165, -25.9193146099879641, 0.179258772950371181, 0.00268067772490389322, 0.00162824170038242295, -0.0000951592254519715870, 0.0000515138902046611451),
    ];
    let before = energy(&b);
    for _ in 0..2000000 { advance(&mut b, 0.01); }
    println!("{:.9} {:.9}", before, energy(&b));
}
""",
    "go": """package main

import (
	"fmt"
	"math"
)

type Body struct{ x, y, z, vx, vy, vz, mass float64 }

func body(x, y, z, vx, vy, vz, mass float64) Body {
	year := 365.24
	sun := 39.47841760435743
	return Body{x, y, z, vx * year, vy * year, vz * year, mass * sun}
}

func energy(b []Body) float64 {
	e := 0.0
	for i := 0; i < len(b); i++ {
		e += 0.5 * b[i].mass * (b[i].vx*b[i].vx + b[i].vy*b[i].vy + b[i].vz*b[i].vz)
		for j := i + 1; j < len(b); j++ {
			dx := b[i].x - b[j].x
			dy := b[i].y - b[j].y
			dz := b[i].z - b[j].z
			e -= b[i].mass * b[j].mass / math.Sqrt(dx*dx+dy*dy+dz*dz)
		}
	}
	return e
}

func advance(b []Body, dt float64) {
	n := len(b)
	for i := 0; i < n; i++ {
		for j := i + 1; j < n; j++ {
			dx := b[i].x - b[j].x
			dy := b[i].y - b[j].y
			dz := b[i].z - b[j].z
			d2 := dx*dx + dy*dy + dz*dz
			mag := dt / (d2 * math.Sqrt(d2))
			mi := b[i].mass * mag
			mj := b[j].mass * mag
			b[i].vx -= dx * mj
			b[i].vy -= dy * mj
			b[i].vz -= dz * mj
			b[j].vx += dx * mi
			b[j].vy += dy * mi
			b[j].vz += dz * mi
		}
	}
	for i := 0; i < n; i++ {
		b[i].x += dt * b[i].vx
		b[i].y += dt * b[i].vy
		b[i].z += dt * b[i].vz
	}
}

func main() {
	b := []Body{
		body(0, 0, 0, 0, 0, 0, 1),
		body(4.84143144246472090, -1.16032004402742839, -0.103622044471123109, 0.00166007664274403694, 0.00769901118419740425, -0.0000690460016972063023, 0.000954791938424326609),
		body(8.34336671824457987, 4.12479856412430479, -0.403523417114321381, -0.00276742510726411831, 0.00499852801234917238, 0.0000230417297573763929, 0.000285885980666130812),
		body(12.8943695621391310, -15.1111514016986312, -0.223307578892655734, 0.00296460137564761618, 0.00237847173959480950, -0.0000296589568540237556, 0.0000436624404335156298),
		body(15.3796971148509165, -25.9193146099879641, 0.179258772950371181, 0.00268067772490389322, 0.00162824170038242295, -0.0000951592254519715870, 0.0000515138902046611451),
	}
	before := energy(b)
	for i := 0; i < 2000000; i++ {
		advance(b, 0.01)
	}
	fmt.Printf("%.9f %.9f\\n", before, energy(b))
}
""",
}

# Lists of lists of numbers, multiplied the way it is written down.
MATRIX = {
    "gft": """fn matrix(n: i64, seed: i64) -> vec<vec<f64>> {
    let mut m: vec<vec<f64>> = [];
    for i in 0..n {
        let mut row: vec<f64> = [];
        for j in 0..n { row.push(to_f64((i * j + seed) % 100) / 10.0); }
        m.push(row);
    }
    m
}

fn multiply(a: &[vec<f64>], b: &[vec<f64>]) -> vec<vec<f64>> {
    let n = len(a);
    let mut c: vec<vec<f64>> = [];
    for i in 0..n {
        let mut row: vec<f64> = [];
        for j in 0..n {
            let mut sum = 0.0;
            for k in 0..n { sum += a[i][k] * b[k][j]; }
            row.push(sum);
        }
        c.push(row);
    }
    c
}

fn main() uses io {
    let c = multiply(matrix(400, 1), matrix(400, 7));
    let mut trace = 0.0;
    for i in 0..len(c) { trace += c[i][i]; }
    print("{trace:.3}");
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static double **matrix(int64_t n, int64_t seed) {
    double **m = malloc(n * sizeof *m);
    for (int64_t i = 0; i < n; i++) {
        m[i] = malloc(n * sizeof **m);
        for (int64_t j = 0; j < n; j++) { m[i][j] = (double)((i * j + seed) % 100) / 10.0; }
    }
    return m;
}
static double **multiply(double **a, double **b, int64_t n) {
    double **c = malloc(n * sizeof *c);
    for (int64_t i = 0; i < n; i++) {
        c[i] = malloc(n * sizeof **c);
        for (int64_t j = 0; j < n; j++) {
            double sum = 0.0;
            for (int64_t k = 0; k < n; k++) { sum += a[i][k] * b[k][j]; }
            c[i][j] = sum;
        }
    }
    return c;
}
int main(void) {
    int64_t n = 400;
    double **c = multiply(matrix(n, 1), matrix(n, 7), n);
    double trace = 0.0;
    for (int64_t i = 0; i < n; i++) { trace += c[i][i]; }
    printf("%.3f\\n", trace);
    return 0;
}
""",
    "rs": """fn matrix(n: usize, seed: usize) -> Vec<Vec<f64>> {
    let mut m = Vec::new();
    for i in 0..n {
        let mut row = Vec::new();
        for j in 0..n { row.push(((i * j + seed) % 100) as f64 / 10.0); }
        m.push(row);
    }
    m
}
fn multiply(a: &[Vec<f64>], b: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = a.len();
    let mut c = Vec::new();
    for i in 0..n {
        let mut row = Vec::new();
        for j in 0..n {
            let mut sum = 0.0;
            for k in 0..n { sum += a[i][k] * b[k][j]; }
            row.push(sum);
        }
        c.push(row);
    }
    c
}
fn main() {
    let c = multiply(&matrix(400, 1), &matrix(400, 7));
    let mut trace = 0.0;
    for i in 0..c.len() { trace += c[i][i]; }
    println!("{:.3}", trace);
}
""",
    "go": """package main

import "fmt"

func matrix(n, seed int) [][]float64 {
	var m [][]float64
	for i := 0; i < n; i++ {
		var row []float64
		for j := 0; j < n; j++ {
			row = append(row, float64((i*j+seed)%100)/10.0)
		}
		m = append(m, row)
	}
	return m
}

func multiply(a, b [][]float64) [][]float64 {
	n := len(a)
	var c [][]float64
	for i := 0; i < n; i++ {
		var row []float64
		for j := 0; j < n; j++ {
			sum := 0.0
			for k := 0; k < n; k++ {
				sum += a[i][k] * b[k][j]
			}
			row = append(row, sum)
		}
		c = append(c, row)
	}
	return c
}

func main() {
	c := multiply(matrix(400, 1), matrix(400, 7))
	trace := 0.0
	for i := 0; i < len(c); i++ {
		trace += c[i][i]
	}
	fmt.Printf("%.3f\\n", trace)
}
""",
}

# Trees of two million nodes, each in memory of its own, made, counted and freed.
TREE = {
    "gft": """struct Node { left: option<Node>, right: option<Node> }

fn build(depth: i64) -> Node {
    if depth == 0 { return Node { left: none, right: none }; }
    Node { left: some(build(depth - 1)), right: some(build(depth - 1)) }
}

fn count(n: &Node) -> i64 {
    let mut sum = 1;
    if let some(left) = n.left { sum += count(left); }
    if let some(right) = n.right { sum += count(right); }
    sum
}

fn main() uses io {
    let mut sum = 0;
    for _ in 0..5 { sum += count(build(18)); }
    print(sum);
}
""",
    "c": """#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <inttypes.h>
typedef struct Node { struct Node *left, *right; } Node;
static Node *build(int64_t depth) {
    Node *n = malloc(sizeof *n);
    if (!n) { abort(); }
    n->left = depth == 0 ? NULL : build(depth - 1);
    n->right = depth == 0 ? NULL : build(depth - 1);
    return n;
}
static int64_t count(const Node *n) {
    int64_t sum = 1;
    if (n->left) { sum += count(n->left); }
    if (n->right) { sum += count(n->right); }
    return sum;
}
static void drop(Node *n) {
    if (n->left) { drop(n->left); }
    if (n->right) { drop(n->right); }
    free(n);
}
int main(void) {
    int64_t sum = 0;
    for (int i = 0; i < 5; i++) {
        Node *n = build(18);
        sum += count(n);
        drop(n);
    }
    printf("%" PRId64 "\\n", sum);
    return 0;
}
""",
    "rs": """struct Node { left: Option<Box<Node>>, right: Option<Box<Node>> }
fn build(depth: i64) -> Node {
    if depth == 0 { return Node { left: None, right: None }; }
    Node { left: Some(Box::new(build(depth - 1))), right: Some(Box::new(build(depth - 1))) }
}
fn count(n: &Node) -> i64 {
    let mut sum = 1;
    if let Some(left) = &n.left { sum += count(left); }
    if let Some(right) = &n.right { sum += count(right); }
    sum
}
fn main() {
    let mut sum = 0;
    for _ in 0..5 { sum += count(&build(18)); }
    println!("{}", sum);
}
""",
    "go": """package main

import "fmt"

type Node struct{ left, right *Node }

func build(depth int64) *Node {
	if depth == 0 {
		return &Node{}
	}
	return &Node{build(depth - 1), build(depth - 1)}
}

func count(n *Node) int64 {
	sum := int64(1)
	if n.left != nil {
		sum += count(n.left)
	}
	if n.right != nil {
		sum += count(n.right)
	}
	return sum
}

func main() {
	var sum int64
	for i := 0; i < 5; i++ {
		sum += count(build(18))
	}
	fmt.Println(sum)
}
""",
}

# Six million bytes of input, split into lines and words, with the numbers added up.
SPLIT = {
    "gft": """fn main() uses io {
    let text = read_input();
    let mut sum = 0;
    let mut words = 0;
    let mut longest = 0;
    for line in text.lines() {
        for word in line.split(" ") {
            words += 1;
            longest = max(longest, len(word));
            if let some(n) = word.parse_i64() { sum += n; }
        }
    }
    print("{words} {longest} {sum}");
}
""",
    "rs": """use std::io::Read;
fn main() {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text).unwrap();
    let mut sum: i64 = 0;
    let mut words = 0;
    let mut longest = 0;
    for line in text.lines() {
        for word in line.split(" ") {
            words += 1;
            longest = longest.max(word.len());
            if let Ok(n) = word.parse::<i64>() { sum += n; }
        }
    }
    println!("{words} {longest} {sum}");
}
""",
    "go": """package main

import (
	"fmt"
	"io"
	"os"
	"strconv"
	"strings"
)

func main() {
	data, _ := io.ReadAll(os.Stdin)
	var sum int64
	words, longest := 0, 0
	for _, line := range strings.Split(strings.TrimSuffix(string(data), "\\n"), "\\n") {
		for _, word := range strings.Split(line, " ") {
			words++
			longest = max(longest, len(word))
			if n, err := strconv.ParseInt(word, 10, 64); err == nil {
				sum += n
			}
		}
	}
	fmt.Println(words, longest, sum)
}
""",
}

MORE = {"map": MAP, "text": TEXT, "nbody": NBODY, "matrix": MATRIX, "tree": TREE, "split": SPLIT}


def input_of(name: str) -> str:
    """What a program reads."""
    if name != "split":
        return ""
    return "".join(f"item{i} {i * 7919 % 100003} some words {i}\n" for i in range(200000))
