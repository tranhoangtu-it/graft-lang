// Functions of slices and lists that cut, fill, copy, compare and sort, with nothing in them, at their
// ends and in the middle.
use std::iter;

fn case_splitn_closure() {
    let v = [1, 0, 2, 0, 3];
    println!("{:?}", v.splitn(2, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.rsplitn(2, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.rsplit(|x| *x == 0).collect::<Vec<_>>());
}

fn case_split_inclusive_closure() {
    let v = [1, 0, 2, 0, 3];
    println!("{:?}", v.split_inclusive(|x| *x == 0).collect::<Vec<_>>());
    let w = [1, 0];
    println!("{:?}", w.split_inclusive(|x| *x == 0).collect::<Vec<_>>());
    let e: Vec<i32> = vec![];
    println!("{}", e.split_inclusive(|x| *x == 0).count());
}

fn case_splitn_edges() {
    let v = [0, 1, 0];
    println!("{:?}", v.splitn(1, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.splitn(9, |x| *x == 0).collect::<Vec<_>>());
    println!("{:?}", v.splitn(0, |x| *x == 0).count());
    println!("{:?}", v.rsplitn(9, |x| *x == 0).collect::<Vec<_>>());
}

fn case_split_closure() {
    let v = [1, 2, 3, 4, 5, 6];
    for p in v.split(|n| n % 3 == 0) {
        println!("{:?}", p);
    }
}

fn case_chunks_exact_remainder() {
    let v = [1, 2, 3, 4, 5];
    println!("{:?}", v.chunks_exact(2).remainder());
    for c in v.chunks_exact(2) {
        println!("{:?}", c);
    }
}

fn case_rchunks() {
    let v = [1, 2, 3, 4, 5];
    for c in v.rchunks(2) {
        println!("{:?}", c);
    }
    println!("{:?}", v.rchunks(9).collect::<Vec<_>>());
}

fn case_select_nth() {
    let mut v = [5, 1, 4, 2, 3];
    let (l, m, r) = v.select_nth_unstable(2);
    println!("{} {} {}", l.len(), m, r.len());
    println!("{}", v[2]);
}

fn case_select_nth_simple() {
    let mut v = vec![5, 1, 4, 2, 3];
    v.select_nth_unstable(2);
    println!("{}", v[2]);
    let m = *v.select_nth_unstable(0).1;
    println!("{}", m);
}

fn case_extend_from_within() {
    let mut v = vec![1, 2, 3];
    v.extend_from_within(1..);
    println!("{:?}", v);
    v.extend_from_within(..1);
    println!("{:?}", v);
    v.extend_from_within(1..3);
    println!("{:?}", v);
    v.extend_from_within(..);
    println!("{}", v.len());
}

fn case_resize_with() {
    let mut v = vec![1, 2, 3];
    let mut n = 10;
    v.resize_with(5, || {
        n += 1;
        n
    });
    println!("{:?}", v);
    v.resize_with(1, || 0);
    println!("{:?}", v);
    let mut w: Vec<Vec<i32>> = vec![];
    w.resize_with(2, Vec::new);
    println!("{:?}", w);
    let mut d: Vec<i32> = vec![];
    d.resize_with(2, Default::default);
    println!("{:?}", d);
}

fn case_join_nested() {
    let v = vec![vec![1, 2], vec![3]];
    println!("{:?}", v.join(&0));
    println!("{:?}", v.concat());
    println!("{:?}", [[1, 2], [3, 4]].concat());
    println!("{:?}", v.join(&[9, 9][..]));
}

fn case_split_first_last() {
    let v = [1, 2, 3];
    if let Some((a, r)) = v.split_first() {
        println!("{} {:?}", a, r);
    }
    if let Some((a, r)) = v.split_last() {
        println!("{} {:?}", a, r);
    }
    let e: Vec<i32> = vec![];
    println!("{:?}", e.split_first());
}

fn case_partition_point() {
    let v = [1, 2, 3, 5, 8];
    println!(
        "{} {} {}",
        v.partition_point(|x| *x < 4),
        v.partition_point(|x| *x < 0),
        v.partition_point(|x| *x < 99)
    );
}

fn case_copy_within() {
    let mut v = [1, 2, 3, 4, 5];
    v.copy_within(1..4, 0);
    println!("{:?}", v);
    v.copy_within(..2, 3);
    println!("{:?}", v);
    v.copy_within(3.., 0);
    println!("{:?}", v);
}

fn case_fill_with() {
    let mut v = [0; 4];
    let mut n = 0;
    v.fill_with(|| {
        n += 2;
        n
    });
    println!("{:?}", v);
    v.fill(7);
    println!("{:?}", v);
    v[1..3].fill(0);
    println!("{:?}", v);
}

fn case_starts_ends() {
    let v = [1, 2, 3];
    println!(
        "{} {} {}",
        v.starts_with(&[1, 2]),
        v.ends_with(&[3]),
        v.starts_with(&[])
    );
    let w = vec!["a".to_string()];
    println!("{}", w.starts_with(&["a".to_string()]));
}

fn case_rev_enumerate() {
    let v = ["a", "b", "c"];
    for (i, x) in v.iter().rev().enumerate() {
        println!("{} {}", i, x);
    }
    for (i, x) in v.iter().enumerate().rev() {
        println!("{} {}", i, x);
    }
}

fn case_sort_variants() {
    let mut v = vec![3, 1, 2];
    v.sort_unstable_by_key(|x| std::cmp::Reverse(*x));
    println!("{:?}", v);
    v.sort_unstable_by(|a, b| a.cmp(b));
    println!("{:?}", v);
    v.sort_by_key(|x| (x % 2, *x));
    println!("{:?}", v);
}

fn case_is_sorted() {
    let v = vec![1, 2, 2];
    println!(
        "{} {} {}",
        v.is_sorted(),
        v.is_sorted_by_key(|x| -x),
        v.is_sorted_by(|a, b| a < b)
    );
    let e: Vec<f64> = vec![];
    println!("{} {}", e.is_sorted(), [1.0, 0.5].is_sorted());
}

fn case_iter_zip_once() {
    let a = [1, 2];
    let b = ["x", "y"];
    for (p, q) in iter::zip(a, b) {
        println!("{} {}", p, q);
    }
    let c: Vec<i32> = iter::once(0)
        .chain(a.iter().copied())
        .chain(iter::once(9))
        .collect();
    println!("{:?}", c);
    let e: Vec<i32> = iter::empty().collect();
    println!("{:?}", e);
}

fn case_iter_repeat_n() {
    let v: Vec<i32> = std::iter::repeat_n(5, 3).collect();
    println!("{:?}", v);
    let s: String = std::iter::repeat("ab").take(3).collect();
    println!("{}", s);
    let s: String = std::iter::repeat_n('x', 4).collect();
    println!("{}", s);
}

fn case_iter_successors() {
    let v: Vec<u32> = std::iter::successors(Some(1u32), |x| x.checked_mul(10)).collect();
    println!("{:?}", v);
    let p: Vec<i32> =
        std::iter::successors(Some(100), |x| if *x > 1 { Some(x / 2) } else { None }).collect();
    println!("{:?}", p);
}

fn case_concat_strings() {
    let v = vec!["a", "b"];
    println!("{} {}", v.concat(), v.join("-"));
    let w = vec!["x".to_string(), "y".to_string()];
    println!("{}", w.concat());
}

fn case_dedup_family() {
    let mut v = vec![1, 1, 2, 3, 3];
    v.dedup();
    println!("{:?}", v);
    let mut w = vec![10, 11, 20];
    w.dedup_by_key(|x| *x / 10);
    println!("{:?}", w);
    let mut u = vec!["a", "A", "b"];
    u.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    println!("{:?}", u);
}

fn case_drain_ranges() {
    let mut v = vec![1, 2, 3, 4, 5];
    let d: Vec<i32> = v.drain(1..3).collect();
    println!("{:?} {:?}", d, v);
    let d: Vec<i32> = v.drain(..).collect();
    println!("{:?} {:?}", d, v);
    let mut w = vec![1, 2, 3];
    w.drain(..=1);
    println!("{:?}", w);
}

fn case_splice() {
    let mut v = vec![1, 2, 3, 4];
    let r: Vec<i32> = v.splice(1..3, [9, 8, 7]).collect();
    println!("{:?} {:?}", v, r);
}

fn case_split_at_checked() {
    let v = [1, 2, 3];
    let (a, b) = v.split_at(1);
    println!("{:?} {:?}", a, b);
    println!("{:?}", v.split_at_checked(5));
    println!("{:?}", v.split_at_checked(3));
}

fn case_get_range() {
    let v = [1, 2, 3];
    println!("{:?} {:?} {:?}", v.get(1..), v.get(2..5), v.get(..=1));
    println!("{:?}", v.get(9));
}

fn case_vec_misc() {
    let mut v = Vec::with_capacity(10);
    v.push(1);
    v.reserve(5);
    v.shrink_to_fit();
    println!("{}", v.len());
    v.insert(0, 7);
    println!("{:?}", v);
    println!("{:?}", v.pop());
    println!("{:?}", v.pop_if(|x| *x == 7));
    println!("{:?}", v.is_empty());
}

fn case_iter_last_nth() {
    let v = [4, 5, 6];
    println!(
        "{:?} {:?} {:?}",
        v.iter().last(),
        v.iter().nth(1),
        v.iter().nth_back(0)
    );
    println!("{:?}", v.iter().rposition(|x| *x == 4));
    println!("{:?}", v.iter().min_by_key(|x| (*x - 5i32).abs()));
}

fn case_iter_partition_unzip() {
    let (a, b): (Vec<i32>, Vec<i32>) = (1..7).partition(|x| x % 2 == 0);
    println!("{:?} {:?}", a, b);
    let (c, d): (Vec<i32>, Vec<char>) = vec![(1, 'a'), (2, 'b')].into_iter().unzip();
    println!("{:?} {:?}", c, d);
}

fn case_iter_cmp() {
    println!(
        "{:?} {} {}",
        [1, 2].iter().cmp([1, 3].iter()),
        [1, 2].iter().eq([1, 2].iter()),
        vec![1, 2].iter().lt(vec![2].iter())
    );
    println!("{}", [1, 2] < [1, 2]);
}

fn case_iter_try_fold() {
    let s = [1i32, 2, 3].iter().try_fold(0i32, |a, x| a.checked_add(*x));
    println!("{:?}", s);
    let t: Option<i32> = [i32::MAX, 1]
        .iter()
        .try_fold(0i32, |a, x| a.checked_add(*x));
    println!("{:?}", t);
}

fn case_iter_scan_skip() {
    let v: Vec<i32> = [1, 2, 3]
        .iter()
        .scan(0, |s, x| {
            *s += x;
            Some(*s)
        })
        .collect();
    println!("{:?}", v);
    println!("{:?}", (0..20).step_by(5).skip(1).collect::<Vec<_>>());
    println!(
        "{:?}",
        [1, 2, 3, 1]
            .iter()
            .skip_while(|x| **x < 3)
            .collect::<Vec<_>>()
    );
}

fn case_iter_sum_floats() {
    let s: f64 = [0.1, 0.2, 0.3].iter().sum();
    println!("{}", s);
    let p: f64 = [1.5, 2.0].iter().product();
    println!("{}", p);
    println!(
        "{:?}",
        [1.5, 0.5].iter().cloned().fold(f64::INFINITY, f64::min)
    );
}

fn case_iter_max_by_float() {
    let v = [1.5f64, 0.5, 2.5];
    println!("{:?}", v.iter().max_by(|a, b| a.partial_cmp(b).unwrap()));
    println!("{:?}", v.iter().copied().min_by(|a, b| a.total_cmp(b)));
}

fn case_iter_reduce() {
    println!("{:?}", (1..5).reduce(|a, b| a * b));
    println!(
        "{:?}",
        ["a", "bbb", "cc"]
            .iter()
            .copied()
            .reduce(|a, b| if a.len() >= b.len() { a } else { b })
    );
}

fn case_iter_flat_map_chars() {
    let v: Vec<char> = ["ab", "c"].iter().flat_map(|s| s.chars()).collect();
    println!("{:?}", v);
    let w: Vec<(usize, char)> = ["ab", "c"]
        .iter()
        .enumerate()
        .flat_map(|(i, s)| s.chars().map(move |c| (i, c)))
        .collect();
    println!("{:?}", w);
}

fn case_windows_pairs() {
    let v = [1, 4, 9];
    println!(
        "{:?}",
        v.windows(2).map(|w| w[1] - w[0]).collect::<Vec<i32>>()
    );
    println!("{}", v.windows(5).count());
    for w in v.windows(2) {
        if let [a, b] = w {
            println!("{} {}", a, b);
        }
    }
}

fn case_sort_floats() {
    let mut v = vec![2.5, -1.0, 9.0];
    v.sort_by(|a, b| b.partial_cmp(a).unwrap());
    println!("{:?}", v);
    v.sort_by(f64::total_cmp);
    println!("{:?}", v);
}

fn case_rotate() {
    let mut v = vec![1, 2, 3, 4];
    v.rotate_left(1);
    println!("{:?}", v);
    v.rotate_right(2);
    println!("{:?}", v);
    v.reverse();
    println!("{:?}", v);
    v.swap(0, 3);
    println!("{:?}", v);
    v.truncate(2);
    println!("{:?}", v);
}

fn case_binary_search_variants() {
    let v = [1, 3, 5, 7];
    println!("{:?} {:?}", v.binary_search(&5), v.binary_search(&4));
    println!("{:?}", v.binary_search_by(|x| x.cmp(&7)));
    println!("{:?}", v.binary_search_by_key(&6, |x| x * 2));
}

fn case_contains_iter() {
    let v = ["a", "b"];
    println!("{} {}", v.contains(&"a"), v.iter().any(|x| *x == "z"));
    let w = vec!["a".to_string()];
    println!("{}", w.contains(&"a".to_string()));
    println!("{}", w.iter().any(|s| s == "a"));
}

fn case_chunk_by() {
    let v = [1, 1, 2, 3, 3];
    for g in v.chunk_by(|a, b| a == b) {
        println!("{:?}", g);
    }
}

fn case_array_map() {
    let a = [1, 2, 3].map(|x| x * 2);
    println!("{:?}", a);
    let t: i32 = a.iter().sum();
    println!("{}", t);
}

fn case_repeat_slice() {
    println!("{:?} {}", [1, 2].repeat(2), "ab".repeat(2));
    println!("{:?}", vec![0; 3].iter().chain(&[1]).collect::<Vec<_>>());
}

fn case_swap_remove_retain() {
    let mut v = vec![1, 2, 3, 4];
    println!("{} {:?}", v.swap_remove(0), v);
    v.retain(|x| x % 2 == 0);
    println!("{:?}", v);
    v.retain_mut(|x| {
        *x += 1;
        *x > 3
    });
    println!("{:?}", v);
}

fn case_min_max_iter() {
    println!(
        "{:?} {:?}",
        [3, 1, 2].iter().min(),
        Vec::<i32>::new().iter().max()
    );
    println!("{:?}", ["b", "a"].iter().max());
    let (lo, hi) = [3, 1, 2]
        .iter()
        .fold((i32::MAX, i32::MIN), |(l, h), &x| (l.min(x), h.max(x)));
    println!("{} {}", lo, hi);
}

fn case_step_index_map() {
    let g = vec![vec![1, 2], vec![3, 4]];
    let t: Vec<Vec<i32>> = (0..2).map(|c| g.iter().map(|r| r[c]).collect()).collect();
    println!("{:?}", t);
    println!("{}", g.iter().flatten().sum::<i32>());
    println!("{:?}", g.iter().map(|r| r.iter().sum::<i32>()).max());
}

fn case_as_slice_eq() {
    let v = vec![1, 2];
    println!("{} {}", v == [1, 2], v.as_slice() == &[1, 2]);
    println!("{:?}", v.iter().zip(v.iter().skip(1)).collect::<Vec<_>>());
    println!("{:?}", v.first().zip(v.last()));
}

fn main() {
    case_splitn_closure();
    case_split_inclusive_closure();
    case_splitn_edges();
    case_split_closure();
    case_chunks_exact_remainder();
    case_rchunks();
    case_select_nth();
    case_select_nth_simple();
    case_extend_from_within();
    case_resize_with();
    case_join_nested();
    case_split_first_last();
    case_partition_point();
    case_copy_within();
    case_fill_with();
    case_starts_ends();
    case_rev_enumerate();
    case_sort_variants();
    case_is_sorted();
    case_iter_zip_once();
    case_iter_repeat_n();
    case_iter_successors();
    case_concat_strings();
    case_dedup_family();
    case_drain_ranges();
    case_splice();
    case_split_at_checked();
    case_get_range();
    case_vec_misc();
    case_iter_last_nth();
    case_iter_partition_unzip();
    case_iter_cmp();
    case_iter_try_fold();
    case_iter_scan_skip();
    case_iter_sum_floats();
    case_iter_max_by_float();
    case_iter_reduce();
    case_iter_flat_map_chars();
    case_windows_pairs();
    case_sort_floats();
    case_rotate();
    case_binary_search_variants();
    case_contains_iter();
    case_chunk_by();
    case_array_map();
    case_repeat_slice();
    case_swap_remove_retain();
    case_min_max_iter();
    case_step_index_map();
    case_as_slice_eq();
}
