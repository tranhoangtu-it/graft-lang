use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
struct Store { root: PathBuf }
impl Store {
    fn new(root: impl Into<PathBuf>) -> Self { Store { root: root.into() } }
    fn open<P: AsRef<Path>>(root: P) -> io::Result<Store> { let root = root.as_ref().to_path_buf(); fs::create_dir_all(&root)?; Ok(Store { root }) }
    fn path_of<P: AsRef<Path>>(&self, name: P) -> PathBuf { self.root.join(name.as_ref()).with_extension("txt") }
    fn save(&self, name: &str, text: &str) -> io::Result<()> { let mut f = fs::File::create(self.path_of(name))?; f.write_all(text.as_bytes())?; Ok(()) }
    fn load(&self, name: impl AsRef<Path>) -> io::Result<String> { fs::read_to_string(self.path_of(name)) }
}
fn count_lines<P>(path: P) -> io::Result<usize> where P: AsRef<Path> { let text = fs::read_to_string(path)?; Ok(text.lines().count()) }
fn stem(path: &Path) -> String { path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string() }
fn shout<S: AsRef<str>>(s: S) -> String { s.as_ref().to_uppercase() }
fn main() -> io::Result<()> {
    let dir = std::env::temp_dir().join("graft-everyday-paths");
    let s = Store::open(&dir)?;
    s.save("a", "one\ntwo\n")?;
    println!("{:?}", s.load("a")?);
    println!("{:?}", s.load(Path::new("a"))?);
    println!("{}", count_lines(s.path_of("a"))?);
    println!("{}", count_lines(&s.path_of(String::from("a")))?);
    println!("{}", stem(&s.path_of("a")));
    let t = Store::new("x/y"); let u = Store::new(PathBuf::from("x")); let v = Store::new(dir.join("q"));
    println!("{} {} {}", t.root.ends_with("y"), u.root.display(), v.root.starts_with(&dir));
    println!("{} {}", shout("ab"), shout(String::from("cd")));
    match s.load("missing") { Ok(_) => println!("?"), Err(e) => println!("{:?}", e.kind()) }
    fs::remove_dir_all(&dir)?;
    Ok(())
}
