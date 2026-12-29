package main

import (
	"bufio"
	"fmt"
	"os"
)

func main() {
	in := bufio.NewReader(os.Stdin)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	var n, q int
	fmt.Fscan(in, &n, &q)
	sc := bufio.NewScanner(in)
	sc.Split(bufio.ScanWords)
	next := func() string { sc.Scan(); return sc.Text() }
	ids := make(map[string]int, n)
	male := make([]bool, n)
	pname := make([]string, n)
	for i := 0; i < n; i++ {
		ids[next()] = i
		male[i] = next() == "m"
		pname[i] = next()
	}
	parent := make([]int, n)
	kids := make([][]int, n)
	var order []int
	for i := 0; i < n; i++ {
		if pname[i] == "-" {
			parent[i] = -1
			order = append(order, i)
		} else {
			parent[i] = ids[pname[i]]
			kids[parent[i]] = append(kids[parent[i]], i)
		}
	}
	depth := make([]int, n)
	root := make([]int, n)
	for _, r := range order {
		root[r] = r
	}
	for k := 0; k < len(order); k++ {
		v := order[k]
		for _, c := range kids[v] {
			depth[c] = depth[v] + 1
			root[c] = root[v]
			order = append(order, c)
		}
	}
	size := make([]int, n)
	heavy := make([]int, n)
	for i := range heavy {
		heavy[i] = -1
	}
	for k := len(order) - 1; k >= 0; k-- {
		v := order[k]
		size[v]++
		p := parent[v]
		if p >= 0 {
			size[p] += size[v]
			if heavy[p] < 0 || size[heavy[p]] < size[v] {
				heavy[p] = v
			}
		}
	}
	head := make([]int, n)
	for _, v := range order {
		p := parent[v]
		if p >= 0 && heavy[p] == v {
			head[v] = head[p]
		} else {
			head[v] = v
		}
	}
	for ; q > 0; q-- {
		x := ids[next()]
		y := ids[next()]
		if root[x] != root[y] {
			fmt.Fprintln(out, "unrelated")
			continue
		}
		u, v := x, y
		for head[u] != head[v] {
			if depth[head[u]] > depth[head[v]] {
				u = parent[head[u]]
			} else {
				v = parent[head[v]]
			}
		}
		c := u
		if depth[v] < depth[u] {
			c = v
		}
		a, b := depth[x]-depth[c], depth[y]-depth[c]
		w := func(m, f string) string {
			if male[x] {
				return m
			}
			return f
		}
		great := func(g int, s string) string { return fmt.Sprintf("%dx %s", g, s) }
		var res string
		switch {
		case a == 0 && b == 0:
			res = "self"
		case a == 0 && b == 1:
			res = w("father", "mother")
		case a == 0 && b == 2:
			res = w("grandfather", "grandmother")
		case a == 0:
			res = great(b-2, w("great-grandfather", "great-grandmother"))
		case b == 0 && a == 1:
			res = w("son", "daughter")
		case b == 0 && a == 2:
			res = w("grandson", "granddaughter")
		case b == 0:
			res = great(a-2, w("great-grandson", "great-granddaughter"))
		case a == 1 && b == 1:
			res = w("brother", "sister")
		case a == 1 && b == 2:
			res = w("uncle", "aunt")
		case a == 1:
			res = great(b-2, w("great-uncle", "great-aunt"))
		case b == 1 && a == 2:
			res = w("nephew", "niece")
		case b == 1:
			res = great(a-2, w("great-nephew", "great-niece"))
		default:
			d, e := min(a, b)-1, max(a-b, b-a)
			res = fmt.Sprintf("cousin %d", d)
			if e != 0 {
				res += fmt.Sprintf(" removed %d", e)
			}
		}
		fmt.Fprintln(out, res)
	}
}
