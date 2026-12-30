//! Programs that get other code while they run.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use common::random_program;
use graft::check;
use graft::hot::{Applied, Image, Takes};
use graft::parser::parse_in;
use graft::project::{module_of_path, Project, SourceFile};

/// Longer than anything here takes, however busy the machine is.
const PATIENCE: Duration = Duration::from_secs(60);

fn project_of(files: &[(&str, String)]) -> Result<Project, String> {
    let mut project = Project {
        files: Vec::new(),
        items: Vec::new(),
    };
    for (k, (path, text)) in files.iter().enumerate() {
        let module = module_of_path(path).expect("a module");
        let parsed = parse_in(text, k as u32, &module).map_err(|d| format!("{d:?}\n{text}"))?;
        project.items.extend(parsed.items);
        let file = SourceFile::new(path.to_string(), text.clone());
        project.files.push(file);
    }
    match check::check_project(&project).first() {
        Some(d) => Err(format!("{}\n{}", d.to_human(), files[0].1)),
        None => Ok(project),
    }
}

/// A program that runs and answers line by line.
struct Live {
    image: Image,
    child: Child,
    input: Option<std::process::ChildStdin>,
    lines: Receiver<String>,
}

impl Live {
    fn start(text: &str) -> Live {
        Live::start_all(&[("main.gft", text.to_string())])
    }

    fn start_all(files: &[(&str, String)]) -> Live {
        let project = project_of(files).expect("a right program");
        let sigs = check::signatures(&project.items);
        let image = Image::new(&project, &sigs).expect("it is built");
        let streams = [Stdio::piped(), Stdio::piped(), Stdio::inherit()];
        let mut child = image.start(&[], streams).expect("it starts");
        let output = BufReader::new(child.stdout.take().expect("its output"));
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Live {
            input: child.stdin.take(),
            image,
            child,
            lines,
        }
    }

    fn ask(&mut self, line: &str) -> String {
        let input = self.input.as_mut().expect("it is not over");
        writeln!(input, "{line}").expect("it reads");
        input.flush().expect("it reads");
        self.lines.recv_timeout(PATIENCE).expect("an answer")
    }

    fn edit(&mut self, text: &str) -> Applied {
        self.edit_all(&[("main.gft", text.to_string())])
    }

    fn edit_all(&mut self, files: &[(&str, String)]) -> Applied {
        let project = project_of(files).expect("a right program");
        let sigs = check::signatures(&project.items);
        let applied = self.image.replace(&project, &sigs, Takes::Changes);
        applied.expect("it takes the change")
    }

    /// Ends the input, and gives what else it says and its exit code.
    fn end(mut self) -> (Vec<String>, Option<i32>) {
        self.input = None;
        let mut said = Vec::new();
        while let Ok(line) = self.lines.recv_timeout(PATIENCE) {
            said.push(line);
        }
        (said, wait(&mut self.child))
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait(child: &mut Child) -> Option<i32> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("its state") {
            return status.code();
        }
        assert!(start.elapsed() < PATIENCE, "it never ends");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|n| n.to_string()).collect()
}

const ECHO: &str = r#"
fn answer(line: &str) -> String {
    format!("<{line}>")
}

fn main() {
    let mut n = 0;
    while let Some(line) = read_line() {
        n += 1;
        println!("{n} {}", answer(&line));
    }
    println!("over after {n}");
}
"#;

#[test]
fn a_changed_function_counts_from_its_next_call_on() {
    let mut live = Live::start(ECHO);
    assert_eq!(live.ask("a"), "1 <a>");
    let applied = live.edit(&ECHO.replace("<{line}>", "[{line}]"));
    assert_eq!(applied.live, names(&["answer"]));
    assert_eq!(live.ask("b"), "2 [b]");
    assert_eq!(live.ask("c"), "3 [c]");
    assert_eq!(live.end(), (names(&["over after 3"]), Some(0)));
}

#[test]
fn a_running_loop_goes_on_in_the_new_code_with_its_variables() {
    let mut live = Live::start(ECHO);
    assert_eq!(live.ask("a"), "1 <a>");
    let later = ECHO
        .replace("{n} {}", "no. {n}: {}")
        .replace("over after {n}", "{n} lines");
    let applied = live.edit(&later);
    assert_eq!(applied.live, names(&["main"]));
    // This round had begun before.
    assert_eq!(live.ask("b"), "2 <b>");
    assert_eq!(live.ask("c"), "no. 3: <c>");
    assert_eq!(live.end(), (names(&["3 lines"]), Some(0)));
}

