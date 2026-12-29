fn longest_increasing<T: Ord + Copy>(seq: &[T]) -> Vec<T> {
    let mut tails: Vec<usize> = Vec::new();
    let mut back: Vec<Option<usize>> = vec![None; seq.len()];

    for (i, x) in seq.iter().enumerate() {
        let pos = tails.partition_point(|&t| seq[t] < *x);
        if pos > 0 {
            back[i] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(i);
        } else {
            tails[pos] = i;
        }
    }

    let mut out: Vec<T> = std::iter::successors(tails.last().copied(), |&i| back[i])
        .map(|i| seq[i])
        .collect();
    out.reverse();
    out
}

#[derive(Debug, Clone, Copy)]
struct Job {
    start: u32,
    end: u32,
    pay: u64,
}

fn best_schedule(jobs: &mut [Job]) -> (u64, Vec<Job>) {
    jobs.sort_unstable_by_key(|j| (j.end, j.start));
    let mut best = vec![0u64; jobs.len() + 1];
    let compatible: Vec<usize> = jobs
        .iter()
        .map(|j| jobs.partition_point(|other| other.end <= j.start))
        .collect();

    for i in 0..jobs.len() {
        best[i + 1] = best[i].max(best[compatible[i]] + jobs[i].pay);
    }

    let mut chosen = vec![];
    let mut i = jobs.len();
    while i > 0 {
        if best[i] == best[i - 1] {
            i -= 1;
        } else {
            chosen.push(jobs[i - 1]);
            i = compatible[i - 1];
        }
    }
    chosen.reverse();
    (best[jobs.len()], chosen)
}

fn main() {
    let numbers = [10, 22, 9, 33, 21, 50, 41, 60, 80, 1, 2, 3];
    let lis = longest_increasing(&numbers);
    println!("lis length {}: {:?}", lis.len(), lis);

    let letters: Vec<char> = "thequickbrownfox".chars().collect();
    let word: String = longest_increasing(&letters).into_iter().collect();
    println!("increasing letters: {word}");

    let mut jobs: Vec<Job> = [(1, 4, 50), (3, 5, 20), (0, 6, 100), (4, 7, 70), (5, 9, 60), (7, 8, 30), (8, 11, 90)]
        .into_iter()
        .map(|(start, end, pay)| Job { start, end, pay })
        .collect();
    let (total, chosen) = best_schedule(&mut jobs);
    println!("best pay {total}");
    for j in chosen {
        println!("  [{:>2}, {:>2}) {}", j.start, j.end, j.pay);
    }
}
