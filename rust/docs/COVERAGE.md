# Ma trận phủ test C# → Rust

Nguồn đếm: `tests.trx` của CI Windows, workflow `build`, run `48226331813`, commit `8c3f02c` (cùng bộ test trên `main` v5.5.0).

**C# portable: 1261 passed, 0 failed, 0 skipped.** Workflow phát hành chỉ chạy `dotnet test` cấu hình portable (`net8.0-windows`). Không có job `StoreBuild=true` trong workflow đó, nên không có số liệu riêng cho biến thể Store.

Một case được ghi **covered** chỉ khi một test Rust khẳng định cùng điều kiện (cùng bảng InlineData, cùng công thức, hoặc cùng byte/chuỗi mà test C# đọc). **partial** = tính năng có test Rust đại diện nhưng chưa lặp hết từng hàng. **na** = không thể hoặc không được phép khẳng định cùng cách: đo control WinForms, mutex lease của Windows, Authenticode, metadata PE của `AudioTaskbar.exe`, hoặc lệnh tự khởi động trỏ vào `AudioTaskbar.exe` (bản Rust không được ghi đè exe C#). **missing** = hành vi thuần chưa có khẳng định.

| Lớp | Số case | covered | partial | na | missing |
|---|---:|---:|---:|---:|---:|
| PortalTextFitTests | 266 | 0 | 0 | 266 | 0 |
| SeasonWeatherCycleTests | 101 | 0 | 101 | 0 | 0 |
| UpdaterTests | 78 | 0 | 78 | 0 | 0 |
| WeatherTests | 76 | 0 | 76 | 0 | 0 |
| ConfigTests | 63 | 63 | 0 | 0 | 0 |
| LanguageTests | 47 | 4 | 43 | 0 | 0 |
| SceneTests | 43 | 0 | 43 | 0 | 0 |
| TaskbarRestoreTests | 41 | 0 | 41 | 0 | 0 |
| TrayContrastTests | 40 | 0 | 40 | 0 | 0 |
| PortalDpiTests | 36 | 0 | 0 | 36 | 0 |
| PortalScrollBarTests | 36 | 0 | 36 | 0 | 0 |
| AmbientSoundTests | 35 | 0 | 35 | 0 | 0 |
| CycleTests | 29 | 20 | 9 | 0 | 0 |
| SigningPrepTests | 28 | 16 | 0 | 12 | 0 |
| HotkeyTests | 27 | 27 | 0 | 0 | 0 |
| StarryNightTests | 24 | 19 | 5 | 0 | 0 |
| ModeTests | 22 | 20 | 2 | 0 | 0 |
| V54ConfigTests | 22 | 0 | 22 | 0 | 0 |
| PortalFormV54Tests | 21 | 0 | 21 | 0 | 0 |
| StorePackagingTests | 18 | 17 | 0 | 1 | 0 |
| TapSafetyTests | 18 | 18 | 0 | 0 | 0 |
| TransitRenderTests | 18 | 0 | 18 | 0 | 0 |
| LayoutTests | 16 | 0 | 16 | 0 | 0 |
| PortableUpdateTests | 16 | 0 | 16 | 0 | 0 |
| TransitCycleTests | 16 | 0 | 16 | 0 | 0 |
| TrayMenuTests | 16 | 16 | 0 | 0 | 0 |
| LightningSyncTests | 14 | 1 | 13 | 0 | 0 |
| DisplayNameTests | 13 | 13 | 0 | 0 | 0 |
| StartMenuLayoutTests | 12 | 12 | 0 | 0 | 0 |
| TransitConfigTests | 12 | 0 | 12 | 0 | 0 |
| SceneryV54Tests | 11 | 0 | 11 | 0 | 0 |
| TaskbarExitRestoreTests | 11 | 7 | 0 | 4 | 0 |
| SecondaryStartLayoutTests | 10 | 1 | 9 | 0 | 0 |
| SoundMixTests | 9 | 9 | 0 | 0 | 0 |
| TaskbarPersonalizeTests | 8 | 8 | 0 | 0 | 0 |
| NoRunwayRoadTests | 4 | 0 | 4 | 0 | 0 |
| PortalLayoutTests | 4 | 0 | 4 | 0 | 0 |

**Tổng 1261:** covered **271**, partial **671**, na **319**, missing **0**.

## Vì sao chưa tương đương đầy đủ

- `PortalTextFitTests` (266) và `PortalDpiTests` (36) đo từng control WinForms (`GetPreferredSize`, `TextRenderer`, `ApplyScale` trên `PortalForm`). Cửa sổ Rust là danh sách dọc tự vẽ, không có cây control đó, và máy Linux không có font GDI. Test Rust chỉ khóa công thức `px = round(logical * dpi / 96)` (scale 1, 1.25, 1.5, 1.75, 2, gọi hai lần không cộng dồn) và mọi chuỗi i18n vừa hàng được tính từ chính nó. Đó không phải cùng khẳng định với «không control nào tràn client».
- Vẽ diorama gần hành vi (hành khách, cầu, đèn ga) nhưng không so từng pixel với GDI+.
- Probe UIA chạy mỗi frame trong `winhost`. Chi phí CPU trên desktop chưa đo vì exe chưa được mở trong session Windows.
- Lease TAP (`TaskbarExitRestoreTests` bốn case mutex) cần kernel Windows. Tên event đã được đối chiếu với `TaskbarTap.cpp`.
- Bộ nhớ: Linux RSS của tiến trình test, 4000 frame xen `release_static`, tăng 3480 → 4964 KiB (delta 1484 KiB), `buffer_allocs = 1`. Working Set của process Windows không đo được ở đây.

