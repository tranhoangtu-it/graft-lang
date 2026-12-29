package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
)

const L = 17

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string { sc.Scan(); return sc.Text() }
	n, _ := strconv.Atoi(word())
	q, _ := strconv.Atoi(word())
	ids := make(map[string]int, n)
	male := make([]bool, n)
	pn := make([]string, n)
	for i := 0; i < n; i++ {
		ids[word()] = i
		male[i] = word() == "m"
		pn[i] = word()
	}
	var up [L][]int
	for k := range up {
		up[k] = make([]int, n)
	}
	children := make([][]int, n)
	var order []int
	root := make([]int, n)
	depth := make([]int, n)
	for i := 0; i < n; i++ {
		if pn[i] == "-" {
			up[0][i] = i
			root[i] = i
			order = append(order, i)
		} else {
			p := ids[pn[i]]
			up[0][i] = p
			children[p] = append(children[p], i)
		}
	}
	for k := 0; k < len(order); k++ {
		v := order[k]
		for _, c := range children[v] {
			depth[c] = depth[v] + 1
			root[c] = root[v]
			order = append(order, c)
		}
	}
	for k := 1; k < L; k++ {
		for v := 0; v < n; v++ {
			up[k][v] = up[k-1][up[k-1][v]]
		}
	}
	lift := func(v, d int) int {
		for k := 0; k < L; k++ {
			if d>>k&1 == 1 {
				v = up[k][v]
			}
		}
		return v
	}
	for ; q > 0; q-- {
		A := ids[word()]
		B := ids[word()]
		if root[A] != root[B] {
			fmt.Fprintln(out, "unrelated")
			continue
		}
		x, y := A, B
		if depth[x] > depth[y] {
			x = lift(x, depth[x]-depth[y])
		} else {
			y = lift(y, depth[y]-depth[x])
		}
		if x != y {
			for k := L - 1; k >= 0; k-- {
				if up[k][x] != up[k][y] {
					x, y = up[k][x], up[k][y]
				}
			}
			x = up[0][x]
		}
		a, b := depth[A]-depth[x], depth[B]-depth[x]
		pick := func(m, f string) string {
			if male[A] {
				return m
			}
			return f
		}
		great := func(g int, m, f string) string {
			return fmt.Sprintf("%dx great-%s", g, pick(m, f))
		}
		var s string
		switch {
		case a == 0 && b == 0:
			s = "self"
		case a == 0 && b == 1:
			s = pick("father", "mother")
		case a == 0 && b == 2:
			s = pick("grandfather", "grandmother")
		case a == 0:
			s = great(b-2, "grandfather", "grandmother")
		case b == 0 && a == 1:
			s = pick("son", "daughter")
		case b == 0 && a == 2:
			s = pick("grandson", "granddaughter")
		case b == 0:
			s = great(a-2, "grandson", "granddaughter")
		case a == 1 && b == 1:
			s = pick("brother", "sister")
		case a == 1 && b == 2:
			s = pick("uncle", "aunt")
		case a == 1:
			s = great(b-2, "uncle", "aunt")
		case b == 1 && a == 2:
			s = pick("nephew", "niece")
		case b == 1:
			s = great(a-2, "nephew", "niece")
		default:
			d := min(a, b) - 1
			e := max(a, b) - min(a, b)
			s = fmt.Sprintf("cousin %d", d)
			if e != 0 {
				s += fmt.Sprintf(" removed %d", e)
			}
		}
		fmt.Fprintln(out, s)
	}
}