#[test]
fn a_loop_with_other_variables_goes_on_as_it_was() {
    let mut live = Live::start(ECHO);
    assert_eq!(live.ask("a"), "1 <a>");
    let later = ECHO
        .replace("let mut n = 0;", "let mut n = 0;\n    let more = 5;")
        .replace("{n} {}", "{n} {more} {}")
        .replace("<{line}>", "[{line}]");
    let applied = live.edit(&later);
    assert_eq!(applied.live, names(&["answer"]));
    assert_eq!(applied.waiting, names(&["main"]));
    assert_eq!(live.ask("b"), "2 [b]");
    assert_eq!(live.ask("c"), "3 [c]");
    // Back to what it was, and on from there.
    let applied = live.edit(&ECHO.replace("{n} {}", "again {n} {}"));
    assert_eq!(applied.live, names(&["answer", "main"]));
    assert_eq!(live.ask("d"), "4 <d>");
    assert_eq!(live.ask("e"), "again 5 <e>");
    assert_eq!(live.end(), (names(&["over after 5"]), Some(0)));
}

#[test]
fn values_never_meet_code_for_another_shape() {
    let text = r#"
struct Account { name: String, cents: i64 }

fn show(a: &Account) -> String {
    format!("{} has {}", a.name, a.cents)
}

fn add(a: &mut Account, line: &str) {
    a.cents += line.len() as i64;
}

fn main() {
    let mut a = Account { name: "Ann".to_string(), cents: 0 };
    while let Some(line) = read_line() {
        add(&mut a, &line);
        println!("{}", show(&a));
    }
}
"#;
    let mut live = Live::start(text);
    assert_eq!(live.ask("abc"), "Ann has 3");
    let wider = text
        .replace(
            "name: String,",
            "limit: f64, name: String, tags: Vec<String>,",
        )
        .replace("name: \"Ann\"", "limit: 1.5, tags: vec![], name: \"Ann\"")
        .replace("{} has {}\", a.name", "{} {} has {}\", a.limit, a.name");
    let applied = live.edit(&wider);
    assert_eq!(applied.live, names(&[]));
    assert_eq!(applied.waiting, names(&["add", "main", "show"]));
    assert_eq!(live.ask("abc"), "Ann has 6");
    // The old shape again: what is running takes part again.
    let applied = live.edit(&text.replace("has", "owns"));
    assert!(applied.live.contains(&"show".to_string()), "{applied:?}");
    assert_eq!(live.ask("a"), "Ann owns 7");
    assert_eq!(live.end(), (Vec::new(), Some(0)));
}

#[test]
fn a_loop_does_not_go_on_with_fields_in_another_order() {
    let text = "struct Point { x: i64, y: i64 }\n\nfn main() {\n    let p = Point { x: 1, y: 2 };\n    while let Some(line) = read_line() {\n        println!(\"{line} {} {}\", p.x, p.y);\n    }\n}\n";
    let mut live = Live::start(text);
    assert_eq!(live.ask("a"), "a 1 2");
    let applied = live.edit(&text.replace("x: i64, y: i64", "y: i64, x: i64"));
    assert_eq!(applied.waiting, names(&["main"]));
    assert_eq!(live.ask("b"), "b 1 2");
    assert_eq!(live.ask("c"), "c 1 2");
}

#[test]
fn a_function_can_take_and_give_other_things_when_its_caller_changes_too() {
    let mut live = Live::start(ECHO);
    assert_eq!(live.ask("a"), "1 <a>");
    let later = ECHO
        .replace(
            "answer(line: &str) -> String",
            "answer(line: &str, n: i64) -> i64",
        )
        .replace(
            "format!(\"<{line}>\")",
            "line.len() as i64 * n + twice(OWN)",
        )
        .replace("answer(&line)", "answer(&line, n)")
        + "\nfn twice(n: i64) -> i64 { n * 2 }\n\nconst OWN: i64 = 100;\n";
    let applied = live.edit(&later);
    assert_eq!(applied.live, names(&["answer", "main", "twice"]));
    // The round that had begun still calls the function as it was.
    assert_eq!(live.ask("b"), "2 <b>");
    assert_eq!(live.ask("cc"), "3 206");
    let applied = live.edit(&later.replace("i64 = 100", "i64 = 1000"));
    assert_eq!(applied.live, names(&["answer"]));
    assert_eq!(live.ask("cc"), "4 2008");
}

#[test]
fn what_nothing_calls_is_said_to_be_unused() {
    let mut live = Live::start(ECHO);
    let applied = live.edit(&(ECHO.to_string() + "\nfn lonely() -> i64 { 1 }\n"));
    assert_eq!(applied.unused, names(&["lonely"]));
    assert_eq!(live.ask("a"), "1 <a>");
    assert_eq!(
        live.edit(&(ECHO.to_string() + "\nfn lonely() -> i64 { 1 }\n")),
        Applied::default()
    );
}

