// A closure in a variable whose parameter has no type written: what its `match` asks tells it,
// before anybody calls it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Dir {
    North,
    East,
    South,
    West,
}

struct Point {
    x: i32,
}

fn roman(s: &str) -> Option<i32> {
    let value = |c| {
        Some(match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            _ => return None,
        })
    };
    let all: Option<Vec<i32>> = s.chars().map(value).collect();
    let all = all?;
    let mut sum = 0;
    for (i, v) in all.iter().enumerate() {
        match all.get(i + 1) {
            Some(next) if next > v => sum -= v,
            _ => sum += v,
        }
    }
    Some(sum)
}

fn main() {
    println!("{:?} {:?} {:?}", roman("XIV"), roman("IX"), roman("XA"));

    let word = |w| match w {
        "one" => 1,
        "two" => 2,
        _ => 0,
    };
    println!("{}", "one two six".split(' ').map(word).sum::<i32>());

    let turn = |d| match d {
        Dir::North => Dir::East,
        Dir::East => Dir::South,
        Dir::South => Dir::West,
        Dir::West => Dir::North,
    };
    let turned: Vec<Dir> = [Dir::North, Dir::West].iter().copied().map(turn).collect();
    println!("{:?} {:?}", turned, turn(turn(Dir::North)));

    let kind = |c| match c {
        'a'..='z' => 'L',
        '0'..='9' => 'D',
        _ => '?',
    };
    println!("{}", "a5-".chars().map(kind).collect::<String>());

    let get = |p| match p {
        Some(Point { x }) => x,
        None => 0,
    };
    println!("{} {}", get(Some(Point { x: 3 })), get(None));

    let read = |r| match r {
        Ok(n) => n,
        Err(e) => {
            println!("{}", e);
            -1
        }
    };
    println!("{} {}", read("12".parse::<i32>()), read("a".parse::<i32>()));

    let both = |a, b| match (a, b) {
        (Some(a), Some(b)) => Some((b, a)),
        _ => None,
    };
    println!("{:?} {:?}", both(Some(1), Some("x")), both(None::<i32>, Some("y")));

    let say = |b| match b {
        true => "yes",
        false => "no",
    };
    println!("{}", say(3 > 2));
}
