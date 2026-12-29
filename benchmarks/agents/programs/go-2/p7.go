package main

import "fmt"

func main() {
	var r, c int
	fmt.Scan(&r, &c)
	grid := make([]string, r)
	for i := range grid {
		fmt.Scan(&grid[i])
	}
	// Bit j of the mask says that the next unvisited cell of column j is already covered.
	// Additions wrap modulo 2^64, so the final count is exact as it is below 2^63.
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
				switch {
				case mask&bit != 0:
					if grid[i][j] == '.' {
						next[mask^bit] += v
					}
				case grid[i][j] == '#':
					next[mask] += v
				default:
					if i+1 < r && grid[i+1][j] == '.' {
						next[mask|bit] += v
					}
					if j+1 < c && grid[i][j+1] == '.' && mask&(bit<<1) == 0 {
						next[mask|bit<<1] += v
					}
				}
			}
			dp = next
		}
	}
	fmt.Println(dp[0])
}