#[test]
fn a_lambda_that_was_handed_over_gets_new_code() {
    let text = r#"
fn each_line(mut work: impl FnMut(&str) -> String) uses io {
    while let Some(line) = read_line() {
        println!("{}", work(&line));
    }
}

fn main() {
    let prefix = "a".to_string();
    let count = 2;
    let sizes = [3, 4];
    let mut total = 0;
    each_line(|l| {
        total += 1;
        format!("{prefix}{count} {l} {total} {}", sizes[1])
    });
    println!("{total}");
}
"#;
    let mut live = Live::start(text);
    assert_eq!(live.ask("x"), "a2 x 1 4");
    // It uses the same variables, in another order.
    let later = text.replace(
        "format!(\"{prefix}{count} {l} {total} {}\", sizes[1])",
        "format!(\"{} {count}{prefix} [{l}] {total}\", sizes[0])",
    );
    let applied = live.edit(&later);
    assert_eq!(applied.inside, names(&["main"]));
    assert_eq!(applied.waiting, names(&["main"]));
    assert_eq!(live.ask("y"), "3 2a [y] 2");
    // With one more or one less it is another lambda, and the one before goes on.
    let other = later.replace("{count}{prefix}", "{prefix}");
    let applied = live.edit(&other);
    assert_eq!(applied.inside, names(&[]));
    assert_eq!(live.ask("z"), "3 2a [z] 3");
    let applied = live.edit(&text.replace("{prefix}{count}", "{prefix}-{count}"));
    assert_eq!(applied.inside, names(&["main"]));
    assert_eq!(live.ask("w"), "a-2 w 4 4");
    assert_eq!(live.end(), (names(&["4"]), Some(0)));
}

#[test]
fn a_change_in_what_gives_values_one_by_one_is_one_in_those_that_use_it() {
    let text = r#"
struct Steps { at: i64, by: i64 }

impl Iterator for Steps {
    type Item = i64;
    fn next(&mut self) -> Option<i64> { self.at += self.by; Some(self.at) }
}

fn some_of(by: i64) -> iter<i64> { Steps { at: 0, by }.take(3) }
fn all_of(by: i64) -> iter<i64> { some_of(by).map(|x| x + 1) }

fn answer(line: &str) -> String {
    let mut said = String::new();
    for x in all_of(line.len() as i64) { said += &format!("{x} "); }
    said
}

fn main() {
    let mut lines = 0;
    while let Some(line) = read_line() {
        lines += 1;
        println!("{}{lines}", answer(&line));
    }
}
"#;
    let mut live = Live::start(text);
    assert_eq!(live.ask("ab"), "3 5 7 1");
    let shorter = text.replace("take(3)", "take(2)");
    assert_eq!(live.edit(&shorter).live, names(&["answer"]));
    assert_eq!(live.ask("ab"), "3 5 2");
    let other = shorter.replace("self.at += self.by", "self.at += 10 * self.by");
    assert_eq!(live.edit(&other).live, names(&["Steps::next"]));
    assert_eq!(live.ask("ab"), "21 41 3");
}

#[test]
fn a_program_takes_hundreds_of_changes() {
    let mut live = Live::start(ECHO);
    for k in 1..=600 {
        let brackets = format!("{k}<{{line}}>");
        let main = if k % 3 == 0 { "{n} {}" } else { "{n}: {}" };
        live.edit(&ECHO.replace("<{line}>", &brackets).replace("{n} {}", main));
        let said = live.ask("x");
        assert!(said.ends_with(&format!(" {k}<x>")), "{k}: {said}");
        assert!(said.starts_with(&k.to_string()), "{k}: {said}");
    }
    assert_eq!(live.end(), (names(&["over after 600"]), Some(0)));
}

#[test]
fn modules_change_like_everything_else() {
    let main = "fn main() {\n    while let Some(line) = read_line() {\n        println!(\"{}\", words::count(&line));\n    }\n}\n";
    let words = "fn count(line: &str) -> i64 {\n    line.split(\" \").len()\n}\n";
    let files = |words: &str| {
        [
            ("main.gft", main.to_string()),
            ("words.gft", words.to_string()),
        ]
    };
    let mut live = Live::start_all(&files(words));
    assert_eq!(live.ask("a b c"), "3");
    let applied = live.edit_all(&files(
        &words.replace("line.split(\" \").len()", "10 * line.len()"),
    ));
    assert_eq!(applied.live, names(&["words::count"]));
    assert_eq!(live.ask("a b c"), "50");
}

