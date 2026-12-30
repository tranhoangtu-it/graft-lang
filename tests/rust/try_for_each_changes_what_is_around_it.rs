fn apply(v: &mut Vec<i32>, f: &mut dyn FnMut(i32) -> Result<(), String>) -> Result<(), String> {
    v.iter().try_for_each(|x| f(*x))
}
struct Bank {
    accounts: Vec<(String, i64)>,
    log: Vec<String>,
}
impl Bank {
    fn deposit(&mut self, name: &str, n: i64) -> Result<(), String> {
        let a = self
            .accounts
            .iter_mut()
            .find(|a| a.0 == name)
            .ok_or_else(|| format!("no {name}"))?;
        a.1 += n;
        self.log.push(format!("{name}+{n}"));
        Ok(())
    }
    fn all(&mut self, ops: &[(&str, i64)]) -> Result<(), String> {
        ops.iter().try_for_each(|(n, x)| self.deposit(n, *x))
    }
    fn total(&self) -> Option<i64> {
        self.accounts
            .iter()
            .map(|a| a.1)
            .try_fold(0i64, |s, x| s.checked_add(x))
    }
}
fn main() {
    let mut b = Bank {
        accounts: vec![("a".into(), 1), ("b".into(), 2)],
        log: vec![],
    };
    println!("{:?}", b.all(&[("a", 5), ("b", 6)]));
    println!(
        "{:?} {:?}",
        b.all(&[("a", 1), ("z", 6), ("b", 1)]),
        b.accounts
    );
    println!("{:?} {:?}", b.total(), b.log);
    let mut n = 0;
    let r = apply(&mut vec![1, 2, 3], &mut |x| {
        n += x;
        if n > 2 {
            Err(format!("at {x}"))
        } else {
            Ok(())
        }
    });
    println!("{r:?} {n}");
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
    let mut m = std::collections::BTreeMap::new();
    m.insert(1, 2);
    m.insert(3, 4);
    let r = m
        .iter()
        .try_for_each(|(k, v)| if k * v > 10 { Err(k + v) } else { Ok(()) });
    println!("{r:?}");
    let r = m.values().try_fold(1i32, |a, v| a.checked_mul(*v));
    println!("{r:?}");
    let r = m.iter().try_fold(String::new(), |s, (k, v)| {
        if *v < 9 {
            Ok::<_, i32>(s + &format!("{k}{v}"))
        } else {
            Err(1)
        }
    });
    println!("{r:?}");
}
