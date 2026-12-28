# Bộ nhớ khi chạy lâu

## Sở hữu

| Tài nguyên | Giữ bởi | Thả khi nào |
|---|---|---|
| Buffer khung | `Diorama` | Đổi cỡ thì cấp lại đúng số byte. Monitor mất thì overlay bị drop. |
| Cache trời / danh lam | buffer thứ hai | Ẩn, khóa, đổi mùa/thời tiết/giờ/cỡ. |
| Hạt mưa, tuyết, mây | mảng cố định | Không `push` mỗi frame. |
| Khoảng trống tàu | `span_a` / `span_b` / `span_l` | Xóa rồi ghi lại. Không `Vec` mới mỗi frame. |
| Cutout icon | `Overlay.cutouts` | `mem::take` giữ capacity. |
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

`cargo test` trên Linux (40 test: 25 parity, 6 case C#, 8 bảng hành vi, 1 unit):

- 1500 frame cùng cỡ: `buffer_allocs <= 2`.
- 4000 frame, xen `release_static` và 100 lần mở config/portal. RSS Linux `/proc/self/status`: 3512 → 4928 KiB sau 400 frame khởi động, rồi 4928 → 4936 KiB (thêm 8 KiB) đến hết. Tăng thêm sau warmup không tiếp tục. `buffer_allocs = 1`. Ngưỡng test: tổng dưới 32 000 KiB và sau warmup dưới 8 000 KiB.
- Thu cache khi pause; bỏ monitor thì còn một surface.
- Sét ≤ 64 sau 5000 bước; device gate không mở lại sau lỗi.
- 50 lần ghi thời tiết vẫn một snapshot.
- Hành khách chỉ xuất hiện ở chế độ vẽ đầy đủ (so pixel với `--simple`).
- Wheel dropdown và thu mục không làm scroll về 0.
- Không còn `std::mem::forget`. Mutex singleton, lease TAP, DIB, COM và WASAPI đóng trong `Drop` hoặc cuối `run()`.

Working Set của process Windows không đo được: binary chưa chạy trong session desktop. Số RSS ở trên là tiến trình `cargo test` trên Linux, không phải `halcyon-taskbar.exe` trên Windows.
