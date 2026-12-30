fn words(s: &str, seps: &[char]) -> Vec<String> {
    s.split(seps).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect()
}
fn last_part<'a>(s: &'a str, seps: &[char]) -> &'a str {
    s.rsplit(seps).next().unwrap_or("")
}
fn count_seps(s: &String, is: fn(char) -> bool) -> usize {
    s.matches(is).count()
}
fn first_two(s: &str) -> (String, String) {
    let mut it = s.splitn(2, |c: char| c == '=' || c == ':');
    let a = it.next().unwrap_or("").trim().to_string();
    let b = it.next().unwrap_or("").trim().to_string();
    (a, b)
}
struct Tok { seps: Vec<char> }
impl Tok {
    fn cut<'a>(&self, s: &'a str) -> Vec<&'a str> { s.split_inclusive(&self.seps[..]).collect() }
    fn tail<'a>(&self, s: &'a str) -> Option<&'a str> { s.rsplit_once(&self.seps[..]).map(|(_, b)| b) }
    fn has(&self, s: &str) -> bool { s.contains(self.seps.as_slice()) }
}
fn main() {
    for text in ["aaaa", "aaa", "abab", "", "a", "xaax", "aaXaa"] {
        for pat in ["aa", "a", "", "ab", "aba", "x"] {
            println!("{:?} {:?}", text, pat);
            println!(" split {:?}", text.split(pat).collect::<Vec<_>>());
            println!(" rsplit {:?}", text.rsplit(pat).collect::<Vec<_>>());
            println!(" split_inclusive {:?}", text.split_inclusive(pat).collect::<Vec<_>>());
            println!(" split_terminator {:?}", text.split_terminator(pat).collect::<Vec<_>>());
            println!(" rsplit_terminator {:?}", text.rsplit_terminator(pat).collect::<Vec<_>>());
            for n in 0..4 {
                println!(" splitn {} {:?}", n, text.splitn(n, pat).collect::<Vec<_>>());
                println!(" rsplitn {} {:?}", n, text.rsplitn(n, pat).collect::<Vec<_>>());
                println!(" replacen {} {:?}", n, text.replacen(pat, "-", n));
            }
            println!(" split_once {:?}", text.split_once(pat));
            println!(" rsplit_once {:?}", text.rsplit_once(pat));
            println!(" matches {:?}", text.matches(pat).collect::<Vec<_>>());
            println!(" rmatches {:?}", text.rmatches(pat).collect::<Vec<_>>());
            println!(" match_indices {:?}", text.match_indices(pat).collect::<Vec<_>>());
            println!(" rmatch_indices {:?}", text.rmatch_indices(pat).collect::<Vec<_>>());
            println!(" find {:?} rfind {:?}", text.find(pat), text.rfind(pat));
            println!(" trims {:?} {:?}", text.trim_start_matches(pat), text.trim_end_matches(pat));
            println!(" strips {:?} {:?}", text.strip_prefix(pat), text.strip_suffix(pat));
            println!(" replace {:?}", text.replace(pat, "-"));
            println!(" tests {} {} {}", text.contains(pat), text.starts_with(pat), text.ends_with(pat));
        }
    }
    let line = String::from("key = value : more;x.y");
    println!("{:?}", words(&line, &[' ', '=', ':']));
    println!("{:?}", last_part(&line, &[';', '.']));
    println!("{:?}", count_seps(&line, |c| c == ' '));
    println!("{:?}", count_seps(&line, char::is_alphabetic));
    println!("{:?}", first_two(&line));
    let tok = Tok { seps: vec![';', '.', ' '] };
    println!("{:?} {:?} {}", tok.cut(&line), tok.tail(&line), tok.has("abc"));
    let mut it = line.rsplit(|c: char| c == ' ');
    println!("{:?} {:?}", it.next(), it.next());
    let mut it = line.split_inclusive(['=', ':']);
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
    let mut it = line.match_indices(char::is_whitespace);
    println!("{:?} {:?}", it.next(), it.next());
    let mut it = line.split_terminator(';');
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
    let mut it = line.rsplitn(2, '.');
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
    let mut it = line.matches(char::is_alphabetic);
    println!("{:?} {:?}", it.next(), it.next_back());
    for (i, part) in line.rsplit([' ', ';']).enumerate() {
        println!("{} {}", i, part);
    }
    println!("{:?}", line.split(&[' ', ';'][..]).rev().collect::<Vec<_>>());
    println!("{:?}", line.split([' ', ';']).last());
    println!("{:?}", line.rsplit([' ', ';']).nth(1));
    println!("{:?}", line.split_inclusive(char::is_whitespace).map(|p| p.len()).collect::<Vec<_>>());
    println!("{:?}", line.rmatch_indices(['e', 'x']).map(|(i, m)| format!("{}{}", m, i)).collect::<Vec<_>>());
    println!("{}", line.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).count());
    let owned: Vec<String> = line.rsplit_terminator(&['.', ';']).map(String::from).collect();
    println!("{:?}", owned);
    println!("{:?}", line.trim_matches(|c: char| c == 'k' || c == 'y').trim_start_matches(['e', 'y']));
    println!("{:?}", line.strip_prefix(['k', 'j']).and_then(|r| r.strip_suffix(char::is_alphabetic)));
    println!("{:?}", line.replacen(char::is_whitespace, "_", 3));
    println!("{:?}", line.replacen(['e', 'a'], "", 10));
}
