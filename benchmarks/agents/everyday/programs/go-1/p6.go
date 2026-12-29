package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

type robot struct {
	r, c, d, fails int
	prog           string
	target         int
	state          int // of the current tick: 0 open, 1 on the path, 2 moves, 3 fails
	moving         bool
}

func main() {
	in := bufio.NewReader(os.Stdin)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	var h, w, k int
	fmt.Fscan(in, &h, &w, &k)
	g := make([]string, h)
	for i := range g {
		fmt.Fscan(in, &g[i])
	}
	occ := make([]int, h*w) // robot index + 1
	bots := make([]robot, k)
	longest := 0
	for i := range bots {
		b := &bots[i]
		var d string
		fmt.Fscan(in, &b.r, &b.c, &d, &b.prog)
		b.r--
		b.c--
		b.d = strings.Index("NESW", d)
		occ[b.r*w+b.c] = i + 1
		longest = max(longest, len(b.prog))
	}
	dr := [4]int{-1, 0, 1, 0}
	dc := [4]int{0, 1, 0, -1}
	wanted := make([]int, h*w)
	var movers, path []int
	failed, first := 0, 0
	for t := 0; t < longest; t++ {
		movers = movers[:0]
		for i := range bots {
			b := &bots[i]
			b.moving = false
			if t >= len(b.prog) {
				continue
			}
			switch b.prog[t] {
			case 'L':
				b.d = (b.d + 3) % 4
			case 'R':
				b.d = (b.d + 1) % 4
			case 'F':
				b.moving = true
				b.state = 0
				movers = append(movers, i)
				nr, nc := b.r+dr[b.d], b.c+dc[b.d]
				if nr < 0 || nr >= h || nc < 0 || nc >= w || g[nr][nc] == '#' {
					b.target = -1
				} else {
					b.target = nr*w + nc
					wanted[b.target]++
				}
			}
		}
		for _, start := range movers {
			path = path[:0]
			result := 0
			for x := start; result == 0; {
				b := &bots[x]
				if b.state >= 2 {
					result = b.state
					break
				}
				if b.state == 1 {
					result = 2 // a closed circle
					break
				}
				b.state = 1
				path = append(path, x)
				if b.target < 0 || wanted[b.target] > 1 {
					result = 3
				} else if o := occ[b.target] - 1; o < 0 {
					result = 2
				} else if !bots[o].moving || bots[o].target == b.r*w+b.c {
					result = 3
				} else {
					x = o
				}
			}
			for _, x := range path {
				bots[x].state = result
			}
		}
		for _, i := range movers {
			b := &bots[i]
			if b.target >= 0 {
				wanted[b.target] = 0
			}
			if b.state == 2 {
				occ[b.r*w+b.c] = 0
			} else {
				b.fails++
				failed++
				if first == 0 {
					first = t + 1
				}
			}
		}
		for _, i := range movers {
			b := &bots[i]
			if b.state == 2 {
				occ[b.target] = i + 1
				b.r, b.c = b.target/w, b.target%w
			}
		}
	}
	for _, b := range bots {
		fmt.Fprintf(out, "%d %d %c %d\n", b.r+1, b.c+1, "NESW"[b.d], b.fails)
	}
	fmt.Fprintln(out, "failed", failed)
	if first == 0 {
		fmt.Fprintln(out, "first none")
	} else {
		fmt.Fprintln(out, "first", first)
	}
}
