#[derive(Debug, Clone)]
enum Json {
    Num(i32),
    List(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

fn get<'a>(mut j: &'a Json, path: &str) -> Option<&'a Json> {
    'next: for key in path.split('.') {
        match j {
            Json::List(l) => {
                let i: usize = key.parse().ok()?;
                j = l.get(i)?;
            }
            Json::Obj(o) => {
                for (k, v) in o {
                    if k == key {
                        j = v;
                        continue 'next;
                    }
                }
                return None;
            }
            Json::Num(_) => return None,
        }
    }
    Some(j)
}

fn set(mut j: &mut Json, path: &[&str], val: i32) -> bool {
    for key in path {
        j = match j {
            Json::List(l) => match key.parse::<usize>() {
                Ok(i) if i < l.len() => &mut l[i],
                _ => return false,
            },
            Json::Obj(o) => match o.iter_mut().find(|(k, _)| k == key) {
                Some((_, v)) => v,
                None => return false,
            },
            Json::Num(_) => return false,
        };
    }
    *j = Json::Num(val);
    true
}

fn main() {
    let mut j = Json::Obj(vec![
        ("a".to_string(), Json::Num(1)),
        ("b".to_string(), Json::List(vec![Json::Num(2), Json::Obj(vec![("c".to_string(), Json::Num(3))])])),
    ]);
    println!("{:?}", get(&j, "b.1.c"));
    println!("{:?} {:?}", get(&j, "b.7"), get(&j, "x"));
    println!("{}", set(&mut j, &["b", "0"], 20));
    println!("{}", set(&mut j, &["q"], 20));
    println!("{:?}", j);
}
