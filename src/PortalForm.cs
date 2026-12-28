using System.Drawing.Drawing2D;
using System.Runtime.InteropServices;
using Microsoft.Win32;

namespace AudioTaskbar;

internal enum UnsavedChoice { Save, Discard, Cancel }

/// <summary>
/// v5.4 control panel. By default it shows only the scenery, weather and season settings; "Âm thanh nền" and "Cài đặt"
/// (system + update) are collapsed until clicked. Edits preview live; <b>Lưu cấu hình</b> writes them to config.json,
/// and closing with unsaved edits asks whether to save, discard or keep editing.
/// "Đóng" / X hides to the tray (effect keeps running); "Kết thúc" exits and restores the taskbar.
/// </summary>
internal sealed class PortalForm : Form
{
    private readonly IPortalHost _host;
    private readonly Palette _p;
    private bool _syncing;
    private bool _forceClose;

    private readonly Label _status = new();
    private readonly Label _infoPlace = new() { AutoSize = false, AutoEllipsis = true, UseMnemonic = false, Height = 20 };
    private readonly Label _infoNow = new() { AutoSize = false, AutoEllipsis = true, UseMnemonic = false, Height = 20 };
    private Label? _wcLabel;
    private readonly ComboBox _scene = SceneCombo();
    private readonly ComboBox _region = Combo();
    private readonly ComboBox _weather = Combo();
    private readonly NumericUpDown _wcMinutes = Num((decimal)AppConfig.MinWeatherCycleMinutes, (decimal)AppConfig.MaxWeatherCycleMinutes, 1, 0.5m, 66);
    private readonly ComboBox _season = Combo();
    private Label? _seasonMinLabel;
    private readonly NumericUpDown _seasonMin = Num((decimal)AppConfig.MinSeasonCycleMinutes, (decimal)AppConfig.MaxSeasonCycleMinutes, 1, 5m, 72);
    private readonly ComboBox _time = Combo();
    private readonly CheckBox _train = Check();
    private readonly CheckBox _plane = Check();
    private readonly NumericUpDown _cycleMin = Num((decimal)AppConfig.MinDayCycleMinutes, (decimal)AppConfig.MaxDayCycleMinutes, 1, 5m, 72);
    private readonly NumericUpDown _trainMin = Num(0.25m, 240m, 2, 0.25m, 64);
    private readonly NumericUpDown _planeMin = Num((decimal)AppConfig.MinAirplaneCycleMinutes, (decimal)AppConfig.MaxAirplaneCycleMinutes, 2, 0.5m, 64);
    private readonly CheckBox _traffic = Check();
    private readonly CheckBox _ambient = Check();
    private readonly CheckBox _effects = Check();
    private readonly CheckBox _padding = Check();
    private readonly ComboBox _hotkey = Combo();
    private readonly ComboBox _language = Combo();
    private readonly Label _hotkeyNote = new() { AutoSize = true };
    private readonly CheckBox _autostart = Check();
    private readonly CheckBox _autoUpdate = Check();
    private readonly CheckBox _startMin = Check();
    private readonly Label _updVersion = new() { AutoSize = true };
    private readonly Label _updStatus = new() { AutoSize = true, MaximumSize = new Size(400, 0) };
    private readonly Button _updCheck = new DarkButton { AutoSize = true };
    private readonly ProgressBar _updBar = new() { Height = 8, Dock = DockStyle.Fill, Visible = false, Style = ProgressBarStyle.Continuous };
    private readonly Button _save = new DarkButton();
    private readonly Label _dirty = new() { AutoSize = true };
    private readonly DarkSlider _master = new() { Width = 230 };
    private readonly Label _masterVal = new() { AutoSize = true, Width = 40 };
    private readonly Dictionary<string, (DarkSlider Slider, Label Value)> _fx = new();
    private readonly CheckBox _autoMix = Check();
    private readonly Button _remix = new DarkButton { AutoSize = true };
    private Expander? _soundExp, _settingsExp;
    private FlowLayoutPanel? _stack;
    private bool _scrolling;
    private DarkVScrollBar? _vbar;
    private int _scrollY;
    private bool _syncingScroll;
    private readonly System.Windows.Forms.Timer _infoTimer = new() { Interval = 2000 };
    private readonly List<Font> _ownedFonts = new();
    private Icon? _ownedIcon;

    /// <summary>One button for check + update (the old separate "Cập nhật ngay" button is gone).</summary>
    internal static string UpdateButtonText => S.ButtonUpdate;
    internal static string SaveButtonText => S.ButtonSave;
    internal static string SettingsTitle => S.SettingsTitle;
    internal static string SoundTitle => S.SoundTitle;

    // v5.5: lists are built in the interface language each time (ids never change, so indices stay valid).
    internal static (string Id, string Label)[] Scenes => SceneCatalog.PickList().ToArray();
    internal static (string Id, string Label)[] Regions => RegionCatalog.PickList().ToArray();
    internal static (string Id, string Label)[] Weathers => TrayMenuModel.Weathers.ToArray();
    internal static (string Id, string Label)[] Times => TrayMenuModel.Times.ToArray();
    internal static (string Id, string Label)[] Seasons => TrayMenuModel.Seasons.ToArray();
    internal static (string Id, string Native)[] Languages => Lang.All;
    private static readonly string[] Hotkeys = { "F8", "F9", "Ctrl+Alt+F8", "Ctrl+Shift+F8" };

    /// <summary>Asked when the panel is closed or the app exited with unsaved edits. Tests replace it.</summary>
    internal Func<UnsavedChoice> PromptUnsaved { get; set; }

    public PortalForm(IPortalHost host)
    {
        _host = host;
        _p = Palette.Current();
        s_palette = _p;
        PromptUnsaved = DefaultPrompt;
        Text = S.AppName;
        // v5.5: the panel is built in the language of the host's config; a later change retranslates it in place (ApplyLanguage).
        Lang.Set(host.Config.Language);
        _shownLang = Lang.Current;
        BindFieldTexts();
        // v5.4.2: no WinForms auto-scaling. The panel is built in 96-DPI units once, then ApplyScale sets every font (in
        // pixels), margin and size for the monitor's real DPI and Relayout sizes the columns from the measured text. The same
        // path runs again when the window moves to a monitor with another scale (PerMonitorV2), and in the DPI tests.
        AutoScaleMode = AutoScaleMode.None;
        Font = new Font("Segoe UI", 9.5f);
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        ShowInTaskbar = true;
        BackColor = _p.Back;
        ForeColor = _p.Text;
        AutoSize = true;
        AutoSizeMode = AutoSizeMode.GrowAndShrink;
        Padding = new Padding(14, 12, 14, 12);
        try
        {
            _ownedIcon = LoadAppIcon();
            if (_ownedIcon is not null) Icon = _ownedIcon;
        }
        catch { }

        var stack = _stack = new FlowLayoutPanel
        {
            FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoSize = true,
            AutoSizeMode = AutoSizeMode.GrowAndShrink, BackColor = _p.Back, Margin = Padding.Empty,
            Location = new Point(Padding.Left, Padding.Top)
        };
        // Not Dock=Fill: a docked child of an AutoSize form makes the form size itself before the
        // cards finish their own layout.
        stack.Controls.Add(BuildHeader());
        stack.Controls.Add(BuildInfoCard());
        stack.Controls.Add(BuildWeatherCard());
        stack.Controls.Add(BuildSeasonCard());
        stack.Controls.Add(BuildSceneryCard());
        _soundExp = new Expander(_p, SoundTitle, BuildSoundCard(), expanded: false) { Margin = new Padding(0, 0, 0, 10) };
        Bind(_soundExp.Controls[0], () => S.SoundTitle);
        _soundExp.Toggled += RefitSoon;
        stack.Controls.Add(_soundExp);
        _settingsExp = new Expander(_p, SettingsTitle, BuildSettingsBody(), expanded: false) { Margin = new Padding(0, 0, 0, 10) };
        Bind(_settingsExp.Controls[0], () => S.SettingsTitle);
        _settingsExp.Toggled += RefitSoon;
        stack.Controls.Add(_settingsExp);
        stack.Controls.Add(BuildFooter());
        Controls.Add(stack);
        CaptureLogical();
        // After CaptureLogical so ApplyScale never treats the bar as a 96-DPI snapshot (its size follows the viewport).
        _vbar = new DarkVScrollBar(_p) { Visible = false, TabStop = false };
        _vbar.ValueChanged += (_, _) => { if (!_syncingScroll) SetScrollY(_vbar.Value); };
        Controls.Add(_vbar);
        _builtDpi = DeviceDpi;
        ApplyScale(_builtDpi / 96f);

        WireEvents();
        SyncFromHost();
        _host.StateChanged += OnHostChanged;
        _infoTimer.Tick += (_, _) => { if (Visible && !IsDisposed) { UpdateInfo(); SyncSound(); RefitIfNeeded(); } };
        _infoTimer.Start();
        FormClosed += (_, _) => { _host.StateChanged -= OnHostChanged; _infoTimer.Stop(); _infoTimer.Dispose(); };
    }

    internal const int CardWidth = 440;
    private const int LabelColumn = 128;
    internal const int LabelColumnWidth = LabelColumn;
    [ThreadStatic] private static Palette? s_palette;

