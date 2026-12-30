fn main() {
    let s = "a-b_c-d";
    println!("{:?} {:?}", s.rfind(['-', '_']).unwrap().checked_sub(6), s.find(['x', 'a']).unwrap().checked_sub(1));
    println!("{:?}", s.matches(['-', '_']).count().checked_sub(4));
    println!("{:?}", s.rmatch_indices(['-']).map(|(i, p)| (i.saturating_sub(2), p)).collect::<Vec<_>>());
    println!("{:?}", s.match_indices(|c: char| c == 'a').map(|(i, _)| i.wrapping_sub(1)).collect::<Vec<usize>>());
    println!("{:?}", s.rmatch_indices("d").next().map(|(i, _)| i.checked_sub(7)));
}