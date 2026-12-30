use std::error::Error; use std::fmt; use std::io;
#[derive(Debug)] struct Context { message: String, cause: Box<dyn Error + Send + Sync + 'static> }
impl fmt::Display for Context { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{}", self.message) } }
impl Error for Context { fn source(&self) -> Option<&(dyn Error + 'static)> { Some(&*self.cause) } }
trait WithContext<T> { fn context(self, message: &str) -> Result<T, Context>; fn with_context<F: FnOnce() -> String>(self, f: F) -> Result<T, Context>; }
impl<T, E: Error + Send + Sync + 'static> WithContext<T> for Result<T, E> {
  fn context(self, message: &str) -> Result<T, Context> { self.map_err(|e| Context { message: message.to_string(), cause: Box::new(e) }) }
  fn with_context<F: FnOnce() -> String>(self, f: F) -> Result<T, Context> { self.map_err(|e| Context { message: f(), cause: Box::new(e) }) } }
fn a(t: &str) -> Result<i32, Context> { t.parse::<i32>().context("reading a number") }
fn b() -> Result<String, Context> { Err::<String, _>(io::Error::new(io::ErrorKind::NotFound, "gone")).with_context(|| format!("opening {}", "gone")) }
fn c() -> Result<(), Box<dyn Error>> { let _ = a("z")?; Ok(()) }
fn main() { println!("{:?}", a("4").map(|x| x + 1).ok()); let e = a("q").unwrap_err(); println!("{e}: {}", e.source().unwrap()); let e = b().unwrap_err(); println!("{e}: {}", e.source().unwrap()); println!("{e:?}"); let e = c().unwrap_err(); println!("{e} <- {:?}", e.source().map(|s| s.to_string())); let _ = io::stdout(); }
