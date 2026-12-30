use std::cmp::Ordering;
#[derive(Debug, Clone, Copy)]
struct Celsius(f64);
#[derive(Debug, Clone, Copy)]
struct Fahrenheit(f64);
impl PartialEq for Celsius {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0
    }
}
impl PartialEq<Fahrenheit> for Celsius {
    fn eq(&self, o: &Fahrenheit) -> bool {
        (self.0 * 1.8 + 32.0 - o.0).abs() < 0.01
    }
}
impl PartialOrd for Celsius {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        self.0.partial_cmp(&o.0)
    }
}
impl PartialOrd<Fahrenheit> for Celsius {
    fn partial_cmp(&self, o: &Fahrenheit) -> Option<Ordering> {
        (self.0 * 1.8 + 32.0).partial_cmp(&o.0)
    }
}
impl PartialEq<f64> for Celsius {
    fn eq(&self, o: &f64) -> bool {
        self.0 == *o
    }
}
fn main() {
    let c = Celsius(100.0);
    println!(
        "{} {} {}",
        c == Fahrenheit(212.0),
        c != Fahrenheit(0.0),
        c == 100.0
    );
    println!(
        "{} {} {}",
        c < Fahrenheit(300.0),
        c > Fahrenheit(300.0),
        c >= Fahrenheit(212.0)
    );
    println!("{} {}", c == Celsius(100.0), c < Celsius(5.0));
    println!("{:?}", c.partial_cmp(&Celsius(200.0)));
    assert!(c == Fahrenheit(212.0));
    assert_eq!(c, 100.0);
    let hot: Vec<_> = [1.0, 50.0]
        .iter()
        .map(|&x| Celsius(x))
        .filter(|x| *x > Fahrenheit(100.0))
        .collect();
    println!("{:?}", hot);
}
