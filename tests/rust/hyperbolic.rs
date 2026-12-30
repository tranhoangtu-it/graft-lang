// The hyperbolic functions, their inverses, `exp_m1` and `ln_1p`, for numbers at which Rust on
// Windows, Rust on Linux and Graft give the same digits. Elsewhere the two Rusts differ from
// each other in the last digit, because they ask the system (see `tests/math.rs`).
fn main() {
    let numbers: [f64; 32] = [
        0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 3.0, 10.0, -10.0, 0.1, 0.25, 0.75, 1.5, 2.5, 7.0,
        0.001, 1e-9, -1e-9, 1e-17, -1e-17, 1e-300, 5e-324, 20.0, 30.0, 100.0, 500.0, 700.0,
        711.0, -711.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("sinh f64 {:?} {:?}", x, x.sinh());
    }
    let numbers: [f64; 29] = [
        0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 2.0, 3.0, 0.1, 0.25, 0.75, 1.5, 0.001, 1e-9, -1e-9,
        1e-17, -1e-17, 1e-300, 5e-324, 20.0, 30.0, 100.0, 500.0, 700.0, 711.0, -711.0,
        f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("cosh f64 {:?} {:?}", x, x.cosh());
    }
    let numbers: [f64; 35] = [
        0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 2.0, 3.0, 10.0, -10.0, 0.1, 0.25, 0.75, 1.5, 2.5, 7.0,
        0.001, 1e-9, -1e-9, 1e-17, -1e-17, 1e-300, 5e-324, 20.0, 30.0, 100.0, 500.0, 700.0,
        710.0, -710.0, 711.0, -711.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("tanh f64 {:?} {:?}", x, x.tanh());
    }
    let numbers: [f64; 33] = [
        0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 2.0, 3.0, 10.0, -10.0, 0.25, 0.75, 2.5, 7.0, 0.001,
        1e-9, -1e-9, 1e-17, -1e-17, 1e-300, 5e-324, 20.0, 30.0, 100.0, 500.0, 710.0, -710.0,
        711.0, -711.0, 1e10, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("asinh f64 {:?} {:?}", x, x.asinh());
    }
    let numbers: [f64; 14] = [
        1.0, 1.25, 1.5, 3.0, 7.0, 10.0, 50.0, 1e10, 0.5, 0.0, -1.0, f64::INFINITY,
        f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("acosh f64 {:?} {:?}", x, x.acosh());
    }
    let numbers: [f64; 19] = [
        0.0, -0.0, 0.25, 0.75, 0.9, 0.99, 0.001, 1e-9, 1e-17, -1e-17, 5e-324, 1.0, -1.0,
        0.9999999999999999, 2.0, -2.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("atanh f64 {:?} {:?}", x, x.atanh());
    }
    let numbers: [f64; 26] = [
        0.0, -0.0, -1.0, 0.5, 0.1, -0.1, 0.001, 1e-10, -1e-10, 1e-17, -1e-17, 1e-300, 5e-324,
        2.0, 10.0, 100.0, 700.0, 709.0, 710.0, -10.0, -40.0, -100.0, -1000.0, f64::INFINITY,
        f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("exp_m1 f64 {:?} {:?}", x, x.exp_m1());
    }
    let numbers: [f64; 25] = [
        0.0, -0.0, 1.0, 0.5, -0.5, 0.1, -0.1, 0.001, 1e-10, -1e-10, 1e-17, -1e-17, 1e-300,
        5e-324, 10.0, 1e10, 1e300, 1.7976931348623157e308, -0.9, -0.9999999999999999, -1.0,
        -2.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN,
    ];
    for x in numbers {
        println!("ln_1p f64 {:?} {:?}", x, x.ln_1p());
    }
    let numbers: [f32; 14] = [
        0.0, -0.0, 0.5, -1.0, 2.0, 1e-9, 1e-30, 10.0, 88.0, 89.0, 90.0, -90.0, f32::INFINITY,
        f32::NAN,
    ];
    for x in numbers {
        println!("sinh f32 {:?} {:?}", x, x.sinh());
    }
    let numbers: [f32; 8] = [
        0.0, 0.5, 1e-9, 88.0, 89.0, 90.0, f32::NEG_INFINITY, f32::NAN,
    ];
    for x in numbers {
        println!("cosh f32 {:?} {:?}", x, x.cosh());
    }
    let numbers: [f32; 12] = [
        0.0, -0.0, 0.5, -1.0, 2.0, 1e-9, 1e-30, 10.0, -10.0, f32::INFINITY, f32::NEG_INFINITY,
        f32::NAN,
    ];
    for x in numbers {
        println!("tanh f32 {:?} {:?}", x, x.tanh());
    }
    let numbers: [f32; 10] = [
        0.0, -0.0, -1.0, 2.0, 1e-9, 1e10, -1e30, f32::INFINITY, f32::NEG_INFINITY, f32::NAN,
    ];
    for x in numbers {
        println!("asinh f32 {:?} {:?}", x, x.asinh());
    }
    let numbers: [f32; 8] = [
        1.0, 2.0, 10.0, 1e10, 1e30, 0.5, f32::INFINITY, f32::NAN,
    ];
    for x in numbers {
        println!("acosh f32 {:?} {:?}", x, x.acosh());
    }
    let numbers: [f32; 10] = [
        0.0, -0.0, 0.5, -0.5, 0.25, 1e-9, 1.0, -1.0, 2.0, f32::NAN,
    ];
    for x in numbers {
        println!("atanh f32 {:?} {:?}", x, x.atanh());
    }
    let numbers: [f32; 14] = [
        0.0, -0.0, -1.0, 1e-9, -1e-9, 1e-30, 10.0, 88.0, 89.0, -20.0, -100.0, f32::INFINITY,
        f32::NEG_INFINITY, f32::NAN,
    ];
    for x in numbers {
        println!("exp_m1 f32 {:?} {:?}", x, x.exp_m1());
    }
    let numbers: [f32; 14] = [
        0.0, -0.0, 1.0, 0.5, -0.5, 1e-9, -1e-9, 1e-30, 10.0, 1e30, -1.0, -2.0, f32::INFINITY,
        f32::NAN,
    ];
    for x in numbers {
        println!("ln_1p f32 {:?} {:?}", x, x.ln_1p());
    }
}
