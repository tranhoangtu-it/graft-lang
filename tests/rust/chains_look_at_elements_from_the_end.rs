// What is called for each value of a chain that is turned round is called for the last one first,
// and looks at the elements where they are: a change in a `Cell` of one stays.
use std::cell::Cell;

struct Mark {
    id: i32,
    hits: Cell<i32>,
}

impl Mark {
    fn hit(&self) {
        self.hits.set(self.hits.get() + 1);
    }
}

fn main() {
    let v = vec![1, 2, 3];
    for x in v.iter().inspect(|x| println!("at {x}")).rev() {
        println!("{x}");
    }
    let r: Vec<_> = v.iter().inspect(|x| println!("at {x}")).rev().collect();
    println!("{r:?}");
    let r: Vec<_> = v
        .iter()
        .map(|x| {
            println!("at {x}");
            x * 2
        })
        .rev()
        .collect();
    println!("{r:?}");

    let marks: Vec<Mark> = (1..5).map(|id| Mark { id, hits: Cell::new(0) }).collect();
    marks.iter().skip(1).for_each(|m| m.hit());
    marks.iter().rev().take(2).for_each(|m| m.hit());
    marks.iter().filter(|m| m.id > 2).for_each(Mark::hit);
    let sum = marks
        .iter()
        .rev()
        .map(|m| {
            m.hit();
            m.hits.get()
        })
        .sum::<i32>();
    println!("{sum} {:?}", marks.iter().map(|m| m.hits.get()).collect::<Vec<_>>());
}
