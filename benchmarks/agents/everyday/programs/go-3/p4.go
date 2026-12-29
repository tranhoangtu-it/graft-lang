package main

import (
	"bufio"
	"container/heap"
	"fmt"
	"os"
	"sort"
	"strconv"
)

type ing struct {
	item int
	q    int64
}

type item struct {
	name                  string
	y                     int64
	ings                  []ing
	stock, demand, runs   int64
	hasRecipe, hasStock   bool
	users                 []int
	pending, waiting      int
	need                  int64
}

var items []*item

type names []int

func (h names) Len() int            { return len(h) }
func (h names) Less(i, j int) bool  { return items[h[i]].name < items[h[j]].name }
func (h names) Swap(i, j int)       { h[i], h[j] = h[j], h[i] }
func (h *names) Push(x any)         { *h = append(*h, x.(int)) }
func (h *names) Pop() any {
	old := *h
	v := old[len(old)-1]
	*h = old[:len(old)-1]
	return v
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	next := func() string { sc.Scan(); return sc.Text() }
	num := func() int64 { v, _ := strconv.ParseInt(next(), 10, 64); return v }
	ids := map[string]int{}
	get := func() int {
		s := next()
		if i, ok := ids[s]; ok {
			return i
		}
		ids[s] = len(items)
		items = append(items, &item{name: s})
		return len(items) - 1
	}
	r, s, o := num(), num(), num()
	for ; r > 0; r-- {
		i := get()
		it := items[i]
		it.hasRecipe = true
		it.y = num()
		for k := num(); k > 0; k-- {
			q := num()
			j := get()
			it.ings = append(it.ings, ing{j, q})
			items[j].pending++
		}
	}
	for ; s > 0; s-- {
		i := get()
		items[i].stock = num()
		items[i].hasStock = true
	}
	for ; o > 0; o-- {
		i := get()
		items[i].demand += num()
	}
	var queue []int
	for i, it := range items {
		if it.pending == 0 {
			queue = append(queue, i)
		}
	}
	for k := 0; k < len(queue); k++ {
		it := items[queue[k]]
		it.need = max(it.demand-it.stock, 0)
		if it.hasRecipe {
			it.runs = (it.need + it.y - 1) / it.y
			for _, g := range it.ings {
				c := items[g.item]
				c.demand += it.runs * g.q
				c.pending--
				if c.pending == 0 {
					queue = append(queue, g.item)
				}
			}
		}
	}
	order := make([]int, len(items))
	for i := range order {
		order[i] = i
	}
	sort.Slice(order, func(a, b int) bool { return items[order[a]].name < items[order[b]].name })
	for _, i := range order {
		it := items[i]
		if !it.hasRecipe && it.need > 0 {
			fmt.Fprintf(out, "buy %s %d\n", it.name, it.need)
		}
	}
	h := &names{}
	for i, it := range items {
		if it.runs == 0 {
			continue
		}
		for _, g := range it.ings {
			if items[g.item].runs > 0 {
				it.waiting++
				items[g.item].users = append(items[g.item].users, i)
			}
		}
		if it.waiting == 0 {
			heap.Push(h, i)
		}
	}
	for h.Len() > 0 {
		it := items[heap.Pop(h).(int)]
		fmt.Fprintf(out, "make %s %d %d\n", it.name, it.runs, it.runs*it.y-it.need)
		for _, u := range it.users {
			items[u].waiting--
			if items[u].waiting == 0 {
				heap.Push(h, u)
			}
		}
	}
	for _, i := range order {
		it := items[i]
		if it.hasStock && it.stock > it.demand {
			fmt.Fprintf(out, "left %s %d\n", it.name, it.stock-it.demand)
		}
	}
	fmt.Fprintln(out, "done")
}
