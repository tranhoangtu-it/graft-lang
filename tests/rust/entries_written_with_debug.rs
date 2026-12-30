use std::collections::BTreeMap;
fn main() {
    let mut m = BTreeMap::from([(1, 'a')]);
    println!("{:?}", m.first_entry());
    println!("{:?}", m.entry(1));
    println!("{:?}", m.entry(2));
}