    [DllImport("dwmapi.dll")] private static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);
    [DllImport("uxtheme.dll", CharSet = CharSet.Unicode)] private static extern int SetWindowTheme(IntPtr hwnd, string? app, string? idList);
    [DllImport("uxtheme.dll", EntryPoint = "#135")] private static extern int SetPreferredAppMode(int mode);
    [DllImport("uxtheme.dll", EntryPoint = "#133")] private static extern int AllowDarkModeForWindow(IntPtr hwnd, bool allow);
    [DllImport("user32.dll")] private static extern bool GetComboBoxInfo(IntPtr hwnd, ref ComboBoxInfo info);

    [StructLayout(LayoutKind.Sequential)]
    private struct ComboBoxInfo
    {
        public int cbSize;
        public Native.RECT rcItem, rcButton;
        public int stateButton;
        public IntPtr hwndCombo, hwndItem, hwndList;
    }

    /// <summary>Test / preview hooks.</summary>
    internal bool SettingsExpanded { get => _settingsExp!.Expanded; set => _settingsExp!.Expanded = value; }
    internal bool SoundExpanded { get => _soundExp!.Expanded; set => _soundExp!.Expanded = value; }
    /// <summary>Texts of every control the user can see by default: everything except the content of collapsed sections.</summary>
    internal IEnumerable<string> VisibleTexts() => Descendants(this).Where(c => c.Text.Length > 0).Select(c => c.Text);
    internal IEnumerable<string> AllTexts() => Descendants(this, includeCollapsed: true).Where(c => c.Text.Length > 0).Select(c => c.Text);
    internal IEnumerable<Control> AllControls() => Descendants(this, includeCollapsed: true);
    internal bool IsInCollapsedSection(Control c)
    {
        for (var p = c.Parent; p is not null; p = p.Parent) if (p is Expander e && !e.Expanded) return true;
        return false;
    }
    internal Button SaveButton => _save;
    internal Button UpdateButton => _updCheck;
    internal ComboBox WeatherBox => _weather;
    internal ComboBox SeasonBox => _season;
    internal CheckBox PaddingBox => _padding;
    internal ComboBox RegionBox => _region;
    internal ComboBox SceneBox => _scene;
    internal NumericUpDown WeatherCycleMinutesBox => _wcMinutes;
    internal ComboBox TimeBox => _time;
    internal CheckBox EffectsBox => _effects;
    internal NumericUpDown SeasonMinutesBox => _seasonMin;
    internal ComboBox LanguageBox => _language;
    internal ComboBox HotkeyBox => _hotkey;
    /// <summary>The language the panel's texts are in right now.</summary>
    internal string ShownLanguage => _shownLang;
    internal CheckBox AutoMixBox => _autoMix;
    internal Button RemixButton => _remix;
    /// <summary>The "Âm thanh nền" section (header and body), for previews.</summary>
    internal Control SoundSection => _soundExp!;
    /// <summary>The "Cài đặt" section (header and body).</summary>
    internal Control SettingsSection => _settingsExp!;
    /// <summary>Clickable header of the "Cài đặt" expander, for tests.</summary>
    internal Control SettingsHeader => _settingsExp!.Controls[0];
    /// <summary>Colours a button paints its text, fill and border with right now (enabled or disabled), for the contrast tests.</summary>
    internal (Color Text, Color Fill, Color Border) ButtonColors(Button b) => ((DarkButton)b).Colors();
    internal static double Contrast(Color a, Color b)
    {
        static double L(Color c) { static double f(int v) { double x = v / 255.0; return x <= 0.03928 ? x / 12.92 : Math.Pow((x + 0.055) / 1.055, 2.4); } return 0.2126 * f(c.R) + 0.7152 * f(c.G) + 0.0722 * f(c.B); }
        double l1 = L(a), l2 = L(b);
        return (Math.Max(l1, l2) + 0.05) / (Math.Min(l1, l2) + 0.05);
    }
    internal Label EffectValueLabel(string id) => _fx[id].Value;
    internal CheckBox TrainBox => _train;
    internal CheckBox PlaneBox => _plane;
    internal NumericUpDown TrainMinBox => _trainMin;
    internal NumericUpDown PlaneMinBox => _planeMin;
    internal CheckBox VehiclesBox => _traffic;
    internal CheckBox AmbientBox => _ambient;
    internal Button CloseButton => _close;
    internal Button ExitButton => _exit;
    /// <summary>Title of the card (or section) a control sits in; null when it is not inside one.</summary>
    internal string? CardTitleOf(Control c)
    {
        for (var p = c.Parent; p is not null; p = p.Parent)
        {
            if (p.GetType().Name == "Card")
            {
                var t = p.Controls.OfType<TableLayoutPanel>().First().Controls.OfType<Label>().FirstOrDefault(l => CardTitles.Contains(l.Text) || l.Text == S.SystemTitle || l.Text == S.UpdateTitle)?.Text;
                if (t is not null) return t;
            }
            if (p is Expander e) return e.Controls.OfType<Control>().First().Text;
        }
        return null;
    }
    internal DarkSlider MasterSlider => _master;
    internal IReadOnlyDictionary<string, DarkSlider> EffectSliders => _fx.ToDictionary(k => k.Key, k => k.Value.Slider);

    private static IEnumerable<Control> Descendants(Control root, bool includeCollapsed = false)
    {
        foreach (Control c in root.Controls)
        {
            yield return c;
            if (!includeCollapsed && c is Expander { Expanded: false } e) { yield return e.Controls[0]; continue; }
            foreach (var d in Descendants(c, includeCollapsed)) yield return d;
        }
    }

    #region DPI scaling (v5.4.2)

    /// <summary>Everything about a control that depends on the screen scale, in 96-DPI units (captured once after building).</summary>
    private sealed record Logical(Padding Margin, Padding Padding, Size? Size, Point? Location, Size Min, Size Max,
        float FontPt, FontStyle FontStyle, string FontFamily, int? ItemHeight);

    private readonly Dictionary<Control, Logical> _logical = new();
    private readonly Dictionary<TableLayoutPanel, (SizeType Type, float Value)[]> _logicalRows = new();
    private readonly List<(Card Card, TableLayoutPanel Grid)> _cards = new();
    private readonly List<Label> _rowLabels = new();
    private readonly List<Label> _wrapLabels = new();
    private Padding _logicalPadding;
    private float _scale = 1f;
    private int _builtDpi = 96;
    /// <summary>When a work area (or the OS window limit) is narrower than the natural layout, cards may not exceed this width. <see cref="int.MaxValue"/> = no cap.</summary>
    private int _maxContentWidth = int.MaxValue;
    private bool _fitting;

    /// <summary>Scale the panel is laid out for (1 = 100 %, 1.5 = 150 % …).</summary>
    internal float UiScale => _scale;
    /// <summary>Label column width in px after the last layout (test hook).</summary>
    internal int LabelColumnPx { get; private set; }
    /// <summary>Card width in px after the last layout (test hook).</summary>
    internal int CardWidthPx { get; private set; }
    /// <summary>True when the last layout had to shrink cards to fit a narrow work area or an OS window-size clamp.</summary>
    internal bool WidthCapped => _maxContentWidth != int.MaxValue;

    private int Px(float v) => (int)MathF.Round(v * _scale);

    private void CaptureLogical()
    {
        _logicalPadding = Padding;
        foreach (var c in new Control[] { this }.Concat(Descendants(this, includeCollapsed: true)))
        {
            // Cards are sized by Relayout (width) and by their grid (height), never from a snapshot.
            bool sized = !c.AutoSize && c.Dock == DockStyle.None && c is not Form && c is not Card;
            _logical[c] = new Logical(c.Margin, c.Padding, sized ? c.Size : null, c.Parent is InputFrame ? c.Location : null,
                c.MinimumSize, c.MaximumSize, c.Font.SizeInPoints, c.Font.Style, c.Font.FontFamily.Name,
                c is ComboBox cb ? cb.ItemHeight : null);
            if (c is Label lab) lab.TextChanged += (_, _) => { if (!IsDisposed) EnsureRoom(lab); };
            if (c is TableLayoutPanel t)
                _logicalRows[t] = t.RowStyles.Cast<RowStyle>().Select(r => (r.SizeType, r.Height)).ToArray();
        }
    }

    /// <summary>
    /// Lay the panel out for <paramref name="scale"/> (DeviceDpi / 96). Fonts are set in pixels and every margin, padding and
    /// fixed size comes from the 96-DPI values, so calling it again (monitor change) never compounds. Then
    /// <see cref="Relayout"/> sizes the label column, drop-downs and cards from the measured text.
    /// </summary>
    internal void ApplyScale(float scale)
    {
        if (!float.IsFinite(scale) || scale <= 0f) scale = 1f;
        _scale = Math.Clamp(scale, 0.5f, 4f);
        SuspendLayout();
        var staleFonts = new List<Font>();
        try
        {
            Padding = ScalePad(_logicalPadding);
            foreach (var (c, l) in _logical)
            {
                if (c is not Form) { c.Margin = ScalePad(l.Margin); c.Padding = ScalePad(l.Padding); }
                // K before Font: the font change clears the control's cached preferred size, which depends on K too.
                if (c is IScaled sc) sc.K = _scale;
                // v5.5: Japanese / Chinese swap Segoe UI for Yu Gothic UI / Microsoft YaHei UI (UiFonts); sizes are unchanged.
                var (family, style) = UiFonts.For(l.FontFamily, l.FontStyle);
                ReplaceFont(c, new Font(family, l.FontPt * 96f / 72f * _scale, style, GraphicsUnit.Pixel), staleFonts);
                c.MinimumSize = ScaleSize(l.Min);
                c.MaximumSize = ScaleSize(l.Max);
                if (l.Size is { } sz) c.Size = ScaleSize(sz);
                if (l.Location is { } loc) c.Location = new Point(Px(loc.X), Px(loc.Y));
                if (c is ComboBox cb && l.ItemHeight is not null) cb.ItemHeight = Math.Max(Px(l.ItemHeight.Value), c.Font.Height + Px(6));
            }
            foreach (var (t, rows) in _logicalRows)
                for (int i = 0; i < rows.Length && i < t.RowStyles.Count; i++)
                    t.RowStyles[i] = rows[i].Type == SizeType.Absolute ? new RowStyle(SizeType.Absolute, Px(rows[i].Value)) : new RowStyle(rows[i].Type, rows[i].Value);
        }
        finally { ResumeLayout(false); }
        DisposeUnusedFonts(staleFonts);
        Relayout();
    }

    private Padding ScalePad(Padding p) => new(Px(p.Left), Px(p.Top), Px(p.Right), Px(p.Bottom));
    private Size ScaleSize(Size s) => new(s.Width == 0 ? 0 : Px(s.Width), s.Height == 0 ? 0 : Px(s.Height));

    /// <summary>
    /// Assign a new font. The previous font is not disposed yet: ApplyScale walks parents before children,
    /// and a child may still be inheriting the parent's old font until it gets its own.
    /// </summary>
    private void ReplaceFont(Control c, Font next, List<Font> stale)
    {
        Font? prev = null;
        try { prev = c.Font; } catch { }
        _ownedFonts.Add(next);
        c.Font = next;
        if (prev is null || ReferenceEquals(prev, next) || IsSharedUiFont(prev)) return;
        stale.Add(prev);
    }

    private void DisposeUnusedFonts(List<Font> stale)
    {
        var live = new HashSet<Font>();
        try { live.Add(Font); } catch { }
        foreach (var c in Descendants(this, includeCollapsed: true))
        {
            try { live.Add(c.Font); } catch { }
        }
        foreach (var f in stale)
        {
            if (live.Contains(f) || IsSharedUiFont(f)) continue;
            try { f.Dispose(); } catch { }
            _ownedFonts.Remove(f);
        }
    }

    private static Icon? LoadAppIcon()
    {
        try { return Icon.ExtractAssociatedIcon(Application.ExecutablePath); }
        catch { return null; }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            foreach (var f in _ownedFonts)
            {
                if (IsSharedUiFont(f)) continue;
                try { f.Dispose(); } catch { }
            }
            _ownedFonts.Clear();
            if (_headerIcon?.Image is { } img)
            {
                _headerIcon.Image = null;
                try { img.Dispose(); } catch { }
            }
            // Dispose only the icon this form extracted. Form.Icon can be the process default,
            // and disposing that makes every later window fail in CreateHandle.
            if (_ownedIcon is not null)
            {
                if (ReferenceEquals(Icon, _ownedIcon)) Icon = null;
                try { _ownedIcon.Dispose(); } catch { }
                _ownedIcon = null;
            }
        }
        base.Dispose(disposing);
    }

    private static bool IsSharedUiFont(Font f)
    {
        try
        {
            if (ReferenceEquals(f, Control.DefaultFont)) return true;
            if (SystemFonts.DefaultFont is { } d && ReferenceEquals(f, d)) return true;
            if (SystemFonts.MenuFont is { } m && ReferenceEquals(f, m)) return true;
            if (SystemFonts.MessageBoxFont is { } mb && ReferenceEquals(f, mb)) return true;
            if (SystemFonts.IconTitleFont is { } i && ReferenceEquals(f, i)) return true;
        }
        catch { }
        return false;
    }

    /// <summary>Width each drop-down needs for its longest entry. Measured from this, not from Width: a drop-down that
    /// fills its grid cell (anchored left and right) has the previous layout's width.</summary>
    private readonly Dictionary<ComboBox, int> _comboNeed = new();

    private int PreferredWidth(Control c)
    {
        int w;
        if (c is ComboBox cb && _comboNeed.TryGetValue(cb, out var need)) w = need;
        // A one-line flow is the sum of its items. Measured here rather than with FlowLayoutPanel.GetPreferredSize, which
        // can return the size cached for the previous scale while layout is suspended.
        else if (c is FlowLayoutPanel { FlowDirection: FlowDirection.LeftToRight, WrapContents: false } flow)
            w = flow.Controls.Cast<Control>().Where(VisibleSelf).Sum(PreferredWidth) + flow.Padding.Horizontal;
        else w = c.AutoSize ? Math.Max(c.GetPreferredSize(Size.Empty).Width, c.MinimumSize.Width) : c.Width;
        return w + c.Margin.Horizontal;
    }

    private static readonly System.Reflection.MethodInfo? s_getState =
        typeof(Control).GetMethod("GetState", System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);

    /// <summary>The control's own Visible flag (Control.Visible is false for everything while the window is hidden).</summary>
    private static bool VisibleSelf(Control c)
    {
        try
        {
            if (s_getState is { } m && m.GetParameters() is { Length: 1 } ps)
                return (bool)m.Invoke(c, new[] { Enum.ToObject(ps[0].ParameterType, 0x2) })!;
        }
        catch { }
        return true;
    }

    /// <summary>
    /// Content-driven sizes: the label column fits the longest row label (no wrapping), every drop-down fits its longest
    /// entry, and all cards share one width that fits the widest row, the header and the footer — never narrower than the
    /// classic 440 px × scale. Number boxes get the height of their (scaled) font.
    /// </summary>
    internal void Relayout()
    {
        SuspendLayout();
        try
        {
            foreach (var c in Descendants(this, includeCollapsed: true))
            {
                if (c is InputFrame f && f.Controls.Count > 0 && f.Controls[0] is NumericUpDown n)
                {
                    n.Width = f.Width - Px(8);
                    f.Height = n.PreferredHeight + Px(8);
                }
                if (c is ComboBox cb && _logical.TryGetValue(cb, out var l) && l.Size is { } sz)
                {
                    int w = Px(sz.Width);
                    int iconPad = cb is DarkCombo { ShowSceneIcons: true } ? Px(22) : 0;
                    foreach (var item in cb.Items)
                        w = Math.Max(w, TextRenderer.MeasureText(cb.GetItemText(item), cb.Font).Width + Px(44) + iconPad);
                    _comboNeed[cb] = w;
                    cb.Width = w;
                    cb.DropDownWidth = Math.Max(w, cb.Width);
                }
                if (c is Pill pill) pill.Size = pill.GetPreferredSize(Size.Empty);
                if (c is DarkCheck { AutoSize: false } chk) chk.Width = Math.Max(chk.Width, chk.GetPreferredSize(Size.Empty).Width);
            }

            // Texts that change while the panel is open get the width of their longest form, so nothing moves or clips later.
            FixWidth(_masterVal, "100%");
            foreach (var (_, pair) in _fx) FixWidth(pair.Value, "100%" + AutoSuffix);
            FixWidth(_dirty, S.Unsaved, S.Saved);
            FixWidth(_hotkeyNote, S.HotkeyActive, S.HotkeyTaken);
            foreach (var c in Descendants(this, includeCollapsed: true))
            {
                if (c is Label lab && !_reserve.ContainsKey(lab)) EnsureRoom(lab);
                else if (c is Button btn) EnsureRoom(btn);
            }

            if (_maxContentWidth == int.MaxValue)
            {
                foreach (var (c, l) in _logical)
                {
                    if (c is DarkSlider && l.Size is { } sz) c.Width = ScaleSize(sz).Width;
                    if (c is FlowLayoutPanel flow) flow.WrapContents = false;
                }
            }

            var (labelCol, cardW) = Measure();
            LabelColumnPx = labelCol;
            CardWidthPx = cardW;

            foreach (var (card, g) in _cards)
            {
                card.MinimumSize = new Size(cardW, 0);
                card.MaximumSize = new Size(cardW, 0);
                card.Width = cardW;
                g.ColumnStyles[0] = new ColumnStyle(SizeType.Absolute, labelCol);
                int inner = cardW - g.Padding.Horizontal - card.Padding.Horizontal;
                foreach (Control c in g.Controls)
                {
                    if (_wrapLabels.Contains(c))
                    {
                        c.MaximumSize = new Size(inner - c.Margin.Horizontal, 0);
                        // a wrapped paragraph is as tall as its lines plus a little, never measured shorter than it draws
                        int lines = TextRenderer.MeasureText(c.Text, c.Font, new Size(c.MaximumSize.Width, int.MaxValue), TextFormatFlags.NoPrefix | TextFormatFlags.WordBreak).Height;
                        c.MinimumSize = new Size(0, lines + Px(3));
                    }
                    else if (c is Label { AutoSize: false } info) info.Width = inner - labelCol - info.Margin.Horizontal;
                }
            }
            _updStatus.MaximumSize = new Size(cardW - Px(40), 0);
            FitUpdateStatus();
            if (_header is not null) { _header.Width = cardW; _header.Height = _header.RowStyles.Cast<RowStyle>().Sum(r => (int)MathF.Ceiling(r.Height)); }
            foreach (var e in Descendants(this, includeCollapsed: true).OfType<ExpanderHeader>()) e.Width = cardW;
            LayoutFooter();
            ShrinkFlexibleChildren(cardW, labelCol);
        }
        finally { ResumeLayout(true); }
        // Each card is as tall as its grid at the new scale (the grid's SizeChanged does not fire when only fonts changed).
        foreach (var (card, g) in _cards)
        {
            g.PerformLayout();
            int h = g.Height + card.Padding.Vertical;
            if (card.Height != h) card.Height = h;
        }
        if (_stack is not null)
        {
            if (_scrolling) _scrollY = Math.Clamp(_scrollY, 0, ScrollMax);
            _stack.Location = new Point(Padding.Left, Padding.Top - _scrollY);
            _stack.PerformLayout();
        }
        PerformLayout();
        SyncScrollBar();
    }

    /// <summary>Labels whose text changes while the panel is open: the longest text each one can show (width is reserved for it).</summary>
    private readonly Dictionary<Label, string[]> _reserve = new();

    private void FixWidth(Label l, params string[] texts)
    {
        _reserve[l] = texts;
        EnsureRoom(l);
    }

    private static readonly TextFormatFlags RawText = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;

    /// <summary>Taller than any line: Vietnamese stacks two marks on a capital (Ế, Ộ, Ẳ) and hangs one below (ệ, ạ);
    /// v5.5: CJK ideographs and kana sit on a taller em box in Yu Gothic UI / Microsoft YaHei UI.</summary>
    private static string TallSample => Lang.Current is Lang.Ja or Lang.Zh ? "ẾỘẲ gỵệ 漢あ语" : "ẾỘẲ gỵệ";

    /// <summary>
    /// v5.4.3: every one-line label is wider than its text by a few pixels and taller than the tallest Vietnamese line, whatever
    /// the scale. A label that is exactly as wide as the text it was measured for loses its last pixel column as soon as the
    /// text is drawn with a slightly different advance width (another Segoe UI build, ClearType on or off, a fractional scale).
    /// The room is a MinimumSize, so the layout sees it too: rows, cards and the window grow with it.
    /// </summary>
    private void EnsureRoom(Label l)
    {
        if (l.MaximumSize.Width > 0 || !l.AutoSize || _wrapLabels.Contains(l)) return;
        var texts = _reserve.TryGetValue(l, out var t) ? t : new[] { l.Text };
        var logical = _logical.TryGetValue(l, out var lg) ? ScaleSize(lg.Min) : Size.Empty;
        var huge = new Size(int.MaxValue, int.MaxValue);
        // Measured the way a label draws (with the GDI side padding), then a few pixels more.
        int w = texts.Where(x => x.Length > 0).Select(x => TextRenderer.MeasureText(x, l.Font, huge, TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine).Width).DefaultIfEmpty(0).Max();
        if (w > 0) w += Px(3) + l.Padding.Horizontal;
        int h = TextRenderer.MeasureText(TallSample, l.Font, huge, RawText).Height + Px(2) + l.Padding.Vertical;
        var min = new Size(Math.Max(logical.Width, w), Math.Max(logical.Height, h));
        if (l.MinimumSize != min) l.MinimumSize = min;
    }

    /// <summary>A button is at least as wide and tall as its text plus its padding, its 1-px border and some air on every side.</summary>
    private void EnsureRoom(Button b)
    {
        if (!b.AutoSize) return;
        var huge = new Size(int.MaxValue, int.MaxValue);
        var m = TextRenderer.MeasureText(b.Text, b.Font, huge, RawText);
        int th = Math.Max(m.Height, TextRenderer.MeasureText(TallSample, b.Font, huge, RawText).Height);
        var min = new Size(m.Width + b.Padding.Horizontal + 2 + 2 * Px(8), th + b.Padding.Vertical + 2 + 2 * Px(4));
        var logical = _logical.TryGetValue(b, out var lg) ? ScaleSize(lg.Min) : Size.Empty;
        min = new Size(Math.Max(min.Width, logical.Width), Math.Max(min.Height, logical.Height));
        if (b.MinimumSize != min) b.MinimumSize = min;
    }

    /// <summary>The control that decided the card width in the last measurement (diagnostics and tests).</summary>
    internal string WidthDriver { get; private set; } = "";

    private static string DescribeForLayout(Control c)
        => c.GetType().Name + "[" + string.Join(",", new[] { c }.Concat(Descendants(c, includeCollapsed: true)).Select(x => x.Text).Where(t => t.Length > 0).Take(3)) + "]";

    /// <summary>Label column and card width the current texts and fonts need (read-only).</summary>
    private (int LabelCol, int CardW) Measure()
    {
        int labelCol = Px(LabelColumn);
        foreach (var l in _rowLabels) labelCol = Math.Max(labelCol, PreferredWidth(l));
        int cardW = Px(CardWidth);
        WidthDriver = "min";
        {
            foreach (var (card, g) in _cards)
            {
                int chrome = g.Padding.Horizontal + card.Padding.Horizontal;
                foreach (Control c in g.Controls)
                {
                    if (_wrapLabels.Contains(c) || _rowLabels.Contains(c)) continue;
                    if (c is Label { AutoSize: false }) continue;      // info lines: they take the width they are given
                    int col = g.GetColumn(c), span = g.GetColumnSpan(c);
                    int need = span >= 2 ? PreferredWidth(c) : col == 1 ? labelCol + PreferredWidth(c) : 0;
                    if (need + chrome > cardW) WidthDriver = DescribeForLayout(c);
                    cardW = Math.Max(cardW, need + chrome);
                }
            }
            if (_header is not null)
            {
                int iconW = _headerIcon is null ? 0 : _headerIcon.Width + _headerIcon.Margin.Horizontal;
                int hw = iconW + PreferredWidth(_status) + PreferredWidth(_dirty) + Px(12);
                if (hw > cardW) WidthDriver = "header status";
                cardW = Math.Max(cardW, hw);
                if (_headerTitle is not null) cardW = Math.Max(cardW, iconW + PreferredWidth(_headerTitle));
            }
            int fw = FooterNeeded().Sum() + Px(FooterGap) * 2;
            if (fw > cardW) WidthDriver = "footer";
            cardW = Math.Max(cardW, fw);
            foreach (var e in Descendants(this, includeCollapsed: true).OfType<ExpanderHeader>())
                cardW = Math.Max(cardW, TextRenderer.MeasureText(e.Text, e.Font).Width + Px(60));
        }
        if (cardW > _maxContentWidth)
        {
            cardW = Math.Max(Px(200), _maxContentWidth);
            WidthDriver = "work-area width";
            int chrome = Px(32);
            if (_cards.Count > 0)
            {
                var (card, g) = _cards[0];
                chrome = g.Padding.Horizontal + card.Padding.Horizontal;
            }
            int maxLabel = cardW - chrome - Px(80);
            if (labelCol > maxLabel) labelCol = Math.Max(Px(48), maxLabel);
        }
        return (labelCol, cardW);
    }

    /// <summary>When cards are narrower than their natural width, shrink sliders (and clamp drop-downs) so a row never spills out of the card.</summary>
    private void ShrinkFlexibleChildren(int cardW, int labelCol)
    {
        if (_maxContentWidth == int.MaxValue) return;
        foreach (var (card, g) in _cards)
        {
            int inner = cardW - g.Padding.Horizontal - card.Padding.Horizontal;
            int valueW = Math.Max(Px(40), inner - labelCol);
            foreach (Control c in g.Controls)
            {
                if (_wrapLabels.Contains(c)) continue;
                int col = g.GetColumn(c), span = g.GetColumnSpan(c);
                int max = (span >= 2 ? inner : col == 1 ? valueW : 0) - c.Margin.Horizontal;
                if (max <= 0) continue;
                if (c is ComboBox cb)
                {
                    int need = _comboNeed.TryGetValue(cb, out var nw) ? nw : cb.Width;
                    cb.Width = Math.Min(cb.Width, Math.Max(Px(40), max));
                    cb.DropDownWidth = Math.Max(need, cb.Width);
                }
                if (c is FlowLayoutPanel flow) ShrinkFlow(flow, Math.Max(Px(40), max));
            }
        }
    }

    private void ShrinkFlow(FlowLayoutPanel flow, int maxW)
    {
        int used = flow.Padding.Horizontal + flow.Controls.Cast<Control>().Sum(c => c.Width + c.Margin.Horizontal);
        if (used <= maxW) { flow.Width = Math.Min(flow.Width, maxW); return; }
        int deficit = used - maxW;
        foreach (var s in flow.Controls.OfType<DarkSlider>().OrderByDescending(s => s.Width))
        {
            int cut = Math.Min(deficit, Math.Max(0, s.Width - Px(80)));
            if (cut <= 0) continue;
            s.Width -= cut;
            deficit -= cut;
            if (deficit <= 0) break;
        }
        used = flow.Padding.Horizontal + flow.Controls.Cast<Control>().Sum(c => c.Width + c.Margin.Horizontal);
        if (used > maxW) flow.WrapContents = true;
        flow.Width = Math.Min(Math.Max(flow.Width, used > maxW ? maxW : used), maxW);
    }

    /// <summary>A text changed while the panel is open (status, update message …): lay out again only when the sizes change.</summary>
    private void RefitIfNeeded()
    {
        if (_logical.Count == 0 || IsDisposed) return;
        var (l, c) = Measure();
        if (l == LabelColumnPx && c == CardWidthPx) return;
        Relayout();
        if (Visible) FitToScreen(reposition: false);
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        // The window can open on a monitor whose scale differs from the one the panel was built for.
        if (DeviceDpi != _builtDpi) { _builtDpi = DeviceDpi; ApplyScale(DeviceDpi / 96f); }
        ApplyDarkChrome();
        HookMouseWheel();
    }

    protected override void OnShown(EventArgs e)
    {
        base.OnShown(e);
        // Immersive dark mode sometimes only sticks after the frame is shown.
        ApplyDarkChrome();
    }

    /// <summary>Dark title bar (DWMWA_USE_IMMERSIVE_DARK_MODE) and Explorer dark theme for any leftover native chrome.</summary>
    private void ApplyDarkChrome()
    {
        if (!_p.Dark || !IsHandleCreated) return;
        try
        {
            try { SetPreferredAppMode(1); } catch { }          // AllowDark, so the process can use dark title bars
            try { AllowDarkModeForWindow(Handle, true); } catch { }
            int on = 1;
            // 20 = Win10 20H1+ / 11; 19 = 19H1/19H2
            if (DwmSetWindowAttribute(Handle, 20, ref on, 4) != 0) DwmSetWindowAttribute(Handle, 19, ref on, 4);
            try { SetWindowTheme(Handle, "DarkMode_Explorer", null); } catch { }
        }
        catch { }
    }

    protected override void OnDpiChanged(DpiChangedEventArgs e)
    {
        base.OnDpiChanged(e);
        RescaleTo(e.DeviceDpiNew);
        FitToScreen(reposition: true);
    }

    /// <summary>Re-lays the panel out for a new monitor scale; called after WinForms' own DPI rescale, which it overrides.</summary>
    internal void RescaleTo(int dpi) { _builtDpi = dpi; ApplyScale(dpi / 96f); }

    /// <summary>Controls with hand-drawn parts (check box, drop-down chevron, slider, section header) that follow the scale.</summary>
    private interface IScaled { float K { get; set; } }

    #endregion

    #region layout

    private Control BuildHeader()
    {
        var t = _header = new TableLayoutPanel { ColumnCount = 3, RowCount = 2, AutoSize = false, Size = new Size(CardWidth, 58), Margin = new Padding(0, 0, 0, 12), BackColor = _p.Back };
        t.RowStyles.Add(new RowStyle(SizeType.Absolute, 32));
        t.RowStyles.Add(new RowStyle(SizeType.Absolute, 26));
        t.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        t.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        t.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        var icon = _headerIcon = new PictureBox { Size = new Size(40, 40), SizeMode = PictureBoxSizeMode.Zoom, Margin = new Padding(0, 2, 10, 0) };
        try
        {
            using var extracted = LoadAppIcon();
            icon.Image = extracted?.ToBitmap();
        }
        catch { }
        t.Controls.Add(icon, 0, 0); t.SetRowSpan(icon, 2);
        var title = Bind(new Label { AutoSize = true, Font = new Font("Segoe UI Semibold", 15f), ForeColor = _p.Text, Margin = new Padding(0, 0, 0, 0) }, () => S.AppName);
        var ver = new Pill { Text = "v" + AutoUpdater.AppVersion(), Fill = _p.Accent, TextColor = Color.White, Margin = new Padding(8, 8, 0, 0) };
        var titleRow = _headerTitle = new FlowLayoutPanel { AutoSize = true, WrapContents = false, BackColor = _p.Back, Margin = Padding.Empty };
        titleRow.Controls.Add(title); titleRow.Controls.Add(ver);
        t.Controls.Add(titleRow, 1, 0); t.SetColumnSpan(titleRow, 2);
        // Status line: running state and the hotkey on the left, a subtle saved / unsaved hint on the right.
        _status.AutoSize = true;
        _status.UseMnemonic = false;
        _status.Margin = new Padding(1, 0, 0, 0);
        _status.Font = new Font("Segoe UI Semibold", 9.5f);
        _dirty.AutoSize = true; _dirty.UseMnemonic = false;
        _dirty.Anchor = AnchorStyles.Right; _dirty.Margin = new Padding(0, 0, 0, 0); _dirty.Font = new Font("Segoe UI", 9f);
        // v5.4.2: status and saved hint share their own row (the title above spans both columns of the header, which let
        // TableLayoutPanel give the hint column extra width and squeeze the status line at some scales).
        var statusRow = new TableLayoutPanel { ColumnCount = 2, RowCount = 1, Dock = DockStyle.Fill, Margin = Padding.Empty, Padding = Padding.Empty, BackColor = _p.Back };
        statusRow.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        statusRow.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        statusRow.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        statusRow.Controls.Add(_status, 0, 0);
        statusRow.Controls.Add(_dirty, 1, 0);
        t.Controls.Add(statusRow, 1, 1); t.SetColumnSpan(statusRow, 2);
        return t;
    }

    private TableLayoutPanel? _header;
    private PictureBox? _headerIcon;
    private FlowLayoutPanel? _headerTitle;

    private Card NewCard(Func<string> title, out TableLayoutPanel grid, bool showTitle = true, int width = CardWidth)
    {
        // Fixed width: an AutoSize panel would otherwise shrink to its padding around the Dock=Top grid.
        var card = new Card(_p) { Width = width, MinimumSize = new Size(width, 0), MaximumSize = new Size(width, 0), Margin = new Padding(0, 0, 0, 10) };
        grid = new TableLayoutPanel { ColumnCount = 2, AutoSize = true, Dock = DockStyle.Top, BackColor = _p.Card, Padding = new Padding(12, 8, 12, 10) };
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, LabelColumn));
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        if (showTitle)
        {
            var head = Bind(new Label { AutoSize = true, UseMnemonic = false, Font = new Font("Segoe UI Semibold", 10.5f), ForeColor = _p.Accent, Margin = new Padding(0, 0, 0, 8) }, title);
            grid.Controls.Add(head, 0, 0); grid.SetColumnSpan(head, 2);
        }
        card.Controls.Add(grid);
        _cards.Add((card, grid));
        // The card follows the grid's real height (an AutoSize Panel mis-measures a Dock=Top child).
        var g = grid;
        void Fit() { int h = g.Height + card.Padding.Vertical; if (card.Height != h) card.Height = h; }
        g.SizeChanged += (_, _) => Fit();
        card.HandleCreated += (_, _) => Fit();
        Fit();
        return card;
    }

    private Label Row(TableLayoutPanel g, Func<string> label, Control c)
    {
        int r = g.RowCount++;
        var l = Bind(new Label { AutoSize = true, UseMnemonic = false, ForeColor = _p.Sub, Anchor = AnchorStyles.Left, Margin = new Padding(0, 0, 6, 0) }, label);
        _rowLabels.Add(l);
        c.Anchor = c is ComboBox ? AnchorStyles.Left | AnchorStyles.Right : AnchorStyles.Left;
        c.Margin = new Padding(0, 3, 0, 3);
        g.Controls.Add(l, 0, r);
        g.Controls.Add(c, 1, r);
        return l;
    }

    /// <summary>Numeric input + unit: every number box has the same width and left edge, so the units line up too.</summary>
    private Label NumRow(TableLayoutPanel g, Func<string> label, NumericUpDown n, Func<string> unit)
        => Row(g, label, Flow(Framed(n, NumWidth), Unit(unit)));

    private Label Unit(Func<string> text) => Bind(new Label { AutoSize = true, UseMnemonic = false, ForeColor = _p.Sub, Margin = new Padding(8, 6, 0, 0) }, text);

    /// <summary>One line: label | [x] Bật | number box | unit. The check box has a fixed width so both rows (train, airplane) line up.</summary>
    private Label ToggleRow(TableLayoutPanel g, Func<string> label, CheckBox c, NumericUpDown n, Func<string> unit)
    {
        c.AutoSize = false;
        c.Size = new Size(ToggleWidth, 24);
        c.Margin = new Padding(0, 1, 6, 0);
        return Row(g, label, Flow(c, Framed(n, NumWidth), Unit(unit)));
    }

    private const int ToggleWidth = 62;

    private Label CheckRow(TableLayoutPanel g, Func<string> label, CheckBox c) => Row(g, label, c);

    private const int NumWidth = 86;

    private void Full(TableLayoutPanel g, Control c)
    {
        int r = g.RowCount++;
        c.Margin = new Padding(0, 3, 0, 3);
        g.Controls.Add(c, 0, r);
        g.SetColumnSpan(c, 2);
    }

    private FlowLayoutPanel Flow(params Control[] items)
    {
        var f = new FlowLayoutPanel { AutoSize = true, WrapContents = false, BackColor = _p.Card, Margin = Padding.Empty };
        foreach (var i in items) f.Controls.Add(i);
        return f;
    }

    /// <summary>
    /// The update status can wrap (the Store note does in every language but Vietnamese). An AutoSize label's own
    /// wrapped height can come out a pixel short of what the text needs, so a wrapping status gets a measured floor.
    /// </summary>
    private void FitUpdateStatus()
    {
        var l = _updStatus;
        int w = l.MaximumSize.Width;
        if (w <= 0 || l.Text.Length == 0) { l.MinimumSize = Size.Empty; return; }
        const TextFormatFlags wrap = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.WordBreak;
        int h = TextRenderer.MeasureText(l.Text, l.Font, new Size(w, int.MaxValue), wrap).Height;
        int one = TextRenderer.MeasureText(TallSample, l.Font, new Size(int.MaxValue, int.MaxValue), RawText).Height;
        l.MinimumSize = h > one ? new Size(0, h + Px(2)) : Size.Empty;
    }

    private Label Hint(Func<string> text)
    {
        var l = Bind(new Label { AutoSize = true, UseMnemonic = false, ForeColor = _p.Sub, MaximumSize = new Size(CardWidth - 40, 0) }, text);
        _wrapLabels.Add(l);
        return l;
    }

    internal static string InfoTitle => S.InfoTitle;
    internal static string WeatherTitle => S.WeatherTitle;
    internal static string SeasonTitle => S.SeasonTitle;
    internal static string SceneryTitle => S.SceneryTitle;
    internal static string[] CardTitles => new[] { InfoTitle, WeatherTitle, SeasonTitle, SceneryTitle };

    private Control BuildInfoCard()
    {
        var card = NewCard(() => S.InfoTitle, out var g);
        g.RowCount = 1;
        foreach (var r in Regions) _region.Items.Add(r.Label);
        int w = CardWidth - 24 - LabelColumn - 6;
        foreach (var l in new[] { _infoPlace, _infoNow }) { l.Width = w; l.ForeColor = _p.Text; }
        Row(g, () => S.RowLocation, _infoPlace);
        Row(g, () => S.RowLiveWeather, _infoNow);
        Row(g, () => S.RowRegion, _region);
        return card;
    }

    private Control BuildWeatherCard()
    {
        var card = NewCard(() => S.WeatherTitle, out var g);
        g.RowCount = 1;
        foreach (var w in Weathers) _weather.Items.Add(w.Label);
        Row(g, () => S.RowWeather, _weather);
        // The change interval only shows with "Ngẫu nhiên" (the separate "Tự đổi thời tiết" setting is gone).
        _wcLabel = NumRow(g, () => S.RowChangeEvery, _wcMinutes, () => S.UnitMinutes);
        CheckRow(g, () => S.RowWeatherEffects, _effects);
        return card;
    }

    private Control BuildSeasonCard()
    {
        var card = NewCard(() => S.SeasonTitle, out var g);
        g.RowCount = 1;
        foreach (var s in Seasons) _season.Items.Add(s.Label);
        Row(g, () => S.RowSeason, _season);
        // v5.4.2: "Tự đổi mùa" and "Thực tế" are entries of the list; the duration only shows with "Tự đổi mùa".
        _seasonMinLabel = NumRow(g, () => S.RowSeasonLength, _seasonMin, () => S.UnitMinutes);
        return card;
    }

    private Control BuildSceneryCard()
    {
        var card = NewCard(() => S.SceneryTitle, out var g);
        g.RowCount = 1;
        foreach (var sc in Scenes) _scene.Items.Add(sc.Label);
        Row(g, () => S.RowScene, _scene);
        foreach (var t in Times) _time.Items.Add(t.Label);
        Row(g, () => S.RowDayNight, _time);
        NumRow(g, () => S.RowCycleLength, _cycleMin, () => S.UnitMinPerDay);
        ToggleRow(g, () => S.RowTrain, _train, _trainMin, () => S.UnitMinPerRun);
        ToggleRow(g, () => S.RowPlane, _plane, _planeMin, () => S.UnitMinPerRun);
        CheckRow(g, () => S.RowVehicles, _traffic);
        CheckRow(g, () => S.RowBackground, _ambient);
        CheckRow(g, () => S.RowPadding, _padding);
        return card;
    }

    /// <summary>Marks an effect whose volume follows the scene (the automatic mix): "55% · tự phối".</summary>
    internal static string AutoSuffix => S.AutoSuffix;

    /// <summary>Free space kept to the right of the value labels ("55% · tự phối"), so they never touch the card edge.</summary>
    private const int ValueRightGap = 10;

    private Control BuildSoundCard()
    {
        var card = NewCard(() => S.SoundTitle, out var g, showTitle: false);
        g.RowCount = 1;
        Full(g, Hint(() => S.SoundHint));
        Row(g, () => S.RowMasterVolume, Flow(_master, _masterVal));
        _masterVal.ForeColor = _p.Text; _masterVal.Margin = new Padding(6, 3, ValueRightGap, 3);
        _master.Anchor = _masterVal.Anchor = AnchorStyles.None;
        StyleButton(_remix, primary: false);
        // Same padding as every other button (StyleButton: 10 × 4). It used to be 8 × 1, the only button in the panel whose text
        // had no air above and below, and its row did not line up with the check box beside it.
        _remix.Margin = new Padding(12, 3, 0, 3);
        _autoMix.Margin = new Padding(0, 3, 0, 3);
        _autoMix.Anchor = _remix.Anchor = AnchorStyles.None;      // centred on the line of the row
        Row(g, () => S.RowMix, Flow(_autoMix, _remix));
        foreach (var (id, _) in SoundEffects.All)
        {
            var slider = new DarkSlider { Width = 230 };
            var val = new Label { AutoSize = true, UseMnemonic = false, ForeColor = _p.Sub, Margin = new Padding(6, 3, ValueRightGap, 3) };
            slider.Anchor = val.Anchor = AnchorStyles.None;            // slider and value share the row's centre line
            _fx[id] = (slider, val);
            string sid = id;
            Row(g, () => SoundEffects.Name(sid), Flow(slider, val));
        }
        return card;
    }

    private Control BuildSettingsBody()
    {
        var body = new FlowLayoutPanel { FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoSize = true, BackColor = _p.Back, Margin = Padding.Empty };
        body.Controls.Add(BuildSystemCard());
        body.Controls.Add(BuildUpdateCard());
        return body;
    }

    private Control BuildSystemCard()
    {
        var card = NewCard(() => S.SystemTitle, out var g);
        g.RowCount = 1;
        foreach (var h in Hotkeys) _hotkey.Items.Add(h);
        _hotkey.Width = 150;
        _hotkey.Margin = Padding.Empty;
        _hotkeyNote.Margin = new Padding(10, 5, 0, 0);
        Row(g, () => S.RowHotkey, Flow(_hotkey, _hotkeyNote));
        // v5.5: interface language, each choice named in its own language.
        foreach (var (_, native) in Languages) _language.Items.Add(native);
        _language.Width = 150;
        Row(g, () => S.RowLanguage, _language);
        Full(g, _autostart);
        // v5.3: wallpaper blocking / behind-icon blending is always on — no user toggle.
        // Store edition: GitHub auto-update does not apply (updates come from Microsoft Store).
        if (!StoreEdition.UsesStoreUpdates)
            Full(g, _autoUpdate);
        Full(g, _startMin);
        return card;
    }

    private Control BuildUpdateCard()
    {
        var card = NewCard(() => S.UpdateTitle, out var g);
        g.RowCount = 1;
        _updVersion.ForeColor = _p.Text;
        _updStatus.ForeColor = _p.Sub;
        Full(g, _updVersion);
        Full(g, _updStatus);
        if (StoreEdition.UsesStoreUpdates)
        {
            _updCheck.Visible = false;
            _updBar.Visible = false;
        }
        else
        {
            StyleButton(_updCheck, primary: true);
            Full(g, Flow(_updCheck));
            Full(g, _updBar);
        }
        return card;
    }

    // v5.4: the footer is Đóng (left), Kết thúc (middle) and the primary Lưu cấu hình (right). F8 still toggles the effects.
    private const int FooterHeight = 36;
    private const int FooterGap = 8;
    private readonly Button _close = new DarkButton();
    private readonly Button _exit = new DarkButton();
    private TableLayoutPanel? _footer;

    private Control BuildFooter()
    {
        var t = new TableLayoutPanel { ColumnCount = 3, RowCount = 1, AutoSize = false, Size = new Size(CardWidth, FooterHeight + 2), BackColor = _p.Back, Margin = new Padding(0, 2, 0, 0), Padding = Padding.Empty };
        t.RowStyles.Add(new RowStyle(SizeType.Absolute, FooterHeight + 2));
        for (int i = 0; i < 3; i++) t.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, CardWidth / 3f));
        StyleButton(_close, primary: false);
        StyleButton(_exit, primary: false, danger: true);
        foreach (var b in new[] { _close, _exit, _save }) { b.AutoSize = false; b.Dock = DockStyle.Fill; b.Height = FooterHeight; b.Padding = new Padding(4, 0, 4, 0); b.TextAlign = ContentAlignment.MiddleCenter; b.UseMnemonic = false; }
        StyleButton(_save, primary: true);
        _save.AutoSize = false; _save.Dock = DockStyle.Fill; _save.Height = FooterHeight; _save.Padding = new Padding(4, 0, 4, 0);
        _save.TextAlign = ContentAlignment.MiddleCenter; _save.UseMnemonic = false;
        _save.Font = new Font("Segoe UI Semibold", 9.5f);
        _close.Margin = new Padding(0, 1, FooterGap / 2, 1);
        _exit.Margin = new Padding(FooterGap / 2, 1, FooterGap / 2, 1);
        _save.Margin = new Padding(FooterGap / 2, 1, 0, 1);
        _close.Click += (_, _) => Close();
        _exit.Click += (_, _) => { if (ConfirmLeave()) _host.ExitFromPortal(); };
        t.Controls.Add(_close, 0, 0);
        t.Controls.Add(_exit, 1, 0);
        t.Controls.Add(_save, 2, 0);
        CancelButton = _close;
        _footer = t;
        LayoutFooter();
        return t;
    }

    /// <summary>
    /// Column widths for the footer: each button gets at least its text width (+ padding); the space left over
    /// is shared equally, so the three buttons look even and never clip (also with long hotkeys like Ctrl+Alt+F8).
    /// </summary>
    internal static int[] FooterColumns(int total, int gap, int[] needed)
    {
        int n = needed.Length, avail = total - gap * (n - 1);
        int sum = needed.Sum();
        var w = new int[n];
        if (sum <= avail)
        {
            // Prefer equal widths when they all fit; otherwise grow the narrow ones until they meet.
            int equal = avail / n;
            if (needed.All(x => x <= equal)) { for (int i = 0; i < n; i++) w[i] = equal; }
            else { int extra = (avail - sum) / n; for (int i = 0; i < n; i++) w[i] = needed[i] + extra; }
        }
        else
        {
            for (int i = 0; i < n; i++) w[i] = (int)Math.Floor(needed[i] * (double)avail / sum);
        }
        w[n - 1] += avail - w.Sum(); // rounding remainder → last column, so the right edge lines up with the cards
        for (int i = 0; i < n; i++) w[i] += i == 0 || i == n - 1 ? gap / 2 : gap; // margins live inside the cells
        return w;
    }

    private int[] FooterNeeded()
    {
        int Need(Button b) => TextRenderer.MeasureText(b.Text, b.Font).Width + b.Padding.Horizontal + Px(14);
        return new[] { Need(_close), Need(_exit), Need(_save) };
    }

    private void LayoutFooter()
    {
        if (_footer is null) return;
        int total = CardWidthPx > 0 ? CardWidthPx : Px(CardWidth);
        int gap = Px(FooterGap);
        var cols = FooterColumns(total, gap, FooterNeeded());
        _footer.SuspendLayout();
        _footer.Width = total;
        var buttons = new[] { _close, _exit, _save };
        foreach (var b in buttons)
            if (_logical.TryGetValue(b, out var lg)) b.Padding = ScalePad(lg.Padding);
        for (int i = 0; i < 3; i++)
        {
            _footer.ColumnStyles[i] = new ColumnStyle(SizeType.Absolute, cols[i]);
            // Margins live inside the cell (see FooterColumns). When the cell is tight, shrink
            // padding rather than clip the label — 250 % on a 1024-wide work area is the case.
            int margin = i == 0 || i == 2 ? gap / 2 : gap;
            int inner = Math.Max(0, cols[i] - margin);
            var b = buttons[i];
            int text = TextRenderer.MeasureText(b.Text, b.Font, new Size(int.MaxValue, int.MaxValue),
                TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine).Width + 2;
            if (inner < text + b.Padding.Horizontal)
            {
                int pad = Math.Max(0, (inner - text) / 2);
                b.Padding = new Padding(pad, b.Padding.Top, pad, b.Padding.Bottom);
            }
        }
        _footer.ResumeLayout(true);
    }

    private void StyleButton(Button b, bool primary, bool danger = false)
    {
        if (b is DarkButton db) db.Configure(_p, primary, danger);
        b.FlatStyle = FlatStyle.Flat;
        b.FlatAppearance.BorderColor = danger ? _p.Danger : primary ? _p.Accent : _p.Border;
        b.FlatAppearance.BorderSize = 1;
        b.BackColor = primary ? _p.Accent : _p.Card;
        b.ForeColor = primary ? Color.White : danger ? _p.Danger : _p.Text;
        b.FlatAppearance.MouseOverBackColor = primary ? ControlPaint.Light(_p.Accent, 0.15f) : _p.Hover;
        b.FlatAppearance.MouseDownBackColor = primary ? ControlPaint.Dark(_p.Accent, 0.05f) : _p.Input;
        b.Padding = new Padding(10, 4, 10, 4);
        b.Margin = new Padding(0, 3, 8, 3);
        b.Cursor = Cursors.Hand;
        b.UseMnemonic = false;
        // Button's AutoSize defaults to GrowOnly: after a larger scale it would never shrink back (v5.4.2).
        b.AutoSizeMode = AutoSizeMode.GrowAndShrink;
    }

    /// <summary>A borderless NumericUpDown inside a 1-px themed frame, with dark up/down arrows.</summary>
    private Control Framed(NumericUpDown n, int width)
    {
        n.BackColor = _p.Input;
        n.ForeColor = _p.Text;
        n.Font = Font;
        var frame = new InputFrame(_p) { Size = new Size(width, n.PreferredHeight + 8), Margin = Padding.Empty, Anchor = AnchorStyles.Left };
        n.Location = new Point(6, 4);
        n.Width = width - 8;
        frame.Controls.Add(n);
        n.EnabledChanged += (_, _) => { n.BackColor = n.Enabled ? _p.Input : _p.Card; n.ForeColor = n.Enabled ? _p.Text : _p.Sub; frame.Invalidate(); };
        n.GotFocus += (_, _) => frame.Focused2 = true;
        n.LostFocus += (_, _) => frame.Focused2 = false;
        if (n.Controls.Count > 0 && n.Controls[0] is Control spin)
        {
            // Overpaint the classic light spinner after it draws itself.
            spin.Paint += (_, e) =>
            {
                var r = spin.ClientRectangle;
                using var bg = new SolidBrush(n.Enabled ? _p.Input : _p.Card);
                e.Graphics.FillRectangle(bg, r);
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using var arrow = new SolidBrush(n.Enabled ? _p.Sub : _p.Border);
                float cx = r.Width / 2f, h = r.Height / 2f;
                e.Graphics.FillPolygon(arrow, new[] { new PointF(cx - 3.5f, h - 2.5f), new PointF(cx + 3.5f, h - 2.5f), new PointF(cx, h - 6.5f) });
                e.Graphics.FillPolygon(arrow, new[] { new PointF(cx - 3.5f, h + 2.5f), new PointF(cx + 3.5f, h + 2.5f), new PointF(cx, h + 6.5f) });
            };
        }
        return frame;
    }

    private static NumericUpDown Num(decimal min, decimal max, int decimals, decimal step, int width)
        => new() { BorderStyle = BorderStyle.None, Minimum = min, Maximum = max, DecimalPlaces = decimals, Increment = step, Width = width, TextAlign = HorizontalAlignment.Right };

    private static ComboBox Combo() => new DarkCombo { Width = 260 };
    private static ComboBox SceneCombo() => new DarkCombo { Width = 260, ShowSceneIcons = true, ItemHeight = 24, MaxDropDownItems = 16 };
    private static CheckBox Check() => new DarkCheck { AutoSize = true };

    #endregion

    #region language (v5.5)

    /// <summary>Every fixed text of the panel and where it comes from, so a language change can set them all again.</summary>
    private readonly List<(Control Control, Func<string> Text)> _bound = new();
    private string _shownLang = Lang.Vi;
    private bool _inLanguagePick;

    private T Bind<T>(T c, Func<string> text) where T : Control
    {
        _bound.Add((c, text));
        c.Text = text();
        return c;
    }

    /// <summary>Texts of the controls created as fields (before the cards that hold them are built).</summary>
    private void BindFieldTexts()
    {
        Bind(this, () => S.AppName);
        Bind(_train, () => S.CheckOn);
        Bind(_plane, () => S.CheckOn);
        Bind(_traffic, () => S.CheckVehicles);
        Bind(_ambient, () => S.CheckAmbient);
        Bind(_effects, () => S.CheckWeatherEffects);
        Bind(_padding, () => S.CheckPadding);
        Bind(_autostart, () => S.CheckAutostart);
        Bind(_autoUpdate, () => S.CheckAutoUpdate);
        Bind(_startMin, () => S.CheckStartMinimized);
        Bind(_autoMix, () => S.CheckAutoMix);
        Bind(_remix, () => S.ButtonRemix);
        Bind(_updCheck, () => S.ButtonUpdate);
        Bind(_save, () => S.ButtonSave);
        Bind(_close, () => S.ButtonClose);
        Bind(_exit, () => S.ButtonExit);
    }

    /// <summary>
    /// v5.5: switch the open panel to the host's language without closing it. Every bound text and every list is set
    /// again (selections are kept: lists are matched by id), fonts follow the language (UiFonts), and the layout is
    /// measured from scratch at the current scale exactly as after a monitor change, so the no-clip guarantees of
    /// v5.4.3 hold for the new texts too. Expanded sections stay as they are.
    /// </summary>
    internal void ApplyLanguage()
    {
        if (IsDisposed) return;
        Lang.Set(_host.Config.Language);
        if (_shownLang == Lang.Current) return;
        _shownLang = Lang.Current;
        bool was = _syncing;
        _syncing = true;
        SuspendLayout();
        try
        {
            foreach (var (c, text) in _bound) c.Text = text();
            Refill(_region, Regions.Select(r => r.Label));
            Refill(_weather, Weathers.Select(w => w.Label));
            Refill(_season, Seasons.Select(s => s.Label));
            Refill(_scene, Scenes.Select(s => s.Label));
            Refill(_time, Times.Select(t => t.Label));
        }
        finally { ResumeLayout(false); _syncing = was; }
        ApplyScale(_scale);
        SyncFromHostCore();
        if (Visible) FitToScreen(reposition: false);
        Invalidate(true);
    }

    private static void Refill(ComboBox cb, IEnumerable<string> labels)
    {
        cb.BeginUpdate();
        try
        {
            cb.Items.Clear();
            foreach (var l in labels) cb.Items.Add(l);
        }
        finally { cb.EndUpdate(); }
    }

    #endregion

    #region sync

    private void WireEvents()
    {
        _save.Click += (_, _) => { _host.SaveConfig(); SyncFromHost(); };
        _region.SelectedIndexChanged += (_, _) => Apply(c => c.RegionMode = Regions[Math.Max(0, _region.SelectedIndex)].Id, refreshWeather: true);
        _weather.SelectedIndexChanged += (_, _) =>
        {
            if (_syncing) return;
            var id = Weathers[Math.Max(0, _weather.SelectedIndex)].Id;
            _host.Mutate(c => c.ApplyWeatherOverrideSelection(id)); // "Đêm sao" → Cố định ban đêm; "Tuyết rơi" → Mùa đông
            SyncFromHost();
        };
        _wcMinutes.ValueChanged += (_, _) => Apply(c => c.WeatherCycleRandomMinutes = (float)_wcMinutes.Value);
        _season.SelectedIndexChanged += (_, _) =>
        {
            if (_syncing) return;
            var id = Seasons[Math.Max(0, _season.SelectedIndex)].Id;
            _host.Mutate(c => c.ApplySeasonSelection(id)); // leaving winter while snow is chosen puts the weather back to "Thực tế"
            SyncFromHost();
        };
        _seasonMin.ValueChanged += (_, _) => Apply(c => c.SeasonCycleMinutes = (float)_seasonMin.Value);
        _scene.SelectedIndexChanged += (_, _) => Apply(c => c.SceneMode = Scenes[Math.Max(0, _scene.SelectedIndex)].Id);
        _time.SelectedIndexChanged += (_, _) => Apply(c => c.TimeMode = Times[Math.Max(0, _time.SelectedIndex)].Id);
        _train.CheckedChanged += (_, _) => Apply(c => c.ShowTrain = _train.Checked);
        _cycleMin.ValueChanged += (_, _) =>
        {
            if (_syncing) return;
            var v = (float)_cycleMin.Value;
            _host.Mutate(c => SceneClock.SetCycleMinutes(c, v, DateTime.Now));
        };
        _trainMin.ValueChanged += (_, _) => Apply(c => c.TrainCrossingMinutes = (float)_trainMin.Value);
        _plane.CheckedChanged += (_, _) => Apply(c => c.ShowAirplane = _plane.Checked);
        _planeMin.ValueChanged += (_, _) => Apply(c => c.AirplaneCycleMinutes = (float)_planeMin.Value);
        _traffic.CheckedChanged += (_, _) => Apply(c => c.ShowCyclist = _traffic.Checked);
        _ambient.CheckedChanged += (_, _) => Apply(c => c.ShowAmbientDetails = _ambient.Checked);
        _effects.CheckedChanged += (_, _) => Apply(c => c.ShowWeatherEffects = _effects.Checked);
        _padding.CheckedChanged += (_, _) => Apply(c => c.ShowIconPadding = _padding.Checked);
        _master.ValueChanged += (_, _) => { _masterVal.Text = _master.Value + "%"; Apply(c => c.SoundMasterVolume = _master.Value); };
        foreach (var (id, pair) in _fx)
        {
            var (slider, val) = pair;
            string key = id;
            slider.ValueChanged += (_, _) =>
            {
                if (_syncing) return;
                _host.Mutate(c => SoundMix.SetManual(c, key, slider.Value));   // a hand-set effect keeps its value
                SyncSound();
            };
        }
        _autoMix.CheckedChanged += (_, _) =>
        {
            if (_syncing) return;
            bool on = _autoMix.Checked;
            var preset = _host.SceneSoundMix;
            _host.Mutate(c => SoundMix.SetAutoMix(c, on, preset));
            SyncFromHost();
        };
        _remix.Click += (_, _) => { _host.Mutate(SoundMix.ResetToScene); SyncFromHost(); };
        _hotkey.SelectedIndexChanged += (_, _) =>
        {
            if (_syncing || _hotkey.SelectedItem is not string hk) return;
            _host.Mutate(c => c.Hotkey = hk, hotkey: true);
        };
        _language.SelectedIndexChanged += (_, _) =>
        {
            if (_syncing || _language.SelectedIndex < 0) return;
            var id = Languages[_language.SelectedIndex].Id;
            if (Lang.Normalize(_host.Config.Language) == id) return;
            _inLanguagePick = true;
            try { _host.Mutate(c => c.Language = id); }
            finally { _inLanguagePick = false; }
            // Retranslate once the drop-down's own event is over: fonts and item heights of every list change.
            if (IsHandleCreated) { try { BeginInvoke(new Action(SyncFromHost)); } catch { } }
            else SyncFromHost();
        };
        _autostart.CheckedChanged += (_, _) =>
        {
            if (_syncing) return;
            try { AutoStart.Set(_autostart.Checked, Application.ExecutablePath); }
            catch (Exception ex) { MessageBox.Show(this, S.AutostartFailed(ex.Message), S.AppName); }
            SyncFromHost();
        };
        _autoUpdate.CheckedChanged += (_, _) => Apply(c => c.AutoUpdateEnabled = _autoUpdate.Checked);
        _startMin.CheckedChanged += (_, _) => Apply(c => c.StartMinimized = _startMin.Checked);
        _updCheck.Click += async (_, _) => await _host.CheckAndUpdateAsync();
    }

    private void Apply(Action<AppConfig> change, bool refreshWeather = false)
    {
        if (_syncing) return;
        _host.Mutate(change, refreshWeather: refreshWeather);
    }

    private void OnHostChanged()
    {
        if (IsDisposed || !IsHandleCreated) return;
        if (InvokeRequired) { try { BeginInvoke(new Action(SyncFromHost)); } catch { } return; }
        SyncFromHost();
    }

    private static int IndexOf((string Id, string Label)[] list, string? id)
    {
        for (int i = 0; i < list.Length; i++) if (list[i].Id == id) return i;
        return 0;
    }

    private void UpdateInfo()
    {
        var info = _host.WeatherInfo;
        string now = info.Temperature + "  ·  " + info.Condition;
        if (_infoPlace.Text != info.Location) _infoPlace.Text = info.Location;
        if (_infoNow.Text != now) _infoNow.Text = now;
    }

    internal void SyncFromHost()
    {
        if (IsDisposed) return;
        // v5.5: a language change (picked here, by Discard, or by a reloaded config) retranslates the panel first.
        if (!_inLanguagePick && Lang.Normalize(_host.Config.Language) != _shownLang) ApplyLanguage();
        SyncFromHostCore();
        RefitIfNeeded();
    }

    private void SyncFromHostCore()
    {
        _syncing = true;
        try
        {
            var c = _host.Config;
            bool on = _host.EffectOn;
            _status.Text = S.StatusLine(_host.StatusText, _host.HotkeyDisplay);
            _status.ForeColor = !on ? _p.Sub : _host.Fused ? _p.Ok : _p.Warn;
            UpdateInfo();
            SetIndex(_region, IndexOf(Regions, c.RegionMode));
            SetIndex(_weather, IndexOf(Weathers, c.WeatherPreview));
            SetNum(_wcMinutes, c.WeatherCycleRandomMinutes);
            bool changed = ShowRow(_wcLabel, c.WeatherPreview == WeatherCycle.Random);
            SetIndex(_season, IndexOf(Seasons, c.Season));
            SetNum(_seasonMin, c.SeasonCycleMinutes);
            changed |= ShowRow(_seasonMinLabel, c.Season == AudioTaskbar.Seasons.Cycle);
            if (changed) RefitSoon();
            SetIndex(_scene, IndexOf(Scenes, c.SceneMode));
            SetIndex(_time, IndexOf(Times, c.TimeMode));
            _train.Checked = c.ShowTrain;
            SetNum(_trainMin, c.TrainCrossingMinutes);
            _trainMin.Enabled = c.ShowTrain;
            _plane.Checked = c.ShowAirplane;
            SetNum(_planeMin, c.AirplaneCycleMinutes);
            _planeMin.Enabled = c.ShowAirplane;
            SetNum(_cycleMin, c.DayCycleMinutes);
            _cycleMin.Enabled = c.TimeMode == "cycle";
            _traffic.Checked = c.ShowCyclist;
            _ambient.Checked = c.ShowAmbientDetails;
            _effects.Checked = c.ShowWeatherEffects;
            _padding.Checked = c.ShowIconPadding;

            _master.Value = c.SoundMasterVolume; _masterVal.Text = c.SoundMasterVolume + "%";
            SyncSoundCore(c);

            if (!_hotkey.Items.Contains(c.Hotkey)) _hotkey.Items.Add(c.Hotkey);
            _hotkey.SelectedItem = c.Hotkey;
            _hotkeyNote.Text = _host.HotkeyOk ? S.HotkeyActive : S.HotkeyTaken;
            SetIndex(_language, Math.Max(0, Lang.Index(c.Language)));
            _hotkeyNote.ForeColor = _host.HotkeyOk ? _p.Ok : _p.Danger;

            _autostart.Checked = AutoStart.IsEnabled();
            _autoUpdate.Checked = c.AutoUpdateEnabled;
            _startMin.Checked = c.StartMinimized;

            bool unsaved = _host.HasUnsavedChanges;
            _dirty.Text = unsaved ? S.Unsaved : S.Saved;
            _dirty.ForeColor = unsaved ? _p.Warn : _p.Sub;
            _save.Enabled = unsaved;
            _save.BackColor = unsaved ? _p.Accent : _p.Card;
            _save.ForeColor = unsaved ? Color.White : _p.Sub;
            _save.FlatAppearance.BorderColor = unsaved ? _p.Accent : _p.Border;

            _updVersion.Text = S.CurrentVersion(AutoUpdater.AppVersion());
            if (StoreEdition.UsesStoreUpdates)
            {
                _updStatus.Text = StoreEdition.StoreUpdateMessage + ". " + S.StoreWillInstall;
                _updStatus.ForeColor = _p.Ok;
                FitUpdateStatus();
                _updCheck.Visible = false;
                _updBar.Visible = false;
                return;
            }
            var last = _host.LastUpdateResult;
            _updStatus.Text = _host.UpdateBusy || _host.UpdateStage.Length > 0 && last is null
                ? _host.UpdateStage
                : last is null ? S.NotChecked : (_host.UpdateStage.Length > 0 ? _host.UpdateStage : last.Message) + "  (" + last.CheckedAt.ToString("HH:mm") + ")";
            _updStatus.ForeColor = last?.Status switch
            {
                UpdateStatus.UpToDate => _p.Ok,
                UpdateStatus.UpdateAvailable => _p.Accent,
                null => _p.Sub,
                _ => _p.Warn
            };
            FitUpdateStatus();
            _updCheck.Enabled = !_host.UpdateBusy;
            double p = _host.UpdateProgress;
            _updBar.Visible = _host.UpdateBusy && p >= 0;
            if (p >= 0) _updBar.Value = (int)Math.Round(Math.Clamp(p, 0, 1) * 100);
        }
        finally { _syncing = false; }
    }

    /// <summary>Effect sliders: the volume heard right now; "· tự phối" marks one that follows the scene (automatic mix).</summary>
    private void SyncSound()
    {
        if (IsDisposed || _syncing) return;
        _syncing = true;
        try { SyncSoundCore(_host.Config); }
        finally { _syncing = false; }
    }

    private void SyncSoundCore(AppConfig c)
    {
        var eff = SoundMix.Effective(c, c.SoundAutoMix ? _host.SceneSoundMix : null);
        foreach (var (id, pair) in _fx)
        {
            int v = eff.TryGetValue(id, out var x) ? x : 0;
            bool auto = c.SoundAutoMix && !c.SoundManual.Contains(id);
            pair.Slider.Value = v;
            string text = v + "%" + (auto ? AutoSuffix : "");
            if (pair.Value.Text != text) pair.Value.Text = text;
        }
        _autoMix.Checked = c.SoundAutoMix;
        _remix.Enabled = c.SoundAutoMix && c.SoundManual.Count > 0;
    }

    /// <summary>Show or hide a whole grid row (its label and its control). True when it changed.</summary>
    private bool ShowRow(Label? label, bool visible)
    {
        if (label?.Parent is not TableLayoutPanel g) return false;
        bool changed = !_rowShown.TryGetValue(label, out var was) || was != visible;
        _rowShown[label] = visible;
        var c = g.GetControlFromPosition(1, g.GetRow(label));
        label.Visible = visible;
        if (c is not null) c.Visible = visible;
        return changed;
    }

    private readonly Dictionary<Label, bool> _rowShown = new();
    /// <summary>Test hooks: whether the conditional rows are shown (Control.Visible is false for any control of a hidden form).</summary>
    internal bool WeatherIntervalShown => _wcLabel is not null && _rowShown.GetValueOrDefault(_wcLabel);
    internal bool SeasonMinutesShown => _seasonMinLabel is not null && _rowShown.GetValueOrDefault(_seasonMinLabel);

    private static void SetNum(NumericUpDown n, float value)
    {
        var v = Math.Clamp((decimal)value, n.Minimum, n.Maximum);
        if (n.Value != v) n.Value = v;
    }

    private static void SetIndex(ComboBox cb, int i)
    {
        if (cb.SelectedIndex != i && i >= 0 && i < cb.Items.Count) cb.SelectedIndex = i;
    }

    #endregion

    #region unsaved changes

    private UnsavedChoice DefaultPrompt()
    {
        var r = MessageBox.Show(this, S.UnsavedPrompt, S.AppName, MessageBoxButtons.YesNoCancel, MessageBoxIcon.Question);
        return r switch { DialogResult.Yes => UnsavedChoice.Save, DialogResult.No => UnsavedChoice.Discard, _ => UnsavedChoice.Cancel };
    }

    /// <summary>True when it is fine to leave (nothing unsaved, or the user chose to save / discard).</summary>
    internal bool ConfirmLeave()
    {
        if (!_host.HasUnsavedChanges) return true;
        switch (PromptUnsaved())
        {
            case UnsavedChoice.Save: _host.SaveConfig(); return true;
            case UnsavedChoice.Discard: _host.DiscardChanges(); return true;
            default: return false;
        }
    }

    #endregion

    public void ShowAndActivate()
    {
        SyncFromHost();
        if (!Visible) Show();
        FitToScreen();
        if (WindowState == FormWindowState.Minimized) WindowState = FormWindowState.Normal;
        // bring to front even when another app owns the foreground
        TopMost = true;
        Activate();
        TopMost = false;
        BringToFront();
    }

    /// <summary>Content root of the panel (used by the headless preview, which draws it at full height).</summary>
    internal Control Content => _stack!;

    private void RefitSoon()
    {
        if (!IsHandleCreated || IsDisposed) return;
        // Pin the open/close header (not an older focused control further up the panel).
        Control? header = ActiveControl is ExpanderHeader h ? h : ExpanderHeaderOf(ActiveControl);
        try
        {
            BeginInvoke(new Action(() =>
            {
                // Decide from the current viewport, after any test/setup FitTo, and before this refit
                // resets the stack. Only then do we pull a just-toggled header back into view.
                bool keep = header is { IsDisposed: false, Visible: true } && ControlIsInViewport(header);
                FitToScreen(reposition: true);
                if (keep && header is { IsDisposed: false, Visible: true }) EnsureControlInView(header);
            }));
        }
        catch { }
    }

    /// <summary>High DPI / small screens: never taller than the work area — scroll instead. Re-evaluated when a section opens or closes.</summary>
    internal void FitToScreen(bool reposition = true)
    {
        try { FitTo(Screen.FromControl(this).WorkingArea, reposition); }
        catch { }
    }

    /// <summary>
    /// Fit into <paramref name="wa"/>. Too tall: fixed height with a vertical scroll bar only. Too narrow — a small
    /// work area, or Windows clamping the window to the monitor — the cards shrink so no control spills past the
    /// client edge or under the scroll bar. When the OS allows it, the width is still content + bar (v5.4.2 / v5.4.3).
    /// </summary>
    internal void FitTo(Rectangle wa, bool reposition = true)
    {
        if (_fitting) return;
        _fitting = true;
        try
        {
            // Back to the natural (uncapped) layout first, so closing a section or a larger screen can shrink the window again.
            // Measuring AutoSize height needs the stack at Y=0; the previous offset is restored after the new range is known.
            int keepY = _scrollY;
            Control? keepFocus = ActiveControl;
            bool wasCapped = _maxContentWidth != int.MaxValue;
            _maxContentWidth = int.MaxValue;
            AutoScroll = false;
            AutoSize = true;
            HorizontalScroll.Enabled = false;
            _scrollY = 0;
            if (_stack is not null) _stack.Location = new Point(Padding.Left, Padding.Top);
            if (_vbar is not null) _vbar.Visible = false;
            _scrolling = false;
            if (wasCapped) Relayout();
            else PerformLayout();

            int margin = Px(16);
            int maxOuterH = Math.Max(Px(200), wa.Height - margin);
            int maxOuterW = Math.Max(Px(320), wa.Width - margin);
            if (IsHandleCreated)
            {
                try
                {
                    var track = SystemInformation.MaxWindowTrackSize;
                    if (track.Width > 0) maxOuterW = Math.Min(maxOuterW, track.Width);
                    if (track.Height > 0) maxOuterH = Math.Min(maxOuterH, track.Height);
                }
                catch { }
            }

            int frameW = SizeFromClientSize(new Size(200, 200)).Width - 200;
            int maxClientW = Math.Max(Px(200), maxOuterW - Math.Max(0, frameW));

            bool vscroll = Height > maxOuterH;
            int bar = vscroll ? ScrollBarWidth : 0;
            int maxStack = maxClientW - Padding.Horizontal - bar;
            if ((_stack?.Width ?? 0) > maxStack)
            {
                _maxContentWidth = Math.Max(Px(200), maxStack);
                Relayout();
            }
            // Wrapping / taller rows may now need a vertical bar, which steals a strip of width.
            if (!vscroll && Height > maxOuterH)
            {
                vscroll = true;
                maxStack = maxClientW - Padding.Horizontal - ScrollBarWidth;
                if ((_stack?.Width ?? 0) > maxStack)
                {
                    _maxContentWidth = Math.Max(Px(200), maxStack);
                    Relayout();
                }
            }

            int contentW = (_stack?.Width ?? 0) + Padding.Horizontal;
            if (vscroll || Height > maxOuterH)
            {
                AutoSize = false;
                AutoScroll = false;
                HorizontalScroll.Enabled = false;
                int wantClient = contentW + ScrollBarWidth;
                Size = new Size(
                    Math.Min(maxOuterW, SizeFromClientSize(new Size(wantClient, 100)).Width),
                    maxOuterH);
                PerformLayout();
                ShrinkToActualClient(vscroll: true);
                _scrolling = true;
                SetScrollY(keepY);
            }
            else
            {
                PerformLayout();
                ShrinkToActualClient(vscroll: false);
            }

            RestoreFocusAfterFit(keepFocus);

            if (!reposition) return;
            if (Bottom > wa.Bottom || Top < wa.Top) Top = Math.Max(wa.Top, wa.Bottom - Height);
            if (Right > wa.Right) Left = Math.Max(wa.Left, wa.Right - Width);
            if (Left < wa.Left) Left = wa.Left;
        }
        finally { _fitting = false; }
    }

    /// <summary>Windows may clamp a visible window to the monitor even after we asked for a smaller size. Shrink the cards to the client we actually received.</summary>
    private void ShrinkToActualClient(bool vscroll)
    {
        if (!IsHandleCreated) return;
        int bar = vscroll ? ScrollBarWidth : 0;
        int need = ContentWidthNeeded + bar;
        if (ClientSize.Width >= need) return;
        _maxContentWidth = Math.Max(Px(200), ClientSize.Width - Padding.Horizontal - bar);
        Relayout();
        if (!vscroll) return;
        int want = ContentWidthNeeded + ScrollBarWidth;
        if (ClientSize.Width < want && ClientSize.Width > 0)
        {
            _maxContentWidth = Math.Max(Px(200), ClientSize.Width - Padding.Horizontal - ScrollBarWidth);
            Relayout();
        }
    }

    /// <summary>Width the content needs inside the window (cards + padding), for tests.</summary>
    internal int ContentWidthNeeded => (_stack?.Width ?? 0) + Padding.Horizontal;
    internal bool Scrolling => _scrolling;

    /// <summary>Thin owner-drawn bar, visible only while the panel is scrolling. Replaces the system AutoScroll bar so the track matches the panel background at every DPI.</summary>
    internal bool DarkScrollBarVisible => _vbar is { Visible: true };
    /// <summary>Width reserved for the bar at the current scale (12 px at 100 %).</summary>
    internal int ScrollBarWidth => Math.Max(Px(12), 8);
    internal int ScrollY => _scrollY;
    internal int ScrollMaximum => ScrollMax;
    internal int ScrollViewport => Math.Max(1, ClientSize.Height - Padding.Vertical);
    internal Color PanelBackColor => _p.Back;
    internal bool PanelIsDark => _p.Dark;
    internal (Color Track, Color ThumbIdle, Color ThumbHover, Color ThumbDrag) ScrollBarColors =>
        _vbar is { } b ? (b.TrackColor, b.ThumbIdle, b.ThumbHover, b.ThumbDrag) : (_p.Back, _p.Border, _p.Hover, _p.Sub);
    internal Rectangle ScrollBarBounds => _vbar?.Bounds ?? Rectangle.Empty;
    internal Rectangle ScrollBarThumbRect => _vbar?.ThumbRect ?? Rectangle.Empty;
    /// <summary>Last theme applied to an open combo drop-down list, for tests. Null until a list is opened in dark mode.</summary>
    internal static string? LastComboListTheme { get; set; }
    internal void ScrollContentTo(int y) => SetScrollY(y);

    /// <summary>
    /// The panel uses a custom-positioned stack instead of AutoScroll. ContainerControl must not
    /// move the stack when focus changes (that would jump back to the top control).
    /// </summary>
    protected override Point ScrollToControl(Control activeControl) =>
        _stack?.Location ?? DisplayRectangle.Location;

    private void RestoreFocusAfterFit(Control? keepFocus)
    {
        if (!IsHandleCreated) return;
        Control? target = keepFocus is { IsDisposed: false, Visible: true, CanFocus: true }
            ? keepFocus
            : ExpanderHeaderOf(keepFocus);
        if (target is not { IsDisposed: false, Visible: true, CanFocus: true }) return;
        if (!target.Focused) target.Focus();
        // Do not scroll the restored control into view: the user may have wheel-scrolled away
        // from it. FitTo already restored the offset; RefitSoon keeps the toggled header visible.
    }

    /// <summary>Header of the expander that <paramref name="c"/> lives in, if any.</summary>
    private static Control? ExpanderHeaderOf(Control? c)
    {
        for (var p = c; p is not null; p = p.Parent)
            if (p is Expander e) return e.Controls.Count > 0 ? e.Controls[0] : null;
        return null;
    }

    private bool ControlIsInViewport(Control c)
    {
        if (!c.IsHandleCreated || !IsHandleCreated) return false;
        try
        {
            Point inForm = PointToClient(c.PointToScreen(Point.Empty));
            return inForm.Y + c.Height > 0 && inForm.Y < ClientSize.Height;
        }
        catch { return false; }
    }

    private void EnsureControlInView(Control c)
    {
        if (!_scrolling || _stack is null || !c.IsHandleCreated || !IsHandleCreated) return;
        try
        {
            int view = ScrollViewport;
            Point p = _stack.PointToClient(c.PointToScreen(Point.Empty));
            if (p.Y < _scrollY) SetScrollY(p.Y);
            else if (p.Y + c.Height > _scrollY + view) SetScrollY(p.Y + c.Height - view);
        }
        catch { }
    }
    internal void HandleMouseWheel(int delta)
    {
        int lines = SystemInformation.MouseWheelScrollLines;
        int line = lines <= 0
            ? Math.Max(1, ScrollViewport * 9 / 10)
            : Math.Max(Px(24), lines * Math.Max(1, Font.Height));
        SetScrollY(_scrollY - (int)Math.Round(delta / 120.0 * line));
    }

    private int ScrollMax
    {
        get
        {
            if (!_scrolling || _stack is null) return 0;
            return Math.Max(0, _stack.Height + Padding.Vertical - ClientSize.Height);
        }
    }

    private void SetScrollY(int y)
    {
        y = Math.Clamp(y, 0, ScrollMax);
        _scrollY = y;
        if (_stack is not null) _stack.Location = new Point(Padding.Left, Padding.Top - _scrollY);
        SyncScrollBar();
    }

    private void SyncScrollBar()
    {
        if (_vbar is null) return;
        _syncingScroll = true;
        try
        {
            if (!_scrolling || ScrollMax <= 0)
            {
                _vbar.Visible = false;
                return;
            }
            int bar = ScrollBarWidth;
            _vbar.Bounds = new Rectangle(ClientSize.Width - bar, 0, bar, ClientSize.Height);
            _vbar.SetRange(0, ScrollMax, ScrollViewport);
            _vbar.Value = _scrollY;
            _vbar.Visible = true;
            _vbar.BringToFront();
            _vbar.Invalidate();
        }
        finally { _syncingScroll = false; }
    }

    protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
    {
        if (_scrolling && keyData is Keys.Up or Keys.Down or Keys.PageUp or Keys.PageDown or Keys.Home or Keys.End)
        {
            if (IsKeyInput(ActiveControl) && !(ActiveControl is DarkSlider && keyData is (Keys.PageUp or Keys.PageDown)))
                return base.ProcessCmdKey(ref msg, keyData);
            int page = Math.Max(1, ScrollViewport * 9 / 10);
            int line = Math.Max(Px(24), Font.Height * 2);
            if (keyData == Keys.Up) SetScrollY(_scrollY - line);
            else if (keyData == Keys.Down) SetScrollY(_scrollY + line);
            else if (keyData == Keys.PageUp) SetScrollY(_scrollY - page);
            else if (keyData == Keys.PageDown) SetScrollY(_scrollY + page);
            else if (keyData == Keys.Home) SetScrollY(0);
            else SetScrollY(ScrollMax);
            return true;
        }
        return base.ProcessCmdKey(ref msg, keyData);
    }

    private static bool IsKeyInput(Control? c)
    {
        for (; c is not null; c = c.Parent)
            if (c is ComboBox or NumericUpDown or UpDownBase or DarkSlider or TextBox) return true;
        return false;
    }

    /// <summary>Wheel over any child (except a number box, or an open drop-down) scrolls the panel. No process-wide message filter, so tests never leak one.</summary>
    private void HookMouseWheel()
    {
        MouseWheel -= OnChildWheel;
        MouseWheel += OnChildWheel;
        foreach (var c in Descendants(this, includeCollapsed: true))
        {
            if (c is NumericUpDown or UpDownBase) continue;
            c.MouseWheel -= OnChildWheel;
            c.MouseWheel += OnChildWheel;
        }
    }

    protected override void OnMouseWheel(MouseEventArgs e)
    {
        if (_scrolling)
        {
            HandleMouseWheel(e.Delta);
            if (e is HandledMouseEventArgs he) he.Handled = true;
            return;
        }
        base.OnMouseWheel(e);
    }

    private void OnChildWheel(object? sender, MouseEventArgs e)
    {
        if (!_scrolling) return;
        if (sender is ComboBox { DroppedDown: true }) return;
        HandleMouseWheel(e.Delta);
        if (e is HandledMouseEventArgs he) he.Handled = true;
    }

    public void ForceClose()
    {
        _forceClose = true;
        Close();
    }

    protected override void OnFormClosing(FormClosingEventArgs e)
    {
        // X / Đóng still means leave the panel and keep the effect running, after asking about unsaved edits.
        // The form is disposed so USER objects, fonts and the control tree are released. The next open rebuilds the panel.
        if (!_forceClose && e.CloseReason == CloseReason.UserClosing)
        {
            if (!ConfirmLeave()) { e.Cancel = true; return; }
        }
        base.OnFormClosing(e);
    }

    #region visuals

    internal sealed class Palette
    {
        public Color Back, Card, Border, Text, Sub, Accent, Ok, Warn, Danger;

        public bool Dark { get; init; }
        public Color Input { get; init; }
        public Color Hover { get; init; }

        /// <summary>Tests can pin a light or dark palette so CI (often a light-theme Server image) still covers both.</summary>
        [ThreadStatic] internal static Palette? Override;

        public static Palette DarkTheme() => new()
        {
            Dark = true, Input = Color.FromArgb(53, 56, 65), Hover = Color.FromArgb(62, 66, 76),
            Back = Color.FromArgb(32, 33, 38), Card = Color.FromArgb(43, 45, 52), Border = Color.FromArgb(70, 74, 84),
            Text = Color.FromArgb(236, 238, 242), Sub = Color.FromArgb(168, 174, 186), Accent = Color.FromArgb(22, 160, 133),
            Ok = Color.FromArgb(64, 200, 140), Warn = Color.FromArgb(240, 180, 70), Danger = Color.FromArgb(240, 100, 96)
        };

        public static Palette LightTheme() => new()
        {
            Dark = false, Input = Color.White, Hover = Color.FromArgb(234, 238, 243),
            Back = Color.FromArgb(242, 244, 247), Card = Color.White, Border = Color.FromArgb(214, 219, 226),
            Text = Color.FromArgb(28, 32, 40), Sub = Color.FromArgb(96, 104, 118), Accent = Color.FromArgb(14, 138, 116),
            Ok = Color.FromArgb(20, 140, 80), Warn = Color.FromArgb(190, 120, 10), Danger = Color.FromArgb(200, 50, 50)
        };

        public static Palette Current()
        {
            if (Override is not null) return Override;
            bool dark = false;
            try
            {
                using var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
                dark = k?.GetValue("AppsUseLightTheme") is int v && v == 0;
            }
            catch { }
            return dark ? DarkTheme() : LightTheme();
        }

    }

    private static GraphicsPath Round(RectangleF r, float radius)
    {
        var path = new GraphicsPath();
        float d = radius * 2;
        path.AddArc(r.X, r.Y, d, d, 180, 90);
        path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    /// <summary>Card with 8-px rounded corners and a hairline border (the grid sits inside the 4-px inset).</summary>
    private sealed class Card : Panel
    {
        private readonly Palette _p;
        public Card(Palette p)
        {
            _p = p;
            AutoSize = false;
            BackColor = p.Back;
            Padding = new Padding(4);
            DoubleBuffered = true;
            ResizeRedraw = true;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using var path = Round(new RectangleF(0.5f, 0.5f, Width - 1.5f, Height - 1.5f), 8);
            using var fill = new SolidBrush(_p.Card);
            using var pen = new Pen(_p.Border);
            e.Graphics.FillPath(fill, path);
            e.Graphics.DrawPath(pen, path);
        }
    }

    /// <summary>Rounded 1-px frame hosting an input; accent border while focused.</summary>
    private sealed class InputFrame : Panel
    {
        private readonly Palette _p;
        private bool _focused;
        public bool Focused2 { get => _focused; set { _focused = value; Invalidate(); } }
        public InputFrame(Palette p) { _p = p; BackColor = p.Card; DoubleBuffered = true; ResizeRedraw = true; }

        protected override void OnPaint(PaintEventArgs e)
        {
            bool en = Controls.Count == 0 || Controls[0].Enabled;
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using var path = Round(new RectangleF(0.5f, 0.5f, Width - 1.5f, Height - 1.5f), 4);
            using var fill = new SolidBrush(en ? _p.Input : _p.Card);
            using var pen = new Pen(_focused && en ? _p.Accent : _p.Border);
            e.Graphics.FillPath(fill, path);
            e.Graphics.DrawPath(pen, path);
        }
    }

    /// <summary>
    /// Thin owner-drawn vertical scrollbar painted with the panel palette. The track is the same colour as
    /// the panel background; the thumb is a rounded pill that lightens on hover and while dragged. No arrow
    /// buttons (Windows 11 style). The form drives the wheel and the keyboard; this control handles drag
    /// and click-to-page.
    /// </summary>
    internal sealed class DarkVScrollBar : Control
    {
        private readonly Palette _p;
        private bool _thumbHover, _dragging;
        private int _dragOffset, _value, _minimum, _maximum, _viewport = 1;

        public DarkVScrollBar(Palette p)
        {
            _p = p;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Opaque, true);
            TabStop = false;
            BackColor = p.Back;
        }

        protected override void OnPaintBackground(PaintEventArgs e)
        {
            // Always fill from the panel palette — never the system scrollbar or button face, whatever the OS theme.
            e.Graphics.Clear(_p.Back);
        }

        public int Value
        {
            get => _value;
            set
            {
                int v = Math.Clamp(value, _minimum, Math.Max(_minimum, _maximum));
                if (v == _value) return;
                _value = v;
                Invalidate();
                ValueChanged?.Invoke(this, EventArgs.Empty);
            }
        }

        public event EventHandler? ValueChanged;

        public void SetRange(int minimum, int maximum, int viewport)
        {
            _minimum = minimum;
            _maximum = Math.Max(maximum, minimum);
            _viewport = Math.Max(1, viewport);
            int v = Math.Clamp(_value, _minimum, _maximum);
            if (v != _value) _value = v;
            Invalidate();
        }

        internal Color TrackColor => _p.Back;
        internal Color ThumbIdle => Mix(_p.Border, _p.Sub, 0.28f);
        internal Color ThumbHover => Mix(_p.Border, _p.Sub, 0.58f);
        internal Color ThumbDrag => Mix(_p.Border, _p.Sub, 0.85f);
        internal Color ThumbColor => _dragging ? ThumbDrag : _thumbHover ? ThumbHover : ThumbIdle;

        private static Color Mix(Color a, Color b, float t) => Color.FromArgb(
            (int)Math.Round(a.R + (b.R - a.R) * t),
            (int)Math.Round(a.G + (b.G - a.G) * t),
            (int)Math.Round(a.B + (b.B - a.B) * t));

        internal int MinThumb => Math.Max(Width * 2, 24);

        internal Rectangle ThumbRect
        {
            get
            {
                int travel = Height;
                int range = Math.Max(0, _maximum - _minimum);
                int content = range + _viewport;
                if (content <= _viewport || travel <= 0) return Rectangle.Empty;
                int thumbH = Math.Max(MinThumb, (int)Math.Round((double)_viewport / content * travel));
                thumbH = Math.Min(thumbH, travel);
                int room = Math.Max(0, travel - thumbH);
                int y = range == 0 || room == 0 ? 0 : (int)Math.Round((double)(_value - _minimum) / range * room);
                int pad = Math.Max(2, (int)Math.Round(Width * 0.22));
                return new Rectangle(pad, y, Math.Max(3, Width - 2 * pad), thumbH);
            }
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(_p.Back);
            var tr = ThumbRect;
            if (tr.Width <= 0 || tr.Height <= 0) return;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            float r = Math.Max(1.5f, tr.Width / 2f);
            using var path = Round(new RectangleF(tr.X, tr.Y, tr.Width, tr.Height), r);
            using var fill = new SolidBrush(ThumbColor);
            g.FillPath(fill, path);
        }

        protected override void OnMouseDown(MouseEventArgs e)
        {
            base.OnMouseDown(e);
            if (e.Button != MouseButtons.Left) return;
            Capture = true;
            var thumb = ThumbRect;
            if (thumb.Contains(e.Location))
            {
                _dragging = true;
                _dragOffset = e.Y - thumb.Y;
                Invalidate();
            }
            else PageTowards(e.Y);
        }

        protected override void OnMouseMove(MouseEventArgs e)
        {
            base.OnMouseMove(e);
            bool over = ThumbRect.Contains(e.Location);
            if (over != _thumbHover) { _thumbHover = over; if (!_dragging) Invalidate(); }
            if (!_dragging) return;
            int thumbH = ThumbRect.Height;
            int room = Math.Max(1, Height - thumbH);
            int y = Math.Clamp(e.Y - _dragOffset, 0, room);
            int range = Math.Max(0, _maximum - _minimum);
            Value = range == 0 ? _minimum : _minimum + (int)Math.Round((double)y / room * range);
        }

        protected override void OnMouseUp(MouseEventArgs e)
        {
            base.OnMouseUp(e);
            if (e.Button != MouseButtons.Left) return;
            Capture = false;
            if (_dragging) { _dragging = false; Invalidate(); }
        }

        protected override void OnMouseLeave(EventArgs e)
        {
            base.OnMouseLeave(e);
            if (!_dragging && _thumbHover) { _thumbHover = false; Invalidate(); }
        }

        /// <summary>Click the track above the thumb to page up, below it to page down.</summary>
        internal void PageTowards(int y)
        {
            int page = Math.Max(1, _viewport * 9 / 10);
            Value = y < ThumbRect.Y ? Value - page : Value + page;
        }
    }

    /// <summary>
    /// Owner-drawn drop-down list: dark slate field, light text, chevron, accent border on hover/focus,
    /// and a matching dark item list (no bright-white system combo on the dark card).
    /// </summary>
    private sealed class DarkCombo : ComboBox, IScaled
    {
        private bool _hover;
        public float K { get; set; } = 1f;
        /// <summary>Scene picker: draw the cached procedural icon beside the name in the closed field and every drop-down row.</summary>
        public bool ShowSceneIcons { get; set; }
        private Palette P => s_palette ?? Palette.Current();

        public DarkCombo()
        {
            DropDownStyle = ComboBoxStyle.DropDownList;
            DrawMode = DrawMode.OwnerDrawFixed;
            FlatStyle = FlatStyle.Flat;
            ItemHeight = 22;
            IntegralHeight = false;
            MaxDropDownItems = 10;
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            BackColor = P.Input; ForeColor = P.Text;
            if (P.Dark) { try { SetWindowTheme(Handle, "DarkMode_CFD", null); } catch { } }
        }

        protected override void OnDropDown(EventArgs e)
        {
            base.OnDropDown(e);
            if (!P.Dark) return;
            try
            {
                var info = new ComboBoxInfo { cbSize = Marshal.SizeOf<ComboBoxInfo>() };
                if (GetComboBoxInfo(Handle, ref info) && info.hwndList != IntPtr.Zero)
                {
                    SetWindowTheme(info.hwndList, "DarkMode_Explorer", null);
                    LastComboListTheme = "DarkMode_Explorer";
                }
            }
            catch { }
        }

        protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); _hover = true; Invalidate(); }
        protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); _hover = false; Invalidate(); }
        protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
        protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }
        protected override void OnEnabledChanged(EventArgs e) { base.OnEnabledChanged(e); Invalidate(); }

        protected override void OnDrawItem(DrawItemEventArgs e)
        {
            if (e.Index < 0) return;
            var p = P;
            bool edit = (e.State & DrawItemState.ComboBoxEdit) != 0;
            bool sel = !edit && (e.State & DrawItemState.Selected) != 0;
            using var bg = new SolidBrush(sel ? Color.FromArgb(p.Dark ? 70 : 40, p.Accent) : p.Input);
            if (sel) { using var baseBg = new SolidBrush(p.Input); e.Graphics.FillRectangle(baseBg, e.Bounds); }
            e.Graphics.FillRectangle(bg, e.Bounds);
            int textLeft = (int)(8 * K);
            if (ShowSceneIcons)
            {
                int icon = SceneIconSize(e.Bounds.Height, K);
                int iy = e.Bounds.Y + Math.Max(0, (e.Bounds.Height - icon) / 2);
                SceneIcons.Draw(e.Graphics, SceneIdAt(e.Index), new Rectangle(e.Bounds.X + textLeft, iy, icon, icon));
                textLeft += icon + (int)(6 * K);
            }
            var r = new Rectangle(e.Bounds.X + textLeft, e.Bounds.Y, Math.Max(1, e.Bounds.Right - textLeft - (int)(8 * K)), e.Bounds.Height);
            TextRenderer.DrawText(e.Graphics, GetItemText(Items[e.Index]), Font, r, Enabled ? p.Text : p.Sub,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
        }

        private static int SceneIconSize(int rowHeight, float k)
            => Math.Clamp(Math.Min(rowHeight - Math.Max(2, (int)(4 * k)), (int)Math.Round(18 * k)), 14, 28);

        private static string SceneIdAt(int index)
        {
            var ids = SceneCatalog.AllIds;
            return index >= 0 && index < ids.Length ? ids[index] : SceneCatalog.Diorama;
        }

        private const int WM_PAINT = 0x000F;
        private const int WM_MOUSEWHEEL = 0x020A;
        private const int WM_MOUSEHWHEEL = 0x020E;

        protected override void WndProc(ref Message m)
        {
            // Native COMBOBOX changes SelectedIndex on the wheel even when the list is closed.
            // A vertical wheel scrolls the panel instead. A horizontal wheel is ignored (no
            // selection change, no vertical jump). An open list keeps the default behaviour.
            if ((m.Msg == WM_MOUSEWHEEL || m.Msg == WM_MOUSEHWHEEL) && !DroppedDown)
            {
                if (m.Msg == WM_MOUSEWHEEL)
                {
                    int delta = unchecked((short)((m.WParam.ToInt64() >> 16) & 0xFFFF));
                    if (FindForm() is PortalForm panel)
                        panel.HandleMouseWheel(delta);
                }
                return;
            }
            base.WndProc(ref m);
            if (m.Msg == WM_PAINT) PaintField();
        }

        /// <summary>Repaint the whole closed field (border, background, text, chevron) over the system frame.</summary>
        private void PaintField()
        {
            var p = P;
            using var g = CreateGraphics();
            g.SmoothingMode = SmoothingMode.AntiAlias;
            var rc = ClientRectangle;
            using (var parentBg = new SolidBrush(Parent?.BackColor ?? p.Card)) g.FillRectangle(parentBg, rc);
            using var path = Round(new RectangleF(0.5f, 0.5f, rc.Width - 1.5f, rc.Height - 1.5f), 4);
            using (var fill = new SolidBrush(Enabled ? (_hover && !DroppedDown ? p.Hover : p.Input) : p.Card)) g.FillPath(fill, path);
            using (var pen = new Pen(Focused || DroppedDown ? p.Accent : p.Border)) g.DrawPath(pen, path);
            var text = SelectedIndex >= 0 ? GetItemText(Items[SelectedIndex]) : "";
            float k = K;
            int textLeft = (int)(8 * k);
            if (ShowSceneIcons && SelectedIndex >= 0)
            {
                int icon = SceneIconSize(rc.Height, k);
                int iy = Math.Max(0, (rc.Height - icon) / 2);
                SceneIcons.Draw(g, SceneIdAt(SelectedIndex), new Rectangle(textLeft, iy, icon, icon));
                textLeft += icon + (int)(6 * k);
            }
            TextRenderer.DrawText(g, text, Font, new Rectangle(textLeft, 0, Math.Max(1, rc.Width - textLeft - (int)(26 * k)), rc.Height), Enabled ? p.Text : p.Sub,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
            float cx = rc.Width - 15 * k, cy = rc.Height / 2f;
            using var chev = new Pen(Enabled ? p.Sub : p.Border, 1.6f * k) { StartCap = LineCap.Round, EndCap = LineCap.Round };
            g.DrawLines(chev, new[] { new PointF(cx - 4 * k, cy - 2 * k), new PointF(cx, cy + 2 * k), new PointF(cx + 4 * k, cy - 2 * k) });
        }
    }

    /// <summary>Flat themed check box: rounded 16-px box, accent fill + white tick when checked.</summary>
    /// <summary>
    /// v5.4.3: every button of the panel is drawn here. The system draws a disabled flat button's text in the darkest grey, which
    /// on the dark card is almost invisible ("Phối lại theo cảnh" while nothing was set by hand). Each state has its own colours,
    /// all with a text contrast of at least 4.5 : 1 (WCAG AA) and a border that stays visible.
    /// </summary>
    private sealed class DarkButton : Button
    {
        public const double MinContrast = 4.6;
        private Palette _p = Palette.Current();
        private bool _primary, _danger, _hover, _down;

        public DarkButton()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        }

        public void Configure(Palette p, bool primary, bool danger) { _p = p; _primary = primary; _danger = danger; Invalidate(); }

        /// <summary>Move <paramref name="fg"/> away from <paramref name="bg"/> (lighter on a dark fill, darker on a light one) until the contrast is enough.</summary>
        internal static Color Readable(Color fg, Color bg, double min)
        {
            bool darkBg = bg.GetBrightness() < 0.5f;
            var target = darkBg ? Color.White : Color.Black;
            for (int i = 0; i <= 20 && Contrast(fg, bg) < min; i++)
                fg = Color.FromArgb(fg.R + (target.R - fg.R) / 6, fg.G + (target.G - fg.G) / 6, fg.B + (target.B - fg.B) / 6);
            return Contrast(fg, bg) >= min ? fg : target;
        }

        /// <summary>Darken / lighten <paramref name="fill"/> until <paramref name="text"/> reads on it.</summary>
        private static Color FillFor(Color fill, Color text, double min)
        {
            bool darken = text.GetBrightness() > 0.5f;
            for (int i = 0; i <= 30 && Contrast(text, fill) < min; i++)
                fill = darken ? Color.FromArgb(fill.R * 92 / 100, fill.G * 92 / 100, fill.B * 92 / 100)
                              : Color.FromArgb(fill.R + (255 - fill.R) / 12, fill.G + (255 - fill.G) / 12, fill.B + (255 - fill.B) / 12);
            return fill;
        }

        public (Color Text, Color Fill, Color Border) Colors()
        {
            var p = _p;
            if (!Enabled)
            {
                var fill = p.Card;
                var text = Readable(p.Sub, fill, MinContrast);
                var border = Readable(p.Border, fill, 1.8);
                return (text, fill, border);
            }
            if (_primary)
            {
                var fill = FillFor(p.Accent, Color.White, MinContrast + 0.6);
                if (_down) fill = FillFor(ControlPaint.Dark(p.Accent, 0.05f), Color.White, MinContrast + 0.6);
                else if (_hover) fill = FillFor(p.Accent, Color.White, MinContrast);
                return (Color.White, fill, ControlPaint.Light(fill, 0.45f));
            }
            {
                var fill = _down ? p.Input : _hover ? p.Hover : p.Card;
                var basis = _danger ? p.Danger : p.Text;
                var text = Readable(basis, fill, MinContrast + 0.2);
                var border = _danger ? Readable(p.Danger, fill, 2.5) : Readable(p.Border, fill, 1.8);
                return (text, fill, border);
            }
        }

        protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); _hover = true; Invalidate(); }
        protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); _hover = false; _down = false; Invalidate(); }
        protected override void OnMouseDown(MouseEventArgs e) { base.OnMouseDown(e); _down = true; Invalidate(); }
        protected override void OnMouseUp(MouseEventArgs e) { base.OnMouseUp(e); _down = false; Invalidate(); }
        protected override void OnEnabledChanged(EventArgs e) { base.OnEnabledChanged(e); Invalidate(); }
        protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
        protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }

        protected override void OnPaint(PaintEventArgs e)
        {
            var (text, fill, border) = Colors();
            var g = e.Graphics;
            using (var b = new SolidBrush(fill)) g.FillRectangle(b, ClientRectangle);
            using (var pen = new Pen(border)) g.DrawRectangle(pen, 0, 0, Width - 1, Height - 1);
            if (Focused && ShowFocusCues && Enabled)
                using (var pen = new Pen(Color.FromArgb(150, _p.Accent)) { DashStyle = DashStyle.Dot }) g.DrawRectangle(pen, 2, 2, Width - 5, Height - 5);
            var r = new Rectangle(1 + Padding.Left, 1 + Padding.Top, Width - 2 - Padding.Horizontal, Height - 2 - Padding.Vertical);
            TextRenderer.DrawText(g, Text, Font, r, text,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.EndEllipsis);
        }
    }

    private sealed class DarkCheck : CheckBox, IScaled
    {
        private bool _hover;
        public float K { get; set; } = 1f;
        private Palette P => s_palette ?? Palette.Current();

        public DarkCheck()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor, true);
            Cursor = Cursors.Hand;
            UseMnemonic = true;
        }

        public override Size GetPreferredSize(Size proposedSize)
        {
            var t = TextRenderer.MeasureText(Text.Replace("&&", "&"), Font, Size.Empty, TextFormatFlags.NoPrefix);
            return new Size((int)MathF.Ceiling(24 * K) + t.Width + 2, Math.Max((int)(22 * K), t.Height + 4));
        }

        protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); _hover = true; Invalidate(); }
        protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); _hover = false; Invalidate(); }

        protected override void OnPaint(PaintEventArgs e)
        {
            var p = P;
            var g = e.Graphics;
            using (var bg = new SolidBrush(Parent?.BackColor ?? p.Card)) g.FillRectangle(bg, ClientRectangle);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            float k = K, y = (Height - 16 * k) / 2f;
            using var box = Round(new RectangleF(0.5f, y + 0.5f, 15f * k, 15f * k), 3.5f * k);
            if (Checked)
            {
                using var fill = new SolidBrush(Enabled ? p.Accent : p.Border);
                g.FillPath(fill, box);
                using var tick = new Pen(Color.White, 2f * k) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
                g.DrawLines(tick, new[] { new PointF(4f * k, y + 8.2f * k), new PointF(7f * k, y + 11f * k), new PointF(12f * k, y + 5f * k) });
            }
            else
            {
                using var fill = new SolidBrush(_hover && Enabled ? p.Hover : p.Input);
                using var pen = new Pen(_hover && Enabled ? p.Accent : p.Border);
                g.FillPath(fill, box);
                g.DrawPath(pen, box);
            }
            if (Focused && ShowFocusCues)
            {
                using var fpen = new Pen(Color.FromArgb(140, p.Accent)) { DashStyle = DashStyle.Dot };
                g.DrawRectangle(fpen, 23 * k, 1, Width - 25 * k, Height - 3);
            }
            int tx = (int)MathF.Ceiling(24 * k);
            TextRenderer.DrawText(g, Text, Font, new Rectangle(tx, 0, Width - tx, Height), Enabled ? p.Text : p.Sub,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis);
        }
    }

    private sealed class Pill : Control
    {
        public Color Fill { get; set; } = Color.Teal;
        public Color TextColor { get; set; } = Color.White;
        public Pill()
        {
            SetStyle(ControlStyles.SupportsTransparentBackColor | ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint, true);
            BackColor = Color.Transparent;
            Font = new Font("Segoe UI Semibold", 8.5f);
        }

        public override Size GetPreferredSize(Size proposedSize)
        {
            var s = TextRenderer.MeasureText(Text, Font);
            return new Size(s.Width + Font.Height, s.Height + Font.Height / 4);
        }

        protected override void OnTextChanged(EventArgs e) { base.OnTextChanged(e); Size = GetPreferredSize(Size.Empty); Invalidate(); }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            var r = new RectangleF(0.5f, 0.5f, Width - 1.5f, Height - 1.5f);
            using var path = new GraphicsPath();
            float d = r.Height;
            path.AddArc(r.X, r.Y, d, d, 90, 180);
            path.AddArc(r.Right - d, r.Y, d, d, 270, 180);
            path.CloseFigure();
            using var br = new SolidBrush(Fill);
            e.Graphics.FillPath(br, path);
            TextRenderer.DrawText(e.Graphics, Text, Font, ClientRectangle, TextColor, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
        }
    }


    /// <summary>Collapsible section: a clickable header (chevron + title) that shows or hides its content.</summary>
    private sealed class Expander : FlowLayoutPanel
    {
        private readonly Control _content;
        private readonly ExpanderHeader _header;
        public Expander(Palette p, string title, Control content, bool expanded)
        {
            FlowDirection = FlowDirection.TopDown; WrapContents = false; AutoSize = true; AutoSizeMode = AutoSizeMode.GrowAndShrink;
            BackColor = p.Back; Margin = Padding.Empty;
            _content = content;
            _header = new ExpanderHeader(p, title) { Width = CardWidth, Height = 34, Margin = new Padding(0, 0, 0, 6) };
            _header.Click += (_, _) => Expanded = !Expanded;
            Controls.Add(_header);
            Controls.Add(_content);
            Expanded = expanded;
        }

        private bool _expanded;
        public event Action? Toggled;
        public bool Expanded
        {
            get => _expanded;
            set
            {
                bool changed = _expanded != value;
                _expanded = value; _content.Visible = value; _header.Open = value; _header.Margin = new Padding(0, 0, 0, value ? (int)MathF.Round(6 * _header.K) : 0);
                // Keep focus on the header so hiding the body cannot jump it to the first control at the top.
                if (changed && _header.IsHandleCreated && _header.CanFocus) _header.Focus();
                if (changed) Toggled?.Invoke();
            }
        }
    }

    private sealed class ExpanderHeader : Control, IScaled
    {
        private readonly Palette _p;
        public float K { get; set; } = 1f;
        private bool _hover;
        public bool Open { get; set; }
        public ExpanderHeader(Palette p, string title)
        {
            _p = p; Text = title; Cursor = Cursors.Hand; DoubleBuffered = true; Font = new Font("Segoe UI Semibold", 10.5f);
            SetStyle(ControlStyles.ResizeRedraw | ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
            TabStop = true;
        }
        protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); _hover = true; Invalidate(); }
        protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); _hover = false; Invalidate(); }
        protected override void OnKeyDown(KeyEventArgs e) { if (e.KeyCode is Keys.Space or Keys.Enter) { OnClick(EventArgs.Empty); e.Handled = true; } base.OnKeyDown(e); }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var bg = new SolidBrush(_p.Back)) g.FillRectangle(bg, ClientRectangle);
            float k = K;
            using var path = Round(new RectangleF(0.5f, 0.5f, Width - 1.5f, Height - 1.5f), 8 * k);
            using (var fill = new SolidBrush(_hover ? _p.Hover : _p.Card)) g.FillPath(fill, path);
            using (var pen = new Pen(Focused ? _p.Accent : _p.Border)) g.DrawPath(pen, path);
            // chevron: ▸ closed, ▾ open
            float cx = 18 * k, cy = Height / 2f;
            using var chev = new Pen(_p.Accent, 1.8f * k) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
            if (Open) g.DrawLines(chev, new[] { new PointF(cx - 4 * k, cy - 2 * k), new PointF(cx, cy + 2 * k), new PointF(cx + 4 * k, cy - 2 * k) });
            else g.DrawLines(chev, new[] { new PointF(cx - 2 * k, cy - 4 * k), new PointF(cx + 2 * k, cy), new PointF(cx - 2 * k, cy + 4 * k) });
            int tx = (int)(34 * k);
            TextRenderer.DrawText(g, Text, Font, new Rectangle(tx, 0, Width - tx - (int)(6 * k), Height), _p.Accent,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis);
        }
    }

    /// <summary>Flat themed slider (0..100): grey track, accent fill, round thumb. Mouse and arrow keys.</summary>
    internal sealed class DarkSlider : Control, IScaled
    {
        public float K { get; set; } = 1f;
        private int _value;
        private bool _drag;
        public int Minimum => 0;
        public int Maximum => 100;
        public event EventHandler? ValueChanged;
        private Palette P => s_palette ?? Palette.Current();

        public DarkSlider()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            Height = 24; TabStop = true; Cursor = Cursors.Hand;
        }

        public int Value
        {
            get => _value;
            set
            {
                int v = Math.Clamp(value, 0, 100);
                if (v == _value) return;
                _value = v; Invalidate();
                ValueChanged?.Invoke(this, EventArgs.Empty);
            }
        }

        private int FromX(int x) => (int)Math.Round(Math.Clamp((x - 9f * K) / Math.Max(1f, Width - 18f * K), 0f, 1f) * 100f);
        protected override void OnMouseDown(MouseEventArgs e) { base.OnMouseDown(e); _drag = true; Focus(); Value = FromX(e.X); }
        protected override void OnMouseMove(MouseEventArgs e) { base.OnMouseMove(e); if (_drag) Value = FromX(e.X); }
        protected override void OnMouseUp(MouseEventArgs e) { base.OnMouseUp(e); _drag = false; }
        protected override bool IsInputKey(Keys k) => k is Keys.Left or Keys.Right or Keys.Up or Keys.Down or Keys.Home or Keys.End || base.IsInputKey(k);
        protected override void OnKeyDown(KeyEventArgs e)
        {
            switch (e.KeyCode)
            {
                case Keys.Left or Keys.Down: Value -= 5; break;
                case Keys.Right or Keys.Up: Value += 5; break;
                case Keys.Home: Value = 0; break;
                case Keys.End: Value = 100; break;
            }
            base.OnKeyDown(e);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            var p = P; var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var bg = new SolidBrush(Parent?.BackColor ?? p.Card)) g.FillRectangle(bg, ClientRectangle);
            float k = K, cy = Height / 2f, x0 = 9 * k, x1 = Width - 9 * k, xv = x0 + (x1 - x0) * _value / 100f;
            using var track = new Pen(p.Border, 4f * k) { StartCap = LineCap.Round, EndCap = LineCap.Round };
            g.DrawLine(track, x0, cy, x1, cy);
            if (_value > 0)
            {
                using var fill = new Pen(Enabled ? p.Accent : p.Border, 4f * k) { StartCap = LineCap.Round, EndCap = LineCap.Round };
                g.DrawLine(fill, x0, cy, xv, cy);
            }
            using var thumb = new SolidBrush(Enabled ? (Focused ? ControlPaint.Light(p.Accent, 0.2f) : Color.White) : p.Border);
            using var rim = new Pen(p.Accent, 1.4f * k);
            g.FillEllipse(thumb, xv - 7 * k, cy - 7 * k, 14 * k, 14 * k);
            g.DrawEllipse(rim, xv - 7 * k, cy - 7 * k, 14 * k, 14 * k);
        }
    }
    #endregion
}
