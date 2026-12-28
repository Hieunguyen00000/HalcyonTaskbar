# Halcyon Taskbar

Diorama thời tiết sống, vẽ ngay trên nền thanh taskbar Windows 11.
Hiệu ứng nằm **phía sau** icon — Start, Search, ứng dụng và khay hệ thống vẫn sắc nét, bấm bình thường.

[![Release](https://img.shields.io/github/v/release/Hieunguyen00000/HalcyonTaskbar?color=2ec98c)](https://github.com/Hieunguyen00000/HalcyonTaskbar/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/Windows-11%20x64-111827)

## Hình ảnh

**Thanh taskbar Windows 11** — icon hòa nền trên diorama, ví dụ Tokyo tuyết rơi.

![Thanh taskbar Windows 11 với diorama hòa nền sau icon](docs/images/taskbar-live.png)

**Cảnh vật theo khu vực** — bảy phong cách skyline, ban ngày và ban đêm.

![Bảy khu vực: TP.HCM, Vũng Tàu, Hà Nội, Đà Nẵng–Hội An, Tokyo, Paris, mặc định — ngày và đêm](docs/images/regions-showcase.png)

**Tuyết rơi** — Tokyo, Paris và cảnh mặc định lúc ban ngày, bình minh và ban đêm.

![Tuyết rơi trên Tokyo, Paris và cảnh mặc định](docs/images/weather-snow.png)

**Bảng điều khiển v5.3.2** — giao diện tối, nút Bật/Tắt (F8) ở hàng dưới cùng.

![Bảng điều khiển tối v5.3.2, thời tiết Đêm sao và Cố định ban đêm](docs/images/portal-v532.png)

## Cài đặt nhanh

Windows 11 64-bit. Không cần quyền Administrator, không cần cài .NET.

1. Tải từ [Release mới nhất](https://github.com/Hieunguyen00000/HalcyonTaskbar/releases/latest):
   - **`AudioTaskbar.exe`** — bản portable, double-click là chạy; hoặc
   - **`AudioTaskbar-Setup-5.5.2.exe`** — bộ cài theo user (shortcut, tùy chọn khởi động cùng Windows).
2. Tìm icon **Halcyon Taskbar** ở khay hệ thống (gần đồng hồ, đôi khi nằm trong mũi tên overflow).
3. Nhấn **F8** để bật/tắt hiệu ứng. Nhấp đúp icon khay để mở bảng điều khiển.

> **Smart App Control / SmartScreen.** Bản phát hành hiện **chưa ký số**, nên Windows có thể cảnh báo hoặc chặn file tải từ internet (đặc biệt khi Smart App Control đang bật). SmartScreen: *More info* → *Run anyway*. Chi tiết và lộ trình ký số miễn phí: [Code signing policy](docs/CODE_SIGNING.md). Khi `TaskbarTap.dll` bị chặn, app tự chuyển sang chế độ khoét icon an toàn — không lách SAC.


## Có gì mới trong v5.5.2

- **Sửa rò native heap của UI Automation.** Dò layout taskbar đi qua COM `IUIAutomation` và giải phóng mọi phần tử sau mỗi lần duyệt, nên private bytes không còn tăng khi chạy nhiều ngày. GDI/USER handle vốn đã ổn định; rò nằm ở native heap của wrapper managed `FindAll`.
- Danh tính cài đặt và Microsoft Store không đổi (`9PMQLC03S8Z6`). Tên file vẫn là `AudioTaskbar.exe` / `AudioTaskbar-Setup-5.5.2.exe`.

## Có gì mới trong v5.5.1

- **RAM, GDI và handle ổn định khi chạy lâu.** Overlay dùng lại một DIB thay vì tạo HBITMAP mỗi khung; bảng điều khiển được giải phóng khi đóng; font, icon và bitmap của bảng không còn tích lại qua các lần mở/đóng. Tắt hiệu ứng thì dừng dò UI Automation và trả working set. Âm thanh nền giải phóng bản thu đã giải mã khi im lặng.
- Danh tính cài đặt và Microsoft Store không đổi (`9PMQLC03S8Z6`). Tên file vẫn là `AudioTaskbar.exe` / `AudioTaskbar-Setup-5.5.1.exe`.

## Có gì mới trong v5.5.0

- **Đổi tên hiển thị thành Halcyon Taskbar.** Tên trên bảng điều khiển, khay hệ thống, lối tắt và Microsoft Store là Halcyon Taskbar (mọi ngôn ngữ).
- **Repo GitHub chuyển sang** [`Hieunguyen00000/HalcyonTaskbar`](https://github.com/Hieunguyen00000/HalcyonTaskbar). Đường dẫn cũ `Hieunguyen00000/AudioTaskbar` vẫn 301-redirect; bộ cập nhật tự đổi `updateRepo` đã lưu sang tên mới.
- **Nâng cấp từ v5.4.3 không đổi danh tính.** Tên file `AudioTaskbar.exe` / `AudioTaskbar-Setup-5.5.0.exe`, thư mục cài, khóa gỡ cài, mutex, AppData và định danh MSIX giữ nguyên — cài đè / cập nhật tại chỗ như các bản trước.
- **Thoát app trả taskbar về đúng như cũ.** Bản trước khi thoát xóa luôn nền gốc của taskbar nên thanh bị trong suốt cho tới khi khởi động lại Explorer. Giờ TaskbarTap chỉ ẩn nền bằng Opacity, ghi nhớ giá trị gốc ngay trước khi đổi và trả lại đúng giá trị đó khi thoát; nếu app bị tắt cưỡng bức (End task, crash) TaskbarTap tự trả taskbar về. Sau khi cập nhật từ v5.4.3, hãy khởi động lại Windows Explorer hoặc đăng xuất một lần để nạp TaskbarTap mới.
- **Chữ và biểu tượng khay luôn trắng ở chế độ sáng.** Đồng hồ, lịch, mũi tên ^, loa, mạng, pin không còn chìm màu đen vào cảnh và không cần lớp nền sáng: TaskbarTap tô trắng chữ/glyph của khay (lưu giá trị gốc và trả lại khi tắt hiệu ứng hoặc thoát). Icon thông báo của ứng dụng khác là ảnh do ứng dụng vẽ nên giữ nguyên. Lần đầu sau khi cập nhật hãy khởi động lại Windows Explorer (hoặc đăng xuất) một lần để nạp TaskbarTap mới. Muốn giữ màu Windows kèm nền tương phản thì chọn trong menu khay → *Cảnh vật* → *Độ tương phản khay hệ thống*.

## Có gì mới trong v5.4.3

- **Sân ga luôn ở lại trên thanh.** Khi tàu rời khỏi taskbar, sân ga vẫn được vẽ ở chỗ cũ — không còn biến mất cùng tàu.
- **Chữ trên bảng điều khiển không bị cắt** ở mọi mức scale/DPI, kể cả khi kéo cửa sổ sang màn hình khác tỷ lệ.
- **Bảng điều khiển dễ đọc hơn:** nút *Phối lại theo cảnh* có độ tương phản cao trên nền tối; thanh cuộn tối, cùng tông với nền bảng.

## Có gì mới trong v5.4.2

- **Bảng điều khiển hiển thị đúng ở mọi mức scale.** *Mùa* thêm *Tự đổi mùa* và *Thực tế* (theo ngày và vị trí); *Thời tiết* thêm *Ngẫu nhiên*.
- **Máy bay không còn đường băng** — xuất hiện đã ở trên không, leo, bay ngang, rồi hạ dần và biến mất. **Phối âm chuẩn theo cảnh** (bật mặc định); âm lượng tổng chỉ do bạn chỉnh.
- Bỏ khu vực Rome, Cairo – Giza và Santorini (cấu hình cũ chuyển về *Tự động*). Tàu hỏa chạy lâu hơn, dừng ga ngắn hơn.

## Có gì mới trong v5.4.1

- **Máy bay chỉ cất cánh.** Lăn bánh từ mép trái, cất cánh, bay ngang, rồi hạ dần và rời tầm nhìn ở mép phải — không hạ cánh, không nhà ga.
- **Âm thanh nền là bản thu thật (CC0, mặc định im lặng).** Mưa, sấm, xe cộ, chim… nhúng sẵn trong exe. **Sấm khớp với tia chớp** trên diorama. Nguồn: [`NOTICE.md`](NOTICE.md).

## Có gì mới trong v5.4.0

- **Âm thanh nền (mặc định im lặng).** Mưa, sấm, gió, xe cộ, tàu, máy bay, chim… trộn theo khu vực, thời tiết, mùa và giờ trong ngày. Tổng hợp trong app, tất cả đặt 0 kể cả khi nâng cấp.
- **Bốn mùa** (xuân, hè, thu, đông) và **thời tiết tự đổi**, luôn hợp mùa. **Năm địa danh mới:** Sydney, New York, Rome, Giza, Santorini.
- **Bảng điều khiển gọn hơn** (bốn khối đồng dạng, nút *Lưu cấu hình*, một nút *Kiểm tra & cập nhật*). Tùy chọn vùng đệm xám quanh icon; menu khay gọn hơn.

## Có gì mới trong v5.3.3

- **Màn Start không làm cảnh vật nhảy.** Mở hoặc đóng menu Start giữ nguyên vùng trời, thời tiết, thời điểm trong ngày và vị trí phương tiện.
- **Tùy chỉnh Personalization → Taskbar.** Thanh dọc, ẩn tự động, đổi kích thước / căn icon / nhiều màn hình được tính đúng; overlay ẩn cùng thanh và không chặn điểm hiện lại.

## Sử dụng & tùy chỉnh cơ bản

Thay đổi trong bảng điều khiển được xem trước ngay; bấm **Lưu cấu hình** để ghi vào `config.json` (menu khay lưu ngay). Đóng khi chưa lưu sẽ hỏi.

| Việc | Cách |
|------|------|
| Bật / tắt hiệu ứng | Phím tắt **F8** (hiện trên dòng trạng thái đầu bảng điều khiển) |
| Mở bảng điều khiển | Nhấp đúp icon khay, chọn *Mở bảng điều khiển*, hoặc chạy lại `AudioTaskbar.exe` |
| Ẩn cửa sổ, app vẫn chạy | **Đóng (Ẩn xuống khay)** hoặc nút ✕ |
| Thoát hẳn, trả taskbar gốc | **Kết thúc (Thoát)** trên bảng điều khiển hoặc menu khay |
| Khu vực | *Cảnh vật & Thời tiết* — Tự động theo máy, TP. Hồ Chí Minh, Bà Rịa – Vũng Tàu, Hà Nội, Đà Nẵng – Hội An, Tokyo, Paris, **Sydney, New York** (v5.4), Mặc định |
| Cảnh | *Khung cảnh → Cảnh*: diorama thời tiết (mặc định) hoặc một trong 15 toàn cảnh điện ảnh gốc (hoàng hôn làng lá, chân trời hải tặc, khí chiến, tử đằng, tường thành, cồn cát, cổng vũ trụ, đô thị neon, bầu trời mana, bão ma đạo thư, bình minh anh hùng, ngõ trăng máu, lâu đài trên mây, quân vương bóng tối, thủy mặc kiếm ý). Mỗi cảnh có icon vector gốc cạnh tên, trong ô chọn và menu khay. Cảnh điện ảnh phản ứng theo âm thanh hệ thống. |
| Thời tiết | *Thực tế* (Open-Meteo), **Ngẫu nhiên** (đổi sau mỗi N phút, hợp mùa) hoặc xem trước: Nắng đẹp, Mây trôi, Mưa rào, Giông bão, Tuyết rơi, **Đêm sao** |
| Ngày & đêm | Theo chu kỳ tùy chỉnh, theo giờ thật, cố định ban ngày, cố định ban đêm |
| Độ dài chu kỳ | `0,5`–`10080` phút/ngày (30 giây đến 7 ngày). Chỉ bật khi đang ở chế độ chu kỳ |
| Tàu hỏa | Bật/tắt và số **phút/vòng**: tàu vào ga chậm dần, dừng ngắn ở sân ga nhỏ, khách xuống rồi khách lên, đóng cửa, rời ga và tăng tốc |
| Máy bay | Bật/tắt và số **phút/vòng** (mặc định 3): xuất hiện thấp trên không ở mép trái và leo dần, bay ngang qua giữa thanh, hạ dần và biến mất ở mép phải. Không có đường băng |
| Mùa | *Thực tế* (theo ngày và vị trí), *Tự đổi mùa* (kèm số phút mỗi mùa), hoặc *Mùa xuân/hè/thu/đông* |
| Phương tiện, chi tiết nền, hiệu ứng thời tiết, vùng đệm icon | Các ô kiểm trên bảng điều khiển |
| Âm thanh nền | Mục *Âm thanh nền* (thu gọn): âm lượng tổng (mặc định 0, chỉ bạn chỉnh) + từng hiệu ứng, tự phối theo cảnh hoặc kéo tay. Bản thu CC0 (mưa rừng, sấm khớp tia chớp, …); nguồn trong [`NOTICE.md`](NOTICE.md) |
| Lưu thay đổi | Nút **Lưu cấu hình** |
| Khởi động cùng Windows | Ô *Hệ thống* (mặc định tắt) |
| Cập nhật | Tự kiểm tra và cài khi mở app (bật mặc định); nút *Kiểm tra & cập nhật* trong *Cài đặt* hoặc menu khay |

Chọn thời tiết **Đêm sao** sẽ tự chuyển *Ngày & đêm* sang **Cố định ban đêm**. Các thời tiết khác giữ nguyên chế độ ngày–đêm bạn đang dùng.

## Cấu hình

Cấu hình, log và cache nằm ở `%LOCALAPPDATA%\AudioTaskbar\` (`config.json`, `app.log`). Không lưu trong thư mục cài. Mẫu: [`config.example.json`](config.example.json).

<details>
<summary>Một số khóa thường dùng trong <code>config.json</code></summary>

| Khóa | Mặc định | Ý nghĩa |
|------|----------|---------|
| `timeMode` | `"cycle"` | `cycle` (chu kỳ tùy chỉnh), `real` (giờ thật), `day`, `night` |
| `dayCycleMinutes` | `30` | Độ dài một ngày ảo khi `timeMode` là `cycle` (`0.5`–`10080`) |
| `regionMode` | `"auto"` | `"auto"` hoặc chọn khu vực trong bảng điều khiển |
| `weatherPreview` | `"live"` | `live`, `random` (Ngẫu nhiên), `sunny`, `cloudy`, `rain`, `storm`, `snow`, `night` (Đêm sao) |
| `season` | `"summer"` | `real` (Thực tế), `cycle` (Tự đổi mùa), `spring`, `summer`, `autumn`, `winter` |
| `seasonCycleMinutes` | `30` | Số phút mỗi mùa khi `season` là `cycle` |
| `weatherCycleRandomMinutes` | `12.5` | Số phút giữa mỗi lần đổi thời tiết *Ngẫu nhiên* (`0.5`–`1440`) |
| `showIconPadding` | `true` | Vùng đệm xám quanh icon |
| `soundMasterVolume`, `soundVolumes` | tất cả `0` | Âm thanh nền 0–100 (tổng chỉ do bạn chỉnh) |
| `soundAutoMix` / `soundManual` | `true` / `[]` | Tự phối từng hiệu ứng theo cảnh; danh sách hiệu ứng đã kéo tay |
| `trainCrossingMinutes` | `2` | Số phút cho một vòng của tàu: vào ga, dừng đón/trả khách, rời ga |
| `showAirplane` | `true` | Máy bay: xuất hiện thấp bên trái và leo, bay ngang, hạ dần và biến mất bên phải |
| `airplaneCycleMinutes` | `3` | Số phút cho một vòng của máy bay (0.5–240) |
| `hotkey` | `"F8"` | Phím tắt toàn cục (ví dụ `Ctrl+Alt+F8`) |
| `autoUpdateEnabled` | `true` | Tự kiểm tra GitHub Release |
| `startMinimized` | `false` | Chạy ẩn xuống khay (`--minimized` khi khởi động cùng Windows) |

Tham chiếu đầy đủ: [docs/configuration.md](docs/configuration.md).

</details>

## License

MIT. Xem [LICENSE](LICENSE) và [NOTICE.md](NOTICE.md).
