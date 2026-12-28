using System.Globalization;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace AudioTaskbar;

public sealed class AppConfig
{
    public int BarCount { get; set; } = 72;
    public float Sensitivity { get; set; } = 1.0f;
    public bool AutoGain { get; set; } = true;
    public float Opacity { get; set; } = 0.52f;
    public float BarOpacity { get; set; } = 0.78f;
    public string ColorLow { get; set; } = "#071526";
    public string ColorMid { get; set; } = "#2EE6A6";
    public string ColorHigh { get; set; } = "#7AE7FF";
    public string BarColor { get; set; } = "#E8F4FF";
    public bool BarColorByFrequency { get; set; } = true;
    public int Fps { get; set; } = 30;
    public int FftSize { get; set; } = 2048;
    public string Mode { get; set; } = "diorama";
    public float BarHeightPercent { get; set; } = 62f;
    public float BarGapPercent { get; set; } = 32f;
    public float Smoothing { get; set; } = 0.72f;
    public float ColorAttack { get; set; } = 0.28f;
    public float ColorRelease { get; set; } = 0.07f;
    public float MinFreq { get; set; } = 30f;
    public float MaxFreq { get; set; } = 16000f;
    public bool ShowOnAllMonitors { get; set; } = true;
    public bool PeakHold { get; set; } = true;
    public float PeakDecay { get; set; } = 0.025f;
    public bool HideWhenFullscreen { get; set; } = true;

    // v2
    public string Preset { get; set; } = "aurora";
    public float Intensity { get; set; } = 1.0f;
    public bool IdleFade { get; set; } = false;
    public float IdleFadeSeconds { get; set; } = 1.6f;
    public bool IconSafeFade { get; set; } = true;
    public int IconSafePadding { get; set; } = 28;
    public bool FuseIntoTaskbar { get; set; } = false;
    public bool MakeTaskbarTransparent { get; set; } = false;
    public string Hotkey { get; set; } = "F8";
    /// <summary>Solid taskbar base (1 = fully opaque, wallpaper cannot bleed through).</summary>
    public float BackdropOpacity { get; set; } = 1.0f;
    /// <summary>Seal the real taskbar so wallpaper/mica cannot show through, including behind icons.</summary>
    public bool BlockWallpaper { get; set; } = true;
    public bool MirroredBars { get; set; } = true;
    public bool ShowSpectrum { get; set; } = false;
    public bool ShowWaveform { get; set; } = false;
    public bool ShowWeather { get; set; } = true;
    public bool ShowWeatherAmbient { get; set; } = true;
    public string WeatherPosition { get; set; } = "left";
    public string WeatherUnits { get; set; } = "celsius";
    public string WeatherCity { get; set; } = "";
    public double? WeatherLatitude { get; set; }
    public double? WeatherLongitude { get; set; }
    public int WeatherRefreshMinutes { get; set; } = 15;
    public bool WeatherOnPrimaryOnly { get; set; } = true;
    public bool EnableAudio { get; set; } = false;
    /// <summary>
    /// Taskbar panorama: <c>diorama</c> (living regional weather, default) or a cinematic scene id
    /// such as <c>leaf-twilight</c>. Unknown values fall back to <c>diorama</c>.
    /// </summary>
    public string SceneMode { get; set; } = SceneCatalog.Diorama;
    /// <summary>v4 living scenery.</summary>
    public bool ShowTrain { get; set; } = true;
    public bool ShowCyclist { get; set; } = true;
    public bool ShowAmbientDetails { get; set; } = true;
    public bool ShowWeatherEffects { get; set; } = true;
    /// <summary>live | sunny | cloudy | rain | storm | night</summary>
    public string WeatherPreview { get; set; } = "live";

