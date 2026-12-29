package main

import (
	"bufio"
	"fmt"
	"os"
	"slices"
	"strconv"
)

type window struct {
	id         string
	x, y, w, h int64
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
	W, H, n := num(), num(), num()
	var st []window // bottom to top
	find := func(id string) int {
		for i := range st {
			if st[i].id == id {
				return i
			}
		}
		return -1
	}
	for k := int64(1); k <= n; k++ {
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
				continue
			}
			v := st[hit]
			st = append(slices.Delete(st, hit, hit+1), v)
			fmt.Fprintln(out, "hit", v.id)
			continue
		}
		id := word()
		i := find(id)
		var v window
		switch cmd {
		case "open":
			v = window{id: id}
			v.x, v.y, v.w, v.h = num(), num(), num(), num()
		case "move":
			v.x, v.y = num(), num()
		}
		if (cmd == "open") == (i >= 0) {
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
	// Coordinate compression, then painting from the top; every cell is painted once.
	clip := func(a, size, limit int64) (int64, int64) {
		lo := min(max(a, 0), limit)
		hi := min(max(a+size, 0), limit)
		return lo, hi
	}
	var xs, ys []int64
	for _, v := range st {
		a, b := clip(v.x, v.w, W)
		c, d := clip(v.y, v.h, H)
		xs = append(xs, a, b)
		ys = append(ys, c, d)
	}
	slices.Sort(xs)
	xs = slices.Compact(xs)
	slices.Sort(ys)
	ys = slices.Compact(ys)
	next := make([][]int32, len(xs))
	for i := range next {
		next[i] = make([]int32, len(ys)+1)
		for j := range next[i] {
			next[i][j] = int32(j)
		}
	}
	var covered int64
	for s := len(st) - 1; s >= 0; s-- {
		v := st[s]
		a, b := clip(v.x, v.w, W)
		c, d := clip(v.y, v.h, H)
		var area int64
		if a < b && c < d {
			i0, _ := slices.BinarySearch(xs, a)
			i1, _ := slices.BinarySearch(xs, b)
			j0, _ := slices.BinarySearch(ys, c)
			j1, _ := slices.BinarySearch(ys, d)
			for i := i0; i < i1; i++ {
				row := next[i]
				free := func(j int32) int32 {
					for row[j] != j {
						row[j] = row[row[j]]
						j = row[j]
					}
					return j
				}
				dx := xs[i+1] - xs[i]
				for j := free(int32(j0)); j < int32(j1); j = free(j + 1) {
					area += dx * (ys[j+1] - ys[j])
					row[j] = j + 1
				}
			}
		}
		covered += area
		fmt.Fprintln(out, v.id, area)
	}
	fmt.Fprintln(out, "desktop", W*H-covered)
}
