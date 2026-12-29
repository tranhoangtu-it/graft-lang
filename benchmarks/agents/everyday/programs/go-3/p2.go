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
	white := func(i, j int) bool { return i >= 0 && j >= 0 && i < r && j < c && g[i][j] != '#' }
	type word struct {
		n int
		s string
	}
	var across, down []word
	n, single := 0, 0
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
				k := j
				for white(i, k) {
					k++
				}
				across = append(across, word{n, g[i][j:k]})
			}
			if d {
				var b []byte
				for k := i; white(k, j); k++ {
					b = append(b, g[k][j])
				}
				down = append(down, word{n, string(b)})
			}
		}
	}
	count := map[string]int{}
	fmt.Fprintln(out, "across")
	for _, w := range across {
		fmt.Fprintln(out, w.n, w.s)
		count[w.s]++
	}
	fmt.Fprintln(out, "down")
	for _, w := range down {
		fmt.Fprintln(out, w.n, w.s)
		count[w.s]++
	}
	fmt.Fprintln(out, "single", single)
	var keys []string
	for s, m := range count {
		if m > 1 {
			keys = append(keys, s)
		}
	}
	sort.Strings(keys)
	for _, s := range keys {
		fmt.Fprintln(out, "twice", s, count[s])
	}
}
