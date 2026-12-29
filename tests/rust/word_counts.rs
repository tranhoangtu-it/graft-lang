use std::collections::HashMap;
use std::io::{self, BufRead};

const SAMPLE: &str = "\
It was the best of times, it was the worst of times;
it was the age of wisdom, it was the age of foolishness;
it was the epoch of belief, it was the epoch of incredulity.";

#[derive(Default)]
struct Stats {
    lines: usize,
    words: usize,
    freq: HashMap<String, usize>,
}

impl Stats {
    fn feed(&mut self, line: &str) {
        self.lines += 1;
        for word in line
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty())
        {
            self.words += 1;
            *self.freq.entry(word.to_lowercase()).or_insert(0) += 1;
        }
    }

    fn top(&self, n: usize) -> Vec<(&str, usize)> {
        let mut entries: Vec<_> = self.freq.iter().map(|(w, &c)| (w.as_str(), c)).collect();
        entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        entries.truncate(n);
        entries
    }
}

fn main() {
    let mut input: Vec<String> = io::stdin()
        .lock()
        .lines()
        .map_while(Result::ok)
        .collect();
    if input.iter().all(|l| l.trim().is_empty()) {
        input = SAMPLE.lines().map(str::to_owned).collect();
    }

    let mut stats = Stats::default();
    input.iter().for_each(|line| stats.feed(line));

    println!("lines: {}", stats.lines);
    println!("words: {}", stats.words);
    println!("distinct: {}", stats.freq.len());

    let top = stats.top(8);
    let width = top.iter().map(|(w, _)| w.len()).max().unwrap_or(0);
    for (word, count) in &top {
        println!("{word:<width$} {count:>3} {}", "*".repeat(*count));
    }

    if let Some(longest) = stats
        .freq
        .keys()
        .max_by(|a, b| a.len().cmp(&b.len()).then(b.cmp(a)))
    {
        println!("longest word: {longest}");
    }
}
