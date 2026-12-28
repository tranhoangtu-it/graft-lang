# Graft

[English](../README.md) · [Mô tả ngôn ngữ (tiếng Anh)](language.md) · [Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md)

Graft là một ngôn ngữ lập trình biên dịch, dành cho những chương trình phần lớn do AI viết. Ý tưởng
bắt đầu từ một điều khó chịu ở Rust: chương trình chạy rất nhanh nhưng build lại lâu, trong khi AI
gần như sửa chỗ nào cũng phải build lại để xem đã đúng chưa.

Vì thế Graft được thiết kế để thời gian chờ đó ngắn nhất có thể. Khi sửa một hàm trong dự án có
10.000 hàm, chỉ khoảng 0,1 ms sau là biết có lỗi hay không, và khoảng 2 ms là có file chạy mới. Lỗi
được trả về dưới dạng JSON, nhiều lỗi có sẵn bản vá để AI áp dụng luôn. Graft tự sinh mã máy x86-64
cho Windows và Linux nên không cần đến LLVM hay linker của hệ thống.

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
phần đã mượn, vì vậy không cần khai báo lifetime như trong Rust.

Số nguyên khi tràn sẽ quay vòng. Nếu chia cho 0 hoặc truy cập ngoài mảng, chương trình dừng lại với
mã thoát 101.

## So với các ngôn ngữ khác

Các số dưới đây được đo ngày 28/12/2026 trên máy Windows 11 dùng Ryzen 7 7800X3D. Bạn có thể tự đo
lại bằng `benchmarks/compare.py`. Bảng đầy đủ và cách đo có trong
[README tiếng Anh](../README.md#how-it-compares).

| | Sửa 1 trong 10.000 hàm, ra file chạy mới | Dựng 10.000 hàm từ đầu | Chạy `fib(38)` |
|---|---:|---:|---:|
| **Graft** | **2,1 ms** (`graft serve`) | **336 ms** | 211 ms |
| C, gcc -O0 | 381 ms | 961 ms | 152 ms |
| C, gcc -O2 | | 3.228 ms | 45 ms |
| Rust, debug | 1.743 ms | 3.732 ms | 180 ms |
| Rust, `-O` | | 4.263 ms | 72 ms |
| Go | 1.529 ms | 1.585 ms | 142 ms |

Graft nhanh hơn hẳn ở khâu build, nhất là khi chỉ sửa một chỗ nhỏ. Một phần là nhờ `graft serve` chạy
thường trực và giữ sẵn dự án trong bộ nhớ; nếu mỗi lần lại mở một tiến trình mới thì mất 132 ms.

Đổi lại, chương trình build ra chạy chậm hơn. Tốc độ của nó ngang với C không tối ưu, có trường hợp
chậm hơn đến 1,4 lần, còn C và Rust khi bật tối ưu thì nhanh hơn Graft từ 1,2 đến 4,7 lần. Nếu bạn cần
chương trình chạy thật nhanh, hai ngôn ngữ đó vẫn là lựa chọn tốt hơn.

## Những gì còn thiếu

Graft chưa có số thực, các kiểu số nguyên khác ngoài 64 bit, generics, enum, module và hệ thống gói.
Chương trình chưa đọc được file hay dữ liệu nhập vào, chưa chạy được nhiều luồng, và chưa đặt được
`vec` hay `string` vào trong struct. macOS và ARM cũng chưa được hỗ trợ.

Graft được thiết kế và viết bằng Claude Code, dưới sự định hướng của
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), và phát hành theo [giấy phép MIT](../LICENSE).
