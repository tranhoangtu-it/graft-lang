// Lengths of time from and to numbers with a point, multiplied, divided, compared and added up, and
// moments moved by them.
use std::time::Duration;
use std::time::Instant;

fn case_dur_from() {
    println!(
        "{:?} {:?} {:?}",
        Duration::from_secs_f64(1.5),
        Duration::from_secs_f32(0.25),
        Duration::from_secs_f64(2.7)
    );
    println!("{:?}", Duration::from_secs_f32(2.7));
    println!("{:?}", Duration::from_secs_f64(0.0000000015));
}

fn case_dur_mul() {
    let d = Duration::from_millis(1500);
    println!("{:?} {:?} {:?}", d * 3, 3 * d, d / 2);
    println!("{:?} {:?}", d.mul_f64(1.5), d.div_f64(2.0));
    println!("{:?} {:?}", d.mul_f32(1.5), d.div_f32(2.0));
}

fn case_dur_checked() {
    let d = Duration::from_secs(5);
    println!(
        "{:?} {:?} {:?}",
        d.checked_mul(2),
        Duration::MAX.checked_mul(2),
        d.checked_div(0)
    );
    println!(
        "{:?} {:?}",
        d.checked_div(2),
        d.checked_sub(Duration::from_secs(9))
    );
    println!("{:?}", d.checked_add(Duration::from_millis(1)));
}

fn case_dur_ratio() {
    let a = Duration::from_secs(5);
    let b = Duration::from_secs(2);
    println!("{} {}", a.div_duration_f64(b), a.div_duration_f32(b));
    println!("{:?} {:?}", a.abs_diff(b), b.abs_diff(a));
}

fn case_dur_sum() {
    let v = vec![Duration::from_secs(1), Duration::from_millis(500)];
    let s: Duration = v.iter().sum();
    println!("{:?}", s);
    println!("{:?}", v.iter().sum::<Duration>());
    println!("{:?}", v.iter().copied().sum::<Duration>() / 2);
    println!("{:?}", v.iter().max());
}

fn case_dur_parts() {
    let d = Duration::new(3, 250_000_000);
    println!(
        "{} {} {} {}",
        d.as_secs_f32(),
        d.as_secs_f64(),
        d.subsec_nanos(),
        d.subsec_millis()
    );
    println!("{} {} {}", d.as_millis(), d.as_micros(), d.as_nanos());
    println!(
        "{:?} {} {}",
        Duration::ZERO,
        Duration::ZERO.is_zero(),
        d.is_zero()
    );
    println!("{:?}", d.saturating_sub(Duration::from_secs(9)));
}

fn case_dur_cmp() {
    let a = Duration::from_secs(1);
    let b = Duration::from_millis(999);
    println!(
        "{} {} {:?}",
        a > b,
        a == Duration::from_millis(1000),
        a.cmp(&b)
    );
    println!("{:?}", a.max(b));
    let mut c = a;
    c += b;
    c -= Duration::from_nanos(1);
    println!("{:?}", c);
    c *= 2;
    println!("{:?}", c);
    c /= 4;
    println!("{:?}", c);
    println!("{:?}", Duration::default());
}

fn case_dur_as_ms_f() {
    let d = Duration::from_micros(1234567);
    println!(
        "{:.3} {:?} {:?}",
        d.as_secs_f64() * 1000.0,
        d,
        Duration::from_micros(15)
    );
    println!("{:.1?} {:.2?}", d, Duration::from_nanos(1555));
}

fn case_dur_consts() {
    const T: Duration = Duration::from_millis(250);
    println!("{:?}", T);
    println!("{}", T.as_millis() as u64 * 4);
}

fn case_instant_ops() {
    let a = Instant::now();
    let b = a + Duration::from_secs(1);
    println!("{:?} {:?}", b - a, b.duration_since(a));
    println!("{:?} {}", a.checked_duration_since(b), a < b);
    println!("{:?}", a.saturating_duration_since(b));
    let mut c = a;
    c += Duration::from_secs(2);
    println!("{:?}", c - a);
    println!("{:?}", b - Duration::from_secs(1) == a);
    println!("{}", a.elapsed() < Duration::from_secs(5));
    println!("{:?}", a.checked_add(Duration::from_secs(3)).map(|x| x - a));
}

fn main() {
    case_dur_from();
    case_dur_mul();
    case_dur_checked();
    case_dur_ratio();
    case_dur_sum();
    case_dur_parts();
    case_dur_cmp();
    case_dur_as_ms_f();
    case_dur_consts();
    case_instant_ops();
}