#[test]
fn a_module_inside_of_a_file_changes_as_well() {
    let text = "mod words {\n    pub fn count(line: &str) -> usize { parts::of(line).len() }\n    pub mod parts {\n        pub fn of(line: &str) -> Vec<&str> { line.split(' ').collect() }\n    }\n}\nuse words::count;\nfn main() {\n    while let Some(line) = read_line() {\n        println!(\"{}\", count(&line));\n    }\n}\n";
    let mut live = Live::start(text);
    assert_eq!(live.ask("a b,c"), "2");
    let applied = live.edit(&text.replace("split(' ')", "split(',')"));
    assert_eq!(applied.live, names(&["words::parts::of"]));
    assert_eq!(live.ask("a b,c,d"), "3");
    let applied = live.edit(&text.replace(".len()", ".len() * 100"));
    assert_eq!(applied.live, names(&["words::count", "words::parts::of"]));
    assert_eq!(live.ask("a b c"), "300");
}

#[test]
fn a_mistake_in_new_code_is_reported_with_its_line() {
    let mut live = Live::start(ECHO);
    let later = ECHO.replace(
        "format!(\"<{line}>\")",
        "let v = [1, 2, 3];\n    let i = line.len();\n    v[i].to_string()",
    );
    live.edit(&later);
    assert_eq!(live.ask("a"), "1 2");
    let input = live.input.as_mut().expect("it is not over");
    writeln!(input, "abcdef").expect("it reads");
    let (said, code) = live.end();
    assert_eq!((said, code), (Vec::new(), Some(101)));
}

/// A function with variables of many kinds around a loop that starts like this.
fn with_loop(start: &str, label: &str) -> String {
    let program = r#"
use std::collections::{BTreeMap, HashMap, HashSet};

struct Report { share: f64, name: String, lines: Vec<String> }

fn work(a: i64, b: &str, c: Vec<i64>, d: f64, e: bool, f: &mut Vec<String>) -> Report uses io {
    let mut seen: HashMap<String, i64> = HashMap::new();
    let mut grid = [0; 4];
    let mut text = String::new();
    let pair = (1, "two".to_string());
    let add = |x: i64| x + a;
    let first = &c;
    let mut last = Some("none".to_string());
    let list: Vec<i64> = (10..40).collect();
    let words: Vec<String> = "a b c d e f g h i j k".split(' ').map(String::from).collect();
    let sizes: HashMap<i64, i64> = (0..20).map(|i| (i, i * i)).collect();
    let ordered: BTreeMap<i64, String> = (0..20).map(|i| (i, i.to_string())).collect();
    let picked: HashSet<i64> = (0..20).collect();
    let steps = (0..60).step_by(3);
    let mut total = 0;
    let mut other = String::new();
    START
        let Some(line) = read_line() else { break };
        total += 1;
        *seen.entry(line.clone()).or_insert(0) += 1;
        grid[(total % 4) as usize] += add(total);
        text.push_str(&line);
        let before = last.take();
        last = Some(line.clone());
        f.push(line);
        println!("LABEL {total} {} {text} {:?} {} {} {} {:?} {:?} {}", seen.len(), grid, pair.1, first.len(), add(1), before, last, f.len());
    }
    println!("{b} {e} {} {} {} {} {}", list.len(), words.len(), sizes.len(), ordered.len(), picked.len());
    other += &text;
    Report { share: d / total as f64, name: other, lines: words }
}

fn main() {
    let mut all = Vec::new();
    let r = work(5, "b", vec![1, 2, 3], 2.5, true, &mut all);
    println!("{} {} {} {}", r.share, r.name, r.lines.len(), all.join("+"));
    println!("{}", heap_live());
}
"#;
    program.replace("START", start).replace("LABEL", label)
}

