using System.Drawing.Text;
using System.Runtime.CompilerServices;

namespace AudioTaskbar;

/// <summary>
/// v5.5: the user-interface language. Vietnamese is the default (and what every config file without a <c>language</c> key
/// keeps). The choice is process-wide for the app; tests (and headless previews) can scope a language to the current
/// async flow with <see cref="Use"/> so tests that run in parallel never see each other's language.
/// </summary>
internal static class Lang
{
    public const string Vi = "vi", En = "en", Ja = "ja", Zh = "zh-Hans";

    /// <summary>The four choices in menu order, each named in its own language (so anyone can find their way back).</summary>
    public static readonly (string Id, string Native)[] All =
    {
        (Vi, "Tiếng Việt"), (En, "English"), (Ja, "日本語"), (Zh, "中文（简体）")
    };

    public static readonly string[] Ids = { Vi, En, Ja, Zh };

    /// <summary>Canonical id for a config value; anything unknown (or missing) is Vietnamese.</summary>
    public static string Normalize(string? id) => (id ?? "").Trim().Replace('_', '-').ToLowerInvariant() switch
    {
        "en" or "en-us" or "en-gb" or "english" => En,
        "ja" or "ja-jp" or "jp" or "japanese" or "日本語" => Ja,
        "zh" or "zh-hans" or "zh-cn" or "zh-sg" or "cn" or "chinese" or "中文" => Zh,
        _ => Vi
    };

    private static volatile string s_global = Vi;
    // A box, not a plain string: a change made inside a callback that WinForms runs under a captured ExecutionContext
    // (Control.BeginInvoke) must still be seen after the callback returns.
    private static readonly AsyncLocal<StrongBox<string>?> s_scope = new();

    /// <summary>The language strings are produced in right now.</summary>
    public static string Current => s_scope.Value?.Value ?? s_global;

    /// <summary>Index of a language in <see cref="Ids"/> (0 = Vietnamese).</summary>
    public static int Index(string? id) => Array.IndexOf(Ids, Normalize(id));

    /// <summary>
    /// Switch the language. Inside a <see cref="Use"/> scope only the scope changes (tests); otherwise the whole app.
    /// True when it really changed.
    /// </summary>
    public static bool Set(string? id)
    {
        var n = Normalize(id);
        if (Current == n) return false;
        if (s_scope.Value is { } box) box.Value = n;
        else s_global = n;
        return true;
    }

    /// <summary>Use <paramref name="id"/> for this async flow (and threads it starts) until disposed.</summary>
    public static IDisposable Use(string id)
    {
        var prev = s_scope.Value;
        s_scope.Value = new StrongBox<string>(Normalize(id));
        return new Restore(prev);
    }

    private sealed class Restore : IDisposable
    {
        private readonly StrongBox<string>? _prev;
        public Restore(StrongBox<string>? prev) => _prev = prev;
        public void Dispose() => s_scope.Value = _prev;
    }
}

/// <summary>
/// v5.5: fonts that render the current language well. Segoe UI has no CJK glyphs (GDI font linking would pick a fallback by
/// the Windows display language, so Chinese could come out in a Japanese font and vice versa); Japanese uses Yu Gothic UI and
/// Simplified Chinese Microsoft YaHei UI, both of which also carry Latin glyphs. When neither is installed, Segoe UI stays
/// and font linking still draws the glyphs.
/// </summary>
internal static class UiFonts
{
    private static readonly Lazy<HashSet<string>> s_installed = new(() =>
    {
        try
        {
            using var fc = new InstalledFontCollection();
            return new HashSet<string>(fc.Families.Select(f => f.Name), StringComparer.OrdinalIgnoreCase);
        }
        catch { return new HashSet<string>(StringComparer.OrdinalIgnoreCase); }
    });

    public static bool Installed(string family) => s_installed.Value.Contains(family);

    /// <summary>The family and style to use for a control designed in <paramref name="family"/> ("Segoe UI" / "Segoe UI Semibold").</summary>
    public static (string Family, FontStyle Style) For(string family, FontStyle style, string? lang = null)
    {
        lang = Lang.Normalize(lang ?? Lang.Current);
        bool semi = family.EndsWith("Semibold", StringComparison.OrdinalIgnoreCase);
        bool segoe = family.StartsWith("Segoe UI", StringComparison.OrdinalIgnoreCase);
        if (!segoe) return (family, style);
        if (lang == Lang.Ja)
        {
            string ja = semi ? "Yu Gothic UI Semibold" : "Yu Gothic UI";
            if (Installed(ja)) return (ja, style);
            if (semi && Installed("Yu Gothic UI")) return ("Yu Gothic UI", style | FontStyle.Bold);
            if (Installed("Meiryo UI")) return ("Meiryo UI", semi ? style | FontStyle.Bold : style);
        }
        else if (lang == Lang.Zh)
        {
            if (Installed("Microsoft YaHei UI")) return ("Microsoft YaHei UI", semi ? style | FontStyle.Bold : style);
        }
        return (family, style);
    }

    /// <summary>A copy of <paramref name="baseFont"/> in the family for the current language (menus, balloons).</summary>
    public static Font Adapt(Font baseFont)
    {
        var (fam, st) = For(baseFont.FontFamily.Name, baseFont.Style);
        return new Font(fam, baseFont.Size, st, baseFont.Unit);
    }
}

/// <summary>
/// v5.5: every user-visible string, in Vietnamese, English, Japanese and Simplified Chinese. One member per string (typed:
/// a typo is a compile error); the table below holds the four translations side by side. Formatted strings take their
/// arguments in {0}, {1} … in every language. <see cref="Keys"/> and <see cref="Translations"/> feed the coverage tests.
/// </summary>
internal static class S
{
    /// <summary>
    /// User-visible product name, the same in every language. Internal ids (exe name, AppData folder,
    /// mutex, MSIX identity, update asset names) stay AudioTaskbar so existing installs keep working.
    /// </summary>
    public const string AppName = "Halcyon Taskbar";

    // ---- general ----
    public static string StatusOn => Get();
    public static string StatusOff => Get();
    public static string StatusSafe => Get();
    public static string StatusLine(string status, string hotkey) => F(nameof(StatusLine), status, hotkey);
    public static string Unsaved => Get();
    public static string Saved => Get();
    public static string HotkeyActive => Get();
    public static string HotkeyTaken => Get();

