package main

import "fmt"

func main() {
	var r, c int
	fmt.Scan(&r, &c)
	rows := make([]string, r)
	for i := range rows {
		fmt.Scan(&rows[i])
	}
	dp := make([]uint64, 1<<c)
	dp[0] = 1
	for i := 0; i < r; i++ {
		for j := 0; j < c; j++ {
			next := make([]uint64, 1<<c)
			bit := 1 << j
			for mask, v := range dp {
				if v == 0 {
					continue
				}
				if mask&bit != 0 {
					if rows[i][j] == '.' {
						next[mask^bit] += v
					}
					continue
				}
				if rows[i][j] == '#' {
					next[mask] += v
					continue
				}
				if i+1 < r && rows[i+1][j] == '.' {
					next[mask|bit] += v
				}
				if j+1 < c && rows[i][j+1] == '.' && mask&(bit<<1) == 0 {
					next[mask|bit<<1] += v
				}
			}
			dp = next
		}
	}
	fmt.Println(dp[0])
}
