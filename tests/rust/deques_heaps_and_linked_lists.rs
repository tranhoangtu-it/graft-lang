// What `VecDeque`, `BinaryHeap` and `LinkedList` have beside the functions for their ends. A heap gives
// its elements in the order it keeps them in, which is that of Rust.
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::collections::LinkedList;
use std::collections::VecDeque;

fn case_dq_split_off() {
    let mut d: VecDeque<i32> = (1..=5).collect();
    d.push_front(0);
    let e = d.split_off(4);
    println!("{:?} {:?}", d, e);
}

fn case_dq_iter_mut() {
    let mut d: VecDeque<i32> = (1..=3).collect();
    d.push_front(0);
    for x in d.iter_mut() {
        *x *= 2;
    }
    println!("{:?}", d);
    for x in &mut d {
        *x += 1;
    }
    println!("{:?}", d);
    d.iter_mut().for_each(|x| *x += 1);
    println!("{:?}", d);
}

fn case_dq_iter_mut_enum() {
    let mut d: VecDeque<i32> = (1..=3).collect();
    for (i, x) in d.iter_mut().enumerate() {
        *x += i as i32;
    }
    println!("{:?}", d);
    if let Some(x) = d.iter_mut().find(|x| **x == 3) {
        *x = 99;
    }
    println!("{:?}", d);
}

fn case_dq_range() {
    let d: VecDeque<i32> = (1..=5).collect();
    println!("{:?}", d.range(1..3).collect::<Vec<_>>());
    for x in d.range(3..) {
        println!("{}", x);
    }
    println!("{}", d.range(..=1).sum::<i32>());
}

fn case_dq_swap_remove() {
    let mut d: VecDeque<i32> = (1..=5).collect();
    println!("{:?} {:?}", d.swap_remove_back(0), d.swap_remove_front(3));
    println!("{:?}", d);
    println!("{:?}", d.swap_remove_back(9));
}

fn case_dq_contiguous() {
    let mut d: VecDeque<i32> = VecDeque::new();
    d.push_back(2);
    d.push_front(3);
    d.push_front(1);
    d.make_contiguous().sort();
    println!("{:?}", d);
    println!("{:?}", d.as_slices().0);
}

fn case_dq_rotate() {
    let mut d: VecDeque<i32> = (1..=5).collect();
    d.rotate_left(2);
    println!("{:?}", d);
    d.rotate_right(1);
    println!("{:?}", d);
    d.resize(7, 0);
    println!("{:?}", d);
    d.truncate(2);
    println!("{:?}", d);
    d.resize_with(3, || 8);
    println!("{:?}", d);
}

fn case_dq_search() {
    let d: VecDeque<i32> = [1, 3, 5].into();
    println!("{:?} {:?}", d.binary_search(&3), d.binary_search(&4));
    println!("{} {}", d.contains(&5), d.partition_point(|x| *x < 4));
    println!("{:?}", d.binary_search_by(|x| x.cmp(&5)));
}

fn case_dq_index() {
    let mut d = VecDeque::from(vec![1, 2, 3]);
    d[1] = 9;
    println!("{} {:?} {:?}", d[1], d.get(5), d.get(0));
    if let Some(x) = d.get_mut(0) {
        *x = 7;
    }
    println!("{:?} {:?} {:?}", d.front(), d.back(), d.len());
    *d.front_mut().unwrap() += 1;
    *d.back_mut().unwrap() += 1;
    println!("{:?}", d);
}

fn case_dq_extend_drain() {
    let mut d = VecDeque::from([1, 2]);
    d.extend([3, 4]);
    d.extend(vec![5].iter());
    let v: Vec<i32> = d.drain(..2).collect();
    println!("{:?} {:?}", d, v);
    let mut e = VecDeque::from([8]);
    d.append(&mut e);
    println!("{:?} {:?}", d, e);
    let w: Vec<i32> = d.into_iter().collect();
    println!("{:?}", w);
    let u = Vec::from(VecDeque::from([1]));
    println!("{:?}", u);
}

