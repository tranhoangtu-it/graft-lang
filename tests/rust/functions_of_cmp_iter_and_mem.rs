// What `std::cmp`, `std::iter`, `std::mem` and `std::env` have, and comparisons by their names.
use std::cmp;
use std::cmp::Ordering;
use std::mem;
use std::mem::size_of;

fn case_cmp_max_by() {
    println!(
        "{} {}",
        cmp::max_by(1.5f64, 2.5, |a: &f64, b: &f64| a.partial_cmp(b).unwrap()),
        cmp::min_by(1.5f64, 2.5, |a: &f64, b: &f64| a.partial_cmp(b).unwrap())
    );
    println!(
        "{} {}",
        cmp::max_by_key(-3, 2, |x: &i32| x.abs()),
        cmp::min_by_key(-3, 2, |x: &i32| x.abs())
    );
    println!("{} {}", cmp::max(1, 2), cmp::min("a", "b"));
}

fn case_method_cmps() {
    println!(
        "{} {} {} {} {} {}",
        1.lt(&2),
        1.le(&1),
        1.gt(&2),
        2.ge(&2),
        1.ne(&2),
        1.eq(&1)
    );
    println!("{} {}", "a".lt("b"), 1.5f64.ge(&1.5));
    let v = vec![1, 2];
    println!("{}", v.lt(&vec![1, 3]));
}

fn case_opt_lt_none() {
    println!(
        "{} {} {}",
        Some(5) < None,
        Some(5) > None,
        None::<i32> == None
    );
    println!("{:?}", Some(2).partial_cmp(&Some(1)));
}

fn case_mem_size() {
    println!(
        "{} {} {} {} {}",
        size_of::<i32>(),
        size_of::<u8>(),
        std::mem::size_of::<f64>(),
        mem::size_of::<u128>(),
        size_of::<char>()
    );
    println!("{} {}", size_of::<usize>(), size_of::<bool>());
}

fn case_env_vars() {
    let n = std::env::vars().count();
    println!("{}", n > 0);
    println!(
        "{}",
        std::env::vars().any(|(k, _)| k.to_uppercase() == "PATH")
    );
    println!("{:?}", std::env::var("NO_SUCH_VAR_X").is_err());
    println!(
        "{:?}",
        std::env::var("NO_SUCH_VAR_X").unwrap_or_else(|_| "none".to_string())
    );
}

fn case_repeat_n() {
    let v: Vec<String> = std::iter::repeat_n("a".to_string(), 2).collect();
    println!("{:?}", v);
    println!("{}", std::iter::repeat_n(2, 5).product::<i32>());
}

fn case_successors_pow() {
    for x in std::iter::successors(Some(1), |x| Some(x * 3)).take_while(|x| *x < 100) {
        print!("{} ", x);
    }
    println!();
}

fn case_ordering_fns() {
    println!(
        "{:?} {:?} {} {}",
        1.cmp(&2).reverse(),
        Ordering::Equal.then(Ordering::Less),
        1.cmp(&2).is_lt(),
        Ordering::Equal.is_eq()
    );
    println!("{:?}", (1, 2).cmp(&(1, 1)).then_with(|| Ordering::Greater));
    println!("{} {}", 2.cmp(&1).is_ge(), 2.cmp(&1).is_ne());
}

fn case_clamp_fns() {
    println!(
        "{} {} {}",
        5.clamp(1, 3),
        (-1.5f64).clamp(-1.0, 1.0),
        'z'.clamp('a', 'f')
    );
    println!("{}", std::cmp::Ord::max(1, 2));
}

fn main() {
    case_cmp_max_by();
    case_method_cmps();
    case_opt_lt_none();
    case_mem_size();
    case_env_vars();
    case_repeat_n();
    case_successors_pow();
    case_ordering_fns();
    case_clamp_fns();
}
