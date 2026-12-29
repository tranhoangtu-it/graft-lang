# Graft

[English](../README.md) · [Mô tả ngôn ngữ (tiếng Anh)](language.md) · [Giao thức cho AI và công cụ (tiếng Anh)](protocol.md) · [Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md)

Graft là một ngôn ngữ lập trình biên dịch, dành cho những chương trình phần lớn do AI viết. AI
thường làm việc theo từng bước nhỏ: sửa một chỗ, xem chương trình còn biên dịch được không, rồi sửa
tiếp. Graft là một thử nghiệm nhằm rút ngắn từng bước đó.

Khi sửa một hàm trong dự án có 10.000 hàm nhỏ, chỉ khoảng 0,1 ms sau là biết có lỗi hay không, và
khoảng 3 ms là có file chạy mới. Nhiều lỗi có sẵn bản vá để áp dụng luôn, còn những chỗ đã rõ ý, chẳng
hạn thiếu một chữ `mut`, thì chương trình vẫn chạy bình thường. Trình biên dịch tự sinh mã máy x86-64 cho
Windows và Linux, không phụ thuộc thư viện ngoài nào.

Graft học được rất nhiều từ Rust. Nó đọc được phần lớn những gì có trong một chương trình Rust thông
thường và hiểu đúng như Rust hiểu, quy tắc sở hữu cũng lấy từ Rust nhưng đơn giản hơn, và trình biên dịch
được viết bằng Rust.

> [!NOTE]
> Đây mới là phiên bản thử nghiệm 0.0.1, dành cho ai muốn tìm hiểu xem một ngôn ngữ và AI có thể làm
> việc với nhau ra sao. Ngôn ngữ đã có đủ những gì một chương trình dòng lệnh thông
> thường cần đến, và trong thư mục [samples](../samples) có ba chương trình như vậy. Dù thế, Graft còn
> rất mới và vẫn có thể thay đổi.

## Cài đặt

