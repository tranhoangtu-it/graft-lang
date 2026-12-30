// The functions of numbers with a point where their results are special: at both ends of
// the range, at the two zeros, for what is endless and for what is not a number, and where
// a result is exact.

fn both(xs: &[f64]) -> Vec<f64> {
    let mut all = Vec::new();
    for x in xs {
        all.push(*x);
        all.push(-*x);
    }
    all
}

fn both_short(xs: &[f32]) -> Vec<f32> {
    let mut all = Vec::new();
    for x in xs {
        all.push(*x);
        all.push(-*x);
    }
    all
}

fn of_one() {
    let xs = [f64::NAN, f64::INFINITY, 0.0, 5e-324, 2.225073858507201e-308, f64::MIN_POSITIVE, 1e-300, 1e-9, 0.5,
        1.0, 2.0, 3.0, 1025.5, 4503599627370495.5, 9007199254740993.0, 1e23, 1e300, f64::MAX];
    for x in both(&xs) {
        println!("{:?}: {:?} {:?} {:?} {:?} {:?}", x, x.exp(), x.exp2(), x.ln(), x.log2(), x.log10());
        println!("  {:?} {:?} {:?} {:?}", x.sin(), x.cos(), x.tan(), x.sin_cos());
        println!("  {:?} {:?} {:?} {:?}", x.asin(), x.acos(), x.atan(), x.sqrt());
        println!("  {:?} {:?} {:?} {:?}", x.to_degrees(), x.to_radians(), x.recip(), x.abs());
        println!("  {:?} {:?} {:?} {:?} {:?} {:?}", x.round(), x.floor(), x.ceil(), x.trunc(), x.fract(), x.signum());
        println!("  {} {} {} {} {} {}", x, x.is_nan(), x.is_finite(), x.is_infinite(), x as i64, x as f32);
        println!("  {:?} {:?} {:?}", x.clamp(-1.5, 1.5), x.max(0.25), x.min(0.25));
        for n in [0, 1, -1, 2, -2, i32::MAX, i32::MIN] {
            print!(" {:?}", x.powi(n));
        }
        println!();
    }
    for x in both(&[709.782712893384, 709.7827128933841, 745.1332191019411, 745.1332191019412, 708.0]) {
        print!("{:?} ", x.exp());
    }
    println!();
    for x in both(&[1023.0, 1023.9999999999999, 1024.0, 1074.0, 1074.5, 1075.0, 1075.0000000000002, 0.5, 10.0]) {
        print!("{:?} ", x.exp2());
    }
    println!();
    for x in both(&[0.0, f64::INFINITY, f64::NAN, 1.0, 8.0, 27.0, 64.0, 125.0, 343.0, 1e-300, 1e300]) {
        print!("{:?} ", x.cbrt());
    }
    println!();
    println!("{:?} {:?} {:?}", 1e22f64.sin(), 1e22f64.cos(), (-1e22f64).sin_cos());
    println!("{:?} {:?} {:?} {:?}", 8f64.log2(), 1000f64.log10(), 1e22f64.log10(), 5e-324f64.log2());
    println!("{:?} {:?} {:?}", 8f64.log(2.0), 2f64.log(1.0), 0.0f64.log(0.0));
}

fn of_two() {
    let ends = [f64::NAN, f64::INFINITY, 0.0, 5e-324, f64::MIN_POSITIVE, 0.25, 1.0, 3.0, 1e200, f64::MAX];
    for x in both(&ends) {
        for y in both(&ends) {
            println!("{:?} {:?}: {:?} {:?} {:?}", x, y, x.atan2(y), x.hypot(y), x.powf(y));
            println!("  {:?} {:?} {:?}", x % y, x.rem_euclid(y), x.div_euclid(y));
            println!("  {:?} {:?}", x.max(y), x.min(y));
            if !y.is_nan() {
                println!("  {:?}", x.copysign(y));
            }
        }
    }
    println!("{:?} {:?}", 1e200f64.hypot(1e200), 1e-200f64.hypot(1e-200));
    println!("{:?} {:?}", 3e-320f64.hypot(4e-320), 3e307f64.hypot(-4e307));
    println!("{:?} {:?} {:?}", 9f64.powf(0.5), 2f64.powf(-1074.0), (-8f64).powf(1.0 / 3.0));
    println!("{:?} {:?} {:?}", (-2f64).powf(3.0), (-2f64).powf(1023.0), (-2f64).powf(-1075.0));
    println!("{:?} {:?}", (-7.5f64).div_euclid(2.0), (7.5f64).div_euclid(-2.0));
    let some = [4.5, -2.0, 3.5];
    println!("{:?} {:?}", some.iter().copied().fold(9.0, f64::copysign), some.iter().copied().fold(-9.0, f64::div_euclid));
    println!("{:?} {:?}", some.iter().copied().fold(-9.0, f64::rem_euclid), some.iter().copied().map(f64::sin_cos).last());
}

