# AI giải toán bằng Graft, Rust và Go

Ngày 29/12/2026. Trạng thái: đang chạy. Phần dưới đây viết trước khi có kết quả.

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