    // v5
    /// <summary>
    /// Minutes for one full train lifecycle: it arrives and slows down, stops at the platform, passengers get off and on,
    /// then it departs and speeds up and leaves (v5.4; it used to be a plain left→right crossing).
    /// </summary>
    public float TrainCrossingMinutes { get; set; } = DefaultTrainCycleMinutes;
    /// <summary>v5.4: 2 minutes per train lifecycle (was 1 when it only crossed). A value the user already saved is never changed.</summary>
    public const float DefaultTrainCycleMinutes = 2f;
    /// <summary>"auto" (detect from machine location) or a region id: hcmc, baria-vungtau, hanoi, danang-hoian, tokyo, paris, default.</summary>
    public string RegionMode { get; set; } = "auto";
    /// <summary>Removed in v5.4 (weather and location info now live only in the control panel). Kept so old config files still load; ignored.</summary>
    public bool ShowWeatherHud { get; set; } = false;
    /// <summary>When a region is picked manually, fetch that region's weather instead of the machine's.</summary>
    public bool WeatherFollowsRegion { get; set; } = false;
    /// <summary>Seconds to wait for the TAP DLL inside Explorer before using safe mode.</summary>
    public float TapTimeoutSeconds { get; set; } = 3.5f;
    /// <summary>"auto" = try the Explorer TAP for true behind-icon mode; "off" = always UIA icon-safe mode.</summary>
    public string TapMode { get; set; } = "auto";

    // v5.1
    /// <summary>"cycle" = accelerated day (one full 24 h day every <see cref="DayCycleMinutes"/>); "real" = wall clock.</summary>
    public string TimeMode { get; set; } = "cycle";
    /// <summary>Real minutes for one full virtual day in cycle mode.</summary>
    public float DayCycleMinutes { get; set; } = 30f;
    public const float MinDayCycleMinutes = 0.5f;
    public const float MaxDayCycleMinutes = 10080f;
    /// <summary>Shift of the virtual clock in hours (cycle mode), e.g. 6 to start a cycle near dawn.</summary>
    public float DayCycleOffsetHours { get; set; } = 0f;
    /// <summary>Config schema version used for one-time migrations (51 = v5.1).</summary>
    public int ConfigVersion { get; set; } = 0;

    // v5.3 portal + auto-update
    /// <summary>Show the control portal when the user launches the app manually (autostart always uses --minimized).</summary>
    public bool StartMinimized { get; set; } = false;
    /// <summary>Check for new releases on startup (after 10 s) and every 6 hours.</summary>
    public bool AutoUpdateEnabled { get; set; } = true;
    /// <summary>Download, verify (SHA-256) and install a newer release silently, then relaunch.</summary>
    public bool AutoUpdateSilentInstall { get; set; } = true;
    /// <summary>Current GitHub Releases repository after the rename from <see cref="LegacyUpdateRepo"/>.</summary>
    public const string OfficialUpdateRepo = "Hieunguyen00000/HalcyonTaskbar";
    /// <summary>
    /// Previous GitHub repository name. GitHub 301-redirects the old path, so already-installed
    /// builds that still have this value saved keep updating; <see cref="Normalize"/> and
    /// <see cref="ConfigStore.Load"/> also rewrite it to <see cref="OfficialUpdateRepo"/>.
    /// </summary>
    public const string LegacyUpdateRepo = "Hieunguyen00000/AudioTaskbar";
    /// <summary>GitHub "owner/repo" whose public Releases feed the updater (must be public for anonymous users).</summary>
    public string UpdateRepo { get; set; } = OfficialUpdateRepo;

    public static bool IsLegacyUpdateRepo(string? repo)
        => string.Equals((repo ?? "").Trim().Trim('/'), LegacyUpdateRepo, StringComparison.OrdinalIgnoreCase);

    /// <summary>Optional static latest.json manifest URL; overrides the GitHub Releases API when set.</summary>
    public string UpdateFeedUrl { get; set; } = "";

