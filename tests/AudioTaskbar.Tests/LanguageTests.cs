using System.Reflection;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace AudioTaskbar.Tests;

/// <summary>
/// v5.5 interface languages (Tiếng Việt, English, 日本語, 中文简体): config persistence, a translation for every key in all four
/// languages, and the control panel switching language while open. The layout (no clipping at any scale) is covered per
/// language in <see cref="PortalTextFitTests"/> (PortalLanguageFitTests.cs).
/// </summary>
[Collection("Statics")]
public class LanguageTests
{
    private static void Sta(Action a)
    {
        Exception? err = null;
        var t = new Thread(() => { try { a(); } catch (Exception e) { err = e; } });
        t.SetApartmentState(ApartmentState.STA); t.Start(); t.Join();
        if (err is not null) throw new Exception("STA test failed: " + err, err);
    }

    public static IEnumerable<object[]> AllLanguages() => Lang.Ids.Select(l => new object[] { l });
    public static IEnumerable<object[]> OtherLanguages() => Lang.Ids.Where(l => l != Lang.Vi).Select(l => new object[] { l });

    /// <summary>Letters only Vietnamese uses (never right in an English, Japanese or Chinese string).</summary>
    private static readonly Regex VietLetters = new("[àáảãạăằắẳẵặâầấẩẫậèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵđ]", RegexOptions.IgnoreCase);
    private static readonly Regex Kana = new("[\u3040-\u30FF]");
    private static readonly Regex Han = new("[\u4E00-\u9FFF]");
    private static readonly Regex Placeholder = new(@"\{\d+\}");

    // ---------------- config ----------------

    [Fact]
    public void A_new_config_is_Vietnamese()
    {
        Assert.Equal(Lang.Vi, new AppConfig().Language);
        var c = new AppConfig(); c.Normalize();
        Assert.Equal(Lang.Vi, c.Language);
    }

    [Theory]
    [InlineData("{}", "vi")]
    [InlineData("{\"configVersion\": 56, \"hotkey\": \"F8\", \"season\": \"summer\"}", "vi")]   // a v5.4.3 file: no language key
    [InlineData("{\"language\": \"en\"}", "en")]
    [InlineData("{\"language\": \"ja\"}", "ja")]
    [InlineData("{\"language\": \"zh-Hans\"}", "zh-Hans")]
    [InlineData("{\"language\": \"EN-us\"}", "en")]
    [InlineData("{\"language\": \"ja-JP\"}", "ja")]
    [InlineData("{\"language\": \"zh-CN\"}", "zh-Hans")]
    [InlineData("{\"language\": \"zh_hans\"}", "zh-Hans")]
    [InlineData("{\"language\": \"klingon\"}", "vi")]
    [InlineData("{\"language\": \"\"}", "vi")]
    [InlineData("{\"language\": null}", "vi")]
    public void A_config_file_loads_its_language_and_anything_else_is_Vietnamese(string json, string expected)
    {
        using var d = new TempDir();
        var p = d.File("config.json");
        File.WriteAllText(p, json);
        var cfg = ConfigStore.Load(p);
        Assert.Null(ConfigStore.LastLoadError);
        Assert.Equal(expected, cfg.Language);
    }

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void The_language_is_saved_as_the_language_key_and_survives_a_round_trip(string lang)
    {
        using var d = new TempDir();
        var p = d.File("config.json");
        var cfg = new AppConfig { Language = lang, Hotkey = "F9" };
        cfg.Normalize();
        ConfigStore.Save(p, cfg);
        using (var doc = JsonDocument.Parse(File.ReadAllText(p), new JsonDocumentOptions { CommentHandling = JsonCommentHandling.Skip, AllowTrailingCommas = true }))
            Assert.Equal(lang, doc.RootElement.GetProperty("language").GetString());
        var back = ConfigStore.Load(p);
        Assert.Null(ConfigStore.LastLoadError);
        Assert.Equal(lang, back.Language);
        Assert.Equal("F9", back.Hotkey);
    }

