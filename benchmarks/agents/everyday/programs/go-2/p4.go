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
	q    int64
	item int
}

type item struct {
	name                       string
	y, stock, demand, runs     int64
	need                       int64
	hasRecipe, hasStock        bool
	ings                       []ing
	users                      []int
	pending                    int
}

var items []*item

type h []int

func (a h) Len() int             { return len(a) }
func (a h) Less(i, j int) bool   { return items[a[i]].name < items[a[j]].name }
func (a h) Swap(i, j int)        { a[i], a[j] = a[j], a[i] }
func (a *h) Push(x any)          { *a = append(*a, x.(int)) }
func (a *h) Pop() any {
	o := *a
	x := o[len(o)-1]
	*a = o[:len(o)-1]
	return x
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string { sc.Scan(); return sc.Text() }
	num := func() int64 { v, _ := strconv.ParseInt(word(), 10, 64); return v }
	ids := map[string]int{}
	get := func() int {
		s := word()
		if i, ok := ids[s]; ok {
			return i
		}
		ids[s] = len(items)
		items = append(items, &item{name: s})
		return len(items) - 1
	}
	R, S, O := num(), num(), num()
	for ; R > 0; R-- {
		i := get()
		it := items[i]
		it.hasRecipe = true
		it.y = num()
		for k := num(); k > 0; k-- {
			q := num()
			j := get()
			it.ings = append(it.ings, ing{q, j})
			items[j].users = append(items[j].users, i)
		}
	}
	for ; S > 0; S-- {
		it := items[get()]
		it.hasStock = true
		it.stock = num()
	}
	for ; O > 0; O-- {
		it := items[get()]
		it.demand += num()
	}
	var queue []int
	for i, it := range items {
		it.pending = len(it.users)
		if it.pending == 0 {
			queue = append(queue, i)
		}
	}
	for k := 0; k < len(queue); k++ {
		it := items[queue[k]]
		it.need = max(it.demand-it.stock, 0)
		if it.hasRecipe {
			it.runs = (it.need + it.y - 1) / it.y
		}
		for _, g := range it.ings {
			c := items[g.item]
			c.demand += it.runs * g.q
			c.pending--
			if c.pending == 0 {
				queue = append(queue, g.item)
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
	ready := &h{}
	for _, it := range items {
		it.pending = 0
		for _, g := range it.ings {
			if items[g.item].runs > 0 {
				it.pending++
			}
		}
	}
	for _, i := range order {
		if items[i].runs > 0 && items[i].pending == 0 {
			heap.Push(ready, i)
		}
	}
	for ready.Len() > 0 {
		it := items[heap.Pop(ready).(int)]
		fmt.Fprintf(out, "make %s %d %d\n", it.name, it.runs, it.runs*it.y-it.need)
		for _, u := range it.users {
			c := items[u]
			c.pending--
			if c.pending == 0 && c.runs > 0 {
				heap.Push(ready, u)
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
