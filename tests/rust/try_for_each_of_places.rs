fn main() {
    let mut v = vec![1, 2, 3];
    let r: Result<(), i32> = v.iter_mut().try_for_each(|x| {
        *x *= 2;
        if *x == 4 {
            Err(*x)
        } else {
            Ok(())
        }
    });
    println!("{r:?} {v:?}");
    let r = v.iter_mut().enumerate().try_for_each(|(i, x)| {
        if i == 2 {
            return None;
        }
        *x += i as i32;
        Some(())
    });
    println!("{r:?} {v:?}");
}
