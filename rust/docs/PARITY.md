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

## Host Windows

- Overlay layered click-through, một DIB mỗi taskbar, `Drop` xóa HBITMAP/HDC.
- FPS thích ứng; ẩn hoặc khóa thì ngừng vẽ và thả cache trời.
- Mutex singleton giữ trong `run()` và `CloseHandle` khi vòng lặp thoát. Không còn `std::mem::forget`.
- `TapSession` gọi `InitializeXamlDiagnosticsEx` trên luồng STA (CoInitializeEx apartment), thử 12 endpoint, CLSID của TaskbarTap.dll. `Drop` gửi Restore, báo luồng dừng, `join`, rồi đóng event và mutex lease.
- Probe UI Automation khoảng mỗi 400 ms (`CoCreateInstance` CLSID_CUIAutomation, `FindAll` descendants) rồi `should_retain`. Con trỏ COM được `Release` trước khi hàm trả về. HWND con cũ vẫn được cộng thêm. `TaskbarCreated` gắn lại TAP khi pid Explorer đổi. Khóa phiên và resume thì ngừng hoặc vẽ lại. Mục tải lại config đọc `config.json`.
- Icon khay `Shell_NotifyIconW` và menu native từ `tray::top_level`. `Drop` gọi `NIM_DELETE`.
- Cửa sổ cài đặt tự vẽ: DPI `GetDpiForWindow` / `WM_DPICHANGED`, thanh cuộn tối, wheel, hộp thoại chưa lưu. `WM_DESTROY` giải phóng `PortalView`.
- WASAPI loopback đưa mẫu vào FFT và render client phát mixer khi `soundMasterVolume` > 0. Tắt hiệu ứng thì drop client (`Stop` + `Release` + `CoUninitialize`).
- Mục «Kiểm tra & cập nhật» tải `updateFeedUrl` bằng WinHTTP, chỉ khi asset là `halcyon-taskbar.exe` và SHA khớp thì ghi file `.download`. Không đè `AudioTaskbar.exe`. Feed trống thì không tải.

## Còn khác bản WinForms v5.5.0

Ma trận từng case C# nằm ở `docs/COVERAGE.md`. Trên 1261 case portable: **920 covered, 0 partial, 341 na, 0 missing**. 341 case na cần cửa sổ WinForms, glyph GDI, `cmd.exe`, Authenticode, hoặc mutex kernel. Bản Rust **không** tương đương giao diện desktop.

