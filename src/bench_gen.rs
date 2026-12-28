//! Synthetic project generator for scaling measurements (`graft gen-bench`).

use std::fs;
use std::io;
use std::path::Path;

const FUNCTIONS_PER_FILE: usize = 500;

/// The module function `k` is in, which is the name of its file.
fn module_of(k: usize) -> String {
    format!("m{:05}", k / FUNCTIONS_PER_FILE)
}

/// Function `k` calls function `k-1` on a branch that never runs for positive
/// input, so the call graph is real for the checker and codegen but the
/// compiled program stays shallow at run time.
fn function_text(k: usize) -> String {
    let call = if k > 0 {
        let module = if k.is_multiple_of(FUNCTIONS_PER_FILE) {
            format!("{}::", module_of(k - 1))
        } else {
            String::new()
        };
        format!(
            "    if x < 0 {{\n        return {module}f{}(x + 1);\n    }}\n",
            k - 1
        )
    } else {
        String::new()
    };
    format!(
        "fn f{k}(x: i64) -> i64 {{\n{call}    let a: i64 = x + {k};\n    let b: i64 = a * 2;\n    if b > 100 {{\n        return b - 100;\n    }}\n    return b + a % 7;\n}}\n"
    )
}

/// Writes `n` functions in files of 500, plus `main.gft` that prints `f{n-1}(3)`.
pub fn generate(n: usize, dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let files = n.div_ceil(FUNCTIONS_PER_FILE);
    for fi in 0..files {
        let lo = fi * FUNCTIONS_PER_FILE;
        let hi = n.min(lo + FUNCTIONS_PER_FILE);
        let body: Vec<String> = (lo..hi).map(function_text).collect();
        fs::write(dir.join(format!("{}.gft", module_of(lo))), body.join("\n"))?;
    }
    let last = n.saturating_sub(1);
    fs::write(
        dir.join("main.gft"),
        format!(
            "fn main() uses io {{\n    print({}::f{last}(3));\n}}\n",
            module_of(last)
        ),
    )
}
