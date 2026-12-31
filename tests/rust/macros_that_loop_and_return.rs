macro_rules! state { ($name:ident; $($s:ident => [$($e:ident -> $t:ident),*]),+ $(,)?) => {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)] enum $name { $($s),+ }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)] enum Event { Start, Stop, Fail }
    impl $name { fn on(self, e: Event) -> Option<$name> { match self { $($name::$s => { $(if e == Event::$e { return Some($name::$t); })* None })+ } } }
} }
state!(State; Idle => [Start -> Running], Running => [Stop -> Idle, Fail -> Broken], Broken => []);
macro_rules! retry { ($n:expr, $b:block) => {{ let mut tries = 0; loop { tries += 1; let r: Result<i32, String> = $b; match r { Ok(v) => break Ok(v), Err(e) if tries >= $n => break Err(format!("{e} after {tries}")), Err(_) => continue } } }}; }
macro_rules! memo { ($cache:expr, $key:expr, $calc:expr) => {{ let key = $key; if let Some(v) = $cache.get(&key) { *v } else { let v = $calc; $cache.insert(key, v); v } }}; }
fn fib(n: u64, cache: &mut std::collections::HashMap<u64, u64>) -> u64 { if n < 2 { return n; } memo!(cache, n, fib(n - 1, cache) + fib(n - 2, cache)) }
fn main() {
    let mut s = State::Idle;
    for e in [Event::Start, Event::Fail, Event::Start] { match s.on(e) { Some(n) => { println!("{:?} -> {:?}", s, n); s = n; } None => println!("{:?} stays", s) } }
    let mut tries = 10; let r = retry!(3, { tries += 1; if tries < 12 { Err("no".to_string()) } else { Ok(tries) } }); println!("{:?}", r);
    println!("{:?}", retry!(2, { Err::<i32, String>("bad".to_string()) }));
    let mut c = std::collections::HashMap::new(); println!("{} {}", fib(50, &mut c), c.len());
}
