#[derive(Debug)]
struct N {
    val: i32,
    kids: Vec<N>,
}

fn deepest(mut n: &N) -> (i32, usize) {
    let mut d = 0;
    while let Some(k) = n.kids.last() {
        n = k;
        d += 1;
    }
    (n.val, d)
}

fn path<'a>(mut n: &'a N, way: &[usize]) -> Option<&'a N> {
    for &i in way {
        n = n.kids.get(i)?;
    }
    Some(n)
}

fn bump(mut n: &mut N, way: &[usize]) {
    for &i in way {
        n.val += 1;
        n = &mut n.kids[i];
    }
    n.val += 100;
}

fn main() {
    let mut t = N { val: 1, kids: vec![N { val: 2, kids: vec![] }, N { val: 3, kids: vec![N { val: 4, kids: vec![] }] }] };
    println!("{:?}", deepest(&t));
    println!("{:?}", path(&t, &[1, 0]).map(|n| n.val));
    println!("{:?}", path(&t, &[0, 0]).is_none());
    bump(&mut t, &[1, 0]);
    println!("{:?}", t);
}
