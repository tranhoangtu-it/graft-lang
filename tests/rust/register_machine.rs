#[derive(Debug, Clone, Copy, PartialEq)]
enum Op {
    Push(i64),
    Pop,
    Add,
    Sub,
    Mul,
    Div,
    Dup,
    Swap,
    Jmp(usize),
    Jz(usize),
    Load(u8),
    Store(u8),
    Print,
    Halt,
}

#[derive(Debug, PartialEq)]
enum VmError {
    StackUnderflow(usize),
    DivisionByZero { pc: usize },
    BadJump(usize),
}

struct Vm<'a> {
    code: &'a [Op],
    stack: Vec<i64>,
    regs: [i64; 8],
    pc: usize,
    steps: u64,
    output: Vec<String>,
}

type VmResult<T> = Result<T, VmError>;

impl<'a> Vm<'a> {
    const MAX_STEPS: u64 = 10_000;

    fn new(code: &'a [Op]) -> Vm<'a> {
        Vm { code, stack: Vec::with_capacity(16), regs: [0; 8], pc: 0, steps: 0, output: vec![] }
    }
    fn pop(&mut self) -> VmResult<i64> {
        self.stack.pop().ok_or(VmError::StackUnderflow(self.pc))
    }
    fn run(&mut self) -> VmResult<()> {
        while self.steps < Self::MAX_STEPS {
            self.steps += 1;
            let op = *self.code.get(self.pc).ok_or(VmError::BadJump(self.pc))?;
            self.pc += 1;
            match op {
                Op::Push(v) => self.stack.push(v),
                Op::Pop => { self.pop()?; }
                Op::Add | Op::Sub | Op::Mul | Op::Div => {
                    let (b, a) = (self.pop()?, self.pop()?);
                    let r = match op {
                        Op::Add => a.wrapping_add(b),
                        Op::Sub => a.wrapping_sub(b),
                        Op::Mul => a.wrapping_mul(b),
                        Op::Div if b == 0 => return Err(VmError::DivisionByZero { pc: self.pc - 1 }),
                        Op::Div => a / b,
                        _ => unreachable!("not arithmetic: {:?}", op),
                    };
                    self.stack.push(r);
                }
                Op::Dup => {
                    let top = *self.stack.last().ok_or(VmError::StackUnderflow(self.pc))?;
                    self.stack.push(top);
                }
                Op::Swap => {
                    let n = self.stack.len();
                    if n < 2 { return Err(VmError::StackUnderflow(self.pc)); }
                    self.stack.swap(n - 1, n - 2);
                }
                Op::Jmp(to) => self.pc = to,
                Op::Jz(to) => if self.pop()? == 0 { self.pc = to; },
                Op::Load(r) => self.stack.push(self.regs[r as usize]),
                Op::Store(r) => { let v = self.pop()?; self.regs[r as usize] = v; }
                Op::Print => { let v = self.pop()?; self.output.push(v.to_string()); }
                Op::Halt => return Ok(()),
            }
        }
        Ok(())
    }
}

fn main() {
    let factorial = vec![
        Op::Push(10), Op::Store(0), Op::Push(1), Op::Store(1),
        Op::Load(0), Op::Jz(15),
        Op::Load(1), Op::Load(0), Op::Mul, Op::Store(1),
        Op::Load(0), Op::Push(1), Op::Sub, Op::Store(0), Op::Jmp(4),
        Op::Load(1), Op::Print, Op::Halt,
    ];
    let mut vm = Vm::new(&factorial);
    println!("{:?}", vm.run());
    println!("{} in {} steps", vm.output.join(","), vm.steps);
    println!("{:?}", vm.regs);
    for bad in [vec![Op::Add], vec![Op::Push(1), Op::Push(0), Op::Div], vec![Op::Jmp(77)], vec![Op::Push(3), Op::Dup, Op::Mul, Op::Print, Op::Halt]] {
        let mut vm = Vm::new(&bad);
        let r = vm.run();
        println!("{:?} -> {:?} {:?}", bad, r, vm.output);
        assert_eq!(vm.stack.len(), 0);
    }
    println!("{:#?}", VmError::DivisionByZero { pc: 3 });
    println!("{:#?}", (Op::Push(3), VmError::StackUnderflow(1), Op::Halt));
}
