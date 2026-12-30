mod store {
    use std::collections::HashMap;
    #[derive(Debug)]
    pub enum StoreError {
        Missing(String),
        Full { cap: usize },
    }
    impl std::fmt::Display for StoreError {
        fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            match self {
                StoreError::Missing(k) => write!(f, "missing {k}"),
                StoreError::Full { cap } => write!(f, "full at {cap}"),
            }
        }
    }
    impl std::error::Error for StoreError {}
    pub type Result<T> = std::result::Result<T, StoreError>;
    pub struct Store<T> {
        items: HashMap<String, T>,
        cap: usize,
    }
    impl<T: Clone> Store<T> {
        pub fn new(cap: usize) -> Self {
            Store {
                items: HashMap::new(),
                cap,
            }
        }
        pub fn put(&mut self, k: &str, v: T) -> Result<()> {
            if self.items.len() >= self.cap {
                return Err(StoreError::Full { cap: self.cap });
            }
            self.items.insert(k.to_string(), v);
            Ok(())
        }
        pub fn get(&self, k: &str) -> Result<T> {
            self.items
                .get(k)
                .cloned()
                .ok_or_else(|| StoreError::Missing(k.to_string()))
        }
        pub fn len(&self) -> usize {
            self.items.len()
        }
    }
    pub fn largest<T: PartialOrd + Copy>(v: &[T]) -> Option<T> {
        let mut it = v.iter();
        let mut best = *it.next()?;
        for x in it {
            if *x > best {
                best = *x;
            }
        }
        Some(best)
    }
}
use store::{largest, Store, StoreError};
fn work() -> Result<i32, Box<dyn std::error::Error>> {
    let mut s = Store::new(2);
    s.put("a", 1)?;
    s.put("b", 2)?;
    println!("{}", s.len());
    let r = s.get("a")? + s.get("b")?;
    s.put("c", 3)?;
    Ok(r)
}
fn main() {
    match work() {
        Ok(n) => println!("ok {n}"),
        Err(e) => println!("error: {e}"),
    }
    let s: Store<String> = store::Store::<String>::new(1);
    match s.get("zz") {
        Err(StoreError::Missing(k)) => println!("no {k}"),
        Err(e) => println!("{e:?}"),
        Ok(v) => println!("{v}"),
    }
    println!("{:?} {:?}", largest(&[1, 5, 3]), store::largest::<f64>(&[]));
}