    [Fact]
    public void Normalize_is_idempotent_and_canonical()
    {
        foreach (var raw in new[] { "vi", "VI", "en", "English", "ja", "JP", "zh", "zh-hans", "ZH-CN", "x" })
        {
            var c = new AppConfig { Language = raw };
            c.Normalize();
            var once = c.Language;
            c.Normalize();
            Assert.Equal(once, c.Language);
            Assert.Contains(once, Lang.Ids);
        }
    }

    [Fact]
    public void The_scoped_language_never_leaks_to_the_rest_of_the_process()
    {
        string before = Lang.Current;
        using (Lang.Use(Lang.Ja))
        {
            Assert.Equal(Lang.Ja, Lang.Current);
            Assert.True(Lang.Set(Lang.En));           // inside a scope Set only moves the scope
            Assert.Equal(Lang.En, Lang.Current);
            string seen = "";
            var t = new Thread(() => seen = Lang.Current); t.Start(); t.Join();
            Assert.Equal(Lang.En, seen);               // flows into threads the test starts (the STA panel tests)
        }
        Assert.Equal(before, Lang.Current);
    }

    // ---------------- string table ----------------

    [Fact]
    public void Every_key_has_a_non_empty_translation_in_all_four_languages()
    {
        var bad = new List<string>();
        foreach (var k in S.Keys)
        {
            var row = S.Translations(k);
            if (row.Count != 4) { bad.Add($"{k}: {row.Count} columns"); continue; }
            for (int i = 0; i < 4; i++)
                if (string.IsNullOrWhiteSpace(row[i])) bad.Add($"{k}: empty {Lang.Ids[i]}");
        }
        Assert.True(bad.Count == 0, string.Join("\n", bad));
        Assert.True(S.Keys.Count >= 150, "keys: " + S.Keys.Count);
    }

    [Fact]
    public void Every_translation_has_the_same_placeholders_as_the_Vietnamese()
    {
        var bad = new List<string>();
        foreach (var k in S.Keys)
        {
            var row = S.Translations(k);
            var vi = Placeholder.Matches(row[0]).Select(m => m.Value).OrderBy(x => x).ToArray();
            for (int i = 1; i < 4; i++)
            {
                var other = Placeholder.Matches(row[i]).Select(m => m.Value).OrderBy(x => x).ToArray();
                if (!vi.SequenceEqual(other)) bad.Add($"{k} [{Lang.Ids[i]}]: {string.Join(",", other)} vs vi {string.Join(",", vi)}");
            }
        }
        Assert.True(bad.Count == 0, string.Join("\n", bad));
    }

    [Fact]
    public void Translations_are_really_in_their_language()
    {
        var bad = new List<string>();
        foreach (var k in S.Keys)
        {
            var row = S.Translations(k);
            for (int i = 1; i < 4; i++)
                if (VietLetters.IsMatch(row[i])) bad.Add($"{k} [{Lang.Ids[i]}] has Vietnamese letters: {row[i]}");
            if (Kana.IsMatch(row[1]) || Han.IsMatch(row[1])) bad.Add($"{k} [en] has CJK: {row[1]}");
            if (!Kana.IsMatch(row[2]) && !Han.IsMatch(row[2]) && Regex.IsMatch(row[2], "[A-Za-z]{2,}") && !row[2].StartsWith("{0}")) bad.Add($"{k} [ja] has no Japanese: {row[2]}");
            if (!Han.IsMatch(row[3]) && Regex.IsMatch(row[3], "[A-Za-z]{2,}") && !row[3].StartsWith("{0}")) bad.Add($"{k} [zh] has no Chinese: {row[3]}");
            if (Kana.IsMatch(row[3])) bad.Add($"{k} [zh] has Japanese kana: {row[3]}");
            if (row[1] == row[0] && Regex.IsMatch(row[0], "[a-z]{3,}")) bad.Add($"{k} [en] is the Vietnamese text: {row[1]}");
        }
        Assert.True(bad.Count == 0, string.Join("\n", bad));
    }

