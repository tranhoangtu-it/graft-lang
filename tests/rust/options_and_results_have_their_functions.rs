// What `Option` and `Result` have beside `map` and `unwrap`: with a value, without one, and where
// a function is only called for one of the two.

fn case_transpose_opt() {
    let a: Option<Result<i32, String>> = Some(Ok(5));
    println!("{:?}", a.transpose());
    let b: Option<Result<i32, String>> = Some(Err("bad".to_string()));
    println!("{:?}", b.transpose());
    let c: Option<Result<i32, String>> = None;
    println!("{:?}", c.transpose());
}

fn case_transpose_res() {
    let a: Result<Option<i32>, String> = Ok(Some(5));
    println!("{:?}", a.transpose());
    let b: Result<Option<i32>, String> = Err("bad".to_string());
    println!("{:?}", b.transpose());
    let c: Result<Option<i32>, String> = Ok(None);
    println!("{:?}", c.transpose());
}

fn read(s: Option<&str>) -> Result<Option<i32>, std::num::ParseIntError> {
    s.map(|t| t.parse::<i32>()).transpose()
}
fn case_transpose_parse() {
    println!(
        "{:?} {:?} {:?}",
        read(Some("7")),
        read(None),
        read(Some("x"))
    );
}

fn port(s: Option<&str>) -> Result<u16, std::num::ParseIntError> {
    let p = s.map(|t| t.parse::<u16>()).transpose()?;
    Ok(p.unwrap_or(80))
}
fn case_transpose_question() {
    println!(
        "{:?} {:?} {:?}",
        port(Some("7")),
        port(None),
        port(Some("x"))
    );
}

fn case_is_err_and() {
    let r: Result<i32, String> = Err("abc".to_string());
    println!("{}", r.is_err_and(|e| e.len() == 3));
    let q: Result<i32, String> = Ok(1);
    println!("{}", q.is_err_and(|e| e.len() == 3));
}

fn case_is_ok_and() {
    let r: Result<i32, String> = Ok(4);
    println!("{}", r.is_ok_and(|x| x > 3));
}

fn case_is_some_and() {
    let o = Some(3);
    println!("{} {}", o.is_some_and(|x| x > 2), o.is_none_or(|x| x > 5));
    let n: Option<i32> = None;
    println!("{} {}", n.is_some_and(|x| x > 2), n.is_none_or(|x| x > 5));
}

fn case_opt_inspect() {
    let o = Some(3);
    let p = o.inspect(|x| println!("saw {}", x)).map(|x| x + 1);
    println!("{:?}", p);
    let n: Option<i32> = None;
    println!("{:?}", n.inspect(|x| println!("saw {}", x)));
}

fn case_res_inspect() {
    let r: Result<i32, String> = Ok(3);
    let q = r
        .inspect(|x| println!("ok {}", x))
        .inspect_err(|e| println!("err {}", e));
    println!("{:?}", q);
    let r: Result<i32, String> = Err("no".into());
    let q = r
        .inspect(|x| println!("ok {}", x))
        .inspect_err(|e| println!("err {}", e));
    println!("{:?}", q);
}

fn case_opt_zip_xor() {
    println!("{:?} {:?}", Some(1).zip(Some('a')), Some(1).xor(None));
    let n: Option<char> = None;
    println!("{:?}", Some(1).zip(n));
    println!("{:?}", Some(1).xor(Some(2)));
}

fn case_opt_unzip() {
    let o = Some((1, "a"));
    let (a, b) = o.unzip();
    println!("{:?} {:?}", a, b);
    let n: Option<(i32, String)> = None;
    let (c, d) = n.unzip();
    println!("{:?} {:?}", c, d);
}

fn case_get_or_insert_with() {
    let mut o: Option<i32> = None;
    {
        let x = o.get_or_insert_with(|| 5);
        *x += 1;
    }
    println!("{:?}", o);
    println!("{}", o.get_or_insert_with(|| 9));
    println!("{}", o.get_or_insert(3));
}

