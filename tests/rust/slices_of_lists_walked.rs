fn first_nonempty(mut rows: &[Vec<i32>]) -> Option<i32> {
    while let Some(row) = rows.first() {
        if let Some(x) = row.first() {
            return Some(*x);
        }
        rows = &rows[1..];
    }
    None
}

fn total_len(mut words: &[String]) -> usize {
    let mut n = 0;
    while let [first, rest @ ..] = words {
        n += first.len();
        words = rest;
    }
    n
}

fn common_prefix<'a>(mut a: &'a [u8], mut b: &'a [u8]) -> usize {
    let mut n = 0;
    while !a.is_empty() && !b.is_empty() && a[0] == b[0] {
        a = &a[1..];
        b = &b[1..];
        n += 1;
    }
    n
}

fn main() {
    let rows = vec![vec![], vec![], vec![7, 8], vec![9]];
    println!("{:?} {:?}", first_nonempty(&rows), rows);
    let words = vec!["ab".to_string(), "cde".to_string()];
    println!("{} {:?}", total_len(&words), words);
    let x = b"prefix-one";
    let y = b"prefix-two";
    println!("{} {}", common_prefix(x, y), common_prefix(b"abc", b"xyz"));
    println!("{:?}", &x[..3]);
}
