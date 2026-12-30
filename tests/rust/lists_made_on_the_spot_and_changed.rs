fn fill(out: &mut Vec<i32>, n: i32) -> usize {
    for i in 0..n { out.push(i); }
    out.len()
}
fn permutations(chars: &mut Vec<char>, at: usize, out: &mut Vec<String>) {
    if at == chars.len() {
        out.push(chars.iter().collect());
        return;
    }
    for i in at..chars.len() {
        chars.swap(at, i);
        permutations(chars, at + 1, out);
        chars.swap(at, i);
    }
}
fn subsets(nums: &[i32], target: i32, from: usize, picked: &mut Vec<i32>, out: &mut Vec<Vec<i32>>) {
    if target == 0 {
        out.push(picked.clone());
        return;
    }
    for i in from..nums.len() {
        if nums[i] <= target {
            picked.push(nums[i]);
            subsets(nums, target - nums[i], i + 1, picked, out);
            picked.pop();
        }
    }
}
fn total(words: &mut Vec<String>) -> usize {
    words.push("end".to_string());
    words.iter().map(|w| w.len()).sum()
}
fn main() {
    println!("{}", fill(&mut Vec::new(), 3));
    println!("{}", fill(&mut vec![9, 9], 2));
    let mut perms = Vec::new();
    permutations(&mut "abc".chars().collect(), 0, &mut perms);
    println!("{:?}", perms);
    let word = String::from("xy");
    let mut more = Vec::new();
    permutations(&mut word.chars().collect(), 0, &mut more);
    permutations(&mut word.chars().rev().collect::<Vec<char>>(), 0, &mut more);
    println!("{:?} {}", more, word);
    let mut combos = Vec::new();
    subsets(&[1, 2, 3, 4, 5], 6, 0, &mut Vec::new(), &mut combos);
    println!("{:?}", combos);
    println!("{}", total(&mut "a bb ccc".split(' ').map(String::from).collect()));
    println!("{}", total(&mut "one two".split_whitespace().map(|w| w.to_uppercase()).collect()));
    println!("{}", fill(&mut (1..4).map(|i| i * 2).collect(), 1));
}
