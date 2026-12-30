#[derive(Debug, Default, Clone)]
struct Config { name: String, port: u16, level: i8, ratio: f64, on: bool, retries: Option<u8>, tags: Vec<u8> }
#[derive(Debug)]
enum Cmd { Move(i32, i32), Speed(u8), Wait { ms: u32 }, Quit }
fn parse(line: &str) -> Option<Cmd> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    match parts.as_slice() {
        ["move", x, y] => Some(Cmd::Move(x.parse().ok()?, y.parse().ok()?)),
        ["speed", s] => Some(Cmd::Speed(s.parse().unwrap_or(1))),
        ["wait", ms] => Some(Cmd::Wait { ms: ms.parse().unwrap_or(100) }),
        ["quit"] => Some(Cmd::Quit),
        _ => None,
    }
}
fn config(text: &str) -> Config {
    let mut c = Config::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim();
        match k.trim() {
            "name" => c.name = v.to_string(),
            "port" => c.port = v.parse().unwrap_or(8080),
            "level" => c.level = v.parse().unwrap_or(-1),
            "ratio" => c.ratio = v.parse().unwrap_or(0.5),
            "on" => c.on = v.parse().unwrap_or(false),
            "retries" => c.retries = v.parse().ok(),
            "tags" => c.tags = v.split(',').map(|t| t.trim().parse().unwrap_or(0)).collect(),
            _ => {}
        }
    }
    c
}
fn main() {
    println!("{:?}", config("name = a\nport = 70000\nlevel = 200\nratio = 1.5\non = yes\nretries = 300\ntags = 1, 256, -1, 7"));
    println!("{:?}", config("port = 80\nlevel = -128\nratio = x\non = true\nretries = 3\ntags = "));
    for l in ["move 1 -2", "move 3000000000 1", "speed 300", "speed -1", "speed 7", "wait -5", "wait 5000000000", "wait 10", "quit", ""] { println!("{:?}", parse(l)); }
    let mut counts = [0u8; 4];
    for (i, s) in ["1", "300", "-1", "4"].iter().enumerate() { counts[i] = s.parse().unwrap_or(9); }
    println!("{counts:?}");
    let mut c = Config::default();
    c.port += "70000".parse().unwrap_or(1);
    c.port += "5".parse().unwrap_or(1);
    println!("{}", c.port);
    let grid: Vec<Vec<u8>> = "1 2 300\n4 -5 6".lines().map(|l| l.split(' ').map(|n| n.parse().unwrap_or(0)).collect()).collect();
    println!("{grid:?}");
    let pairs: Vec<(String, u16)> = ["a:1", "b:99999", "c"].iter().filter_map(|p| p.split_once(':')).map(|(k, v)| (k.to_string(), v.parse().unwrap_or(0))).collect();
    println!("{pairs:?}");
}
