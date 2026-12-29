use std::collections::HashMap;
#[derive(Debug, Clone, PartialEq)]
enum Instr { Mov(String, Src), Add(String, Src), Dec(String), Jnz(Src, i32), Out(Src) }
#[derive(Debug, Clone, PartialEq)]
enum Src { Reg(String), Imm(i64) }
#[derive(Debug)]
enum AsmError { UnknownOp { line: usize, op: String }, Arity { line: usize }, }
fn src(s: &str) -> Src { s.parse::<i64>().map(Src::Imm).unwrap_or_else(|_| Src::Reg(s.to_string())) }
fn assemble(text: &str) -> Result<Vec<Instr>, AsmError> {
    text.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with(';'))
        .map(|(i, l)| {
            let line = i + 1;
            let toks: Vec<&str> = l.split_whitespace().map(|t| t.trim_end_matches(',')).collect();
            let arg = |n: usize| toks.get(n).copied().ok_or(AsmError::Arity { line });
            Ok(match toks[0] {
                "mov" => Instr::Mov(arg(1)?.to_string(), src(arg(2)?)),
                "add" => Instr::Add(arg(1)?.to_string(), src(arg(2)?)),
                "dec" => Instr::Dec(arg(1)?.into()),
                "jnz" => Instr::Jnz(src(arg(1)?), arg(2)?.parse().map_err(|_| AsmError::Arity { line })?),
                "out" => Instr::Out(src(arg(1)?)),
                op => return Err(AsmError::UnknownOp { line, op: op.to_owned() }),
            })
        })
        .collect()
}
struct Cpu { regs: HashMap<String, i64>, ip: usize, out: Vec<i64> }
impl Cpu {
    fn val(&self, s: &Src) -> i64 { match s { Src::Imm(n) => *n, Src::Reg(r) => *self.regs.get(r).unwrap_or(&0) } }
    fn run(mut self, prog: &[Instr]) -> Vec<i64> {
        while let Some(ins) = prog.get(self.ip) {
            let mut jump = 1i32;
            match ins {
                Instr::Mov(r, s) => { let v = self.val(s); self.regs.insert(r.clone(), v); }
                Instr::Add(r, s) => { let v = self.val(s); *self.regs.entry(r.clone()).or_insert(0) += v; }
                Instr::Dec(r) => *self.regs.entry(r.clone()).or_default() -= 1,
                Instr::Jnz(s, off) => if self.val(s) != 0 { jump = *off; },
                Instr::Out(s) => self.out.push(self.val(s)),
            }
            self.ip = (self.ip as i32 + jump) as usize;
        }
        self.out
    }
}
fn main() {
    let prog = assemble("; multiply\nmov a, 6\nmov b, 7\nadd c, b\ndec a\njnz a, -2\nout c\nout 5").unwrap();
    println!("{} instrs, {:?}", prog.len(), prog[4]);
    println!("{:?}", Cpu { regs: HashMap::new(), ip: 0, out: vec![] }.run(&prog));
    println!("{:?}", assemble("mov a").unwrap_err());
    println!("{:?}", assemble("\nfoo 1").unwrap_err());
}
