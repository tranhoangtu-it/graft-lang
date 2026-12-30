// What a function of a chain asks an iterator of the program for, or lets go of, happens for one
// value after the other: it can print, fail or never end.
struct Down(i32);

impl Iterator for Down {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.0 == 0 {
            return None;
        }
        println!("tick {}", self.0);
        self.0 -= 1;
        Some(self.0 + 1)
    }
}

struct Collatz(u64);

impl Iterator for Collatz {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        if self.0 == 1 {
            return None;
        }
        self.0 = if self.0 % 2 == 0 { self.0 / 2 } else { self.0 * 3 + 1 };
        Some(self.0)
    }
}

struct Halves(i32);

impl Iterator for Halves {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.0 < 0 {
            panic!("less than nothing");
        }
        if self.0 == 0 {
            return None;
        }
        self.0 /= 2;
        Some(self.0)
    }
}

struct Guard(i32);

impl Drop for Guard {
    fn drop(&mut self) {
        println!("free {}", self.0);
    }
}

enum Job {
    Run(i32),
    Stop,
}

impl Drop for Job {
    fn drop(&mut self) {
        println!("job over");
    }
}

fn main() {
    let v = vec![1, 2, 3, 4];
    println!("{:?}", v.iter().map(|x| Down(*x).sum::<i32>()).find(|s| *s > 2));
    println!("{:?}", v.iter().map(|x| Down(*x).max()).take(2).collect::<Vec<_>>());
    println!("{:?}", v.iter().map(|x| Down(*x).collect::<Vec<_>>()).map(|l| l[0]).any(|n| n == 2));
    for total in v.iter().map(|x| Down(*x).count()).skip(2) {
        println!("total {total}");
    }
    println!("{:?}", [6, 7, 0].iter().map(|x| Collatz(*x).count()).find(|n| *n > 10));
    println!("{:?}", [8, 20, -1].iter().map(|x| Halves(*x).count()).find(|n| *n > 4));
    println!("{:?}", v.iter().map(|x| Guard(*x).0 * 10).find(|y| *y == 20));
    println!("{:?}", v.iter().map(|x| vec![Guard(*x)].len()).position(|n| n == 1));
    let run = |x: &i32| match Job::Run(*x) {
        Job::Run(ref n) => *n * 10,
        Job::Stop => 0,
    };
    for n in v.iter().take(2).map(run) {
        println!("got {n}");
    }
}
