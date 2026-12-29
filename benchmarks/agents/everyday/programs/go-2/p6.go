package main

import (
	"bufio"
	"fmt"
	"os"
)

type robot struct {
	pos, d, fails int
	prog          string
}

func main() {
	in := bufio.NewReader(os.Stdin)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	var H, W, K int
	fmt.Fscan(in, &H, &W, &K)
	W2 := W + 2
	N := (H + 2) * W2
	wall := make([]bool, N)
	for i := range wall {
		wall[i] = true
	}
	for r := 1; r <= H; r++ {
		var s string
		fmt.Fscan(in, &s)
		for c := 1; c <= W; c++ {
			wall[r*W2+c] = s[c-1] == '#'
		}
	}
	occ := make([]int, N)
	for i := range occ {
		occ[i] = -1
	}
	rb := make([]robot, K)
	maxLen := 0
	for i := range rb {
		var r, c int
		var d string
		fmt.Fscan(in, &r, &c, &d, &rb[i].prog)
		rb[i].pos = r*W2 + c
		switch d {
		case "E":
			rb[i].d = 1
		case "S":
			rb[i].d = 2
		case "W":
			rb[i].d = 3
		}
		occ[rb[i].pos] = i
		maxLen = max(maxLen, len(rb[i].prog))
	}
	delta := []int{-W2, 1, W2, -1}
	cnt := make([]int, N)
	target := make([]int, K)
	for i := range target {
		target[i] = -1
	}
	state := make([]int, K) // 0 unknown, 1 on path, 2 ok, 3 fail
	active := make([]int, K)
	for i := range active {
		active[i] = i
	}
	total, first := 0, 0
	var movers, path []int
	for t := 1; t <= maxLen; t++ {
		movers = movers[:0]
		n := 0
		for _, i := range active {
			r := &rb[i]
			if len(r.prog) < t {
				continue
			}
			active[n] = i
			n++
			switch r.prog[t-1] {
			case 'L':
				r.d = (r.d + 3) % 4
			case 'R':
				r.d = (r.d + 1) % 4
			case 'F':
				target[i] = r.pos + delta[r.d]
				cnt[target[i]]++
				state[i] = 0
				movers = append(movers, i)
			}
		}
		active = active[:n]
		for _, i := range movers {
			if wall[target[i]] || cnt[target[i]] > 1 {
				state[i] = 3
			}
		}
		for _, i := range movers {
			if state[i] != 0 {
				continue
			}
			path = path[:0]
			j := i
			result := 0
			for result == 0 {
				state[j] = 1
				path = append(path, j)
				o := occ[target[j]]
				switch {
				case o < 0:
					result = 2
				case target[o] < 0:
					result = 3
				case target[o] == rb[j].pos:
					result = 3
				case state[o] == 1:
					result = 2
				case state[o] != 0:
					result = state[o]
				default:
					j = o
				}
			}
			for _, p := range path {
				state[p] = result
			}
		}
		for _, i := range movers {
			if state[i] == 2 {
				occ[rb[i].pos] = -1
			} else {
				rb[i].fails++
				total++
				if first == 0 {
					first = t
				}
			}
		}
		for _, i := range movers {
			if state[i] == 2 {
				rb[i].pos = target[i]
				occ[target[i]] = i
			}
			cnt[target[i]] = 0
		}
		for _, i := range movers {
			target[i] = -1
		}
	}
	for i := range rb {
		r := &rb[i]
		fmt.Fprintf(out, "%d %d %c %d\n", r.pos/W2, r.pos%W2, "NESW"[r.d], r.fails)
	}
	fmt.Fprintf(out, "failed %d\n", total)
	if first == 0 {
		fmt.Fprintln(out, "first none")
	} else {
		fmt.Fprintf(out, "first %d\n", first)
	}
}
