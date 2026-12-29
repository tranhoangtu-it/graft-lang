use std::collections::HashMap;
use std::hash::Hash;

const NIL: usize = usize::MAX;

struct Entry<K, V> {
    key: K,
    value: V,
    prev: usize,
    next: usize,
}

struct LruCache<K, V> {
    map: HashMap<K, usize>,
    slab: Vec<Entry<K, V>>,
    head: usize,
    tail: usize,
    cap: usize,
}

impl<K: Hash + Eq + Clone, V: Clone> LruCache<K, V> {
    fn new(cap: usize) -> Self {
        LruCache { map: HashMap::new(), slab: Vec::with_capacity(cap), head: NIL, tail: NIL, cap }
    }

    fn detach(&mut self, i: usize) {
        let (p, n) = (self.slab[i].prev, self.slab[i].next);
        match p {
            NIL => self.head = n,
            _ => self.slab[p].next = n,
        }
        match n {
            NIL => self.tail = p,
            _ => self.slab[n].prev = p,
        }
    }

    fn attach_front(&mut self, i: usize) {
        self.slab[i].prev = NIL;
        self.slab[i].next = self.head;
        if self.head != NIL {
            self.slab[self.head].prev = i;
        }
        self.head = i;
        if self.tail == NIL {
            self.tail = i;
        }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        let i = *self.map.get(key)?;
        self.detach(i);
        self.attach_front(i);
        Some(self.slab[i].value.clone())
    }

    fn put(&mut self, key: K, value: V) -> Option<K> {
        if let Some(&i) = self.map.get(&key) {
            self.slab[i].value = value;
            self.detach(i);
            self.attach_front(i);
            return None;
        }
        let entry = Entry { key: key.clone(), value, prev: NIL, next: NIL };
        let (i, evicted) = if self.slab.len() < self.cap {
            self.slab.push(entry);
            (self.slab.len() - 1, None)
        } else {
            let victim = self.tail;
            self.detach(victim);
            let old = std::mem::replace(&mut self.slab[victim], entry);
            self.map.remove(&old.key);
            (victim, Some(old.key))
        };
        self.map.insert(key, i);
        self.attach_front(i);
        evicted
    }

    fn order(&self) -> impl Iterator<Item = &K> {
        std::iter::successors(self.slab.get(self.head), move |e| self.slab.get(e.next))
            .map(|e| &e.key)
    }
}

fn main() {
    let mut cache: LruCache<char, usize> = LruCache::new(3);
    let (mut hits, mut misses) = (0, 0);
    for (t, page) in "abcabdaaebcbdd".chars().enumerate() {
        let note = if let Some(first) = cache.get(&page) {
            hits += 1;
            format!("hit (loaded at {first})")
        } else {
            misses += 1;
            match cache.put(page, t) {
                Some(old) => format!("miss, evict {old}"),
                None => "miss".to_string(),
            }
        };
        let order: String = cache.order().collect();
        println!("{t:>2} {page} [{order:<3}] {note}");
    }
    println!("hits={hits} misses={misses}");
}
