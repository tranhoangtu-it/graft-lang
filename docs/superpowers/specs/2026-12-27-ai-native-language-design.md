# Graft — ngôn ngữ lập trình cho AI viết code

Ngày: 2026-12-27. Trạng thái: thiết kế mốc 1. Người dùng giao quyền chọn hướng xây ("tự chọn cái tốt nhất và làm đi"), nên không có bước duyệt riêng cho tài liệu này.

Mỗi mốc dưới đây mô tả trạng thái và lý do vào lúc làm mốc đó. Ngôn ngữ hiện tại nằm ở [language.md](../../language.md), giao thức hiện tại ở [protocol.md](../../protocol.md), các quyết định khi hoàn thiện ngôn ngữ ở `plans/261228-1355-language-for-real-programs/design.md`.

## Ý định và lý do

Người dùng muốn một ngôn ngữ đa dụng, "tốt nhất cho tất cả", lấy **AI làm người viết code**. Điểm xuất phát: rút ngắn thời gian chờ build và kiểm tra sau mỗi lần sửa. Rattle (Anthropic, 12/2026) cũng đặt mục tiêu build nhanh, nhưng trọng tâm là chứng minh hình thức đến tận mã máy; theo README của nó, đây là bản xem trước nghiên cứu, chỉ hỗ trợ x86-64 Linux và không nhận đóng góp. "Khoảng trống" cần lấp: vòng lặp viết, kiểm tra, sửa của agent phải ở mức mili giây mà vẫn ra mã native.

"Tốt nhất cho tất cả" là hướng dài hạn. Mũi nhọn đầu tiên là vòng lặp của agent.

## Mục tiêu, không phải mục tiêu, phản mục tiêu

Mục tiêu:
- Kiểm tra gia tăng mili giây, build debug ra file chạy dưới 1 giây.
- Lỗi là dữ liệu có cấu trúc (JSON), có mã ổn định, trỏ đúng node, kèm bản sửa áp dụng được bằng máy.
- Hiệu ứng (io, ...) khai báo trong chữ ký hàm, để agent biết hàm làm được gì mà không cần chạy.
- Ngữ nghĩa xác định: không hành vi không xác định. Tràn số học là wrap, chia cho 0 là trap có mã thoát 101.

Không phải mục tiêu của mốc 1: mô hình bộ nhớ, kiểu dữ liệu phức hợp, module, generics, thư viện chuẩn, tầng release tối ưu, Linux/macOS, chứng minh hình thức. (Linux đã có từ mốc 3, xem dưới.)

Phản mục tiêu (thất bại dù kỹ thuật đúng): build đầu tiên chậm vì bắt chứng minh toàn bộ; code AI viết ra mà người không đọc được; phụ thuộc linker hoặc LLVM ở tầng debug.

## Quyết định của người dùng

- AI là người viết code (không phải thứ chạy trên ngôn ngữ). Tính toán GPU/tensor để sau, như một backend riêng.
- Hình dạng "cách 3": văn bản cho người, cây cho máy, chuyển qua lại hai chiều.
  - Text trong git là bản lưu. Cây là dẫn xuất.
  - Một printer chuẩn duy nhất, không cấu hình. Comment gắn vào node.
  - AI sửa bằng text hoặc bằng patch cấu trúc; hai đường ra cùng một cây.
  - Quy tắc kiểm chứng: `parse(print(cây)) == cây`.

## Các hướng xây đã cân nhắc

| | Hướng | Được | Mất |
|---|---|---|---|
| A | Compiler Rust không dependency, tự phát mã x86-64 + ghi PE cho tầng debug | Không phụ thuộc linker/LLVM, đo được build thật | Tự viết bộ phát mã và PE, mã chạy chậm |
| B | Go, dịch sang C rồi gọi clang | Nhanh nhất để có sản phẩm | Tốc độ build bị khóa vào clang, không chứng minh được cam kết cốt lõi |
| C | Rust + Cranelift | Mã tối ưu thật | Cây thư viện nặng, vẫn cần linker ngoài |

**Chọn A** (lựa chọn của Claude theo ủy quyền, không phải do người dùng chọn). Phần mới của dự án là front-end; A cho file `.exe` thật chạy được trên máy phát triển để kiểm chứng. Backend là tầng thay thế được: tầng release (LLVM hoặc Cranelift) cắm sau.

Các lựa chọn nhỏ do Claude quyết: Windows x86-64 (PE) trước, ELF sau; bộ nhớ hoãn, hướng dài hạn là value semantics kiểu Hylo (`let/inout/sink`); tên Graft (người dùng chọn), lệnh `graft`, đuôi `.gft`.

## Kiến trúc mốc 1

```
text ─▶ lexer ─▶ parser ─▶ CÂY (kind, val, kids, span, comments)
                              │  ├─ hash nội dung (FNV-1a 64) cho từng node
                              │  ├─ đường dẫn node: `fn/body/1/cond`
                              │  └─ patch: replace | insert | delete (kèm expect_hash)
                              ├─▶ checker (tên, kiểu, hiệu ứng, return) ─▶ chẩn đoán JSON + fix
                              ├─▶ codegen (thanh ghi + toán hạng trực tiếp → x86-64) ─▶ link ─▶ .exe (PE64)
                              ├─▶ printer chuẩn ─▶ text
                              └─▶ serve: giữ cây + kết quả kiểm tra từng hàm trong bộ nhớ, JSON theo dòng
```

