//! Programs with threads. `tests/rust.rs` compares some written as Rust with what `rustc`
//! makes of them; here they run on Linux too, and this looks at what a program may not do, at
//! memory that is not given back, and for races.

mod common;

use std::path::Path;
use std::process::Command;

use common::{compile_for, compile_release_for, linux, run_everywhere, Ran};
use graft::link::Os;

/// Programs that print the same however the threads take turns.
fn programs() -> Vec<std::path::PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/rust");
    let mut all: Vec<_> = std::fs::read_dir(folder)
        .expect("the folder is there")
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("threads_") && name.ends_with(".rs")
        })
        .collect();
    all.sort();
    all
}

#[test]
fn rust_programs_with_threads_run_on_linux() {
    if !linux::available() {
        return;
    }
    let scratch = common::scratch_dir("threads-linux");
    let mut jobs = Vec::new();
    let mut wanted = Vec::new();
    for program in programs() {
        for how in [&[][..], &["--release"]] {
            let source = scratch.join("program.gft");
            std::fs::copy(&program, &source).expect("the program is there");
            let exe = scratch.join("program.elf");
            let built = Command::new(env!("CARGO_BIN_EXE_graft"))
                .args(["build", "--fix", "--target", "linux"])
                .args(how)
                .arg(&source)
                .arg("-o")
                .arg(&exe)
                .output()
                .expect("the compiler runs");
            assert!(built.status.success(), "{}: {built:?}", program.display());
            jobs.push(linux::Job {
                image: std::fs::read(&exe).expect("an executable"),
                stdin: String::new(),
            });
            let want = std::fs::read_to_string(program.with_extension("out"));
            wanted.push((program.clone(), want.expect("what it prints")));
        }
    }
    let ran = linux::run_jobs(&jobs, None);
    let _ = std::fs::remove_dir_all(&scratch);
    for (ran, (program, want)) in ran.iter().zip(&wanted) {
        let want = want.replace("\r\n", "\n");
        let name = program.display();
        assert_eq!(ran.out.trim_end(), want.trim_end(), "{name}: {}", ran.err);
        assert_eq!(ran.code, 0, "{name}");
    }
}

/// What the program prints on both systems, built both ways.
fn says(tag: &str, src: &str) -> String {
    let all = run_everywhere(tag, src, "");
    for ran in &all {
        assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
        assert_eq!(ran.out, all[0].out);
    }
    all[0].out.clone()
}

fn errors(body: &str) -> Vec<(String, String)> {
    let src = format!("fn main() {{\n{body}\n}}\n");
    let project = common::project_from(&src).unwrap_or_else(|d| panic!("{}", d.to_human()));
    graft::check::check_project(&project)
        .into_iter()
        .map(|d| (d.code, d.message))
        .collect()
}

fn refused(body: &str, code: &str, says: &str) {
    let found = errors(body);
    let fits = |(c, m): &(String, String)| c == code && m.contains(says);
    assert!(found.iter().any(fits), "{body}\n{found:?}");
}

