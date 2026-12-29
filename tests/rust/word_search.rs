const DIRS: [(i32, i32, &str); 8] = [
    (0, 1, "E"),
    (1, 1, "SE"),
    (1, 0, "S"),
    (1, -1, "SW"),
    (0, -1, "W"),
    (-1, -1, "NW"),
    (-1, 0, "N"),
    (-1, 1, "NE"),
];

struct Puzzle {
    letters: Vec<Vec<char>>,
}

impl Puzzle {
    fn new(rows: &[&str]) -> Self {
        Puzzle { letters: rows.iter().map(|r| r.chars().collect()).collect() }
    }

    fn at(&self, r: i32, c: i32) -> Option<char> {
        let row = self.letters.get(usize::try_from(r).ok()?)?;
        row.get(usize::try_from(c).ok()?).copied()
    }

    fn matches(&self, word: &str, r: i32, c: i32, dr: i32, dc: i32) -> bool {
        word.chars()
            .zip(0..)
            .all(|(ch, k)| self.at(r + dr * k, c + dc * k) == Some(ch))
    }

    fn search<'a>(&'a self, word: &'a str) -> impl Iterator<Item = (i32, i32, &'static str)> + 'a {
        let height = self.letters.len() as i32;
        let width = self.letters.first().map_or(0, Vec::len) as i32;
        (0..height)
            .flat_map(move |r| (0..width).map(move |c| (r, c)))
            .flat_map(move |(r, c)| {
                DIRS.iter()
                    .filter(move |&&(dr, dc, _)| self.matches(word, r, c, dr, dc))
                    .map(move |&(_, _, name)| (r, c, name))
            })
    }
}

fn main() {
    let puzzle = Puzzle::new(&[
        "RUSTAOBX",
        "EKCARTOO",
        "TLIFEPRB",
        "IOEMATRM",
        "ATUPLEOS",
        "RBCOMPWN",
        "TTRAITCE",
        "ECILSXQZ",
    ]);
    let words = ["RUST", "TRAIT", "BORROW", "SLICE", "TUPLE", "MATCH", "LIFE", "CRATE"];
    let mut missing = Vec::new();
    for word in words {
        let hits: Vec<String> = puzzle
            .search(word)
            .map(|(r, c, d)| format!("({},{}) {d}", r + 1, c + 1))
            .collect();
        if hits.is_empty() {
            missing.push(word);
        } else {
            println!("{word:<7}{}", hits.join("; "));
        }
    }
    if !missing.is_empty() {
        println!("not found: {}", missing.join(", "));
    }
}
