#[derive(Debug, PartialEq, Clone)]
struct Even(i32);
#[derive(Debug, PartialEq)]
enum EvenError {
    Odd(i32),
    Text(String),
}
impl TryFrom<i32> for Even {
    type Error = EvenError;
    fn try_from(n: i32) -> Result<Self, Self::Error> {
        if n % 2 == 0 {
            Ok(Even(n))
        } else {
            Err(EvenError::Odd(n))
        }
    }
}
impl TryFrom<&str> for Even {
    type Error = EvenError;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        let n: i32 = s
            .trim()
            .parse()
            .map_err(|_| EvenError::Text(s.to_string()))?;
        Even::try_from(n)
    }
}
fn main() {
    println!("{:?}", Even::try_from(4));
    println!("{:?}", Even::try_from(5));
    println!("{:?}", Even::try_from("12"));
    println!("{:?}", Even::try_from("x"));
    let r: Result<Even, _> = 8.try_into();
    println!("{:?}", r);
    let r: Result<Even, EvenError> = "9".try_into();
    println!("{:?}", r);
    let all: Result<Vec<Even>, _> = vec![2, 4, 6].into_iter().map(Even::try_from).collect();
    println!("{:?}", all);
}