#[test]
fn everything_that_threads_share_is_given_back() {
    let src = "use std::sync::{mpsc, Arc, Barrier, Condvar, Mutex, RwLock};
use std::sync::atomic::{AtomicI64, Ordering};
use std::thread;

struct Shared { names: Mutex<Vec<String>>, count: AtomicI64, seen: RwLock<Vec<i64>> }

fn round(n: i64) uses io {
    let shared = Arc::new(Shared {
        names: Mutex::new(vec![]), count: AtomicI64::new(0), seen: RwLock::new(vec![]),
    });
    let (tx, rx) = mpsc::channel();
    let barrier = Arc::new(Barrier::new(3));
    let mut handles = vec![];
    for id in 0..3 {
        let (shared, tx, barrier) = (shared.clone(), tx.clone(), barrier.clone());
        handles.push(thread::spawn(move || {
            shared.names.lock().unwrap().push(format!(\"thread {id}\"));
            shared.count.fetch_add(id, Ordering::SeqCst);
            barrier.wait();
            shared.seen.write().unwrap().push(shared.names.lock().unwrap().len() as i64);
            // The receiver can be gone before the thread that is never asked is done.
            for k in 0..n { if tx.send(vec![format!(\"{id} {k}\")]).is_err() { break; } }
            vec![id; 10]
        }));
    }
    drop(tx);
    let first = rx.recv().unwrap();
    // The other values are still in the channel, and one thread is never asked.
    drop(first);
    drop(rx.recv());
    let weak = Arc::downgrade(&shared);
    for h in handles.drain(..2) { drop(h.join().unwrap()); }
    drop(handles);
    let never: Box<dyn FnOnce() -> usize + Send> = { let s = shared.clone(); Box::new(move || s.names.lock().unwrap().len()) };
    drop(never);
    let pair = (Mutex::new(vec![1, 2]), Condvar::new());
    pair.1.notify_all();
    thread::scope(|s| { let own = vec![n]; s.spawn(move || own.len()); });
    let sums = (0..20).par_map(|i| vec![i; 3]);
    assert(sums.len() == 20 && weak.upgrade().is_some());
}

fn main() {
    let before = heap_live();
    for n in 1..6 { round(n * 20); }
    // A thread that nobody waited for may still be at its end.
    let mut tries = 0;
    while heap_live() != before && tries < 1000 { sleep_ms(1); tries += 1; }
    print(heap_live() - before);
}
";
    assert_eq!(says("threads-leak", src), "0\n");
}

/// A lock taken from a mutex without a name keeps what is in it until the lock goes, although
/// the mutex itself is gone by then.
#[test]
fn what_a_lock_holds_outlives_a_mutex_without_a_name() {
    let src = "use std::sync::Mutex;

struct Noisy(i64);

impl Drop for Noisy {
    fn drop(&mut self) uses io { println!(\"drop {}\", self.0); }
}

fn main() {
    let before = heap_live();
    {
        let held = Mutex::new(Noisy(5)).lock().unwrap();
        println!(\"held {}\", held.0);
    }
    println!(\"{}\", heap_live() - before);
}
";
    assert_eq!(says("held-lock", src), "held 5\ndrop 5\n0\n");
}

#[test]
fn a_mistake_in_a_thread_ends_the_program_with_its_place() {
    let src = "fn at(v: &vec<i64>, i: i64) -> i64 { v[i] }
fn main() {
    print(\"before\");
    let v = [1, 2];
    let h = thread::spawn(|| at(v, 5));
    print(h.join().unwrap());
}
";
    for ran in run_everywhere("threads-mistake", src, "") {
        assert_eq!((ran.out.as_str(), ran.code), ("before\n", 101));
        let said = "error: index 5 is out of range for length 2\n  at test.gft:1 in at\n";
        assert_eq!(ran.err, said);
    }
}

#[test]
fn a_thread_without_any_stack_left_says_so() {
    let src = "fn deep(n: i64) -> i64 { if n == 0 { 0 } else { 1 + deep(n + 1) } }
fn main() {
    let h = thread::spawn(|| deep(1));
    print(h.join().unwrap());
}
";
    for ran in run_everywhere("threads-stack", src, "") {
        assert_eq!(ran.code, 101, "{ran:?}");
        assert!(ran.err.contains("the stack is full"), "{ran:?}");
    }
}

#[test]
fn main_ends_the_program_whatever_the_threads_do() {
    let src = "fn main() {
    thread::spawn(|| { loop { sleep_ms(1000); } });
    print(\"done\");
}
";
    assert_eq!(says("threads-end", src), "done\n");
}

#[test]
fn lines_of_several_threads_are_not_mixed() {
    let src = "fn main() {
    thread::scope(|s| {
        for id in 0..8 {
            s.spawn(|| {
                let long = \"x\".repeat(id * 20);
                for k in 0..300 { let list = [id, k, id * k]; print(\"{id} {list} {long} end\"); }
            });
        }
    });
}
";
    for ran in run_everywhere("threads-lines", src, "") {
        assert_eq!(ran.code, 0, "{}", ran.err);
        let mut lines: Vec<&str> = ran.out.lines().collect();
        assert_eq!(lines.len(), 2400);
        lines.sort_unstable();
        let mut want: Vec<String> = (0..8)
            .flat_map(|id| (0..300).map(move |k| (id, k)))
            .map(|(id, k)| format!("{id} [{id}, {k}, {}] {} end", id * k, "x".repeat(id * 20)))
            .collect();
        want.sort_unstable();
        assert_eq!(lines, want);
    }
}

#[test]
fn a_thread_takes_along_what_it_uses() {
    let gone = "let v = [1]; let h = thread::spawn(|| v.len()); print(v.len(), h.join().unwrap());";
    refused(gone, "E0602", "`v` was moved away before this");
    let twice = "let v = [1]; for _ in 0..2 { thread::spawn(|| v.len()); }";
    refused(twice, "E0605", "the next round of the loop needs it again");
    let held = "let m = Mutex::new(1); let g = m.lock().unwrap(); thread::spawn(|| print(g));";
    refused(held, "E0408", "stays in the thread that made it");
    let other = "let k = 1; let f = |x| x + k; let h = thread::spawn(|| f(1)); h.join().unwrap();";
    refused(other, "E0408", "cannot go to a thread");
    let src = "fn show(v: &vec<i64>) uses io { thread::spawn(|| print(v)); }\nfn main() {}\n";
    let project = common::project_from(src).expect("it parses");
    let found = graft::check::check_project(&project);
    assert!(
        found[0].message.contains("only lent to this function"),
        "{}",
        found[0].message
    );
}

#[test]
fn threads_of_a_scope_do_not_get_into_each_others_way() {
    let changes =
        "let mut n = 0; thread::scope(|s| { s.spawn(|| { n += 1; }); s.spawn(|| { n += 1; }); });";
    refused(changes, "E0404", "this thread changes `n`");
    let looks = "let mut v = [1]; thread::scope(|s| { s.spawn(|| print(v)); v.push(2); });";
    refused(looks, "E0404", "this thread looks at `v`");
    let rounds =
        "let mut n = 0; thread::scope(|s| { for _ in 0..3 { s.spawn(|| { n += 1; }); } });";
    refused(
        rounds,
        "E0404",
        "each of the threads that start here changes `n`",
    );
    let many = "let mut n = 0; print([1, 2].par_map(|x| { n += x; x }));";
    refused(many, "E0404", "runs for many elements at the same time");
    // Different parts, or one after the other, are fine.
    let fine = "let mut a = [1, 2]; let mut p = (0, [3]); thread::scope(|s| { s.spawn(|| a.push(3)); s.spawn(|| { p.0 += 1; }); s.spawn(|| p.1.push(4)); }); a.push(5); p.0 += 1; print(a, p);";
    assert_eq!(errors(fine), []);
}

#[test]
fn what_is_shared_or_has_one_owner_is_treated_so() {
    refused(
        "let a = Arc::new([1]); a.push(2);",
        "E0406",
        "can only be looked at",
    );
    refused(
        "let l = RwLock::new(1); let mut r = l.read().unwrap(); *r += 1;",
        "E0406",
        "can only be looked at",
    );
    refused(
        "let m = Mutex::new(1); let n = m.clone(); print(n);",
        "E0201",
        "there is no copy of a `mutex<i64>`",
    );
    refused("let (tx, rx) = mpsc::channel(); tx.send(1).unwrap(); let r = rx.clone(); print(r.recv().unwrap());", "E0201", "no copy of a `receiver<i64>`");
    refused(
        "let mut n = 0; let mut f = move || { n += 1; n }; print(f(), n);",
        "E0408",
        "would change a copy of `n`",
    );
}

/// What a value of a `dyn` holds is only known while the program runs.
#[test]
fn a_value_of_a_trait_keeps_the_rules_of_what_is_in_it() {
    let declared = r#"
trait Named { fn name(&self) -> string; }
struct Held { by: guard<i64> }
fn Held::name(h: &Held) -> string { "held {h.by}" }
struct Own { lock: mutex<i64> }
fn Own::name(o: &Own) -> string { "own {*o.lock.lock().unwrap()}" }
"#;
    let src = format!("{declared}fn main() {{\nlet m = mutex::new(1); let all: vec<dyn Named> = [Held {{ by: m.lock().unwrap() }}]; print(all[0].name());\n}}\n");
    let project = common::project_from(&src).unwrap_or_else(|d| panic!("{}", d.to_human()));
    let found = graft::check::check_project(&project);
    let fits = |d: &graft::diag::Diagnostic| {
        d.code == "E0408" && d.message.contains("stays in the thread that made it")
    };
    assert!(found.iter().any(fits), "{found:?}");
    let src = format!("{declared}fn main() {{\nlet all: vec<dyn Named> = [Own {{ lock: mutex::new(1) }}];\nprint(all[0].name());\nlet more = clone(all);\nprint(len(more));\n}}\n");
    for ran in run_everywhere("threads-dyn", &src, "") {
        assert_eq!(
            (ran.out.as_str(), ran.code),
            ("own 1\n", 101),
            "{}",
            ran.err
        );
        assert!(
            ran.err.contains("there is no copy of this value"),
            "{}",
            ran.err
        );
    }
}

/// Every thread takes connections from the same listener, and some of the clients are quicker
/// than others.
#[test]
fn several_threads_answer_the_clients_of_one_listener() {
    let src = r#"
fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let hits = arc::new(atomic::new(0));
    for _ in 0..3 {
        let own = listener.try_clone().unwrap();
        let hits = hits.clone();
        thread::spawn(|| serve_on(own, |request| {
            hits.fetch_add(1);
            text("{request.path} {len(request.body)}")
        }));
    }
    let clients = (0..8).map(|i| {
        let url = "http://{address}/{i}";
        thread::spawn(|| {
            let mut good = 0;
            for k in 0..10 {
                let answer = http_post(url, "x".repeat(k * i * 100)).unwrap();
                if answer.body == "/{i} {k * i * 100}" { good += 1; }
            }
            good
        })
    });
    print(clients.map(|c| c.join().unwrap()).sum(), hits.load());
}
"#;
    assert_eq!(says("threads-serve", src), "80 80\n");
}

/// Blocks go from thread to thread and are freed by others than took them, while threads
/// begin and end. `size` and `rounds` say how much.
fn stress(threads: usize, rounds: usize) -> String {
    format!(
        "struct Item {{ name: string, parts: vec<vec<i64>>, large: vec<i64> }}
fn make(seed: i64, k: i64) -> Item {{
    let large = if k % 50 == 0 {{ [seed; 12000 + k] }} else {{ [] }};
    Item {{ name: \"item {{seed}} {{k}}\", parts: (0..k % 5).map(|i| [seed * k + i; (k * 7 + i) % 40]), large }}
}}
fn weigh(x: &Item) -> i64 {{
    x.name.len() + x.parts.map(|p| p.sum()).sum() + x.large.sum() + x.large.len()
}}
fn main() {{
    let before = heap_live();
    let mut sum = 0;
    for round in 0..{rounds} {{
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(new_map()));
        let mut handles = [];
        for id in 0..{threads} {{
            let (tx, shared) = (tx.clone(), shared.clone());
            handles.push(thread::spawn(|| {{
                let mut kept = [];
                for k in 0..200 {{
                    let item = make(id + round, k);
                    if k % 3 == 0 {{ tx.send(item).unwrap(); }}
                    else if k % 7 == 0 {{ shared.lock().unwrap().insert(id * 1000 + k, item.name); }}
                    else {{ kept.push(item); if kept.len() > 20 {{ kept.remove(k % 20); }} }}
                }}
                kept
            }}));
        }}
        drop(tx);
        for item in rx {{ sum += weigh(item); }}
        for h in handles {{ for item in h.join().unwrap() {{ sum += weigh(item); }} }}
        for (key, name) in shared.lock().unwrap().entries().sorted() {{ sum = sum * 31 + key + name.len(); }}
    }}
    print(sum);
    print(heap_live() - before);
}}
"
    )
}

/// The same program many times, with more threads than there are processors.
/// `GRAFT_STRESS` says how often.
#[test]
fn blocks_go_from_thread_to_thread() {
    let times = common::setting("GRAFT_STRESS", 3) as usize;
    let src = stress(40, 6);
    let mut said: Option<String> = None;
    let mut same = |ran: &Ran| {
        assert_eq!((ran.code, ran.err.as_str()), (0, ""), "{}", ran.out);
        let first = said.get_or_insert_with(|| ran.out.clone());
        assert_eq!(&ran.out, first);
        assert!(ran.out.ends_with("\n0\n"), "{}", ran.out);
    };
    for _ in 0..times {
        run_everywhere("threads-stress", &src, "")
            .iter()
            .for_each(&mut same);
    }
}

#[test]
fn a_program_without_threads_has_nothing_of_them() {
    let src = "fn main() { let mut v = [1, 2]; v.push(random(3)); print(v.len(), \"text\"); }\n";
    for os in [Os::Windows, Os::Linux] {
        for image in [compile_for(os, src), compile_release_for(os, src)] {
            let image = image.expect("it compiles");
            let names = ["CreateThread", "WaitOnAddress", "TlsAlloc"];
            let has = |name: &str| image.windows(name.len()).any(|w| w == name.as_bytes());
            assert!(!names.iter().any(|n| has(n)));
            // What finds the state of a thread: `mov rax, gs:[..]` and `mov rax, fs:[..]`.
            for register in [0x65, 0x64] {
                let load = [register, 0x48, 0x8B, 0x04, 0x25];
                assert!(!image.windows(load.len()).any(|w| w == load));
            }
        }
    }
}

#[test]
fn a_loop_that_only_waits_sees_what_other_threads_do() {
    // Nothing in these loops calls, stores or prints.
    let src = "use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::thread;
use std::time::Duration;

static STOP: AtomicBool = AtomicBool::new(false);
static ROUND: AtomicI64 = AtomicI64::new(0);
static NAME: OnceLock<String> = OnceLock::new();

fn is_stopped() -> bool { STOP.load(Ordering::Acquire) }

fn later(f: impl FnOnce() + Send + 'static) -> thread::JoinHandle<()> {
    thread::spawn(move || { thread::sleep(Duration::from_millis(5)); f(); })
}

fn main() {
    let a = later(|| STOP.store(true, Ordering::Release));
    while !STOP.load(Ordering::Acquire) {}
    let _ = a.join();
    STOP.store(false, Ordering::Release);
    let a = later(|| STOP.store(true, Ordering::Release));
    while !is_stopped() {}
    let _ = a.join();
    let a = later(|| { for _ in 0..3 { ROUND.fetch_add(1, Ordering::SeqCst); } });
    while ROUND.load(Ordering::SeqCst) < 3 {}
    let _ = a.join();
    let a = later(|| { let _ = NAME.set(String::from(\"named\")); });
    while NAME.get().is_none() {}
    println!(\"{}\", NAME.get().unwrap());
    let _ = a.join();
    let many = Arc::new(vec![1, 2, 3]);
    let other = many.clone();
    let a = later(move || drop(other));
    while Arc::strong_count(&many) > 1 {}
    let _ = a.join();
    let a = later(|| {});
    while !a.is_finished() {}
    let _ = a.join();
    let lock = Arc::new(RwLock::new(0));
    let (own, held) = (lock.clone(), Arc::new(AtomicBool::new(false)));
    let has = held.clone();
    let a = thread::spawn(move || {
        let mut w = own.write().unwrap();
        has.store(true, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(5));
        *w = 7;
    });
    while !held.load(Ordering::SeqCst) {}
    while lock.try_read().is_err() {}
    println!(\"{}\", *lock.read().unwrap());
    let _ = a.join();
    // What was written before the flag is there when the flag is.
    let cell = Arc::new((Mutex::new(vec![0; 4]), AtomicI64::new(0)));
    for n in 1..200 {
        let other = cell.clone();
        let a = thread::spawn(move || {
            for x in other.0.lock().unwrap().iter_mut() { *x = n; }
            other.1.store(n, Ordering::Release);
        });
        while cell.1.load(Ordering::Acquire) != n {}
        assert_eq!(*cell.0.lock().unwrap(), vec![n; 4]);
        let _ = a.join();
    }
    println!(\"done\");
}
";
    let fixed = |release: bool, os: Os| {
        let scratch = common::scratch_dir(&format!("threads-wait-{release}-{os:?}"));
        let (source, exe) = (scratch.join("w.gft"), scratch.join("w.exe"));
        std::fs::write(&source, src).expect("write the program");
        let mut built = Command::new(env!("CARGO_BIN_EXE_graft"));
        built.args(["build", "--fix", "--target"]);
        built.arg(if os == Os::Linux { "linux" } else { "windows" });
        built.args(release.then_some("--release"));
        let built = built.arg(&source).arg("-o").arg(&exe).output();
        let built = built.expect("the compiler runs");
        assert!(built.status.success(), "{built:?}");
        let image = std::fs::read(&exe).expect("an executable");
        let _ = std::fs::remove_dir_all(&scratch);
        image
    };
    for release in [false, true] {
        let mut ran = Vec::new();
        if cfg!(windows) {
            let scratch = common::scratch_dir(&format!("threads-wait-run-{release}"));
            let exe = scratch.join("w.exe");
            std::fs::write(&exe, fixed(release, Os::Windows)).expect("write the program");
            ran.push(common::run_exe(&exe, &graft::runner::Input::default()));
            let _ = std::fs::remove_dir_all(&scratch);
        }
        if linux::available() {
            let image = fixed(release, Os::Linux);
            let stdin = String::new();
            ran.extend(linux::run_jobs(&[linux::Job { image, stdin }], None));
        }
        for ran in ran {
            assert_eq!(
                (ran.out.as_str(), ran.code),
                ("named\n7\ndone\n", 0),
                "{}",
                ran.err
            );
        }
    }
}
