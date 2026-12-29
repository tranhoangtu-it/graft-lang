# Viết ít hơn, đọc ít hơn, xong nhanh hơn

Ngày 29/12/2026. Yêu cầu của người dùng: giữ tốc độ biên dịch, và phải đạt ba điều khi AI làm việc bằng Graft so với Rust và Go: **thời gian làm ngắn hơn, ít token hơn, ít dòng code hơn**.

## Số đo xuất phát (`benchmarks/agents`, 9 AI, 8 bài)

| Trung bình mỗi AI | Graft | Rust | Go |
|---|---:|---:|---:|
| Thời gian, giây | 95 | 85 | 93 |
| Token, kể cả khoảng 71.700 token nền giống nhau | 129.000 | 116.000 | 113.000 |
| Token viết ra | 13.300 | 12.000 | 10.400 |
| Số dòng | 573 | 500 | 455 |

Token đọc thêm là trang ngôn ngữ (gần 20.000 ký tự). Thời gian làm gần như tỉ lệ với token viết ra.

## Những gì sẽ đổi

1. **Dạng chuẩn gọn.** Khối một câu lệnh, struct và hàm ngắn nằm trên một dòng khi vừa; hàm kết thúc bằng biểu thức, không cần `return`; giá trị viết thẳng trong mẫu in `{x}`; `main` không cần `uses io`.
2. **Nhiều giá trị một lúc.** Kiểu `(A, B)`, `let (a, b) = ..`, `(a, b) = (b, a % b)`, tham số `mut`.
3. **Hàm viết tại chỗ.** `|a, b| ..` làm đối số, nhìn được biến xung quanh; `map`, `filter`, `any`, `all`, `sum`, `sort_by_key`...
4. **Vòng lặp.** `(a..b).rev()`, `.step_by(n)`, nhãn vòng lặp.
5. **Map có giá trị khởi đầu.** `count[word] += 1` và `groups[key].push(x)` chạy được khi khóa chưa có.
6. **Thư viện.** Đọc số từ đầu vào, `gcd`, `pow_mod`, `mul_mod`, `is_prime`, số lớn, hàng đợi ưu tiên; toán tử cho kiểu tự định nghĩa.
7. **Một trang ngắn cho AI.** Chỉ ghi chỗ Graft khác Rust, thay cho trang đầy đủ.

## Cách nghiệm thu

- Tám bài cũ, và **tám bài mới do một AI khác soạn mà người làm ngôn ngữ không xem** cho tới lúc chấm.
- Mỗi ngôn ngữ ba AI trở lên cho mỗi bộ đề, cùng lời giao việc, chạy xen kẽ.
- Đạt khi trung bình của Graft thấp hơn cả Rust và Go ở cả ba số đo, trong khi số bài đúng không thấp hơn và thời gian biên dịch không tăng.

## Lần đo thứ nhất trên bài chưa ai xem

Tám bài mới, 84 đầu vào ẩn, ba AI cho mỗi ngôn ngữ, cả chín chạy cùng lúc.

| Trung bình mỗi AI | Graft | Rust | Go |
|---|---:|---:|---:|
| Token | 142.790 | 132.786 | 127.960 |
| Thời gian, giây | 219 | 136 | 125 |
| Số dòng | 758 | 881 | 1.039 |
| Bài đúng | 23/24 | 24/24 | 24/24 |

Chỉ đạt số dòng. Trước đó Graft thắng cả ba trên tám bài cũ, nhưng đó là những bài đã dùng để cải tiến ngôn ngữ.

Nguyên nhân tìm được khi đọc nhật ký từng AI:

- `BTreeMap` và `BTreeSet` dời cả mảng ở mỗi lần thêm, và `keys().next()` chép toàn bộ khóa. Một bài quá giờ, một AI phải viết lại hai chương trình.
- Những cách viết Rust thông thường mà Graft chưa đọc được. Trong 24 chương trình Rust của ba AI kia chỉ 8 chương trình biên dịch được nguyên văn.
- AI viết từng bài rồi thử từng bài vì không biết ngôn ngữ, và tự đo tốc độ vì không ai nói cho biết.

Đã sửa sau lần đo:

- Map và set có thứ tự nằm trong các khối ngắn; phần tử đầu, cuối và kề một khóa được lấy thẳng.
- `text += ..` nối tại chỗ cả khi vế phải nhắc tới cùng một struct.
- 22 trong 24 chương trình Rust đó nay chạy nguyên văn và đúng mọi đầu vào. Hai chương trình còn lại bị từ chối với lỗi rõ ràng.
- Năm chỗ trước đây có thể cho kết quả khác Rust mà không báo: `impl Ord` và `impl Default` tự viết bị bỏ qua trong hàm thư viện, thứ tự các phần tử bằng nhau trong `BinaryHeap`, điều kiện `n @ 1..=9` trong `if let`, và độ rộng `{x:>5}` với kiểu có `Display` riêng (nay là lỗi).
- `graft serve` dịch lại mã phụ thuộc khi `X::cmp`, `X::default` hay `X::to_string` được thêm vào.
- Trang hướng dẫn ghi tốc độ đo được. Lời khuyên viết hết rồi mới biên dịch chuyển sang phần quy tắc chung cho cả ba ngôn ngữ.
