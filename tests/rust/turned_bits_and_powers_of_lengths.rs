// A number that turns out to be a position further down has all the bits of a `usize` when they
// are turned before that, and a power of a length is a length.
fn at(k: usize) -> usize {
    k
}

fn main() {
    let v = [10, 20, 30];
    let k = 1;
    println!("{}", !k);
    println!("{}", v[k]);

    let mut j = 0;
    let all = !j;
    println!("{} {}", all, all >> 60);
    while j < v.len() {
        j += 1;
    }
    println!("{}", !j);

    let mask = !3;
    println!("{} {}", v.len() & mask, mask);

    let from = 5;
    let less = from - 3;
    println!("{} {}", !less, at(from));

    let n = v.len();
    let square = n.pow(2);
    println!("{} {} {:?}", square, !square, square.checked_sub(28));
    println!("{}", square.wrapping_sub(28) > 5);
    println!("{} {}", n.abs_diff(7), !n.abs_diff(7));

    // One that is no position stays the kind it meets.
    let mut crc = !0;
    for b in b"abc" {
        crc = crc >> 8 ^ *b as u32;
    }
    println!("{}", !crc);
}
