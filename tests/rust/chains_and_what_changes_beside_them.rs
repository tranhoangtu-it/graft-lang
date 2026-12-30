// A chain can go through one field while a function of it changes another one, and a loop can change
// the list whose copy it goes through.
struct Shop {
    prices: Vec<i32>,
    asked: i32,
}

impl Shop {
    fn first_over(&mut self, k: i32) -> Option<i32> {
        self.prices.iter().inspect(|_| self.asked += 1).copied().find(|p| *p > k)
    }

    fn share(&mut self) -> Option<i32> {
        self.prices.iter().map(|x| { self.asked += 1; 60 / x }).find(|x| *x < 7)
    }
}

fn main() {
    let mut shop = Shop { prices: vec![3, 9, 20, 30], asked: 0 };
    println!("{:?} {:?} {}", shop.first_over(8), shop.share(), shop.asked);
    let r = shop.prices.iter().map(|p| { shop.asked += 1; p * 2 }).find(|p| *p > 10);
    println!("{r:?} {}", shop.asked);

    let mut v = vec![3, 1, 2];
    for x in v.clone().iter().map(|x| 6 / x) {
        v.push(x);
    }
    for x in v.to_vec().into_iter().map(|x| 12 / x).filter(|x| *x > 5) {
        v.push(x);
    }
    for x in vec![v[0], v[1]].into_iter().map(|x| 9 / x) {
        v.push(x);
    }
    for i in (0..v.len()).map(|i| 5 / (i as i32 + 1)) {
        v.push(i);
    }
    println!("{v:?}");

    let graph: Vec<Vec<usize>> = vec![vec![1, 2], vec![3], vec![3, 4], vec![5], vec![5], vec![]];
    let mut seen = vec![false; 6];
    let mut frontier = vec![0];
    seen[0] = true;
    let mut depth = 0;
    while !frontier.is_empty() {
        println!("{depth} {frontier:?}");
        for next in std::mem::take(&mut frontier).into_iter().flat_map(|n| graph[n].clone()) {
            if !seen[next] {
                seen[next] = true;
                frontier.push(next);
            }
        }
        depth += 1;
    }
    println!("{:?}", (1..).take(5).collect::<Vec<i32>>().iter().map(|t| 100 / t).find(|p| *p < 40));
    let all = v.iter().take(3).inspect(|x| println!("see {x}")).collect::<Vec<_>>();
    println!("{:?}", all.into_iter().map(|x| 100 / x).take(2).collect::<Vec<i32>>());
}
