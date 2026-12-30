// Functions named like those that are always there in Graft, in modules inside of the file.
use std::mem;

mod report {
    pub fn print(x: i32) -> i32 {
        println!("report {x}");
        x + 1
    }

    pub fn len(words: &str) -> usize {
        words.split(' ').count()
    }

    pub mod inner {
        pub fn ok(x: i32) -> bool {
            super::print(x) > 3
        }
    }
}

mod other {
    pub fn print(x: &str) {
        println!("other {x}");
    }

    pub fn take(list: &mut Vec<i32>) -> i32 {
        list.pop().unwrap_or(0)
    }
}

use report::len;

fn main() {
    println!("{}", report::print(1));
    other::print("here");
    println!("{} {}", len("a b c"), "a b c".len());
    println!("{} {}", report::inner::ok(1), self::report::inner::ok(5));
    let mut list = vec![1, 2, 3];
    println!("{} {:?}", other::take(&mut list), mem::take(&mut list));
    println!("{list:?} {:?}", Some(4).ok_or("none"));
}
