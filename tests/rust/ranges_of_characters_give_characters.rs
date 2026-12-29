fn main() {
    let s: String = ('a'..='e').collect();
    let t = ('a'..'e')
        .map(|c| c.to_ascii_uppercase())
        .collect::<String>();
    println!("{s} {t}");
    for c in 'x'..='z' {
        print!("{c}");
    }
    for c in ('a'..'d').rev() {
        print!("{}", c);
    }
    println!();
    let v: Vec<char> = ('x'..='z').collect();
    let c = 'q';
    println!(
        "{:?} {} {}",
        v,
        ('a'..='z').contains(&c),
        ('0'..='9').contains(&c)
    );
    let (lo, hi) = ('m', 'p');
    println!("{:?} {}", (lo..hi).collect::<Vec<_>>(), (lo..=hi).count());
    let table: Vec<(char, usize)> = ('a'..='c').zip(1..).collect();
    println!("{:?} {:?}", table, ('a'..='z').nth(25));
    let caesar: String = "abc xyz"
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                (((c as u8 - b'a' + 3) % 26) + b'a') as char
            } else {
                c
            }
        })
        .collect();
    println!(
        "{caesar} {}",
        (b'a'..=b'e').map(|b| b as char).collect::<String>()
    );
    let n = 3;
    for i in 0..n {
        print!("{i}");
    }
    println!();
    println!("{:?}", std::iter::zip(&v, v.iter().skip(1)).count());
    println!(
        "{:?} {:?}",
        v.iter().map(|x| x.to_ascii_uppercase()).collect::<Vec<_>>(),
        std::iter::repeat_n("ab", 2).collect::<Vec<_>>()
    );
}
