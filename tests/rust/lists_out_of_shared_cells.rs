use std::cell::{Cell, RefCell};
use std::collections::*;
use std::rc::Rc;
use std::sync::{Arc, Mutex, RwLock};

// Lists that are taken out of what a cell, a lock or an `Rc` lends: the first one stays.
fn main() {
    a_cell_lends();
    shared_texts();
    a_lock_lends();
    fields_of_a_struct();
    functions_that_lend();
    a_handle_lends();
    a_handle_is_opened();
    taken_out();
    many_readers();
    entries_of_a_map();
    other_holders();
    used_at_once();
    a_list_of_cells();
}

fn a_cell_lends() {
    let r = RefCell::new(vec![1, 2]);
    let a = r.borrow().to_vec();
    let mut b = r.borrow_mut().to_vec();
    b.push(9);
    r.borrow_mut().push(3);
    println!("{:?} {:?} {:?}", a, b, r.borrow());
}

fn shared_texts() {
    let r = Rc::new(RefCell::new(vec![String::from("a"), String::from("b")]));
    let mut a = r.borrow().to_vec();
    a[0].push('x');
    let b = r.borrow().iter().cloned().collect::<Vec<_>>();
    let c = r.borrow().clone();
    let d: Vec<String> = r.borrow().iter().map(|s| s.clone()).collect();
    r.borrow_mut().clear();
    println!("{:?} {:?} {:?} {:?} {:?}", a, b, c, d, r);
}

fn a_lock_lends() {
    let m = Arc::new(Mutex::new(vec![vec![1], vec![2, 3]]));
    let a = m.lock().unwrap().to_vec();
    let b = m.lock().unwrap()[1].to_vec();
    let c = m.lock().unwrap().first().unwrap().to_vec();
    let e = m
        .lock()
        .unwrap()
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<i32>>();
    m.lock().unwrap()[1].push(7);
    println!("{:?} {:?} {:?} {:?} {:?}", a, b, c, e, m.lock().unwrap());
}

struct SFieldsOfAStruct {
    log: RefCell<Vec<String>>,
    parts: Rc<Vec<i32>>,
    inner: RefCell<InFieldsOfAStruct>,
}
struct InFieldsOfAStruct {
    ids: Vec<u8>,
    named: HashMap<String, Vec<i32>>,
}
impl SFieldsOfAStruct {
    fn all(&self) -> Vec<String> {
        self.log.borrow().to_vec()
    }
    fn parts(&self) -> Vec<i32> {
        self.parts.to_vec()
    }
    fn ids(&self) -> Vec<u8> {
        self.inner.borrow().ids.to_vec()
    }
    fn named(&self, k: &str) -> Vec<i32> {
        self.inner.borrow().named[k].to_vec()
    }
    fn got(&self, k: &str) -> Vec<i32> {
        self.inner.borrow().named.get(k).unwrap().to_vec()
    }
    fn maybe(&self, k: &str) -> Option<Vec<i32>> {
        self.inner.borrow().named.get(k).map(|v| v.to_vec())
    }
}
fn fields_of_a_struct() {
    let s = SFieldsOfAStruct {
        log: RefCell::new(vec!["x".to_string()]),
        parts: Rc::new(vec![4, 5]),
        inner: RefCell::new(InFieldsOfAStruct {
            ids: vec![1, 2],
            named: HashMap::from([("k".to_string(), vec![8, 9])]),
        }),
    };
    let mut a = s.all();
    a.push("y".into());
    let mut p = s.parts();
    p.push(6);
    let mut i = s.ids();
    i.push(3);
    let mut n = s.named("k");
    n[0] = 0;
    let g = s.got("k");
    println!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        a,
        p,
        i,
        n,
        g,
        s.maybe("k"),
        s.maybe("z")
    );
    println!(
        "{:?} {:?} {:?} {:?}",
        s.all(),
        s.parts(),
        s.ids(),
        s.named("k")
    );
}

fn items(v: &Vec<String>) -> &Vec<String> {
    v
}
fn part(v: &[String]) -> &[String] {
    &v[1..]
}
struct BFunctionsThatLend {
    v: Vec<String>,
}
impl BFunctionsThatLend {
    fn all(&self) -> &[String] {
        &self.v
    }
    fn list(&self) -> &Vec<String> {
        &self.v
    }
    fn change(&mut self) -> &mut Vec<String> {
        &mut self.v
    }
}
fn functions_that_lend() {
    let v = vec!["a".to_string(), "b".to_string()];
    let mut x = items(&v).to_vec();
    x[0].push('1');
    let y = part(&v).to_vec();
    let mut b = BFunctionsThatLend { v: v.clone() };
    let mut z = b.all().to_vec();
    z.pop();
    let q = b.list().to_vec();
    let mut r = b.change().to_vec();
    r.clear();
    println!("{:?} {:?} {:?} {:?} {:?} {:?} {:?}", x, y, z, q, r, v, b.v);
}

