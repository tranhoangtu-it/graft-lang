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
	state          int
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
	robots := make([]*robot, k)
	occ := make([]int, h*w)
	cnt := make([]int, h*w)
	var active []int
	for i := range robots {
		x := &robot{}
		var d string
		fmt.Fscan(in, &x.r, &x.c, &d, &x.prog)
		x.r--
		x.c--
		x.d = strings.Index("NESW", d)
		robots[i] = x
		occ[x.r*w+x.c] = i + 1
		active = append(active, i)
	}
	dr := []int{-1, 0, 1, 0}
	dc := []int{0, 1, 0, -1}
	failed, first := 0, 0
	const (
		unknown = iota
		visiting
		good
		bad
	)
	for t := 0; len(active) > 0; t++ {
		keep := active[:0]
		for _, i := range active {
			if t < len(robots[i].prog) {
				keep = append(keep, i)
			}
		}
		active = keep
		var movers []int
		for _, i := range active {
			x := robots[i]
			switch x.prog[t] {
			case 'L':
				x.d = (x.d + 3) % 4
			case 'R':
				x.d = (x.d + 1) % 4
			case 'F':
				x.moving = true
				x.state = unknown
				movers = append(movers, i)
				nr, nc := x.r+dr[x.d], x.c+dc[x.d]
				if nr < 0 || nc < 0 || nr >= h || nc >= w || g[nr][nc] == '#' {
					x.target = -1
					x.state = bad
				} else {
					x.target = nr*w + nc
					cnt[x.target]++
				}
			}
		}
		for _, i := range movers {
			x := robots[i]
			if x.state == bad {
				continue
			}
			if cnt[x.target] > 1 {
				x.state = bad
				continue
			}
			if o := occ[x.target]; o != 0 {
				y := robots[o-1]
				if !y.moving || y.target == x.r*w+x.c {
					x.state = bad
				}
			}
		}
		for _, i := range movers {
			var path []*robot
			x := robots[i]
			result := good
			for {
				if x.state == good || x.state == bad {
					result = x.state
					break
				}
				if x.state == visiting {
					break
				}
				x.state = visiting
				path = append(path, x)
				o := occ[x.target]
				if o == 0 {
					break
				}
				x = robots[o-1]
			}
			for _, y := range path {
				y.state = result
			}
		}
		for _, i := range movers {
			x := robots[i]
			if x.target >= 0 {
				cnt[x.target] = 0
			}
			if x.state == good {
				occ[x.r*w+x.c] = 0
			} else {
				x.fails++
				failed++
				if first == 0 {
					first = t + 1
				}
			}
		}
		for _, i := range movers {
			x := robots[i]
			x.moving = false
			if x.state == good {
				x.r, x.c = x.target/w, x.target%w
				occ[x.target] = i + 1
			}
		}
	}
	for _, x := range robots {
		fmt.Fprintf(out, "%d %d %c %d\n", x.r+1, x.c+1, "NESW"[x.d], x.fails)
	}
	fmt.Fprintf(out, "failed %d\n", failed)
	if first == 0 {
		fmt.Fprintln(out, "first none")
	} else {
		fmt.Fprintf(out, "first %d\n", first)
	}
}
