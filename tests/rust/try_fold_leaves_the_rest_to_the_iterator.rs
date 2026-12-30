fn main() {
    let v = vec![1, 2, 3, 4, 5, 6];
    let mut it = v.iter();
    let a: Option<i32> = it
        .by_ref()
        .try_fold(0, |a, x| if *x == 3 { None } else { Some(a + x) });
    println!("{a:?} {:?}", it.next());
    let mut it = v.iter().map(|x| x * 2);
    let a: Result<i32, i32> = it
        .by_ref()
        .try_fold(0, |a, x| if x == 6 { Err(x) } else { Ok(a + x) });
    println!("{a:?} {:?}", it.next());
    let mut it = v.iter();
    let a = it.try_fold(0i32, |a, x| if *x == 3 { None } else { Some(a + x) });
    println!("{a:?} {:?}", it.next());
    let mut it = v.iter();
    let a = it.try_for_each(|x| if *x == 4 { Err(*x) } else { Ok(()) });
    println!("{a:?} {:?} {:?}", it.next(), it.next());
    let mut it = v.clone().into_iter();
    let a = it
        .by_ref()
        .take(3)
        .try_for_each(|x| if x == 2 { Err(x) } else { Ok(()) });
    println!("{a:?} {:?}", it.next());
    let mut c = "12ab".chars();
    let n = c.try_fold(0, |n, c| c.to_digit(10).map(|d| n * 10 + d));
    println!("{n:?} {:?}", c.as_str());
}
