fn read(text: &str) -> u8 {
    text.parse().unwrap_or(0)
}

fn main() {
    let small: u8 = 200u128.try_into().unwrap();
    println!("{} {}", small, read("7"));
    let mut sum = 0u128;
    for i in 0..4 {
        sum += i;
    }
    for i in (1..=3).rev() {
        sum = sum * 10 + i;
    }
    println!("{} {}", sum, (1..=10).map(|x| x * x).sum::<u128>());
    let all: Vec<u128> = (1..4).collect();
    let product: u128 = (1..=30).product();
    println!("{:?} {}", all, product);
    let mut power = 1;
    for _ in 0..70 {
        power *= 3;
    }
    let limit = 1 << 100;
    let known: u128 = power;
    println!("{} {}", known, known < limit);
    let least = [5i128, -4].iter().map(|x| x.abs()).fold(0, i128::max);
    println!("{} {}", least, (0..3).map(|i| i as i128 - 1).sum::<i128>());
}