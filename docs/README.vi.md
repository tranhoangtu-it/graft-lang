<p align="center">
  <img src="assets/banner.svg" alt="Graft: ngôn ngữ biên dịch cho những chương trình do AI viết" width="100%">
</p>

<p align="center">
  <a href="../README.md">English</a> ·
  <a href="#bắt-đầu">Bắt đầu</a> ·
  <a href="language.md">Mô tả ngôn ngữ (tiếng Anh)</a> ·
  <a href="cookbook">Sách công thức</a> ·
  <a href="protocol.md">Giao thức</a> ·
  <a href="#so-sánh">Số đo</a>
</p>

Graft là một ngôn ngữ biên dịch để viết chương trình dòng lệnh, máy chủ và những công cụ nhỏ khác. Nó đọc
Rust thông thường và hiểu đúng như Rust hiểu, đồng thời cho phép bỏ bớt nhiều thứ Rust đòi hỏi: các dòng
`use`, phần lớn dấu mượn và lệnh sao chép, `.iter()` và `.collect()`, kiểu của biến. Một chương trình vài
dòng thành file chạy cho Windows hoặc Linux sau vài mili giây, không cần cài thêm gì.

Graft được làm cho những chương trình phần lớn do AI viết. AI làm việc theo từng bước nhỏ: sửa một chỗ,
xem chương trình còn biên dịch được không, rồi sửa tiếp. Graft cố rút ngắn từng bước đó. Khi sửa một hàm
trong dự án có 10.000 hàm nhỏ, khoảng 0,1 ms sau là biết có lỗi hay không, và khoảng 3 ms là có file chạy
mới. Lỗi thường đi kèm bản vá để sửa nó, còn những chỗ đã rõ ý, chẳng hạn thiếu một chữ `mut`, thì không
làm dừng việc biên dịch.

```rust
struct Note { id: i64, text: string }

fn main() {
    let mut notes: vec<Note> = [];
    serve(
        "127.0.0.1:8080",
        |req| match (req.method, req.path) {
            ("GET", "/notes") => json(to_json(notes)),
            ("POST", "/notes") => {
                notes.push(Note { id: notes.len() + 1, text: req.body });
                json(to_json(notes)).with_status(201)
            }
            _ => not_found(),
        },
    );
}
```

Chạy nó bằng `graft run --hot notes.gft`, sửa câu trả lời trong lúc nó đang chạy rồi lưu lại, và yêu cầu
kế tiếp nhận được câu trả lời mới. Các ghi chú đã có vẫn còn đó.