    // ---- control panel: cards and sections ----
    public static string InfoTitle => Get();
    public static string WeatherTitle => Get();
    public static string SeasonTitle => Get();
    public static string SceneryTitle => Get();
    public static string SoundTitle => Get();
    public static string SettingsTitle => Get();
    public static string SystemTitle => Get();
    public static string UpdateTitle => Get();

    // ---- control panel: rows ----
    public static string RowLocation => Get();
    public static string RowLiveWeather => Get();
    public static string RowRegion => Get();
    public static string RowWeather => Get();
    public static string RowChangeEvery => Get();
    public static string RowWeatherEffects => Get();
    public static string RowSeason => Get();
    public static string RowSeasonLength => Get();
    public static string RowScene => Get();
    public static string RowDayNight => Get();
    public static string RowCycleLength => Get();
    public static string RowTrain => Get();
    public static string RowPlane => Get();
    public static string RowVehicles => Get();
    public static string RowBackground => Get();
    public static string RowPadding => Get();
    public static string RowMasterVolume => Get();
    public static string RowMix => Get();
    public static string RowHotkey => Get();
    public static string RowLanguage => Get();
    public static string UnitMinutes => Get();
    public static string UnitMinPerDay => Get();
    public static string UnitMinPerRun => Get();

    // ---- control panel: check boxes, buttons, notes ----
    public static string CheckOn => Get();
    public static string CheckWeatherEffects => Get();
    public static string CheckVehicles => Get();
    public static string CheckAmbient => Get();
    public static string CheckPadding => Get();
    public static string CheckAutoMix => Get();
    public static string CheckAutostart => Get();
    public static string CheckAutoUpdate => Get();
    public static string CheckStartMinimized => Get();
    public static string ButtonRemix => Get();
    public static string ButtonUpdate => Get();
    public static string ButtonSave => Get();
    public static string ButtonClose => Get();
    public static string ButtonExit => Get();
    public static string AutoSuffix => Get();
    public static string SoundHint => Get();
    public static string CurrentVersion(object v) => F(nameof(CurrentVersion), v);
    public static string StoreUpdates => Get();
    public static string StoreWillInstall => Get();
    public static string NotChecked => Get();
    public static string AutostartFailed(string error) => F(nameof(AutostartFailed), error);
    public static string UnsavedPrompt => Get();

    // ---- weather and location summary ----
    public static string NoLocation => Get();
    public static string NoData => Get();
    public static string SuffixCycle => Get();
    public static string SuffixReal => Get();
    public static string SuffixRandom => Get();
    public static string LiveWeatherOf(string condition) => F(nameof(LiveWeatherOf), condition);
    public static string InfoLine1(string place, string temp, string cond) => F(nameof(InfoLine1), place, temp, cond);
    public static string InfoLine2(string region, string season, string showing) => F(nameof(InfoLine2), region, season, showing);
    public static string Seconds(string n) => F(nameof(Seconds), n);
    public static string Minutes(string n) => F(nameof(Minutes), n);

    // ---- tray menu, tooltip, balloons ----
    public static string TrayOpen => Get();
    public static string TrayScene => Get();
    public static string TrayPanorama => Get();
    public static string TrayTime => Get();
    public static string TraySeason => Get();
    public static string TrayRegion => Get();
    public static string TrayPreview => Get();
    public static string TrayRefresh => Get();
    public static string TrayReload => Get();
    public static string TrayTrain(string minutes) => F(nameof(TrayTrain), minutes);
    public static string TrayPlane(string minutes) => F(nameof(TrayPlane), minutes);
    public static string TrayTraffic => Get();
    public static string TrayAmbient => Get();
    public static string TrayWeatherEffects => Get();
    public static string TrayIconPadding => Get();
    public static string TrayContrastMenu => Get();
    public static string TrayContrastOption(string id) => Key("TrayContrast." + id);
    public static string TrayTimeCycle(string length) => F(nameof(TrayTimeCycle), length);
    public static string TrayWeatherFollowsRegion => Get();
    public static string TipOn => Get();
    public static string TipOff => Get();
    public static string BalloonUpdated(object v) => F(nameof(BalloonUpdated), v);
    public static string BalloonNewVersion(object v) => F(nameof(BalloonNewVersion), v);
    public static string BalloonStoreNoManual(string store) => F(nameof(BalloonStoreNoManual), store);
    public static string BalloonEffectOff(string hotkey) => F(nameof(BalloonEffectOff), hotkey);
    public static string BalloonEffectOn(string hotkey) => F(nameof(BalloonEffectOn), hotkey);
    public static string BalloonBadHotkey(string hotkey) => F(nameof(BalloonBadHotkey), hotkey);
    public static string BalloonHotkeyFailed(string hotkey) => F(nameof(BalloonHotkeyFailed), hotkey);
    public static string BalloonReloaded => Get();
    public static string BalloonRestartExplorerOnce => Get();
    public static string CrashMessage(string error) => F(nameof(CrashMessage), error);

    // ---- updates ----
    public static string StageChecking => Get();
    public static string StageDownloading(object v) => F(nameof(StageDownloading), v);
    public static string StageNoWrite => Get();
    public static string StageDownloadFailed => Get();
    public static string StageUpdating(object v) => F(nameof(StageUpdating), v);
    public static string StageInstalling(object v) => F(nameof(StageInstalling), v);
    public static string UpdNoRelease => Get();
    public static string UpdCannotCheck => Get();
    public static string UpdInvalid => Get();
    public static string UpdAvailable(object v) => F(nameof(UpdAvailable), v);
    public static string UpdUpToDate(object v) => F(nameof(UpdUpToDate), v);
    public static string UpdNoChecksum => Get();
    public static string UpdChecksumMismatch => Get();
    public static string StoreStartupDisabled => Get();
    public static string StoreStartupFailed(string state) => F(nameof(StoreStartupFailed), state);
    public static string CityNotFound(string city) => F(nameof(CityNotFound), city);
    public static string LocationFailed(string error) => F(nameof(LocationFailed), error);

