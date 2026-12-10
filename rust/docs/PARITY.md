# Đối chiếu với Halcyon Taskbar v5.5.0

Bản Rust nằm cạnh app C#. Không thay `AudioTaskbar.exe`, test C#, bộ cài, hay workflow phát hành.

## Đã có và đã chạy test (Linux, không cần desktop)

- `config.json` schema 56, comment, migrate, repo cũ.
- Mùa, thời tiết ngẫu nhiên, tàu, máy bay, đồng hồ cảnh.
- Khoét icon, free span, giữ layout khi UIA rơi tạm (Start / phím Windows).
- Bộ lọc UIA: giữ Start, khay, nút task; bỏ khung rộng hơn 60% thanh. Cùng luật với `TaskbarLayout.Probe`.
- Menu khay, bốn ngôn ngữ, độ tương phản khay, hotkey.
- F8 tắt hiệu ứng thì xin Restore nền gốc nhưng không Detach DLL. Thoát mới bỏ TAP. Bấm lại trong 350 ms bị bỏ qua.
- Chính sách SAC, crash-loop, CLSID và tên `VisualDiagConnection1` … `12`.
- Portal: wheel trên dropdown đóng chỉ cuộn bảng, không đổi lựa chọn; dropdown mở thì cuộn danh sách; thu «Cài đặt» không nhảy scroll về 0; đổi ngôn ngữ áp dụng ngay; đóng khi chưa lưu là Lưu / Không / Hủy.
- Đo chữ và thanh cuộn tối (track trùng nền bảng, thumb không phải xám hệ thống).
- Phối âm, FFT, mixer 256 mẫu, cache OGG xóa được.
- Updater: từ chối asset `AudioTaskbar*`, từ chối Store, chỉ ghi `halcyon-taskbar.exe.download` khi SHA-256 khớp.
- Vẽ đầy đủ hơn: cửa sổ nhà, cáp cầu, đèn sân ga, hành khách xuống/lên tàu. Chế độ `--simple` bỏ hành khách để so sánh.

## Host Windows (biên dịch được, chưa chạy trên desktop trong môi trường này)

- Overlay layered click-through, một DIB mỗi taskbar, `Drop` xóa HBITMAP/HDC.
- FPS thích ứng; ẩn hoặc khóa thì ngừng vẽ và thả cache trời.
- Mutex singleton giữ trong `run()` và `CloseHandle` khi vòng lặp thoát. Không còn `std::mem::forget`.
- `TapSession` gọi `InitializeXamlDiagnosticsEx` trên luồng STA (CoInitializeEx apartment), thử 12 endpoint, CLSID của TaskbarTap.dll. `Drop` gửi Restore, báo luồng dừng, `join`, rồi đóng event và mutex lease.
- Mỗi frame gọi probe UI Automation (`CoCreateInstance` CLSID_CUIAutomation, `FindAll` descendants) rồi `should_retain`. Con trỏ COM được `Release` trước khi hàm trả về. HWND con cũ vẫn được cộng thêm.
- Icon khay `Shell_NotifyIconW` và menu native từ `tray::top_level`. `Drop` gọi `NIM_DELETE`.
- Cửa sổ cài đặt tự vẽ: DPI `GetDpiForWindow` / `WM_DPICHANGED`, thanh cuộn tối, wheel, hộp thoại chưa lưu. `WM_DESTROY` giải phóng `PortalView`.
- WASAPI loopback đưa mẫu vào FFT và render client phát mixer khi `soundMasterVolume` > 0. Tắt hiệu ứng thì drop client (`Stop` + `Release` + `CoUninitialize`).
- Mục «Kiểm tra & cập nhật» tải `updateFeedUrl` bằng WinHTTP, chỉ khi asset là `halcyon-taskbar.exe` và SHA khớp thì ghi file `.download`. Không đè `AudioTaskbar.exe`. Feed trống thì không tải.

## Còn khác bản WinForms v5.5.0

Ma trận từng case C# nằm ở `docs/COVERAGE.md`. Trên 1261 case portable: **920 covered, 0 partial, 341 na, 0 missing**. 341 case na cần cửa sổ WinForms, glyph GDI, `cmd.exe`, Authenticode, hoặc mutex kernel. Bản Rust **không** tương đương giao diện desktop.

- Bảng điều khiển là danh sách dọc tự vẽ, cùng các mục (khu vực, thời tiết, mùa, ngày đêm, ngôn ngữ, hotkey, ô kiểm, lưu, đóng, thoát), chưa phải bố cục thẻ và đo chữ GDI từng control của `PortalForm.cs`. 266 case text-fit và 36 case DPI WinForms được ghi **na** vì lý do đó. Công thức DPI từ 96 và «không cộng dồn» thì có test Rust.
- Nét vẽ gần hơn (cầu, nhà, hành khách) nhưng chưa phải từng path GDI+ trong `Scenery.cs`.
- Probe UIA vẫn chạy mỗi frame trong vòng vẽ. Chưa đo CPU trên desktop.
- Chưa chạy binary trên session Windows có Explorer, nên TAP, UIA, khay, portal, loa và overlay sống chưa được nhìn thấy. CI Windows chạy `cargo test` (logic) và build exe, không mở desktop.
- `enableAudio` vẫn bị host tắt lúc chạy, giống `TrayApp` v4/v5. Âm nền dùng `soundMasterVolume`.

## Từng hệ điều hành

| | Windows | macOS | Linux |
|---|---|---|---|
| Lõi cảnh, config, mùa, updater policy | Có, test | Cùng lõi, test | Cùng lõi, test |
| Overlay | Layered taskbar + TAP | Cửa sổ click-through trên `visibleFrame` | X11 dock hoặc layer-shell |
| Khay | `Shell_NotifyIconW` | Status item | StatusNotifierItem |
| Âm thanh | WASAPI | AudioQueue | ALSA |
| Một phiên | Mutex `Local\Hieunv1.AudioTaskbar.Singleton` | File lock | `flock` trong `XDG_RUNTIME_DIR` |
| Cấu hình | `%LOCALAPPDATA%\AudioTaskbar` | Application Support | `XDG_CONFIG_HOME` |
| Tự chạy | Không đổi so với host Windows hiện tại | LaunchAgent | `.desktop` autostart |
| Cập nhật | Cài `halcyon-taskbar.exe` | Chỉ báo, không tự thay | Chỉ báo, không tự thay |
| Đã nhìn trên desktop | Chưa | Chưa | Chưa |

GNOME Wayland không có layer-shell: host in câu hướng dẫn và, nếu có XWayland, dùng cửa sổ trong suốt thường. Công thức đặt thanh (Dock dưới/trái/phải/trên, autohide, hai màn hình, workarea) có test, không cần máy thật.

## Nhận dạng không đổi

Mutex, AppData `AudioTaskbar`, tên exe C#, package family `HubertNguyen.AudioTaskbar_z52jp6qfzprfp`, Store ID `9PMQLC03S8Z6`, CLSID TaskbarTap.
