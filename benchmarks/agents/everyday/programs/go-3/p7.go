package main

import (
	"bufio"
	"fmt"
	"os"
	"regexp"
	"strconv"
	"strings"
)

const special = "\\.[]()|*+?^$"

var (
	pat string
	pos int
	ok  bool
	buf strings.Builder
)

func peek() int {
	if pos < len(pat) {
		return int(pat[pos])
	}
	return -1
}

func lit(c byte) string { return fmt.Sprintf("\\x{%02x}", c) }

func alternation() {
	for ok {
		part()
		if peek() != '|' {
			return
		}
		pos++
		buf.WriteByte('|')
	}
}

func part() {
	for ok {
		c := peek()
		if c == -1 || c == '|' || c == ')' {
			return
		}
		pos++
		repeatable := true
		switch c {
		case '*', '+', '?', ']':
			ok = false
		case '\\':
			d := peek()
			if d == -1 || strings.IndexByte(special, byte(d)) < 0 {
				ok = false
				return
			}
			pos++
			buf.WriteString(lit(byte(d)))
		case '.':
			buf.WriteByte('.')
		case '^':
			buf.WriteString("\\A")
			repeatable = false
		case '$':
			buf.WriteString("\\z")
			repeatable = false
		case '(':
			buf.WriteString("(?:")
			alternation()
			if peek() != ')' {
				ok = false
				return
			}
			pos++
			buf.WriteByte(')')
		case '[':
			class()
		default:
			buf.WriteString(lit(byte(c)))
		}
		if !ok {
			return
		}
		q := peek()
		if q == '*' || q == '+' || q == '?' {
			if !repeatable {
				ok = false
				return
			}
			pos++
			buf.WriteByte(byte(q))
			q = peek()
			if q == '*' || q == '+' || q == '?' {
				ok = false
				return
			}
		}
	}
}

func classChar() byte {
	c := peek()
	if c == -1 || c == ']' || c == '-' {
		ok = false
		return 0
	}
	pos++
	if c == '\\' {
		d := peek()
		if d != '\\' && d != ']' && d != '-' && d != '^' {
			ok = false
			return 0
		}
		pos++
		return byte(d)
	}
	return byte(c)
}

func class() {
	buf.WriteByte('[')
	if peek() == '^' {
		pos++
		buf.WriteByte('^')
	}
	n := 0
	for ok {
		if peek() == ']' && n > 0 {
			pos++
			buf.WriteByte(']')
			return
		}
		a := classChar()
		if !ok {
			return
		}
		buf.WriteString(lit(a))
		if peek() == '-' {
			pos++
			b := classChar()
			if !ok || b < a {
				ok = false
				return
			}
			buf.WriteByte('-')
			buf.WriteString(lit(b))
		}
		n++
	}
}

func main() {
	in := bufio.NewReader(os.Stdin)
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	line := func() string {
		s, _ := in.ReadString('\n')
		return strings.TrimRight(s, "\r\n")
	}
	f := strings.Fields(line())
	p, _ := strconv.Atoi(f[0])
	t, _ := strconv.Atoi(f[1])
	pats := make([]string, p)
	for i := range pats {
		pats[i] = line()
	}
	text := make([]string, t)
	for i := range text {
		text[i] = line()
	}
	for _, s := range pats {
		pat, pos, ok = s, 0, true
		buf.Reset()
		buf.WriteString("(?s)")
		alternation()
		if !ok || pos != len(pat) {
			fmt.Fprintln(out, "bad")
			continue
		}
		re, err := regexp.Compile(buf.String())
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		re.Longest()
		m, first, col, length := 0, 0, 0, 0
		for i, l := range text {
			loc := re.FindStringIndex(l)
			if loc == nil {
				continue
			}
			if m == 0 {
				first, col, length = i+1, loc[0]+1, loc[1]-loc[0]
			}
			m++
		}
		if m == 0 {
			fmt.Fprintln(out, "0")
		} else {
			fmt.Fprintln(out, m, first, col, length)
		}
	}
}