fn case_dq_insert_remove() {
    let mut d = VecDeque::from([1, 2, 3]);
    d.insert(1, 9);
    println!("{:?} {:?}", d.remove(0), d);
    d.retain(|x| *x > 2);
    println!("{:?}", d);
    d.swap(0, 1);
    println!("{:?}", d);
    d.clear();
    println!("{:?} {}", d.pop_front(), d.is_empty());
}

fn case_dq_rev_iter() {
    let d = VecDeque::from([1, 2, 3]);
    println!("{:?}", d.iter().rev().collect::<Vec<_>>());
    println!("{:?} {:?}", d.iter().max(), d.iter().position(|x| *x == 2));
    println!("{:?}", d.iter().skip(1).copied().collect::<VecDeque<i32>>());
}

fn case_heap_iter() {
    let h = BinaryHeap::from([1, 5, 3]);
    let mut v: Vec<i32> = h.iter().copied().collect();
    v.sort();
    println!("{:?}", v);
    println!("{} {}", h.iter().sum::<i32>(), h.len());
    println!("{:?}", h.iter().max());
    let mut w = h.into_vec();
    w.sort();
    println!("{:?}", w);
}

fn case_heap_append_retain() {
    let mut h = BinaryHeap::from([1, 5, 3]);
    let mut g = BinaryHeap::from([9, 2]);
    h.append(&mut g);
    println!("{} {}", h.len(), g.len());
    h.retain(|x| x % 2 == 1);
    println!("{:?}", h.clone().into_sorted_vec());
    h.extend([4, 4]);
    while let Some(x) = h.pop() {
        print!("{} ", x);
    }
    println!();
}

fn case_heap_drain() {
    let mut h = BinaryHeap::from([1, 5, 3]);
    let mut v: Vec<i32> = h.drain().collect();
    v.sort();
    println!("{:?} {}", v, h.is_empty());
    let mut u: Vec<i32> = BinaryHeap::from([3, 4]).into_iter().collect();
    u.sort();
    println!("{:?}", u);
}

fn case_heap_reverse() {
    let mut h = BinaryHeap::new();
    h.push(Reverse((3, 'a')));
    h.push(Reverse((1, 'b')));
    if let Some(Reverse((n, c))) = h.peek() {
        println!("{} {}", n, c);
    }
    println!("{:?}", h.pop());
}

fn case_list_basic() {
    let mut l: LinkedList<i32> = LinkedList::new();
    l.push_back(2);
    l.push_back(3);
    l.push_front(1);
    println!("{:?} {} {:?} {:?}", l, l.len(), l.front(), l.back());
    for x in l.iter() {
        println!("{}", x);
    }
    println!("{:?} {:?} {:?}", l.pop_front(), l.pop_back(), l);
}

fn case_list_more() {
    let mut l = LinkedList::from([1, 2, 3]);
    for x in l.iter_mut() {
        *x *= 10;
    }
    let mut m = LinkedList::new();
    m.push_back(7);
    l.append(&mut m);
    println!("{:?} {:?} {}", l, m, l.contains(&7));
    let t = l.split_off(2);
    println!("{:?} {:?}", l, t);
    if let Some(x) = l.front_mut() {
        *x = 0;
    }
    println!("{:?} {}", l, l.is_empty());
    let v: Vec<i32> = t.into_iter().rev().collect();
    println!("{:?}", v);
    l.clear();
    println!("{:?}", l);
}

fn case_list_collect() {
    let l: LinkedList<String> = ["a", "b"].iter().map(|s| s.to_string()).collect();
    println!("{:?} {:?}", l, l.iter().map(|s| s.len()).sum::<usize>());
    for s in &l {
        println!("{}", s);
    }
    for s in l {
        println!("{}", s);
    }
}

fn main() {
    case_dq_split_off();
    case_dq_iter_mut();
    case_dq_iter_mut_enum();
    case_dq_range();
    case_dq_swap_remove();
    case_dq_contiguous();
    case_dq_rotate();
    case_dq_search();
    case_dq_index();
    case_dq_extend_drain();
    case_dq_insert_remove();
    case_dq_rev_iter();
    case_heap_iter();
    case_heap_append_retain();
    case_heap_drain();
    case_heap_reverse();
    case_list_basic();
    case_list_more();
    case_list_collect();
}