fn case_opt_insert() {
    let mut o = Some(1);
    {
        let y = o.insert(7);
        *y += 1;
    }
    println!("{:?}", o);
}

fn case_take_if() {
    let mut o = Some(4);
    println!("{:?}", o.take_if(|x| *x > 5));
    println!("{:?}", o);
    println!(
        "{:?}",
        o.take_if(|x| {
            *x += 1;
            *x == 5
        })
    );
    println!("{:?}", o);
}

fn case_take_if_str() {
    let mut o = Some(String::from("abc"));
    let t = o.take_if(|s| s.len() == 3);
    println!("{:?} {:?}", o, t);
}

fn case_opt_replace() {
    let mut o = Some(4);
    println!("{:?} {:?}", o.replace(5), o);
    println!("{:?} {:?}", o.take(), o);
}

fn case_map_or_else() {
    let o: Option<i32> = None;
    println!(
        "{}",
        o.map_or_else(|| "none".to_string(), |x| x.to_string())
    );
    println!("{}", Some(3).map_or_else(|| 0, |x| x * 2));
    println!("{}", Some(3).map_or(0, |x| x * 2));
}

fn case_or_else() {
    let o: Option<i32> = None;
    println!(
        "{:?} {:?}",
        o.or_else(|| Some(3)),
        Some(1).or_else(|| Some(2))
    );
    let r: Result<i32, String> = Err("1".into());
    println!("{:?}", r.or_else(|e| e.parse::<i32>()));
}

fn case_opt_for() {
    let o = Some(5);
    for x in o {
        println!("{}", x);
    }
    for x in &o {
        println!("{}", x);
    }
}

fn case_opt_copied() {
    let v = vec![1, 2, 3];
    let a: Option<i32> = v.first().copied();
    let b: Option<i32> = v.last().cloned();
    println!("{:?} {:?}", a, b);
}

fn case_as_deref() {
    let o: Option<String> = Some("abc".to_string());
    let s: Option<&str> = o.as_deref();
    println!("{:?}", s);
    println!("{}", o.as_deref().unwrap_or("none"));
    println!("{:?}", o.as_ref().map(|s| s.len()));
}

fn case_as_deref_res() {
    let o: Result<String, i32> = Ok("abc".to_string());
    let s: Result<&str, &i32> = o.as_deref();
    println!("{:?}", s);
}

fn case_as_deref_match() {
    let o: Option<String> = Some("abc".to_string());
    match o.as_deref() {
        Some("abc") => println!("yes"),
        Some(x) => println!("{}", x),
        None => println!("none"),
    }
}

fn case_as_deref_mut() {
    let mut o: Option<String> = Some("abc".to_string());
    if let Some(s) = o.as_deref_mut() {
        s.make_ascii_uppercase();
    }
    println!("{:?}", o);
}

fn case_as_mut() {
    let mut o = Some(vec![1]);
    if let Some(v) = o.as_mut() {
        v.push(2);
    }
    println!("{:?}", o);
    o.as_mut().unwrap().push(3);
    println!("{:?}", o);
    if let Some(v) = &mut o {
        v.push(4);
    }
    println!("{:?}", o);
}

fn case_res_as_mut() {
    let mut o: Result<Vec<i32>, String> = Ok(vec![1]);
    if let Ok(v) = o.as_mut() {
        v.push(2);
    }
    println!("{:?}", o);
}

fn case_flat_map_ok() {
    let v: Vec<i32> = "1 x 2"
        .split(' ')
        .flat_map(|w| w.parse::<i32>().ok())
        .collect();
    println!("{:?}", v);
}

fn case_flat_map_opt() {
    let v: Vec<i32> = vec![1, 2, 3, 4]
        .into_iter()
        .flat_map(|w| if w % 2 == 0 { Some(w * 10) } else { None })
        .collect();
    println!("{:?}", v);
}

