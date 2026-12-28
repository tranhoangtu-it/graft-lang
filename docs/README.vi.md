# Graft

[English](../README.md) · [Mô tả ngôn ngữ (tiếng Anh)](language.md) · [Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md)

Graft là một ngôn ngữ lập trình biên dịch, dành cho những chương trình phần lớn do AI viết. AI
thường làm việc theo từng bước nhỏ: sửa một chỗ, xem chương trình còn biên dịch được không, rồi sửa
tiếp. Graft là một thử nghiệm nhằm rút ngắn từng bước đó.

Khi sửa một hàm trong dự án có 10.000 hàm, chỉ khoảng 0,1 ms sau là biết có lỗi hay không, và khoảng
3 ms là có file chạy mới. Lỗi được trả về dưới dạng JSON, nhiều lỗi có sẵn bản vá để AI áp dụng luôn.
Compiler tự sinh mã máy x86-64 cho Windows và Linux, không phụ thuộc thư viện ngoài nào.

Graft học được rất nhiều từ Rust. Cú pháp gần giống Rust, quy tắc sở hữu là bản đơn giản hóa của cùng
một ý tưởng, và chính compiler cũng được viết bằng Rust.

> [!NOTE]
> Đây mới là phiên bản thử nghiệm 0.0.1. Ngôn ngữ đã có đủ những gì một chương trình dòng lệnh thông
> thường cần đến, và trong thư mục [samples](../samples) có ba chương trình như vậy. Dù thế, Graft còn
> rất mới và vẫn có thể thay đổi.

## Cài đặt

