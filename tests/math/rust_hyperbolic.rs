//! Prints `rust_hyperbolic_windows.txt` and `rust_hyperbolic_linux.txt`: what Rust gives
//! for numbers whose results are special or lie where a function ends.
//!
//!     rustc --edition 2021 tests/math/rust_hyperbolic.rs -o rust_hyperbolic
//!     ./rust_hyperbolic > tests/math/rust_hyperbolic_<system>.txt
//!
//! Rust asks the system for most of these functions, so each file is the one of the system
//! it was made on. Every line is `name x answer`, the numbers as the 64 bits they are
//! stored as; a name that ends in `32` is the function of `f32`.

const SPECIAL: [f64; 58] = [
    0.0,
    -0.0,
    1.0,
    -1.0,
    2.0,
    -2.0,
    0.5,
    -0.5,
    5e-324,
    -5e-324,
    1e-320,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    1e-300,
    -1e-300,
    1e-40,
    1e-17,
    -1e-17,
    1e-9,
    -1e-9,
    f64::MAX,
    f64::MIN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    1e300,
    -1e300,
    1e19,
    0.9999999999999999,
    -0.9999999999999999,
    1.0000000000000002,
    -1.0000000000000002,
    19.0,
    -19.0,
    20.0,
    -20.0,
    25.0,
    -38.0,
    -40.0,
    88.0,
    89.0,
    -89.0,
    89.5,
    100.0,
    -104.0,
    512.0,
    709.0,
    709.782712893384,
    709.7827128933841,
    710.0,
    -710.0,
    710.4758600739439,
    -710.4758600739439,
    710.475860073944,
    -710.475860073944,
    711.0,
    -745.2,
    -1000.0,
];

fn main() {
    let mut out = String::new();
    for x in SPECIAL {
        let of_one: [(&str, f64); 8] = [
            ("sinh", x.sinh()),
            ("cosh", x.cosh()),
            ("tanh", x.tanh()),
            ("asinh", x.asinh()),
            ("acosh", x.acosh()),
            ("atanh", x.atanh()),
            ("exp_m1", x.exp_m1()),
            ("ln_1p", x.ln_1p()),
        ];
        for (name, answer) in of_one {
            out.push_str(&format!("{} {} {}\n", name, x.to_bits() as i64, answer.to_bits() as i64));
        }
        let s = x as f32;
        let of_short: [(&str, f32); 8] = [
            ("sinh32", s.sinh()),
            ("cosh32", s.cosh()),
            ("tanh32", s.tanh()),
            ("asinh32", s.asinh()),
            ("acosh32", s.acosh()),
            ("atanh32", s.atanh()),
            ("exp_m132", s.exp_m1()),
            ("ln_1p32", s.ln_1p()),
        ];
        for (name, answer) in of_short {
            let wide = answer as f64;
            out.push_str(&format!("{} {} {}\n", name, (s as f64).to_bits() as i64, wide.to_bits() as i64));
        }
    }
    print!("{out}");
}
