package main

import (
	"bufio"
	"fmt"
	"math"
	"math/rand"
	"os"
)

type point struct{ x, y float64 }

type circle struct {
	c point
	r float64
}

func dist(a, b point) float64 { return math.Hypot(a.x-b.x, a.y-b.y) }

func (o circle) has(p point) bool { return dist(o.c, p) <= o.r+1e-8 }

func two(a, b point) circle {
	c := point{(a.x + b.x) / 2, (a.y + b.y) / 2}
	return circle{c, math.Max(dist(c, a), dist(c, b))}
}

func three(a, b, c point) circle {
	bx, by := b.x-a.x, b.y-a.y
	cx, cy := c.x-a.x, c.y-a.y
	d := 2 * (bx*cy - by*cx)
	if math.Abs(d) <= 1e-12*(math.Hypot(bx, by)*math.Hypot(cx, cy)) {
		// collinear: the two points farthest apart span the circle
		best := two(a, b)
		for _, o := range []circle{two(a, c), two(b, c)} {
			if o.r > best.r {
				best = o
			}
		}
		return best
	}
	bb, cc := bx*bx+by*by, cx*cx+cy*cy
	o := point{a.x + (cy*bb-by*cc)/d, a.y + (bx*cc-cx*bb)/d}
	return circle{o, math.Max(dist(o, a), math.Max(dist(o, b), dist(o, c)))}
}

func main() {
	in := bufio.NewReader(os.Stdin)
	var n int
	fmt.Fscan(in, &n)
	p := make([]point, n)
	for i := range p {
		fmt.Fscan(in, &p[i].x, &p[i].y)
	}
	rand.Shuffle(n, func(i, j int) { p[i], p[j] = p[j], p[i] })
	o := circle{p[0], 0}
	for i := 1; i < n; i++ {
		if o.has(p[i]) {
			continue
		}
		o = circle{p[i], 0}
		for j := 0; j < i; j++ {
			if o.has(p[j]) {
				continue
			}
			o = two(p[i], p[j])
			for l := 0; l < j; l++ {
				if !o.has(p[l]) {
					o = three(p[i], p[j], p[l])
				}
			}
		}
	}
	fmt.Printf("%.6f\n", o.r)
}
