#[derive(Debug, Default, Clone)]
struct Req {
    url: String,
    limit: Option<u32>,
    tags: Vec<String>,
    body: Vec<u8>,
}
impl Req {
    fn new(url: impl Into<String>) -> Self {
        Req {
            url: url.into(),
            ..Default::default()
        }
    }
    fn limit(mut self, n: impl Into<Option<u32>>) -> Self {
        self.limit = n.into();
        self
    }
    fn tag<S: Into<String>>(mut self, s: S) -> Self {
        self.tags.push(s.into());
        self
    }
    fn tags<I, S>(mut self, all: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.tags.extend(all.into_iter().map(Into::into));
        self
    }
    fn body<B: AsRef<[u8]>>(mut self, b: B) -> Self {
        self.body = b.as_ref().to_vec();
        self
    }
    fn has<S: AsRef<str>>(&self, s: S) -> bool {
        self.tags.iter().any(|t| t == s.as_ref())
    }
}
fn main() {
    let r = Req::new("a/b")
        .limit(5)
        .tag("x")
        .tag(String::from("y"))
        .tags(vec!["p", "q"])
        .tags(["z".to_string()])
        .body("hi")
        .body([1u8, 2]);
    println!("{:?}", r);
    println!(
        "{:?} {:?}",
        r.clone().limit(None).limit,
        r.clone().limit(Some(3)).limit
    );
    println!("{} {}", r.has("x"), r.has(String::from("w")));
}
