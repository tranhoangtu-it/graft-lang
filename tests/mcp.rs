//! `graft mcp`, spoken to as an assistant does it.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use graft::json::{self, escape, Json};

struct Server {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Server {
    fn start() -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_graft"))
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("graft runs");
        Server {
            input: child.stdin.take(),
            output: BufReader::new(child.stdout.take().expect("its output")),
            child,
        }
    }

    fn send(&mut self, line: &str) {
        let input = self.input.as_mut().expect("its input");
        writeln!(input, "{line}").expect("it reads");
        input.flush().expect("it reads");
    }

    fn ask(&mut self, line: &str) -> Json {
        self.send(line);
        let mut said = String::new();
        self.output.read_line(&mut said).expect("an answer");
        json::parse(&said).unwrap_or_else(|e| panic!("{e}: {said}"))
    }

    /// What a tool says, and whether it is an error.
    fn call(&mut self, tool: &str, arguments: &str) -> (String, bool) {
        let r = self.ask(&format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":\"x\",\"method\":\"tools/call\",\"params\":{{\"name\":\"{tool}\",\"arguments\":{arguments}}}}}"
        ));
        assert_eq!(r.get("id"), Some(&Json::Str("x".to_string())));
        let r = r.get("result").unwrap_or_else(|| panic!("{r:?}"));
        let content = r.get("content").and_then(Json::as_arr).expect("content");
        let text = content[0]
            .get("text")
            .and_then(Json::as_str)
            .expect("a text");
        (
            text.to_string(),
            r.get("isError") == Some(&Json::Bool(true)),
        )
    }

    fn end(mut self) {
        self.input = None;
        assert!(self.child.wait().expect("it ends").success());
    }
}

#[test]
fn an_assistant_can_find_out_what_there_is() {
    let mut s = Server::start();
    let hello = |version: &str| {
        format!("{{\"jsonrpc\":\"2.0\",\"id\":0,\"method\":\"initialize\",\"params\":{{\"protocolVersion\":\"{version}\",\"capabilities\":{{}},\"clientInfo\":{{\"name\":\"t\",\"version\":\"1\"}}}}}}")
    };
    for (asked, got) in [("2025-06-18", "2025-06-18"), ("1999-01-01", "2025-11-25")] {
        let r = s.ask(&hello(asked));
        assert_eq!(r.get("id"), Some(&Json::Num(0.0)));
        let r = r.get("result").expect("a result");
        assert_eq!(r.get("protocolVersion").and_then(Json::as_str), Some(got));
        let info = r.get("serverInfo").and_then(|i| i.get("name"));
        assert_eq!(info.and_then(Json::as_str), Some("graft"));
    }
    // Nobody answers a notification.
    s.send("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}");
    let r = s.ask("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/list\"}");
    assert_eq!(r.get("id"), Some(&Json::Num(7.0)));
    let tools = r.get("result").and_then(|r| r.get("tools"));
    let tools = tools.and_then(Json::as_arr).expect("the tools");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(Json::as_str))
        .collect();
    assert_eq!(
        names,
        ["graft_guide", "graft_check", "graft_run", "graft_test"]
    );
    assert!(tools.iter().all(|t| t.get("inputSchema").is_some()));
    let code = |r: &Json| r.get("error").and_then(|e| e.get("code")).cloned();
    let r = s.ask("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"resources/list\"}");
    assert_eq!(code(&r), Some(Json::Num(-32601.0)));
    let r = s.ask(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"x\"}}",
    );
    assert_eq!(code(&r), Some(Json::Num(-32602.0)));
    assert_eq!(code(&s.ask("nonsense")), Some(Json::Num(-32700.0)));
    assert_eq!(code(&s.ask("[]")), Some(Json::Num(-32600.0)));
    s.end();
}

