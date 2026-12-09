# Bộ nhớ khi chạy lâu

## Sở hữu

| Tài nguyên | Giữ bởi | Thả khi nào |
|---|---|---|
| Buffer khung | `Diorama` | Đổi cỡ thì cấp lại đúng số byte. Monitor mất thì overlay bị drop. |
| Cache trời / danh lam | buffer thứ hai | Ẩn, khóa, đổi mùa/thời tiết/giờ/cỡ. |
| Hạt mưa, tuyết, mây | mảng cố định | Không `push` mỗi frame. |
| DIB / HDC / HBITMAP | `Dib` | `Drop`: `SelectObject` cũ, `DeleteObject`, `DeleteDC`. Không tạo DIB mỗi frame. |
| Mutex singleton | handle trong `run()` | `CloseHandle` khi vòng thông điệp kết thúc. Không `mem::forget`. |
| Lease TAP + event Restore/Apply | `OwnedHandle` trong `TapSession` | `Drop` sau khi đã `SetEvent` Restore và `join` luồng STA. |
| Luồng diagnostics | `JoinHandle` | Cờ `stop` rồi `join`. `CoUninitialize` cuối luồng. |
| COM UIA | `ComPtr` | `Release` (slot 2) trong `Drop`, kể cả khi probe lỗi giữa chừng. `CoUninitialize` trước khi probe trả về. |
| WASAPI | `AudioIo` / `Client` | `IAudioClient::Stop` rồi `Release`. Tắt hiệu ứng thì `audio = None`. |
| Icon khay | `TrayIcon` | `NIM_DELETE` trong `Drop`. Menu popup `DestroyMenu` sau `TrackPopupMenu`. |
| Portal | `Box<PortalView>` trong `GWLP_USERDATA` | `WM_DESTROY` lấy lại box và drop. |
| Thời tiết | một snapshot | Ghi đè. |
| Sét | tối đa 64 | Xóa đầu danh sách. |
| PCM OGG | `SampleCache` | `clear()` khi không còn dùng. |

## Đo

`cargo test` (25 test parity + 1 unit):

- 1500 frame cùng cỡ: `buffer_allocs <= 2`.
- Thu cache khi pause; bỏ monitor thì còn một surface.
- Sét ≤ 64 sau 5000 bước; device gate không mở lại sau lỗi.
- 50 lần ghi thời tiết vẫn một snapshot.
- Hành khách chỉ xuất hiện ở chế độ vẽ đầy đủ (so pixel với `--simple`).
- Wheel dropdown và thu mục không làm scroll về 0.

Chưa đo Working Set trên Windows vì binary chưa được chạy trong session desktop. Trên máy Windows: mở app, để vài giờ, tắt/bật F8, mở/đóng bảng cài đặt, restart Explorer, rồi xem Working set và handle trong Task Manager. Kỳ vọng không tăng sau khi cảnh đã ổn định.