    // ---- names by id (lists) ----
    /// <summary>Season list entry: real | cycle | spring | summer | autumn | winter.</summary>
    public static string Season(string id) => Key("Season." + id);
    /// <summary>Weather list entry: live | random | sunny | cloudy | rain | storm | snow | night.</summary>
    public static string Weather(string id) => Key("Weather." + id);
    /// <summary>Day / night list entry: cycle | real | day | night.</summary>
    public static string Time(string id) => Key("Time." + id);
    /// <summary>Region name (a <see cref="RegionProfile.Id"/>, "auto", or "default.pick" for the default scene in lists).</summary>
    public static string Region(string id) => Key("Region." + id);
    /// <summary>Taskbar panorama: diorama or a cinematic scene id.</summary>
    public static string Scene(string id) => Key("Scene." + id);
    /// <summary>Ambient sound effect name (a <see cref="SoundEffects"/> id).</summary>
    public static string Sound(string id) => Key("Sound." + id);
    /// <summary>Live weather (Open-Meteo / WMO) condition, see <see cref="WeatherCodes.ConditionKey"/>.</summary>
    public static string Condition(string key) => Key("Wx." + key);

    public const int Vi = 0, En = 1, Ja = 2, Zh = 3;

    private static int Col(string lang) => Math.Max(0, Lang.Index(lang));

    /// <summary>The text for <paramref name="key"/> in the current language (Vietnamese when a translation is missing).</summary>
    public static string Key(string key) => KeyIn(Lang.Current, key);

    public static string KeyIn(string lang, string key)
    {
        if (!T.TryGetValue(key, out var row)) return key;
        var s = row[Col(lang)];
        return string.IsNullOrEmpty(s) ? row[Vi] : s;
    }

    private static string Get([CallerMemberName] string key = "") => Key(key);
    private static string F(string key, params object[] args) => string.Format(System.Globalization.CultureInfo.InvariantCulture, Key(key), args);

    /// <summary>Every key in the table (tests).</summary>
    public static IReadOnlyCollection<string> Keys => T.Keys;
    /// <summary>The row of a key: [vi, en, ja, zh-Hans] (tests).</summary>
    public static IReadOnlyList<string> Translations(string key) => T[key];

