use std::fmt;
macro_rules! str_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($var:ident = $s:expr),+ $(,)? }) => {
        $(#[$meta])*
        $vis enum $name { $($var),+ }
        impl $name {
            const ALL: &'static [$name] = &[$($name::$var),+];
            fn as_str(&self) -> &'static str { match self { $($name::$var => $s),+ } }
            fn parse(s: &str) -> Option<Self> { match s { $($s => Some($name::$var),)+ _ => None } }
        }
        impl fmt::Display for $name { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "{}", self.as_str()) } }
    };
}
str_enum! {
    /// The colors.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Color { Red = "red", Green = "green", Blue = "blue" }
}
macro_rules! state_machine {
    ($n:ident { $($from:ident -> $to:ident),* $(,)? }) => {
        impl $n { fn next(self) -> $n { match self { $($n::$from => $n::$to),* } } }
    };
}
state_machine!(Color { Red -> Green, Green -> Blue, Blue -> Red });
macro_rules! is { ($e:expr, $p:pat) => { match $e { $p => true, _ => false } }; ($e:expr, $p:pat if $g:expr) => { match $e { $p if $g => true, _ => false } }; }
fn main() {
    for c in Color::ALL { println!("{} {:?} -> {}", c, c, c.next()); }
    println!("{:?} {:?}", Color::parse("green"), Color::parse("pink"));
    println!("{} {}", is!(Color::Red, Color::Red | Color::Blue), is!(Some(3), Some(4)));
    println!("{}", is!(Some(5), Some(n) if n > 4));
}
