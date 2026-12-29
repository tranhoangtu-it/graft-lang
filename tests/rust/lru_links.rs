use std::collections::HashMap;
use std::hash::Hash;

struct Entry<K, V> {
    key: K,
    value: V,
    prev: Option<usize>,
    next: Option<usize>,
}

struct LruCache<K, V> {
    map: HashMap<K, usize>,
    entries: Vec<Entry<K, V>>,
    head: Option<usize>,
    tail: Option<usize>,
    capacity: usize,
    hits: u64,
    misses: u64,
}

impl<K: Clone + Eq + Hash, V> LruCache<K, V> {
    fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be positive");
        Self {
            map: HashMap::with_capacity(capacity),
            entries: Vec::with_capacity(capacity),
            head: None,
            tail: None,
            capacity,
            hits: 0,
            misses: 0,
        }
    }

    fn detach(&mut self, i: usize) {
        let (prev, next) = (self.entries[i].prev, self.entries[i].next);
        match prev {
            Some(p) => self.entries[p].next = next,
            None => self.head = next,
        }
        match next {
            Some(n) => self.entries[n].prev = prev,
            None => self.tail = prev,
        }
    }

    fn attach_front(&mut self, i: usize) {
        self.entries[i].prev = None;
        self.entries[i].next = self.head;
        if let Some(h) = self.head {
            self.entries[h].prev = Some(i);
        }
        self.head = Some(i);
        if self.tail.is_none() {
            self.tail = Some(i);
        }
    }

    fn get(&mut self, key: &K) -> Option<&V> {
        if let Some(&i) = self.map.get(key) {
            self.hits += 1;
            self.detach(i);
            self.attach_front(i);
            Some(&self.entries[i].value)
        } else {
            self.misses += 1;
            None
        }
    }

    fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let i = *self.map.get(key)?;
        self.detach(i);
        self.attach_front(i);
        Some(&mut self.entries[i].value)
    }

    fn put(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&i) = self.map.get(&key) {
            let old = std::mem::replace(&mut self.entries[i].value, value);
            self.detach(i);
            self.attach_front(i);
            return Some(old);
        }
        if self.entries.len() < self.capacity {
            let i = self.entries.len();
            self.entries.push(Entry { key: key.clone(), value, prev: None, next: None });
            self.map.insert(key, i);
            self.attach_front(i);
            None
        } else {
            let i = self.tail.expect("cache is full");
            self.detach(i);
            let old_key = std::mem::replace(&mut self.entries[i].key, key.clone());
            self.map.remove(&old_key);
            self.entries[i].value = value;
            self.map.insert(key, i);
            self.attach_front(i);
            None
        }
    }

    fn keys(&self) -> Vec<K> {
        let mut out = Vec::new();
        let mut cur = self.head;
        while let Some(i) = cur {
            out.push(self.entries[i].key.clone());
            cur = self.entries[i].next;
        }
        out
    }
}

fn main() {
    let mut cache: LruCache<String, i32> = LruCache::new(3);
    cache.put("a".to_string(), 1);
    cache.put("b".to_string(), 2);
    cache.put("c".to_string(), 3);
    println!("{:?}", cache.keys());
    println!("{:?}", cache.get(&"a".to_string()));
    cache.put("d".to_string(), 4);
    println!("{:?}", cache.keys());
    println!("{:?}", cache.get(&"b".to_string()));
    if let Some(v) = cache.get_mut(&"c".to_string()) {
        *v *= 100;
    }
    println!("{:?} {:?}", cache.keys(), cache.get(&String::from("c")));
    println!("{:?}", cache.put("c".to_string(), 7));
    println!("hits {} misses {}", cache.hits, cache.misses);
}