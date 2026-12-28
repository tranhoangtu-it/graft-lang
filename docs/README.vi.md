# Graft

[English](../README.md) · [Ngôn ngữ trong một trang (tiếng Anh)](language.md) · [Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md)

**Graft là một ngôn ngữ lập trình hệ thống nhỏ, xây quanh một vòng lặp: AI sửa code, compiler
trả lời, AI sửa tiếp.** Lỗi trả về dạng JSON kèm bản vá áp dụng được ngay. Sửa một hàm trong dự án
10.000 hàm thì khoảng 0,1 ms là biết lỗi và khoảng 2 ms là có file chạy mới. Compiler tự sinh mã máy
x86-64 cho Windows và Linux, không cần LLVM, linker hay thư viện ngoài nào.

> **Trạng thái: thử nghiệm, phiên bản 0.0.1.** Chưa có số thực, generics, module hay gói.

## Thử ngay

Cần [Rust](https://rustup.rs) để dựng compiler.

```console
$ cargo install --git https://github.com/tranhoangtu-it/graft-lang
$ git clone https://github.com/tranhoangtu-it/graft-lang && cd graft-lang
$ graft build samples/structs.gft -o structs.exe
$ graft ide samples/ide-demo
```

## Trông như thế nào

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

- **Chỉ một cách viết.** Một bộ định dạng, không tùy chọn. Văn bản trong git và cây cú pháp chuyển
  qua lại không mất gì.
- **Hiệu ứng nằm trong chữ ký.** `uses io` được kiểm tra; hàm không khai báo thì không in được gì.
- **Một chủ sở hữu, không GC, không lifetime.** `vec` và `string` được giải phóng khi chủ của nó hết
  phạm vi. Mượn chỉ tồn tại ở tham số nên không có tham chiếu treo.
- **Số học và chỉ số không có hành vi bất định.** Số nguyên bọc vòng; chia cho 0 và chỉ số sai làm
  chương trình dừng với mã 101.

## So sánh ngắn

Đo ngày 2026-12-28 trên Windows 11, Ryzen 7 7800X3D. Bảng đầy đủ, cách đo và các lưu ý ở
[README tiếng Anh](../README.md#compared-with-other-languages); chạy lại bằng `benchmarks/compare.py`.

| | Sửa 1 trong 10.000 hàm, ra file chạy mới | Dựng 10.000 hàm từ đầu | Chạy `fib(38)` |
|---|---:|---:|---:|
| **Graft** | **2,1 ms** (`graft serve`) | **336 ms** | 211 ms |
| C, gcc -O0 | 381 ms | 961 ms | 152 ms |
| C, gcc -O2 | | 3.228 ms | 45 ms |
| Rust, debug | 1.743 ms | 3.732 ms | 180 ms |
| Rust, `-O` | | 4.263 ms | 72 ms |
| Go | 1.529 ms | 1.585 ms | 142 ms |

Graft nhanh nhất ở vòng sửa và dựng. Chương trình dựng ra chạy ngang C không tối ưu hoặc chậm hơn tới 1,4 lần; C hoặc Rust có tối
ưu nhanh hơn từ 1,2 đến 4,7 lần. Nếu tốc độ chạy là quan trọng nhất, hãy dùng chúng.
