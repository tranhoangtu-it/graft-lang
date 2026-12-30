use std::cell::{Cell, RefCell};

// Several places at once that `index_mut` of the program gives.
fn main() {
    two_fields();
    a_grid();
    with_a_variable();
    then_through_a_name();
    in_a_method();
    after_a_name();
    an_array();
}

struct PTwoFields {
    a: i32,
    b: i32,
}
impl std::ops::Index<usize> for PTwoFields {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl std::ops::IndexMut<usize> for PTwoFields {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i == 0 {
            &mut self.a
        } else {
            &mut self.b
        }
    }
}
fn two_fields() {
    let mut r = PTwoFields { a: 1, b: 2 };
    (r[0], r[1]) = (r[1], r[0]);
    println!("{} {}", r.a, r.b);
}

struct GAGrid {
    d: Vec<i32>,
    w: usize,
}
impl std::ops::Index<(usize, usize)> for GAGrid {
    type Output = i32;
    fn index(&self, p: (usize, usize)) -> &i32 {
        &self.d[p.0 * self.w + p.1]
    }
}
impl std::ops::IndexMut<(usize, usize)> for GAGrid {
    fn index_mut(&mut self, p: (usize, usize)) -> &mut i32 {
        &mut self.d[p.0 * self.w + p.1]
    }
}
fn a_grid() {
    let mut g = GAGrid {
        d: vec![1, 2, 3, 4],
        w: 2,
    };
    (g[(0, 0)], g[(1, 1)]) = (g[(1, 1)], g[(0, 0)]);
    println!("{:?}", g.d);
}

struct PWithAVariable {
    a: i32,
    b: i32,
}
impl std::ops::Index<usize> for PWithAVariable {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl std::ops::IndexMut<usize> for PWithAVariable {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i == 0 {
            &mut self.a
        } else {
            &mut self.b
        }
    }
}
fn with_a_variable() {
    let mut r = PWithAVariable { a: 1, b: 2 };
    let x;
    (r[1], x) = (9, 3);
    println!("{} {} {}", r.a, r.b, x);
}

struct PThenThroughAName {
    a: i32,
    b: i32,
}
impl std::ops::Index<usize> for PThenThroughAName {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl std::ops::IndexMut<usize> for PThenThroughAName {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i == 0 {
            &mut self.a
        } else {
            &mut self.b
        }
    }
}
fn then_through_a_name() {
    let mut r = PThenThroughAName { a: 1, b: 2 };
    (r[0], r[1]) = (r[1], r[0]);
    let q = &mut r;
    q[0] += 1;
    println!("{} {}", r.a, r.b);
}

struct PInAMethod {
    a: i32,
    b: i32,
}
impl std::ops::Index<usize> for PInAMethod {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl std::ops::IndexMut<usize> for PInAMethod {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i == 0 {
            &mut self.a
        } else {
            &mut self.b
        }
    }
}
struct HInAMethod {
    p: PInAMethod,
}
impl HInAMethod {
    fn turn(&mut self) {
        (self.p[0], self.p[1]) = (self.p[1], self.p[0]);
    }
}
fn in_a_method() {
    let mut h = HInAMethod {
        p: PInAMethod { a: 1, b: 2 },
    };
    h.turn();
    println!("{} {}", h.p.a, h.p.b);
    let mut o = Some(h.p);
    if let Some(z) = o.as_mut() {
        (z[0], z[1]) = (8, 9);
    }
    println!("{}", o.unwrap().b);
}

struct PAfterAName {
    a: i32,
    b: i32,
}
impl std::ops::Index<usize> for PAfterAName {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        if i == 0 {
            &self.a
        } else {
            &self.b
        }
    }
}
impl std::ops::IndexMut<usize> for PAfterAName {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        if i == 0 {
            &mut self.a
        } else {
            &mut self.b
        }
    }
}
fn after_a_name() {
    let mut r = PAfterAName { a: 1, b: 2 };
    let q = &mut r;
    q[0] <<= 3;
    println!("{}", q.b);
    (r[0], r[1]) = (r[1], r[0]);
    println!("{:?}", r.b);
}

struct Ring6 {
    b: [i32; 4],
    h: usize,
}
impl std::ops::Index<usize> for Ring6 {
    type Output = i32;
    fn index(&self, i: usize) -> &i32 {
        &self.b[i]
    }
}
impl std::ops::IndexMut<usize> for Ring6 {
    fn index_mut(&mut self, i: usize) -> &mut i32 {
        &mut self.b[i]
    }
}
fn an_array() {
    let mut r = Ring6 {
        b: [1, 2, 3, 4],
        h: 3,
    };
    (r[0], r[1]) = (r[1], r[0]);
    println!("{:?} {}", r.b, r.h);
}
