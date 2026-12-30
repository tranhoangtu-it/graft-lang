fn main() {
    let rows = vec!["1,2", "3,x", "5,6"];
    for r in rows.iter().map(|l| l.split(',').map(|x| x.parse::<i64>().unwrap()).collect::<Vec<_>>()).take(1) {
        println!("{r:?}");
    }
    let one = rows.iter().map(|l| { let n = l.len(); l.split(',').take(n).map(|x| x.parse::<i64>().unwrap()).collect::<Vec<_>>() }).next();
    println!("{one:?}");
    let all: Vec<i64> = rows.iter().flat_map(|l| l.split(',').filter_map(|x| x.parse::<i64>().ok())).collect();
    println!("{all:?}");
    let some: Vec<i64> = rows.iter().flat_map(|l| l.split(',').filter_map(|x| x.parse::<i64>().ok()).collect::<Vec<_>>()).take(2).collect();
    println!("{some:?}");
}
