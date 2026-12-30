use std::collections::BTreeMap;
fn main() {
    let m: BTreeMap<i32, Vec<i32>> = BTreeMap::from([(1, vec![4, 5]), (2, vec![])]);
    println!("{:?} {:?}", m.get(&1).into_iter().flatten().collect::<Vec<_>>(), m.get(&9).into_iter().flatten().count());
    for x in m.get(&1).into_iter().flatten() { print!("{x} "); } println!();
    println!("{:?}", m.get(&1).into_iter().flat_map(|v| v.iter().map(|x| x * 2)).sum::<i32>());
    let v = vec![3, 1]; println!("{:?} {}", v.first().into_iter().chain(v.iter()).collect::<Vec<_>>(), v.iter().max().into_iter().count());
    println!("{}", "a\"b'\n".escape_debug()); let z = 1. ; let w = 2. * z + 3.; println!("{w} {}", 4. / 2.);
    let t = 5. // a comment
        + 1.; println!("{t}");
}
