#[derive(Debug)]
struct Dir {
    name: String,
    dirs: Vec<Dir>,
}

fn find<'a>(root: &'a Dir, path: &str) -> &'a Dir {
    let mut at = root;
    for part in path.split('/') {
        if let Some(d) = at.dirs.iter().find(|d| d.name == part) {
            at = d;
        } else {
            break;
        }
    }
    at
}

fn make<'a>(mut at: &'a mut Dir, path: &str) -> usize {
    for part in path.split('/') {
        let i = match at.dirs.iter().position(|d| d.name == part) {
            Some(i) => i,
            None => {
                at.dirs.push(Dir { name: part.to_string(), dirs: vec![] });
                at.dirs.len() - 1
            }
        };
        at = &mut at.dirs[i];
    }
    at.name.push('*');
    at.dirs.len()
}

fn main() {
    let mut root = Dir { name: "/".into(), dirs: vec![] };
    println!("{}", make(&mut root, "a/b/c"));
    println!("{}", make(&mut root, "a/d"));
    println!("{} {}", find(&root, "a/b").name, find(&root, "a/x/y").name);
    println!("{:?}", root);
}
