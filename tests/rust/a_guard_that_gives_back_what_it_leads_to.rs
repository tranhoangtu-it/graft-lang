use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
#[derive(Debug)]
struct Conn {
    id: u32,
    log: Vec<String>,
}
impl Conn {
    fn send(&mut self, s: &str) -> usize {
        self.log.push(s.to_string());
        self.log.len()
    }
    fn name(&self) -> String {
        format!("conn{}", self.id)
    }
}
struct Pool {
    free: RefCell<Vec<Conn>>,
    made: RefCell<u32>,
}
struct Pooled {
    conn: Option<Conn>,
    pool: Rc<Pool>,
}
impl Pool {
    fn get(self: &Rc<Self>) -> Pooled {
        let conn = self.free.borrow_mut().pop().unwrap_or_else(|| {
            *self.made.borrow_mut() += 1;
            Conn {
                id: *self.made.borrow(),
                log: vec![],
            }
        });
        Pooled {
            conn: Some(conn),
            pool: Rc::clone(self),
        }
    }
}
impl Deref for Pooled {
    type Target = Conn;
    fn deref(&self) -> &Conn {
        self.conn.as_ref().expect("there")
    }
}
impl DerefMut for Pooled {
    fn deref_mut(&mut self) -> &mut Conn {
        self.conn.as_mut().expect("there")
    }
}
impl Drop for Pooled {
    fn drop(&mut self) {
        if let Some(c) = self.conn.take() {
            println!("back {}", c.name());
            self.pool.free.borrow_mut().push(c);
        }
    }
}
fn main() {
    let pool = Rc::new(Pool {
        free: RefCell::new(vec![]),
        made: RefCell::new(0),
    });
    {
        let mut a = pool.get();
        println!("{} {}", a.send("x"), a.send("y"));
        println!("{} {}", a.name(), a.id);
        let b = pool.get();
        println!("{} {}", b.name(), b.log.len());
    }
    let c = pool.get();
    println!("{} {:?}", c.id, c.log);
    println!("{}", pool.free.borrow().len());
    let mut m = Sorted::default();
    m.insert("b", 2);
    m.insert("a", 1);
    println!("{:?} {:?}", m.keys().collect::<Vec<_>>(), m.get("b"));
    for (k, v) in m.iter() {
        println!("{k}={v}");
    }
    if let Some(v) = m.get_mut("a") {
        *v += 10;
    }
    println!("{}", m["a"]);
}
#[derive(Default)]
struct Sorted {
    inner: BTreeMap<&'static str, i32>,
}
impl Deref for Sorted {
    type Target = BTreeMap<&'static str, i32>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
impl DerefMut for Sorted {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
