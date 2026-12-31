use std::cell::{Ref, RefCell, RefMut};
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex, MutexGuard};
struct Shared<T> {
    inner: Arc<Mutex<T>>,
}
impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared {
            inner: Arc::clone(&self.inner),
        }
    }
}
struct Held<'a, T> {
    guard: MutexGuard<'a, T>,
    name: &'static str,
}
impl<'a, T> Deref for Held<'a, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.guard
    }
}
impl<'a, T> DerefMut for Held<'a, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.guard
    }
}
impl<T> Shared<T> {
    fn new(t: T) -> Self {
        Shared {
            inner: Arc::new(Mutex::new(t)),
        }
    }
    fn hold(&self, name: &'static str) -> Held<'_, T> {
        Held {
            guard: self.inner.lock().unwrap(),
            name,
        }
    }
}
fn main() {
    let s = Shared::new(vec![1, 2]);
    let t = s.clone();
    {
        let mut h = s.hold("a");
        h.push(3);
        println!("{} {}", h.name, h.len());
        h[0] = 10;
    }
    println!("{:?}", *t.hold("b"));
    println!("{}", t.hold("c").iter().sum::<i32>());
}
