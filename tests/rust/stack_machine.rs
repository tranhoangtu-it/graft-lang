#[derive(Debug, Clone, Copy)]
enum Instr {
    Push(i64),
    Pop,
    Add,
    Sub,
    Mul,
    Div,
    Dup,
    Swap,
    Over,
    Jnz(usize),
    Print,
    Call(usize),
    Ret,
    Halt,
}

#[derive(Debug)]
enum Fault {
    Underflow(usize),
    DivByZero(usize),
    BadAddress(usize),
    StepLimit,
}

#[derive(Default)]
struct Machine {
    stack: Vec<i64>,
    frames: Vec<usize>,
    output: Vec<i64>,
}

impl Machine {
    fn pop(&mut self, pc: usize) -> Result<i64, Fault> {
        self.stack.pop().ok_or(Fault::Underflow(pc))
    }

    fn run(&mut self, program: &[Instr]) -> Result<usize, Fault> {
        let mut pc = 0;
        for steps in 1..=10_000 {
            let instr = *program.get(pc).ok_or(Fault::BadAddress(pc))?;
            let here = pc;
            pc += 1;
            match instr {
                Instr::Push(v) => self.stack.push(v),
                Instr::Pop => drop(self.pop(here)?),
                Instr::Add | Instr::Sub | Instr::Mul | Instr::Div => {
                    let b = self.pop(here)?;
                    let a = self.pop(here)?;
                    let r = match instr {
                        Instr::Add => a.wrapping_add(b),
                        Instr::Sub => a.wrapping_sub(b),
                        Instr::Mul => a.wrapping_mul(b),
                        _ => a.checked_div(b).ok_or(Fault::DivByZero(here))?,
                    };
                    self.stack.push(r);
                }
                Instr::Dup => {
                    let &top = self.stack.last().ok_or(Fault::Underflow(here))?;
                    self.stack.push(top);
                }
                Instr::Swap => {
                    let (a, b) = (self.pop(here)?, self.pop(here)?);
                    self.stack.extend([a, b]);
                }
                Instr::Over => {
                    let n = self.stack.len();
                    let v = *self.stack.get(n.wrapping_sub(2)).ok_or(Fault::Underflow(here))?;
                    self.stack.push(v);
                }
                Instr::Jnz(t) => {
                    if self.pop(here)? != 0 {
                        pc = t;
                    }
                }
                Instr::Print => {
                    let v = self.pop(here)?;
                    self.output.push(v);
                }
                Instr::Call(t) => {
                    self.frames.push(pc);
                    pc = t;
                }
                Instr::Ret => pc = self.frames.pop().ok_or(Fault::Underflow(here))?,
                Instr::Halt => return Ok(steps),
            }
        }
        Err(Fault::StepLimit)
    }
}

fn main() {
    use Instr::*;
    let factorial = vec![
        Push(1), Push(6),                  // acc n
        Swap, Over, Mul, Swap,             // acc*n n
        Push(1), Sub, Dup, Jnz(2),         // loop while n != 0
        Pop, Print,
        Push(12), Call(16), Print, Halt,
        Dup, Mul, Ret,                     // 16: square
    ];
    let bad_div = vec![Push(4), Push(0), Div, Halt];
    let spin = vec![Push(1), Jnz(0)];

    for (name, program) in [("factorial", factorial), ("bad_div", bad_div), ("spin", spin)] {
        let mut m = Machine::default();
        match m.run(&program) {
            Ok(steps) => println!("{name}: ok in {steps} steps, out={:?} stack={:?}", m.output, m.stack),
            Err(f) => println!("{name}: fault {f:?}"),
        }
    }
}
