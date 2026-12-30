fn main() {
    let v = vec!["x", "y", "z"];
    let mut it = v.iter();
    println!("{1:?} {0:?}", it.next(), it.next());
    let mut s = vec![1, 2, 3, 4, 5, 6];
    println!("{b} {a}", a = s.pop().unwrap(), b = s.pop().unwrap());
    println!("{b:?} {a:?} {c}", a = s.pop(), b = s.pop(), c = s.len());
    let mut w = "a b c".split(' ');
    let line = format!("{second}-{first}", first = w.next().unwrap(), second = w.next().unwrap());
    println!("{line}");
    println!("{0} of {0}", s.len());
    println!("{n} of {n}", n = s.len());
    let name = "n";
    println!("{name}: {0} of {0}", s.len());
    println!("{name}: {n} of {n} {name}", n = s.iter().max().unwrap());
    println!("{name}: {m:?} {m:?}", m = s.iter().max());
    println!("{m:?} {m:?}", m = v.iter().max());
}
