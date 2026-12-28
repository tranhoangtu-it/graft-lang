# Findings of the review by domain experts

Reviewed: `dfdbaa3`, 28 December 2026, by seven agents (ownership, back end, runtime, security, protocol, design, tests). Every finding is reproduced again before it is fixed, and gets a test.

Status: `[x]` fixed with a test, `[ ]` open, `[-]` decided against, with the reason.

## Security

- [x] S1 `[x; n]` with a huge count overflows the size of the block and writes outside of it
- [x] S2 the fields of a `map` can be assigned from a program
- [x] S3 deeply nested JSON overflows the stack of `serve`, `patch`, `ide`
- [x] S4 constants that double each other take exponential time and memory; so do types and structs that hold each other twice
- [x] S5 the executable of `run` and `test` has a predictable name in a shared folder
- [x] S6 a zero byte in a path cuts it short
- [x] S7 a link named `x.gft` leads out of the project
- [ ] S8 no ASLR (PE and ELF) (also B7)
- [x] S9 messages repeat names and numbers of any length

## Back end

- [ ] B1 a constant index beyond 2 GiB passes the check and reaches element 0
- [ ] B2 a place that holds an empty struct is never evaluated: `m[k] = Empty {}` does nothing
- [ ] B3 constants work out `3 / 2 > 1.4` with whole numbers, code with `f64`
- [ ] B4 when the stack ends the program says nothing and loses its output (also D-M3)
- [ ] B5 Windows: large structs by value skip the guard page
- [ ] B6 `--release` names a wrong line and file for errors in inlined code
- [ ] B8 `x += f(&mut x)` and `a[0] += f(&mut a[0])` read in different orders
- [ ] B9 a self call with a borrowed parameter is not always a jump
- [ ] B10 inlining can change which of two errors comes first
- [ ] B11 an empty struct prints as `Seen {`
- [ ] B12 the limit of a frame is only found by `build`, without a place
- [ ] B13 a table of a constant is stored once for every function that uses it
- [ ] B14 frames are probed below the stack pointer, which old Linux kernels refuse

## Design and documentation

- [ ] D-H1 `graft fix` applies guesses and reports success
- [ ] D-H2 `match` on a string literal with an arm that takes it: internal error
- [ ] D-H3 fixes of patterns are empty patches
- [ ] D-H4 `s.push('é')` writes a broken byte; `push_char` takes numbers that are no characters
- [ ] D-H5 comments behind an item move to the next one
- [ ] D-M1 one call may not use two fields of a struct
- [ ] D-M2 unknown options and extra files are ignored
- [ ] D-M4 messages that lead astray
- [ ] D-M5 one syntax error at a time, never with a fix
- [ ] D-M6 the protocol of `serve` and the patch format are on no page
- [ ] D-M7 statements of `language.md` that are not true
- [ ] D-L1 `print(9223372036854775808)`; `slice(2, 1)`; `main() -> i64` accepted by `check`; CONTRIBUTING
- [ ] D-P public pages: for whom, "tiny", the sample's `|`, the Vietnamese sentences
- [ ] D-Q1 mark fixes as certain or as a guess
- [ ] D-Q2 `let r = &mut place;`
- [ ] D-Q3 `push` on a string adds a character
- [ ] D-Q4 the value of a pure call thrown away
- [ ] D-Q5 what `let a = [1, 2, 3];` is
- [ ] D-Q7 names kept for later; own `len` and `to_string`
- [ ] D-Q8 `0..=n` as a form of its own

## Runtime and library

- [ ] R1 Windows: a path with bytes that are no UTF-8 names another file than a check saw
- [x] R2 zero bytes in paths (S6)
- [ ] R4 Windows console: a line that starts with a character ending in 1A ends the input
- [ ] R5 output that cannot be written is lost without a word; an input that cannot be read counts as empty
- [ ] R6 a runtime error of more than 64 KiB goes to the output instead of the errors
- [ ] R7 what a test printed before it was stopped is not shown
- [ ] R8 maps with whole `f64` keys collide
- [ ] R9 keys can be chosen so that all collide
- [ ] R10 `remove` moves the last entry of a map: say so on the page
- [ ] R11 cases and letters outside of ASCII are slow
- [ ] R12 `repeat` and padding with huge counts
- [ ] R14 freed blocks serve only their own size
- [ ] R15 `pow` with a negative exponent gives 1
- [ ] R16 `pow` of `f64` near 1 with a huge exponent is far off
- [ ] R17 Windows: paths of more than 260 characters
- [ ] R18 searching in strings has a quadratic worst case
- [ ] R20 out of memory on a Windows console ends in a stack overflow
- [ ] R21 `list_dir("")`, an empty drive
- [ ] R22 file names with half a character
- [ ] R23 `codes` and `chars` accept what is not UTF-8
- [ ] R24 `to_i64` of what does not fit, R26 NaN in `sort` and as a key: say so on the page
- [ ] R25 exponents of any length in `parse_f64`
- [ ] R27 messages about folders and long names differ
- [ ] R28 blocks above 64 KiB are mapped and returned every time; a refused `munmap` is fatal

