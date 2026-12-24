using System.Reflection;
using System.Xml.Linq;

namespace AudioTaskbar.Tests;

/// <summary>
/// v5.5 rename: the user-visible name is Halcyon Taskbar in every language, while upgrade identities
/// (MSIX Name, uninstall key, mutex, AppData folder, portable/setup asset names) stay AudioTaskbar.
/// The GitHub Releases repo is now Hieunguyen00000/HalcyonTaskbar; a saved AudioTaskbar slug is migrated.
/// </summary>
[Collection("Statics")]
public class DisplayNameTests
{
    private static void Sta(Action a)
    {
        Exception? err = null;
        var t = new Thread(() => { try { a(); } catch (Exception e) { err = e; } });
        t.SetApartmentState(ApartmentState.STA); t.Start(); t.Join();
        if (err is not null) throw new Exception("STA test failed: " + err, err);
    }

    public static IEnumerable<object[]> AllLanguages() => Lang.Ids.Select(l => new object[] { l });

    [Fact]
    public void The_product_name_is_Halcyon_Taskbar()
        => Assert.Equal("Halcyon Taskbar", S.AppName);

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void Every_language_uses_Halcyon_Taskbar_as_the_displayed_name(string lang)
    {
        using var _ = Lang.Use(lang);
        Assert.Equal("Halcyon Taskbar", S.AppName);
        Assert.Contains(S.AppName, S.BalloonUpdated("9.9.9"), StringComparison.Ordinal);
        Assert.Contains(S.AppName, S.BalloonNewVersion("9.9.9"), StringComparison.Ordinal);
        Assert.Contains(S.AppName, S.CrashMessage("x"), StringComparison.Ordinal);
        Assert.Contains(S.AppName, S.StoreStartupDisabled, StringComparison.Ordinal);
        Assert.Contains("%LOCALAPPDATA%\\AudioTaskbar\\app.log", S.CrashMessage("x"), StringComparison.Ordinal);
        Assert.DoesNotContain("Audio Taskbar", S.BalloonUpdated("1"), StringComparison.Ordinal);
        Assert.DoesNotContain("Audio Taskbar", S.BalloonNewVersion("1"), StringComparison.Ordinal);
        Assert.DoesNotContain("Audio Taskbar", S.CrashMessage("x"), StringComparison.Ordinal);
        Assert.DoesNotContain("Audio Taskbar", S.StoreStartupDisabled, StringComparison.Ordinal);
    }

    [Fact]
    public void No_translation_still_says_Audio_Taskbar()
    {
        var bad = S.Keys
            .SelectMany(k => S.Translations(k).Select((text, i) => (k, Lang.Ids[i], text)))
            .Where(x => x.text.Contains("Audio Taskbar", StringComparison.Ordinal))
            .Select(x => $"{x.k} [{x.Item2}]: {x.text}")
            .ToList();
        Assert.True(bad.Count == 0, string.Join("\n", bad));
    }

    [Theory]
    [MemberData(nameof(AllLanguages))]
    public void The_control_panel_title_is_Halcyon_Taskbar_in_every_language(string lang)
    {
        using var scope = Lang.Use(lang);
        Sta(() =>
        {
            var host = new FakePortalHost(new AppConfig { Language = lang });
            using var f = new PortalForm(host)
            {
                StartPosition = FormStartPosition.Manual,
                Location = new Point(-32000, -32000),
                ShowInTaskbar = false
            };
            f.Show();
            for (int i = 0; i < 3; i++) Application.DoEvents();
            try
            {
                Assert.Equal("Halcyon Taskbar", f.Text);
                var titles = f.AllControls().OfType<Label>()
                    .Where(c => c.Text == "Halcyon Taskbar")
                    .ToList();
                Assert.True(titles.Count >= 1, "expected a header label named Halcyon Taskbar; labels: "
                    + string.Join(" | ", f.AllControls().OfType<Label>().Select(c => c.Text).Where(s => s.Length > 0).Take(12)));
                Assert.DoesNotContain(f.AllControls().OfType<Label>(), c => c.Text.Contains("Audio Taskbar"));
            }
            finally { f.ForceClose(); }
        });
    }

