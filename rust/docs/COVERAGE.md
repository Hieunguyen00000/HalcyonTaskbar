# Ma trận phủ test C# → Rust

Nguồn tên case: `tests.trx` CI Windows, workflow `release`, run `48257497285`, commit `90ff278`: **1261 passed, 0 failed, 0 skipped** (portable, không có `StoreBuild=true`).

Một case là **covered** khi test Rust khẳng định cùng đầu vào và cùng kết quả (từng hàng InlineData). **na** chỉ khi khẳng định đó cần control WinForms, đo font GDI, đối tượng kernel Windows, Authenticode, metadata `AudioTaskbar.exe`, hoặc chạy `cmd.exe` để đổi exe. **partial** và **missing** phải là 0 với mọi case thuần logic.

| Lớp | Số case | covered | partial | na | missing |
|---|---:|---:|---:|---:|---:|
| PortalTextFitTests | 266 | 0 | 0 | 266 | 0 |
| SeasonWeatherCycleTests | 101 | 101 | 0 | 0 | 0 |
| UpdaterTests | 78 | 78 | 0 | 0 | 0 |
| WeatherTests | 76 | 76 | 0 | 0 | 0 |
| ConfigTests | 63 | 63 | 0 | 0 | 0 |
| LanguageTests | 47 | 43 | 0 | 4 | 0 |
| SceneTests | 43 | 43 | 0 | 0 | 0 |
| TaskbarRestoreTests | 41 | 41 | 0 | 0 | 0 |
| TrayContrastTests | 40 | 39 | 0 | 1 | 0 |
| PortalDpiTests | 36 | 0 | 0 | 36 | 0 |
| PortalScrollBarTests | 36 | 32 | 0 | 4 | 0 |
| AmbientSoundTests | 35 | 35 | 0 | 0 | 0 |
| CycleTests | 29 | 29 | 0 | 0 | 0 |
| SigningPrepTests | 28 | 16 | 0 | 12 | 0 |
| HotkeyTests | 27 | 27 | 0 | 0 | 0 |
| StarryNightTests | 24 | 24 | 0 | 0 | 0 |
| ModeTests | 22 | 22 | 0 | 0 | 0 |
| V54ConfigTests | 22 | 22 | 0 | 0 | 0 |
| PortalFormV54Tests | 21 | 10 | 0 | 11 | 0 |
| StorePackagingTests | 18 | 17 | 0 | 1 | 0 |
| TapSafetyTests | 18 | 18 | 0 | 0 | 0 |
| TransitRenderTests | 18 | 18 | 0 | 0 | 0 |
| LayoutTests | 16 | 16 | 0 | 0 | 0 |
| PortableUpdateTests | 16 | 14 | 0 | 2 | 0 |
| TransitCycleTests | 16 | 16 | 0 | 0 | 0 |
| TrayMenuTests | 16 | 16 | 0 | 0 | 0 |
| LightningSyncTests | 14 | 14 | 0 | 0 | 0 |
| DisplayNameTests | 13 | 13 | 0 | 0 | 0 |
| StartMenuLayoutTests | 12 | 12 | 0 | 0 | 0 |
| TransitConfigTests | 12 | 12 | 0 | 0 | 0 |
| SceneryV54Tests | 11 | 11 | 0 | 0 | 0 |
| TaskbarExitRestoreTests | 11 | 7 | 0 | 4 | 0 |
| SecondaryStartLayoutTests | 10 | 10 | 0 | 0 | 0 |
| SoundMixTests | 9 | 9 | 0 | 0 | 0 |
| TaskbarPersonalizeTests | 8 | 8 | 0 | 0 | 0 |
| NoRunwayRoadTests | 4 | 4 | 0 | 0 | 0 |
| PortalLayoutTests | 4 | 4 | 0 | 0 | 0 |

**Tổng 1261:** covered **920**, partial **0**, na **341**, missing **0**.

## Việc đã sửa khi hàng C# lệch Rust

- `classify`: bản phát hành không mới hơn thì là `UpToDate` trước khi xét tên asset. Asset `AudioTaskbar*` mới hơn vẫn `NoCompatibleAsset`. Không cài `AudioTaskbar.exe`.
- `parse_latest_json` nhận khóa phụ, URL tương đối, alias `checksum`, và từ chối SHA không phải hex.
- `decide_install` từ chối khi thiếu SHA dù chưa tải byte.
- `cycle_label` dùng chuỗi `Minutes` / `Seconds` của ngôn ngữ đang chọn, không luôn là tiếng Việt.
- `Lang.Use`: `set` bên trong guard không còn sau khi guard kết thúc.
- Thanh cuộn tối: hover `Mix(border, sub, 0.58)`, kéo `0.85`. `is_system_light` thêm `R - min(G, B) < 12`.
- Thời tiết: nhãn tiếng Việt/Anh, `fetch_safe` (HTTP, timeout, JSON hỏng, cache hỏng, giữ snapshot cũ), `runtime_weather` / `runtime_season` không ghi ra file.
- Footer ba nút, gộp taskbar phụ, cổng khôi phục TAP và thứ tự handback được thêm cho khớp số của C#.

## Vẫn na

- `PortalTextFitTests` 266 và `PortalDpiTests` 36: đo `GetPreferredSize` / `TextRenderer` trên cây control WinForms.
- `LanguageTests.A_live_switch_lays_out_exactly_like_a_panel_opened_in_that_language` (4): chiều rộng thẻ và cột nhãn của cửa sổ WinForms.
- `PortalScrollBarTests.DrawToBitmap_*` (4): đếm pixel `DrawToBitmap`. Màu bảng và luật cuộn thì đã có test riêng.
- 11 case `PortalFormV54Tests` đi trên control sống (thẻ, font, slider, `WorkingArea`). Luật lưu/hủy, mùa khi chọn tuyết, HUD biến mất, và thông tin portal thì đã assert.
- `TrayContrastTests.Rendered_clock_*` (1): đếm pixel chữ "12:00" của GDI. Tỷ lệ tương phản trên ba nền thì có assert, không phải cùng phép đếm glyph.
- `PortableUpdateTests` hai case chạy `cmd.exe` để đổi exe và rollback. Nội dung script (`:gone`, thoát, `%`) được assert ở case khác.
- Lease mutex TAP (4), Authenticode, metadata PE, lệnh tự khởi động trỏ `AudioTaskbar.exe`.
- Desktop thật: `396acb8` đã chạy và vẽ trên một laptop; commit sau đó chưa được nhìn trên desktop. Working Set của bản mới không đo ở đây. RSS Linux của soak: 3512 → 4928 KiB (400 frame), rồi 4928 → 4936 KiB (thêm 8 KiB đến frame 4000).
- Đường Win32 (DIB, cửa sổ, `TaskbarCreated`, DPI, khóa phiên) không nằm trong 1261 case C#. Windows CI `--smoke` tạo overlay, xoay kích thước DIB 4000 lần, mở/đóng cài đặt, và kiểm tra GDI/USER. Không tiêm Explorer.

