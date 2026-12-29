use std::collections::*;
fn main() {
    let v = vec![5, 3, 8, 1, 9, 2];
    println!("{:?} {:?}", v.iter().max(), v.iter().min());
    println!("{:?}", v.iter().copied().max().unwrap());
    println!("{:?}", (v.iter().max(), v.iter().sum::<i32>()));
    let m = v.iter().max();
    println!("{:?}", m);
    println!("{:?}", v.first());
    println!("{:?} {:?}", v.get(1), v.get(10));
    println!("{:?}", v.iter().position(|&x| x == 8));
    println!("{:?}", v.iter().rev().enumerate().map(|(i, x)| i as i32 * x).collect::<Vec<_>>());
    println!("{:?}", v.iter().enumerate().rev().take(2).collect::<Vec<_>>());
    println!("{:?}", v.chunks(4).map(|c| c.iter().sum::<i32>()).collect::<Vec<_>>());
    println!("{:?}", v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>());
    println!("{:?}", v.chunks_exact(4).map(|c| c.len()).collect::<Vec<_>>());
    println!("{:?}", v.rchunks(4).collect::<Vec<_>>());
    println!("{:?}", v.split(|x| *x == 8).collect::<Vec<_>>());
    println!("{:?}", v.split_at(2));
    println!("{:?} {:?}", v.split_first(), v.split_last());
    println!("{:?}", v.iter().skip_while(|x| **x != 8).collect::<Vec<_>>());
    println!("{:?}", v.iter().fold(String::new(), |acc, x| acc + &x.to_string()));
    println!("{:?}", v.iter().scan(0, |s, &x| { *s += x; Some(*s) }).collect::<Vec<_>>());
    println!("{:?}", v.iter().max_by(|a, b| a.cmp(b)));
    println!("{:?}", v.iter().max_by_key(|x| (**x % 3, **x)));
    println!("{:?}", v.iter().min_by_key(|x| (*x % 3)));
    println!("{:?}", v.iter().partition::<Vec<i32>, _>(|x| **x > 4));
    println!("{:?}", v.iter().zip(v.iter().skip(1)).map(|(a, b)| a * b).collect::<Vec<_>>());
    println!("{:?}", v.iter().flat_map(|x| vec![*x; 2]).take(5).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| x % 3).collect::<HashSet<_>>().len());
    println!("{:?}", v.iter().map(|x| x % 3).collect::<BTreeSet<_>>());
    println!("{:?}", v.iter().any(|&x| x > 8));
    println!("{:?}", v.iter().last());
    println!("{:?}", v.iter().nth(2));
    println!("{:?}", v.iter().step_by(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().product::<i32>());
    println!("{:?}", v.iter().unzip_test());
    let mut a = v.clone();
    a.sort_by(|x, y| y.cmp(x));
    println!("{:?}", a);
    a.reverse();
    a.insert(2, 77);
    a.swap(0, 1);
    println!("{:?} {:?}", a, a.binary_search(&77).is_err());
    a.retain(|x| x % 2 == 1);
    println!("{:?}", a);
    a.extend([1, 1, 2].iter());
    a.dedup();
    println!("{:?} {}", a, a.contains(&77));
    let d: Vec<i32> = a.drain(1..3).collect();
    println!("{:?} {:?}", d, a);
    let mut b = vec![1, 2, 3, 4, 5, 6];
    b.rotate_left(2);
    println!("{:?}", b);
    let tail = b.split_off(4);
    println!("{:?} {:?}", b, tail);
    b.append(&mut vec![9, 9]);
    println!("{:?} {:?}", b, b.iter().rposition(|&x| x == 9));
    b.truncate(2);
    b.resize(4, 0);
    println!("{:?}", b);
    println!("{:?}", b.concat_test());
    println!("{:?}", vec![vec![1, 2], vec![3]].concat());
    println!("{:?}", [[1, 2], [3, 4]].iter().flatten().sum::<i32>());
    println!("{:?}", vec!["x", "y"].join("+"));
    println!("{:?}", b == [3, 4, 0, 0]);
    println!("{:?}", vec![1, 2] < vec![1, 3]);
    println!("{:?}", b.iter().copied().reduce(|a, b| a.max(b)));
    println!("{:?}", b.iter().copied().map(f64::from).fold(f64::NEG_INFINITY, f64::max));
    println!("{:?}", b.starts_with(&[3, 4]));
    println!("{:?}", b.iter().cmp([3, 5].iter()));
    println!("{:?}", (1..4).chain(7..9).collect::<VecDeque<_>>());
    println!("{:?}", b.iter().try_fold(0i32, |a, &x| a.checked_add(x)));
    println!("{:?}", b.to_vec().is_empty());
    println!("{:?}", vec![3, 1, 2].iter().is_sorted());
    println!("{:?}", b.first().zip(b.last()));
    println!("{:?}", std::iter::successors(Some(1), |x| if *x < 50 { Some(x * 3) } else { None }).collect::<Vec<i32>>());
}
trait T1 { fn unzip_test(self) -> (Vec<i32>, Vec<bool>); }
impl<'a, I: Iterator<Item = &'a i32>> T1 for I { fn unzip_test(self) -> (Vec<i32>, Vec<bool>) { self.map(|x| (*x, *x > 3)).unzip() } }
trait T2 { fn concat_test(&self) -> usize; }
impl T2 for Vec<i32> { fn concat_test(&self) -> usize { self.len() } }


