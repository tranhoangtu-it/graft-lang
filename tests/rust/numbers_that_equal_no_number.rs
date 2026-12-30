#[derive(Debug, PartialEq, Clone, Copy)]
struct P { x: f64, y: f64 }
#[derive(Debug, PartialEq)]
enum Shape { Dot, Circle(f64), Rect { w: f64, h: f64 } }
fn main() {
    let nan = f64::NAN;
    println!("{} {}", nan == nan, nan != nan);
    println!("{} {}", vec![nan] == vec![nan], vec![nan] != vec![nan]);
    println!("{} {}", Some(nan) == Some(nan), Some(nan) != Some(nan));
    println!("{} {}", (1, nan) == (1, nan), (1, nan) != (1, nan));
    println!("{} {}", [nan, 1.0] == [nan, 1.0], [1.0, 2.0] == [1.0, 2.0]);
    let p = P { x: nan, y: 1.0 };
    println!("{} {}", p == p, p != p);
    println!("{} {}", Shape::Circle(nan) == Shape::Circle(nan), Shape::Dot == Shape::Dot);
    println!("{}", Shape::Rect { w: 1.0, h: nan } == Shape::Rect { w: 1.0, h: nan });
    println!("{} {}", 0.0 == -0.0, vec![0.0] == vec![-0.0]);
    println!("{} {}", Some(0.0) == Some(-0.0), (0.0, 1) == (-0.0, 1));
    let v = vec![1.0, nan, nan, 2.0, 2.0, 0.0, -0.0];
    println!("{} {:?}", v.contains(&nan), v.iter().position(|x| *x == nan));
    let mut d = v.clone();
    d.dedup();
    println!("{:?}", d);
    println!("{} {}", v.contains(&-0.0), v.iter().filter(|x| **x == 0.0).count());
    println!("{:?}", v.iter().position(|x| *x == 2.0));
    println!("{}", v.starts_with(&[1.0]));
    println!("{}", v.ends_with(&[0.0, 0.0]));
    let pts = vec![P { x: 0.0, y: nan }, P { x: 0.0, y: 0.0 }];
    println!("{} {}", pts.contains(&P { x: 0.0, y: nan }), pts.contains(&P { x: -0.0, y: -0.0 }));
    println!("{:?} {:?}", nan.partial_cmp(&1.0), 1.0f64.partial_cmp(&nan));
    println!("{:?} {:?}", 0.0f64.partial_cmp(&-0.0), Some(nan).partial_cmp(&Some(1.0)));
    println!("{} {} {} {}", nan < 1.0, nan > 1.0, nan <= nan, nan >= nan);
    println!("{} {}", vec![1.0, nan] < vec![1.0, 2.0], vec![1.0, nan] >= vec![1.0, 2.0]);
    println!("{} {}", (1.0, nan) < (2.0, nan), (1.0, nan) <= (1.0, nan));
    println!("{:?}", [3.0, nan, 1.0].iter().cloned().fold(f64::INFINITY, f64::min));
    println!("{:?}", [3.0, nan, 1.0].iter().cloned().fold(f64::NEG_INFINITY, f64::max));
    println!("{} {}", nan.max(1.0), nan.min(1.0));
    println!("{} {}", 1.0f64.max(nan), 1.0f64.min(nan));
}
