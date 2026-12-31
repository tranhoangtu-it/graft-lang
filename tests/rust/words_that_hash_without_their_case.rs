use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
struct CaseInsensitive(String);
impl Hash for CaseInsensitive {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for b in self.0.bytes() {
            state.write_u8(b.to_ascii_lowercase());
        }
    }
}
impl PartialEq for CaseInsensitive {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}
impl Eq for CaseInsensitive {}
fn main() {
    let h = |s: &str| {
        let mut h = DefaultHasher::new();
        CaseInsensitive(s.to_string()).hash(&mut h);
        h.finish()
    };
    println!("{}", h("Hello") == h("hELLO"));
    println!("{}", h("Hello") == h("help"));
    println!("{:016x}", h("Hello"));
    let mut set = std::collections::HashSet::new();
    for w in ["One", "ONE", "two", "Two", "three"] {
        if set.insert(CaseInsensitive(w.to_string())) {
            println!("new {}", w);
        }
    }
    println!("{}", set.contains(&CaseInsensitive("THREE".into())));
}
