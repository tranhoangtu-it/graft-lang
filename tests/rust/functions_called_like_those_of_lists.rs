use std::collections::HashMap;
fn first(v: &Vec<i32>) -> i32 { v[0] + 1000 }
fn last(v: &Vec<i32>) -> i32 { v[v.len() - 1] + 2000 }
fn sum(v: &Vec<i32>) -> i32 { 3000 }
fn contains(v: &Vec<i32>, x: &i32) -> bool { *x == 99 }
fn get(v: &Vec<i32>, i: usize) -> i32 { v[i] + 4000 }
fn push(v: &mut Vec<i32>, x: i32) { v.insert(0, x + 5000); }
fn insert(v: &mut Vec<i32>, i: usize, x: i32) { v.push(x + i as i32 + 6000); }
fn sort(v: &mut Vec<i32>) { v.reverse(); }
fn count(v: &Vec<i32>) -> usize { 7000 }
fn find(v: &Vec<i32>, x: i32) -> Option<usize> { Some(8000 + x as usize) }
fn any(v: &Vec<i32>) -> bool { false }
fn all(v: &Vec<i32>) -> bool { false }
fn rev(v: &Vec<i32>) -> Vec<i32> { vec![9000] }
fn map(v: &Vec<i32>) -> Vec<i32> { vec![10000] }
fn filter(v: &Vec<i32>) -> Vec<i32> { vec![11000] }
fn zip(a: &Vec<i32>, b: &Vec<i32>) -> usize { 12000 }
fn take(v: &mut Vec<i32>) -> Vec<i32> { vec![13000] }
fn is_empty(v: &Vec<i32>) -> bool { true }
fn keys(m: &HashMap<i32, i32>) -> usize { 14000 }
fn remove(v: &mut Vec<i32>, i: usize) -> i32 { 15000 }
fn clear(v: &mut Vec<i32>) { v.push(16000); }
fn join(v: &Vec<String>, sep: &str) -> String { format!("joined{}", sep) }
fn main() {
    let mut v = vec![3, 1, 2];
    println!("{} {:?} {} {:?}", first(&v), v.first(), last(&v), v.last());
    println!("{} {}", sum(&v), v.iter().sum::<i32>());
    println!("{} {} {}", contains(&v, &3), v.contains(&3), v.contains(&99));
    println!("{} {:?}", get(&v, 1), v.get(1));
    push(&mut v, 1); v.push(4);
    insert(&mut v, 1, 1); v.insert(1, 50);
    println!("{:?}", v);
    sort(&mut v); println!("{:?}", v);
    v.sort(); println!("{:?}", v);
    println!("{} {}", count(&v), v.iter().count());
    println!("{:?} {:?}", find(&v, 4), v.iter().find(|x| **x == 4));
    println!("{} {} {} {}", any(&v), v.iter().any(|x| *x == 4), all(&v), v.iter().all(|x| *x > 0));
    println!("{:?} {:?}", rev(&v), v.iter().rev().take(2).collect::<Vec<_>>());
    println!("{:?} {:?}", map(&v), v.iter().map(|x| x * 2).take(2).collect::<Vec<_>>());
    println!("{:?} {:?}", filter(&v), v.iter().filter(|x| **x > 5000).count());
    println!("{} {:?}", zip(&v, &v), v.iter().zip(v.iter()).next());
    println!("{} {}", is_empty(&v), v.is_empty());
    let mut m = HashMap::new(); m.insert(1, 2);
    println!("{} {:?}", keys(&m), m.keys().collect::<Vec<_>>());
    println!("{} {}", remove(&mut v, 0), v.remove(0));
    let words = vec!["a".to_string(), "b".to_string()];
    println!("{} {}", join(&words, "-"), words.join("-"));
    println!("{:?} {:?}", take(&mut v), std::mem::take(&mut v));
    clear(&mut v); println!("{:?}", v); v.clear(); println!("{:?}", v);
}
