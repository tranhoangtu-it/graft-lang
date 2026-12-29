// Parts of lists that are lent to be changed: `&mut list[a..b]`.
#![allow(unused)]

fn bump(v: &mut [i64]) -> i64 {
    let mut t = 0;
    for x in v.iter_mut() {
        *x += 1;
        t += *x;
    }
    t
}
fn find(p: &mut [usize], mut i: usize) -> usize {
    while p[i] != i {
        p[i] = p[p[i]];
        i = p[i];
    }
    i
}
fn total(v: &[i64]) -> i64 {
    v.iter().sum()
}
fn quick(v: &mut [i64]) {
    if v.len() < 2 {
        return;
    }
    let p = v[v.len() - 1];
    let mut k = 0;
    for i in 0..v.len() - 1 {
        if v[i] < p {
            v.swap(i, k);
            k += 1;
        }
    }
    let e = v.len() - 1;
    v.swap(k, e);
    quick(&mut v[..k]);
    quick(&mut v[k + 1..]);
}
struct Grid {
    w: usize,
    cells: Vec<i64>,
    n: i64,
}
impl Grid {
    fn set(&mut self, y: usize, x: usize, n: i64) {
        let row = &mut self.cells[y * self.w..(y + 1) * self.w];
        row[x] = n;
        self.n += 1;
    }
    fn early(&mut self, y: usize) -> i64 {
        let row = &mut self.cells[y * self.w..(y + 1) * self.w];
        for x in 0..row.len() {
            if row[x] == 0 {
                row[x] = 9;
                return x as i64;
            }
        }
        -1
    }
}