- **Cây thống nhất**: mọi node cùng một kiểu `Node{kind,val,kids}`; nhãn con theo `kind` (ví dụ `If`: `cond`, `then`, `else`; `Block`, `Call`: chỉ số). Nhờ vậy đường dẫn, hash, patch dùng chung một mã.
- **Đường dẫn**: đoạn đầu là tên hàm, các đoạn sau là nhãn hoặc chỉ số. Đường dẫn chỉ ổn định trong một phiên bản của cây; patch chống lệch bằng `expect_hash` (hash node tại thời điểm agent đọc). Lệch thì patch bị từ chối kèm hash thật.
- **Comment**: dòng `//` đứng riêng trước câu lệnh, hàm hoặc `}`. Comment ở chỗ khác bị từ chối (E0004) thay vì mất âm thầm. Hash bỏ qua comment.
- **Hiệu ứng**: `uses io`. Gọi hàm có hiệu ứng mà không khai báo là lỗi E0301, fix là patch thay node `effects`.
- **Backend**: biến dùng nhiều (trọng số = số lần dùng × 8^độ sâu vòng lặp) nằm trong thanh ghi callee-saved `rbx, r12–r15`; còn lại ở `[rbp-8k]`. Toán hạng hằng/thanh ghi/ô nhớ được dùng trực tiếp thay vì `push/pop`; so sánh hợp nhất với nhảy; vòng `while` đảo điều kiện xuống cuối; chia cho hằng số bằng nhân số ma thuật (Hacker's Delight), chia cho giá trị không phải hằng vẫn dùng `idiv` có kiểm tra. Runtime: `print` ghi stdout qua `WriteFile`, `trap` thoát với mã 101. Chỉ import `GetStdHandle`, `WriteFile`, `ExitProcess` của kernel32.
- **Ngữ nghĩa bắt buộc cho mọi backend**: số học bọc vòng (wraparound); chia/lấy dư cho 0 thì trap (mã 101); `MIN / -1 = MIN`, `MIN % -1 = 0`; `&&`/`||` đoản mạch; **đối số của lời gọi được tính từ trái sang phải** (phát hiện nhờ kiểm thử vi sai: bản đầu tính từ phải sang trái, lệch với trình thông dịch tham chiếu khi đối số có `print`).
- **Kiểm thử vi sai**: trình thông dịch tham chiếu độc lập với codegen (`tests/common/interp.rs`) và bộ sinh chương trình ngẫu nhiên có kiểu đúng, kết thúc chắc chắn (`tests/common/random_program.rs`); so sánh stdout + mã thoát của exe thật. Đã chạy 8.000 + 3.000 chương trình (4,4 triệu dòng đầu ra) khớp hoàn toàn, và 4 lỗi codegen cố ý chèn vào đều bị bắt.
- **`graft serve`** (`src/serve.rs`): một tiến trình sống lâu, giao thức JSON mỗi dòng một yêu cầu (`open`, `check`, `patch`, `tree`, `print`, `build`, `save`, `shutdown`). Mỗi hàm có một ô (slot) giữ chẩn đoán, số dòng canonical và mã máy đã sinh. Sửa thân một hàm chỉ kiểm tra lại hàm đó; thêm hàm tên mới ở cuối chỉ kiểm tra hàm mới và các hàm đang có lỗi; đổi tên/chữ ký hoặc xóa/chèn giữa danh sách thì kiểm tra lại tất cả (song song). Patch nguyên tử: áp dụng tại chỗ có nhật ký hoàn tác, lỗi ở op nào thì cả patch bị rút lại. Mọi hàm sau patch phải in ra rồi parse lại ra đúng cây cũ (E0910) để `save` không bao giờ ghi file có nghĩa khác. Vị trí trong chẩn đoán luôn tính trên dạng canonical (cái `save`/`graft fmt` ghi ra).
- **Tính xác định của chẩn đoán**: gợi ý "did you mean" khi hai tên cách đều thì chọn tên nhỏ hơn theo thứ tự chữ; bản trước phụ thuộc thứ tự duyệt `HashMap`, nên cùng một chương trình có thể cho gợi ý khác nhau giữa hai lần chạy.
- **Cache bền vững vẫn hoãn có chủ đích**: bộ nhớ của `serve` đã giải quyết vòng sửa–kiểm tra; mỗi lần khởi động mới vẫn đọc và kiểm tra cả dự án (130 ms ở 50.000 hàm). Hash đã sẵn sàng làm khóa cache; chỉ thêm khi số đo cho thấy khởi động nguội là nút thắt.

## Ngôn ngữ mốc 1

```
// ghi chú
fn fib(n: i64) -> i64 {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}

fn main() uses io {
    let mut i: i64 = 0;
    while i < 10 { print(fib(i)); i = i + 1; }
}
```

Kiểu: `i64`, `bool`, `unit` (không viết được, là kiểu mặc định khi không có `->`). Câu lệnh: `let`, `let mut`, gán, `if/else`, `while`, `return`, biểu thức. Toán tử: `|| && == != < <= > >= + - * / % - !`. Dựng sẵn: `print(i64)` với hiệu ứng `io`. Chương trình là một thư mục các file `.gft`, một không gian tên chung, bắt buộc có `fn main()`.

## Tiêu chí nghiệm thu mốc 1 (đo được)

1. `graft check` trên dự án tổng hợp 2.000 hàm, sau khi sửa một hàm: dưới 50 ms (tính cả khởi động process). Báo cả số ở 20.000 và 50.000 hàm để biết khi nào cần cache.
2. `graft build` ví dụ fib ra `.exe` dưới 1 giây, chạy ra đúng kết quả.
3. Lỗi JSON có mã ổn định, node, vị trí, fix. Fix của E0301 khi áp dụng bằng `graft patch` thì chương trình biên dịch được.
4. `graft patch` từ chối patch lệch hash; `graft fmt` idempotent; kiểm tra tính chất `parse(print(cây)) == cây` trên cây sinh ngẫu nhiên.

## Số đo sau đợt tăng tốc (máy phát triển, Windows 11, bản release)

Thời gian chạy của chương trình biên dịch (tốt nhất trong 5 lần, ms; gcc chỉ để đối chiếu):

| bài | Graft mốc 1 | Graft hiện tại | gcc -O0 | gcc -O2 |
|---|---|---|---|---|
| `fib(38)` đệ quy | 435 | 278 (1,56×) | 205 | 83 |
| vòng lặp 400 triệu lần, có chia/lấy dư hằng | 1959 | 853 (2,30×) | 1034 | 783 |

Trần của tốc độ chạy là khoảng gcc -O2 (vài lần, không phải nghìn lần); đây là bài toán gọi hàm còn thua gcc 3,3×.

Vòng sửa–kiểm tra (`cargo run --release --example serve_bench -- <số hàm> <số vòng>`; thời gian khứ hồi qua pipe thật, trung vị):

| bước | 2.000 hàm | 50.000 hàm |
|---|---|---|
| `graft check` một tiến trình (đối chứng) | 11,6 ms | 130 ms |
| `serve`: sửa một hàm, dự án sạch | 32 µs (≈370×) | 31 µs (≈4.200×) |
| `serve`: sửa gây lỗi, trả chẩn đoán | 42 µs (≈270×) | 86 µs (≈1.500×) |
| `serve`: thêm hàm cuối danh sách | 33 µs (≈350×) | 83 µs (≈1.600×) |
| `serve`: xóa hàm vừa thêm ở cuối | 29 µs (≈400×) | 0,20 ms (≈670×) |
| `serve`: xóa một hàm giữa dự án, người gọi nó báo lỗi | 0,34 ms (≈36×; trước đây 2,0 ms) | 9,5 ms (≈14×; trước đây 60 ms) |
| `serve`: đặt hàm đó lại, người gọi hết lỗi | 61 µs (≈200×) | 0,68 ms (≈200×) |
| `serve`: build sau sửa một hàm, ra file `.exe` mới | 0,48 ms (38× so với `graft build` 18,3 ms) | 6,5 ms (50× so với 325 ms) |
| `serve`: build đè lên `.exe` cũ | 8,7 ms | 6,1 ms |

Build đè lên `.exe` đã có chậm hơn nhiều ở 2.000 hàm là chi phí của Windows (Defender quét file thực thi vừa được chạy), không phải của compiler: ghi đè một `.exe` chưa từng chạy chỉ tốn 0,28 ms, bằng ghi file mới.

**Bộ liên kết (mốc 2b, sau struct).** `link.rs` trước đây tốn 9,6 ms ở 50.000 hàm (8,2 MB mã): `Vec` không dự trữ dung lượng nên cấp phát lại nhiều lần, mỗi tham chiếu hàm nhân bản một `String`, và cả `.text` bị chép thêm một lần vào ảnh. Giờ bố cục được tính trước, mã ghi thẳng vào ảnh (một lần cấp phát, `Session` giữ lại bộ đệm cho lần nối sau) và mọi độ dời được vá tại chỗ; bảng tên hàm dùng băm FNV-1a. Kết quả: `link()` 3,0 ms ở 50.000 hàm (0,06 ms ở 2.000); build sau một lần sửa 13,8 → 6,5 ms. Đầu ra giống từng byte (SHA-256 của 6 exe trước và sau, gồm dự án 3.000 hàm và chương trình có `text`); 5 đột biến của bộ nối đều bị test bắt (`tests/link.rs`, e2e).

**Đã cân nhắc và không làm.** Link tăng dần có trạng thái (giữ ảnh cũ, dịch phần đuôi, vá độ dời các lời gọi vắt qua hàm đổi) chỉ còn lợi vài ms và chỉ ở quy mô trên chục nghìn hàm, vì ghi file (1,3 ms) và gom mã đã chiếm phần còn lại; không đáng độ phức tạp, và dễ làm hỏng tính chất "giống từng byte với link từ đầu". Cache đĩa của mã máy cũng không làm: vòng sửa–build nằm trong `serve`/IDE vốn đã giữ mã trong bộ nhớ, và `graft serve` mở dự án 50.000 hàm mất 135 ms trong đó sinh mã chỉ 27–35 ms (chạy song song). Cả hai nên làm lại nếu có dự án thật cho thấy điểm nghẽn.

Độ tin cậy: kiểm thử thuộc tính của `serve` (`tests/serve.rs`) áp dụng chuỗi patch ngẫu nhiên (thêm/xóa/thay hàm, đổi chữ ký, hash cũ, nhiều op một patch, áp dụng chính `fix` của chẩn đoán) và sau mỗi bước so sánh chẩn đoán tăng dần với `check_project` chạy lại từ file canonical đã lưu; so luôn từng byte của `.exe` build tăng dần với build từ đầu. Lần chạy 1.500 seed (sau khi thêm chỉ mục người gọi và địa chỉ hàm theo vị trí): 38.311 patch áp dụng, 4.925 bị từ chối (phải hoàn tác sạch), 21.776 trạng thái có lỗi, 3.778 lần so build, không lệch lần nào. Chèn cố ý 6 lỗi vào logic tăng dần (đợt trước) và 10 lỗi vào chỉ mục người gọi, địa chỉ `#N`, `outline` và máy chủ IDE: tất cả đều bị test bắt.

## IDE riêng: `graft ide <dự án>`

Cửa sổ trình duyệt do chính binary `graft` phục vụ (không phụ thuộc thư viện ngoài: máy chủ HTTP/1.1 viết tay trên `std::net`, trang HTML nhúng sẵn). Chọn web thay vì giao diện Win32 gốc vì chạy nhanh để làm, nhìn như nhau trên mọi máy, và dùng lại đúng giao thức của `graft serve`, nên mọi thứ IDE làm được thì agent cũng làm được.

- Một hàm một lần soạn: gõ là gửi `patch` thay cả hàm với hash vừa đọc (sau 120 ms ngừng gõ); văn bản không phân tích được thì không áp dụng, vẫn gạch chân đúng chỗ lỗi cú pháp (lệnh `parse`); phân tích được thì project kiểm tra lại trong chục µs và trả chẩn đoán cho cả dự án.
- Sau khi ngừng gõ 450 ms, văn bản được đưa về dạng chuẩn của bộ in (con trỏ giữ đúng chỗ); chỉ khi đó mới vẽ gạch chân lỗi, vì vị trí chẩn đoán tính theo văn bản chuẩn.
- Thanh bên (hàm theo file, huy hiệu lỗi), bảng Problems với nút sửa theo `fix` của chẩn đoán, bảng Tree (đường dẫn node và hash), bảng Output (Run, Build), Save ghi lại file ở dạng chuẩn. Chip ⚡ cho thấy thời gian compiler dùng cho lần sửa cuối.
- Hàm được gọi theo vị trí (`#3`), không theo tên: khi gõ tên hàm trùng một hàm khác, địa chỉ theo tên sẽ trỏ nhầm sang hàm kia và ghi đè nó. Cũng vì thế giao thức nhận `#N` ở mọi chỗ nhận tên hàm.
- An toàn: chỉ nghe 127.0.0.1; yêu cầu phải có `Host` là địa chỉ này (chống DNS rebinding), `Origin` nếu có phải là chính trang, và token ngẫu nhiên trang được cấp (chống trang khác gọi vào cổng local). Trang không chọn được nơi ghi `.exe` và không mở được dự án khác. Chương trình chạy có giới hạn 5 giây và 64 KiB đầu ra.
- Ảnh chụp thật từ Chrome điều khiển qua giao thức DevTools: `docs/ide/`.

## Mốc 2a: chuỗi, mảng cố định, mượn lát cắt

Kế hoạch ngắn: `plans/261227-1950-text-and-arrays/plan.md`. Nhánh `feat/structs-and-text`.

**Vì sao không làm struct trước.** Struct cần khai báo kiểu ở cấp dự án, nhưng `Session`, `patch` và IDE đều giả định mọi mục cấp cao là một hàm. Đổi giả định đó là một đợt tái cấu trúc riêng (mốc 2b). Chuỗi và mảng không cần khai báo nên mở khóa chương trình thật ngay.

**Mô hình bộ nhớ (quyết định của tôi, an toàn từ cấu trúc).** Mọi giá trị nằm trong khung ngăn xếp hoặc dữ liệu chỉ-đọc. Không có heap, không có con trỏ trong ngôn ngữ, nên không cần vòng đời (lifetime) và không có tham chiếu treo.

| Thứ | Quy tắc |
|---|---|
| `text` | bất biến, chỉ có từ literal `"..."`; đối tượng `{len: i64, bytes}` nằm trong `.rdata`; truyền/gán/trả về được (chỉ là địa chỉ) |
| `[T; N]` | `T` là `i64` hoặc `bool`, `1 <= N <= 4096`; chỉ là biến cục bộ, không sao chép, không trả về, không là tham số; đối tượng `{len, N ô 8 byte}` trong khung |
| `&[T]`, `&mut [T]` | chỉ làm kiểu tham số; chỗ gọi viết `f(&a)` / `f(&mut a)`; mượn chỉ hợp lệ làm đối số trực tiếp nên không thể lưu, trả về hay lồng, tức không bao giờ treo; một biến bị mượn hai lần trong một lời gọi mà có `&mut` thì bị từ chối |
| chỉ số | `a[i]` kiểm tra biên bằng so sánh không dấu với độ dài; ngoài biên (kể cả âm) thì trap, mã thoát 101 như chia cho 0; chỉ số được tính trước giá trị khi gán `a[i] = v` |

Dựng sẵn mới: `print_text(text) uses io` (không tự thêm xuống dòng), `len(mảng | lát cắt | text) -> i64`, `byte_at(text, i64) -> i64`. `text` không dùng `[]`; dùng `byte_at`. Literal: escape `\n \t \r \0 \\ \" \xHH` (HH < 0x80), tối đa 65.536 byte, không chứa ký tự điều khiển hay xuống dòng thô.

**Mã chẩn đoán mới.** Cú pháp: E0007 (literal sai), E0008 (độ dài mảng ngoài 1..=4096). Ngữ nghĩa: E0401 (kiểu không được phép ở đây: mảng làm tham số/kết quả, lát cắt trong `let`), E0402 (literal mảng ngoài `let`, sao chép mảng, gán cả mảng), E0403 (mượn lạc chỗ), E0404 (mượn hai lần có `&mut`), E0405 (sai loại mượn `&` / `&mut`), E0406 (ghi hoặc mượn `&mut` qua lát cắt chia sẻ), E0407 (index/mượn thứ không phải mảng), E0408 (phần tử mảng không phải `i64`/`bool`), E0409 (một hàm khai báo quá 65.536 phần tử mảng). Hầu hết có fix máy áp dụng được: đổi `&` thành `&mut`, thêm `let mut`, đổi tham số mảng thành `&[T]`, sửa tên sai.

**Backend.** Mảng là khối `N+1` ô liên tiếp trong khung (ô thấp nhất giữ độ dài, phần tử `i` ở `base+8+8i`); `let a = [v; N]` điền bằng chuỗi lệnh `mov` khi `N <= 8`, còn lại bằng một vòng ngắn. Chỉ số đọc/ghi: `cmp idx,[obj]` + `jae` tới nhãn bẫy riêng của hàm. Khung lớn hơn một trang được "thăm dò" từng trang 4 KiB trước `sub rsp` để Windows cam kết trang theo thứ tự (không thì khung 512 KiB đã nhảy qua trang bảo vệ và chết). Linker thêm phần `.rdata` (cờ chỉ-đọc), literal được loại trùng trong từng hàm, tham chiếu dữ liệu là `lea reg,[rip+disp]` có tái định vị; thêm stub `print_text` (một lệnh `WriteFile`, vẫn chỉ ba import kernel32).

**Kiểm chứng.** Trình thông dịch tham chiếu hiểu mảng (ô chia sẻ, đúng nghĩa của mượn), chuỗi, bẫy biên; bộ sinh ngẫu nhiên thêm mảng `i64`/`bool`, hàm nhận lát cắt (`sum_arr`, `fill_arr`, `rev_arr`, `at`), literal chuỗi có ký tự đặc biệt và UTF-8, và chỉ số cố ý ngoài biên. 6.000 chương trình ngẫu nhiên khớp (306.268 dòng đầu ra; 5.859 chương trình dùng mảng, 4.345 dùng chuỗi, 2.277 mượn mảng, 1.315 kết thúc bằng bẫy). Thêm 9 test e2e (sàng nguyên tố, sắp xếp nổi bọt, mọi đường ra ngoài biên cho mã 101 sau đầu ra trước đó, thứ tự tính chỉ số/giá trị, khung 512 KiB x 20 tầng đệ quy, literal dài đúng giới hạn) và 14 test checker (`tests/memory.rs`). Ví dụ chạy được: `samples/arrays.gft`.

**Giới hạn đã biết.** Struct có từ mốc 2b (dưới); chưa có mảng lồng, lát cắt của chuỗi, nối chuỗi, mảng trả về hay sao chép. Đệ quy sâu với khung lớn vẫn có thể tràn ngăn xếp 16 MiB (đã thử: đệ quy vô hạn với mảng 4096 phần tử chết bằng mã hệ điều hành 0xC00000FD, không phải trap 101). Chỉ Windows x86-64.

## Mốc 2b: struct

Kế hoạch: `plans/261227-2110-structs-link-elf-heap-release/`. Ví dụ chạy được: `samples/structs.gft`.

**Quyết định (của tôi, đảo ngược được).** Struct là giá trị thuần túy: gán, truyền và trả về đều sao chép trường. Không có tham chiếu tới struct, không heap, nên mô hình bộ nhớ của mốc 2a không đổi. Backend không biết struct tồn tại: một bước hạ cấp (`src/lower.rs`) chạy sau checker và biến mọi struct thành các biến vô hướng, rồi đưa cây đã hạ cấp cho codegen như một chương trình không có struct. Trình thông dịch tham chiếu giữ nguyên nghĩa struct gốc (giá trị có đường dẫn trường) nên phép hạ cấp được kiểm bằng một mô hình độc lập.

| Thứ | Quy tắc |
|---|---|
| khai báo | `struct Pt { x: i64, y: i64 }` là một mục cấp cao như hàm (cùng không gian tên với hàm; tên trùng hàm hay kiểu dựng sẵn là E0103); mỗi trường một dòng, có chú thích riêng; kiểu trường là `i64`, `bool`, `text` hoặc struct khác (không mảng, không mượn, không `unit`) |
| literal | `Pt { x: 1, y: 2 }`; phải đủ trường và viết đúng thứ tự khai báo, nhờ đó thứ tự viết cũng là thứ tự tính giá trị |
| trường | `p.a.x` là một định danh duy nhất (lexer nối `ident(.ident)*`); đọc và gán được; gán trường chỉ khi biến gốc là `let mut` (tham số thì không bao giờ gán được) |
| giới hạn | một struct tối đa 64 vô hướng sau khi bung lồng nhau; không đệ quy; không rỗng; không so sánh `==` cả struct; không mượn một trường |
| kết quả struct | lời gọi trả struct chỉ được đứng làm cả giá trị của một `let`, một phép gán, một `return` hoặc cả một câu lệnh (E0514); không đứng trong literal hay đối số |

**Mã chẩn đoán mới.** Cú pháp: E0009 (tên có dấu chấm ở chỗ chỉ nhận một tên). Ngữ nghĩa: E0501 (trùng trường), E0502 (kiểu trường không được phép), E0503 (struct đệ quy), E0504 (kiểu hay struct không tồn tại, có gợi ý sửa lỗi gõ), E0505 (quá 64 vô hướng), E0506 (struct rỗng), E0510 (literal thiếu hay trùng trường), E0511 (sai thứ tự trường; fix tự sắp xếp lại khi không có lời gọi nào trong các giá trị, vì lúc đó đổi thứ tự không đổi hành vi), E0512 (trường không tồn tại, có gợi ý), E0513 (truy cập trường của thứ không phải struct), E0514 (lời gọi trả struct ở sai chỗ), E0515 (mượn một trường). E0203 dùng lại cho gán trường của biến không `let mut` và E0409 tính cả vô hướng của kết quả struct (xem dưới).

**Hạ cấp.** Biến struct `p` thành các biến vô hướng tên theo đường dẫn (`p.x`, `p.a.y`); tham số struct thành một tham số cho mỗi lá. Hàm trả struct nhận thêm tham số cuối ẩn `.ret: &mut [i64]`: callee ghi từng lá vào `.ret[j]` rồi `return;`; chỗ gọi khai báo `let mut .tN = [0; k]`, gọi với `&mut .tN`, rồi đọc `.tN[j]` (lá `text` đi qua mảng như con trỏ vì codegen không có kiểu). `let p = <struct>` thành một `let` cho mỗi lá; nếu vế phải đọc chính biến gốc đang ghi (`p = Pt { x: p.y, y: p.x }`, `s.a = s.b`, `let p = Pt { x: p.y + 1, .. }` che khuất) thì mọi giá trị được tính vào biến tạm `.sN` trước rồi mới ghi. Mỗi vị trí gọi có một mảng tạm riêng, nên khung hàm cộng thêm tổng số lá của các kết quả struct; checker tính phần này vào E0409 (cùng giới hạn 65.536 phần tử với mảng khai báo) và `lower` giữ một chốt chặn dự phòng.

**Phiên và IDE.** Sửa, thêm hay xóa một struct làm cả dự án được kiểm tra và biên dịch lại (hiếm và đơn giản, đúng): bố cục lá của mọi hàm dùng nó đã đổi dù văn bản không đổi. Đổi chữ ký hàm thì mã đã lưu của mọi hàm được kiểm tra lại cũng bị bỏ (kết quả struct trải ra thành đối số và tham số ẩn nên mã người gọi phụ thuộc chữ ký callee). `outline` có thêm trường `kind` (`fn` hoặc `struct`); IDE ghi nhãn `struct` cạnh tên và tô màu từ khóa `struct`.

**Kiểm chứng.**
- Trình thông dịch tham chiếu có `Val::Struct`; bộ sinh ngẫu nhiên thêm `Pt`, `Seg` (lồng nhau, có `bool` và `text`) cùng các hàm `mk_pt/swap_pt/add_pt/len2/mk_seg/flip/span/tag_len`, biến struct cục bộ, cập nhật trường, sao chép, che khuất, gán lại từ chính nó và gán kết quả lời gọi. 6.000 chương trình ngẫu nhiên (seed 1000–6999) khớp: 106.098 dòng đầu ra, 5.857 chương trình khai báo struct, 5.370 gán kết quả struct, 1.165 đọc chính struct đang gán, 1.134 kết thúc bằng bẫy.
- `tests/structs.rs`: 22 test (12 luật checker và mã lỗi, 5 e2e chạy exe thật: lồng nhau, thứ tự tính, `text`/`bool`, gán từ chính nó, đệ quy và vòng lặp; biên giới hạn khung ở đúng 1.024 và 1.025 kết quả 64 lá; che khuất struct bằng số trong khối; đổi kiểu kết quả của callee dưới một người gọi không đổi văn bản). `tests/serve.rs`: đổi thứ tự trường qua phiên (người gọi giữ nguyên văn bản), xóa rồi thêm lại struct phải ra đúng các lỗi mà kiểm tra từ đầu cho, và exe tăng dần giống từng byte exe dựng từ đầu.
- Kiểm thử đột biến trên logic mới: 22 đột biến (hạ cấp, vô hiệu hóa cache của phiên, luật checker). Đợt đầu 21 đột biến: 17 bị bắt, 4 sống sót. Thêm test cho 3 trong số đó (chốt khung lệch một, khối không đóng phạm vi, mã người gọi không bị bỏ khi chữ ký callee đổi), việc làm cho checker tính kết quả struct vào E0409 sinh ra đột biến thứ 22 (checker không tính) và nó cũng bị bắt; còn lại một đột biến tương đương (không đặt cờ `structs` khi *thêm* struct: một hàm hợp lệ không thể tham chiếu struct chưa tồn tại nên mã của nó không đổi). Kết quả cuối: 21/22 bị bắt, 1 tương đương.
- IDE thật trong Chrome (CDP): đổi tên một trường của `Pt` làm 8 lỗi hiện ra ở 5 mục khác, đổi lại thì hết; Run in `diagonal: 75 / 4 / 100`.

**Giới hạn đã biết.** Mỗi lời gọi trả struct dùng một mảng tạm riêng, nên hàm gọi nhiều kết quả struct có khung lớn (chặn ở 65.536 phần tử); không có mảng trong struct, struct trong mảng, so sánh struct, hay struct làm kết quả bên trong literal/đối số (phải gán ra biến trước). Danh sách "functions" của IDE và dòng trạng thái vẫn đếm cả struct. Sửa một struct kiểm tra và biên dịch lại toàn dự án.

## Mốc 3: Linux (ELF)

Kế hoạch: `plans/261227-2110-structs-link-elf-heap-release/`. `graft build <dự án> --target linux` ra một file ELF64 tĩnh (không đuôi); `--target windows` ra `.exe`; mặc định là hệ của máy đang chạy compiler (`link::Os::host()`).

**Kiến trúc.** `link.rs` giữ phần chung: bố cục `.text` (hàm bắt đầu ở bội của 16 byte, runtime ở đầu), bảng tên hàm, dữ liệu chỉ đọc, và vá độ dời tại chỗ. Mỗi hệ điều hành là một mô-đun cho hai thứ: `runtime()` (bốn stub: vào chương trình, `print`, `print_text`, bẫy) và `plan(độ_dài_text, độ_dài_rdata)` (header, vị trí từng phần trong file và trong bộ nhớ). `pe.rs` là mã PE cũ được tách ra; ảnh Windows giống từng byte ảnh trước khi tách (SHA-256 của 6 exe). Codegen và mọi thứ phía trước không đổi: stub là chỗ duy nhất biết hệ điều hành, vì chương trình người dùng chỉ gọi `print`/`print_text`/bẫy.

**ELF.** `ET_EXEC` tĩnh ở 0x400000, không libc, không section header. Hai `PT_LOAD`: header + `.text` (đọc, thực thi) và dữ liệu chỉ đọc nằm riêng trên trang của nó (đọc); thêm `PT_GNU_STACK` đọc/ghi, không thực thi. Stub dùng thẳng syscall: `write` (1), `exit` (60), `getrlimit`/`setrlimit` (97/160). Quy ước gọi giữa các hàm Graft giữ nguyên (đối số trên ngăn xếp, `rbx`/`r12`–`r15` do callee giữ), nên không cần dịch gì khác.

| Chuyện | Windows | Linux |
|---|---|---|
| ngăn xếp | dự trữ 16 MiB trong header | giới hạn mềm mặc định 8 MiB; stub vào chương trình nâng lên 16 MiB (không vượt giới hạn cứng) |
| tràn ngăn xếp | mã thoát 0xC00000FD | bị SIGSEGV, shell báo 139 |
| bẫy (chia 0, ngoài mảng) | thoát 101 | thoát 101 |
| `print` | `WriteFile` qua kernel32 | một `write` (≤ 21 byte nên nguyên tử) |
| `print_text` | một `WriteFile` | lặp `write` cho đến khi hết hoặc lỗi |

Không nâng giới hạn ngăn xếp thì `big_frames_survive…` (21 tầng × 512 KiB) chết trên Linux mà chạy được trên Windows; test này bắt chính xác chuyện đó.

**Kiểm chứng (đều chạy thật trên Linux qua WSL2 Ubuntu).**
- 9.300 chương trình ngẫu nhiên (3.000 + 6.000 seed mới + 300 mặc định) so với trình thông dịch tham chiếu: khớp hết (đầu ra và mã thoát, 1.041/6.000 kết thúc bằng bẫy). Chạy theo lô trong một shell vì khởi động WSL đắt hơn chạy chương trình.
- `GRAFT_TEST_TARGET=linux` đưa `common::run` sang ELF, nên toàn bộ `e2e` (19), `memory` (14), `structs` (22) và `differential` (400 chương trình, đủ các khẳng định thống kê) chạy lại trên Linux mà không viết lại test nào. `tests/linux.rs` thêm 9 test: header ELF, đoạn nạp được và không chồng trang, cực trị `i64`, bẫy, văn bản dài nhất, ngăn xếp 13,5 MiB.
- Kiểm thử đột biến backend ELF: 15 đột biến (nâng ngăn xếp, dấu và độ dài của `print`, mã bẫy, địa chỉ dữ liệu/mã, chung trang code–data, đoạn code ghi được, ngăn xếp thực thi được, điểm vào, kích thước file, `memsz`, mã thoát) đều bị bắt; ví dụ bỏ `setrlimit` bị bắt bởi e2e chạy trên Linux. Một đột biến cố ý bỏ qua: bỏ vòng lặp trong `print_text` là tương đương với mọi test, vì `write` chặn vào file hay pipe luôn ghi hết (chỉ khác khi tín hiệu cắt giữa chừng).
- Trên máy chủ Linux thật (WSL, `cargo` 1.98 chạy trong Linux): `cargo build`, `clippy -D warnings` và toàn bộ test qua, gồm `Session::build` ra ELF chạy được. Lần chạy này bắt được một lỗi thật: `Session::build` ghi ELF không có quyền thực thi nên IDE "Run" sẽ hỏng trên Linux; nay cả CLI lẫn phiên dùng `link::write_executable`.

**Giới hạn đã biết.** Chỉ x86-64; chưa có macOS (Mach-O). Địa chỉ nạp cố định (`ET_EXEC`, không PIE/ASLR cho ảnh); không có đoạn BSS (heap xuất hiện ở mốc 4, ánh xạ bằng `mmap`). Chạy ELF từ `/mnt/<ổ>` của WSL chậm hơn đĩa Linux gốc, nên test chép sang `/tmp` của WSL trước khi chạy. IDE trong trình duyệt chưa được thử trên máy chủ Linux: mới có CLI cùng các test của `Session` và `serve` (5 test chạy được trên Linux, 3 test còn lại cần Windows).

## Mốc 4: heap, `vec`, `string` và tầng release

Kế hoạch: `plans/261227-2110-structs-link-elf-heap-release/`. Ví dụ chạy được: `samples/bench-calls.gft`, `samples/bench-tail.gft`.

**Heap theo ngữ nghĩa giá trị, một chủ sở hữu (quyết định của người dùng: "theo khuyến nghị").** `vec` (dãy `i64` co giãn) và `string` (dãy byte co giãn) luôn có đúng một chủ. Gán hoặc truyền vào hàm là *chuyển* giá trị; `&string` là mượn chỉ-đọc, chỉ ở tham số. Không có tham chiếu nằm trong giá trị nên không cần vòng đời. `src/ownership.rs` đi qua từng hàm và báo E0601–E0608: giá trị tạo ra mà không gắn vào đâu (E0601), dùng sau khi đã chuyển (E0602), gán đè lên biến còn giữ một `vec` (E0603), chuyển ở một nhánh `if` mà nhánh kia không (E0604), chuyển trong vòng lặp để vòng sau dùng lại (E0605), `let` che một `vec` còn sống (E0606), giá trị tạo tại chỗ bị chỉ đọc nên sẽ bị bỏ lại (E0607), và giá trị đang được đọc tại chỗ (`&v`, hoặc `len`/`byte_at`/`print_text`) bị đối số khác của cùng lời gọi chuyển đi (E0608). Bộ nhớ được giải phóng bằng `__drop` ở cuối phạm vi và trước mỗi `return`.

**Bộ cấp phát viết bằng chính Graft** (`src/prelude.gft`): lớp kích thước lũy thừa của 2 từ 32 byte, tiêu đề 8 byte, đoạn 1 MiB, khối trên 64 KiB được ánh xạ riêng; chỉ cần hai intrinsic `__map`/`__unmap` cho mỗi hệ điều hành. Khối `vec`/`string` là `{cap ở ptr-8, len ở ptr, phần tử/byte phía sau}`. `heap_live()` trả số khối đang sống, nên test kiểm tra được "không rò" ngay cả trên Windows, nơi bộ nhớ trả về không đo được từ ngoài.

**`string`** có `string_new`, `string_from(text)`, `string_push(s, b)` (giữ 8 bit thấp), `string_append(s, text|string)`; `len`, `byte_at`, `print_text` đọc tại chỗ không chuyển. Bảng hàm dựng sẵn nằm ở `src/builtins.rs`; phân loại lời gọi nằm ở `src/codegen/names.rs`.

**Tầng release (người dùng chọn: tự viết bộ tối ưu, không phụ thuộc ngoài).** `graft build --release` viết lại cây đã kiểm tra trước khi sinh mã (`src/optimize.rs`, `optimize/fold.rs`, `optimize/inline.rs`):
- gấp hằng số với số học bọc quanh; bỏ phép đồng nhất (`x+0`, `x*1`, `x/1`); `x*0`, `x%1` chỉ bỏ khi `x` không gọi hàm và không bẫy; bỏ nhánh `if`/`while` không bao giờ chạy;
- inline hàm chỉ gồm một câu `return` biểu thức thuần (tối đa 24 nút), chỉ khi việc dời đối số không đổi được thứ chương trình quan sát: đầu ra của lời gọi, thứ tự của chúng, và việc có bẫy hay không. Đối số đọc nhiều lần phải rẻ; đối số không đọc hoặc chỉ đọc sau `&&`/`||` phải không gọi, không bẫy; tối đa một đối số có lời gọi;
- bỏ hàm mà `main` không với tới.

Inline làm mã của hàm phụ thuộc vào hàm được gọi, nên chỉ chạy ở `build --release`, không chạy trong `serve` tăng dần.

**Gọi đuôi luôn bật, ở mọi bản dựng.** `return f(...)` trong chính `f` thành lệnh nhảy về đầu hàm (`src/codegen/tail.rs`); đệ quy đuôi sâu 300 triệu tầng chạy với ngăn xếp phẳng. Tham số được thay theo thứ tự mà không đối số nào thấy giá trị đã bị thay (thuận, hoặc ngược khi không có lời gọi trong đối số), nếu không có thứ tự như vậy thì đẩy hết vào ngăn xếp rồi lấy ra. Lời gọi truyền con trỏ vào khung hiện tại (mượn `&mảng` cục bộ, mảng dựng tại chỗ) vẫn là lời gọi thật, vì lệnh nhảy dùng lại khung. Hàm đệ quy đuôi được tính trọng số như vòng lặp khi chia thanh ghi.

**Số đo (Windows, nhỏ nhất của 5 lần chạy, máy nhiễu).**

| Chương trình | Trước | Sau |
|---|---|---|
| `bench-calls` (hàm nhỏ trong vòng lặp nóng) | 1965 ms (debug) | 1436 ms (`--release`, −27%) |
| `bench-tail` (`sum_to(300000000, 0)`) | 494 ms (lời gọi) | 291 ms (nhảy), vòng `while` tương đương 334 ms |
| `bench-fib`, `bench-loop` | — | không đổi (không có gì để inline) |

`fib(38)` mất khoảng 216 ms; gcc -O0 khoảng 151 ms, gcc -O2 khoảng 44 ms. Chưa có IR SSA hay cấp phát thanh ghi thật, nên không có chuyện ngang gcc -O2.

**Kiểm chứng.**
- Hai bản dựng (debug và `--release`) của mỗi chương trình ngẫu nhiên đều được so với trình thông dịch tham chiếu, trên cả Windows và Linux: 3.000/3.000 khớp mỗi bên (479 chương trình kết thúc bằng bẫy). Bộ sinh nay tạo hàm thuần `h*`/`hb*` (để inline) và hàm đệ quy đuôi `r*`; thống kê trong test đòi tối thiểu 60% chương trình có hàm thuần, 20% có hàm thuần kiểu `bool`, 25% có đệ quy đuôi và 30% có ít nhất một lời gọi hàm thuần bị inline (lần chạy 3.000 seed: 2.393, 1.331, 1.297 và 1.890).
- `tests/optimize.rs` (17 test, chạy cả trên Linux): gấp hằng ở biên (`i64::MIN / -1`, bọc quanh, chia 0 vẫn bẫy), từ chối inline từng trường hợp nguy hiểm, đệ quy đuôi 5 triệu tầng, hoán vị/xoay tham số, tham số thứ 5 trở đi trên ngăn xếp, lời gọi đuôi truyền `&mảng` cục bộ.
- Đột biến tầng release (34 đột biến: gấp hằng, phép đồng nhất, từng điều kiện inline, bỏ hàm thừa, từng bước chọn thứ tự thay tham số của gọi đuôi): 29 bị bắt, 5 tương đương. Hai đột biến sống sót lúc đầu là lỗ hổng thật (so sánh hai hằng bằng nhau, và `lời_gọi * 0`) và đã được lấp bằng test. Năm tương đương: một bảo vệ thừa trong `never_runs` (khi nó chạy thì `branch` đã thay mọi `if false … else`), hai điều kiện của inline mà vòng kiểm tra đối số phía sau đã bao (đã bỏ khỏi mã), và cặp quy tắc "con trỏ vào khung" của gọi đuôi che nhau (`&mảng_cục_bộ` vừa là `Ref` vừa chứa một `Var` mảng; bỏ cả hai thì bị bắt).
- Đột biến heap/ownership: 31/31 bị bắt; `string`: 26 đột biến, 23 bị bắt, 3 tương đương (chỉ byte thấp được dùng; byte thừa rơi vào phần dư của lớp kích thước ≥ 8 byte). Hai đột biến sống sót lúc đầu là lỗ hổng thật và đã được lấp bằng test checksum.

**Giới hạn đã biết.** Giải phóng bộ nhớ trên Windows chỉ đo được qua `heap_live`. Không có chuỗi chứa trong struct hay mảng. Chỉ hàm `return` một biểu thức vô hướng mới được inline. Gọi đuôi chỉ cho đệ quy trực tiếp vào chính hàm đó (không phải đệ quy tương hỗ).

## Thay đổi sau đợt rà soát ngày 29/12/2026

Bảy lượt rà soát độc lập (quyền sở hữu, phần sinh mã, thư viện chạy, bảo mật, giao thức, thiết kế, kiểm thử) tìm ra các lỗi ghi ở `plans/261229-0010-review-findings/plan.md`. Những quyết định đổi theo:

- **Quyền sở hữu quyết định ở một chỗ.** Bộ kiểm tra ghi lại chỗ nào lấy hẳn giá trị, chỗ nào chỉ nhìn; phần hạ mã làm đúng theo ghi chú đó thay vì tự suy ra lần nữa.
- **Mượn được đặt tên trong hàm.** `let r = &mut nơi_nào_đó;` có hiệu lực đến lần cuối `r` được nhắc tới. Vẫn không cất hay trả về được, nên vẫn không cần lifetime.
- **Bản sửa có `sure`.** `graft fix` chỉ áp dụng bản sửa chắc chắn; phỏng đoán được đánh dấu và để lại cho người viết. Bản vá mang thêm `expect_item`, mã băm của cả hàm hay kiểu bao quanh.
- **File chạy đặt được ở địa chỉ bất kỳ.** PE có bảng `.reloc`, ELF là static PIE. Ngăn xếp 64 MiB trên cả hai hệ, và hết ngăn xếp thì có thông báo lỗi với mã thoát 101.
- **Bộ nhớ động chia theo trang 64 KiB**, mỗi trang giữ các khối cùng cỡ, nên khối đã giải phóng dùng lại được cho cỡ khác. Mã băm của map bắt đầu từ một số ngẫu nhiên ở mỗi lần chạy.
- **Giá trị tính ra mà không dùng là lỗi**, và mọi lỗi cú pháp được báo trong một lượt, mỗi hàm hay kiểu một lỗi.

## Thứ tự xây

lexer, ast+hash+đường dẫn, parser, printer, test round-trip, checker+chẩn đoán JSON, patch, asm+codegen, link PE, CLI, e2e, benchmark.

## Để lại cho người xây sau / câu hỏi mở

- Hash 64-bit đủ cho mốc 1; cần hash 128-bit khi hash thành khóa cache liên máy.
- Mô hình bộ nhớ cho chuỗi và mảng đã có ở mốc 2a; struct đã có ở mốc 2b (cả `Session`, `patch` và IDE nay biết mục cấp cao có hai loại); chuỗi động, `vec` và heap đã có ở mốc 4. Còn thiếu: chuỗi/vec nằm trong struct hoặc mảng, và bản đồ/tập hợp.
- Tầng release đã có bản đầu (gấp hằng, inline, bỏ hàm thừa, gọi đuôi); chưa có IR SSA hay cấp phát thanh ghi thật. Chiến lược gói/module chưa quyết; macOS (Mach-O) chưa có.
- Đo thật độ trễ phía agent (đọc JSON, vòng sửa) khi có agent dùng thử.
- Chỉ mục người gọi đã có (mỗi hàm giữ băm tên các hàm nó gọi; sau đổi tên, đổi chữ ký, xóa hay chèn giữa chỉ kiểm tra lại: hàm bị sửa, người gọi tên bị đổi, mọi hàm đang có lỗi, và các hàm trùng tên). Còn lại ở 50.000 hàm là 9,5 ms khi xóa hàm làm người gọi báo lỗi: phần lớn là gợi ý "did you mean" quét toàn bộ tên hàm; có thể lập chỉ mục tên theo độ dài/ký tự nếu cần dưới 1 ms.
- `graft ide` là cửa sổ làm việc, không phải trình soạn thảo đầy đủ: mỗi lần chỉ sửa một hàm, một cửa sổ cho một phiên (hai tab cùng sửa một dự án sẽ gặp hash cũ và tự đọc lại), chưa có tìm kiếm toàn dự án, chưa có đổi tên có cập nhật người gọi, chưa có debugger.
- `build` của `serve` vẫn nối lại toàn bộ mã mỗi lần, O(tổng kích thước mã), nhưng đã rẻ (3 ms ở 50.000 hàm, xem phần số đo); link tăng dần có trạng thái và cache đĩa đã được cân nhắc và để lại.
- Gọi hàm còn chậm hơn gcc 3,3×: chưa có inlining, chưa truyền đối số bằng thanh ghi.
- `serve` và IDE build cho hệ của máy đang chạy; chưa có tùy chọn đích khác trong phiên.