> [!NOTE]
> Đây là phiên bản 1.0 của một ngôn ngữ còn trẻ. Các chương trình trong [sách công thức](cookbook) và
> thư mục [samples](../samples) cho thấy hôm nay nó làm được gì, còn mục [Còn thiếu gì](#còn-thiếu-gì)
> nói rõ nó chưa làm được gì.

## Bắt đầu

Trên Windows, trong PowerShell:

```powershell
irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
```

Trên Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.sh | sh
```

Cả hai lệnh đều lấy [bản phát hành](https://github.com/tranhoangtu-it/graft-lang/releases/latest) mới
nhất, kiểm tra mã SHA-256 rồi đặt một file chạy vào thư mục của bạn, không cần quyền quản trị. File chưa
được ký số nên lần đầu chạy Windows có thể hỏi lại. Nếu đã có [Rust](https://rustup.rs), bạn cũng có thể
tự build bằng lệnh `cargo install --git https://github.com/tranhoangtu-it/graft-lang`.

```console
$ graft new hello                          # một dự án có sẵn bài kiểm thử
$ cd hello
$ graft run                                # biên dịch và chạy trong một bước
$ graft test                               # chạy các bài kiểm thử
$ graft run --hot                          # để nó chạy trong lúc bạn sửa
$ graft build --release                    # file chạy có tối ưu
$ graft build --target linux               # file chạy cho Linux, kể cả khi đang ở Windows
$ graft guide                              # cả ngôn ngữ trên một trang, không cần mạng
```

Với trình soạn thảo có máy chủ ngôn ngữ `graft lsp` và một tiện ích cho VS Code trong
[`editors/vscode`](../editors/vscode). Lệnh `graft ide` mở một trình soạn thảo nhỏ ngay trong trình duyệt,
kiểm tra code trong lúc bạn gõ và đưa ra đúng những cách sửa mà một agent sẽ nhận được:

<p align="center">
  <img src="ide/error-and-fix.png" alt="Graft IDE gạch chân một tên hàm gõ sai và gợi ý cách sửa" width="85%">
</p>

## Ngôn ngữ

Ai từng thấy Rust sẽ thấy mọi thứ ở đây quen thuộc, chỉ ngắn hơn. Chương trình sau in ra những từ xuất
hiện nhiều nhất trong các file được đưa cho nó:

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

Danh sách có sẵn những hàm mà ở nơi khác thuộc về iterator, một giá trị được cho hàm mượn mà không cần
đánh dấu, và `main` lúc nào cũng được in. Mọi hàm khác có in ra màn hình hay đọc file đều ghi `uses io`
ở dòng khai báo, và hàm nào gọi chúng cũng vậy, nên chỉ nhìn dòng khai báo là biết `count` không làm cả
hai việc đó.

Bộ nhớ được quản lý mà không cần bộ thu gom rác. Một `vec`, một `map` hay một `string` thuộc về đúng một
biến, một trường hoặc một phần tử, và được giải phóng cùng với nó. Bạn có thể cho hàm đang gọi mượn nó,
hoặc làm việc trên một phần của nó dưới một cái tên khác trong một lúc, nhưng không thể cất một borrow vào
trong một giá trị khác. Rust cho phép điều đó nhờ lifetime. Graft bỏ sự linh hoạt ấy để ngôn ngữ nhỏ gọn.

Graft có struct, enum và tuple với `match`, lambda, hàm và kiểu generic, trait với `dyn` và `impl`,
iterator tự viết, `option` và `result` với `?` để xử lý lỗi. Thư viện lo phần chuỗi, danh sách, map, set,
hàng đợi, số nguyên 128 bit và số nguyên lớn tuỳ ý, toán học; ngoài ra còn có file và thư mục, chạy chương
trình khác, ngày giờ, luồng với kênh và khoá, socket, máy chủ và máy khách HTTP, và JSON đọc ghi thẳng
vào mọi kiểu mà không cần viết thêm dòng nào. Một thư mục là một dự án, trong đó mỗi file là một module;
`graft add` lấy một gói từ thư mục hoặc từ git, và `graft test` chạy những hàm có tên bắt đầu bằng `test_`.

Ai biết Rust cứ viết như vẫn viết. Bộ kiểm thử biên dịch 277 chương trình được viết bằng Rust và so
kết quả in ra với chính chương trình ấy khi `rustc` biên dịch. Một thư mục có `main.rs` và chỉ dùng thư
viện chuẩn thì chạy được nguyên trạng: `graft run đường/dẫn/tới/dự-án`. Chỗ nào Graft chưa biết điều Rust
có, trình biên dịch nói rõ và chỉ ra nên viết gì thay vào.

Số nguyên quay vòng khi tràn. Chia cho 0 hoặc đọc quá cuối danh sách làm chương trình dừng với mã thoát
101 và một thông báo có ghi dòng. Chỉ có một cách trình bày code, vì `graft fmt` không có tuỳ chọn nào.

[Mô tả ngôn ngữ](language.md) gói mọi thứ trong một trang, [bản hướng dẫn](guide.md) dài một phần tư
trang dành cho ai đã biết Rust, và [sách công thức](cookbook) có 53 chương trình hoàn chỉnh cho
những việc thường ngày.

## Dành cho agent

Chương trình dưới đây có một lỗi: hàm `greet` in ra một con số, mà trong Graft hàm nào in ra màn hình thì
phải nói rõ ở dòng khai báo. Với một chương trình muốn biết mọi lỗi, `--json` đưa ra lỗi kèm bản vá:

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

Phần `patch` ở cuối lỗi chính là cách sửa. Lưu nó thành `fix.json`, đưa lại cho Graft, và chương trình
biên dịch được:

```console
$ graft patch hello.gft fix.json

$ graft run hello.gft
7
```

Bản vá còn mang theo mã băm của đoạn code mà nó được viết cho. Nếu đoạn code ấy đã đổi trong lúc đó,
Graft từ chối áp dụng, và đó là điều xảy ra khi bạn gửi cùng một bản vá hai lần:

```console
$ graft patch hello.gft fix.json
error: op 0 (replace at `greet/effects`): E0902 stale patch: `greet` changed since this was
made for it: its hash is 5047fab97b7be7c9, not 146d649406d5561d; check or read the tree again,
and send several fixes of one check in one patch
```

Khi có nhiều lỗi, `graft fix hello.gft` tự làm cả vòng: áp dụng những cách sửa nó chắc chắn, kiểm tra
lại, và tiếp tục cho tới khi chỉ còn những lỗi cần người quyết định. Không có `--json` thì
`graft run hello.gft` đã in ngay số 7, và đọc `greet` như thể nó được khai báo với `uses io`.

Mở một tiến trình mới cho mỗi bước sẽ lâu hơn chính công việc, nên agent có thể dùng `graft serve`. Nó
giữ dự án trong bộ nhớ và nhận lệnh là những dòng JSON qua đầu vào chuẩn. Các con số nêu ở đầu trang được
đo theo cách này.

Một trợ lý biết Model Context Protocol, như Claude Code hay Cursor, dùng được Graft mà không cần biết
lệnh nào: `claude mcp add graft -- graft mcp` cho nó các công cụ để đọc về ngôn ngữ và để kiểm tra, chạy,
thử chương trình. Với các trợ lý khác có một [skill](agents/SKILL.md) và một
[đoạn văn cho `AGENTS.md`](agents/AGENTS-snippet.md), mà `graft new` đặt sẵn vào mỗi dự án mới.
[Trang giao thức](protocol.md) mô tả lỗi, bản vá, phiên làm việc và các công cụ.

## So sánh

C, Go và Rust là những ngôn ngữ trưởng thành, làm được nhiều hơn Graft rất nhiều, và Graft biên dịch
nhanh một phần vì nó làm ít việc hơn. Các con số dưới đây cho thấy nó được gì khi giữ mình nhỏ gọn và
phải đánh đổi gì.

Chúng được đo ngày 29/12/2026 trên một máy Windows 11 dùng Ryzen 7 7800X3D, với gcc 15.2, clang 22.1,
rustc 1.100 và Go 1.26. Bạn có thể đo lại bằng [`benchmarks/compare.py`](../benchmarks/compare.py); nó
làm mỗi việc nhiều lần và lấy lần nhanh nhất.

### Tốc độ chạy

Với `--release`, Graft chạy lâu bằng 0,5 đến 1,1 lần Go trên 12 chương trình này, và bằng 0,8 đến 2,7 lần so với ngôn ngữ nhanh nhất
trong bốn cột còn lại. Trình biên dịch của C và Rust làm nhiều hơn: chúng xử lý nhiều số cùng lúc và biết
nhiều cách viết lại một vòng lặp hơn hẳn, thấy rõ nhất ở phép nhân hai ma trận.

|  | C, gcc -O2 | C, clang -O2 | Rust, -O | Go | Graft --release |
| --- | --- | --- | --- | --- | --- |
| `fib(38)`, hàm tự gọi lại mình | 45 ms | 73 ms | 73 ms | 143 ms | 123 ms |
| phép tính trong vòng lặp | 650 ms | 372 ms | 458 ms | 541 ms | 521 ms |
| gọi hàm nhỏ trong vòng lặp | 573 ms | 538 ms | 448 ms | 581 ms | 614 ms |
| danh sách lớn dần và sàng số nguyên tố | 27 ms | 28 ms | 28 ms | 39 ms | 33 ms |
| tập Mandelbrot | 109 ms | 115 ms | 116 ms | 113 ms | 118 ms |
| các hành tinh hút nhau | 112 ms | 94 ms | 61 ms | 115 ms | 100 ms |
| nhân hai ma trận | 43 ms | 41 ms | 60 ms | 155 ms | 103 ms |
| cây có hai triệu nút | 101 ms | 100 ms | 110 ms | 58 ms | 56 ms |
| một triệu khoá trong map | – | – | 69 ms | 85 ms | 54 ms |
| sắp xếp hai triệu số rồi đếm | – | – | 75 ms | 161 ms | 135 ms |
| một đoạn văn 27 MB, ghép lại rồi đọc | 138 ms | 146 ms | 114 ms | 83 ms | 78 ms |
| sáu triệu byte đầu vào, tách ra rồi cộng | – | – | 16 ms | 51 ms | 26 ms |

Thư viện của C không có map, nên C để trống ở chỗ cần map. Mọi phiên bản của một chương trình đều làm
cùng một việc theo cùng một cách. Đây là những chương trình nhỏ, một chương trình lớn có thể cư xử khác
hẳn.

### Thời gian biên dịch

Đây là thứ Graft nhận lại. Dự án thử gồm 10.000 hàm nhỏ xíu trong một gói duy nhất, một kiểu dự án hợp
với Graft. Dự án thật ở các ngôn ngữ kia được chia thành nhiều gói hoặc crate, nên sau một thay đổi phải
biên dịch lại ít hơn nhiều.

| 10.000 hàm nhỏ | build từ đầu | sau khi sửa một hàm |
| --- | --- | --- |
| Graft | 273 ms | 94 ms |
| C, gcc -O0 | 981 ms | 341 ms |
| Go | 1.481 ms | 1.407 ms |
| Rust, bản debug | 3.432 ms | 1.617 ms |

Mọi con số trong bảng này đều tính cả thời gian khởi động trình biên dịch. `graft build` không giữ lại gì
giữa hai lần chạy và biên dịch cả dự án ở cả hai cột. Phần lớn chênh lệch là thời gian Windows quét những
file vừa được ghi. Con số 3 ms ở đầu trang đến từ `graft serve`, vốn nằm sẵn trong bộ nhớ giữa các lần
sửa, nên không so được với các số này. Thứ gần nhất để so là các máy chủ ngôn ngữ như rust-analyzer và
gopls, và chúng chưa được đo.

### Agent viết chương trình

Các agent (`claude-sonnet-5-6`) nhận tám bài thuộc loại hay gặp trong công việc, như tính tiền một
bãi giữ xe, luật của một bộ lọc gói tin, tìm kiếm theo mẫu hay các cửa sổ trên màn hình, và phải giải hết
bằng Graft, Rust hoặc Go, mỗi ngôn ngữ ba agent. Các agent viết Graft chưa từng thấy nó và được đưa
[bản hướng dẫn một trang](guide.md). Sau đó các chương trình được chạy với 82 bộ dữ liệu mà agent không
được thấy.

|  | chương trình đúng | biên dịch được ngay lần đầu | số dòng mỗi agent | token mỗi agent | thời gian mỗi agent |
| --- | --- | --- | --- | --- | --- |
| Graft | 24 trên 24 | 23 trên 24 | 863 | 64.566 | 179 s |
| Rust | 24 trên 24 | 24 trên 24 | 953 | 56.951 | 157 s |
| Go | 24 trên 24 | 24 trên 24 | 1.042 | 59.272 | 184 s |

Mọi chương trình ở cả ba ngôn ngữ đều cho kết quả đúng. Các agent viết Graft viết ít dòng nhất. Họ dùng
nhiều token và thời gian hơn các agent viết Rust, chủ yếu vì hai trong ba agent tự sinh dữ liệu lớn để
thử chương trình trước khi tin nó. Sau đó 24 chương trình mà các agent viết bằng Rust được đưa nguyên
văn cho Graft: tất cả đều biên dịch được và cho kết quả đúng trên cùng các bộ dữ liệu ấy. Đây là một thí
nghiệm nhỏ với một họ mô hình. Kịch bản, đề bài, các chương trình và kết quả nằm trong
[`benchmarks/agents`](../benchmarks/agents).

### Chọn ngôn ngữ

| | Graft | Rust | Go | C |
|---|---|---|---|---|
| Bộ nhớ | một chủ sở hữu, mượn không cần lifetime | sở hữu và lifetime | bộ thu gom rác | lập trình viên tự quản |
| Lỗi cho công cụ | JSON kèm bản vá | JSON kèm gợi ý | JSON | SARIF |
| Bộ tối ưu | của riêng nó, cho cả chương trình | LLVM | của riêng nó | GCC hoặc LLVM |
| Nền tảng | Windows và Linux trên x86-64 | gần như tất cả | gần như tất cả | hầu như mọi nơi |
| Thư viện | một thư viện chuẩn nhỏ | crates.io | thư viện chuẩn lớn và các module | hàng chục năm tích luỹ |
| Bản 1 | 2026 | 2015 | 2012 | thập niên 1970 |

Ba ngôn ngữ kia có nhiều năm sử dụng phía sau, chạy trên nhiều hệ thống hơn hẳn và có nhiều thư viện hơn
hẳn. Rust cho bạn tốc độ và an toàn bộ nhớ cùng lúc, Go học nhanh và biên dịch nhanh, còn C chạy ở hầu
như mọi nơi. Graft đáng thử khi một agent viết một công cụ hoặc một máy chủ nhỏ cho Windows hay Linux,
biên dịch nó hết lần này tới lần khác, và một thư viện chuẩn là đủ cho nó.

### Những dự án tương tự

Còn nhiều dự án khác đang tìm hiểu xem AI và ngôn ngữ lập trình hợp với nhau ra sao, và đều đáng xem:

- [Rattle](https://github.com/anthropics/rattle) của Anthropic cho phép chứng minh một chương trình làm
  đúng điều nó phải làm, xuống tận mã máy.
- [zerolang](https://github.com/vercel-labs/zerolang) của Vercel Labs là một bộ công cụ để agent viết
  thẳng mã máy từ một bản mô tả rồi cho kiểm tra lại.
- [MoonBit](https://www.moonbitlang.com) là một ngôn ngữ đa dụng có công cụ AI, biên dịch ra WebAssembly,
  JavaScript và mã máy. Nó trưởng thành hơn Graft nhiều.

## Kiểm thử

Bài kiểm thử quan trọng nhất so trình biên dịch với một bản cài đặt thứ hai, đơn giản hơn nhiều, của
chính ngôn ngữ: một trình thông dịch. Các chương trình ngẫu nhiên được sinh ra, biên dịch có và không có
`--release` rồi chạy, và kết quả in ra cùng mã thoát phải khớp với điều trình thông dịch nói. Lần chạy
dài gần nhất gồm 2.997 chương trình và không thấy khác biệt nào.

Phần đọc Rust thông thường cũng có trọng tài: 277 chương trình được biên dịch bởi cả `rustc` lẫn
Graft, và kết quả in ra phải giống nhau. Một bài kiểm thử khác áp các bản vá ngẫu nhiên lên một dự án,
trong đó có những bản đổi một kiểu mà các hàm khác phụ thuộc vào, rồi kiểm tra rằng bản build từng phần
cho ra đúng từng byte như bản build lại từ đầu.

Để biết các bài kiểm thử có phát hiện được một lỗi thật hay không, [`tests/faults.py`](../tests/faults.py)
cố tình làm hỏng trình biên dịch ở 146 chỗ, lần lượt từng chỗ một. Lần đầu làm việc này, khoảng
một nửa số lỗi cài vào không bị phát hiện. Số liệu của lần chạy gần nhất đang được đo.

Khoảng 400 bài kiểm thử chạy trên [Windows và Linux](../.github/workflows/ci.yml) mỗi khi `main`
thay đổi. Chúng cũng biên dịch các chương trình mẫu trong README này, trong bản hướng dẫn và trong mô tả
ngôn ngữ.

## Còn thiếu gì

Chưa hỗ trợ macOS và ARM. Chưa có trình gỡ lỗi với điểm dừng; tạm thời dùng `graft run --hot`, `dbg!` và
thông báo của lỗi lúc chạy. Chương trình cho Linux chưa có TLS, nên `https://` chỉ chạy trên Windows, nơi
hệ điều hành lo việc đó. Một borrow không cất được vào trong một giá trị, nên không có lifetime và cũng
không có những gì lifetime cho phép. Gói lấy từ thư mục và từ git vì chưa có kho gói trung tâm, và số gói
có sẵn còn ít như ở mọi ngôn ngữ mới. Mục [Limits](language.md#limits) liệt kê phần còn lại.

## Thông tin thêm

[Tài liệu thiết kế](superpowers/specs/2026-12-27-ai-native-language-design.md) giải thích các quyết định
đằng sau ngôn ngữ và giao thức. Nếu bạn muốn góp sức, hãy bắt đầu từ
[hướng dẫn đóng góp](../CONTRIBUTING.md).

Graft được thiết kế và viết cùng Claude Code, dưới sự dẫn dắt của
[Trần Hoàng Tú](https://github.com/tranhoangtu-it), và được phát hành theo [giấy phép MIT](../LICENSE).
