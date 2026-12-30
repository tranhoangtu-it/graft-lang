// One variant holds a wrapper with a `drop` of its own, another one what is in such a wrapper.
use std::rc::Rc;

struct Conn(i64);

impl Drop for Conn {
    fn drop(&mut self) {
        println!("close {}", self.0);
    }
}

struct Session {
    conn: Conn,
}

impl Drop for Session {
    fn drop(&mut self) {
        println!("log out of {}", self.conn.0);
    }
}

struct Lease {
    of: Rc<Conn>,
}

impl Drop for Lease {
    fn drop(&mut self) {
        println!("the lease is over");
    }
}

enum Slot {
    Leased(Lease),
    Free(Rc<Conn>),
}

fn login(n: i64) -> Result<Session, Conn> {
    let conn = Conn(n);
    if n % 2 == 0 {
        Ok(Session { conn })
    } else {
        Err(conn)
    }
}

fn main() {
    for n in 1..3 {
        match login(n) {
            Ok(s) => println!("in {}", s.conn.0),
            Err(c) => println!("failed {}", c.0),
        }
    }
    let kept = match login(5) {
        Ok(_) => None,
        Err(c) => Some(c),
    };
    println!("kept {}", kept.is_some());
    let conn = Rc::new(Conn(7));
    for slot in [Slot::Free(conn.clone()), Slot::Leased(Lease { of: conn.clone() })] {
        match slot {
            Slot::Leased(l) => println!("leased {}", l.of.0),
            Slot::Free(r) => println!("free {} {}", r.0, Rc::strong_count(&r)),
        }
        println!("{}", Rc::strong_count(&conn));
    }
    if let Slot::Free(r) = Slot::Free(Rc::new(Conn(8))) {
        println!("free {}", r.0);
        drop(r);
        println!("let go");
    }
    println!("end");
}
