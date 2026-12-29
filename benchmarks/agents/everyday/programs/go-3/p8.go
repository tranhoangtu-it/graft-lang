package main

import (
	"bufio"
	"fmt"
	"os"
	"slices"
	"strconv"
)

type window struct {
	id           string
	x, y, w, h   int64
	area         int64
	x0, x1       int64
	y0, y1       int64
	i0, i1       int
	j0, j1       int
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	next := func() string { sc.Scan(); return sc.Text() }
	num := func() int64 { v, _ := strconv.ParseInt(next(), 10, 64); return v }
	W, H, n := num(), num(), int(num())
	var stack []*window // bottom to top
	open := map[string]*window{}
	remove := func(v *window) {
		i := slices.Index(stack, v)
		stack = slices.Delete(stack, i, i+1)
	}
	for k := 1; k <= n; k++ {
		cmd := next()
		if cmd == "click" {
			x, y := num(), num()
			var hit *window
			if x >= 0 && x < W && y >= 0 && y < H {
				for i := len(stack) - 1; i >= 0; i-- {
					v := stack[i]
					if x >= v.x && x < v.x+v.w && y >= v.y && y < v.y+v.h {
						hit = v
						break
					}
				}
			}
			if hit == nil {
				fmt.Fprintln(out, "miss")
			} else {
				remove(hit)
				stack = append(stack, hit)
				fmt.Fprintln(out, "hit", hit.id)
			}
			continue
		}
		id := next()
		v := open[id]
		if cmd == "open" {
			x, y, w, h := num(), num(), num(), num()
			if v != nil {
				fmt.Fprintln(out, "error", k)
				continue
			}
			v = &window{id: id, x: x, y: y, w: w, h: h}
			open[id] = v
			stack = append(stack, v)
			continue
		}
		var x, y int64
		if cmd == "move" {
			x, y = num(), num()
		}
		if v == nil {
			fmt.Fprintln(out, "error", k)
			continue
		}
		switch cmd {
		case "close":
			remove(v)
			delete(open, id)
		case "raise":
			remove(v)
			stack = append(stack, v)
		case "lower":
			remove(v)
			stack = slices.Insert(stack, 0, v)
		case "move":
			v.x, v.y = x, y
		}
	}
	xs := []int64{0, W}
	ys := []int64{0, H}
	for _, v := range stack {
		v.x0, v.x1 = max(v.x, 0), min(v.x+v.w, W)
		v.y0, v.y1 = max(v.y, 0), min(v.y+v.h, H)
		if v.x0 < v.x1 && v.y0 < v.y1 {
			xs = append(xs, v.x0, v.x1)
			ys = append(ys, v.y0, v.y1)
		}
	}
	slices.Sort(xs)
	xs = slices.Compact(xs)
	slices.Sort(ys)
	ys = slices.Compact(ys)
	var visible []*window // top to bottom
	for i := len(stack) - 1; i >= 0; i-- {
		v := stack[i]
		if v.x0 < v.x1 && v.y0 < v.y1 {
			v.i0, _ = slices.BinarySearch(xs, v.x0)
			v.i1, _ = slices.BinarySearch(xs, v.x1)
			v.j0, _ = slices.BinarySearch(ys, v.y0)
			v.j1, _ = slices.BinarySearch(ys, v.y1)
			visible = append(visible, v)
		}
	}
	link := make([]int, len(ys))
	find := func(j int) int {
		for link[j] != j {
			link[j] = link[link[j]]
			j = link[j]
		}
		return j
	}
	covered := int64(0)
	for i := 0; i+1 < len(xs); i++ {
		width := xs[i+1] - xs[i]
		for j := range link {
			link[j] = j
		}
		for _, v := range visible {
			if v.i0 > i || v.i1 <= i {
				continue
			}
			for j := find(v.j0); j < v.j1; j = find(j + 1) {
				a := width * (ys[j+1] - ys[j])
				v.area += a
				covered += a
				link[j] = j + 1
			}
		}
	}
	for i := len(stack) - 1; i >= 0; i-- {
		fmt.Fprintln(out, stack[i].id, stack[i].area)
	}
	fmt.Fprintln(out, "desktop", W*H-covered)
}
