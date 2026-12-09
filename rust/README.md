# Halcyon Taskbar — bản Rust (song song với v5.5.0)

Đây là bản viết lại bằng Rust, **không thay** ứng dụng C# đã phát hành (`AudioTaskbar.exe`, .NET 8 WinForms). Mã C#, test, bộ cài và workflow phát hành giữ nguyên.

Tên hiển thị vẫn là **Halcyon Taskbar**. Danh tính Microsoft Store không đổi và không được ghi đè:

- Package name: `HubertNguyen.AudioTaskbar`
- Package family name: `HubertNguyen.AudioTaskbar_z52jp6qfzprfp`
- Store ID: `9PMQLC03S8Z6`

File thực thi Rust tên `halcyon-taskbar` để không đè lên `AudioTaskbar.exe`. Mutex singleton dùng cùng tên `Local\Hieunv1.AudioTaskbar.Singleton`, nên chỉ một tiến trình (bản C# hoặc bản Rust) giữ taskbar.

## TaskbarTap.dll

DLL native **giữ nguyên bản C++** trong `src/TaskbarTap/`. Không viết lại bằng Rust.

Lý do: DLL chạy **bên trong** `explorer.exe`, vá `BackgroundFill` / `BackgroundStroke` bằng Opacity và trả lại đúng giá trị đã đọc (`GetPropertyValuesChain`). Mọi lệnh XAML phải chạy trên luồng UI (cửa sổ message-only), không được gọi từ worker. Viết lại dễ làm Explorer crash. Host Rust không dùng `CreateRemoteThread` và không cần Administrator. Khi thoát, host thả mutex `Local\AudioTaskbar.Tap.HostLease` để DLL tự khôi phục taskbar nếu tiến trình chết.

## Chạy

```text
cargo test
cargo run -- --render frame.bmp --preview storm --hour 18 --region tokyo
```

Trên Windows:

```text
cargo build --release
target\release\halcyon-taskbar.exe
```

Môi trường Linux chỉ chạy test và `--render`. Cửa sổ taskbar chưa được kiểm tra bằng mắt trên Windows trong lần port này.

Chi tiết phần đã port, phần còn thiếu, bộ nhớ và cách đo: [docs/PARITY.md](docs/PARITY.md), [docs/MEMORY.md](docs/MEMORY.md).
