# AI giải toán bằng Graft, Rust và Go

Ngày 29/12/2026. Trạng thái: xong. Phần trước mục Kết quả được viết khi chưa có kết quả.

## Câu hỏi

Một AI chưa từng thấy Graft, chỉ có trang `docs/language.md`, giải toán bằng Graft so với bằng Rust và Go thì thế nào?

## Cách làm

- 8 bài ở `benchmarks/agents/problems.txt`, cùng một đề cho cả ba ngôn ngữ. Bài p4 cần nhân số 128 bit (Rust có `u128`, Go có `math/big`, Graft không có gì). Bài p5 cần số lớn (Go có sẵn, Rust và Graft phải tự viết).
- 9 AI cùng loại (Claude Sonnet), mỗi ngôn ngữ 3, làm riêng rẽ, cùng một lời giao việc (`prepare.py`). AI dùng Graft có thêm trang ngôn ngữ.
- Mọi lần biên dịch và chạy đi qua `tool.py`, công cụ ghi lại mã nguồn lúc đó, trình biên dịch có nhận không và mất bao lâu.
- AI chỉ thấy ví dụ trong đề. Bộ chấm (`reference.py`, `judge.py`) có 69 đầu vào ẩn, gồm cả đầu vào lớn nhất. Bài tính là đúng khi mọi đáp án đúng và mỗi lần chạy dưới 10 giây.

## Sẽ so những gì

1. Số bài đúng trên 24 của mỗi ngôn ngữ.
2. Tỉ lệ chương trình biên dịch được ngay lần đầu, và số lần bị trình biên dịch từ chối.
3. Thời gian chờ trình biên dịch.
4. Token và thời gian của mỗi AI.
5. Tốc độ chương trình với đầu vào chậm nhất, đo lại khi máy rảnh.
6. Số dòng.

## Điều phép thử này không nói được

- Các AI đã học rất nhiều Rust và Go nhưng chưa từng học Graft, nên đây là so "ngôn ngữ mới toanh" với "ngôn ngữ quen".
- Các bài đều nhỏ, mỗi bài một file. Thế mạnh của Graft là sửa nhanh trong dự án lớn, phép thử này không chạm tới.
- Ba AI cho mỗi ngôn ngữ là ít: chênh vài bài có thể do may rủi.

## Kết quả

| | Graft | Rust | Go |
|---|---:|---:|---:|
| Bài đúng | 24/24 | 24/24 | 24/24 |
| Biên dịch được ngay lần đầu | 24/24 | 24/24 | 24/24 |
| Chờ trình biên dịch, giây mỗi AI | 0,5 | 4,7 | 10,2 |
| Token mỗi AI | 128.948 | 116.305 | 113.415 |
| Thời gian mỗi AI, giây | 95 | 85 | 93 |
| Số dòng cho 8 bài | 573 | 500 | 455 |

Thời gian chạy với đầu vào ẩn chậm nhất, trung bình ba AI, tính cả lúc khởi động (ms):

| | p1 | p2 | p3 | p4 | p5 | p6 | p7 | p8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Graft | 54 | 17 | 4 | 184 | 8 | 4 | 4 | 4 |
| Rust | 24 | 16 | 5 | 30 | 6 | 5 | 5 | 5 |
| Go | 28 | 19 | 6 | 32 | 6 | 7 | 8 | 6 |

Không AI nào đọc ra ngoài thư mục của mình hay gọi thẳng trình biên dịch (đã xem lại nhật ký hành động).

## Rút ra

- **Hòa về độ đúng, và đề quá dễ để phân hơn thua.** Cả 72 chương trình đúng và biên dịch được ngay lần đầu, nên phép thử không cho biết ngôn ngữ nào giúp AI ít sai hơn. Nó cũng không chạm tới bản vá, `graft fix` hay `graft serve`, vì không có lỗi nào để sửa.
- **Điều phép thử cho thấy:** một trang tài liệu là đủ để AI viết đúng ngay lần đầu bằng ngôn ngữ nó chưa từng học, kể cả bài cần Miller-Rabin và Pollard rho.
- **Cái giá:** AI dùng Graft tốn thêm khoảng 12.600 token so với Rust, gồm cả việc đọc trang ngôn ngữ, và viết dài hơn.
- **Chỗ yếu đo được:** p4 chậm hơn khoảng 6 lần vì không có phép nhân 128 bit; p1 chậm hơn khoảng 2 lần vì nhiều phép chia trong vòng lặp. Cả ba AI đều nêu việc thiếu phép nhân 128 bit.

## Bước sau

Muốn đo đúng ý tưởng của Graft thì cần bài có lỗi để sửa: một dự án nhiều file có sẵn, giao cho AI thêm tính năng, đổi kiểu dữ liệu và tìm lỗi, rồi đếm số vòng sửa.
