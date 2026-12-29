#[derive(Clone, Debug)]
enum Op { Add(usize, i64), Sub(usize, i64), Set { at: usize, to: i64 }, Say(String), Shout(String), End }
struct M { out: String, names: Vec<String>, v: Vec<i64> }
impl M {
    fn name(&self) -> String { self.names.join("+") }
    fn run(&mut self, op: &Op) {
        match op {
            Op::Add(i, x) | Op::Sub(i, x) if *x > 100 => { self.out += &format!("too much for {i}\n"); }
            Op::Add(i, x) | Op::Sub(i, x) => {
                let by = if let Op::Add(..) = op { *x } else { -*x };
                self.v[*i] += by;
                self.out += &format!("{} is {}\n", self.names[*i], self.v[*i]);
            }
            Op::Set { at, to } => self.v[*at] = *to,
            Op::Say(s) | Op::Shout(s) => { self.out += s; self.out += &self.name(); self.out += "\n"; }
            Op::End => { let twice = self.out.len(); self.out += &format!("{twice}\n"); }
        }
    }
}
fn main() {
    let mut m = M { out: String::new(), names: vec!["a".into(), "b".into()], v: vec![1, 2] };
    let all = [Op::Add(0, 5), Op::Sub(1, 7), Op::Add(1, 101), Op::Set { at: 0, to: 9 }, Op::Add(0, 1), Op::Say("hey ".into()), Op::Shout("HO ".into()), Op::End];
    for op in &all { m.run(op); }
    print!("{}", m.out);
    let mut s = String::from("ab");
    s = s.clone() + &s + "-" + &s; println!("{s}");
    let t = s.clone(); s += &t; s += &t[1..3]; println!("{s}");
    let mut levels: Vec<(i64, i64, usize)> = Vec::new();
    for (price, qty) in [(5, 1), (5, 2), (7, 3), (7, 1), (5, 4)] {
        match levels.last_mut() {
            Some(level) if level.0 == price => { level.1 += qty; level.2 += 1; }
            _ => levels.push((price, qty, 1)),
        }
    }
    println!("{:?}", levels);
    let mut text = String::new();
    for i in 0..200000 { m.v[0] = i; text += &format!("{}{}", m.names[0], m.v[0] % 10); }
    println!("{}", text.len());
}
