// Functions of the program that have the name of one of the library, with parameters of a kind
// that a literal is not by itself: the call means the function of the program, and the literal
// is a number of the kind it takes.
fn round(x: f32) -> f32 {
    x + 100.0
}

fn hypot(a: f32, b: f32) -> f32 {
    a + b
}

fn sin_cos(degrees: f32) -> (f32, f32) {
    let a = degrees.to_radians();
    (a.sin(), a.cos())
}

fn copysign(a: f32, b: f32) -> f32 {
    a + b
}

fn floor(x: f32) -> i32 {
    x as i32 + 7
}

fn sum(v: &[f32]) -> f32 {
    let mut s = 0.5;
    for x in v {
        s += x;
    }
    s
}

fn max(a: f32, b: f32) -> f32 {
    if a > b {
        a + 10.0
    } else {
        b + 10.0
    }
}

fn abs(x: i128) -> i128 {
    if x < 0 {
        -x + 1
    } else {
        x
    }
}

fn main() {
    let z: f32 = 3.0;
    println!("{:?} {:?} {:?}", round(1.5), hypot(z, 4.0), sin_cos(90.0));
    println!("{:?} {} {:?}", copysign(1.0, 2.0), floor(2.5), sum(&[1.0, 2.0]));
    let x = 7.3;
    println!("{:?} {:?} {}", max(1.0, 2.0), max(x, 1.0), abs(-5));
    // After a dot it is what the number has by itself.
    println!("{:?} {:?} {:?}", 7.5f32.round(), 3f32.hypot(4.0), (-1.5f64).abs());
}
