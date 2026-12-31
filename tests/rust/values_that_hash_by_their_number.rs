use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
#[derive(Debug, Clone)]
struct User {
    id: u32,
    name: String,
    seen: u64,
}
impl PartialEq for User {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for User {}
impl Hash for User {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
fn main() {
    let mut set = HashSet::new();
    set.insert(User {
        id: 1,
        name: "ann".to_string(),
        seen: 5,
    });
    println!(
        "{}",
        set.insert(User {
            id: 1,
            name: "bob".to_string(),
            seen: 6
        })
    );
    println!(
        "{}",
        set.insert(User {
            id: 2,
            name: "cat".to_string(),
            seen: 7
        })
    );
    println!("{}", set.len());
    let mut names: Vec<&str> = set.iter().map(|u| u.name.as_str()).collect();
    names.sort();
    println!("{:?}", names);
    let mut m: HashMap<User, i32> = HashMap::new();
    *m.entry(User {
        id: 3,
        name: "x".into(),
        seen: 0,
    })
    .or_insert(0) += 1;
    *m.entry(User {
        id: 3,
        name: "y".into(),
        seen: 1,
    })
    .or_insert(0) += 1;
    println!(
        "{:?}",
        m.get(&User {
            id: 3,
            name: String::new(),
            seen: 9
        })
    );
}