## Incremental builds, patches and tools

- [ ] P-H1 a node keeps its old target when a name becomes a local variable
- [ ] P-H2 callers are not checked again when an appended function takes over a name
- [ ] P-H3 fixes of patterns can never be applied (also D-H3)
- [ ] P-H4 fixes that change what a program computes (also D-H1)
- [ ] P-H5 fixes and replacements delete comments
- [ ] P-H6 surrogate pairs in JSON
- [ ] P-H7 `save` overwrites files that changed on the disk
- [ ] P-H8 the IDE says "saved" and drops text that does not parse
- [ ] P-H9 `run` with a bare file name runs another program
- [ ] P-M1 a fix for the second of two equal names edits the first
- [ ] P-M2 correct patches refused because the tree is not in the parser's form
- [ ] P-M3 wrong `index` values and unknown options are ignored
- [ ] P-M4 an insert cannot name its module
- [ ] P-M5 writing several files is not all or nothing; a file is empty while it is written
- [ ] P-M6 a comment at the end of a line moves to the next statement (also D-H5)
- [ ] P-M7 a patch does not notice that the function around it changed
- [ ] P-M8 the IDE sends its text again after a conflict
- [ ] P-M9 a byte that is no UTF-8 ends `serve`
- [ ] P-M10 `match` on a parameter of a type in a module: methods that change it
- [ ] P-L comments before the `}` of a `match`; strings in `tree`; fixes without effect; BOM in patches; `us` in error replies; long sums are slow to build

## Quyền sở hữu và kiểu (báo cáo về lúc 00:28)

Chương trình lỗi ở `tmp\review\ownership\work\`, bản vá thử `patches.diff`, bộ sinh `ownfuzz.rs`.

- [ ] O-C1 giá trị tạm chiếm biến rồi giải phóng giá trị mới của biến (`u4 t1 t2 t4`): `keep` phải chép từ sang ô mới
- [ ] O-C2 nhánh sau lấy giá trị ra dù nhánh trước đã đổi vòng lặp thành chỉ nhìn (`a1b a2 h5`)
- [ ] O-C3 kiểu chưa biết bị lấy ra khỏi danh sách, map, mượn mà không báo (`c1b a3 h3`): kiểm lại ở `close_notes`
- [ ] O-C4 `match` trên trường trong ô heap làm rỗng trường dù nhánh chạy không lấy gì (`q4 a6c`)
- [ ] O-C5 bộ kiểm tra xét chỗ gán trước giá trị, phần hạ mã làm ngược lại (`b4 b4b b9c`)
- [ ] O-C6 struct sao chép được bị xem qua địa chỉ mà toán hạng sau đổi hoặc giải phóng (`a5b a5 c8`)
- [ ] O-C7 vòng lặp đi trên danh sách đã giải phóng khi phần tử hóa ra là loại sao chép (`b7 h1`)
- [x] O-C8 sửa được bên trong `map` (`b10b c2`)
- [ ] O-C9 `[s; n]` đọc `s` sau khi biểu thức đếm thay nó (`b8b`)
- [ ] O-H1 `match` trên hằng rồi đặt tên là lỗi nội bộ (`d2 d4 q2 q3`)
- [ ] O-M1 rò rỉ: `let _ = [1, n];` (`d1`), `seen[key?] = ..` (`q1`)
- [ ] O-M2 giữ giá trị tốt nhất bị từ chối khi không ghi kiểu (`n3 n2`)
- [ ] O-M3 hai trường khác nhau của một biến bị coi là cả biến (`o1 e4 b14`)
- [ ] O-M4 `show(next(&mut v), v)` bị từ chối (`e5`)
- [ ] O-M5 che tên làm `changes.rs` nhầm (`m3`)
- [ ] O-M6 cách sửa sai cho biến vị trí, khóa (`m2`)
- [ ] O-L1 `may_change` bỏ sót mô-đun của kiểu (`mod1`)
- [ ] O-L2 `f(if .. { f = ten; 0 } ..)` gọi `f` mới (`p1`) — đã sửa ở B11, kiểm lại
- [ ] O-L3 giải phóng danh sách liên kết 400.000 nút tràn ngăn xếp (`r1`)
- [ ] O-T đưa bộ sinh chèn câu lệnh bất kỳ vào `tests/`
