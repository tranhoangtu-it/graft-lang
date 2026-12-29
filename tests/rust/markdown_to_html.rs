use std::collections::HashMap;
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq)]
enum Block { Heading(u8, String), Paragraph(Vec<String>), List { ordered: bool, items: Vec<String> }, Code { lang: Option<String>, lines: Vec<String> }, Quote(Vec<Block>), Rule }

fn parse(input: &str) -> Vec<Block> {
    let lines: Vec<&str> = input.lines().collect();
    let mut blocks = vec![];
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        if line.is_empty() { i += 1; continue; }
        if let Some(rest) = line.strip_prefix("```") {
            let lang = Some(rest.trim()).filter(|s| !s.is_empty()).map(str::to_owned);
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].starts_with("```") { body.push(lines[i].to_string()); i += 1; }
            i += 1;
            blocks.push(Block::Code { lang, lines: body });
            continue;
        }
        let level = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && line.as_bytes().get(level) == Some(&b' ') {
            blocks.push(Block::Heading(level as u8, line[level + 1..].trim().to_string()));
            i += 1;
            continue;
        }
        if line.len() >= 3 && line.chars().all(|c| c == '-') { blocks.push(Block::Rule); i += 1; continue; }
        if line.starts_with('>') {
            let start = i;
            while i < lines.len() && lines[i].starts_with('>') { i += 1; }
            let inner: String = lines[start..i].iter().map(|l| l[1..].strip_prefix(' ').unwrap_or(&l[1..])).collect::<Vec<_>>().join("\n");
            blocks.push(Block::Quote(parse(&inner)));
            continue;
        }
        if let Some((ordered, _)) = list_item(line) {
            let mut items = Vec::new();
            while let Some((o, text)) = lines.get(i).and_then(|l| list_item(l)) {
                if o != ordered { break; }
                items.push(text.to_string());
                i += 1;
            }
            blocks.push(Block::List { ordered, items });
            continue;
        }
        let mut para = vec![line.trim().to_string()];
        i += 1;
        while i < lines.len() && !lines[i].trim().is_empty() && !lines[i].starts_with(['#', '>', '`']) && list_item(lines[i]).is_none() { para.push(lines[i].trim().to_string()); i += 1; }
        blocks.push(Block::Paragraph(para));
    }
    blocks
}

fn list_item(line: &str) -> Option<(bool, &str)> {
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) { return Some((false, rest)); }
    let digits = line.find(|c: char| !c.is_ascii_digit())?;
    if digits == 0 { return None; }
    line[digits..].strip_prefix(". ").map(|r| (true, r))
}

fn escape(s: &str) -> String { s.chars().fold(String::with_capacity(s.len()), |mut acc, c| { match c { '<' => acc.push_str("&lt;"), '>' => acc.push_str("&gt;"), '&' => acc.push_str("&amp;"), _ => acc.push(c) } acc }) }

fn inline(text: &str, links: &mut HashMap<String, usize>) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let rest = &chars[i..];
        match rest {
            ['*', '*', ..] => if let Some(end) = find(&chars, i + 2, "**") { let _ = write!(out, "<b>{}</b>", inline(&chars[i + 2..end].iter().collect::<String>(), links)); i = end + 2; continue; },
            ['*', ..] => if let Some(end) = find(&chars, i + 1, "*") { let _ = write!(out, "<i>{}</i>", inline(&chars[i + 1..end].iter().collect::<String>(), links)); i = end + 1; continue; },
            ['`', ..] => if let Some(end) = find(&chars, i + 1, "`") { let _ = write!(out, "<code>{}</code>", escape(&chars[i + 1..end].iter().collect::<String>())); i = end + 1; continue; },
            ['[', ..] => {
                if let (Some(mid), Some(end)) = (find(&chars, i, "]("), find(&chars, i, ")")) {
                    if mid < end {
                        let label: String = chars[i + 1..mid].iter().collect();
                        let url: String = chars[mid + 2..end].iter().collect();
                        *links.entry(url.clone()).or_insert(0) += 1;
                        let _ = write!(out, r#"<a href="{url}">{}</a>"#, escape(&label));
                        i = end + 1;
                        continue;
                    }
                }
            }
            _ => {}
        }
        out.push_str(&escape(&chars[i].to_string()));
        i += 1;
    }
    out
}

fn find(chars: &[char], from: usize, what: &str) -> Option<usize> {
    let what: Vec<char> = what.chars().collect();
    (from..=chars.len().checked_sub(what.len())?).find(|&i| chars[i..i + what.len()] == what[..])
}

fn render(blocks: &[Block], links: &mut HashMap<String, usize>, depth: usize) -> String {
    let pad = "  ".repeat(depth);
    let mut html = String::new();
    for b in blocks {
        match b {
            Block::Heading(n, t) => writeln!(html, "{pad}<h{n}>{}</h{n}>", inline(t, links)).unwrap(),
            Block::Paragraph(ls) => writeln!(html, "{pad}<p>{}</p>", inline(&ls.join(" "), links)).unwrap(),
            Block::List { ordered, items } => {
                let tag = if *ordered { "ol" } else { "ul" };
                writeln!(html, "{pad}<{tag}>").unwrap();
                for it in items { writeln!(html, "{pad}  <li>{}</li>", inline(it, links)).unwrap(); }
                writeln!(html, "{pad}</{tag}>").unwrap();
            }
            Block::Code { lang, lines } => {
                let class = lang.as_ref().map_or(String::new(), |l| format!(" class=\"{l}\""));
                writeln!(html, "{pad}<pre{class}>{}</pre>", escape(&lines.join("\n"))).unwrap();
            }
            Block::Quote(inner) => { html += &format!("{pad}<blockquote>\n{}{pad}</blockquote>\n", render(inner, links, depth + 1)); }
            Block::Rule => html.push_str(&format!("{pad}<hr>\n")),
        }
    }
    html
}

fn main() {
    let doc = "# Hello *world*\n\nSome **bold & strong** text with `code <x>` and\na [link](http://a.b/c) here.\n\n- one\n- two **2**\n* three\n\n1. first\n2. second\n\n> quoted\n> ## inner\n> - a\n\n---\n```rust\nfn main() { a < b; }\n```\n####### not a heading\nlast * star [x](http://a.b/c)";
    let mut links = HashMap::new();
    let blocks = parse(doc);
    println!("{} blocks, first {:?}", blocks.len(), blocks.first());
    print!("{}", render(&blocks, &mut links, 0));
    let mut l: Vec<_> = links.into_iter().collect();
    l.sort();
    println!("{l:?}");
}