#[test]
fn an_assistant_can_read_check_run_and_test() {
    let mut s = Server::start();
    let (guide, wrong) = s.call("graft_guide", "{}");
    assert!(!wrong && guide.starts_with("# Graft"), "{guide}");
    let (list, _) = s.call("graft_guide", "{\"topic\":\"list\"}");
    assert!(list.contains("ownership\n"), "{list}");
    let (part, _) = s.call("graft_guide", "{\"topic\":\"The library\"}");
    assert!(part.starts_with("## The library"), "{part}");
    let (example, _) = s.call("graft_guide", "{\"topic\":\"examples word-count\"}");
    assert!(example.contains("fn main("), "{example}");

    let source = |text: &str, more: &str| format!("{{\"source\":{}{more}}}", escape(text));
    let greet = "fn main() {\n    for name in args() { println!(\"xin chào {name}\"); }\n    let s = read_input();\n    println!(\"{}\", s.trim().to_uppercase());\n}\n";
    let more = ",\"args\":[\"An\",\"Bình\"],\"stdin\":\"abc\\n\"";
    let ran = s.call("graft_run", &source(greet, more));
    assert_eq!(
        ran,
        ("xin chào An\nxin chào Bình\nABC\n".to_string(), false)
    );

    let (said, wrong) = s.call(
        "graft_run",
        &source("fn main() { let v = [1]; print(v[3]); }", ""),
    );
    assert!(
        wrong && said.contains("out of range") && said.ends_with("[exit code 101]"),
        "{said}"
    );
    let (said, wrong) = s.call(
        "graft_run",
        &source("fn main() { loop {} }", ",\"timeout_ms\":200"),
    );
    assert!(wrong && said.ends_with("[stopped after 200 ms]"), "{said}");
    let (said, wrong) = s.call("graft_run", &source("fn main() { print(totl); }", ""));
    assert!(wrong && said.contains("E0101"), "{said}");
    let (said, wrong) = s.call("graft_run", &source("fn main( {", ""));
    assert!(wrong && said.contains("main.gft:1"), "{said}");

    let plain = "fn main() {\n    let n = 0;\n    n += 1;\n    print(n);\n}\n";
    let (said, wrong) = s.call("graft_check", &source(plain, ""));
    assert!(!wrong && said.starts_with("it runs as it is"), "{said}");
    let (said, wrong) = s.call("graft_check", &source(plain, ",\"fix\":true"));
    assert!(!wrong && said.contains("let mut n = 0;"), "{said}");
    let (said, wrong) = s.call("graft_check", &source("fn main() { print(1); }", ""));
    assert_eq!((said.as_str(), wrong), ("no errors", false));

    let tests = "fn test_one() { assert_eq(1 + 1, 2); }\nfn test_two() { assert_eq(1, 2); }\nfn main() {}\n";
    let (said, wrong) = s.call("graft_test", &source(tests, ",\"filter\":\"one\""));
    assert!(!wrong && said.contains("1 passed, 0 failed"), "{said}");
    let (said, wrong) = s.call("graft_test", &source(tests, ""));
    assert!(wrong && said.contains("1 passed, 1 failed"), "{said}");
    let (said, wrong) = s.call("graft_check", "{}");
    assert!(wrong && said.contains("give either"), "{said}");
    s.end();
}

#[test]
fn a_file_is_repaired_where_it_is() {
    let folder = std::env::temp_dir().join(format!("graft-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let file = folder.join("main.gft");
    std::fs::write(
        &file,
        "fn main() {\n    let n = 0;\n    n += 1;\n    print(n);\n}\n",
    )
    .expect("a file");
    let mut s = Server::start();
    let path = escape(&file.display().to_string());
    let (said, wrong) = s.call("graft_check", &format!("{{\"path\":{path},\"fix\":true}}"));
    assert!(!wrong && said.starts_with("fixed line"), "{said}");
    let now = std::fs::read_to_string(&file).expect("the file");
    assert!(now.contains("let mut n = 0;"), "{now}");
    assert_eq!(
        s.call("graft_run", &format!("{{\"path\":{path}}}")),
        ("1\n".to_string(), false)
    );
    s.end();
    std::fs::remove_dir_all(&folder).expect("the folder goes away");
}
