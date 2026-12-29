use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)] enum Genre { Fiction, Science { field: String }, Other(String) }
#[derive(Debug, Clone)] struct Book { id: u32, title: String, genre: Genre, copies: u8, tags: HashSet<String> }
#[derive(Debug)] enum LibError { NotFound(u32), NoCopies { title: String }, Limit(String, usize) }
impl fmt::Display for LibError { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { match self { LibError::NotFound(id) => write!(f, "book #{:03} not found", id), LibError::NoCopies { title } => write!(f, "no copies of {:?} left", title), Self::Limit(who, n) => write!(f, "{who} already has {n} books") } } }
impl std::error::Error for LibError {}
#[derive(Default)] struct Library { books: BTreeMap<u32, Book>, loans: HashMap<String, Vec<u32>>, next: u32 }
impl Library {
    const MAX: usize = 2;
    fn add(&mut self, title: &str, genre: Genre, copies: u8, tags: &[&str]) -> u32 { self.next += 1; let id = self.next; self.books.insert(id, Book { id, title: title.to_owned(), genre, copies, tags: tags.iter().map(|t| t.to_string()).collect() }); id }
    fn lend(&mut self, who: &str, id: u32) -> Result<&Book, LibError> {
        let have = self.loans.get(who).map_or(0, Vec::len);
        if have >= Self::MAX { return Err(LibError::Limit(who.to_string(), have)); }
        let book = self.books.get_mut(&id).ok_or(LibError::NotFound(id))?;
        book.copies = book.copies.checked_sub(1).ok_or_else(|| LibError::NoCopies { title: book.title.clone() })?;
        self.loans.entry(who.to_string()).or_default().push(id);
        Ok(book)
    }
    fn give_back(&mut self, who: &str, id: u32) -> Result<(), Box<dyn std::error::Error>> {
        let l = self.loans.get_mut(who).ok_or_else(|| format!("{} has no loans", who))?;
        let at = l.iter().position(|&x| x == id).ok_or("not lent")?; l.swap_remove(at);
        if l.is_empty() { self.loans.remove(who); }
        self.books.get_mut(&id).unwrap().copies += 1; Ok(())
    }
    fn by_genre(&self) -> BTreeMap<&Genre, Vec<&str>> { let mut m: BTreeMap<&Genre, Vec<&str>> = BTreeMap::new(); for b in self.books.values() { m.entry(&b.genre).or_default().push(&b.title); } m }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut l = Library::default();
    let a = l.add("Dune", Genre::Fiction, 1, &["space", "sand"]); let b = l.add("Cosmos", Genre::Science { field: "astro".into() }, 2, &["space"]); let c = l.add("Misc", Genre::Other("x".into()), 0, &[]);
    println!("{}", l.lend("ann", a)?.title);
    for (who, id) in [("bob", a), ("ann", 99), ("ann", b), ("ann", b), ("cat", c)] { match l.lend(who, id) { Ok(b) => println!("{} got {} ({} left)", who, b.title, b.copies), Err(e) => println!("{} / {:?}", e, e) } }
    println!("{:?}", l.by_genre());
    if let Err(e) = l.give_back("zed", 1) { println!("{}", e); } if let Err(e) = l.give_back("ann", 3) { println!("{}", e); }
    l.give_back("ann", a)?; l.give_back("ann", b)?; println!("{} {}", l.loans.len(), l.books[&a].copies);
    let mut tags: Vec<_> = l.books.values().flat_map(|b| b.tags.iter().cloned()).collect::<HashSet<_>>().into_iter().collect(); tags.sort_unstable_by(|a, b| b.cmp(a)); println!("{:?}", tags);
    let (few, many): (Vec<&Book>, Vec<&Book>) = l.books.values().partition(|b| b.copies < 2); println!("{} {}", few.len(), many.len());
    let widest = l.books.values().map(|b| b.title.len()).max().unwrap_or(0); for b in l.books.values() { println!("|{:<w$}|{:>3}|{:^9}|", b.title, b.id, b.copies, w = widest); }
    Ok(())
}
