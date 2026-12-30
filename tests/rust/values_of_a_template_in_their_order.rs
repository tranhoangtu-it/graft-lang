// The values of a template are worked out in the order they stand in, wherever the text has them and
// however often.

fn f(x: i32) -> i32 {
    println!("f{}", x);
    x
}
fn case_p1() {
    println!("{1} {0}", f(1), f(2));
}

fn f1(x: i32) -> i32 {
    println!("f1{}", x);
    x
}
fn case_p2() {
    println!("{a} {b}", b = f1(3), a = f1(4));
}

fn f2(x: i32) -> i32 {
    println!("f2{}", x);
    x
}
fn case_p3() {
    println!("{} {b} {}", f2(1), f2(2), b = f2(3));
}

fn case_p4() {
    let a = [1, 2];
    let i = 1;
    println!("{1} {0} {1}", a[i], a.len());
    println!("{0} {1} {0}", i + 1, i);
}

fn case_p5() {
    let s = "x".to_string();
    println!("{1} {0}", s.len(), s.to_uppercase());
    println!("{x} {y}", y = s.len(), x = s.repeat(2));
}

fn case_p6() {
    println!("{0:?} {0}", "a");
    println!("{0:>1$}", 5, 6);
    println!("{:>1$} {}", 5, 6);
}

fn f6(x: i32) -> i32 {
    println!("f6{}", x);
    x
}
fn case_p7() {
    println!("{1} {0} {1}", f6(1), f6(2));
    println!("{0:>4}|{0:<4}|{1:?}", 5, "a");
    let s = format!("{b:?}-{a:03}", a = f6(5), b = Some(f6(6)));
    println!("{}", s);
}

fn next(n: &mut i32) -> i32 {
    *n += 1;
    *n
}
fn case_p8() {
    let mut n = 0;
    let a = next(&mut n);
    println!("{1} {0}", a, next(&mut n));
    println!("{}", n);
}

fn main() {
    case_p1();
    case_p2();
    case_p3();
    case_p4();
    case_p5();
    case_p6();
    case_p7();
    case_p8();
}