fn on_letcall() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let n = bump(&mut v[2..4]);
    println!("{n}");
    println!("{:?}", v);
}
fn on_inexpr() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut t = 0;
    t += bump(&mut v[2..4]);
    println!("{t}");
    println!("{:?}", v);
}
fn on_incond() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    if bump(&mut v[2..4]) > 3 {
        println!("yes");
    }
    println!("{:?}", v);
}
fn on_inprint() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    println!("{}", bump(&mut v[2..4]));
    println!("{:?}", v);
}
fn on_name() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[2..4];
    row[0] = 9;
    println!("{:?}", v);
}
fn on_namecall() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[2..4];
    let n = bump(row);
    println!("{n}");
    println!("{:?}", v);
}
fn on_nameloop() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..];
    for x in row.iter_mut() {
        *x *= 2;
    }
    println!("{:?}", v);
}
fn on_forloop() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for x in &mut v[1..3] {
        *x *= 2;
    }
    for x in v[4..].iter_mut() {
        *x = 0;
    }
    println!("{:?}", v);
}
fn on_nested() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let a = &mut v[1..5];
    let b = &mut a[1..3];
    b[0] = 7;
    a[0] = 8;
    println!("{:?}", v);
}
fn on_lenof() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..4];
    let n = row.len();
    row.swap(0, n - 1);
    row.sort();
    row.reverse();
    println!("{:?}", v);
}
fn on_chunks() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for c in v.chunks_mut(2) {
        c[0] = 0;
    }
    println!("{:?}", v);
}
fn on_chunksenum() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for (i, c) in v.chunks_mut(2).enumerate() {
        c[1] = i as i64;
        for x in c {
            *x += 1;
        }
    }
    println!("{:?}", v);
}
fn on_exact() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for c in v.chunks_exact_mut(3) {
        c.reverse();
    }
    println!("{:?}", v);
}
fn on_first() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[2..];
    if let Some(x) = row.first_mut() {
        *x = 0;
    }
    println!("{:?}", v);
}
fn on_quick() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut q = vec![5, 3, 9, 1, 7, 2, 2, 8];
    quick(&mut q);
    println!("{:?}", q);
    println!("{:?}", v);
}
fn on_unionfind() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut p: Vec<usize> = (0..8).collect();
    let r = &mut p[4..8];
    for i in 0..4 {
        r[i] = i;
    }
    let mut j = find(r, 0);
    while j < 3 {
        r[j] = j + 1;
        j = find(r, j + 1);
    }
    println!("{:?}", p);
    println!("{:?}", v);
}
fn on_total() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..3];
    row[1] = 10;
    println!("{}", total(row));
    println!("{:?}", row);
    println!("{:?}", v);
}
fn on_inloop() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for y in 0..2 {
        let row = &mut v[y * 3..(y + 1) * 3];
        for x in 0..3 {
            if x == 2 {
                continue;
            }
            row[x] = 0;
        }
    }
    println!("{:?}", v);
}
fn on_breaks() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for y in 0..2 {
        let row = &mut v[y * 3..(y + 1) * 3];
        if row[0] == 4 {
            break;
        }
        row[0] = 0;
    }
    println!("{:?}", v);
}
fn on_strings() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut s = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let r = &mut s[1..];
    r[0].push('x');
    r[1] = "y".to_string();
    println!("{:?}", s);
    println!("{:?}", v);
}
fn on_bytes() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut b = b"hello world".to_vec();
    let r = &mut b[2..7];
    r[0] = b'L';
    r.reverse();
    println!("{}", String::from_utf8(b).unwrap());
    println!("{:?}", v);
}
fn on_bytes_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut b = vec![0u8; 20];
    {
        let r = &mut b[9..12];
        r.fill(7);
    }
    let r = &mut b[..3];
    r[1] = 5;
    println!("{:?}", b);
    println!("{:?}", v);
}
fn on_fillpart() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    v[1..3].fill(0);
    v[3..].copy_from_slice(&[7, 8, 9]);
    println!("{:?}", v);
}
fn on_zip() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..4];
    for (a, b) in row.iter_mut().zip([10, 20, 30]) {
        *a += b;
    }
    println!("{:?}", v);
}
fn on_swapparts() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[2..];
    let n = row.len() / 2;
    let x = &mut row[..n];
    x[0] = 100;
    row[n] = 50;
    println!("{:?}", v);
}
fn on_arrays() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut a = [[0i64; 3]; 3];
    let r = &mut a[1][1..];
    r[0] = 5;
    println!("{:?}", a);
    println!("{:?}", v);
}
fn on_array() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut a = [1, 2, 3, 4, 5];
    let r = &mut a[1..4];
    r[2] = 9;
    println!("{:?}", a);
    println!("{:?}", v);
}
fn on_typed() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row: &mut [i64] = &mut v[2..4];
    row[1] = 8;
    println!("{:?}", v);
}
fn on_closure() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..3];
    let mut f = |i: usize| row[i] += 5;
    f(0);
    f(1);
    println!("{:?}", v);
}
fn on_iterpart() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    v[1..4].iter_mut().for_each(|x| *x += 1);
    v[2..]
        .iter_mut()
        .enumerate()
        .for_each(|(i, x)| *x = i as i64);
    println!("{:?}", v);
}
fn on_max() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    if let Some(x) = v[1..4].iter_mut().max() {
        *x = 0;
    }
    println!("{:?}", v);
}
fn on_empty() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[3..3];
    for x in row.iter_mut() {
        *x = 0;
    }
    println!("{}", row.len());
    println!("{:?}", v);
}
fn on_twocalls() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let t = bump(&mut v[..3]) + bump(&mut v[3..]);
    println!("{t}");
    println!("{:?}", v);
}
fn on_twoparts() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut w = vec![9, 8, 7];
    {
        let a = &mut v[..2];
        let b = &mut w[1..];
        a[0] = b[0];
        b[1] = a[1];
    }
    println!("{:?}", w);
    println!("{:?}", v);
}
fn on_reuse() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[0..2];
    row[0] = 5;
    v.push(1);
    let row = &mut v[5..];
    row[1] = 6;
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_rename() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..];
    row[0] = 5;
    let row = &mut row[1..];
    row[0] = 6;
    let n = v.len();
    println!("{n}");
    println!("{:?}", v);
}
fn on_derived() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..];
    let x = &mut row[1];
    *x = 50;
    let y = row.last_mut().unwrap();
    *y = 51;
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_returned() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn f_returned(v: &mut Vec<i64>, k: usize) -> usize {
        let row = &mut v[..k];
        for x in row.iter_mut() {
            if *x == 2 {
                *x = 20;
                return k;
            }
        }
        row[0] = 9;
        row.len() + 1
    }
    println!("{} {}", f_returned(&mut v, 3), f_returned(&mut v, 1));
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_tryout() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn f_tryout(v: &mut Vec<i64>, s: &str) -> Result<i64, std::num::ParseIntError> {
        let row = &mut v[..2];
        row[0] = s.parse()?;
        row[1] = 7;
        Ok(row[0])
    }
    println!(
        "{:?} {:?}",
        f_tryout(&mut v, "12").is_ok(),
        f_tryout(&mut v, "x").is_err()
    );
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_matchpart() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    if let [a, b] = &mut v[1..3] {
        *a = 70;
        *b = 80;
    }
    println!("{:?}", v);
}
fn on_arrayzero() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut a = [1, 2, 3, 4, 5];
    let k = 3;
    {
        let r = &mut a[..k];
        r[0] = r.len() as i32;
        r[2] = r.len() as i32;
    }
    println!("{:?} {}", a, a.len());
    let r = &mut a[..2];
    r.reverse();
    println!("{:?} {}", a, a.len());
    println!("{:?}", v);
}
fn on_arrayloop() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut a = [0; 6];
    for i in 1..=3 {
        let r = &mut a[..i * 2];
        for x in r.iter_mut() {
            *x += 1;
        }
        let n = r.len();
        a[5] = n;
    }
    println!("{:?} {}", a, a.len());
    println!("{:?}", v);
}
fn on_arraybranch() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut a = [1, 2, 3, 4];
    if v.len() > 3 {
        let r = &mut a[..2];
        r[1] = r.len();
    }
    let mut s = 0;
    for x in a {
        s += x;
    }
    println!("{s} {}", a.len());
    println!("{:?}", v);
}
fn on_mergesort() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn sort_mergesort(v: &mut [i64]) {
        let n = v.len();
        if n < 2 {
            return;
        }
        let m = n / 2;
        sort_mergesort(&mut v[..m]);
        sort_mergesort(&mut v[m..]);
        let mut w = v.to_vec();
        let (mut i, mut j) = (0, m);
        for x in w.iter_mut() {
            if j == n || i < m && v[i] <= v[j] {
                *x = v[i];
                i += 1;
            } else {
                *x = v[j];
                j += 1;
            }
        }
        v.copy_from_slice(&w);
    }
    let mut q = vec![5, 3, 9, 1, 7, 2, 2, 8];
    sort_mergesort(&mut q);
    println!("{:?}", q);
    println!("{:?}", v);
}
fn on_tail() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn last_tail(v: &mut [i64], k: i64) -> i64 {
        if v.len() == 1 {
            v[0] += k;
            return v[0];
        }
        return last_tail(&mut v[1..], k + 1);
    }
    println!("{}", last_tail(&mut v, 0));
    println!("{:?}", v);
}
fn on_tail_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn last_tail2(v: &mut [i64], k: i64) -> i64 {
        if v.len() == 1 {
            v[0] += k;
            v[0]
        } else {
            last_tail2(&mut v[1..], k + 1)
        }
    }
    let mut a = [1, 2, 3];
    println!("{} {:?}", last_tail2(&mut a, 0), a);
    println!("{:?}", v);
}
fn on_structs() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    #[derive(Debug, Clone)]
    struct P {
        n: String,
        k: i64,
    }
    let mut p: Vec<P> = (0..4)
        .map(|i| P {
            n: format!("p{i}"),
            k: i,
        })
        .collect();
    let r = &mut p[1..3];
    r[0].n.push('!');
    r[1].k = 9;
    r.swap(0, 1);
    for q in r.iter_mut() {
        q.k += 1;
    }
    println!("{:?}", p);
    println!("{:?}", v);
}
fn on_grid_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut g = vec![vec![0i64; 4]; 3];
    for y in 0..3 {
        let row = &mut g[y][1..3];
        row[0] = y as i64;
        bump(row);
    }
    println!("{:?}", g);
    println!("{:?}", v);
}
fn on_blockval() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let t = {
        let row = &mut v[1..4];
        row[0] = 7;
        row.iter().sum::<i64>()
    };
    println!("{t} {}", v.len());
    println!("{:?}", v);
}
fn on_whilein() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut i = 0;
    while i < 6 {
        let r = &mut v[i..i + 2];
        r.swap(0, 1);
        i += 2;
    }
    println!("{:?}", v);
}
fn on_threads_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let row = &mut v[1..3];
    std::thread::scope(|s| {
        s.spawn(|| {
            row[0] = 5;
            row.reverse();
        });
    });
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_nested_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn go_nested2(v: &mut [i64], d: usize) {
        if d == 0 || v.len() < 2 {
            return;
        }
        let n = v.len();
        let a = &mut v[1..n];
        let b = &mut a[..n / 2];
        if let Some(x) = b.first_mut() {
            *x += 1;
        }
        go_nested2(b, d - 1);
        a[0] += 10;
        go_nested2(a, d - 1);
        v[0] -= 1;
    }
    go_nested2(&mut v, 4);
    println!("{:?}", v);
}
fn on_closures() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut total = 0;
    {
        let row = &mut v[2..5];
        let mut add = |i: usize, n: i64| {
            row[i] += n;
            total += n;
        };
        add(0, 5);
        add(2, 7);
    }
    println!("{total}");
    println!("{:?}", v);
}
fn on_closure_again() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let w = &mut v[1..4];
    let f = |k: usize| w[k] * 2;
    println!("{} {}", f(0), f(2));
    v.push(1);
    println!("{:?}", v);
}
fn on_closure_too() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut f = |v: &mut [i64]| {
        let r = &mut v[1..];
        r[0] = 0;
        r.len()
    };
    let n = f(&mut v[..4]) + f(&mut v[3..]);
    println!("{n}");
    println!("{:?}", v);
}
fn on_boxed() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut fs: Vec<Box<dyn Fn(&mut [i64])>> = vec![];
    fs.push(Box::new(|v| v[0] = 5));
    fs.push(Box::new(|v| {
        let n = v.len();
        v[n - 1] = 6;
    }));
    for f in &fs {
        f(&mut v[1..5]);
    }
    println!("{:?}", v);
}
fn on_traits() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    trait T {
        fn fill_it(&mut self, v: &mut [i64]);
    }
    struct A(i64);
    impl T for A {
        fn fill_it(&mut self, v: &mut [i64]) {
            for x in v {
                *x = self.0;
                self.0 += 1;
            }
        }
    }
    let mut a = A(3);
    a.fill_it(&mut v[1..3]);
    a.fill_it(&mut v[4..]);
    println!("{:?}", v);
}
fn on_selfparts() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    struct M {
        d: Vec<i64>,
        w: usize,
        hits: usize,
    }
    impl M {
        fn swap(&mut self, y: usize) {
            let w = self.w;
            let r = &mut self.d[y * w..(y + 1) * w];
            r.reverse();
            self.hits += 1;
            r[0] += self.hits as i64;
        }
        fn all(&mut self) -> usize {
            for y in 0..2 {
                self.swap(y);
            }
            self.hits
        }
    }
    let mut m = M {
        d: vec![1, 2, 3, 4],
        w: 2,
        hits: 0,
    };
    println!("{} {:?}", m.all(), m.d);
    println!("{:?}", v);
}
fn on_floats() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut f = vec![0.5f64; 5];
    let g = &mut f[1..3];
    g[0] *= 3.0;
    for x in g.iter_mut() {
        *x += 1.0;
    }
    println!("{:?}", f);
    println!("{:?}", v);
}
fn on_tuples() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut t = vec![(1, 'a'), (2, 'b'), (3, 'c')];
    let g = &mut t[1..];
    g[0].1 = 'z';
    g.swap(0, 1);
    let (n, c) = g[1];
    println!("{n} {c} {:?}", t);
    println!("{:?}", v);
}
fn on_question() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn f_question(v: &mut Vec<i64>) -> Option<i64> {
        let r = &mut v[1..3];
        let x = r.iter().position(|x| *x == 9)?;
        r[x] = 1;
        Some(1)
    }
    println!("{:?} {}", f_question(&mut v), v.len());
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_labeled() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    'a: for i in 0..3 {
        let r = &mut v[i..];
        for j in 0..r.len() {
            if r[j] == 4 {
                r[j] = 40;
                continue 'a;
            }
            if r[j] == 6 {
                break 'a;
            }
        }
    }
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_loopvalue() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let n = loop {
        let r = &mut v[2..];
        r[0] += 1;
        if r[0] > 6 {
            break r.len();
        }
    };
    println!("{n} {}", v.len());
    println!("{:?}", v);
}
fn on_sortby() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let r = &mut v[1..5];
    r.sort_by(|a, b| b.cmp(a));
    r[..2].reverse();
    println!("{:?} {:?}", r.iter().max(), r.binary_search(&99).is_err());
    println!("{:?}", v);
}
fn on_inmatch() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    match v.len() {
        6 => {
            let r = &mut v[..2];
            r.fill(1);
        }
        _ => {}
    }
    println!("{}", v.len());
    println!("{:?}", v);
}
fn on_emptyvec() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut e: Vec<i64> = Vec::new();
    let r = &mut e[..];
    r.sort();
    let q = &mut e[0..0];
    q.reverse();
    println!("{}", q.len());
    e.push(1);
    println!("{:?}", e);
    println!("{:?}", v);
}
fn on_chunkempty() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    let mut e: Vec<i64> = Vec::new();
    for c in e.chunks_mut(3) {
        c[0] = 1;
    }
    for c in v.chunks_mut(4) {
        let n = c.len();
        c[n - 1] = 0;
    }
    println!("{:?}", e);
    println!("{:?}", v);
}
fn on_chunkcont() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    for (i, c) in v.chunks_mut(2).enumerate() {
        if i == 1 {
            continue;
        }
        c.swap(0, 1);
    }
    println!("{:?}", v);
}
fn on_genericpart() {
    let mut v: Vec<i64> = vec![1, 2, 3, 4, 5, 6];
    fn rot_genericpart<T: Clone>(v: &mut [T], n: usize) {
        let t = v[..n].to_vec();
        let l = v.len();
        for i in n..l {
            v[i - n] = v[i].clone();
        }
        v[l - n..].clone_from_slice(&t);
    }
    rot_genericpart(&mut v[1..], 2);
    let mut s = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    rot_genericpart(&mut s[..], 1);
    println!("{:?}", s);
    println!("{:?}", v);
}
fn grid() {
    let mut g = Grid {
        w: 3,
        cells: vec![0; 9],
        n: 0,
    };
    g.set(1, 2, 5);
    g.set(2, 1, 4);
    println!("{:?} {}", g.cells, g.n);
    let at = g.early(1);
    println!("{at} {:?}", g.cells);
}
fn main() {
    on_letcall();
    on_inexpr();
    on_incond();
    on_inprint();
    on_name();
    on_namecall();
    on_nameloop();
    on_forloop();
    on_nested();
    on_lenof();
    on_chunks();
    on_chunksenum();
    on_exact();
    on_first();
    on_quick();
    on_unionfind();
    on_total();
    on_inloop();
    on_breaks();
    on_strings();
    on_bytes();
    on_bytes_again();
    on_fillpart();
    on_zip();
    on_swapparts();
    on_arrays();
    on_array();
    on_typed();
    on_closure();
    on_iterpart();
    on_max();
    on_empty();
    on_twocalls();
    on_twoparts();
    on_reuse();
    on_rename();
    on_derived();
    on_returned();
    on_tryout();
    on_matchpart();
    on_arrayzero();
    on_arrayloop();
    on_arraybranch();
    on_mergesort();
    on_tail();
    on_tail_again();
    on_structs();
    on_grid_again();
    on_blockval();
    on_whilein();
    on_threads_again();
    on_nested_again();
    on_closures();
    on_closure_again();
    on_closure_too();
    on_boxed();
    on_traits();
    on_selfparts();
    on_floats();
    on_tuples();
    on_question();
    on_labeled();
    on_loopvalue();
    on_sortby();
    on_inmatch();
    on_emptyvec();
    on_chunkempty();
    on_chunkcont();
    on_genericpart();
    grid();
}
