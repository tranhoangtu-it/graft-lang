/// A registry of commands.
macro_rules! commands {
    ($($(#[doc = $doc:literal])* $name:ident ( $($arg:ident),* ) => $body:expr;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        #[allow(non_camel_case_types)]
        enum Command { $($(#[doc = $doc])* $name),+ }
        impl Command {
            const COUNT: usize = [$(stringify!($name)),+].len();
            fn help(self) -> &'static str { match self { $(Command::$name => concat!(stringify!($name), ":", $($doc),*)),+ } }
            fn run(self, args: &[i64]) -> i64 { match self { $(Command::$name => { let mut it = args.iter().copied(); $(let $arg = it.next().unwrap_or(0);)* $body })+ } }
        }
    };
}
commands! {
    /// adds two
    Add(a, b) => a + b;
    /// takes the sign away
    Neg(x) => -x;
    // no documentation
    Zero() => 0;
}
fn main() {
    println!("{}", Command::COUNT);
    for c in [Command::Add, Command::Neg, Command::Zero] { println!("{:?} {} {}", c, c.help(), c.run(&[3, 4])); }
}
