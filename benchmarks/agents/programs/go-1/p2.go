package main

import "fmt"

func main() {
	var n int
	var a, b, c, d int64
	fmt.Scan(&n, &a, &b, &c, &d)
	g := make([]int64, n+1)
	for y := 1; y <= n; y++ {
		v := int64(y)
		g[y] += (c*v-1)/d - a*v/b
	}
	total := int64(0)
	for y := 1; y <= n; y++ {
		total += g[y]
		for m := 2 * y; m <= n; m += y {
			g[m] -= g[y]
		}
	}
	fmt.Println(total)
}
