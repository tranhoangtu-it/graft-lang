//! `graft guide`: the documentation that is built into the compiler, so that it can be read
//! on a machine without a network, and always fits the version that reads it.

use std::io::Write;

const GUIDE: &str = include_str!("../docs/guide.md");
const LANGUAGE: &str = include_str!("../docs/language.md");

macro_rules! recipes {
    ($($name:literal)*) => {
        &[$(($name, include_str!(concat!("../docs/cookbook/", $name, ".gft")))),*]
    };
}

/// The programs of `docs/cookbook`. A test fails when a file there is missing here.
const RECIPES: &[(&str, &str)] = recipes!(
    "anagrams" "arguments" "balanced-brackets" "bank-queue" "big-numbers" "binary-search"
    "caesar-cipher" "calculator" "config-file" "csv-summary" "dates" "days-between" "diff-files"
    "duplicate-files" "duplicate-lines" "error-handling" "folder-sizes" "game-of-life"
    "generic-container" "group-and-count" "hex-dump" "histogram" "join-tables" "json-report"
    "json-settings" "knapsack" "log-filter" "lru-cache" "matrix" "merge-intervals" "n-queens"
    "parallel-map" "percentiles" "primes" "roman-numerals" "run-length-encoding"
    "running-statistics" "shapes" "shortest-path" "state-machine" "tests-in-a-program"
    "text-template" "todo-list" "tokenizer" "top-k" "topological-order" "trie" "union-find"
    "web-client" "web-server" "word-count" "word-wrap" "worker-threads"
);

const USAGE: &str = "\
usage:
  graft guide                    the language on one short page, for who knows Rust
  graft guide list               the topics of the language reference
  graft guide <topic>            one topic of the reference
  graft guide examples           the programs of the cookbook
  graft guide examples <name>    the source of one of them
";

/// Runs `graft guide`, and returns its exit code.
pub fn run(args: &[String]) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match answer(&args) {
        Ok(text) => {
            let mut out = std::io::stdout().lock();
            // A reader such as `head` may stop early, which is no error of ours.
            let _ = out.write_all(text.as_bytes());
            0
        }
        Err(why) => {
            eprintln!("{why}");
            2
        }
    }
}

/// What is to be printed for these arguments.
pub(crate) fn answer(args: &[&str]) -> Result<String, String> {
    match args {
        [] => Ok(GUIDE.to_string()),
        ["-h" | "--help"] => Ok(USAGE.to_string()),
        ["list"] => Ok(topics().map(|(name, _)| format!("{name}\n")).collect()),
        ["examples"] => Ok(examples()),
        ["examples", name] => recipe(name),
        [topic] => section(topic),
        _ => Err(format!("too many arguments\n{USAGE}")),
    }
}

/// The name a heading is asked for by: `The library` is `library`.
fn slug(heading: &str) -> String {
    let words = heading
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase);
    let words: Vec<String> = words
        .enumerate()
        .filter(|(i, w)| *i > 0 || (w != "a" && w != "the"))
        .map(|(_, w)| w)
        .collect();
    words.join("-")
}

/// The parts of the reference that a `## ` heading starts, with their names. Lines inside
/// of a fenced block are code, whatever they start with.
fn topics() -> impl Iterator<Item = (String, &'static str)> {
    let mut starts = Vec::new();
    let (mut at, mut in_code) = (0, false);
    for line in LANGUAGE.split_inclusive('\n') {
        if line.starts_with("```") {
            in_code = !in_code;
        } else if let Some(heading) = line.strip_prefix("## ").filter(|_| !in_code) {
            starts.push((at, slug(heading.trim_end())));
        }
        at += line.len();
    }
    let ends: Vec<usize> = starts.iter().skip(1).map(|(at, _)| *at).collect();
    let ends = ends.into_iter().chain([LANGUAGE.len()]);
    starts
        .into_iter()
        .zip(ends)
        .map(|((start, name), end)| (name, &LANGUAGE[start..end]))
}

/// The topic of that name, or else the one topic that has it as one of its words.
fn section(wanted: &str) -> Result<String, String> {
    let wanted = slug(wanted);
    let all: Vec<(String, &str)> = topics().collect();
    let exact = all.iter().filter(|(name, _)| *name == wanted);
    let mut found: Vec<&(String, &str)> = exact.collect();
    if found.is_empty() && !wanted.is_empty() {
        let has_word = |name: &str| name.split('-').any(|w| w.starts_with(&wanted));
        found = all.iter().filter(|(name, _)| has_word(name)).collect();
    }
    match found.as_slice() {
        [(_, text)] => Ok(format!("{}\n", text.trim_end())),
        [] => Err(format!(
            "there is no topic `{wanted}`; `graft guide list` names them"
        )),
        several => {
            let names: Vec<&str> = several.iter().map(|(name, _)| name.as_str()).collect();
            Err(format!("`{wanted}` could be: {}", names.join(", ")))
        }
    }
}

/// Every recipe with the first sentence of what it says about itself.
fn examples() -> String {
    let width = RECIPES
        .iter()
        .map(|(name, _)| name.len())
        .max()
        .unwrap_or(0);
    let lines = RECIPES
        .iter()
        .map(|(name, source)| format!("{name:<width$}  {}\n", first_sentence(source)));
    lines.collect()
}

/// The comment a program starts with, up to its first full stop.
fn first_sentence(source: &str) -> String {
    let comment = source.lines().map_while(|l| l.strip_prefix("//"));
    let text: Vec<&str> = comment.map(str::trim).collect();
    let text = text.join(" ");
    match text.split_once(". ") {
        Some((first, _)) => format!("{first}."),
        None => text,
    }
}

fn recipe(name: &str) -> Result<String, String> {
    let name = name.strip_suffix(".gft").unwrap_or(name);
    let found = RECIPES.iter().find(|(n, _)| *n == name);
    found
        .map(|(_, source)| source.to_string())
        .ok_or_else(|| format!("there is no example `{name}`; `graft guide examples` names them"))
}

#[cfg(test)]
mod tests {
    use super::{answer, topics};

    #[test]
    fn a_topic_is_found_by_its_name_or_by_one_of_its_words() {
        for (asked, heading) in [
            ("library", "## The library"),
            ("The Library", "## The library"),
            ("ownership", "## Ownership"),
            ("match", "## Structs, enums and `match`"),
            ("lambda", "## Lists, ranges and lambdas"),
            ("program", "## A program"),
        ] {
            let got = answer(&[asked]).unwrap_or_else(|why| why);
            assert!(got.starts_with(heading), "{asked}: {got}");
        }
        assert!(answer(&["gui"]).is_err());
        assert!(answer(&["and"]).is_err_and(|why| why.contains("maps") || why.contains("-and-")));
    }

    #[test]
    fn every_topic_has_a_name_of_its_own() {
        let mut names: Vec<String> = topics().map(|(name, _)| name).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(count >= 10);
    }
}
