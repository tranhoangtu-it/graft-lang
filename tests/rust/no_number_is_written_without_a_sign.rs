fn main() {
    let none = f64::NAN;
    let short = f32::NAN;
    println!("[{:+}] [{:+}] [{:+}] [{:+}]", none, -none, short, -short);
    println!("[{:+?}] [{:+.2}] [{:+8}] [{:+08.1}] [{:+e}]", none, none, none, none, none);
    println!("[{:+}] [{:+}] [{:+}]", f64::INFINITY, f64::NEG_INFINITY, f32::INFINITY);
    println!("[{:+}] [{:+}] [{:+?}] [{:+.1}]", 0.0, -0.0, 0.0, -0.0f32);
    println!("[{:+}] [{:+}] [{:+08.2}] [{:+e}]", 1.5, -1.5f32, 2.5, 1500.0);
    println!("[{:+}] [{:+}] [{:+}]", 0, 7u8, i64::MIN);
    println!("{:+} {:+}", "nan".parse::<f64>().unwrap(), "-nan".parse::<f64>().unwrap());
}
