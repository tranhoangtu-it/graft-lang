fn main() {
    let v = vec![1, 2, 2, 2, 2, 3, 5, 5, 8, 8, 8, 8, 8, 9];
    for x in [0, 1, 2, 3, 4, 5, 8, 9, 10] {
        println!("{} {:?} {}", x, v.binary_search(&x), v.partition_point(|y| *y < x));
    }
    let w = vec![7; 10];
    println!("{:?} {:?}", w.binary_search(&7), w.binary_search(&8));
    for n in 1..9 {
        let u = vec![4; n];
        print!("{:?} ", u.binary_search(&4));
    }
    println!();
    let p = vec![(1, 'a'), (2, 'b'), (2, 'c'), (2, 'd'), (3, 'e')];
    println!("{:?}", p.binary_search_by_key(&2, |x| x.0));
    println!("{:?}", p.binary_search_by(|x| x.0.cmp(&2)));
    println!("{:?}", p.binary_search_by(|x| x.0.cmp(&0)));
    let e: Vec<i32> = Vec::new();
    println!("{:?}", e.binary_search(&1));
}
