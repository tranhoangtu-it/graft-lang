# Quyết định cần người dùng: heap (phase 4) và tầng release (phase 5)

Hai phần này chưa làm vì mỗi cái có một lựa chọn kiến trúc khó đảo ngược. Phương án khuyến nghị để đầu; trả lời "theo khuyến nghị" là đủ để làm tiếp.

## Phase 4: heap, chuỗi động, vector

Hiện tại: mọi giá trị có kích thước cố định; `text` là hằng bất biến; mảng nằm trên ngăn xếp; mượn (`&`/`&mut`) chỉ là tham số, không lưu, không trả về; struct là giá trị.

| Phương án | Ý chính | Được | Mất |
|---|---|---|---|
| **A. Giá trị sở hữu duy nhất, kiểu Hylo (khuyến nghị)** | `Vec`/`String` là giá trị có chủ; gán và truyền là *chuyển* (dùng sau khi chuyển là lỗi); sửa qua mượn tham số như hiện nay; giải phóng xác định ở cuối phạm vi | không GC, không đếm tham chiếu, không lifetime trong cú pháp (mượn vẫn chỉ ở tham số); khớp hướng dài hạn đã ghi ở thiết kế; lỗi "dùng sau khi chuyển" có `fix` máy đọc được | cần pass kiểm tra chuyển/khởi tạo chắc chắn qua nhánh và vòng lặp, và bước lowering chèn lệnh giải phóng |
| B. Đếm tham chiếu + sao chép khi ghi | giá trị chia sẻ buffer, sao chép khi sửa | không có khái niệm chuyển; AI viết dễ | chi phí chạy ở mọi gán/sửa; khó đoán hiệu năng |
| C. Vùng nhớ (arena) theo hàm | cấp phát bump, giải phóng cả vùng khi hàm trả về | rất đơn giản, rất nhanh | kết quả trả về dữ liệu động phải sống ở vùng của người gọi: hạn chế lớn về biểu đạt |

Tôi bỏ GC có quét ngăn xếp: nặng, mâu thuẫn với "native, không runtime lớn".

Nếu chọn A, bước đầu cụ thể (một mốc, kiểm chứng như các mốc trước):
1. Runtime cấp phát nhỏ trong stub (Windows: `HeapAlloc`; Linux: `mmap`), bẫy khi hết bộ nhớ.
2. `Vec<i64>`: tạo, `push`, `len`, chỉ số có kiểm biên, mượn thành lát cắt đang có; `String` động: tạo từ literal, nối, `len`, `byte_at`.
3. Checker: chuyển/khởi tạo chắc chắn, giải phóng ở cuối phạm vi và trên mọi đường thoát (return, bẫy không cần).
4. Trình thông dịch tham chiếu có `Val::Vec` sở hữu; bộ sinh ngẫu nhiên sinh chương trình có vector; so sánh trên cả Windows và Linux; test rò rỉ (đếm cấp phát = đếm giải phóng khi thoát).

Ước lượng: một mốc cỡ 2a (nhiều phiên làm việc), rủi ro chính là luồng điều khiển của chuyển/giải phóng.

## Phase 5: tầng release (tối ưu)

Hiện tại: `fib(38)` 278 ms, gcc -O2 83 ms (chậm 3,3×) vì mọi đối số đi qua ngăn xếp và không có inline.

| Phương án | Được | Mất |
|---|---|---|
| **A. Tự viết tối ưu hóa theo từng bước, không phụ thuộc ngoài (khuyến nghị)** | giữ quy tắc "không phụ thuộc"; mỗi bước đo được bằng `bench-fib`/`bench-loop` và giữ tính xác định; bước 1–2 (đối số qua thanh ghi, inline hàm lá nhỏ) có thể đưa `fib` về cỡ 1,5–2× gcc -O2 | không bao giờ bằng LLVM về độ rộng tối ưu; mỗi bước là việc lớn |
| B. Cranelift (crate Rust) | codegen nhanh, tốt vừa phải, nhiều kiến trúc | kéo vào cây phụ thuộc lớn (~30 crate), phải nối đầu ra với bộ link PE/ELF riêng |
| C. LLVM | tối ưu tốt nhất | phụ thuộc rất nặng, chậm, khó cài; trái với điểm bán hàng "build nhanh" (dù chỉ cho tầng release) |

Nếu chọn A, thứ tự: (1) quy ước gọi bằng thanh ghi, giữ nguyên ABI ở biên runtime; (2) inline hàm lá nhỏ ở mức cây trước codegen; (3) IR SSA nhỏ với gấp hằng, loại mã chết, đưa bất biến ra khỏi vòng lặp, cấp thanh ghi tuyến tính. Cờ `--release` chọn tầng; tầng debug giữ nguyên để vòng sửa–kiểm tra vẫn ở mức mili giây.

## Hai câu cần trả lời

1. Heap: chọn A (giá trị sở hữu duy nhất), B hay C? Đồng ý bước đầu `Vec<i64>` + `String` động chứ?
2. Tầng release: chọn A (tự viết, không phụ thuộc) hay cho phép phụ thuộc ngoài (B/C)?
