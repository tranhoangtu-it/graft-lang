fn main() { let mut v = vec![(1, 2)]; { let (ref mut a, ref b) = v[0]; *a += *b; } println!("{:?}", v); }
