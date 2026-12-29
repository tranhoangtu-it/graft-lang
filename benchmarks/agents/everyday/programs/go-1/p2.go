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
	var r, c int
	fmt.Fscan(in, &r, &c)
	g := make([]string, r)
	for i := range g {
		fmt.Fscan(in, &g[i])
	}
	white := func(i, j int) bool {
		return i >= 0 && i < r && j >= 0 && j < c && g[i][j] != '#'
	}
	type entry struct {
		n int
		w string
	}
	var across, down []entry
	n, single := 0, 0
	count := map[string]int{}
	for i := 0; i < r; i++ {
		for j := 0; j < c; j++ {
			if !white(i, j) {
				continue
			}
			a := !white(i, j-1) && white(i, j+1)
			d := !white(i-1, j) && white(i+1, j)
			if !white(i, j-1) && !white(i, j+1) && !white(i-1, j) && !white(i+1, j) {
				single++
			}
			if a || d {
				n++
			}
			if a {
				var w []byte
				for k := j; white(i, k); k++ {
					w = append(w, g[i][k])
				}
				across = append(across, entry{n, string(w)})
				count[string(w)]++
			}
			if d {
				var w []byte
				for k := i; white(k, j); k++ {
					w = append(w, g[k][j])
				}
				down = append(down, entry{n, string(w)})
				count[string(w)]++
			}
		}
	}
	fmt.Fprintln(out, "across")
	for _, e := range across {
		fmt.Fprintln(out, e.n, e.w)
	}
	fmt.Fprintln(out, "down")
	for _, e := range down {
		fmt.Fprintln(out, e.n, e.w)
	}
	fmt.Fprintln(out, "single", single)
	var twice []string
	for w, m := range count {
		if m >= 2 {
			twice = append(twice, w)
		}
	}
	sort.Strings(twice)
	for _, w := range twice {
		fmt.Fprintln(out, "twice", w, count[w])
	}
}
