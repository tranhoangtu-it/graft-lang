package main

import (
	"bufio"
	"fmt"
	"os"
	"sort"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	var R, C int
	fmt.Fscan(in, &R, &C)
	g := make([]string, R)
	for i := range g {
		fmt.Fscan(in, &g[i])
	}
	white := func(r, c int) bool { return r >= 0 && r < R && c >= 0 && c < C && g[r][c] != '#' }
	var across, down []string
	count := map[string]int{}
	used := make([]bool, R*C)
	n := 0
	for r := 0; r < R; r++ {
		for c := 0; c < C; c++ {
			if !white(r, c) {
				continue
			}
			a := !white(r, c-1) && white(r, c+1)
			d := !white(r-1, c) && white(r+1, c)
			if a || d {
				n++
			}
			if a {
				e := c
				for white(r, e) {
					used[r*C+e] = true
					e++
				}
				w := g[r][c:e]
				count[w]++
				across = append(across, fmt.Sprintf("%d %s", n, w))
			}
			if d {
				var b []byte
				for e := r; white(e, c); e++ {
					used[e*C+c] = true
					b = append(b, g[e][c])
				}
				w := string(b)
				count[w]++
				down = append(down, fmt.Sprintf("%d %s", n, w))
			}
		}
	}
	single := 0
	for r := 0; r < R; r++ {
		for c := 0; c < C; c++ {
			if white(r, c) && !used[r*C+c] {
				single++
			}
		}
	}
	fmt.Fprintln(out, "across")
	for _, s := range across {
		fmt.Fprintln(out, s)
	}
	fmt.Fprintln(out, "down")
	for _, s := range down {
		fmt.Fprintln(out, s)
	}
	fmt.Fprintln(out, "single", single)
	var tw []string
	for w, m := range count {
		if m >= 2 {
			tw = append(tw, w)
		}
	}
	sort.Strings(tw)
	for _, w := range tw {
		fmt.Fprintln(out, "twice", w, count[w])
	}
}
