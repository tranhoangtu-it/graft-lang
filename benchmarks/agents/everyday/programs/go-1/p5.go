package main

import (
	"bufio"
	"fmt"
	"os"
	"strconv"
)

const levels = 17

func main() {
	sc := bufio.NewScanner(os.Stdin)
	sc.Split(bufio.ScanWords)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	word := func() string {
		sc.Scan()
		return sc.Text()
	}
	n, _ := strconv.Atoi(word())
	q, _ := strconv.Atoi(word())
	ids := make(map[string]int, n)
	male := make([]bool, n)
	parentName := make([]string, n)
	for i := 0; i < n; i++ {
		ids[word()] = i
		male[i] = word() == "m"
		parentName[i] = word()
	}
	var up [levels][]int
	for k := range up {
		up[k] = make([]int, n)
	}
	kids := make([][]int, n)
	depth := make([]int, n)
	root := make([]int, n)
	var order []int
	for i := 0; i < n; i++ {
		if parentName[i] == "-" {
			up[0][i] = i
			root[i] = i
			order = append(order, i)
		} else {
			p := ids[parentName[i]]
			up[0][i] = p
			kids[p] = append(kids[p], i)
		}
	}
	for h := 0; h < len(order); h++ {
		p := order[h]
		for _, c := range kids[p] {
			depth[c] = depth[p] + 1
			root[c] = root[p]
			order = append(order, c)
		}
	}
	for k := 1; k < levels; k++ {
		for i := 0; i < n; i++ {
			up[k][i] = up[k-1][up[k-1][i]]
		}
	}
	lift := func(x, d int) int {
		for k := 0; d > 0; k, d = k+1, d>>1 {
			if d&1 == 1 {
				x = up[k][x]
			}
		}
		return x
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
			for k := levels - 1; k >= 0; k-- {
				if up[k][x] != up[k][y] {
					x, y = up[k][x], up[k][y]
				}
			}
			x = up[0][x]
		}
		a, b := depth[A]-depth[x], depth[B]-depth[x]
		w := func(m, f string) string {
			if male[A] {
				return m
			}
			return f
		}
		great := func(g int, s string) string {
			return strconv.Itoa(g) + "x great-" + s
		}
		var res string
		switch {
		case a == 0 && b == 0:
			res = "self"
		case a == 0 && b == 1:
			res = w("father", "mother")
		case a == 0 && b == 2:
			res = w("grandfather", "grandmother")
		case a == 0:
			res = great(b-2, w("grandfather", "grandmother"))
		case b == 0 && a == 1:
			res = w("son", "daughter")
		case b == 0 && a == 2:
			res = w("grandson", "granddaughter")
		case b == 0:
			res = great(a-2, w("grandson", "granddaughter"))
		case a == 1 && b == 1:
			res = w("brother", "sister")
		case a == 1 && b == 2:
			res = w("uncle", "aunt")
		case a == 1:
			res = great(b-2, w("uncle", "aunt"))
		case b == 1 && a == 2:
			res = w("nephew", "niece")
		case b == 1:
			res = great(a-2, w("nephew", "niece"))
		default:
			res = "cousin " + strconv.Itoa(min(a, b)-1)
			if a != b {
				res += " removed " + strconv.Itoa(max(a-b, b-a))
			}
		}
		fmt.Fprintln(out, res)
	}
}