fn case_flat_map_res() {
    let v: Vec<i32> = "1 x 2".split(' ').flat_map(|w| w.parse::<i32>()).collect();
    println!("{:?}", v);
    let s: i32 = "1 x 2".split(' ').flat_map(|w| w.parse::<i32>()).sum();
    println!("{}", s);
}

fn case_flatten_opts() {
    let v: Vec<i32> = vec![Some(1), None, Some(3)].into_iter().flatten().collect();
    println!("{:?}", v);
}

fn case_flatten_res() {
    let v: Vec<i32> = "1 x 2"
        .split(' ')
        .map(|w| w.parse::<i32>())
        .flatten()
        .collect();
    println!("{:?}", v);
}

fn case_opt_cmp() {
    println!(
        "{} {} {}",
        Some(5) < None,
        None < Some(1),
        Some(1) < Some(2)
    );
    println!("{:?}", Some(1).max(None));
    println!("{:?}", Some(3).cmp(&Some(2)));
}

fn case_opt_partial_cmp() {
    println!("{:?} {}", Some(1.5).partial_cmp(&None), Some(1.5) > None);
}

fn case_res_cmp() {
    let a: Result<i32, i32> = Ok(1);
    let b: Result<i32, i32> = Err(0);
    println!("{} {}", a < b, a == b);
}

fn case_res_copied() {
    let v = vec![1, 2];
    let r: Result<&i32, String> = v.get(0).ok_or("none".to_string());
    println!("{:?}", r.copied());
}

fn case_res_ok_err() {
    let r: Result<i32, String> = Err("a".into());
    println!("{:?}", r.clone().ok());
    println!("{:?}", r.err());
}

fn case_expect_err() {
    let r: Result<i32, String> = Err("a".into());
    println!("{}", r.expect_err("should fail"));
}

fn case_res_unwrap_or_default() {
    let r = "x".parse::<i32>().unwrap_or_default();
    println!("{}", r);
    let q = "".parse::<f64>().unwrap_or(1.5);
    println!("{}", q);
}

fn case_get_or_insert_default() {
    let mut o: Option<Vec<i32>> = None;
    o.get_or_insert_default().push(3);
    println!("{:?}", o);
}

fn case_opt_flatten() {
    println!(
        "{:?} {:?}",
        Some(Some(1)).flatten(),
        Some(None::<i32>).flatten()
    );
}

fn case_opt_unwrap_or_else() {
    let o: Option<String> = None;
    println!("{}", o.unwrap_or_else(|| "x".repeat(3)));
}

fn case_opt_ok_or() {
    let o: Option<i32> = None;
    println!(
        "{:?} {:?}",
        o.ok_or("none"),
        Some(3).ok_or_else(|| "none".to_string())
    );
}

fn case_opt_sum() {
    let s: Option<i32> = vec![Some(1), Some(2)].into_iter().sum();
    println!("{:?}", s);
    let t: Option<i32> = vec![Some(1), None].into_iter().sum();
    println!("{:?}", t);
}

fn case_res_sum() {
    let s: Result<i32, std::num::ParseIntError> =
        "1 2 3".split(' ').map(|x| x.parse::<i32>()).sum();
    println!("{:?}", s);
    let t: Result<i32, std::num::ParseIntError> =
        "1 2 b".split(' ').map(|x| x.parse::<i32>()).product();
    println!("{:?}", t);
}

fn case_opt_collect() {
    let s: Option<Vec<i32>> = vec![Some(1), Some(2)].into_iter().collect();
    println!("{:?}", s);
    let t: Option<Vec<u32>> = "12a".chars().map(|c| c.to_digit(10)).collect();
    println!("{:?}", t);
}