    private static readonly HashSet<string> ByIdMembers = new() { "Key", "KeyIn", "Season", "Weather", "Time", "Region", "Scene", "Sound", "Condition", "Translations", "TrayContrastOption" };

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void Every_string_member_resolves_to_its_own_translation(string lang)
    {
        using var _ = Lang.Use(lang);
        int col = Lang.Index(lang);
        var bad = new List<string>();
        int members = 0;
        foreach (var p in typeof(S).GetProperties(BindingFlags.Public | BindingFlags.Static).Where(p => p.PropertyType == typeof(string)))
        {
            members++;
            if (!S.Keys.Contains(p.Name)) { bad.Add($"property {p.Name} has no row"); continue; }
            var v = (string)p.GetValue(null)!;
            if (v != S.Translations(p.Name)[col]) bad.Add($"{p.Name} = '{v}', table says '{S.Translations(p.Name)[col]}'");
        }
        foreach (var m in typeof(S).GetMethods(BindingFlags.Public | BindingFlags.Static).Where(m => m.ReturnType == typeof(string) && !m.IsSpecialName && !ByIdMembers.Contains(m.Name)))
        {
            members++;
            if (!S.Keys.Contains(m.Name)) { bad.Add($"method {m.Name} has no row"); continue; }
            var args = m.GetParameters().Select((_, i) => (object)$"⟨arg{i}⟩").ToArray();
            var v = (string)m.Invoke(null, args)!;
            foreach (string a in args) if (!v.Contains(a)) bad.Add($"{m.Name} [{lang}] drops {a}: {v}");
        }
        // and nothing in the table is unreachable: every plain key is a member, every dotted key belongs to a list below
        foreach (var k in S.Keys.Where(k => !k.Contains('.')))
            if (typeof(S).GetMember(k, BindingFlags.Public | BindingFlags.Static).Length == 0) bad.Add($"row {k} has no member");
        Assert.True(bad.Count == 0, string.Join("\n", bad));
        Assert.True(members >= 100, "members: " + members);
    }

    /// <summary>Every id the app looks up by name, from the catalogs themselves (a new region / sound / weather fails here).</summary>
    private static IEnumerable<string> DynamicKeys()
    {
        foreach (var id in TrayMenuModel.SeasonIds) yield return "Season." + id;
        foreach (var id in TrayMenuModel.WeatherIds) yield return "Weather." + id;
        foreach (var id in TrayMenuModel.TimeIds) yield return "Time." + id;
        foreach (var id in TrayContrast.Ids) yield return "TrayContrast." + id;
        yield return "Region.auto";
        yield return "Region.default.pick";
        foreach (var r in RegionCatalog.All) yield return "Region." + r.Id;
        foreach (var id in SceneCatalog.AllIds) yield return "Scene." + id;
        foreach (var id in SoundEffects.Ids) yield return "Sound." + id;
        for (int code = 0; code < 100; code++)
        {
            yield return "Wx." + WeatherCodes.ConditionKey(code, true);
            yield return "Wx." + WeatherCodes.ConditionKey(code, false);
        }
        yield return "Wx.unknown";
    }

    [Fact]
    public void Every_list_entry_region_sound_and_weather_condition_has_a_row()
    {
        var keys = DynamicKeys().Distinct().ToList();
        var missing = keys.Where(k => !S.Keys.Contains(k)).ToList();
        Assert.True(missing.Count == 0, "missing: " + string.Join(", ", missing));
        // and the table has no dotted row that nothing uses
        var unused = S.Keys.Where(k => k.Contains('.') && !keys.Contains(k)).ToList();
        Assert.True(unused.Count == 0, "unused: " + string.Join(", ", unused));
    }

    [Fact]
    public void The_Vietnamese_column_matches_the_catalogs_Vietnamese_names()
    {
        foreach (var r in RegionCatalog.All) Assert.Equal(r.NameVi, S.KeyIn(Lang.Vi, "Region." + r.Id));
        foreach (var (id, nameVi) in SoundEffects.All) Assert.Equal(nameVi, S.KeyIn(Lang.Vi, "Sound." + id));
        Assert.Equal("Nắng", WeatherCodes.DescribeVi(0, true));
        Assert.Equal("Dông", WeatherCodes.DescribeVi(95, true));
        using var _ = Lang.Use(Lang.En);
        Assert.Equal("Nắng", WeatherCodes.DescribeVi(0, true));     // Vietnamese whatever the interface language
        Assert.Equal("Sunny", WeatherCodes.Describe(0, true));
    }

