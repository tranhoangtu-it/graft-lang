use std::collections::{BTreeMap, HashMap, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Status { Pending, Running, Done }

#[derive(Debug, Clone)]
struct Task { id: usize, name: String, duration: u32, deps: Vec<usize>, status: Status }

struct Scheduler { tasks: BTreeMap<usize, Task>, log: Vec<String> }

impl Scheduler {
    fn new(tasks: Vec<Task>) -> Self {
        Self { tasks: tasks.into_iter().map(|t| (t.id, t)).collect(), log: Vec::new() }
    }
    fn order(&self) -> Result<Vec<usize>, String> {
        let mut indegree: HashMap<usize, usize> = self.tasks.keys().map(|&k| (k, 0)).collect();
        let mut out: HashMap<usize, Vec<usize>> = HashMap::new();
        for (id, t) in &self.tasks {
            for d in &t.deps {
                if !self.tasks.contains_key(d) { return Err(format!("task {} needs unknown {}", id, d)); }
                *indegree.get_mut(id).unwrap() += 1;
                out.entry(*d).or_insert_with(Vec::new).push(*id);
            }
        }
        let mut ready: VecDeque<usize> = {
            let mut v: Vec<_> = indegree.iter().filter(|(_, &n)| n == 0).map(|(&k, _)| k).collect();
            v.sort_unstable();
            v.into()
        };
        let mut order = vec![];
        while let Some(id) = ready.pop_front() {
            order.push(id);
            if let Some(next) = out.get(&id) {
                for n in next {
                    let e = indegree.entry(*n).or_insert(0);
                    *e -= 1;
                    if *e == 0 { ready.push_back(*n); }
                }
            }
        }
        if order.len() == self.tasks.len() { Ok(order) } else { Err("cycle detected".to_string()) }
    }
    fn run(&mut self) -> Result<u32, String> {
        let mut clock = 0;
        for id in self.order()? {
            let task = self.tasks.get_mut(&id).ok_or_else(|| format!("no task {id}"))?;
            task.status = Status::Running;
            clock += task.duration;
            task.status = Status::Done;
            self.log.push(format!("{:>4} {}", clock, task.name));
        }
        Ok(clock)
    }
}

fn task(id: usize, name: &str, duration: u32, deps: &[usize]) -> Task {
    Task { id, name: name.to_string(), duration, deps: deps.to_vec(), status: Status::Pending }
}

fn main() {
    let mut s = Scheduler::new(vec![task(1, "design", 5, &[]), task(2, "build", 8, &[1]), task(3, "docs", 2, &[1]), task(4, "ship", 1, &[2, 3])]);
    println!("{:?}", s.run());
    println!("{}", s.log.join("\n"));
    println!("{}", s.tasks.values().all(|t| t.status == Status::Done));
    println!("{}", Status::Pending < Status::Running);
    let bad = Scheduler::new(vec![task(1, "a", 1, &[2]), task(2, "b", 1, &[1])]);
    println!("{:?}", bad.order());
    let bad = Scheduler::new(vec![task(1, "a", 1, &[9])]);
    println!("{:?}", bad.order());
    println!("{:#?}", s.tasks.get(&4));
}
