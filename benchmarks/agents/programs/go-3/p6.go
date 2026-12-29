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

func (c circle) has(p point) bool { return dist(c.c, p) <= c.r+1e-8 }

func two(a, b point) circle {
	return circle{point{(a.x + b.x) / 2, (a.y + b.y) / 2}, dist(a, b) / 2}
}

func three(a, b, c point) circle {
	bx, by := b.x-a.x, b.y-a.y
	cx, cy := c.x-a.x, c.y-a.y
	d := 2 * (bx*cy - by*cx)
	if math.Abs(d) <= 1e-12*math.Hypot(bx, by)*math.Hypot(cx, cy) {
		best := two(a, b)
		for _, o := range []circle{two(a, c), two(b, c)} {
			if o.r > best.r {
				best = o
			}
		}
		return best
	}
	b2, c2 := bx*bx+by*by, cx*cx+cy*cy
	o := point{a.x + (cy*b2-by*c2)/d, a.y + (bx*c2-cx*b2)/d}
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
	c := circle{p[0], 0}
	for i := 1; i < n; i++ {
		if c.has(p[i]) {
			continue
		}
		c = circle{p[i], 0}
		for j := 0; j < i; j++ {
			if c.has(p[j]) {
				continue
			}
			c = two(p[i], p[j])
			for k := 0; k < j; k++ {
				if !c.has(p[k]) {
					c = three(p[i], p[j], p[k])
				}
			}
		}
	}
	// the radius that really covers all points from the found centre
	r := 0.0
	for _, q := range p {
		r = math.Max(r, dist(c.c, q))
	}
	fmt.Printf("%.6f\n", r)
}