Bạn tải trình biên dịch cho Windows hoặc Linux ở
[trang phát hành](https://github.com/tranhoangtu-it/graft-lang/releases/latest) rồi giải nén. Tất cả nằm
trong một file chạy, không cần cài thêm gì. File chưa được ký số nên lần đầu chạy Windows có thể hỏi lại.
Nếu đã có [Rust](https://rustup.rs), bạn cũng có thể tự build bằng lệnh
`cargo install --git https://github.com/tranhoangtu-it/graft-lang`.

Các lệnh dưới đây chạy được ngay trong thư mục vừa giải nén:

```console
$ graft run samples/wordcount.gft README.md
$ graft test samples/json
$ graft build samples/json -o json.exe --release
$ graft ide samples/csv-report
```

Bốn lệnh `graft` ở trên lần lượt chạy thử một chương trình, chạy các bài kiểm thử của một dự án,
tạo file chạy có tối ưu, và mở một trình soạn thảo nhỏ ngay trong trình duyệt. Nó kiểm tra code trong lúc bạn gõ, và
khi có lỗi sửa được tự động thì hiện nút để sửa luôn:

![Graft IDE gạch chân một tên hàm gõ sai và gợi ý cách sửa](ide/error-and-fix.png)

## Lỗi kèm bản vá

Chương trình dưới đây có một lỗi: hàm `greet` in ra màn hình, mà trong Graft hàm nào in ra màn hình thì
phải nói rõ ở dòng khai báo. Công cụ nào cần biết mọi lỗi thì dùng `--json`, lỗi sẽ kèm theo bản vá:

```console
$ cat hello.gft
fn greet(n: i64) {
    print(n);
}

fn main() uses io {
    greet(7);
}

$ graft check hello.gft --json
{"ok":false,"errors":1,"diagnostics":[{"code":"E0301","severity":"error",
 "message":"`greet` calls `print` which has effect `io`, but `greet` does not declare it",
 "file":"hello.gft","span":{"start":{"line":2,"col":5},"end":{"line":2,"col":13}},
 "node":"greet/body/0/expr",
 "fix":{"description":"declare effect `io` on `greet`","sure":true,
        "patch":[{"op":"replace","at":"greet/effects","expect_hash":"045edc2c665f4acf",
                  "expect_item":"146d649406d5561d","with":"uses io"}]}}]}
```

Phần `patch` ở cuối chính là cách sửa. AI chỉ cần gửi lại nguyên phần đó cho `graft patch` là chương
trình biên dịch được. Bản vá có ghi mã băm của đoạn code mà nó được viết cho; nếu đoạn đó đã đổi thì
Graft từ chối, nên không có chuyện sửa nhầm chỗ. Khi có nhiều lỗi, `graft fix` tự áp dụng những bản vá
chắc chắn đúng và chỉ để lại những lỗi cần người viết quyết định. Nếu không có `--json`, lệnh
`graft run hello.gft` in luôn ra số 7, kèm một dòng ghi chú rằng nó đã hiểu `greet` như thể có `uses io`.

## Ngôn ngữ

Nếu từng xem qua code Rust, bạn sẽ thấy quen, chỉ là ngắn hơn. Chương trình dưới đây đếm xem trong một
file, từ nào xuất hiện nhiều nhất:

```rust
fn count(text: &string) -> vec<(string, i64)> {
    let words = text.to_lower().words().filter(|w| w.is_letter());
    words.counts().entries().sorted_by_key(|(_, times)| -times)
}

fn main() -> result<unit, string> {
    for path in args() {
        print("{path}:");
        for (word, times) in count(read_file(path)?).take(3) { print("{times:>6}  {word}"); }
    }
    ok()
}
```

Danh sách có sẵn những hàm mà ở ngôn ngữ khác phải đi qua iterator, giá trị được cho mượn mà không cần
đánh dấu, và `main` lúc nào cũng được in. Những hàm khác, nếu in ra màn hình hoặc đọc file, thì ghi
`uses io` ở dòng khai báo, và hàm gọi đến nó cũng vậy. Nhờ thế chỉ cần đọc dòng đầu là biết `count` không
in gì và cũng không đọc file.

Graft không có bộ gom rác. Mỗi `vec`, `map` hoặc `string` thuộc về một biến, một trường hay một phần tử
và được giải phóng cùng với nơi chứa nó. Bạn có thể cho hàm khác mượn trong lúc gọi, hoặc đặt tên khác
cho một phần của nó để sửa cho tiện, nhưng không cất được phần mượn vào giá trị khác hay trả nó về. Rust
làm được cả hai việc này nhờ lifetime; Graft bỏ bớt để ngôn ngữ được gọn.

Ngôn ngữ có struct, enum và bộ giá trị đi với `match`, hàm viết tại chỗ, hàm và kiểu generic, cùng
`option` và `result` với dấu `?` để xử lý lỗi. Thư viện đi kèm lo phần chuỗi, danh sách, bảng tra, tập
hợp, hàng đợi, số nguyên lớn tùy ý, số học, toán và file. Mỗi thư mục là một dự án, mỗi file trong đó là
một module, và `graft test` chạy những hàm có tên bắt đầu bằng `test_`.

Ai biết Rust thì cứ viết như vẫn viết. Bộ kiểm thử biên dịch 51 chương trình vốn viết bằng Rust, trong đó
24 chương trình là lời giải của những AI chưa từng nghe đến Graft, rồi so kết quả in ra với cùng chương
trình đó do `rustc` biên dịch. Trait object, macro và iterator tự viết, lifetime trong cấu trúc dữ liệu và
đa luồng thì chưa có; gặp những thứ đó, trình biên dịch báo rõ là nó chưa biết.

Số nguyên khi tràn sẽ quay vòng. Nếu chia cho 0 hoặc truy cập ngoài danh sách, chương trình dừng lại với
mã thoát 101 và cho biết lỗi nằm ở dòng nào.

## So với các ngôn ngữ khác

C, Go và Rust là những ngôn ngữ đã phát triển nhiều năm và làm được nhiều hơn Graft rất nhiều. Graft
build nhanh được chính là vì nó còn nhỏ và làm ít việc. Các số dưới đây cho thấy Graft được gì và mất gì
khi chọn cách làm nhỏ gọn như vậy.

Số liệu đo ngày 29/12/2026 trên máy Windows 11 dùng Ryzen 7 7800X3D. Bạn có thể tự đo lại bằng
`benchmarks/compare.py`; bảng đầy đủ hơn nằm trong [README tiếng Anh](../README.md#how-it-compares).

| | Chạy `fib(38)` | Build 10.000 hàm nhỏ, mọi file đều đổi | Build khi chỉ sửa một hàm |
|---|---:|---:|---:|
| C (gcc) | 47 ms | 1.042 ms | 369 ms |
| Rust | 76 ms | 3.572 ms | 1.782 ms |
| Go | 147 ms | 1.592 ms | 1.570 ms |
| Graft | 218 ms | 266 ms | 81 ms |

Cột đầu đo bản build có tối ưu, hai cột sau đo bản build thường ngày, không tối ưu (Go chỉ có một
chế độ).

Về tốc độ chạy, C, Rust và Go đều nhanh hơn: với sáu chương trình đã đo, Graft mất thời gian gấp từ một
lần rưỡi đến năm lần so với ngôn ngữ nhanh nhất. Bộ tối ưu của các ngôn ngữ đó là thành quả của nhiều năm phát triển, còn Graft mới chỉ có vài
phép tối ưu đơn giản.

Về thời gian build, bài đo gồm toàn hàm rất nhỏ nằm chung một gói nên có lợi cho Graft. Dự án thật ở
các ngôn ngữ khác được chia thành nhiều gói, nhờ vậy sau mỗi lần sửa phải build lại ít hơn nhiều. Lệnh
`graft build` không giữ lại gì giữa hai lần chạy nên ở cả hai cột nó đều build toàn bộ; phần chênh lệch
chủ yếu là thời gian Windows quét những file vừa ghi. Con số 3 ms ở đầu trang là của `graft serve`, một
tiến trình luôn chạy sẵn, nên không đem so với bảng này được.

Với hầu hết dự án thật, bạn nên chọn một trong ba ngôn ngữ kia. Rust vừa nhanh vừa an toàn bộ nhớ, Go
dễ học và build cũng nhanh, còn C chạy được gần như ở mọi nơi. Graft là nơi để thử xem một ngôn ngữ và
AI có thể phối hợp với nhau ra sao.

## Khi AI dùng thử

Graft làm ra để cho AI viết, nên chúng tôi nhờ bốn AI (Claude Sonnet) dùng thử. Trước đó chưa AI nào
biết đến Graft. Mỗi AI nhận trang mô tả ngôn ngữ, trình biên dịch và ba đề bài, chẳng hạn viết trình
thông dịch cho một ngôn ngữ kịch bản nhỏ, công cụ truy vấn file CSV hay bộ mô phỏng xếp lịch công việc.
Tổng cộng các AI viết khoảng 3.300 dòng. Tám trong mười hai chương trình biên dịch được ngay lần đầu, bốn chương trình còn lại
mỗi cái mắc một lỗi. Những lỗi đó đều do quy tắc của ngôn ngữ chặt hơn mức cần thiết, và chúng tôi đã nới
các quy tắc ấy. Các AI cũng chỉ ra những chỗ trang mô tả chưa nói rõ và những hàm còn thiếu.

Đây là một phép thử nhỏ, chỉ với một dòng mô hình và không so với ngôn ngữ nào khác. Một trong bốn AI viết
tiếp một chương trình đã có, ba AI còn lại chỉ có trang mô tả. Kết quả cho thấy AI có thể học Graft từ một trang tài liệu, ngoài ra chưa nói lên điều gì khác.

## Những gì còn thiếu

Graft chưa có hệ thống gói, nên một chương trình chỉ gồm code của chính nó và thư viện đi kèm. Ngôn ngữ
chưa có đa luồng, chưa có thư viện mạng, chưa có trait object và macro. macOS và ARM chưa được hỗ trợ.
Ngoài trình soạn thảo nhỏ đi kèm thì chưa có phần mở rộng cho các trình soạn thảo khác.

Graft được thiết kế và viết bằng Claude Code, dưới sự định hướng của
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), và phát hành theo [giấy phép MIT](../LICENSE).
