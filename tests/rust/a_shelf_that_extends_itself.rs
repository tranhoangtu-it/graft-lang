use std::collections::HashMap;
#[derive(Debug)]
struct Shelf {
    books: Vec<(String, u32)>,
    seen: u32,
}
impl IntoIterator for Shelf {
    type Item = (String, u32);
    type IntoIter = std::vec::IntoIter<Self::Item>;
    fn into_iter(self) -> Self::IntoIter {
        self.books.into_iter()
    }
}
impl<'a> IntoIterator for &'a Shelf {
    type Item = &'a (String, u32);
    type IntoIter = std::slice::Iter<'a, (String, u32)>;
    fn into_iter(self) -> Self::IntoIter {
        self.books.iter()
    }
}
impl<'a> IntoIterator for &'a mut Shelf {
    type Item = &'a mut (String, u32);
    type IntoIter = std::slice::IterMut<'a, (String, u32)>;
    fn into_iter(self) -> Self::IntoIter {
        self.seen += 0;
        self.books.iter_mut()
    }
}
impl Extend<(String, u32)> for Shelf {
    fn extend<T: IntoIterator<Item = (String, u32)>>(&mut self, it: T) {
        for (n, c) in it {
            self.books.push((n, c));
        }
    }
}
impl<'a> Extend<(&'a str, u32)> for Shelf {
    fn extend<T: IntoIterator<Item = (&'a str, u32)>>(&mut self, it: T) {
        self.extend(it.into_iter().map(|(n, c)| (n.to_string(), c)));
    }
}
impl FromIterator<(String, u32)> for Shelf {
    fn from_iter<T: IntoIterator<Item = (String, u32)>>(it: T) -> Self {
        Shelf {
            books: it.into_iter().collect(),
            seen: 0,
        }
    }
}
fn main() {
    let mut s: Shelf = vec![("a".to_string(), 1)].into_iter().collect();
    s.extend([("b", 2), ("c", 3)]);
    s.extend(vec![("d".to_string(), 4)]);
    for (name, n) in &s {
        print!("{name}{n} ");
    }
    println!();
    let total: u32 = (&s).into_iter().map(|(_, n)| n).sum();
    println!("{total}");
    let by: HashMap<String, u32> = s.into_iter().collect();
    let mut names: Vec<_> = by.keys().cloned().collect();
    names.sort();
    println!("{:?}", names);
}