Hiện chưa có bản dựng sẵn, bạn cần cài [Rust](https://rustup.rs) để build compiler. Build xong thì
không cần đến Rust nữa.

```console
$ cargo install --git https://github.com/tranhoangtu-it/graft-lang
$ git clone https://github.com/tranhoangtu-it/graft-lang && cd graft-lang
$ graft run samples/wordcount.gft README.md
$ graft test samples/json
$ graft build samples/json -o json.exe --release
$ graft ide samples/csv-report
```

Bốn lệnh `graft` ở trên lần lượt chạy thử một chương trình, chạy các bài kiểm thử của một dự án,
tạo file chạy có tối ưu, và mở một trình soạn thảo nhỏ ngay trong trình duyệt. Nó kiểm tra code trong lúc bạn gõ, và
khi có lỗi sửa được tự động thì hiện nút để sửa luôn:

![Graft IDE gạch chân một tên hàm gõ sai và gợi ý cách sửa](ide/error-and-fix.png)

## Ngôn ngữ

Nếu từng xem qua code Rust, bạn sẽ thấy khá quen. Chương trình dưới đây đếm xem trong một file, từ nào
xuất hiện nhiều nhất:

```rust
fn most_common(text: &string) -> option<string> {
    let mut seen: map<string, i64> = new_map();
    let mut best = none;
    let mut most = 0;
    for word in words(to_lower(text)) {
        let times = seen.get_or(word, 0) + 1;
        seen[word] = times;
        if times > most {
            most = times;
            best = some(word);
        }
    }
    return best;
}

fn main() -> result<unit, string> uses io {
    for path in args() {
        let text = read_file(path)?;
        match most_common(text) {
            some(word) => print("{}: {}", path, word),
            none => print("{}: không có từ nào", path),
        }
    }
    return ok();
}
```

Điểm khác rõ nhất là `uses io`. Hàm nào in ra màn hình hoặc đọc file đều phải ghi điều đó ở dòng khai
báo, và hàm gọi đến nó cũng vậy. Nhờ thế chỉ cần đọc dòng đầu là biết `most_common` không làm việc nào
trong hai việc ấy.

Graft không có bộ gom rác. Mỗi `vec`, `map` hoặc `string` thuộc về một biến, một trường hay một phần tử
và được giải phóng cùng với nơi chứa nó. Bạn có thể cho hàm khác mượn trong lúc gọi, nhưng hàm đó không
được giữ lại hay trả về phần đã mượn. Rust làm được cả hai việc này nhờ lifetime; Graft bỏ bớt để ngôn
ngữ được gọn.

Ngôn ngữ có struct, enum đi với `match`, hàm và kiểu generic, cùng `option` và `result` với dấu `?` để
xử lý lỗi. Thư viện đi kèm lo phần chuỗi, danh sách, bảng tra, toán và file. Mỗi thư mục là một dự án,
mỗi file trong đó là một module, và `graft test` chạy những hàm có tên bắt đầu bằng `test_`.

Số nguyên khi tràn sẽ quay vòng. Nếu chia cho 0 hoặc truy cập ngoài danh sách, chương trình dừng lại với
mã thoát 101 và cho biết lỗi nằm ở dòng nào.

## So với các ngôn ngữ khác

C, Go và Rust là những ngôn ngữ đã trưởng thành và làm được nhiều hơn Graft rất nhiều. Graft build
nhanh được chính là vì nó còn nhỏ và làm ít việc. Các số dưới đây cho thấy Graft được gì và mất gì
khi giữ mình nhỏ gọn như vậy.

Số liệu đo ngày 28/12/2026 trên máy Windows 11 dùng Ryzen 7 7800X3D. Bạn có thể tự đo lại bằng
`benchmarks/compare.py`; bảng đầy đủ hơn nằm trong [README tiếng Anh](../README.md#how-it-compares).

| | Chạy `fib(38)` | Build 10.000 hàm nhỏ | Build lại sau khi sửa một hàm |
|---|---:|---:|---:|
| C (gcc) | 58 ms | 972 ms | 386 ms |
| Rust | 82 ms | 3.548 ms | 1.679 ms |
| Go | 160 ms | 1.840 ms | 1.503 ms |
| Graft | 216 ms | 262 ms | 65 ms |

Cột đầu đo bản build có tối ưu, hai cột sau đo bản build thường ngày, không tối ưu (Go chỉ có một
chế độ).

Về tốc độ chạy, C, Rust và Go đều nhanh hơn: cùng một bài toán, Graft có thể mất thời gian gấp tới 3,7
lần. Bộ tối ưu của các ngôn ngữ đó là thành quả của nhiều năm phát triển, còn Graft mới chỉ có vài
phép tối ưu đơn giản.

Về thời gian build, bài đo gồm toàn hàm rất nhỏ nằm chung một gói nên có lợi cho Graft. Dự án thật ở
các ngôn ngữ khác được chia thành nhiều gói, nhờ vậy sau mỗi lần sửa phải build lại ít hơn nhiều. Con
số 3 ms ở đầu trang là của `graft serve`, một tiến trình luôn chạy sẵn, nên không đem so với bảng này
được.

Với hầu hết dự án thật, bạn nên chọn một trong ba ngôn ngữ kia. Rust vừa nhanh vừa an toàn bộ nhớ, Go
dễ học và build cũng nhanh, còn C chạy được gần như ở mọi nơi. Graft dành cho việc thử nghiệm
xem một ngôn ngữ và AI có thể phối hợp với nhau ra sao.

## Khi AI dùng thử

Graft làm ra để cho AI viết, nên chúng tôi nhờ bốn AI (Claude Sonnet) dùng thử. Chưa AI nào từng thấy
Graft. Mỗi AI nhận trang mô tả ngôn ngữ, trình biên dịch và ba đề bài, chẳng hạn viết trình thông dịch
cho một ngôn ngữ kịch bản nhỏ, công cụ truy vấn file CSV hay bộ mô phỏng lập lịch. Tổng cộng các AI viết
khoảng 3.000 dòng. Tám trong mười hai chương trình biên dịch được ngay lần đầu, bốn chương trình còn lại
mỗi cái mắc một lỗi. Những lỗi đó đều do quy tắc của ngôn ngữ chặt hơn mức cần thiết, và chúng tôi đã nới
các quy tắc ấy. Các AI cũng chỉ ra những chỗ trang mô tả chưa nói rõ và những hàm còn thiếu.

Đây là một phép thử nhỏ, chỉ với một dòng mô hình và không so với ngôn ngữ nào khác. Nó cho thấy AI có thể
học Graft từ một trang tài liệu, và chỉ dừng ở đó.

## Những gì còn thiếu

Graft chưa có hệ thống gói, nên một chương trình chỉ gồm code của chính nó và thư viện đi kèm. Ngôn ngữ
chưa có luồng, chưa có hàm mạng, chưa có closure, và số nguyên chỉ có loại 64 bit. macOS và ARM chưa
được hỗ trợ. Ngoài trình soạn thảo nhỏ đi kèm thì chưa có phần mở rộng cho các editor khác, và cũng chưa
có bản compiler dựng sẵn để tải về.

Graft được thiết kế và viết bằng Claude Code, dưới sự định hướng của
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), và phát hành theo [giấy phép MIT](../LICENSE).
