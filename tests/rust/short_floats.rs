#[derive(Debug, Clone, Default, PartialEq, PartialOrd)]
struct Item { name: String, price: f32, weight: f32 }
const TAX: f32 = 0.19;
const RATES: [f32; 3] = [0.1, 0.25, 1.0 / 3.0];
trait Shape { fn area(&self) -> f32; }
struct Circle { r: f32 }
struct Rect { w: f32, h: f32 }
impl Shape for Circle { fn area(&self) -> f32 { std::f32::consts::PI * self.r * self.r } }
impl Shape for Rect { fn area(&self) -> f32 { self.w * self.h } }
fn total(items: &[Item]) -> f32 {
    let mut sum = 0.0;
    for i in items { sum += i.price; }
    sum * (1.0 + TAX)
}
fn mean(v: &[f32]) -> Option<f32> {
    if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) }
}
fn std_dev(v: &[f32]) -> f32 {
    let m = mean(v).unwrap_or(0.0);
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / (v.len() - 1) as f32;
    var.sqrt()
}
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t.clamp(0.0, 1.0) }
fn main() {
    let items = vec![
        Item { name: "a".into(), price: 1.1, weight: 0.3 },
        Item { name: "b".into(), price: 2.2, weight: 0.7 },
        Item { name: "c".into(), price: 3.3, ..Default::default() },
    ];
    println!("{} {:?}", total(&items), items);
    let weight: f32 = items.iter().map(|i| i.weight).sum();
    println!("{}", weight);
    let w2 = items.iter().fold(0.0, |acc, i| acc + i.weight);
    println!("{}", w2);
    let best = items.iter().max_by(|a, b| a.price.partial_cmp(&b.price).unwrap()).unwrap();
    println!("{} {}", best.name, best.price);
    let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Circle { r: 1.5 }), Box::new(Rect { w: 2.0, h: 0.1 })];
    let mut all = 0.0;
    for s in shapes.iter() { println!("{:.3} {}", s.area(), s.area()); all += s.area(); }
    println!("{all}");
    let v = [0.1f32, 0.2, 0.3, 0.4];
    println!("{:?} {}", mean(&v), std_dev(&v));
    println!("{:?}", RATES);
    println!("{} {}", lerp(0.0, 10.0, 0.33), lerp(1.0, 2.0, 7.5));
    let mut grid = vec![vec![0.0; 3]; 2];
    grid[1][2] = v[1] * 3.0;
    println!("{:?}", grid);
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for &x in &v { if x < lo { lo = x; } hi = hi.max(x); }
    println!("{} {}", lo, hi);
    let c = 36.6f32;
    let f = c * 9.0 / 5.0 + 32.0;
    println!("{f} {:.1} {}", f, f as f64);
    let ratio = 3 as f32 / 7 as f32;
    println!("{} {}", ratio, ratio as f64 * 2.0);
    let scale = if ratio > 0.4 { 1.5 } else { ratio };
    println!("{}", scale);
    println!("{}", v.iter().cloned().fold(f32::NEG_INFINITY, f32::max));
    println!("{}", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" "));
    let x = 0.5;
    println!("{}", v[0] * x);
    let mut acc = 0.0f32;
    let step = 0.1;
    while acc < 1.0 { acc += step; }
    println!("{acc}");
    println!("{}", (0.1f32 + 0.2f32 == 0.3f32));
    println!("{}", f32::from(3u8) / 2.0);
    println!("{:?}", v.iter().map(|&x| (x * 100.0).round() / 100.0).collect::<Vec<f32>>());
    println!("{} {}", 2.5f32 as i32, 1e10f32 as i32);
    println!("{}", 7.0f32.max(3.0).min(5.5));
}