fn case_opt_and() {
    println!(
        "{:?} {:?}",
        Some(1).and(Some("a")),
        None::<i32>.and(Some("a"))
    );
    println!("{:?}", Some(4).filter(|x| x % 2 == 1));
    println!("{:?}", Some(1).or(Some(2)));
}

fn case_none_typed() {
    println!("{:?} {}", None::<i32>, None::<i32>.map_or(3, |x| x + 1));
    println!("{:?}", Some(1).zip(None::<char>));
    println!("{:?}", Ok::<i32, ()>(3));
    println!("{:?}", Err::<i32, String>("a".into()));
}

fn case_opt_eq() {
    let a = Some("x".to_string());
    println!(
        "{} {}",
        a == Some("x".to_string()),
        a.as_deref() == Some("x")
    );
    println!("{}", a.is_none());
}

fn case_opt_unwrap_unchecked_ish() {
    let o = Some(3);
    let Some(x) = o else { panic!("no") };
    println!("{}", x);
    if let Some(x) = o.filter(|n| *n > 1) {
        println!("{}", x);
    }
}

fn case_opt_cloned_string() {
    let v = vec!["a".to_string()];
    let s: Option<String> = v.first().cloned();
    println!("{:?}", s);
    let t = v.iter().max().cloned().unwrap_or_default();
    println!("{}", t);
}

fn case_opt_map_method() {
    let o = Some("  x ".to_string());
    println!("{:?}", o.as_deref().map(str::trim));
    println!("{:?}", o.map(|s| s.trim().to_string()));
}

fn case_opt_is_some_and_ref() {
    let o = Some("abc".to_string());
    println!("{}", o.as_ref().is_some_and(|s| s.len() == 3));
    println!("{:?}", o);
}

fn case_res_flatten() {
    let r: Result<Result<i32, String>, String> = Ok(Ok(2));
    println!("{:?}", r.and_then(|x| x));
}

fn case_res_map_or() {
    let r: Result<i32, String> = Ok(2);
    println!(
        "{} {}",
        r.clone().map_or(0, |x| x + 1),
        r.map_or_else(|e| e.len() as i32, |x| x)
    );
}

fn case_res_and_or() {
    let r: Result<i32, String> = Ok(2);
    let e: Result<i32, String> = Err("e".into());
    println!(
        "{:?} {:?} {:?}",
        r.clone().and(e.clone()),
        e.clone().or(r.clone()),
        e.unwrap_or_else(|m| m.len() as i32)
    );
}

fn main() {
    case_transpose_opt();
    case_transpose_res();
    case_transpose_parse();
    case_transpose_question();
    case_is_err_and();
    case_is_ok_and();
    case_is_some_and();
    case_opt_inspect();
    case_res_inspect();
    case_opt_zip_xor();
    case_opt_unzip();
    case_get_or_insert_with();
    case_opt_insert();
    case_take_if();
    case_take_if_str();
    case_opt_replace();
    case_map_or_else();
    case_or_else();
    case_opt_for();
    case_opt_copied();
    case_as_deref();
    case_as_deref_res();
    case_as_deref_match();
    case_as_deref_mut();
    case_as_mut();
    case_res_as_mut();
    case_flat_map_ok();
    case_flat_map_opt();
    case_flat_map_res();
    case_flatten_opts();
    case_flatten_res();
    case_opt_cmp();
    case_opt_partial_cmp();
    case_res_cmp();
    case_res_copied();
    case_res_ok_err();
    case_expect_err();
    case_res_unwrap_or_default();
    case_get_or_insert_default();
    case_opt_flatten();
    case_opt_unwrap_or_else();
    case_opt_ok_or();
    case_opt_sum();
    case_res_sum();
    case_opt_collect();
    case_opt_and();
    case_none_typed();
    case_opt_eq();
    case_opt_unwrap_unchecked_ish();
    case_opt_cloned_string();
    case_opt_map_method();
    case_opt_is_some_and_ref();
    case_res_flatten();
    case_res_map_or();
    case_res_and_or();
}
