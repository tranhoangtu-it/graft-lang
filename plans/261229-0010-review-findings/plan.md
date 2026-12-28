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
- [x] S8 no ASLR (PE and ELF) (also B7)
- [x] S9 messages repeat names and numbers of any length

## Back end

- [x] B1 a constant index beyond 2 GiB passes the check and reaches element 0
- [x] B2 a place that holds an empty struct is never evaluated: `m[k] = Empty {}` does nothing
- [x] B3 constants work out `3 / 2 > 1.4` with whole numbers, code with `f64`
- [x] B4 when the stack ends the program says nothing and loses its output (also D-M3)
- [x] B5 Windows: large structs by value skip the guard page
- [x] B6 `--release` names a wrong line and file for errors in inlined code
- [x] B8 `x += f(&mut x)` and `a[0] += f(&mut a[0])` read in different orders
- [x] B9 a self call with a borrowed parameter is not always a jump
- [x] B10 inlining can change which of two errors comes first
- [x] B11 an empty struct prints as `Seen {`
- [x] B12 the limit of a frame is only found by `build`, without a place
- [x] B13 a table of a constant is stored once for every function that uses it
- [x] B14 frames are probed below the stack pointer, which old Linux kernels refuse

## Design and documentation

- [x] D-H1 `graft fix` applies guesses and reports success
- [x] D-H2 `match` on a string literal with an arm that takes it: internal error
- [x] D-H3 fixes of patterns are empty patches
- [x] D-H4 `s.push('é')` writes a broken byte; `push_char` takes numbers that are no characters
- [x] D-H5 comments behind an item move to the next one
- [x] D-M1 one call may not use two fields of a struct
- [x] D-M2 unknown options and extra files are ignored
- [x] D-M4 messages that lead astray
- [x] D-M5 one syntax error at a time, never with a fix
- [x] D-M6 the protocol of `serve` and the patch format are on no page
- [x] D-M7 statements of `language.md` that are not true
- [x] D-L1 `print(9223372036854775808)`; `slice(2, 1)`; `main() -> i64` accepted by `check`; CONTRIBUTING
- [x] D-P public pages: for whom, "tiny", the sample's `|`, the Vietnamese sentences
- [x] D-Q1 mark fixes as certain or as a guess
- [x] D-Q2 `let r = &mut place;`
- [-] D-Q3 `push` on a string adds a character: it still adds a byte, and a character literal that takes more than one is an error with `push_char` as the fix
- [x] D-Q4 the value of a pure call thrown away
- [x] D-Q5 what `let a = [1, 2, 3];` is
- [x] D-Q7 names kept for later; own `len` and `to_string`
- [x] D-Q8 `0..=n` as a form of its own

## Runtime and library

- [x] R1 Windows: a path with bytes that are no UTF-8 names another file than a check saw
- [x] R2 zero bytes in paths (S6)
- [x] R4 Windows console: a line that starts with a character ending in 1A ends the input
- [x] R5 output that cannot be written is lost without a word; an input that cannot be read counts as empty
- [x] R6 a runtime error of more than 64 KiB goes to the output instead of the errors
- [x] R7 what a test printed before it was stopped is not shown
- [x] R8 maps with whole `f64` keys collide
- [x] R9 keys can be chosen so that all collide
- [x] R10 `remove` moves the last entry of a map: say so on the page
- [x] R11 cases and letters outside of ASCII are slow
- [x] R12 `repeat` and padding with huge counts
- [x] R14 freed blocks serve only their own size
- [x] R15 `pow` with a negative exponent gives 1
- [x] R16 `pow` of `f64` near 1 with a huge exponent is far off
- [x] R17 Windows: paths of more than 260 characters
- [x] R18 searching in strings has a quadratic worst case
- [x] R20 out of memory on a Windows console ends in a stack overflow
- [x] R21 `list_dir("")`, an empty drive
- [x] R22 file names with half a character
- [x] R23 `codes` and `chars` accept what is not UTF-8
- [x] R24 `to_i64` of what does not fit, R26 NaN in `sort` and as a key: say so on the page
- [x] R25 exponents of any length in `parse_f64`
- [x] R27 messages about folders and long names differ
- [x] R28 blocks above 64 KiB are mapped and returned every time; a refused `munmap` is fatal

## Incremental builds, patches and tools

