package main

import (
	"bufio"
	"fmt"
	"os"
)

var (
	k int
	m int64
)

type matrix [12][12]int64

func mul(a, b *matrix) matrix {
	var r matrix
	for i := 0; i < k; i++ {
		for j := 0; j < k; j++ {
			s := int64(0)
			for l := 0; l < k; l++ {
				s = (s + a[i][l]*b[l][j]) % m
			}
			r[i][j] = s
		}
	}
	return r
}

func norm(v int64) int64 {
	v %= m
	if v < 0 {
		v += m
	}
	return v
}

func main() {
	in := bufio.NewReader(os.Stdin)
	var n int64
	fmt.Fscan(in, &k, &n, &m)
	var step, res matrix
	for i := 0; i < k; i++ {
		var c int64
		fmt.Fscan(in, &c)
		step[0][i] = norm(c)
		if i+1 < k {
			step[i+1][i] = norm(1)
		}
		res[i][i] = norm(1)
	}
	a := make([]int64, k)
	for i := range a {
		fmt.Fscan(in, &a[i])
		a[i] = norm(a[i])
	}
	if n < int64(k) {
		fmt.Println(a[n])
		return
	}
	for e := n - int64(k) + 1; e > 0; e >>= 1 {
		if e&1 == 1 {
			res = mul(&res, &step)
		}
		step = mul(&step, &step)
	}
	ans := int64(0)
	for i := 0; i < k; i++ {
		ans = (ans + res[0][i]*a[k-1-i]) % m
	}
	fmt.Println(ans)
}