    private static readonly Dictionary<string, string[]> T = new()
    {
        //                                   Tiếng Việt                      English                          日本語                              中文（简体）
        [nameof(StatusOn)] = new[] { "Đang bật", "On", "オン", "已开启" },
        [nameof(StatusOff)] = new[] { "Đang tắt", "Off", "オフ", "已关闭" },
        [nameof(StatusSafe)] = new[] { "Đang bật · Chế độ an toàn", "On · Safe mode", "オン · セーフ モード", "已开启 · 安全模式" },
        [nameof(StatusLine)] = new[] { "● {0}  ·  {1} bật/tắt", "● {0}  ·  {1} to toggle", "● {0}  ·  {1} でオン/オフ", "● {0}  ·  {1} 开关" },
        [nameof(Unsaved)] = new[] { "● Chưa lưu", "● Unsaved", "● 未保存", "● 未保存" },
        [nameof(Saved)] = new[] { "✓ Đã lưu", "✓ Saved", "✓ 保存済み", "✓ 已保存" },
        [nameof(HotkeyActive)] = new[] { "✓ đang dùng", "✓ active", "✓ 使用中", "✓ 已启用" },
        [nameof(HotkeyTaken)] = new[] { "⚠ bị app khác chiếm", "⚠ in use elsewhere", "⚠ 他のアプリが使用中", "⚠ 已被其他应用占用" },

        [nameof(InfoTitle)] = new[] { "Thông tin cảnh vật & vị trí", "Scene & location", "風景と現在地", "场景与位置" },
        [nameof(WeatherTitle)] = new[] { "Thời tiết", "Weather", "天気", "天气" },
        [nameof(SeasonTitle)] = new[] { "Mùa", "Season", "季節", "季节" },
        [nameof(SceneryTitle)] = new[] { "Khung cảnh", "Scenery", "風景", "景观" },
        [nameof(SoundTitle)] = new[] { "Âm thanh nền", "Ambient sound", "環境音", "环境音" },
        [nameof(SettingsTitle)] = new[] { "Cài đặt", "Settings", "設定", "设置" },
        [nameof(SystemTitle)] = new[] { "Hệ thống", "System", "システム", "系统" },
        [nameof(UpdateTitle)] = new[] { "Cập nhật", "Updates", "アップデート", "更新" },

        [nameof(RowLocation)] = new[] { "Vị trí", "Location", "現在地", "位置" },
        [nameof(RowLiveWeather)] = new[] { "Thời tiết thực", "Live weather", "現在の天気", "实时天气" },
        [nameof(RowRegion)] = new[] { "Khu vực", "Region", "地域", "地区" },
        [nameof(RowWeather)] = new[] { "Thời tiết", "Weather", "天気", "天气" },
        [nameof(RowChangeEvery)] = new[] { "Đổi sau mỗi", "Change every", "切り替え間隔", "切换间隔" },
        [nameof(RowWeatherEffects)] = new[] { "Hiệu ứng thời tiết", "Weather effects", "天気エフェクト", "天气效果" },
        [nameof(RowSeason)] = new[] { "Mùa", "Season", "季節", "季节" },
        [nameof(RowSeasonLength)] = new[] { "Mỗi mùa kéo dài", "Each season lasts", "季節の長さ", "每季时长" },
        [nameof(RowScene)] = new[] { "Cảnh", "Scene", "シーン", "场景" },
        [nameof(RowDayNight)] = new[] { "Ngày & đêm", "Day & night", "昼と夜", "昼夜" },
        [nameof(RowCycleLength)] = new[] { "Độ dài chu kỳ", "Cycle length", "周期の長さ", "周期时长" },
        [nameof(RowTrain)] = new[] { "Tàu hỏa", "Train", "電車", "火车" },
        [nameof(RowPlane)] = new[] { "Máy bay", "Airplane", "飛行機", "飞机" },
        [nameof(RowVehicles)] = new[] { "Phương tiện", "Vehicles", "乗り物", "交通工具" },
        [nameof(RowBackground)] = new[] { "Chi tiết nền", "Background details", "背景の演出", "背景细节" },
        [nameof(RowPadding)] = new[] { "Vùng đệm xám", "Gray padding", "グレーの余白", "灰色衬底" },
        [nameof(RowMasterVolume)] = new[] { "Âm lượng tổng", "Master volume", "マスター音量", "总音量" },
        [nameof(RowMix)] = new[] { "Phối âm", "Mix", "ミックス", "混音" },
        [nameof(RowHotkey)] = new[] { "Phím tắt bật/tắt", "On/off hotkey", "オン/オフのキー", "开关快捷键" },
        [nameof(RowLanguage)] = new[] { "Ngôn ngữ", "Language", "言語", "语言" },
        [nameof(UnitMinutes)] = new[] { "phút", "min", "分", "分钟" },
        [nameof(UnitMinPerDay)] = new[] { "phút / ngày", "min / day", "分 / 日", "分钟 / 天" },
        [nameof(UnitMinPerRun)] = new[] { "phút / vòng", "min / run", "分 / 回", "分钟 / 趟" },

        [nameof(CheckOn)] = new[] { "Bật", "On", "オン", "开启" },
        [nameof(CheckWeatherEffects)] = new[] { "Mưa, tuyết, sấm chớp", "Rain, snow, lightning", "雨、雪、雷", "雨、雪、雷电" },
        [nameof(CheckVehicles)] = new[] { "Xe, thuyền theo khu vực", "Local cars and boats", "地域の車と船", "当地车辆与船只" },
        [nameof(CheckAmbient)] = new[] { "Chim, đèn phố, đom đóm", "Birds, lamps, fireflies", "鳥、街灯、ホタル", "飞鸟、路灯、萤火虫" },
        [nameof(CheckPadding)] = new[] { "Hiện quanh icon ứng dụng", "Show around app icons", "アプリ アイコンの周りに表示", "在应用图标周围显示" },
        [nameof(CheckAutoMix)] = new[] { "Tự phối theo cảnh", "Auto-mix by scene", "シーンに合わせて自動ミックス", "随场景自动混音" },
        [nameof(CheckAutostart)] = new[] { "Khởi động cùng Windows", "Start with Windows", "Windows の起動時に開始", "随 Windows 启动" },
        [nameof(CheckAutoUpdate)] = new[] { "Tự động kiểm tra và cập nhật khi mở app", "Check for and install updates when the app opens", "起動時にアップデートを確認してインストール", "打开应用时自动检查并安装更新" },
        [nameof(CheckStartMinimized)] = new[] { "Mở ẩn xuống khay (không hiện cửa sổ này)", "Start in the tray (don't show this window)", "トレイで起動（このウィンドウを表示しない）", "启动时隐藏到托盘（不显示此窗口）" },
        [nameof(ButtonRemix)] = new[] { "Phối lại theo cảnh", "Back to scene mix", "シーンに合わせ直す", "按场景重新混音" },
        [nameof(ButtonUpdate)] = new[] { "Kiểm tra & cập nhật", "Check & update", "確認して更新", "检查并更新" },
        [nameof(ButtonSave)] = new[] { "Lưu cấu hình", "Save settings", "設定を保存", "保存设置" },
        [nameof(ButtonClose)] = new[] { "Đóng (Ẩn xuống khay)", "Close (hide to tray)", "閉じる（トレイに格納）", "关闭（隐藏到托盘）" },
        [nameof(ButtonExit)] = new[] { "Kết thúc (Thoát)", "Quit", "終了", "退出" },
        [nameof(AutoSuffix)] = new[] { " · tự phối", " · auto", " · 自動", " · 自动" },
        [nameof(SoundHint)] = new[]
        {
            "Âm lượng tổng mặc định là 0 (im lặng) và chỉ bạn chỉnh. Khi bật Tự phối theo cảnh, từng hiệu ứng tự đặt mức chuẩn theo khu vực, thời tiết, mùa và giờ trong ngày; kéo một thanh thì hiệu ứng đó giữ mức bạn chọn.",
            "The master volume starts at 0 (silent) and only you change it. With Auto-mix by scene on, each effect sets a standard level for the region, weather, season and time of day; drag a slider and that effect keeps the level you chose.",
            "マスター音量は初期値 0（無音）で、変更できるのはあなただけです。「シーンに合わせて自動ミックス」をオンにすると、各エフェクトが地域・天気・季節・時間帯に合った標準の音量になります。スライダーを動かしたエフェクトは、選んだ音量のままになります。",
            "总音量默认为 0（静音），只有你可以调整。开启“随场景自动混音”后，每个效果会根据地区、天气、季节和时段自动设为标准音量；拖动某个滑块后，该效果将保持你选择的音量。"
        },
        [nameof(CurrentVersion)] = new[] { "Phiên bản hiện tại: v{0}", "Current version: v{0}", "現在のバージョン: v{0}", "当前版本：v{0}" },
        [nameof(StoreUpdates)] = new[] { "Cập nhật tự động qua Microsoft Store", "Updated automatically through the Microsoft Store", "Microsoft Store から自動で更新", "通过 Microsoft Store 自动更新" },
        [nameof(StoreWillInstall)] = new[] { "Windows sẽ cài bản mới khi có trên Store.", "Windows installs new versions once they reach the Store.", "新しいバージョンが Store に公開されると Windows がインストールします。", "新版本在 Store 上架后，Windows 会自动安装。" },
        [nameof(NotChecked)] = new[] { "Chưa kiểm tra.", "Not checked yet.", "まだ確認していません。", "尚未检查。" },
        [nameof(AutostartFailed)] = new[] { "Không ghi được khóa khởi động: {0}", "Couldn't change the startup setting: {0}", "スタートアップの設定を変更できませんでした: {0}", "无法更改开机启动设置：{0}" },
        [nameof(UnsavedPrompt)] = new[]
        {
            "Bạn có thay đổi chưa lưu.\n\n• Có — lưu vào cấu hình\n• Không — bỏ thay đổi (trở về cấu hình đã lưu)\n• Hủy — tiếp tục chỉnh sửa",
            "You have unsaved changes.\n\n• Yes — save them\n• No — discard them (back to the saved settings)\n• Cancel — keep editing",
            "保存していない変更があります。\n\n• はい — 設定に保存する\n• いいえ — 変更を破棄する（保存済みの設定に戻す）\n• キャンセル — 編集を続ける",
            "你有未保存的更改。\n\n• 是 — 保存到设置\n• 否 — 放弃更改（恢复已保存的设置）\n• 取消 — 继续编辑"
        },

        [nameof(NoLocation)] = new[] { "Chưa xác định vị trí", "Location unknown", "現在地が不明", "位置未知" },
        [nameof(NoData)] = new[] { "chưa có dữ liệu", "no data yet", "データなし", "暂无数据" },
        [nameof(SuffixCycle)] = new[] { " (tự đổi)", " (rotating)", "（自動切り替え）", "（自动轮换）" },
        [nameof(SuffixReal)] = new[] { " (thực tế)", " (real)", "（実際）", "（实际）" },
        [nameof(SuffixRandom)] = new[] { " (ngẫu nhiên)", " (random)", "（ランダム）", "（随机）" },
        [nameof(LiveWeatherOf)] = new[] { "Thực tế ({0})", "Live ({0})", "実際の天気（{0}）", "实时（{0}）" },
        [nameof(InfoLine1)] = new[] { "Vị trí: {0}  ·  {1}  ·  {2}", "Location: {0}  ·  {1}  ·  {2}", "現在地: {0}  ·  {1}  ·  {2}", "位置：{0}  ·  {1}  ·  {2}" },
        [nameof(InfoLine2)] = new[] { "Cảnh vật: {0}  ·  {1}  ·  Đang hiển thị: {2}", "Scene: {0}  ·  {1}  ·  Showing: {2}", "風景: {0}  ·  {1}  ·  表示中: {2}", "场景：{0}  ·  {1}  ·  正在显示：{2}" },
        [nameof(Seconds)] = new[] { "{0} giây", "{0} s", "{0} 秒", "{0} 秒" },
        [nameof(Minutes)] = new[] { "{0} phút", "{0} min", "{0} 分", "{0} 分钟" },

        [nameof(TrayOpen)] = new[] { "Mở bảng điều khiển", "Open control panel", "コントロール パネルを開く", "打开控制面板" },
        [nameof(TrayScene)] = new[] { "Hoạt ảnh", "Animations", "アニメーション", "动画" },
        [nameof(TrayPanorama)] = new[] { "Toàn cảnh", "Panorama", "パノラマ", "全景" },
        [nameof(TrayTime)] = new[] { "Ngày & đêm (mặt trời / mặt trăng)", "Day & night (sun / moon)", "昼と夜（太陽 / 月）", "昼夜（太阳 / 月亮）" },
        [nameof(TraySeason)] = new[] { "Mùa", "Season", "季節", "季节" },
        [nameof(TrayRegion)] = new[] { "Khu vực & Cảnh vật", "Region & scenery", "地域と風景", "地区与景观" },
        [nameof(TrayPreview)] = new[] { "Xem trước thời tiết", "Preview weather", "天気のプレビュー", "预览天气" },
        [nameof(TrayRefresh)] = new[] { "Làm mới thời tiết & vị trí", "Refresh weather & location", "天気と現在地を更新", "刷新天气与位置" },
        [nameof(TrayReload)] = new[] { "Tải lại cấu hình", "Reload settings", "設定を再読み込み", "重新加载设置" },
        [nameof(TrayTrain)] = new[] { "Tàu hỏa ({0} phút/lượt)", "Train ({0} min/run)", "電車（{0} 分/回）", "火车（{0} 分钟/趟）" },
        [nameof(TrayPlane)] = new[] { "Máy bay ({0} phút/lượt)", "Airplane ({0} min/flight)", "飛行機（{0} 分/便）", "飞机（{0} 分钟/班）" },
        [nameof(TrayTraffic)] = new[] { "Giao thông đặc trưng khu vực", "Local traffic of the region", "地域ならではの交通", "当地特色交通" },
        [nameof(TrayAmbient)] = new[] { "Chim, đèn phố, cánh hoa", "Birds, street lights, petals", "鳥、街灯、花びら", "飞鸟、路灯、花瓣" },
        [nameof(TrayWeatherEffects)] = new[] { "Hiệu ứng thời tiết (mưa, mây, sấm, sương)", "Weather effects (rain, clouds, thunder, fog)", "天気エフェクト（雨、雲、雷、霧）", "天气效果（雨、云、雷、雾）" },
        [nameof(TrayContrastMenu)] = new[] { "Độ tương phản khay hệ thống", "System tray contrast", "システム トレイのコントラスト", "系统托盘对比度" },
        ["TrayContrast.auto"] = new[] { "Chữ và biểu tượng trắng (mặc định)", "White text and icons (default)", "白い文字とアイコン (既定)", "白色文字和图标（默认）" },
        ["TrayContrast.plate"] = new[] { "Giữ màu Windows, thêm nền tương phản", "Keep Windows colours, add a contrast plate", "Windows の色のまま、コントラスト プレートを追加", "保留 Windows 颜色，添加对比底板" },
        ["TrayContrast.off"] = new[] { "Tắt (như Windows)", "Off (as Windows draws it)", "オフ (Windows のまま)", "关闭（保持 Windows 原样）" },
        [nameof(TrayIconPadding)] = new[] { "Vùng đệm xám quanh icon", "Gray padding around icons", "アイコンの周りのグレーの余白", "图标周围的灰色衬底" },
        [nameof(TrayTimeCycle)] = new[] { "Theo chu kỳ ({0}/ngày)", "Cycle ({0}/day)", "周期（{0}/日）", "周期（{0}/天）" },
        [nameof(TrayWeatherFollowsRegion)] = new[] { "Thời tiết theo khu vực đã chọn", "Weather of the chosen region", "選んだ地域の天気を使う", "使用所选地区的天气" },
        [nameof(TipOn)] = new[] { "BẬT", "ON", "オン", "开" },
        [nameof(TipOff)] = new[] { "TẮT", "OFF", "オフ", "关" },
        [nameof(BalloonUpdated)] = new[] { "Đã cập nhật lên Halcyon Taskbar v{0}", "Updated to Halcyon Taskbar v{0}", "Halcyon Taskbar v{0} に更新しました", "已更新到 Halcyon Taskbar v{0}" },
        [nameof(BalloonNewVersion)] = new[] { "Có bản mới Halcyon Taskbar v{0} — mở bảng điều khiển để cập nhật.", "Halcyon Taskbar v{0} is available — open the control panel to update.", "Halcyon Taskbar v{0} が公開されています。コントロール パネルから更新できます。", "Halcyon Taskbar v{0} 已发布，请打开控制面板进行更新。" },
        [nameof(BalloonStoreNoManual)] = new[] { "{0} — không cần kiểm tra thủ công.", "{0} — no need to check by hand.", "{0}。手動で確認する必要はありません。", "{0}，无需手动检查。" },
        [nameof(BalloonEffectOff)] = new[] { "Đã tắt hiệu ứng ({0})", "Effects off ({0})", "エフェクトをオフにしました（{0}）", "已关闭效果（{0}）" },
        [nameof(BalloonEffectOn)] = new[] { "Đã bật hiệu ứng ({0})", "Effects on ({0})", "エフェクトをオンにしました（{0}）", "已开启效果（{0}）" },
        [nameof(BalloonBadHotkey)] = new[] { "Không hiểu phím tắt '{0}'. Sửa hotkey trong config.json.", "Unknown hotkey '{0}'. Fix \"hotkey\" in config.json.", "ホットキー「{0}」を認識できません。config.json の hotkey を修正してください。", "无法识别快捷键“{0}”。请在 config.json 中修改 hotkey。" },
        [nameof(BalloonHotkeyFailed)] = new[] { "Không đăng ký được {0} (có thể đang dùng bởi app khác). Đổi hotkey trong config.json.", "Couldn't register {0} (another app may be using it). Change \"hotkey\" in config.json.", "{0} を登録できませんでした（他のアプリが使用している可能性があります）。config.json の hotkey を変更してください。", "无法注册 {0}（可能已被其他应用占用）。请在 config.json 中更改 hotkey。" },
        [nameof(BalloonReloaded)] = new[] { "Đã tải lại cấu hình.", "Settings reloaded.", "設定を再読み込みしました。", "已重新加载设置。" },
        [nameof(BalloonRestartExplorerOnce)] = new[]
        {
            "Hãy khởi động lại Windows Explorer hoặc đăng xuất một lần để nạp TaskbarTap mới: chữ và biểu tượng khay luôn trắng ở chế độ sáng, và taskbar trở lại đúng như cũ khi thoát app.",
            "Restart Windows Explorer or sign out once so the new TaskbarTap loads: tray text and icons stay white in light mode, and the taskbar comes back exactly as it was when you quit.",
            "新しい TaskbarTap を読み込むため、Windows エクスプローラーを一度再起動するか、サインアウトしてください。ライト モードでもトレイの文字とアイコンが白になり、終了時にタスクバーが元どおりに戻ります。",
            "请重启一次 Windows 资源管理器或注销一次以加载新的 TaskbarTap：浅色模式下托盘文字和图标保持白色，退出时任务栏也会完全恢复原样。"
        },
        [nameof(CrashMessage)] = new[]
        {
            "Halcyon Taskbar gặp lỗi và đã dừng.\n\n{0}\n\nXem log: %LOCALAPPDATA%\\AudioTaskbar\\app.log",
            "Halcyon Taskbar ran into an error and stopped.\n\n{0}\n\nLog: %LOCALAPPDATA%\\AudioTaskbar\\app.log",
            "Halcyon Taskbar でエラーが発生したため停止しました。\n\n{0}\n\nログ: %LOCALAPPDATA%\\AudioTaskbar\\app.log",
            "Halcyon Taskbar 出错并已停止。\n\n{0}\n\n日志：%LOCALAPPDATA%\\AudioTaskbar\\app.log"
        },

        [nameof(StageChecking)] = new[] { "Đang kiểm tra…", "Checking…", "確認しています…", "正在检查…" },
        [nameof(StageDownloading)] = new[] { "Đang tải v{0}…", "Downloading v{0}…", "v{0} をダウンロードしています…", "正在下载 v{0}…" },
        [nameof(StageNoWrite)] = new[]
        {
            "Không có quyền ghi vào thư mục của ứng dụng — hãy chép AudioTaskbar.exe ra thư mục khác (ví dụ Desktop) rồi cập nhật.",
            "No permission to write to the app's folder — copy AudioTaskbar.exe to another folder (for example the Desktop), then update.",
            "アプリのフォルダーに書き込む権限がありません。AudioTaskbar.exe を別のフォルダー（デスクトップなど）にコピーしてから更新してください。",
            "没有写入应用所在文件夹的权限。请将 AudioTaskbar.exe 复制到其他文件夹（例如桌面）后再更新。"
        },
        [nameof(StageDownloadFailed)] = new[] { "Không tải được bản cập nhật lúc này.", "Couldn't download the update right now.", "現在、アップデートをダウンロードできません。", "暂时无法下载更新。" },
        [nameof(StageUpdating)] = new[] { "Đang cập nhật lên v{0} (app sẽ tự khởi động lại)…", "Updating to v{0} (the app will restart)…", "v{0} に更新しています（アプリは自動で再起動します）…", "正在更新到 v{0}（应用将自动重启）…" },
        [nameof(StageInstalling)] = new[] { "Đang cài v{0} (app sẽ tự khởi động lại)…", "Installing v{0} (the app will restart)…", "v{0} をインストールしています（アプリは自動で再起動します）…", "正在安装 v{0}（应用将自动重启）…" },
        [nameof(UpdNoRelease)] = new[] { "Hiện chưa có bản phát hành mới.", "No new release yet.", "新しいリリースはまだありません。", "暂无新版本。" },
        [nameof(UpdCannotCheck)] = new[] { "Không thể kiểm tra cập nhật lúc này.", "Can't check for updates right now.", "現在、アップデートを確認できません。", "暂时无法检查更新。" },
        [nameof(UpdInvalid)] = new[] { "Bản cập nhật không hợp lệ nên đã được bỏ qua.", "The update was not valid and was skipped.", "アップデートが無効なため、スキップしました。", "更新无效，已跳过。" },
        [nameof(UpdAvailable)] = new[] { "Có bản mới v{0}.", "Version v{0} is available.", "新しいバージョン v{0} があります。", "有新版本 v{0}。" },
        [nameof(UpdUpToDate)] = new[] { "Bạn đang dùng bản mới nhất (v{0}).", "You have the latest version (v{0}).", "最新バージョンを使用しています（v{0}）。", "你使用的是最新版本（v{0}）。" },
        [nameof(UpdNoChecksum)] = new[] { "Bản cập nhật chưa có mã kiểm tra SHA-256 nên không được tự cài.", "The update has no SHA-256 checksum, so it is not installed automatically.", "アップデートに SHA-256 チェックサムがないため、自動ではインストールしません。", "该更新没有 SHA-256 校验值，因此不会自动安装。" },
        [nameof(UpdChecksumMismatch)] = new[] { "Tệp cập nhật bị hỏng hoặc bị thay đổi (SHA-256 không khớp) — đã hủy cập nhật.", "The update file is damaged or was changed (SHA-256 mismatch) — the update was canceled.", "アップデート ファイルが破損しているか改ざんされています（SHA-256 が一致しません）。更新を中止しました。", "更新文件已损坏或被篡改（SHA-256 不匹配），已取消更新。" },
        [nameof(StoreStartupDisabled)] = new[]
        {
            "Windows đã tắt 'Khởi động cùng Windows' cho Halcyon Taskbar. Hãy bật lại trong Cài đặt → Ứng dụng → Khởi động (hoặc Trình quản lý tác vụ → Khởi động) rồi thử lần nữa.",
            "Windows turned off 'Start with Windows' for Halcyon Taskbar. Turn it back on in Settings → Apps → Startup (or Task Manager → Startup apps), then try again.",
            "Windows によって Halcyon Taskbar の「Windows の起動時に開始」がオフになっています。設定 → アプリ → スタートアップ（またはタスク マネージャー → スタートアップ アプリ）でオンに戻してから、もう一度お試しください。",
            "Windows 已关闭 Halcyon Taskbar 的“随 Windows 启动”。请在“设置 → 应用 → 启动”（或“任务管理器 → 启动应用”）中重新开启，然后重试。"
        },
        [nameof(StoreStartupFailed)] = new[] { "Không bật được khởi động cùng Windows (trạng thái: {0}).", "Couldn't turn on Start with Windows (state: {0}).", "「Windows の起動時に開始」をオンにできませんでした（状態: {0}）。", "无法开启“随 Windows 启动”（状态：{0}）。" },
        [nameof(CityNotFound)] = new[] { "Không tìm thấy thành phố: {0}", "City not found: {0}", "都市が見つかりません: {0}", "找不到城市：{0}" },
        [nameof(LocationFailed)] = new[] { "Không xác định được vị trí: {0}", "Couldn't determine the location: {0}", "現在地を特定できませんでした: {0}", "无法确定位置：{0}" },

        ["Season.real"] = new[] { "Thực tế", "Real (by date)", "実際の季節", "实际季节" },
        ["Season.cycle"] = new[] { "Tự đổi mùa", "Rotate seasons", "季節を自動で切り替え", "自动轮换季节" },
        ["Season.spring"] = new[] { "Mùa xuân", "Spring", "春", "春季" },
        ["Season.summer"] = new[] { "Mùa hè", "Summer", "夏", "夏季" },
        ["Season.autumn"] = new[] { "Mùa thu", "Autumn", "秋", "秋季" },
        ["Season.winter"] = new[] { "Mùa đông", "Winter", "冬", "冬季" },

        ["Weather.live"] = new[] { "Thực tế", "Live", "実際の天気", "实时天气" },
        ["Weather.random"] = new[] { "Ngẫu nhiên", "Random", "ランダム", "随机" },
        ["Weather.sunny"] = new[] { "Nắng đẹp", "Sunny", "快晴", "晴朗" },
        ["Weather.cloudy"] = new[] { "Mây trôi", "Drifting clouds", "流れる雲", "浮云" },
        ["Weather.rain"] = new[] { "Mưa rào", "Rain showers", "にわか雨", "阵雨" },
        ["Weather.storm"] = new[] { "Giông bão", "Thunderstorm", "雷雨", "雷暴" },
        ["Weather.snow"] = new[] { "Tuyết rơi", "Snowfall", "雪", "下雪" },
        ["Weather.night"] = new[] { "Đêm sao", "Starry night", "星空", "星夜" },

        ["Time.cycle"] = new[] { "Theo chu kỳ tùy chỉnh", "Custom cycle", "カスタム周期", "自定义周期" },
        ["Time.real"] = new[] { "Theo giờ thật", "Real time", "実際の時刻", "真实时间" },
        ["Time.day"] = new[] { "Cố định ban ngày", "Always day", "常に昼", "始终白天" },
        ["Time.night"] = new[] { "Cố định ban đêm", "Always night", "常に夜", "始终夜晚" },

        ["Region.auto"] = new[] { "Tự động theo máy", "Automatic (this PC's location)", "自動（この PC の場所）", "自动（按本机位置）" },
        ["Region.hcmc"] = new[] { "TP. Hồ Chí Minh", "Ho Chi Minh City", "ホーチミン市", "胡志明市" },
        ["Region.baria-vungtau"] = new[] { "Bà Rịa – Vũng Tàu", "Ba Ria – Vung Tau", "バリア＝ブンタウ", "巴地–头顿" },
        ["Region.hanoi"] = new[] { "Hà Nội", "Hanoi", "ハノイ", "河内" },
        ["Region.danang-hoian"] = new[] { "Đà Nẵng – Hội An", "Da Nang – Hoi An", "ダナン – ホイアン", "岘港 – 会安" },
        ["Region.tokyo"] = new[] { "Tokyo / Nhật Bản", "Tokyo / Japan", "東京 / 日本", "东京 / 日本" },
        ["Region.paris"] = new[] { "Paris / Pháp", "Paris / France", "パリ / フランス", "巴黎 / 法国" },
        ["Region.sydney"] = new[] { "Sydney / Úc", "Sydney / Australia", "シドニー / オーストラリア", "悉尼 / 澳大利亚" },
        ["Region.newyork"] = new[] { "New York / Mỹ", "New York / USA", "ニューヨーク / アメリカ", "纽约 / 美国" },
        ["Region.default"] = new[] { "Mặc định – Quê hương & Đô thị", "Default – Countryside & City", "デフォルト – 田舎と街", "默认 – 乡村与城市" },
        ["Region.default.pick"] = new[] { "Mặc định (quê hương & đô thị)", "Default (countryside & city)", "デフォルト（田舎と街）", "默认（乡村与城市）" },

        ["Sound.rain"] = new[] { "Mưa rơi", "Rain", "雨音", "雨声" },
        ["Sound.thunder"] = new[] { "Sấm sét", "Thunder", "雷鳴", "雷声" },
        ["Sound.wind"] = new[] { "Gió", "Wind", "風", "风声" },
        ["Sound.traffic"] = new[] { "Xe cộ", "Traffic", "車の音", "车流声" },
        ["Sound.horns"] = new[] { "Còi xe", "Car horns", "クラクション", "汽车喇叭" },
        ["Sound.train"] = new[] { "Tàu hỏa (xa / gần)", "Train (far / near)", "電車（遠く / 近く）", "火车（远 / 近）" },
        ["Sound.airplane"] = new[] { "Máy bay (cất cánh)", "Airplane (takeoff)", "飛行機（離陸）", "飞机（起飞）" },
        ["Sound.birds"] = new[] { "Chim hót", "Birdsong", "鳥のさえずり", "鸟鸣" },
        ["Sound.insects"] = new[] { "Côn trùng, ve, dế", "Insects, cicadas, crickets", "虫、セミ、コオロギ", "昆虫、蝉、蟋蟀" },
        ["Sound.animals"] = new[] { "Ếch, chó, gà gáy", "Frogs, dogs, roosters", "カエル、犬、ニワトリ", "蛙鸣、狗吠、鸡啼" },
        ["Sound.waves"] = new[] { "Sóng nước", "Waves", "波の音", "海浪" },

        ["Wx.clear"] = new[] { "Nắng", "Sunny", "晴れ", "晴" },
        ["Wx.clearNight"] = new[] { "Đêm quang", "Clear night", "晴れた夜", "晴朗夜空" },
        ["Wx.fewClouds"] = new[] { "Ít mây", "Mostly clear", "おおむね晴れ", "少云" },
        ["Wx.fewCloudsNight"] = new[] { "Đêm ít mây", "Mostly clear night", "おおむね晴れた夜", "少云夜空" },
        ["Wx.scattered"] = new[] { "Mây rải rác", "Partly cloudy", "晴れ時々くもり", "局部多云" },
        ["Wx.overcast"] = new[] { "Nhiều mây", "Cloudy", "くもり", "多云" },
        ["Wx.fog"] = new[] { "Sương mù", "Fog", "霧", "雾" },
        ["Wx.drizzle"] = new[] { "Mưa phùn", "Drizzle", "霧雨", "毛毛雨" },
        ["Wx.rain"] = new[] { "Mưa", "Rain", "雨", "雨" },
        ["Wx.lightSnow"] = new[] { "Tuyết nhẹ", "Light snow", "小雪", "小雪" },
        ["Wx.snow"] = new[] { "Tuyết rơi", "Snow", "雪", "降雪" },
        ["Wx.heavySnow"] = new[] { "Tuyết dày", "Heavy snow", "大雪", "大雪" },
        ["Wx.thunder"] = new[] { "Dông", "Thunderstorm", "雷雨", "雷阵雨" },
        ["Wx.unknown"] = new[] { "Thời tiết", "Weather", "天気", "天气" },

        ["Scene.diorama"] = new[] { "Diorama thời tiết", "Weather diorama", "天気のジオラマ", "天气立体景" },
        ["Scene.leaf-twilight"] = new[] { "Hoàng hôn làng lá", "Leaf-village twilight", "里の黄昏", "叶隐黄昏" },
        ["Scene.pirate-horizon"] = new[] { "Chân trời hải tặc", "Pirate horizon", "海賊の水平線", "海盗地平线" },
        ["Scene.martial-aura"] = new[] { "Bầu trời khí chiến", "Martial aura sky", "闘気の空", "斗气长空" },
        ["Scene.wisteria-breath"] = new[] { "Tử đằng hơi thở", "Wisteria breath", "藤の呼吸", "紫藤呼吸" },
        ["Scene.beyond-walls"] = new[] { "Ngoài tường thành", "Beyond the walls", "壁の向こう", "城墙之外" },
        ["Scene.spice-dunes"] = new[] { "Cồn cát gia vị", "Spice dunes", "香辛料の砂丘", "香料沙丘" },
        ["Scene.cosmic-portal"] = new[] { "Cổng vũ trụ", "Cosmic portal", "宇宙の門", "宇宙之门" },
        ["Scene.neon-metropolis"] = new[] { "Đô thị neon", "Neon metropolis", "ネオン都市", "霓虹都市" },
        ["Scene.mana-sky"] = new[] { "Bầu trời mana", "Mana sky", "マナの空", "魔力天空" },
        ["Scene.grimoire-storm"] = new[] { "Bão ma đạo thư", "Grimoire storm", "魔導書の嵐", "魔导书风暴" },
        ["Scene.heroic-dawn"] = new[] { "Bình minh anh hùng", "Heroic dawn", "英雄の夜明け", "英雄黎明" },
        ["Scene.blood-moon-alley"] = new[] { "Ngõ trăng máu", "Blood-moon alley", "血月の路地", "血月小巷" },
        ["Scene.floating-castle"] = new[] { "Lâu đài trên mây", "Floating sky castle", "雲上の城", "云上浮城" },
        ["Scene.shadow-monarch"] = new[] { "Quân vương bóng tối", "Shadow sovereign", "影の君主", "暗影君主" },
        ["Scene.ink-sword-qi"] = new[] { "Thủy mặc kiếm ý", "Ink-wash sword qi", "水墨の剣気", "水墨剑意" },
    };
}