    [Theory]
    [MemberData(nameof(OtherLanguages))]
    public void Tray_menu_lists_and_summaries_follow_the_language(string lang)
    {
        using var _ = Lang.Use(lang);
        var texts = TrayMenuModel.TopLevel(storeUpdates: false).Where(e => e.Id != TrayMenuModel.Sep).Select(e => e.Text)
            .Concat(TrayMenuModel.Seasons.Select(s => s.Label))
            .Concat(TrayMenuModel.Weathers.Select(w => w.Label))
            .Concat(TrayMenuModel.Times.Select(t => t.Label))
            .Concat(RegionCatalog.PickList().Select(r => r.Label))
            .Concat(SoundEffects.Ids.Select(SoundEffects.Name))
            .Append(TrayMenuModel.IconPaddingText).Append(TrayMenuModel.UpdateText)
            .ToList();
        var w = new WeatherSnapshot { Ok = true, LocationName = "Tokyo", TemperatureC = 12, WeatherCode = 61, IsDay = true };
        var cfg = new AppConfig { Season = "cycle", WeatherPreview = "random", Language = lang }; cfg.Normalize();
        var info = PortalInfo.Build(w, cfg, RegionCatalog.Get("tokyo"));
        texts.Add(info.Line1); texts.Add(info.Line2);
        texts.Add(PortalInfo.Build(null, cfg, RegionCatalog.Default).Line1);
        texts.Add(SceneClock.CycleLabel(30)); texts.Add(SceneClock.CycleLabel(0.5f));
        var bad = texts.Where(t => string.IsNullOrWhiteSpace(t) || VietLetters.IsMatch(t)).Select(t => "'" + t + "'").ToList();
        Assert.True(bad.Count == 0, string.Join("\n", bad));
        Assert.Equal(S.KeyIn(lang, "TrayOpen"), TrayMenuModel.TopLevel(false)[0].Text);
    }

    /// <summary>The source files that build the interface may not carry Vietnamese text of their own any more.</summary>
    [Fact]
    public void Interface_code_has_no_hard_coded_Vietnamese_text_left()
    {
        var root = TestPaths.RepoRoot();
        var files = new[] { "PortalForm.cs", "TrayApp.cs", "TrayMenuModel.cs", "PortalHost.cs", "AutoUpdater.cs", "StoreEdition.cs", "Program.cs", "PortalPreview.cs", "WeatherService.cs" };
        var literal = new Regex("\"(?:[^\"\\\\]|\\\\.)*\"");
        var bad = new List<string>();
        foreach (var f in files)
        {
            var lines = File.ReadAllLines(Path.Combine(root, "src", f));
            for (int i = 0; i < lines.Length; i++)
            {
                var code = lines[i];
                int cmt = code.IndexOf("//", StringComparison.Ordinal);
                if (code.TrimStart().StartsWith("//")) continue;
                if (code.Contains("Log(")) continue;                    // the log stays in one language for support
                if (code.Contains("TallSample")) continue;              // a measuring sample, never shown
                foreach (Match m in literal.Matches(cmt >= 0 ? code[..cmt] : code))
                    if (VietLetters.IsMatch(m.Value)) bad.Add($"{f}:{i + 1}: {m.Value}");
            }
        }
        Assert.True(bad.Count == 0, string.Join("\n", bad));
    }

    // ---------------- control panel ----------------