fn a_product_and_a_sum() {
    let ends = [f64::NAN, f64::INFINITY, 0.0, 5e-324, 3.5e-310, 1e-200, 0.5, 1.5, 1e200, f64::MAX];
    for x in ends {
        for y in both(&ends) {
            for z in both(&ends) {
                print!("{:?} ", x.mul_add(y, z));
            }
            println!();
        }
    }
    let ends = [f32::NAN, f32::INFINITY, 0.0, 1e-45, 1e-40, 1e-25, 0.5, 1.5, 1e30, f32::MAX];
    for x in ends {
        for y in both_short(&ends) {
            for z in both_short(&ends) {
                print!("{:?} ", x.mul_add(y, z));
            }
            println!();
        }
    }
}

fn short_ones() {
    let xs = [f32::NAN, f32::INFINITY, 0.0, 1e-45, 1e-40, f32::MIN_POSITIVE, 1e-20, 0.001, 0.5, 1.0, 2.0, 3.0,
        88.72284, 103.97209, 8388607.5, 16777216.0, 1e30, f32::MAX];
    for x in both_short(&xs) {
        println!("{:?}: {:?} {:?} {:?} {:?} {:?}", x, x.exp(), x.exp2(), x.ln(), x.log2(), x.sqrt());
        println!("  {:?} {:?} {:?} {:?}", x.sin(), x.cos(), x.tan(), x.sin_cos());
        println!("  {:?} {:?} {:?} {:?}", x.asin(), x.acos(), x.atan(), x.recip());
        println!("  {:?} {:?} {:?} {:?}", x.to_degrees(), x.to_radians(), x.abs(), x.signum());
        println!("  {:?} {:?} {:?} {:?} {:?}", x.round(), x.floor(), x.ceil(), x.trunc(), x.fract());
        println!("  {} {} {} {}", x, x as f64, x as i32, x as u8);
        for n in [0, 1, -1, 2, -2, i32::MIN] {
            print!(" {:?}", x.powi(n));
        }
        println!();
    }
    let ends = [f32::NAN, f32::INFINITY, 0.0, 0.25, 1.0, 3.0, 1e30, f32::MAX];
    for x in both_short(&ends) {
        for y in both_short(&ends) {
            println!("{:?} {:?}: {:?} {:?}", x, y, x.hypot(y), x.powf(y));
            // Elsewhere what Rust gives on Linux is not always the closest number.
            if x == 0.0 || y == 0.0 || x.is_infinite() || y.is_infinite() {
                println!("  {:?}", x.atan2(y));
            }
            println!("  {:?} {:?} {:?}", x % y, x.rem_euclid(y), x.div_euclid(y));
            println!("  {:?} {:?}", x.max(y), x.min(y));
            if !y.is_nan() {
                println!("  {:?}", x.copysign(y));
            }
        }
    }
}

fn from_texts() {
    let texts = ["0", "-0", "+1", "1.", ".5", "-.5", ".", "-.", "", " 1", "1 ", "1_0", "0x10", "1e", "1e+", "e5", "1E5",
        "1.e5", ".5e-5", "1e5.0", "inf", "-INF", "Infinity", "infinit", "nan", "NaN", "+", "--1", "1e308",
        "1.7976931348623158e308", "1.7976931348623159e308", "1e400", "-1e99999999999999999999", "1e-400", "0e999999999",
        "2.2250738585072011e-308", "5e-324", "2.4703282292062328e-324", "2.4703282292062327e-324", "9007199254740993",
        "9007199254740993.0000000000000000000000000001", "3.4028235677973366e38", "3.4028235677973367e38",
        "7.0064923216240853e-46", "7.0064923216240854e-46", "1.00000017881393432617187499", "1.000000178813934326171875",
        "1.00000017881393432617187501", "1.00000005960464477540", "16777217", "16777217.0000000000000000001"];
    for text in texts {
        println!("{:?} {:?} {:?}", text, text.parse::<f64>(), text.parse::<f32>());
    }
}

fn main() {
    of_one();
    of_two();
    a_product_and_a_sum();
    short_ones();
    from_texts();
}