package main

import (
	"bufio"
	"container/heap"
	"fmt"
	"os"
	"sort"
	"strconv"
)

type part struct {
	item int
	q    int64
}

type item struct {
	name          string
	yield         int64
	parts         []part
	stock, demand int64
	hasStock      bool
	runs          int64
}

var items []item

type queue []int

func (q queue) Len() int            { return len(q) }
func (q queue) Less(i, j int) bool  { return items[q[i]].name < items[q[j]].name }
func (q queue) Swap(i, j int)       { q[i], q[j] = q[j], q[i] }
func (q *queue) Push(x any)         { *q = append(*q, x.(int)) }
func (q *queue) Pop() any {
	old := *q
	x := old[len(old)-1]
	*q = old[:len(old)-1]
	return x
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string {
		sc.Scan()
		return sc.Text()
	}
	num := func() int64 {
		v, _ := strconv.ParseInt(word(), 10, 64)
		return v
	}
	ids := map[string]int{}
	id := func(s string) int {
		if i, ok := ids[s]; ok {
			return i
		}
		ids[s] = len(items)
		items = append(items, item{name: s})
		return len(items) - 1
	}
	r, s, o := num(), num(), num()
	for ; r > 0; r-- {
		n := id(word())
		y := num()
		k := num()
		ps := make([]part, k)
		for j := range ps {
			q := num()
			ps[j] = part{id(word()), q}
		}
		items[n].yield = y
		items[n].parts = ps
	}
	for ; s > 0; s-- {
		n := id(word())
		items[n].stock = num()
		items[n].hasStock = true
	}
	for ; o > 0; o-- {
		n := id(word())
		items[n].demand += num()
	}
	users := make([]int, len(items))
	for _, it := range items {
		for _, p := range it.parts {
			users[p.item]++
		}
	}
	var todo []int
	for i := range items {
		if users[i] == 0 {
			todo = append(todo, i)
		}
	}
	for h := 0; h < len(todo); h++ {
		it := &items[todo[h]]
		need := max(it.demand-it.stock, 0)
		if it.yield > 0 {
			it.runs = (need + it.yield - 1) / it.yield
		}
		for _, p := range it.parts {
			items[p.item].demand += it.runs * p.q
			users[p.item]--
			if users[p.item] == 0 {
				todo = append(todo, p.item)
			}
		}
	}
	order := make([]int, len(items))
	for i := range order {
		order[i] = i
	}
	sort.Slice(order, func(a, b int) bool { return items[order[a]].name < items[order[b]].name })
	for _, i := range order {
		it := &items[i]
		if it.yield == 0 && it.demand > it.stock {
			fmt.Fprintln(out, "buy", it.name, it.demand-it.stock)
		}
	}
	waits := make([]int, len(items))
	after := make([][]int, len(items))
	ready := &queue{}
	for _, i := range order {
		if items[i].runs == 0 {
			continue
		}
		for _, p := range items[i].parts {
			if items[p.item].runs > 0 {
				waits[i]++
				after[p.item] = append(after[p.item], i)
			}
		}
		if waits[i] == 0 {
			heap.Push(ready, i)
		}
	}
	for ready.Len() > 0 {
		i := heap.Pop(ready).(int)
		it := &items[i]
		fmt.Fprintln(out, "make", it.name, it.runs, it.runs*it.yield-max(it.demand-it.stock, 0))
		for _, j := range after[i] {
			waits[j]--
			if waits[j] == 0 {
				heap.Push(ready, j)
			}
		}
	}
	for _, i := range order {
		it := &items[i]
		if it.hasStock && it.stock > it.demand {
			fmt.Fprintln(out, "left", it.name, it.stock-it.demand)
		}
	}
	fmt.Fprintln(out, "done")
}
