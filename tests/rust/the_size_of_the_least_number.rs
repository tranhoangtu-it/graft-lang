// `unsigned_abs` gives a number without a sign, which has room for the least number of its kind.

fn uabs_min() {
    println!(
        "{} {} {} {}",
        i64::MIN.unsigned_abs(),
        i32::MIN.unsigned_abs(),
        i8::MIN.unsigned_abs(),
        i16::MIN.unsigned_abs()
    );
}

fn uabs_plain() {
    let x: i32 = -5;
    let y: u32 = x.unsigned_abs();
    println!("{}", y);
    let a: i64 = -7;
    println!("{}", a.unsigned_abs() + 1);
}

fn uabs_u32_kind() {
    let x: i32 = i32::MIN;
    let y = x.unsigned_abs();
    println!("{}", y.wrapping_add(y));
    println!("{}", y.leading_zeros());
}

fn uabs_u64_div() {
    let x = i64::MIN;
    println!("{}", x.unsigned_abs() / 10);
    println!("{}", x.unsigned_abs() % 7);
}

fn uabs_i128() {
    println!("{}", i128::MIN.unsigned_abs());
    println!("{}", (-5i128).unsigned_abs());
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}
fn uabs_in_gcd() {
    let a: i64 = -48;
    let b: i64 = 36;
    println!("{}", gcd(a.unsigned_abs(), b.unsigned_abs()));
}

fn uabs_map() {
    let v = vec![-3i32, 4, i32::MIN];
    let u: Vec<u32> = v.iter().map(|x| x.unsigned_abs()).collect();
    println!("{:?}", u);
    let s: u32 = v.iter().take(2).map(|x| x.unsigned_abs()).sum();
    println!("{}", s);
}

fn uabs_isize() {
    let x: isize = -9;
    let i: usize = x.unsigned_abs();
    let v = vec![0; 20];
    println!("{} {}", i, v[i]);
}

fn main() {
    uabs_min();
    uabs_plain();
    uabs_u32_kind();
    uabs_u64_div();
    uabs_i128();
    uabs_in_gcd();
    uabs_map();
    uabs_isize();
}
