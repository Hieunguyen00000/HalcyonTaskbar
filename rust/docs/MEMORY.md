# Bộ nhớ khi chạy lâu

Ứng dụng ở trên taskbar nhiều giờ. Mục tiêu: không tăng handle, thread, hay RAM không giới hạn qua thời tiết, đổi config, Explorer khởi động lại, mở/đóng bảng cài đặt.

## Cách sở hữu

| Tài nguyên | Ai giữ | Khi nào thả |
|---|---|---|
| Buffer khung BGRA | `Diorama`, đúng một cái theo kích thước taskbar | Đổi kích thước thì cấp lại đúng số byte (`Vec` mới, không cộng dồn). Monitor biến mất thì `Overlay`/`Diorama` bị drop. |
| Cache trời, núi, danh lam | buffer thứ hai trong `Diorama` | Thả khi ẩn, khóa máy, hoặc đổi mùa / thời tiết / giờ (lượng tử 15 phút cảnh) / kích thước. Không giữ lịch sử frame. |
| Hạt mưa, tuyết, mây, chim | mảng cố định, cập nhật tại chỗ | Sống cùng `Diorama`, không `push` mỗi frame. |
| DIB / HDC / HBITMAP (Windows) | `Dib` trong overlay | `ensure` chỉ tạo lại khi rộng/cao đổi. `Drop` gọi `SelectObject` + `DeleteObject` + `DeleteDC`. Không `CreateDIBSection` mỗi frame. |
| Thời tiết | một `WeatherSnapshot` | Lần fetch sau ghi đè. File cache là một JSON, không nối thêm. |
| Sét | tối đa 64 cú | Phần tử cũ bị xóa đầu danh sách. |
| Âm thanh | mixer khối 256, một device | Gain 0 thì không render nguồn. Device đóng sau 2 giây im. PCM OGG xóa khi `SampleCache::clear`. Lỗi mở device thì không thử lại. |
| Ngôn ngữ | bảng dịch tĩnh (`OnceLock`) | Không nhân bản theo lần mở portal. |
| TAP | mutex lease + sự kiện named | Thoát thì `CloseHandle` lease. DLL (C++) tự restore khi lease mất. |

Không có cache tĩnh toàn cục cho bitmap. Không có thread layout probe trong bản Rust (UIA chưa gắn), nên không có thread bị rò.

## Đo trong repo

`cargo test` gồm:

- `renderer_reuses_one_buffer_and_drops_the_static_cache` — sau khi kích thước ổn định, `buffer_allocs` không tăng; `release_static` đưa cache về 0.
- `soak_frames_do_not_grow_the_buffer` — 1500 frame cùng cỡ, `buffer_allocs <= 2`, cache trời dựng lại dưới 8 lần, capacity không vượt một framebuffer.
- `surfaces_drop_when_a_monitor_leaves_and_pause_releases_caches` — bỏ monitor thì còn một surface; pause thì cache tĩnh = 0.
- `lightning_list_and_audio_device_stay_bounded` — sét ≤ 64 sau 5000 bước; device không mở lại sau khi fail.
- `weather_codes_cache_and_forecast_shape` — 50 lần ghi vẫn một snapshot.
- `cc0_rain_ogg_decodes_and_the_cache_can_be_dropped` — giải mã `src/Sounds/rain.ogg` rồi `clear`.

Chưa đo bằng công cụ Windows (VMMap, `GetProcessHandleCount`) vì môi trường build không có desktop Windows. Trên máy Windows, cách kiểm tra thêm:

1. Chạy `halcyon-taskbar.exe` vài giờ, đổi thời tiết và mở/đóng portal (khi có).
2. Task Manager: Working set không leo thang sau khi cảnh đã ổn định.
3. Restart Explorer: số overlay bằng số taskbar, không tăng sau mỗi lần.
4. Tắt hiệu ứng (F8): cache trời được thả; bật lại thì cấp lại một lần.

`ResourceLedger::bounded` ghi trần thiết kế: ≤ 16 buffer, ≤ 1 device âm thanh, ≤ 4 thread, ≤ 1 snapshot thời tiết, ≤ 64 sét.
