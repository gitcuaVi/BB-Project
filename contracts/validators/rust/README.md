# Rust contract validator

Validator Draft 2020-12 dùng chính `contracts/json-schema` và `contracts/fixtures`, gồm cả schema dùng chung và `$ref` giữa các schema top-level. Bật kiểm tra `format`, không tải schema qua HTTP hoặc file URI.

## Chạy

Từ repository root, với Rust 1.85 trở lên:

```sh
cargo run -p live-quiz-contract-validator --locked
cargo test -p live-quiz-contract-validator --locked
```

Lệnh không phụ thuộc working directory để tìm schema/fixture. Nó tìm mọi schema top-level, yêu cầu cả thư mục fixture `valid` và `invalid` có JSON, kiểm `expected_valid` khớp thư mục rồi đối chiếu kết quả validation. File không đọc/parse được, metadata sai, `$ref` không resolve được hoặc kết quả khác fixture đều trả exit code 1. Diagnostic chỉ nêu đường dẫn và kết quả, không in message fixture.

`cargo test --workspace` và CI `rust` chạy cùng bài kiểm tra. CI cũng chạy CLI khi schema, fixture, validator hoặc dependency Rust thay đổi.

## Windows GNU

Toolchain `x86_64-pc-windows-gnu` cần MinGW binutils có `as.exe` và `dlltool.exe` cùng các DLL của chúng trong `PATH`. `dlltool.exe` đi kèm Rust chưa đủ: nó gọi assembler ngoài process, nên thiếu `as.exe` sẽ báo `dlltool: CreateProcess`.

Có thể cài binutils từ [MSYS2](https://packages.msys2.org/packages/mingw-w64-x86_64-binutils), rồi thêm `mingw64/bin` của bản cài vào `PATH` cho process. Nếu thiếu GCC linker, dùng `rust-lld` đã có trong toolchain:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$rustCompiler = & rustup which rustc
$rustToolchain = Split-Path (Split-Path $rustCompiler -Parent) -Parent
$rustLibraryBin = Join-Path $rustToolchain 'lib/rustlib/x86_64-pc-windows-gnu/bin'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = Join-Path $rustLibraryBin 'rust-lld.exe'
as --version
dlltool --version
cargo run -p live-quiz-contract-validator --locked
```

Các biến trên chỉ áp dụng trong process hiện tại; không cần sửa cấu hình máy hoặc thêm đường dẫn tuyệt đối vào repository. Binaries tải tạm phục vụ kiểm thử local nằm dưới `target/tooling`, không đưa vào Git.

## Dependency

`jsonschema` 0.61.2 (`default-features = false`) cung cấp validator chuẩn và registry `$id` cho `$ref`. Tắt feature HTTP/file retrieval để chỉ dùng schema đã đăng ký local và tránh kéo HTTP/TLS vào tool kiểm contract. Dependency chỉ thuộc tool này; `crates/domain` và các runtime consumer không phụ thuộc nó. Phiên bản được quản lý ở workspace, khóa bằng `Cargo.lock`.

## Tài liệu liên quan

- [Contracts plan](../../PLAN.md)
- [Contracts README](../../README.md)
- [Rust standards](../../../docs/standards/RUST.md)
- [Module dependencies](../../../docs/architecture/MODULE_DEPENDENCIES.md)