    private static void WithPanel(AppConfig cfg, Action<PortalForm, FakePortalHost> body) => Sta(() =>
    {
        var host = new FakePortalHost(cfg);
        using var f = new PortalForm(host) { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000), ShowInTaskbar = false };
        f.Show();
        f.SettingsExpanded = true; f.SoundExpanded = true;
        f.FitTo(new Rectangle(-32000, -32000, 6000, 8000), reposition: false);
        for (int i = 0; i < 3; i++) Application.DoEvents();
        try { body(f, host); }
        finally { f.ForceClose(); }
    });

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void The_panel_opens_in_the_configured_language_with_the_choice_in_the_system_card(string lang)
    {
        using var _ = Lang.Use(Lang.Vi);
        WithPanel(new AppConfig { Language = lang }, (f, host) =>
        {
            Assert.Equal(lang, f.ShownLanguage);
            Assert.Equal(lang, Lang.Current);
            Assert.Equal(Lang.Index(lang), f.LanguageBox.SelectedIndex);
            Assert.Equal(Lang.All.Select(l => l.Native), f.LanguageBox.Items.Cast<string>());
            Assert.Equal(S.KeyIn(lang, "SystemTitle"), f.CardTitleOf(f.LanguageBox));
            Assert.Equal(S.KeyIn(lang, "ButtonSave"), f.SaveButton.Text);
            Assert.Equal(S.KeyIn(lang, "SettingsTitle"), PortalForm.SettingsTitle);
            if (lang == Lang.Vi) return;
            // the fake host's own status text ("Đang chạy") is test data, not a panel string
            var vietnamese = f.AllControls().Where(c => c != f.LanguageBox && c.Text.Length > 0 && !c.Text.Contains(host.StatusText) && VietLetters.IsMatch(c.Text)).Select(c => c.GetType().Name + " '" + c.Text + "'").ToList();
            Assert.True(vietnamese.Count == 0, "still Vietnamese: " + string.Join(", ", vietnamese));
            foreach (var cb in new[] { f.RegionBox, f.WeatherBox, f.SeasonBox, f.TimeBox })
                Assert.DoesNotContain(cb.Items.Cast<string>(), s => VietLetters.IsMatch(s));
        });
    }

    [Fact]
    public void Picking_a_language_retranslates_the_open_panel_and_keeps_every_selection()
    {
        using var _ = Lang.Use(Lang.Vi);
        WithPanel(new AppConfig { WeatherPreview = "rain", Season = "autumn", RegionMode = "tokyo", TimeMode = "night" }, (f, host) =>
        {
            int w = f.WeatherBox.SelectedIndex, s = f.SeasonBox.SelectedIndex, r = f.RegionBox.SelectedIndex, t = f.TimeBox.SelectedIndex;
            Assert.Equal("Mưa rào", f.WeatherBox.Text);
            bool settings = f.SettingsExpanded, sound = f.SoundExpanded;

            f.LanguageBox.SelectedIndex = Lang.Index(Lang.En);
            for (int i = 0; i < 3; i++) Application.DoEvents();

            Assert.Equal(Lang.En, host.Config.Language);
            Assert.Equal(Lang.En, f.ShownLanguage);
            Assert.Equal("Save settings", f.SaveButton.Text);
            Assert.Equal("Rain showers", f.WeatherBox.Text);
            Assert.Equal("Autumn", f.SeasonBox.Text);
            Assert.Equal("Tokyo / Japan", f.RegionBox.Text);
            Assert.Equal((w, s, r, t), (f.WeatherBox.SelectedIndex, f.SeasonBox.SelectedIndex, f.RegionBox.SelectedIndex, f.TimeBox.SelectedIndex));
            Assert.Equal((settings, sound), (f.SettingsExpanded, f.SoundExpanded));
            Assert.Equal("rain", host.Config.WeatherPreview);            // nothing else changed
            Assert.True(host.HasUnsavedChanges);                         // a language pick is an edit like any other: Lưu cấu hình keeps it
            Assert.Contains(f.AllTexts(), x => x == "● Unsaved");
        });
    }

    [Fact]
    public void A_saved_language_is_kept_and_discarding_goes_back_to_it()
    {
        using var _ = Lang.Use(Lang.Vi);
        WithPanel(new AppConfig(), (f, host) =>
        {
            f.LanguageBox.SelectedIndex = Lang.Index(Lang.Ja);
            for (int i = 0; i < 3; i++) Application.DoEvents();
            typeof(Control).GetMethod("OnClick", BindingFlags.Instance | BindingFlags.NonPublic)!.Invoke(f.SaveButton, new object[] { EventArgs.Empty });
            Assert.Equal(1, host.Saves);
            Assert.False(host.HasUnsavedChanges);
            Assert.Contains(S.KeyIn(Lang.Ja, "Saved"), f.AllTexts());

            f.LanguageBox.SelectedIndex = Lang.Index(Lang.Zh);
            for (int i = 0; i < 3; i++) Application.DoEvents();
            Assert.Equal(Lang.Zh, f.ShownLanguage);
            Assert.Equal("保存设置", f.SaveButton.Text);

            host.DiscardChanges();                                       // "Không" in the unsaved prompt
            for (int i = 0; i < 3; i++) Application.DoEvents();
            Assert.Equal(Lang.Ja, host.Config.Language);
            Assert.Equal(Lang.Ja, f.ShownLanguage);
            Assert.Equal("設定を保存", f.SaveButton.Text);
            Assert.Equal(Lang.Index(Lang.Ja), f.LanguageBox.SelectedIndex);
        });
    }

    [Theory]
    [InlineData("ja", 1f)]
    [InlineData("ja", 1.5f)]
    [InlineData("en", 1.25f)]
    [InlineData("zh-Hans", 2f)]
    public void A_live_switch_lays_out_exactly_like_a_panel_opened_in_that_language(string lang, float scale)
    {
        using var _ = Lang.Use(Lang.Vi);
        (int Card, int Col, Size Win) fresh = default, live = default;
        using (Lang.Use(lang))
            WithPanel(new AppConfig { Language = lang }, (f, _) =>
            {
                f.ApplyScale(scale);
                f.FitTo(new Rectangle(-32000, -32000, 6000, 8000), reposition: false);
                fresh = (f.CardWidthPx, f.LabelColumnPx, f.Size);
            });
        WithPanel(new AppConfig(), (f, _) =>
        {
            f.ApplyScale(scale);
            f.LanguageBox.SelectedIndex = Lang.Index(lang);
            for (int i = 0; i < 3; i++) Application.DoEvents();
            f.FitTo(new Rectangle(-32000, -32000, 6000, 8000), reposition: false);
            live = (f.CardWidthPx, f.LabelColumnPx, f.Size);
        });
        Assert.Equal(fresh, live);
    }

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void Japanese_and_Chinese_use_a_CJK_UI_font_and_the_others_keep_Segoe_UI(string lang)
    {
        using var _ = Lang.Use(Lang.Vi);
        WithPanel(new AppConfig { Language = lang }, (f, _) =>
        {
            string body = f.RegionBox.Font.Name, title = f.SaveButton.Font.Name;
            Assert.Equal(UiFonts.For("Segoe UI", FontStyle.Regular, lang).Family, body);
            Assert.Equal(UiFonts.For("Segoe UI Semibold", FontStyle.Regular, lang).Family, title);
            if (lang is Lang.Vi or Lang.En) Assert.Equal("Segoe UI", body);
            if (lang == Lang.Ja && UiFonts.Installed("Yu Gothic UI")) Assert.Equal("Yu Gothic UI", body);
            if (lang == Lang.Zh && UiFonts.Installed("Microsoft YaHei UI")) Assert.Equal("Microsoft YaHei UI", body);
        });
    }

    [Fact]
    public void Without_any_CJK_font_the_panel_falls_back_to_Segoe_UI()
    {
        Assert.Equal(("Segoe UI", FontStyle.Regular), UiFonts.For("Segoe UI", FontStyle.Regular, Lang.Vi));
        Assert.Equal(("Segoe UI Semibold", FontStyle.Regular), UiFonts.For("Segoe UI Semibold", FontStyle.Regular, Lang.En));
        Assert.Equal(("Consolas", FontStyle.Regular), UiFonts.For("Consolas", FontStyle.Regular, Lang.Ja));   // only Segoe UI is swapped
        var (fam, _) = UiFonts.For("Segoe UI", FontStyle.Regular, Lang.Zh);
        Assert.True(fam == "Segoe UI" || UiFonts.Installed(fam), fam);
    }
}