    // v5.4
    /// <summary>
    /// Show the soft grey plate / margin that keeps taskbar icons readable (the dimmed band behind each icon and the
    /// guard gap around it). Off = the scenery runs right up to the icons.
    /// </summary>
    public bool ShowIconPadding { get; set; } = true;
    /// <summary>
    /// v5.5.0 contrast for the system tray (clock, volume, network) over the scene: auto (light mode: white tray via
    /// TaskbarTap, or a light plate when that is unavailable), plate (always a contrast plate, tray untouched), off.
    /// </summary>
    public string TrayContrast { get; set; } = AudioTaskbar.TrayContrast.Auto;
    /// <summary>
    /// spring | summer | autumn | winter (fixed), cycle ("Tự đổi mùa": a new season every <see cref="SeasonCycleMinutes"/>)
    /// or real ("Thực tế": the real season for today's date at the scene's location, see <see cref="Seasons.RealAt"/>).
    /// Summer is the look of earlier versions.
    /// </summary>
    public string Season { get; set; } = "summer";
    /// <summary>Removed in v5.4.2 (now <c>season: "cycle"</c>). Only read so old files migrate; never written.</summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]
    public bool SeasonCycleEnabled { get; set; } = false;
    public float SeasonCycleMinutes { get; set; } = 30f;
    public const float MinSeasonCycleMinutes = 0.5f;
    public const float MaxSeasonCycleMinutes = 10080f;
    /// <summary>
    /// Removed in v5.4.2 together with the "Tự đổi thời tiết" setting: off | interval | random. Only read so old files migrate
    /// (interval / random → <c>weatherPreview: "random"</c>, "Ngẫu nhiên"); never written.
    /// </summary>
    public string? WeatherCycleMode { get; set; }
    /// <summary>Legacy v5.4 interval length; only used to migrate the interval mode to a single wait. Never written.</summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]
    public float WeatherCycleMinutes { get; set; }
    /// <summary>
    /// Minutes between random weather changes when <see cref="WeatherPreview"/> is "random" (0.5–1440).
    /// Default is 12.5: the midpoint of the old 5–20 range, so a config that never left those defaults
    /// keeps the same typical wait.
    /// </summary>
    public float WeatherCycleRandomMinutes { get; set; }
    /// <summary>Removed: lower end of a random wait. Only read so old files migrate; never written.</summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]
    public float WeatherCycleRandomMinMinutes { get; set; }
    /// <summary>Removed: upper end of a random wait. Only read so old files migrate; never written.</summary>
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]
    public float WeatherCycleRandomMaxMinutes { get; set; }
    public const float MinWeatherCycleMinutes = 0.5f;
    public const float MaxWeatherCycleMinutes = 1440f;
    public const float DefaultWeatherCycleMinutes = 12.5f;
    /// <summary>Ambient sound master volume 0..100. 0 on first run and after migrating an older config.</summary>
    public int SoundMasterVolume { get; set; } = 0;
    /// <summary>
    /// Per-effect volume 0..100 by effect id (rain, thunder, wind, traffic, horns, train, airplane, birds, insects, animals, waves).
    /// With <see cref="SoundAutoMix"/> on, only the ids in <see cref="SoundManual"/> use these values; the others follow the scene.
    /// </summary>
    public Dictionary<string, int> SoundVolumes { get; set; } = new();
    /// <summary>
    /// v5.4.2 "Tự phối theo cảnh": every effect the user has not set by hand gets a standard volume that follows the region,
    /// weather, season and time of day (<see cref="SoundMix.Preset"/>). Never touches <see cref="SoundMasterVolume"/>.
    /// </summary>
    public bool SoundAutoMix { get; set; } = true;
    /// <summary>Effect ids the user set by hand while the automatic mix is on; their <see cref="SoundVolumes"/> value is kept as is.</summary>
    public List<string> SoundManual { get; set; } = new();
    /// <summary>
    /// v5.5 interface language: "vi" (Tiếng Việt, default) | "en" | "ja" | "zh-Hans". A file without the key, or with an
    /// unknown value, stays Vietnamese; no schema bump is needed.
    /// </summary>
    public string Language { get; set; } = AudioTaskbar.Lang.Vi;
    /// <summary>v5.4.2 airplane: it appears low in the air at the left, climbs, cruises across the middle, then descends and leaves at the right. No runway; it never touches the ground. Cycle minutes is how often a flight passes.</summary>
    public bool ShowAirplane { get; set; } = true;
    /// <summary>Minutes between flights (one climb / cruise / descent cycle plus a gap).</summary>
    public float AirplaneCycleMinutes { get; set; } = 3f;
    public const float MinAirplaneCycleMinutes = 0.5f;
    public const float MaxAirplaneCycleMinutes = 240f;
    public const float DefaultAirplaneCycleMinutes = 3f;
    /// <summary>
    /// Config schema: 51 = v5.1, 54 = v5.4 sounds / seasons / cycles, 55 = v5.4 airplane + train lifecycle,
    /// 56 = v5.4.2 season and weather modes in their dropdowns, automatic sound mix, Rome / Giza / Santorini removed.
    /// </summary>
    public const int CurrentConfigVersion = 56;

    /// <summary>Runtime only (never saved): weather chosen by "Ngẫu nhiên", or null.</summary>
    [JsonIgnore] public string? RuntimeWeather { get; set; }
    /// <summary>Runtime only (never saved): season resolved for "Tự đổi mùa" / "Thực tế", or null.</summary>
    [JsonIgnore] public string? RuntimeSeason { get; set; }
    /// <summary>Weather shown right now: the random pick when "Ngẫu nhiên" is on (live until the first pick), otherwise the user's pick.</summary>
    [JsonIgnore] public string EffectiveWeather => RuntimeWeather ?? (WeatherPreview == WeatherCycle.Random ? "live" : WeatherPreview);
    /// <summary>Season shown right now (always one of the four seasons).</summary>
    [JsonIgnore] public string EffectiveSeason => RuntimeSeason ?? (Seasons.IsFixed(Season) ? Season
        : Seasons.Id(Seasons.RealAt(DateTime.Now, Seasons.FallbackLatitude)));

    [JsonIgnore] public Color RgbaLow { get; private set; }
    [JsonIgnore] public Color RgbaMid { get; private set; }
    [JsonIgnore] public Color RgbaHigh { get; private set; }
    [JsonIgnore] public Color RgbaBar { get; private set; }
    [JsonIgnore] public float EffectiveOpacity { get; private set; }
    [JsonIgnore] public float EffectiveBarOpacity { get; private set; }

    public void Normalize()
    {
        BarCount = Math.Clamp(BarCount, 8, 256);
        Sensitivity = Math.Clamp(Sensitivity, 0.05f, 8f);
        Opacity = Math.Clamp(Opacity, 0f, 1f);
        BarOpacity = Math.Clamp(BarOpacity, 0f, 1f);
        Fps = Math.Clamp(Fps, 15, 90);
        int fft = FftSize;
        if (fft < 512) fft = 512;
        if (fft > 8192) fft = 8192;
        int p = 1;
        while (p < fft) p <<= 1;
        FftSize = p;
        BarHeightPercent = Math.Clamp(BarHeightPercent, 10f, 100f);
        BarGapPercent = Math.Clamp(BarGapPercent, 0f, 80f);
        Smoothing = Math.Clamp(Smoothing, 0f, 0.95f);
        ColorAttack = Math.Clamp(ColorAttack, 0.01f, 1f);
        ColorRelease = Math.Clamp(ColorRelease, 0.01f, 1f);
        MinFreq = Math.Clamp(MinFreq, 10f, 2000f);
        MaxFreq = Math.Max(MinFreq + 100f, Math.Clamp(MaxFreq, 200f, 24000f));
        PeakDecay = Math.Clamp(PeakDecay, 0.005f, 0.5f);
        Intensity = Math.Clamp(Intensity, 0.25f, 2f);
        IdleFadeSeconds = Math.Clamp(IdleFadeSeconds, 0.3f, 8f);
        IconSafePadding = Math.Clamp(IconSafePadding, 0, 200);
        TrayContrast = AudioTaskbar.TrayContrast.Normalize(TrayContrast);
        WeatherRefreshMinutes = Math.Clamp(WeatherRefreshMinutes, 5, 120);
        TrainCrossingMinutes = float.IsFinite(TrainCrossingMinutes) ? Math.Clamp(TrainCrossingMinutes, 0.25f, 240f) : DefaultTrainCycleMinutes;
        AirplaneCycleMinutes = float.IsFinite(AirplaneCycleMinutes) && AirplaneCycleMinutes > 0f
            ? Math.Clamp(AirplaneCycleMinutes, MinAirplaneCycleMinutes, MaxAirplaneCycleMinutes) : DefaultAirplaneCycleMinutes;
        TimeMode = NormalizeTimeMode(TimeMode);
        // v5.3.1: any custom cycle length from 30 s to 7 days; only invalid values (<= 0, NaN, ∞) fall back to 30.
        DayCycleMinutes = float.IsFinite(DayCycleMinutes) && DayCycleMinutes > 0f
            ? Math.Clamp(DayCycleMinutes, MinDayCycleMinutes, MaxDayCycleMinutes) : 30f;
        DayCycleOffsetHours = float.IsFinite(DayCycleOffsetHours) ? ((DayCycleOffsetHours % 24f) + 24f) % 24f : 0f;
        RegionMode = RegionCatalog.NormalizeMode(RegionMode);
        TapMode = (TapMode ?? "auto").Trim().ToLowerInvariant() is "off" or "safe" or "false" ? "off" : "auto";
        TapTimeoutSeconds = float.IsFinite(TapTimeoutSeconds) ? Math.Clamp(TapTimeoutSeconds, 1.5f, 8f) : 3.5f;
        Opacity = float.IsFinite(Opacity) ? Opacity : 0.52f;
        BackdropOpacity = float.IsFinite(BackdropOpacity) ? BackdropOpacity : 1f;
        UpdateRepo = (UpdateRepo ?? "").Trim().Trim('/');
        if (UpdateRepo.Length == 0 || UpdateRepo.Count(c => c == '/') != 1 || IsLegacyUpdateRepo(UpdateRepo))
            UpdateRepo = OfficialUpdateRepo;
        UpdateFeedUrl = (UpdateFeedUrl ?? "").Trim();
        Season = Seasons.NormalizeMode(Season);
        // Legacy v5.4 switches fold into the dropdowns (idempotent, so it also fixes hand-edited files).
        if (SeasonCycleEnabled) { Season = Seasons.Cycle; SeasonCycleEnabled = false; }
        SeasonCycleMinutes = float.IsFinite(SeasonCycleMinutes) && SeasonCycleMinutes > 0f
            ? Math.Clamp(SeasonCycleMinutes, MinSeasonCycleMinutes, MaxSeasonCycleMinutes) : 30f;
        string legacyCycle = WeatherCycle.NormalizeMode(WeatherCycleMode);
        WeatherCycleRandomMinutes = ResolveWeatherCycleMinutes(WeatherCycleRandomMinutes, WeatherCycleRandomMinMinutes, WeatherCycleRandomMaxMinutes, legacyCycle, WeatherCycleMinutes);
        WeatherCycleMode = null;
        WeatherCycleMinutes = 0f;
        WeatherCycleRandomMinMinutes = 0f;
        WeatherCycleRandomMaxMinutes = 0f;
        Language = AudioTaskbar.Lang.Normalize(Language);
        SceneMode = SceneCatalog.Normalize(SceneMode);
        SoundMasterVolume = Math.Clamp(SoundMasterVolume, 0, 100);
        var vols = new Dictionary<string, int>();
        foreach (var id in SoundEffects.Ids)
            vols[id] = SoundVolumes is not null && SoundVolumes.TryGetValue(id, out var v) ? Math.Clamp(v, 0, 100) : 0;
        SoundVolumes = vols;
        SoundManual = (SoundManual ?? new()).Where(SoundEffects.IsKnown).Distinct().ToList();
        if (UpdateFeedUrl.Length > 0 && !(Uri.TryCreate(UpdateFeedUrl, UriKind.Absolute, out var feed) && (feed.Scheme == Uri.UriSchemeHttps || feed.Scheme == Uri.UriSchemeHttp)))
            UpdateFeedUrl = "";

        Mode = (Mode ?? "diorama").Trim().ToLowerInvariant();
        if (Mode is "diorama" or "scene")
        {
            // v4: spectrum/waveform stay off unless the user explicitly turns them back on.
        }
        else if (Mode is not ("spectrum" or "waveform" or "both"))
        {
            Mode = "diorama";
        }
        else if (!ShowSpectrum && !ShowWaveform)
        {
            ShowSpectrum = Mode is "spectrum" or "both";
            ShowWaveform = Mode is "waveform" or "both";
        }

        WeatherPreview = (WeatherPreview ?? "live").Trim().ToLowerInvariant();
        WeatherPreview = WeatherPreview switch
        {
            "random" or "ngau nhien" or "ngẫu nhiên" => WeatherCycle.Random,
            "sunny" or "nang" or "nắng" or "nắng đẹp" or "nang dep" => "sunny",
            "cloudy" or "may" or "mây" or "mây trôi" or "may troi" => "cloudy",
            "rain" or "mua" or "mưa" or "mưa rào" or "mua rao" => "rain",
            "storm" or "giong" or "giông" or "giông bão" or "giong bao" => "storm",
            "night" or "dem" or "đêm" or "đêm sao" or "dem sao" => "night",
            "snow" or "tuyet" or "tuyết" or "tuyết rơi" or "tuyet roi" => "snow",
            _ => "live"
        };
        if (legacyCycle != WeatherCycle.Off) WeatherPreview = WeatherCycle.Random;

        WeatherPosition = (WeatherPosition ?? "left").Trim().ToLowerInvariant();
        if (WeatherPosition is not ("left" or "right")) WeatherPosition = "left";
        WeatherUnits = (WeatherUnits ?? "celsius").Trim().ToLowerInvariant();
        if (WeatherUnits is "f" or "fahrenheit" or "°f") WeatherUnits = "fahrenheit";
        else WeatherUnits = "celsius";
        WeatherCity = (WeatherCity ?? "").Trim();
        Preset = (Preset ?? "aurora").Trim().ToLowerInvariant();
        if (string.IsNullOrWhiteSpace(Hotkey)) Hotkey = "F8";
        else Hotkey = Hotkey.Trim();
        // v5.3: wallpaper blocking is always on (opaque backdrop behind the taskbar) — not user-configurable.
        BlockWallpaper = true;
        BackdropOpacity = 1f;

        RgbaLow = ParseColor(ColorLow, Color.FromArgb(255, 7, 21, 38));
        RgbaMid = ParseColor(ColorMid, Color.FromArgb(255, 46, 230, 166));
        RgbaHigh = ParseColor(ColorHigh, Color.FromArgb(255, 122, 231, 255));
        RgbaBar = ParseColor(BarColor, Color.FromArgb(255, 232, 244, 255));
        EffectiveOpacity = Math.Clamp(Opacity * Intensity, 0f, 1f);
        EffectiveBarOpacity = Math.Clamp(BarOpacity * Intensity, 0f, 1f);
    }

    /// <summary>
    /// One interval for "Ngẫu nhiên". Preference: the current field, then a legacy v5.4
    /// <c>weatherCycleMode: interval</c> length, then the rounded average of the old min/max
    /// range (the expected wait of a uniform draw between them), then <see cref="DefaultWeatherCycleMinutes"/>.
    /// Idempotent: a second call keeps the already-resolved value.
    /// </summary>
    internal static float ResolveWeatherCycleMinutes(float minutes, float min, float max, string? legacyMode, float legacyInterval)
    {
        float raw;
        if (TryWeatherMinutes(minutes, out var resolved)) raw = resolved;
        else if (legacyMode == WeatherCycle.Interval && TryWeatherMinutes(legacyInterval, out resolved)) raw = resolved;
        else
        {
            bool hasMin = TryWeatherMinutes(min, out var lo);
            bool hasMax = TryWeatherMinutes(max, out var hi);
            raw = (hasMin, hasMax) switch
            {
                (true, true) => (lo + hi) / 2f,
                (true, false) => lo,
                (false, true) => hi,
                _ => DefaultWeatherCycleMinutes
            };
        }
        return Math.Clamp(MathF.Round(raw, 1, MidpointRounding.AwayFromZero), MinWeatherCycleMinutes, MaxWeatherCycleMinutes);
    }

    private static bool TryWeatherMinutes(float value, out float clamped)
    {
        if (float.IsFinite(value) && value > 0f)
        {
            clamped = Math.Clamp(value, MinWeatherCycleMinutes, MaxWeatherCycleMinutes);
            return true;
        }
        clamped = 0f;
        return false;
    }

    /// <summary>cycle (default) | real | day (fixed daytime) | night (fixed night).</summary>
    /// <summary>
    /// v5.3.2: the single place where a weather-preview pick from the portal, tray menu or preview command is
    /// applied. "Đêm sao" (night) also switches the day/night clock to "Cố định ban đêm" so the sky really is a
    /// starry night; every other weather keeps the user's own time mode. Returns true when the time mode changed.
    /// </summary>
    public bool ApplyWeatherOverrideSelection(string? weatherMode)
    {
        WeatherPreview = weatherMode ?? "live";
        string before = TimeMode;
        Normalize();
        if (WeatherPreview == "night") TimeMode = "night";
        // v5.4: snowfall belongs to winter, so picking it switches the season to winter.
        if (WeatherPreview == "snow") Season = "winter";
        return TimeMode != NormalizeTimeMode(before);
    }

    /// <summary>
    /// v5.4: the single place a season pick is applied. Snowfall is a winter-only weather, so leaving fixed winter while snow
    /// is the chosen weather puts the weather back to "Thực tế" (live).
    /// </summary>
    public void ApplySeasonSelection(string? season)
    {
        Season = Seasons.NormalizeMode(season);
        if (Season != "winter" && WeatherPreview == "snow") WeatherPreview = "live";
    }

    public static string NormalizeTimeMode(string? mode)
    {
        var m = (mode ?? "cycle").Trim().ToLowerInvariant();
        return m switch
        {
            "real" or "clock" or "thuc" or "that" or "theo gio that" or "theo giờ thật" => "real",
            "day" or "ngay" or "ngày" or "ban ngay" or "ban ngày" or "co dinh ban ngay" or "cố định ban ngày" or "fixed-day" => "day",
            "night" or "dem" or "đêm" or "ban dem" or "ban đêm" or "co dinh ban dem" or "cố định ban đêm" or "fixed-night" => "night",
            _ => "cycle"
        };
    }

    public static Color ParseColor(string? text, Color fallback)
    {
        if (string.IsNullOrWhiteSpace(text)) return fallback;
        var s = text.Trim();
        if (s.StartsWith('#')) s = s[1..];
        if (s.Length is not (6 or 8)) return fallback;
        if (!uint.TryParse(s, NumberStyles.HexNumber, CultureInfo.InvariantCulture, out uint v))
            return fallback;
        if (s.Length == 6)
            return Color.FromArgb(255, (int)((v >> 16) & 0xFF), (int)((v >> 8) & 0xFF), (int)(v & 0xFF));
        return Color.FromArgb((int)((v >> 24) & 0xFF), (int)((v >> 16) & 0xFF), (int)((v >> 8) & 0xFF), (int)(v & 0xFF));
    }

    public static string ToHex(Color c) => $"#{c.R:X2}{c.G:X2}{c.B:X2}";
}

