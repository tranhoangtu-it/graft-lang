#[derive(Clone, Copy, Debug, PartialEq)] enum St { Idle, Run { left: u8 }, Done }
fn a(s: St) -> St { match s { St::Idle => s, St::Run { .. } => s, d @ St::Done => d } }
fn b(s: Option<i32>) -> i32 { match s { Some(x) => x, n @ None => n.unwrap_or(4) } }
fn c(s: St) -> St { match s { x @ St::Run { left: 1 } => x, x @ St::Run { .. } => x, y @ (St::Done | St::Idle) => y } }
fn main() { println!("{:?} {} {:?}", a(St::Done), b(None), c(St::Idle)); }
