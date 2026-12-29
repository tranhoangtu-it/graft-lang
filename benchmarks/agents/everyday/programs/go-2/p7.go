package main

import (
	"bufio"
	"fmt"
	"os"
	"strings"
)

const (
	nChar = iota
	nBol
	nEol
	nAlt
	nSeq
	nStar
	nPlus
	nQuest
)

type ast struct {
	kind int
	set  *[128]bool
	kids []*ast
}

var src string
var pos int
var bad bool

const special = "\\.[]()|*+?^$"

func peek() int {
	if pos < len(src) {
		return int(src[pos])
	}
	return -1
}

func parseAlt() *ast {
	a := &ast{kind: nAlt}
	for {
		a.kids = append(a.kids, parseSeq())
		if bad || peek() != '|' {
			return a
		}
		pos++
	}
}

func parseSeq() *ast {
	s := &ast{kind: nSeq}
	for !bad && peek() >= 0 && peek() != '|' && peek() != ')' {
		a := parseAtom()
		if bad {
			break
		}
		if a.kind != nBol && a.kind != nEol {
			switch peek() {
			case '*':
				a = &ast{kind: nStar, kids: []*ast{a}}
				pos++
			case '+':
				a = &ast{kind: nPlus, kids: []*ast{a}}
				pos++
			case '?':
				a = &ast{kind: nQuest, kids: []*ast{a}}
				pos++
			}
		}
		s.kids = append(s.kids, a)
	}
	return s
}

func lit(c int) *ast {
	set := new([128]bool)
	set[c] = true
	return &ast{kind: nChar, set: set}
}

func classChar() int {
	c := peek()
	if c < 0 || c == ']' || c == '-' {
		bad = true
		return 0
	}
	pos++
	if c == '\\' {
		d := peek()
		if d < 0 || !strings.ContainsRune("\\]-^", rune(d)) {
			bad = true
			return 0
		}
		pos++
		return d
	}
	return c
}

func parseAtom() *ast {
	c := peek()
	pos++
	switch c {
	case '*', '+', '?', ']':
		bad = true
	case '\\':
		d := peek()
		if d < 0 || !strings.ContainsRune(special, rune(d)) {
			bad = true
			break
		}
		pos++
		return lit(d)
	case '.':
		set := new([128]bool)
		for i := range set {
			set[i] = true
		}
		return &ast{kind: nChar, set: set}
	case '^':
		return &ast{kind: nBol}
	case '$':
		return &ast{kind: nEol}
	case '(':
		a := parseAlt()
		if peek() != ')' {
			bad = true
		}
		pos++
		return a
	case '[':
		neg := false
		if peek() == '^' {
			neg = true
			pos++
		}
		set := new([128]bool)
		members := 0
		for !bad && peek() != ']' {
			a := classChar()
			b := a
			if !bad && peek() == '-' {
				pos++
				b = classChar()
			}
			if bad || a > b {
				bad = true
				break
			}
			for i := a; i <= b; i++ {
				set[i] = true
			}
			members++
		}
		pos++
		if members == 0 {
			bad = true
		}
		if neg {
			for i := range set {
				set[i] = !set[i]
			}
		}
		return &ast{kind: nChar, set: set}
	default:
		return lit(c)
	}
	return &ast{kind: nSeq}
}

const (
	sChar = iota
	sSplit
	sBol
	sEol
	sMatch
)

type state struct {
	kind, a, b int
	set        *[128]bool
}

var nfa []state

func add(s state) int {
	nfa = append(nfa, s)
	return len(nfa) - 1
}

func compile(n *ast, next int) int {
	switch n.kind {
	case nChar:
		return add(state{kind: sChar, a: next, set: n.set})
	case nBol:
		return add(state{kind: sBol, a: next})
	case nEol:
		return add(state{kind: sEol, a: next})
	case nAlt:
		e := compile(n.kids[0], next)
		for _, k := range n.kids[1:] {
			f := compile(k, next)
			e = add(state{kind: sSplit, a: e, b: f})
		}
		return e
	case nSeq:
		for i := len(n.kids) - 1; i >= 0; i-- {
			next = compile(n.kids[i], next)
		}
		return next
	case nStar, nPlus:
		s := add(state{kind: sSplit, b: next})
		e := compile(n.kids[0], s)
		nfa[s].a = e
		if n.kind == nStar {
			return s
		}
		return e
	}
	e := compile(n.kids[0], next)
	return add(state{kind: sSplit, a: e, b: next})
}

type thread struct{ s, start int }

var mark []int
var gen int
var list []thread
var matchStart int

func follow(s, start, i, n int) {
	if mark[s] == gen {
		return
	}
	mark[s] = gen
	st := &nfa[s]
	switch st.kind {
	case sChar:
		list = append(list, thread{s, start})
	case sSplit:
		follow(st.a, start, i, n)
		follow(st.b, start, i, n)
	case sBol:
		if i == 0 {
			follow(st.a, start, i, n)
		}
	case sEol:
		if i == n {
			follow(st.a, start, i, n)
		}
	case sMatch:
		matchStart = start
	}
}

func search(entry int, line string) (int, int) {
	n := len(line)
	bs, be := -1, -1
	var cur []thread
	list = list[:0]
	gen++
	matchStart = -1
	for i := 0; ; i++ {
		if bs < 0 {
			follow(entry, i, i, n)
		}
		if matchStart >= 0 && (bs < 0 || matchStart <= bs) {
			bs, be = matchStart, i
		}
		if i == n || (bs >= 0 && len(list) == 0) {
			break
		}
		cur = append(cur[:0], list...)
		list = list[:0]
		gen++
		matchStart = -1
		c := line[i]
		for _, t := range cur {
			if bs >= 0 && t.start > bs {
				break
			}
			if c < 128 && nfa[t.s].set[c] {
				follow(nfa[t.s].a, t.start, i+1, n)
			}
		}
	}
	return bs, be
}

func main() {
	in := bufio.NewReaderSize(os.Stdin, 1<<17)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	read := func() string {
		s, _ := in.ReadString('\n')
		return strings.TrimRight(s, "\r\n")
	}
	var P, T int
	fmt.Sscan(read(), &P, &T)
	pats := make([]string, P)
	for i := range pats {
		pats[i] = read()
	}
	lines := make([]string, T)
	for i := range lines {
		lines[i] = read()
	}
	for _, p := range pats {
		src, pos, bad = p, 0, false
		a := parseAlt()
		if bad || pos != len(src) {
			fmt.Fprintln(out, "bad")
			continue
		}
		nfa = nfa[:0]
		m := add(state{kind: sMatch})
		entry := compile(a, m)
		mark = make([]int, len(nfa))
		gen = 0
		count, L, S, N := 0, 0, 0, 0
		for i, line := range lines {
			s, e := search(entry, line)
			if s >= 0 {
				count++
				if count == 1 {
					L, S, N = i+1, s+1, e-s
				}
			}
		}
		if count == 0 {
			fmt.Fprintln(out, 0)
		} else {
			fmt.Fprintln(out, count, L, S, N)
		}
	}
}
