mod m1 {
    use std::ops::Add;
    #[derive(Debug, Clone, Copy)]
    pub struct N(pub i32);
    impl Add for N {
        type Output = N;
        fn add(self, o: N) -> N {
            N(self.0 + o.0)
        }
    }
    impl PartialEq for N {
        fn eq(&self, o: &N) -> bool {
            self.0 % 10 == o.0 % 10
        }
    }
}
mod m2 {
    use std::ops::Add;
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct N(pub i32);
    impl Add<super::m1::N> for N {
        type Output = N;
        fn add(self, o: super::m1::N) -> N {
            N(self.0 * o.0)
        }
    }
    impl Add for N {
        type Output = N;
        fn add(self, o: N) -> N {
            N(self.0 - o.0)
        }
    }
}
fn main() {
    println!(
        "{:?} {:?} {:?}",
        m1::N(1) + m1::N(2),
        m2::N(3) + m1::N(4),
        m2::N(3) + m2::N(4)
    );
    println!("{} {}", m1::N(1) == m1::N(11), m2::N(1) == m2::N(11));
}