- Bảng điều khiển là danh sách dọc tự vẽ, cùng các mục (khu vực, thời tiết, mùa, ngày đêm, ngôn ngữ, hotkey, ô kiểm, lưu, đóng, thoát), chưa phải bố cục thẻ và đo chữ GDI từng control của `PortalForm.cs`. 266 case text-fit và 36 case DPI WinForms được ghi **na** vì lý do đó. Công thức DPI từ 96 và «không cộng dồn» thì có test Rust.
- Nét vẽ dùng tiny-skia: fill và stroke chống răng cưa, gradient 3 điểm, mặt trời và mặt trăng có quầng, vị trí tàu/mưa ở tọa độ thực, khung logic cao 48 px rồi scale theo bề dày taskbar (60 px là 125%, 72 px là 150%). Buffer đưa vào `UpdateLayeredWindow` là BGRA đã nhân alpha, nên nền taskbar không còn lọt qua bầu trời. Ảnh xếp chồng (C# trên, Rust dưới) và điểm số ở `docs/visual/`. Trên 1920×60, mean delta-E khoảng 10–18 và SSIM khoảng 0.08–0.58. Khoảng cách còn lại là đường nét: `Scenery.BuildFiller` của C# phủ kín nhà và cửa sổ, còn Rust vẫn là vài landmark và cột đèn. Chữ HUD chưa phải Segoe UI.
- Probe UIA chạy khoảng mỗi 400 ms khi thanh đổi kích thước, cùng nhịp `TaskbarLayoutProbe`, không còn mỗi frame. `UpdateLayeredWindow` chỉ chạy khi pixel hoặc vị trí đổi.
- `fe4290a` đã chạy trên laptop. F8 tắt rồi bật, chuột khay, và thứ tự cửa sổ được sửa ở host: overlay không còn topmost, được đặt ngay dưới taskbar, và `shown` được xóa khi ẩn. Khay xử lý trong `host_proc` vì Explorer dùng `SendMessage`. `blockWallpaper` có lớp nền đặc phía sau icon. Đổi thiết bị âm thanh dùng `IMMNotificationClient`. Cửa sổ cài đặt đọc đúng `regionMode` / `weatherPreview` / `season` và dùng chuỗi đã dịch.
- CI Windows chạy `cargo test` và `--smoke`: tạo/hủy overlay, đổi kích thước DIB 4000 lần, mở/đóng cửa sổ cài đặt, `WM_DPICHANGED`, `WM_DISPLAYCHANGE`, `TaskbarCreated`, rồi kiểm tra số GDI/USER không tăng. Không tiêm Explorer.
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
| Đã nhìn trên desktop | `396acb8` chạy và vẽ; bản mới hơn chỉ qua CI | Chưa | Chưa |

## Checklist chỉ làm được trên desktop thật

CI không có Explorer, loa, màn hình, hay giấc ngủ. Những mục sau cần một phiên Windows đã đăng nhập:

- Overlay nằm đúng trên taskbar, icon vẫn bấm được, F8 tắt hiệu ứng và Restore nền gốc, thoát thì trả nền.
- Khay do Explorer vẽ (không phải cửa sổ con của host): chuột phải ra menu, mở cài đặt, tải lại config, thoát.
- Restart Explorer: log `TaskbarCreated`, TAP gắn lại, overlay theo taskbar mới.
- Cắm/rút màn hình, đổi DPI, auto-hide, chuyển taskbar trái/trên/phải.
- Khóa máy (`Win+L`), ngủ/thức: vẽ dừng rồi chạy lại, RAM không tăng.
- Đổi thiết bị phát mặc định. Host chưa đăng ký `IMMNotificationClient`; WASAPI mở lúc bật âm và đóng khi tắt hiệu ứng. Đổi loa lúc đang phát cần kiểm tra bằng tai.
- So sánh CPU host và Explorer với bản C# trên cùng máy, cùng cảnh, ít nhất vài phút đứng yên và vài phút có mưa/tàu.
- Cập nhật: feed trỏ tới asset `halcyon-taskbar.exe` thì chỉ ghi file `.download`. Không đè `AudioTaskbar.exe`.

## Còn khác sau lần rà này

- Bảng cài đặt vẫn là danh sách tự vẽ, không phải thẻ WinForms. 341 case trong `COVERAGE.md` vẫn **na** vì cần control, glyph GDI, Authenticode, metadata `AudioTaskbar.exe`, hoặc `cmd.exe`. Không có case logic nào bị đánh **na** để né.
- Nét vẽ chống răng cưa và đã nhân alpha, nhưng chưa trùng từng path GDI+ và chưa vẽ chữ HUD bằng Segoe UI.
- Đổi thiết bị âm thanh không có callback. Đó là khoảng trống thật, không phải case đã bỏ qua trong ma trận C#.
- Profile release: `opt-level = "s"`, LTO, `codegen-units = 1`, `strip`, `panic = "unwind"` để hook panic vẫn ghi log và `Drop` vẫn chạy.

GNOME Wayland không có layer-shell: host in câu hướng dẫn và, nếu có XWayland, dùng cửa sổ trong suốt thường. Công thức đặt thanh (Dock dưới/trái/phải/trên, autohide, hai màn hình, workarea) có test, không cần máy thật.

## Nhận dạng không đổi

Mutex, AppData `AudioTaskbar`, tên exe C#, package family `HubertNguyen.AudioTaskbar_z52jp6qfzprfp`, Store ID `9PMQLC03S8Z6`, CLSID TaskbarTap.
