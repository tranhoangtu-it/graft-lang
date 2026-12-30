use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

fn a_text_of_characters() {
    println!(
        "{:?}",
        ('a'..='c')
            .zip(1..)
            .map(|(c, i)| (i, c))
            .unzip::<i32, char, Vec<i32>, String>()
    );
    let (a, b): (Vec<i32>, String) = vec![(1, 'x'), (2, 'y')].into_iter().unzip();
    println!("{:?} {:?}", a, b);
}

fn sets_and_deques() {
    let v = vec![(3, "c"), (1, "a"), (3, "c")];
    let (a, b): (BTreeSet<i32>, VecDeque<&str>) = v.iter().cloned().unzip();
    println!("{:?} {:?}", a, b);
    let (x, y): (Vec<i32>, Vec<&str>) = v.iter().cloned().unzip();
    println!("{:?} {:?}", x, y);
    let (h, _): (HashSet<i32>, Vec<_>) = v.into_iter().unzip();
    println!("{}", h.len());
}

fn split(v: &[(char, u8)]) -> (String, Vec<u8>) {
    v.iter().cloned().unzip()
}
fn from_a_function() {
    println!("{:?}", split(&[('a', 1), ('b', 2)]));
    let (a, b): (Vec<_>, Vec<_>) = [(1, 2.5), (3, 4.5)].iter().cloned().unzip();
    println!("{:?} {:?}", a, b);
}

fn parted_texts() {
    let (up, low): (String, String) = "aBcD".chars().partition(|c| c.is_uppercase());
    println!("{} {}", up, low);
    let p = "a1b2".chars().partition::<String, _>(|c| c.is_alphabetic());
    println!("{:?}", p);
    let (e, o): (Vec<i32>, Vec<i32>) = (1..7).partition(|x| x % 2 == 0);
    println!("{:?} {:?}", e, o);
}

fn parted_sets_and_maps() {
    let (a, b): (BTreeSet<i32>, BTreeSet<i32>) = vec![5, 1, 4, 5].into_iter().partition(|x| *x > 4);
    println!("{:?} {:?}", a, b);
    let m: BTreeMap<&str, i32> = [("x", 1), ("y", 20)].into_iter().collect();
    let (big, small): (BTreeMap<&str, i32>, BTreeMap<&str, i32>) =
        m.into_iter().partition(|(_, v)| *v > 10);
    println!("{:?} {:?}", big, small);
}

fn a_map_of_pairs() {
    let (a, b): (Vec<String>, BTreeMap<i32, char>) =
        vec![("p".to_string(), (1, 'z')), ("q".to_string(), (2, 'w'))]
            .into_iter()
            .unzip();
    println!("{:?} {:?}", a, b);
}

fn main() {
    a_text_of_characters();
    sets_and_deques();
    from_a_function();
    parted_texts();
    parted_sets_and_maps();
    a_map_of_pairs();
}
