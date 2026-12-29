#[derive(Debug, Clone, Default)]
struct Request {
    url: String,
    method: Method,
    headers: Vec<(String, String)>,
    body: Option<String>,
    timeout: Option<u32>,
    retries: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
enum Method { #[default] Get, Post }

#[derive(Default)]
struct RequestBuilder { request: Request }

impl RequestBuilder {
    fn new(url: &str) -> Self {
        RequestBuilder { request: Request { url: url.to_owned(), retries: 3, ..Default::default() } }
    }
    fn method(mut self, m: Method) -> Self { self.request.method = m; self }
    fn header(mut self, k: &str, v: &str) -> Self {
        self.request.headers.push((k.to_string(), v.to_string()));
        self
    }
    fn body(mut self, body: impl Into<String>) -> Self { self.request.body = Some(body.into()); self }
    fn timeout(mut self, t: u32) -> Self { self.request.timeout.replace(t); self }
    fn build(self) -> Result<Request, String> {
        if self.request.url.is_empty() { return Err(String::from("no url")); }
        if self.request.method == Method::Get && self.request.body.is_some() {
            return Err("GET with a body".to_string());
        }
        Ok(self.request)
    }
}

fn main() {
    let r = RequestBuilder::new("http://x.y")
        .method(Method::Post)
        .header("Accept", "*/*")
        .header("X-Id", "7")
        .body("hello")
        .timeout(30)
        .build();
    println!("{:?}", r);
    println!("{:#?}", r.unwrap());
    println!("{:?}", RequestBuilder::new("").build());
    println!("{:?}", RequestBuilder::new("u").body(String::from("b")).build().unwrap_err());
    println!("{:#?}", Request::default());
}
