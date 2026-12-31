use std::ops::{Bound, RangeBounds};
struct Tree {
    sums: Vec<i64>,
}
impl Tree {
    fn new(v: &[i64]) -> Self {
        let mut sums = vec![0];
        for x in v {
            sums.push(sums[sums.len() - 1] + x);
        }
        Tree { sums }
    }
    fn len(&self) -> usize {
        self.sums.len() - 1
    }
    fn sum(&self, range: impl RangeBounds<usize>) -> i64 {
        let lo = match range.start_bound() {
            Bound::Included(&i) => i,
            Bound::Excluded(&i) => i + 1,
            Bound::Unbounded => 0,
        };
        let hi = match range.end_bound() {
            Bound::Included(&i) => i + 1,
            Bound::Excluded(&i) => i,
            Bound::Unbounded => self.len(),
        };
        self.sums[hi] - self.sums[lo]
    }
}
fn main() {
    let t = Tree::new(&[1, 2, 3, 4]);
    println!(
        "{} {} {} {} {}",
        t.sum(1..3),
        t.sum(..),
        t.sum(2..),
        t.sum(..=1),
        t.sum(0..=3)
    );
    let r = 1..2;
    println!("{}", t.sum(r));
}