- [x] P-H1 a node keeps its old target when a name becomes a local variable
- [x] P-H2 callers are not checked again when an appended function takes over a name
- [x] P-H3 fixes of patterns can never be applied (also D-H3)
- [x] P-H4 fixes that change what a program computes (also D-H1)
- [x] P-H5 fixes and replacements delete comments
- [x] P-H6 surrogate pairs in JSON
- [x] P-H7 `save` overwrites files that changed on the disk
- [x] P-H8 the IDE says "saved" and drops text that does not parse
- [x] P-H9 `run` with a bare file name runs another program
- [x] P-M1 a fix for the second of two equal names edits the first
- [x] P-M2 correct patches refused because the tree is not in the parser's form
- [x] P-M3 wrong `index` values and unknown options are ignored
- [x] P-M4 an insert cannot name its module
- [x] P-M5 writing several files is not all or nothing; a file is empty while it is written
- [x] P-M6 a comment at the end of a line moves to the next statement (also D-H5)
- [x] P-M7 a patch does not notice that the function around it changed
- [x] P-M8 the IDE sends its text again after a conflict
- [x] P-M9 a byte that is no UTF-8 ends `serve`
- [x] P-M10 `match` on a parameter of a type in a module: methods that change it
- [x] P-L comments before the `}` of a `match`; strings in `tree`; fixes without effect; BOM in patches; `us` in error replies; long sums are slow to build

## Quyền sở hữu và kiểu (báo cáo về lúc 00:28)

Chương trình lỗi ở `tmp\review\ownership\work\`, bản vá thử `patches.diff`, bộ sinh `ownfuzz.rs`.

- [x] O-C1 giá trị tạm chiếm biến rồi giải phóng giá trị mới của biến (`u4 t1 t2 t4`): `keep` phải chép từ sang ô mới
- [x] O-C2 nhánh sau lấy giá trị ra dù nhánh trước đã đổi vòng lặp thành chỉ nhìn (`a1b a2 h5`)
- [x] O-C3 kiểu chưa biết bị lấy ra khỏi danh sách, map, mượn mà không báo (`c1b a3 h3`): kiểm lại ở `close_notes`
- [x] O-C4 `match` trên trường trong ô heap làm rỗng trường dù nhánh chạy không lấy gì (`q4 a6c`)
- [x] O-C5 bộ kiểm tra xét chỗ gán trước giá trị, phần hạ mã làm ngược lại (`b4 b4b b9c`)
- [x] O-C6 struct sao chép được bị xem qua địa chỉ mà toán hạng sau đổi hoặc giải phóng (`a5b a5 c8`)
- [x] O-C7 vòng lặp đi trên danh sách đã giải phóng khi phần tử hóa ra là loại sao chép (`b7 h1`)
- [x] O-C8 sửa được bên trong `map` (`b10b c2`)
- [x] O-C9 `[s; n]` đọc `s` sau khi biểu thức đếm thay nó (`b8b`)
- [x] O-H1 `match` trên hằng rồi đặt tên là lỗi nội bộ (`d2 d4 q2 q3`)
- [x] O-M1 rò rỉ: `let _ = [1, n];` (`d1`), `seen[key?] = ..` (`q1`)
- [x] O-M2 giữ giá trị tốt nhất bị từ chối khi không ghi kiểu (`n3 n2`)
- [x] O-M3 hai trường khác nhau của một biến bị coi là cả biến (`o1 e4 b14`)
- [x] O-M4 `show(next(&mut v), v)` bị từ chối (`e5`)
- [x] O-M5 che tên làm `changes.rs` nhầm (`m3`)
- [x] O-M6 cách sửa sai cho biến vị trí, khóa (`m2`)
- [x] O-L1 `may_change` bỏ sót mô-đun của kiểu (`mod1`)
- [x] O-L2 `f(if .. { f = ten; 0 } ..)` gọi `f` mới (`p1`) — đã sửa ở B11, kiểm lại
- [x] O-L3 giải phóng danh sách liên kết 400.000 nút tràn ngăn xếp (`r1`): ngăn xếp 64 MiB, đã thử 1.000.000 nút
- [x] O-T đưa bộ sinh chèn câu lệnh bất kỳ vào `tests/`

## Kiểm thử và đo lường (báo cáo về lúc 01:28)

Chương trình lỗi, danh sách lỗi cài cố ý và kết quả ở `tmp\review\testing\`.

- [x] T-1 bản `--release` báo sai dòng (đã sửa cùng B6)
- [x] T-2 `9223372036854775808` không dấu trừ hóa âm
- [x] T-3, T-4, T-C đưa `gaps.gft`, `refused.rs`, `kept_code.rs` vào `tests/`; thêm phần đầu PE, `now_ms`, dòng nhập dài, `env` tên dài hơn, dòng lỗi trong biểu thức nhiều dòng
- [x] T-5 bảng build: hàng "sau khi sửa một hàm" của Graft phải đo bằng `edited_builds`
- [x] T-6 "tới 3,7 lần" chỉ đúng với bốn chương trình đã đo; thêm chương trình sắp xếp và số thực
- [x] T-7 in struct không trường
- [x] T-8 `remove` đổi thứ tự của map: đã ghi vào trang ngôn ngữ
- [x] T-9 hai bài thử hỏng khi máy bận
- [x] T-10 `examples/serve_bench` báo không có hàm `f7`
- [x] T-11 CI luôn chạy cùng một bộ chương trình ngẫu nhiên
- [x] T-E số dòng các AI viết, và điều phép thử cho thấy; con số 29/34 lỗi cài cố ý không lặp lại được
