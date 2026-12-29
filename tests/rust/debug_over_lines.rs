use std::time::Duration;
use std::collections::*;
#[derive(Debug, Clone, Default)] struct U;
#[derive(Debug, Clone, Default)] struct T1(i32, String);
#[derive(Debug, Clone)] enum E { A, B(i32), C { x: Vec<i32>, y: Option<Box<E>> }, D((i32, char)) }
#[derive(Debug)] struct Em {}
fn main() {
    println!("{:.2?} {:.0?} {:.1?} {:?}", Duration::from_millis(1250), Duration::from_millis(1500), Duration::from_micros(1250), Duration::from_nanos(1500));
    println!("{:.2?} {:.3?} {:>10.1?}|", Duration::from_micros(1005), Duration::from_nanos(1234567), Duration::from_micros(2350));
    println!("{:.1?} {:.0?} {:.0?}", Duration::from_micros(2450), Duration::from_millis(2500), Duration::from_micros(999999));
    println!("{:#?}", U);
    println!("{:#?}", T1(3, "a\"b, (c)".into()));
    println!("{:#?}", E::C { x: vec![1, 2], y: Some(Box::new(E::A)) });
    println!("{:#?}", (E::B(1), E::D((2, '('))));
    println!("{:#?} {:#?}", Vec::<i32>::new(), HashMap::<i32, i32>::new());
    println!("{:#?}", BTreeMap::from([("a", vec![1.5]), ("b", vec![])]));
    let r: Result<Option<&str>, String> = Ok(None); println!("{:#?}", r);
    println!("{:#?} {:#?} {:#?}", 1.0, "x", 'c');
    println!("{:#?}", Em {});
    println!("{:#?}", 1..3);
    println!("{:#?}", Duration::from_millis(5));
    println!("{:#?}", BTreeSet::from([1, 2]));
    println!("{:#.1?}", vec![1.25, 2.0]);
    println!("{:#?}", "12x".parse::<i32>());
    println!("{:04?} {:>4?} {:<4?} {:^5?}", vec![1, -2], [1, 2], [3, 4], [7]);
    println!("{:x?} {:02X?} {:#?}", vec![255u8, 16], vec![255u32, 1], [1]);
    println!("{:08.3?}", vec![1.0, -2.5]);
    println!("{:e} {:e} {:e} {:e} {:e} {:e}", 0.0, 1500, -0.001234, 1e21, 7.0f32 / 3.0, 5);
}




