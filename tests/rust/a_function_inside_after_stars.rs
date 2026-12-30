// A function declared inside of another one, after places that were looked at through stars.
use std::collections::HashMap;

fn apply(f: &dyn Fn(i32) -> i32, n: i32) -> i32 {
    f(n)
}

fn main() {
    println!("{}", apply(&|x| x * 2, 5));
    let weights: HashMap<&str, i32> = [("a", 3), ("b", 1), ("c", 2)].into_iter().collect();
    let keys = vec!["a", "b", "c"];
    let over: Vec<&&str> = keys.iter().filter(|k| weights[**k] >= 2).collect();
    println!("{over:?}");
    fn fact(n: u64) -> u64 {
        if n <= 1 {
            1
        } else {
            n * fact(n - 1)
        }
    }
    println!("{:?}", (0..6).map(fact).collect::<Vec<u64>>());
}
