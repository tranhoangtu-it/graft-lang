// Elements that are looked for and changed where they are, in a program that has maps as well:
// a list has positions, and the entries of a map are found by their keys.
use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone)]
struct Player {
    name: String,
    points: (i32, i32),
}

struct Team {
    players: Vec<Player>,
    scores: BTreeMap<usize, (usize, usize)>,
}

fn scores() -> BTreeMap<usize, (usize, usize)> {
    let mut m = BTreeMap::new();
    m.insert(0, (1, 2));
    m.insert(1, (3, 4));
    m.insert(2, (5, 6));
    m
}

fn main() {
    let mut pairs = vec![(1, 2), (3, 4), (5, 6)];
    for (a, b) in pairs.iter_mut().skip(1) {
        *a += *b;
    }
    for (i, (a, _)) in pairs.iter_mut().enumerate().filter(|(i, _)| i % 2 == 0) {
        *a += i;
    }
    for (a, b) in pairs.iter_mut().rev().take(1) {
        *b += *a;
    }
    pairs
        .iter_mut()
        .filter(|(a, _)| *a > 5)
        .for_each(|(a, b)| *a = *b);
    println!("{:?}", pairs);
    for pair in pairs.iter_mut().skip(1) {
        pair.0 = 0;
    }
    for (pair, more) in pairs.iter_mut().zip([7, 8, 9]) {
        pair.1 += more;
    }
    println!("{:?}", pairs);
    if let Some((a, b)) = pairs.iter_mut().nth(1) {
        *a = 10;
        *b *= 2;
    }
    if let Some(pair) = pairs.iter_mut().nth(7) {
        pair.0 = 99;
    }
    println!("{:?}", pairs);

    let mut waiting: VecDeque<u32> = (1..=5).collect();
    for x in waiting.iter_mut().skip(2) {
        *x *= 10;
    }
    println!("{:?}", waiting);

    let player = |name: &str, x, y| Player {
        name: name.to_string(),
        points: (x, y),
    };
    let mut team = Team {
        players: vec![player("An", 1, 2), player("Bo", 3, 4), player("Cy", 5, 6)],
        scores: scores(),
    };
    for p in team.players.iter_mut().filter(|p| p.points.0 > 1) {
        p.points.1 += 100;
        p.name.push('!');
    }
    println!("{:?}", team.players);
    if let Some(best) = team.players.iter_mut().max_by_key(|p| p.points.1) {
        best.points = (0, 0);
    }
    println!("{:?}", team.players[2]);

    // All entries of a map, each with its key.
    for (key, (a, b)) in team.scores.iter_mut() {
        if *key > 0 {
            *a += key;
            *b += 1;
        }
    }
    team.scores.iter_mut().for_each(|(key, (a, _))| *a += key);
    println!("{:?}", team.scores);

    // The second entry, and what is there under the key 1.
    println!("{:?} {:?}", team.scores.iter().nth(1), team.scores.get(&1));
    println!("{:?} {:?}", team.scores.iter().nth(0), team.scores.iter().nth(9));
    let by_name: HashMap<&str, usize> = [("one", 1)].into_iter().collect();
    println!("{:?}", by_name.iter().nth(0));
}
