fn side(v: &mut Vec<i32>, r: bool) -> bool {
    v.push(1);
    r
}
fn main() {
    let mut log = vec![];
    let a = side(&mut log, false) & side(&mut log, true);
    let b = side(&mut log, true) | side(&mut log, false);
    let c = true ^ side(&mut log, true);
    let mut ok = true;
    ok &= side(&mut log, false);
    ok |= log.len() > 3;
    ok ^= a;
    let all = [1, 2, 3].iter().fold(true, |acc, x| acc & (*x > 0));
    let flags = [true, false, true];
    let any = flags.iter().fold(false, |a, b| a | *b);
    println!("{a} {b} {c} {ok} {all} {any} {}", log.len());
    println!("{} {} {}", true & false, true | false, true ^ true);
    println!("{} {}", !(a | b) & c, (1 < 2) & (2 < 3) | false);
}
