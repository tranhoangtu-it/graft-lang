// The order that has a place for every float: by sign first and then by size, so -0.0 comes
// before 0.0, and a NaN comes after the infinity of its sign. `f64::NAN` has no sign.
fn main() {
    let values = [
        -f64::NAN, f64::NEG_INFINITY, f64::MIN, -1.0, -f64::MIN_POSITIVE, -0.0, 0.0,
        f64::MIN_POSITIVE, 2.5, f64::MAX, f64::INFINITY, f64::NAN,
    ];
    for a in values {
        print!("{:?}:", a);
        for b in values {
            print!(" {:?}", a.total_cmp(&b));
        }
        println!();
    }
    println!("{:?}", 1.0f64.total_cmp(&f64::NAN));
    println!("{:?}", (-0.0f64).total_cmp(&0.0));
    let mut v = vec![2.5, f64::NAN, 1.0, 0.0, -0.0, -f64::NAN, f64::NEG_INFINITY];
    v.sort_by(|a, b| a.total_cmp(b));
    println!("{:?}", v);
    println!("{:?}", [1.0, f64::NAN, 3.0].iter().copied().max_by(|a, b| a.total_cmp(b)));
    println!("{:?}", [1.0, -f64::NAN, 3.0].iter().copied().min_by(|a, b| a.total_cmp(b)));

    println!("{:?}", 1.0f32.total_cmp(&f32::NAN));
    println!("{:?}", (-0.0f32).total_cmp(&0.0));
    println!("{:?}", (-f32::NAN).total_cmp(&f32::NEG_INFINITY));
    println!("{:?}", f32::MAX.total_cmp(&f32::INFINITY));

    // A NaN that is read has the sign that is written.
    let read: f64 = "NaN".parse().unwrap();
    let minus: f64 = "-NaN".parse().unwrap();
    println!("{:?} {:?}", read.total_cmp(&f64::INFINITY), minus.total_cmp(&f64::NEG_INFINITY));
    println!("{:?} {:?}", read.total_cmp(&f64::NAN), minus.total_cmp(&-f64::NAN));
}
