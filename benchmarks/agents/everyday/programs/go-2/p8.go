package main

import (
	"bufio"
	"fmt"
	"os"
	"slices"
	"strconv"
)

type win struct {
	id         string
	x, y, w, h int64
}

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string { sc.Scan(); return sc.Text() }
	num := func() int64 { v, _ := strconv.ParseInt(word(), 10, 64); return v }
	W, H, n := num(), num(), int(num())
	var st []win // bottom to top
	find := func(id string) int {
		for i := range st {
			if st[i].id == id {
				return i
			}
		}
		return -1
	}
	for k := 1; k <= n; k++ {
		cmd := word()
		if cmd == "click" {
			x, y := num(), num()
			hit := -1
			if x >= 0 && x < W && y >= 0 && y < H {
				for i := len(st) - 1; i >= 0; i-- {
					v := &st[i]
					if x >= v.x && x < v.x+v.w && y >= v.y && y < v.y+v.h {
						hit = i
						break
					}
				}
			}
			if hit < 0 {
				fmt.Fprintln(out, "miss")
			} else {
				v := st[hit]
				st = append(slices.Delete(st, hit, hit+1), v)
				fmt.Fprintln(out, "hit", v.id)
			}
			continue
		}
		id := word()
		i := find(id)
		var v win
		switch cmd {
		case "open":
			v = win{id: id}
			v.x, v.y, v.w, v.h = num(), num(), num(), num()
		case "move":
			v.x, v.y = num(), num()
		}
		if (cmd == "open") != (i < 0) {
			fmt.Fprintln(out, "error", k)
			continue
		}
		switch cmd {
		case "open":
			st = append(st, v)
		case "close":
			st = slices.Delete(st, i, i+1)
		case "raise":
			v = st[i]
			st = append(slices.Delete(st, i, i+1), v)
		case "lower":
			v = st[i]
			st = slices.Insert(slices.Delete(st, i, i+1), 0, v)
		case "move":
			st[i].x, st[i].y = v.x, v.y
		}
	}
	clip := func(a, len, lim int64) (int64, int64) {
		return min(max(a, 0), lim), min(max(a+len, 0), lim)
	}
	xs := []int64{0, W}
	ys := []int64{0, H}
	for _, v := range st {
		a, b := clip(v.x, v.w, W)
		c, d := clip(v.y, v.h, H)
		xs = append(xs, a, b)
		ys = append(ys, c, d)
	}
	slices.Sort(xs)
	slices.Sort(ys)
	xs = slices.Compact(xs)
	ys = slices.Compact(ys)
	next := make([][]int32, len(ys)-1)
	for r := range next {
		next[r] = make([]int32, len(xs))
		for i := range next[r] {
			next[r][i] = int32(i)
		}
	}
	free := W * H
	areas := make([]int64, len(st))
	for i := len(st) - 1; i >= 0; i-- {
		v := st[i]
		a, b := clip(v.x, v.w, W)
		c, d := clip(v.y, v.h, H)
		if a >= b || c >= d {
			continue
		}
		x0, _ := slices.BinarySearch(xs, a)
		x1, _ := slices.BinarySearch(xs, b)
		y0, _ := slices.BinarySearch(ys, c)
		y1, _ := slices.BinarySearch(ys, d)
		var area int64
		for r := y0; r < y1; r++ {
			p := next[r]
			find := func(j int32) int32 {
				for p[j] != j {
					p[j] = p[p[j]]
					j = p[j]
				}
				return j
			}
			hgt := ys[r+1] - ys[r]
			for j := find(int32(x0)); j < int32(x1); j = find(j + 1) {
				area += (xs[j+1] - xs[j]) * hgt
				p[j] = j + 1
			}
		}
		areas[i] = area
		free -= area
	}
	for i := len(st) - 1; i >= 0; i-- {
		fmt.Fprintln(out, st[i].id, areas[i])
	}
	fmt.Fprintln(out, "desktop", free)
}
