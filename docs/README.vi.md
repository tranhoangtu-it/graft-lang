# Graft

[English](../README.md) · [Mô tả ngôn ngữ (tiếng Anh)](language.md) · [Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md)

Graft là một ngôn ngữ lập trình biên dịch, dành cho những chương trình phần lớn do AI viết. AI
thường làm việc theo từng bước nhỏ: sửa một chỗ, xem chương trình còn biên dịch được không, rồi sửa
tiếp. Graft là một thử nghiệm nhằm rút ngắn từng bước đó.

Khi sửa một hàm trong dự án có 10.000 hàm, chỉ khoảng 0,1 ms sau là biết có lỗi hay không, và khoảng
2 ms là có file chạy mới. Lỗi được trả về dưới dạng JSON, nhiều lỗi có sẵn bản vá để AI áp dụng luôn.
Compiler tự sinh mã máy x86-64 cho Windows và Linux, không phụ thuộc thư viện ngoài nào.

Graft học được rất nhiều từ Rust. Cú pháp gần giống Rust, quy tắc sở hữu là bản đơn giản hóa của cùng
một ý tưởng, và chính compiler cũng được viết bằng Rust.

> [!NOTE]
> Đây mới là phiên bản thử nghiệm 0.0.1. Graft chưa có số thực, generics hay module, nên bạn có thể
> dùng thử cho biết, còn làm dự án thật thì chưa được.

## Cài đặt

Hiện chưa có bản dựng sẵn, bạn cần cài [Rust](https://rustup.rs) để build compiler. Build xong thì
không cần đến Rust nữa.

```console
$ cargo install --git https://github.com/tranhoangtu-it/graft-lang
$ git clone https://github.com/tranhoangtu-it/graft-lang && cd graft-lang
$ graft build samples/structs.gft -o structs.exe
$ graft ide samples/ide-demo
```

Lệnh cuối mở một trình soạn thảo nhỏ ngay trong trình duyệt. Nó kiểm tra code trong lúc bạn gõ, và
khi có lỗi sửa được tự động thì hiện nút để sửa luôn:

![Graft IDE gạch chân một tên hàm gõ sai và gợi ý cách sửa](ide/error-and-fix.png)

## Ngôn ngữ

Nếu từng xem qua code Rust, bạn sẽ thấy khá quen:

```rust
fn even_squares(n: i64) -> vec {
    let mut v = vec_new();
    let mut i = 0;
    while i < n {
        if i % 2 == 0 {
            v = vec_push(v, i * i);
        }
        i = i + 1;
    }
    return v;
}

fn main() uses io {
    let v = even_squares(10);
    print_text("so cuoi: ");
    print(v[len(v) - 1]);
}
```

Điểm khác rõ nhất là `uses io`. Hàm nào in ra màn hình đều phải ghi điều đó ở dòng khai báo, và hàm
gọi đến nó cũng vậy. Nhờ thế chỉ cần đọc dòng đầu là biết một hàm có in gì hay không.

Graft không có bộ gom rác. Mỗi `vec` hoặc `string` thuộc về một biến và được giải phóng khi biến đó
hết phạm vi. Bạn có thể cho hàm khác mượn trong lúc gọi, nhưng hàm đó không được giữ lại hay trả về
phần đã mượn. Rust làm được cả hai việc này nhờ lifetime; Graft bỏ bớt để ngôn ngữ được gọn.

Số nguyên khi tràn sẽ quay vòng. Nếu chia cho 0 hoặc truy cập ngoài mảng, chương trình dừng lại với
mã thoát 101.

## So với các ngôn ngữ khác

C, Go và Rust là những ngôn ngữ đã trưởng thành và làm được nhiều hơn Graft rất nhiều. Graft build
nhanh được chính là vì nó còn nhỏ và làm ít việc. Các số dưới đây cho thấy Graft được gì và mất gì
khi giữ mình nhỏ gọn như vậy.

Số liệu đo ngày 28/12/2026 trên máy Windows 11 dùng Ryzen 7 7800X3D. Bạn có thể tự đo lại bằng
`benchmarks/compare.py`; bảng đầy đủ hơn nằm trong [README tiếng Anh](../README.md#how-it-compares).

| | Chạy `fib(38)` | Build 10.000 hàm nhỏ | Build lại sau khi sửa một hàm |
|---|---:|---:|---:|
| C (gcc) | 45 ms | 961 ms | 381 ms |
| Rust | 72 ms | 3.732 ms | 1.743 ms |
| Go | 142 ms | 1.585 ms | 1.529 ms |
| Graft | 211 ms | 336 ms | 132 ms |

Cột đầu đo bản build có tối ưu, hai cột sau đo bản build thường ngày, không tối ưu (Go chỉ có một
chế độ).

Về tốc độ chạy, C, Rust và Go đều nhanh hơn: cùng một bài toán, Graft mất thời gian gấp 1,2 đến 4,7
lần. Bộ tối ưu của các ngôn ngữ đó là thành quả của nhiều năm phát triển, còn Graft mới chỉ có vài
phép tối ưu đơn giản.

Về thời gian build, bài đo gồm toàn hàm rất nhỏ nằm chung một gói nên có lợi cho Graft. Dự án thật ở
các ngôn ngữ khác được chia thành nhiều gói, nhờ vậy sau mỗi lần sửa phải build lại ít hơn nhiều. Con
số 2 ms ở đầu trang là của `graft serve`, một tiến trình luôn chạy sẵn, nên không đem so với bảng này
được.

Với hầu hết dự án thật, bạn nên chọn một trong ba ngôn ngữ kia. Rust vừa nhanh vừa an toàn bộ nhớ, Go
dễ học và build cũng nhanh, còn C chạy được gần như ở mọi nơi. Graft dành cho việc thử nghiệm
xem một ngôn ngữ và AI có thể phối hợp với nhau ra sao.

## Những gì còn thiếu

Graft chưa có số thực, các kiểu số nguyên khác ngoài 64 bit, generics, enum, module và hệ thống gói.
Chương trình chưa đọc được file hay dữ liệu nhập vào, chưa chạy được nhiều luồng, và chưa đặt được
`vec` hay `string` vào trong struct. macOS và ARM cũng chưa được hỗ trợ.

Graft được thiết kế và viết bằng Claude Code, dưới sự định hướng của
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), và phát hành theo [giấy phép MIT](../LICENSE).