#[test]
fn every_kind_of_loop_goes_on_in_new_code() {
    let starts = [
        "loop {",
        "while total < 100 {",
        "for i in 0..50 {\n        other += &i.to_string();",
        "for i in a..=a * 9 {\n        other += &i.to_string();",
        "for x in &list {\n        other += &x.to_string();",
        "for (i, x) in list.iter().enumerate() {\n        other += &(i as i64 * x).to_string();",
        "for w in words.clone() {\n        other += &w;",
        "for w in &words {\n        other += w;",
        "for c in \"một hai ba bốn năm\".chars() {\n        other.push(c);",
        "for b in \"one two three four\".bytes() {\n        other += &b.to_string();",
        "for (k, v) in &sizes {\n        other += &(k * v).to_string();",
        "for (k, v) in &ordered {\n        other += &format!(\"{k}{v}\");",
        "for k in picked.iter() {\n        other += &k.to_string();",
        "for k in steps {\n        other += &k.to_string();",
        "for k in list.iter().map(|x| x * 2) {\n        other += &k.to_string();",
    ];
    let wrong = in_parallel(&starts, |start| {
        let input = ["x", "yy", "x", "z", "w"];
        let (old, new) = (with_loop(start, "old"), with_loop(start, "new"));
        let mut calm = Live::start(&old);
        let told: Vec<String> = input.iter().map(|line| calm.ask(line)).collect();
        let (end, _) = calm.end();
        // The order of a map differs from run to run.
        let is_settled = !start.contains("sizes") && !start.contains("picked");
        let mut live = Live::start(&old);
        for (k, line) in input.iter().enumerate() {
            if k == 2 {
                let applied = live.edit(&new);
                if applied.live != ["work"] || !applied.kept.is_empty() {
                    return Some(format!("{start}: {applied:?}"));
                }
            }
            let said = live.ask(line);
            // The third round has begun before the edit.
            let want = match k > 2 {
                true => told[k].replacen("old", "new", 1),
                false => told[k].clone(),
            };
            if said != want {
                return Some(format!("{start}: round {k} says {said:?}, not {want:?}"));
            }
        }
        let (said, code) = live.end();
        let is_same = match is_settled {
            true => said == end,
            false => said.len() == end.len() && said.last() == end.last(),
        };
        (!is_same || code != Some(0)).then(|| format!("{start}: ends with {said:?}, not {end:?}"))
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The second program has the same variables around its loop as the first, but not the same
/// state of them. Then nothing goes over.
#[test]
fn a_loop_does_not_go_on_where_its_variables_would_be_in_another_state() {
    let around = |before: &str, body: &str| {
        format!(
            "fn main() {{\n    let mut kept: Vec<String> = Vec::new();\n    {before}\n    while let Some(line) = read_line() {{\n        {body}\n    }}\n    println!(\"{{}} {{}}\", kept.len(), heap_live());\n}}\n"
        )
    };
    let name = "let name = \"Ann\".to_string();";
    let cases = [
        (
            "moved away",
            around(&format!("{name}\n    kept.push(name);"), "println!(\"{line}\");"),
            around(&format!("{name}\n    kept.push(name.clone());"), "println!(\"{line} {name}\");"),
        ),
        (
            "moved away on one of two ways",
            around(&format!("{name}\n    if kept.is_empty() {{ kept.push(name); }}"), "println!(\"{line}\");"),
            around(&format!("{name}\n    if kept.is_empty() {{ kept.push(name.clone()); }}"), "println!(\"{line} {name}\");"),
        ),
        (
            "another name for something else",
            around("let a = vec![1]; let b = vec![1, 2]; let r = &a;", "println!(\"{line} {}\", r.len());"),
            around("let a = vec![1]; let b = vec![1, 2]; let r = &b;", "println!(\"{line} {} {} {}\", r.len(), a.len(), b.len());"),
        ),
        (
            "without a value",
            around("let x: i64;", "if line == \"set\" { x = 1; println!(\"{x}\"); break; }\n        println!(\"{line}\");"),
            around("let x: i64 = 7;", "println!(\"{line} {x}\");"),
        ),
    ];
    for (what, old, new) in cases {
        let mut calm = Live::start(&old);
        let told = ["a", "b", "c"].map(|line| calm.ask(line));
        let end = calm.end();
        let mut live = Live::start(&old);
        let first = live.ask("a");
        let applied = live.edit(&new);
        assert_eq!(applied.live, names(&[]), "{what}");
        assert_eq!(applied.waiting, names(&["main"]), "{what}");
        let said = [first, live.ask("b"), live.ask("c")];
        assert_eq!(said, told, "{what}");
        assert_eq!(live.end(), end, "{what}");
    }
}

// ---- the command ------------------------------------------------------------

#[test]
fn the_command_hands_over_every_change_of_the_files() {
    let folder = common::scratch_dir("hot-command");
    let file = folder.join("main.gft");
    let save = |text: &str| std::fs::write(&file, text).expect("a file");
    save(ECHO);
    let mut child = Command::new(env!("CARGO_BIN_EXE_graft"))
        .args(["run", "--hot", "--json"])
        .arg(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("graft runs");
    let mut input = child.stdin.take().expect("its input");
    let mut output = BufReader::new(child.stdout.take().expect("its output"));
    let mut events = BufReader::new(child.stderr.take().expect("its errors"));
    let mut ask = |line: &str| {
        writeln!(input, "{line}").expect("it reads");
        let mut said = String::new();
        output.read_line(&mut said).expect("an answer");
        said.trim_end().to_string()
    };
    let mut event = || {
        let mut said = String::new();
        events.read_line(&mut said).expect("an event");
        said
    };
    assert_eq!(ask("a"), "1 <a>");
    save(&ECHO.replace("<{line}>", "({line})"));
    let said = event();
    assert!(
        said.starts_with("{\"hot\":\"applied\",\"live\":[\"answer\"]"),
        "{said}"
    );
    assert_eq!(ask("b"), "2 (b)");
    save(
        &ECHO
            .replace("format!(\"<{line}>\")", "line.len(")
            .to_string(),
    );
    let said = event();
    assert!(
        said.starts_with("{\"hot\":\"errors\",\"diagnostics\":[{\"code\":"),
        "{said}"
    );
    assert_eq!(ask("c"), "3 (c)");
    save(&ECHO.replace("<{line}>", "[{line}]"));
    assert!(event().contains("\"live\":[\"answer\"]"));
    assert_eq!(ask("d"), "4 [d]");
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&folder);
}

// ---- every loop, handed over ------------------------------------------------

/// What a program prints when all its loops go on in other code after their first round.
fn said_when_handed_over(project: &Project, input: &str) -> Result<String, String> {
    let sigs = check::signatures(&project.items);
    let mut image = Image::new(project, &sigs)?;
    image.replace(project, &sigs, Takes::Loops)?;
    let streams = [Stdio::piped(), Stdio::piped(), Stdio::piped()];
    let mut child = image.start(&[], streams)?;
    let given = input.to_string();
    let to = child.stdin.take();
    let writer = std::thread::spawn(move || {
        // A program need not read all of it.
        let _ = to.map(|mut to| to.write_all(given.as_bytes()));
    });
    let mut errors = child.stderr.take().expect("its errors");
    let errors = std::thread::spawn(move || {
        let mut said = String::new();
        let _ = errors.read_to_string(&mut said);
        said
    });
    let mut out = Vec::new();
    let mut output = child.stdout.take().expect("its output");
    output.read_to_end(&mut out).map_err(|e| e.to_string())?;
    let code = wait(&mut child);
    let _ = writer.join();
    let errors = errors.join().unwrap_or_default();
    let said = String::from_utf8_lossy(&out).replace("\r\n", "\n");
    match code {
        Some(0) => Ok(said),
        code => Ok(format!("{said}{errors}exit code {code:?}\n")),
    }
}

fn in_parallel<T: Sync>(cases: &[T], check: impl Fn(&T) -> Option<String> + Sync) -> Vec<String> {
    const THREADS: usize = 6;
    let part = cases.len().div_ceil(THREADS).max(1);
    let check = &check;
    std::thread::scope(|s| {
        let parts: Vec<_> = cases
            .chunks(part)
            .map(|all| {
                let work = move || all.iter().filter_map(check).collect::<Vec<String>>();
                let thread = std::thread::Builder::new().stack_size(64 << 20);
                thread.spawn_scoped(s, work).expect("a thread")
            })
            .collect();
        let found = parts.into_iter().map(|p| p.join().expect("a thread ends"));
        found.flatten().collect()
    })
}

fn first_difference(got: &str, want: &str) -> String {
    let mut lines = got.lines().zip(want.lines()).enumerate();
    match lines.find(|(_, (g, w))| g != w) {
        Some((i, (g, w))) => format!("line {}: got {g:?}, want {w:?}", i + 1),
        None => format!(
            "{} lines instead of {}",
            got.lines().count(),
            want.lines().count()
        ),
    }
}

fn rust_programs() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rust");
    let all = std::fs::read_dir(folder).expect("the folder is there");
    let all = all.filter_map(|e| Some(e.ok()?.path()));
    all.filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .collect()
}

#[test]
fn loops_of_whole_programs_can_be_handed_over() {
    let scratch = common::scratch_dir("hot-programs");
    let programs = rust_programs();
    let wrong = in_parallel(&programs, |program| {
        let name = program.file_stem()?.to_string_lossy().to_string();
        let copy = scratch.join(format!("{name}.gft"));
        std::fs::copy(program, &copy).expect("the program is there");
        // The file gets what is plain written down, which this test has to do without.
        let fixed = Command::new(env!("CARGO_BIN_EXE_graft"))
            .args(["check", "--fix"])
            .arg(&copy)
            .output()
            .expect("graft runs");
        assert!(fixed.status.success(), "{name} is right");
        let text = std::fs::read_to_string(&copy).expect("it is there");
        let want = std::fs::read_to_string(program.with_extension("out")).expect("its output");
        let input = std::fs::read_to_string(program.with_extension("in")).unwrap_or_default();
        let got = project_of(&[("main.gft", text)]).and_then(|p| said_when_handed_over(&p, &input));
        match got {
            Ok(got) if got.trim_end() == want.trim_end() => None,
            Ok(got) => Some(format!("{name}: {}", first_difference(&got, &want))),
            Err(why) => Some(format!("{name}: {why}")),
        }
    });
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn loops_of_random_programs_can_be_handed_over() {
    let scratch = common::scratch_dir("hot-random");
    let first: u64 = std::env::var("GRAFT_FUZZ_SEED").map_or(1, |s| s.parse().expect("a seed"));
    let count: u64 = std::env::var("GRAFT_FUZZ_CASES").map_or(60, |s| s.parse().expect("a number"));
    let seeds: Vec<u64> = (first..first + count).collect();
    let wrong = in_parallel(&seeds, |seed| {
        let text = random_program::program(*seed);
        let project = match project_of(&[("main.gft", text.clone())]) {
            Ok(project) => project,
            Err(why) => return Some(format!("seed {seed}: {why}")),
        };
        let folder = scratch.join(seed.to_string());
        std::fs::create_dir_all(&folder).expect("a folder");
        let file = folder.join("main.gft");
        std::fs::write(&file, &text).expect("a file");
        let done = Command::new(env!("CARGO_BIN_EXE_graft"))
            .arg("run")
            .arg("main.gft")
            .current_dir(&folder)
            .stdin(Stdio::null())
            .output()
            .expect("graft runs");
        let mut want = String::from_utf8_lossy(&done.stdout).replace("\r\n", "\n");
        if !done.status.success() {
            want += &String::from_utf8_lossy(&done.stderr);
            want += &format!("exit code {:?}\n", done.status.code());
        }
        match said_when_handed_over(&project, "") {
            Ok(got) if got.lines().eq(want.lines()) => None,
            Ok(got) => Some(format!("seed {seed}: {}", first_difference(&got, &want))),
            Err(why) => Some(format!("seed {seed}: {why}")),
        }
    });
    let _ = std::fs::remove_dir_all(&scratch);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const WORKERS: &str = r#"
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

fn step(n: i64) -> i64 {
    n + 1
}

fn work(id: i64, jobs: mpsc::Receiver<i64>, sum: Arc<Mutex<i64>>, done: mpsc::Sender<i64>) uses io {
    for job in jobs {
        let part = step(job) * 1;
        *sum.lock().unwrap() += part;
        done.send(id).unwrap();
    }
}

fn main() {
    let sum = Arc::new(Mutex::new(0));
    let (done, all_done) = mpsc::channel();
    let mut to = Vec::new();
    let mut threads = Vec::new();
    for id in 0..4 {
        let (send, jobs) = mpsc::channel();
        let (sum, done) = (sum.clone(), done.clone());
        to.push(send);
        threads.push(thread::spawn(move || work(id, jobs, sum, done)));
    }
    while let Some(line) = read_line() {
        let n: i64 = line.trim().parse().unwrap();
        *sum.lock().unwrap() = 0;
        for i in 0..100 {
            to[i % 4].send(n).unwrap();
        }
        for _ in 0..100 {
            all_done.recv().unwrap();
        }
        println!("sum {}", sum.lock().unwrap());
    }
    drop(to);
    for t in threads {
        t.join().unwrap();
    }
    println!("over");
}
"#;

#[test]
fn threads_that_run_get_other_functions_too() {
    let mut live = Live::start(WORKERS);
    assert_eq!(live.ask("1"), "sum 200");
    // What the loops of the threads call is another function from the next round on.
    let applied = live.edit(&WORKERS.replace("n + 1", "n + 2"));
    assert_eq!(applied.live, names(&["step"]));
    assert_eq!(live.ask("1"), "sum 300");
    // Many versions, while the threads wait or are at work.
    for k in 0..30 {
        let later = WORKERS.replace("n + 1", &format!("n + {k}"));
        live.edit(&later);
        assert_eq!(live.ask("1"), format!("sum {}", 100 * (1 + k)));
    }
    // A loop of a thread that was at work before: it goes on in one code or the other.
    let later = WORKERS.replace("step(job) * 1", "step(job) * 2");
    live.edit(&later);
    for _ in 0..20 {
        let said = live.ask("1");
        let sum: i64 = said["sum ".len()..].parse().expect("a number");
        assert!((200..=400).contains(&sum), "{said}");
    }
    assert_eq!(live.end(), (names(&["over"]), Some(0)));
}

/// A thread whose work is a lambda with all that it needs in its block.
const TOOK_ALONG: &str = r#"
use std::sync::mpsc;
use std::thread;

fn main() {
    let (send, jobs) = mpsc::channel::<i64>();
    let (done, results) = mpsc::channel();
    let names = vec!["a".to_string(), "b".to_string()];
    let by = 3;
    let worker = thread::spawn(move || {
        for job in jobs {
            let name = &names[job as usize % names.len()];
            done.send(format!("{name} {}", job * by)).unwrap();
        }
    });
    while let Some(line) = read_line() {
        let n: i64 = line.trim().parse().unwrap();
        send.send(n).unwrap();
        println!("{}", results.recv().unwrap());
    }
    drop(send);
    worker.join().unwrap();
    println!("over");
}
"#;

#[test]
fn what_a_thread_took_along_stays_with_the_code_that_knows_it() {
    let mut live = Live::start(TOOK_ALONG);
    assert_eq!(live.ask("1"), "b 3");
    // The names lie in another order in the block of the new code.
    let other = TOOK_ALONG
        .replace(
            "let name = &names[job as usize % names.len()];",
            "let more = job * by;",
        )
        .replace("{name} {}\", job * by", "{} {}\", more, names[0]");
    live.edit(&other);
    for _ in 0..5 {
        let said = live.ask("1");
        assert!(said == "b 3" || said == "3 a", "{said}");
    }
    assert_eq!(live.end(), (names(&["over"]), Some(0)));
}

const COUNTS: &str = r#"
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

static ASKED: AtomicI64 = AtomicI64::new(0);
static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn answer(line: &str) -> String uses io {
    LINES.lock().unwrap().push(line.to_string());
    format!("{} {}", ASKED.fetch_add(1, Ordering::SeqCst), LINES.lock().unwrap().len())
}

fn main() {
    while let Some(line) = read_line() {
        println!("{}", answer(line.trim()));
    }
}
"#;

#[test]
fn what_is_static_keeps_its_value_when_the_code_changes() {
    let mut live = Live::start(COUNTS);
    assert_eq!(live.ask("a"), "0 1");
    assert_eq!(live.ask("b"), "1 2");
    let other = COUNTS.replace("{} {}", "{} of {}");
    live.edit(&other);
    assert_eq!(live.ask("c"), "2 of 3");
    // Another one before the others starts with its own value.
    let more = other
        .replace(
            "static ASKED",
            "static ALSO: Mutex<i64> = Mutex::new(40);\nstatic ASKED",
        )
        .replace(
            "    format!(",
            "    *ALSO.lock().unwrap() += 1;\n    format!(",
        )
        .replace("LINES.lock().unwrap().len())", "ALSO.lock().unwrap())");
    live.edit(&more);
    assert_eq!(live.ask("d"), "3 of 41");
    assert_eq!(live.ask("e"), "4 of 42");
    // One of another type is another one.
    let changed = more
        .replace(
            "Mutex<i64> = Mutex::new(40)",
            "Mutex<f64> = Mutex::new(0.5)",
        )
        .replace("+= 1;", "+= 1.0;");
    live.edit(&changed);
    assert_eq!(live.ask("f"), "5 of 1.5");
    // Going back to the code from before finds the values from before.
    live.edit(COUNTS);
    assert_eq!(live.ask("g"), "6 7");
}

#[test]
fn a_running_program_does_not_change_whether_it_has_threads() {
    let with_threads = ECHO.replace("-> String {", "-> String uses io {").replace(
        "format!(\"<{line}>\")",
        "let line = line.to_string();\n    let t = std::thread::spawn(move || format!(\"[{line}]\"));\n    t.join().unwrap()",
    );
    for (before, after, said) in [
        (ECHO, with_threads.as_str(), "starts threads now"),
        (&with_threads, ECHO, "no threads any more"),
    ] {
        let mut live = Live::start(before);
        let first = live.ask("a");
        let project = project_of(&[("main.gft", after.to_string())]).expect("a right program");
        let sigs = check::signatures(&project.items);
        let refused = live.image.replace(&project, &sigs, Takes::Changes);
        let why = refused.expect_err("it cannot take this");
        assert!(
            why.contains(said) && why.contains("start it again"),
            "{why}"
        );
        // It goes on as it was.
        assert_eq!(live.ask("a"), first.replace('1', "2"));
        assert_eq!(live.end(), (names(&["over after 2"]), Some(0)));
    }
}
