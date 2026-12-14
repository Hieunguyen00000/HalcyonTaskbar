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

Windows:

```text
cargo build --release
target\release\halcyon-taskbar.exe
```

Linux (cần `pkg-config`, `libasound2-dev`, `libdbus-1-dev`):

```text
cargo build --release
./target/release/halcyon-taskbar
```

- X11: cửa sổ `_NET_WM_WINDOW_TYPE_DOCK`, override-redirect, input shape rỗng (click xuyên), đặt theo `_NET_WORKAREA` / RandR.
- Wayland (KDE, Sway, Hyprland): `zwlr_layer_shell_v1`, vùng input rỗng, exclusive zone bằng bề dày thanh.
- GNOME Wayland không có layer-shell. Nếu có `DISPLAY` (XWayland) thì mở cửa sổ trong suốt thường. Nếu không, in một câu và thoát.
- Khay: StatusNotifierItem (`ksni`). Pause và Quit. Cửa sổ cài đặt vẽ cùng các hàng của portal.
- Cấu hình: `$XDG_CONFIG_HOME/halcyon-taskbar/config.json` (mặc định `~/.config/...`).
- Một phiên: khóa `flock` tại `$XDG_RUNTIME_DIR/halcyon-taskbar.lock`.
- Tự chạy: `./halcyon-taskbar --install-autostart` ghi `~/.config/autostart/halcyon-taskbar.desktop`. `--remove-autostart` xóa file đó.
- Âm thanh: ALSA (`default`), đóng khi im. Không dùng WASAPI.

macOS:

```text
cargo build --release
./target/release/halcyon-taskbar
```

CI cũng đóng gói `HalcyonTaskbar.app` universal (arm64 + x86_64). Bundle id là `com.hubertnguyen.halcyon-taskbar`, không phải danh tính Store.

- Cửa sổ không viền, trong suốt, không nhận chuột, nổi trên `visibleFrame` của từng `NSScreen` (sát Dock, kể cả nhiều màn hình).
- Status item trên menu bar: Settings, Pause, Quit.
- Cấu hình: `~/Library/Application Support/Halcyon Taskbar/config.json`.
- Một phiên: file lock cùng thư mục.
- Tự chạy: `--install-autostart` ghi LaunchAgent `~/Library/LaunchAgents/com.hubertnguyen.halcyon-taskbar.plist`. `--remove-autostart` xóa plist.
- Âm thanh: AudioQueue. `Drop` gọi `AudioQueueStop` và `AudioQueueDispose`.

Cập nhật: Windows vẫn chỉ nhận `halcyon-taskbar.exe`. macOS và Linux không bao giờ nhận file `.exe`. Asset của hai hệ đó (`halcyon-taskbar-macos.tar.gz`, `halcyon-taskbar-linux.tar.gz`) chỉ báo có bản mới và mở trang phát hành, không tự thay file đang chạy.

Chưa mở cửa sổ thật trên desktop Windows, macOS hay Linux trong môi trường build này. CI chỉ biên dịch và chạy test logic.

Chi tiết phần đã port, phần còn thiếu, bộ nhớ và cách đo: [docs/PARITY.md](docs/PARITY.md), [docs/MEMORY.md](docs/MEMORY.md).
