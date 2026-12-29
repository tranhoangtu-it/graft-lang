use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
struct App {
    items: Mutex<Vec<String>>,
    hits: AtomicU32,
}
impl App {
    fn new() -> Self {
        App {
            items: Mutex::new(Vec::new()),
            hits: AtomicU32::new(0),
        }
    }
    fn items(&self) -> &Mutex<Vec<String>> {
        &self.items
    }
    fn hits(&self) -> &AtomicU32 {
        self.hits.fetch_add(1, Ordering::SeqCst);
        &self.hits
    }
    fn add(&self, s: &str) {
        self.items().lock().unwrap().push(s.to_string());
    }
}
static LOG: Mutex<Vec<i32>> = Mutex::new(Vec::new());
fn log() -> &'static Mutex<Vec<i32>> {
    &LOG
}
static APP: OnceLock<App> = OnceLock::new();
fn main() {
    let a = App::new();
    a.add("x");
    a.add("y");
    println!(
        "{:?} {}",
        a.items().lock().unwrap(),
        a.hits().load(Ordering::SeqCst)
    );
    log().lock().unwrap().push(4);
    let l = log();
    l.lock().unwrap().push(5);
    println!("{:?}", LOG.lock().unwrap());
    APP.get_or_init(App::new).add("z");
    println!("{}", APP.get().unwrap().items().lock().unwrap().len());
    if let Some(app) = APP.get() {
        app.add("w");
        println!("{}", app.items.lock().unwrap().join(","));
    }
    let app = APP.get().expect("there");
    app.add("v");
    println!("{}", app.items.lock().unwrap().len());
}
