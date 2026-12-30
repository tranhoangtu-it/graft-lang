use std::time::Duration;

fn the_longest() {
    println!(
        "{} {} {:?}",
        Duration::MAX.as_secs(),
        Duration::MAX.subsec_nanos(),
        Duration::MAX
    );
    let d = Duration::from_secs(u64::MAX);
    println!("{} {} {}", d.as_millis(), d.as_micros(), d.as_nanos());
    println!("{:?} {:?}", d, Duration::from_millis(u64::MAX));
    println!(
        "{:?} {:?}",
        Duration::from_micros(u64::MAX),
        Duration::from_nanos(u64::MAX)
    );
    println!("{}", Duration::from_nanos(u64::MAX).as_secs_f64());
}

fn added_and_divided() {
    let a = Duration::from_secs(u64::MAX);
    println!(
        "{:?} {:?}",
        a.checked_add(Duration::from_secs(1)),
        a.checked_add(Duration::from_millis(5))
    );
    println!(
        "{:?}",
        a.checked_add(Duration::from_millis(999))
            .and_then(|x| x.checked_add(Duration::from_millis(1)))
    );
    println!("{:?}", a.saturating_add(a));
    println!(
        "{:?} {:?}",
        Duration::from_secs(5).checked_sub(Duration::from_millis(5001)),
        a - Duration::from_nanos(1)
    );
    println!("{}", a > Duration::from_secs(1));
    println!("{:?} {:?}", a / 3, Duration::from_secs(1 << 63) / 7);
    println!("{:?}", Duration::from_secs(3) * 4000000000);
    println!("{:?}", Duration::new(1, 4_000_000_000));
}

fn from_seconds() {
    println!(
        "{:?} {:?} {:?}",
        Duration::from_secs_f64(1.5),
        Duration::from_secs_f64(1e19),
        Duration::from_secs_f64(0.000001)
    );
    println!(
        "{} {}",
        Duration::from_secs_f64(1.0 / 3.0).as_secs_f32(),
        Duration::from_millis(1500).as_secs_f32()
    );
    println!(
        "{} {}",
        Duration::from_millis(2500).as_secs_f64(),
        Duration::from_millis(1).as_secs_f64()
    );
    println!(
        "{:?} {:?}",
        Duration::from_micros(1500),
        Duration::from_nanos(999)
    );
    println!("{:.2?} {:?}", Duration::from_millis(1234), Duration::ZERO);
}

fn main() {
    the_longest();
    added_and_divided();
    from_seconds();
}
