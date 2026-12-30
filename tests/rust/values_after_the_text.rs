// What follows the text of a macro is worked out first, and the variables that stand in the
// braces of the text are looked at last.
#[derive(Debug)]
struct Ids {
    n: u32,
}

impl Ids {
    fn fresh(&mut self) -> u32 {
        self.n += 1;
        self.n
    }

    fn last(&self) -> u32 {
        self.n
    }
}

fn log(n: u32, text: &str) -> String {
    format!("{n}:{text}")
}

fn show(ids: &mut Ids) {
    println!("{} {}", ids.n, 5);
    println!("{ids:?} {}", ids.fresh());
}

struct Row {
    cells: Vec<i32>,
}

impl std::fmt::Display for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let mut left = self.cells.clone();
        write!(f, "{left:?} {:?}", left.pop())
    }
}

fn main() {
    let mut n = 1;
    println!("{n} {}", {
        n += 1;
        n
    });
    let mut ids = Ids { n: 0 };
    let who = String::from("ann");
    println!("{} {who} {} {}", ids.fresh(), ids.fresh(), who);
    show(&mut ids);
    let mut queue = vec![3, 1, 2, 7];
    let width = 6;
    println!("[{:>width$}] {queue:?} {}", queue.remove(0), queue.len());
    println!("{:?} {}", queue, log(ids.fresh(), &who));
    if queue.len() > 1 {
        println!("{queue:?} {:?}", queue.pop())
    } else {
        println!("none")
    }
    let text = format!("{} {queue:?} {:?} {}", ids.last(), queue.pop(), ids.fresh());
    println!("{text} {who}");
    let mut letters = "abc".chars();
    println!("{:?} {:?} {who}", letters.next(), letters.next());
    println!("{who} {} {}", who.len(), who.to_uppercase());
    println!("{}", Row { cells: vec![4, 5] });
    let value_1 = 10;
    println!("{value_1} {queue:?} {:?}", queue.pop());
}