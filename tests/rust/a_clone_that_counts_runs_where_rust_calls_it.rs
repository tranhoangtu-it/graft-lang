use std::rc::Rc;
#[derive(Debug)]
struct Tracked { id: u32, gen: u32 }
impl Clone for Tracked { fn clone(&self) -> Self { println!("  clone {}", self.id); Tracked { id: self.id, gen: self.gen + 1 } } }
#[derive(Debug, Clone)]
struct Outer { name: String, t: Tracked }
fn peek(t: &Tracked) -> u32 { t.gen }
fn pick(v: &[Tracked]) -> &Tracked { &v[v.len() - 1] }
fn owned(t: Tracked) -> u32 { t.gen }
fn main() {
    let a = Tracked { id: 1, gen: 0 };
    let b = a.clone();
    println!("z1 {:?} {:?}", a, b);
    let v = vec![Tracked { id: 2, gen: 0 }; 3];
    println!("z2 {:?}", v.iter().map(|t| t.gen).collect::<Vec<_>>());
    let w = v.clone();
    println!("z3 {:?}", w.iter().map(|t| t.gen).collect::<Vec<_>>());
    println!("z4 {} {}", peek(&a), pick(&v).gen);
    let p = pick(&w);
    println!("z5 {} {}", p.gen, p.id);
    let first = &v[0];
    let found = v.iter().find(|t| t.gen == 1);
    println!("z6 {} {:?}", first.gen, found.map(|t| t.gen));
    let refs: Vec<&Tracked> = v.iter().filter(|t| t.gen > 0).collect();
    println!("z7 {}", refs.len());
    let best = v.iter().max_by_key(|t| t.gen).unwrap();
    println!("z8 {}", best.gen);
    let o = Outer { name: "o".into(), t: Tracked { id: 3, gen: 0 } };
    let o2 = o.clone();
    println!("z9 {} {} {}", o.t.gen, o2.t.gen, o2.name);
    let opt = Some(Tracked { id: 4, gen: 0 });
    let opt2 = opt.clone();
    let inner = opt.as_ref().map(|t| t.gen);
    println!("z10 {:?} {:?}", inner, opt2.map(|t| t.gen));
    let rc = Rc::new(Tracked { id: 5, gen: 0 });
    let rc2 = Rc::clone(&rc);
    let rc3 = rc.clone();
    println!("z11 {} {} {}", rc.gen, rc2.gen, rc3.gen);
    let bx = Box::new(Tracked { id: 6, gen: 0 });
    let bx2 = bx.clone();
    println!("z12 {} {}", bx.gen, bx2.gen);
    let moved = a;
    let mg = moved.gen;
    println!("z13 {} {}", mg, owned(moved));
    let arr = [Tracked { id: 7, gen: 0 }, Tracked { id: 8, gen: 0 }];
    let arr2 = arr.clone();
    for t in &arr { print!("{} ", t.gen); }
    for t in arr2.iter() { print!("{} ", t.gen); }
    println!("z14");
    let cloned: Vec<Tracked> = arr.iter().cloned().collect();
    let tov = arr.to_vec();
    println!("z15 {} {}", cloned[0].gen, tov[1].gen);
    let tuple = (Tracked { id: 9, gen: 0 }, 1);
    let t2 = tuple.clone();
    println!("z16 {} {}", tuple.0.gen, t2.0.gen);
    let mut list = vec![Tracked { id: 10, gen: 0 }];
    let last = list.last().unwrap().clone();
    list.push(last);
    list.extend_from_slice(&[Tracked { id: 11, gen: 5 }]);
    println!("z17 {:?}", list.iter().map(|t| (t.id, t.gen)).collect::<Vec<_>>());
    let sorted = { let mut s = list.clone(); s.sort_by_key(|t| std::cmp::Reverse(t.gen)); s };
    println!("z18 {:?}", sorted.iter().map(|t| (t.id, t.gen)).collect::<Vec<_>>());
}
