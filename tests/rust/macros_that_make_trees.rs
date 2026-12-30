#[derive(Debug, Clone)]
enum Node { Text(String), El(String, Vec<(String, String)>, Vec<Node>) }
macro_rules! html {
    (@kids $v:ident ;) => {};
    (@kids $v:ident ; $text:literal $($rest:tt)*) => { $v.push(Node::Text($text.to_string())); html!(@kids $v ; $($rest)*); };
    (@kids $v:ident ; { $e:expr } $($rest:tt)*) => { $v.push(Node::Text($e.to_string())); html!(@kids $v ; $($rest)*); };
    (@kids $v:ident ; $tag:ident ( $($k:ident = $val:expr),* ) [ $($inner:tt)* ] $($rest:tt)*) => {
        $v.push(html!($tag ( $($k = $val),* ) [ $($inner)* ])); html!(@kids $v ; $($rest)*);
    };
    ($tag:ident ( $($k:ident = $val:expr),* ) [ $($inner:tt)* ]) => {{
        #[allow(unused_mut)]
        let mut kids: Vec<Node> = Vec::new();
        html!(@kids kids ; $($inner)*);
        Node::El(stringify!($tag).to_string(), vec![$((stringify!($k).to_string(), $val.to_string())),*], kids)
    }};
}
fn render(n: &Node) -> String {
    match n {
        Node::Text(t) => t.clone(),
        Node::El(tag, attrs, kids) => {
            let a: String = attrs.iter().map(|(k, v)| format!(" {k}=\"{v}\"")).collect();
            let k: String = kids.iter().map(render).collect();
            format!("<{tag}{a}>{k}</{tag}>")
        }
    }
}
fn main() {
    let kids = 3;
    let doc = html!(div (id = "main", width = 10 * kids) [ h1 () ["Title"] p (class = "x") ["n = " { kids + 1 } "!"] ]);
    println!("{}", render(&doc));
}