fn a_handle_lends() {
    let rc: Rc<Vec<String>> = Rc::new(vec!["p".to_string()]);
    let c = rc.clone().to_vec();
    println!("{:?} {}", c, Rc::strong_count(&rc));
}

fn a_handle_is_opened() {
    let rc: Rc<Vec<String>> = Rc::new(vec!["p".to_string()]);
    let c = rc.as_ref().to_vec();
    println!("{:?} {}", c, Rc::strong_count(&rc));
}

fn taken_out() {
    let r = RefCell::new(vec!["a".to_string(), "b".to_string()]);
    let a = r.replace(vec!["c".to_string()]).to_vec();
    let b = r.take().to_vec();
    let c = std::mem::take(&mut *r.borrow_mut()).to_vec();
    println!("{:?} {:?} {:?} {:?}", a, b, c, r);
    let q = RefCell::new(Some(vec![1, 2]));
    let x = q.borrow().as_ref().unwrap().to_vec();
    let y = q.borrow().clone().unwrap().to_vec();
    let z = q.borrow_mut().take().unwrap().to_vec();
    println!("{:?} {:?} {:?} {:?}", x, y, z, q);
    let s = r.into_inner().to_vec();
    println!("{:?}", s);
}

fn many_readers() {
    let w = RwLock::new(vec![1u8, 2, 3]);
    let a = w.read().unwrap().to_vec();
    let b = w.write().unwrap().to_vec();
    let c = w.read().unwrap()[1..].to_vec();
    let d = w.read().unwrap().iter().rev().copied().collect::<Vec<_>>();
    let e: Vec<u8> = w.read().unwrap().iter().map(|x| x + 1).collect();
    println!(
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        a,
        b,
        c,
        d,
        e,
        w.read().unwrap()
    );
    if let Ok(g) = w.read() {
        println!("{:?}", g.to_vec());
    }
    let all = w.read().unwrap().to_vec();
    for x in all {
        w.write().unwrap().push(x);
    }
    println!("{:?}", w);
}

fn entries_of_a_map() {
    let r = Rc::new(RefCell::new(BTreeMap::from([(1, vec!["a".to_string()])])));
    let a = r.borrow().get(&1).unwrap().to_vec();
    let b = r.borrow()[&1].to_vec();
    let c = r.borrow().values().next().unwrap().to_vec();
    let d = r.borrow().get(&1).cloned().unwrap_or_default().to_vec();
    let e = r.borrow_mut().entry(1).or_default().to_vec();
    let f = r
        .borrow_mut()
        .entry(2)
        .or_insert_with(|| vec!["n".into()])
        .to_vec();
    let g = r.borrow_mut().get_mut(&1).unwrap().to_vec();
    println!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        a, b, c, d, e, f, g, r
    );
}

fn other_holders() {
    let r = RefCell::new(VecDeque::from([1, 2]));
    let a: Vec<i32> = r.borrow().iter().copied().collect();
    let b = r.borrow_mut().make_contiguous().to_vec();
    let q = RefCell::new([1, 2, 3]);
    let c = q.borrow().to_vec();
    let e = RefCell::new(String::from("hey"));
    let f = e.borrow().as_bytes().to_vec();
    let g = e.borrow().to_string();
    let i = e.borrow().to_owned();
    println!(
        "{:?} {:?} {:?} {:?} {} {} {:?} {:?} {:?}",
        a, b, c, f, g, i, r, q, e
    );
}

fn used_at_once() {
    let r = RefCell::new(vec!["a".to_string()]);
    let a = r.borrow().to_owned();
    let b = r.borrow().to_vec().len();
    let mut c = Vec::new();
    c.extend(r.borrow().to_vec());
    c.extend_from_slice(&r.borrow());
    c.append(&mut r.borrow().to_vec());
    let d = [r.borrow().to_vec(), r.borrow().clone()].concat();
    let e = r
        .borrow()
        .to_vec()
        .into_iter()
        .map(|s| s + "!")
        .collect::<Vec<_>>();
    let f = r.borrow().join("-");
    let g = r.borrow().concat();
    println!("{:?} {} {:?} {:?} {:?} {} {} {:?}", a, b, c, d, e, f, g, r);
}

fn a_list_of_cells() {
    let v = vec![RefCell::new(vec![1]), RefCell::new(vec![2, 3])];
    let a: Vec<Vec<i32>> = v.iter().map(|r| r.borrow().to_vec()).collect();
    let b: Vec<i32> = v.iter().flat_map(|r| r.borrow().to_vec()).collect();
    let c: Vec<i32> = v
        .iter()
        .flat_map(|r| r.borrow().iter().copied().collect::<Vec<_>>())
        .collect();
    v[0].borrow_mut().push(4);
    println!("{:?} {:?} {:?} {:?}", a, b, c, v);
    let t = match v.first() {
        Some(r) => r.borrow().to_vec(),
        None => vec![],
    };
    let u = if a.is_empty() {
        vec![]
    } else {
        v[1].borrow().to_vec()
    };
    println!("{:?} {:?} {:?}", t, u, v);
}
