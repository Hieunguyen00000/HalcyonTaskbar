# Đối chiếu với Halcyon Taskbar v5.5.0

Bản Rust nhằm cùng hành vi với v5.5.0. Phần logic thuần có test. Phần vẽ là phần mềm (một buffer BGRA), không phải từng lời gọi GDI+ của `Diorama.cs` / `Scenery.cs`.

## Đã port và có test

- Cấu hình `config.json`: camelCase, comment `//` và `/* */`, dấu phẩy thừa, kẹp giá trị, schema 56, migrate v51–v56 (tàu 25 phút → 2, âm lượng về 0, Rome/Giza/Santorini → auto, repo cũ → `Hieunguyen00000/HalcyonTaskbar`).
- Mùa: cố định, Tự đổi mùa, Thực tế (ôn đới / nhiệt đới / nam bán cầu). Tuyết không vào mùa của vùng nhiệt đới.
- Thời tiết Ngẫu nhiên: hồ theo mùa, không lặp liền, đúng khoảng chờ, tuyết chỉ mùa đông.
- Tàu: Away → Approach → Alight → Board → Depart (chạy 84%, dừng ga 12%). Sân ga là khoảng trống rộng nhất.
- Máy bay: chỉ trên không (Climb, Cruise, Descent), không đường băng.
- Đồng hồ cảnh: cycle / real / day / night, đổi độ dài chu kỳ không nhảy giờ.
- Bố cục: khoét icon, free span, giữ layout khi UIA rơi tạm (mở Start / phím Windows).
- Khay: menu, bốn ngôn ngữ (vi, en, ja, zh-Hans), độ tương phản auto / plate / off, tỉ lệ ≥ 4,5:1.
- Phím tắt, kể cả `Ctrl+Alt+F8`. F8 chỉ ẩn overlay, không gỡ TAP. Thoát mới restore.
- Chính sách TAP: tái sử dụng v3, từ chối DLL cũ, Smart App Control, crash-loop 2 lần / 90 giây.
- Âm thanh: mức cảnh, tự phối, master không bị đụng, mixer khối 256 mẫu, thiết bị đóng sau 2 giây im, cache OGG giải mã rồi xóa được. File CC0 trong `src/Sounds/` được giải mã (lewton), không thêm âm có bản quyền.
- FFT  (phổ), thời tiết Open-Meteo (parse + cache một snapshot + chống nhảy IP 80 km).
- Cập nhật: semver, SHA-256, không tự cài asset `AudioTaskbar*.exe` của bản C# lên binary Rust. Bản Store không tự kiểm tra GitHub.
- Vẽ: trời theo giờ, mây, mưa, giông, tuyết, mùa, tàu, máy bay, xe/xe đạp, thuyền, chim, đom đóm, đèn phố, danh lam theo khu vực, cánh hoa Tokyo, đèn lồng Hội An, lửa cầu Rồng ~45 giây, lấp lánh tháp Eiffel.

## Đã có trên host Windows (biên dịch được, chưa chạy trên desktop trong môi trường này)

- Cửa sổ layered click-through (`WS_EX_LAYERED | TRANSPARENT | TOOLWINDOW | NOACTIVATE | TOPMOST`), đặt ngay sau `Shell_TrayWnd` / taskbar phụ.
- Một DIB section cho mỗi taskbar, chỉ tạo lại khi đổi kích thước, `Drop` thì xóa.
- FPS thích ứng: trần là `fps` (15–90); cảnh tĩnh giảm còn khoảng 1/4 (sàn 4); khóa máy, ẩn overlay hoặc fullscreen thì ngừng vẽ và thả cache trời.
- Mutex singleton và host lease.
- Hotkey toàn cục.
- Tìm `InitializeXamlDiagnosticsEx`. Nếu chưa gọi được an toàn thì ở chế độ khoét icon.

## Còn thiếu so với v5.5.0

- Bảng điều khiển WinForms (DPI, thanh cuộn tối, đo chữ). Rust có model cài đặt (ngôn ngữ áp dụng ngay, đóng khi chưa lưu: Lưu / Không / Hủy) nhưng chưa có cửa sổ portal đủ control.
- Icon khay Win32 và menu native. Cấu trúc menu đã test.
- Đo icon bằng UI Automation. Công thức giữ layout khi Start mở đã test; host Windows hiện chưa gọi UIA nên lần đầu vẫn là chế độ an toàn.
- Gọi thật `InitializeXamlDiagnosticsEx` (tên `VisualDiagConnection1..12`, CLSID, luồng STA giữ sống). Host chỉ nạp `Windows.UI.Xaml.dll` và kiểm tra export, rồi ở safe mode. DLL C++ không bị sửa.
- WASAPI loopback. FFT nhận mẫu khi có người đưa vào; chưa mở thiết bị thu.
- Phát ra loa bằng waveOut/WASAPI. Mixer và cổng đóng thiết bị đã test; host chưa mở device.
- Bộ cập nhật tải file và cài. Policy + kiểm SHA-256 đã có; không tải đè `AudioTaskbar.exe`.
- Bản vẽ không khớp từng pixel với GDI+ (cầu, nhà, hành khách xuống tàu được đơn giản hóa).
- `enableAudio` bị host tắt lúc chạy, giống `TrayApp` v4/v5, dù file config vẫn đọc được giá trị cũ.

## Nhận dạng không đổi

Mutex, AppData `AudioTaskbar`, tên exe C#, package family, Store ID, CLSID của TaskbarTap. Binary Rust không ghi manifest MSIX.