public static class ConfigStore
{
    public static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true,
        ReadCommentHandling = JsonCommentHandling.Skip,
        AllowTrailingCommas = true,
        WriteIndented = true,
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
    };

    public static string LocalConfigPath() =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
            "AudioTaskbar", "config.json");

    public static string FindConfigPath()
    {
        var local = LocalConfigPath();
        if (File.Exists(local)) return local;
        var candidates = new[]
        {
            Path.Combine(AppContext.BaseDirectory, "config.json"),
            Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "config.json")),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "audio-taskbar", "config.json"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "AudioTaskbar", "config.json")
        };
        foreach (var c in candidates)
        {
            if (File.Exists(c)) return c;
        }
        return local;
    }

    /// <summary>
    /// Prefer %LOCALAPPDATA%\AudioTaskbar\config.json. If only a legacy config
    /// exists, migrate it and turn fusion off (opt-in) after the Explorer teardown incident.
    /// </summary>
    public static (AppConfig cfg, string path, string? note) LoadPreferred()
    {
        var local = LocalConfigPath();
        if (File.Exists(local))
            return (Load(local), local, null);

        var legacy = FindConfigPath();
        if (File.Exists(legacy) && !string.Equals(legacy, local, StringComparison.OrdinalIgnoreCase))
        {
            var cfg = Load(legacy);
            cfg.FuseIntoTaskbar = false;
            cfg.MakeTaskbarTransparent = false;
            if (string.IsNullOrWhiteSpace(cfg.Hotkey)) cfg.Hotkey = "F8";
            try { Save(local, cfg); }
            catch { return (cfg, legacy, "migrate-save-failed"); }
            return (cfg, local, "migrated-fusion-opt-in");
        }

        var fresh = new AppConfig { ConfigVersion = AppConfig.CurrentConfigVersion };
        fresh.Normalize();
        try { Save(local, fresh); } catch { }
        return (fresh, File.Exists(local) ? local : (File.Exists(legacy) ? legacy : local), "new-local-config");
    }

    /// <summary>Last parse error from <see cref="Load"/> (null when the file was fine).</summary>
    public static string? LastLoadError { get; private set; }

    public static AppConfig Load(string path)
    {
        LastLoadError = null;
        AppConfig cfg;
        if (File.Exists(path))
        {
            AppConfig? parsed = null;
            try
            {
                var json = File.ReadAllText(path);
                parsed = string.IsNullOrWhiteSpace(json) ? null : JsonSerializer.Deserialize<AppConfig>(json, JsonOptions);
            }
            catch (Exception ex) when (ex is JsonException or NotSupportedException or IOException or UnauthorizedAccessException or InvalidOperationException)
            {
                // v5.3: a corrupted / hand-edited config must never stop the app. Keep a copy for
                // the user, then continue with defaults (and rewrite a clean file).
                LastLoadError = ex.GetType().Name + ": " + ex.Message;
                try { File.Copy(path, path + ".corrupt-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"), overwrite: true); } catch { }
                var fresh = new AppConfig { ConfigVersion = AppConfig.CurrentConfigVersion };
                fresh.Normalize();
                try { Save(path, fresh); } catch { }
                return fresh;
            }
            cfg = parsed ?? new AppConfig { ConfigVersion = AppConfig.CurrentConfigVersion };
            bool rewrite = cfg.ConfigVersion < AppConfig.CurrentConfigVersion;
            if (rewrite)
            {
                // v5.1 one-time migration: the train now crosses in 1 minute (was 25), and the
                // 30-minute day/night cycle is on by default.
                if (cfg.ConfigVersion < 51 && MathF.Abs(cfg.TrainCrossingMinutes - 25f) < 0.01f) cfg.TrainCrossingMinutes = AppConfig.DefaultTrainCycleMinutes;
                if (cfg.ConfigVersion < 54) MigrateToV54(cfg);
                if (cfg.ConfigVersion < 55) MigrateToV55(cfg);
                if (cfg.ConfigVersion < 56) MigrateToV56(cfg);
                cfg.ConfigVersion = AppConfig.CurrentConfigVersion;
            }
            // Current-schema files may still have the pre-rename GitHub path saved as the default.
            if (AppConfig.IsLegacyUpdateRepo(cfg.UpdateRepo))
                rewrite = true;
            if (rewrite)
            {
                cfg.Normalize();
                try { Save(path, cfg); } catch { }
            }
        }
        else cfg = new AppConfig { ConfigVersion = AppConfig.CurrentConfigVersion };
        cfg.Normalize();
        return cfg;
    }

    /// <summary>
    /// v5.4 one-time migration. Older files have no sound, season or cycle keys, so the new defaults apply; this makes the
    /// important ones explicit: every sound volume starts at 0 (the app is silent until the user raises it), the season
    /// is summer (the look of earlier versions), the automatic cycles are off, the grey icon padding stays as it was, and
    /// the removed weather-info badge stays off.
    /// </summary>
    public static void MigrateToV54(AppConfig cfg)
    {
        cfg.SoundMasterVolume = 0;
        cfg.SoundVolumes = SoundEffects.Ids.ToDictionary(id => id, _ => 0);
        cfg.Season = "summer";
        cfg.SeasonCycleEnabled = false;
        cfg.WeatherCycleMode = "off";
        cfg.ShowIconPadding = true;
        cfg.ShowWeatherHud = false;
    }

    /// <summary>
    /// Schema 55: the airplane is new and defaults to ON (3-minute lifecycle) with its sound at 0. Files written by a v5.4
    /// build from before the airplane keep every other setting, including the sound volumes the user already chose.
    /// </summary>
    public static void MigrateToV55(AppConfig cfg)
    {
        cfg.ShowAirplane = true;
        cfg.AirplaneCycleMinutes = AppConfig.DefaultAirplaneCycleMinutes;
        cfg.SoundVolumes ??= new Dictionary<string, int>();
        if (!cfg.SoundVolumes.ContainsKey(SoundEffects.Airplane)) cfg.SoundVolumes[SoundEffects.Airplane] = 0;
    }

    /// <summary>
    /// Schema 56 (v5.4.2). The season / weather switches and the removed regions are folded in by <see cref="AppConfig.Normalize"/>
    /// (Tự đổi mùa on → season "cycle"; Tự đổi thời tiết on → weather "Ngẫu nhiên"; Rome / Giza / Santorini → "auto").
    /// Here: the automatic sound mix starts on, and every volume the user already chose is kept as a manual value — all of them
    /// when the master volume is above 0 (the mix they hear stays exactly the same), otherwise each effect above 0.
    /// The master volume itself is never changed.
    /// </summary>
    public static void MigrateToV56(AppConfig cfg)
    {
        cfg.SoundAutoMix = true;
        var vols = cfg.SoundVolumes ?? new Dictionary<string, int>();
        cfg.SoundManual = SoundEffects.Ids.Where(id => cfg.SoundMasterVolume > 0 || (vols.TryGetValue(id, out var v) && v > 0)).ToList();
    }

    public static void Save(string path, AppConfig cfg)
    {
        cfg.Normalize();
        var dir = Path.GetDirectoryName(path);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        var tmp = path + ".tmp";
        File.WriteAllText(tmp, JsonSerializer.Serialize(cfg, JsonOptions));
        File.Copy(tmp, path, overwrite: true);
        File.Delete(tmp);
    }
}
