// `contains` of a range of numbers with a point.
struct P { x: f64, hot: Vec<f32> }
fn grade(s: f64) -> &'static str { if (0.9..=1.0).contains(&s) { "A" } else if (0.5..0.9).contains(&s) { "B" } else { "C" } }
fn main() {
    let p = P { x: 0.5, hot: vec![36.6, 40.1] };
    println!("{} {} {}", grade(0.95), grade(0.5), grade(0.1));
    println!("{} {} {}", (0.0..1.0).contains(&p.x), !(0.0..0.5).contains(&p.x), (-1.0..=0.5).contains(&p.x));
    println!("{} {}", (..1.0).contains(&p.x), (0.6..).contains(&p.x));
    println!("{:?}", p.hot.iter().filter(|t| (36.0..38.0).contains(*t)).count());
    println!("{}", (36.0..38.0f32).contains(&p.hot[0]) && (0.0..1.0).contains(&0.25));
    let v: Vec<f64> = vec![0.1, 1.5, f64::NAN]; println!("{:?}", v.iter().map(|x| (0.0..=1.0).contains(x)).collect::<Vec<_>>());
    let x: f64 = 3.7; println!("{}", if !(1.0..=5.0).contains(&x) { "out" } else { "in" });
    assert!((3.0..4.0).contains(&x), "x is {}", x);
    println!("{} {}", ('a'..='z').contains(&'q'), (1..=5).contains(&3));
}
