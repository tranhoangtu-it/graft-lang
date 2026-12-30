// What asks an iterator for a value takes `&mut self`, so that the next question goes on there.
struct Count {
    n: u32,
}

impl Iterator for Count {
    type Item = u32;
    fn next(&mut self) -> Option<u32> {
        if self.n < 30 {
            self.n += 1;
            Some(self.n)
        } else {
            None
        }
    }
}

struct Holder {
    count: Count,
    seen: Vec<u32>,
}

impl Holder {
    fn go(&mut self) -> Option<u32> {
        let x = self.count.find(|x| x % 7 == 0)?;
        self.seen.push(x);
        Some(x)
    }
}

fn skip_to(count: &mut Count, to: u32) -> bool {
    count.any(|x| x == to)
}

fn main() {
    let mut c = Count { n: 0 };
    println!("{:?} {:?} {:?}", c.next(), c.any(|x| x == 5), c.next());
    println!("{:?} {:?}", c.find(|x| x % 5 == 0), c.next());
    println!("{:?} {:?}", c.position(|x| x == 14), c.next());
    println!("{:?} {:?}", c.nth(1), c.next());
    println!("{} {:?}", c.all(|x| x < 21), c.next());
    println!("{:?} {:?}", c.find_map(|x| if x % 6 == 0 { Some(x / 6) } else { None }), c.next());
    println!("{:?} {}", c.by_ref().take(2).collect::<Vec<u32>>(), c.count());
    let mut h = Holder { count: Count { n: 0 }, seen: vec![] };
    while let Some(x) = h.go() {
        print!("{x} ");
    }
    println!("{:?}", h.seen);
    let mut c = Count { n: 3 };
    println!("{} {:?}", skip_to(&mut c, 8), c.next());
    println!("{:?} {}", Count { n: 4 }.find(|x| *x > 9), Count { n: 4 }.any(|x| x == 2));
    let mut open = (1..).map(|x| x * x);
    println!("{:?} {:?}", open.next(), open.any(|x| x > 50));
    println!("{:?} {:?} {:?}", open.next(), open.nth(2), open.position(|x| x == 400));
    println!("{:?}", open.next());
}