    [Fact]
    public void Upgrade_identities_are_unchanged()
    {
        Assert.Equal(@"Local\Hieunv1.AudioTaskbar.Singleton", Program.MutexName);
        Assert.Equal(@"Local\AudioTaskbar.Cmd.ShowPortal", Program.ShowPortalEventName);
        Assert.Equal("AudioTaskbar", AutoStart.ValueName);
        Assert.Equal(@"Software\Microsoft\Windows\CurrentVersion\Run", AutoStart.RunKey);
        Assert.Equal("Halcyon Taskbar.lnk", AutoStart.StartupShortcutName);
        Assert.Equal("Audio Taskbar.lnk", AutoStart.LegacyStartupShortcutName);

        var configPath = ConfigStore.LocalConfigPath();
        Assert.EndsWith(Path.Combine("AudioTaskbar", "config.json"), configPath, StringComparison.OrdinalIgnoreCase);
        Assert.Contains(Path.DirectorySeparatorChar + "AudioTaskbar" + Path.DirectorySeparatorChar, configPath, StringComparison.OrdinalIgnoreCase);

        var src = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "Config.cs"));
        Assert.Contains("OfficialUpdateRepo = \"Hieunguyen00000/HalcyonTaskbar\"", src);
        Assert.Contains("LegacyUpdateRepo = \"Hieunguyen00000/AudioTaskbar\"", src);
        Assert.Contains("UpdateRepo { get; set; } = OfficialUpdateRepo", src);

        Assert.Equal("AudioTaskbar.exe", AutoUpdater.PortableAssetName);
        Assert.Equal("latest.json", AutoUpdater.ManifestAssetName);
        Assert.Equal("SHA256SUMS.txt", AutoUpdater.ChecksumAssetName);
        Assert.False(new UpdateInfo { SetupName = "AudioTaskbar-Setup-5.5.1.exe" }.IsPortable);
        Assert.True(new UpdateInfo { SetupName = "AudioTaskbar.exe" }.IsPortable);
        // v5.4.3 clients use the same prefix check; a renamed Setup asset would look portable to them.
        Assert.True(new UpdateInfo { SetupName = "Halcyon-Setup-5.5.1.exe" }.IsPortable);

        var assets = new[]
        {
            ("AudioTaskbar.exe", "https://example/AudioTaskbar.exe"),
            ("AudioTaskbar-Setup-5.5.1.exe", "https://example/AudioTaskbar-Setup-5.5.1.exe"),
            ("Halcyon-Setup-5.5.1.exe", "https://example/Halcyon-Setup-5.5.1.exe"),
        };
        var picked = AutoUpdater.PickAsset(assets, new SemVer(5, 5, 1, ""));
        Assert.Equal("AudioTaskbar.exe", picked!.Value.Name);

        var setupOnly = AutoUpdater.PickAsset(
            new[] { ("Halcyon-Setup-5.5.1.exe", "https://example/h.exe"), ("AudioTaskbar-Setup-5.5.1.exe", "https://example/s.exe") },
            new SemVer(5, 5, 1, ""));
        Assert.Equal("AudioTaskbar-Setup-5.5.1.exe", setupOnly!.Value.Name);
    }

    [Fact]
    public void Msix_identity_stays_AudioTaskbar_while_the_display_name_is_Halcyon_Taskbar()
    {
        XNamespace ns = "http://schemas.microsoft.com/appx/manifest/foundation/windows10";
        XNamespace uap = "http://schemas.microsoft.com/appx/manifest/uap/windows10";
        XNamespace desktop = "http://schemas.microsoft.com/appx/manifest/desktop/windows10";
        var doc = XDocument.Load(Path.Combine(TestPaths.RepoRoot(), "packaging", "msix", "AppxManifest.xml"));
        var id = doc.Root!.Element(ns + "Identity")!;
        Assert.Equal("HubertNguyen.AudioTaskbar", (string?)id.Attribute("Name"));
        Assert.Equal("CN=826CBF8C-383C-4259-B039-4075F5205C32", (string?)id.Attribute("Publisher"));
        Assert.Equal("Halcyon Taskbar", doc.Root.Element(ns + "Properties")!.Element(ns + "DisplayName")!.Value);
        var app = doc.Root.Element(ns + "Applications")!.Element(ns + "Application")!;
        Assert.Equal("AudioTaskbar", (string?)app.Attribute("Id"));
        Assert.Equal("AudioTaskbar.exe", (string?)app.Attribute("Executable"));
        Assert.Equal("Halcyon Taskbar", (string?)app.Element(uap + "VisualElements")!.Attribute("DisplayName"));
        var task = doc.Descendants(desktop + "StartupTask").Single();
        Assert.Equal("AudioTaskbarStartup", (string?)task.Attribute("TaskId"));
        Assert.Equal("Halcyon Taskbar", (string?)task.Attribute("DisplayName"));
    }

    [Fact]
    public void Default_update_repo_is_the_HalcyonTaskbar_GitHub_path()
    {
        var cfg = new AppConfig();
        cfg.Normalize();
        Assert.Equal(AppConfig.OfficialUpdateRepo, cfg.UpdateRepo);
        Assert.Equal("Hieunguyen00000/HalcyonTaskbar", cfg.UpdateRepo);
        Assert.Equal("Hieunguyen00000/AudioTaskbar", AppConfig.LegacyUpdateRepo);
        Assert.Equal("", cfg.UpdateFeedUrl);
    }
}
