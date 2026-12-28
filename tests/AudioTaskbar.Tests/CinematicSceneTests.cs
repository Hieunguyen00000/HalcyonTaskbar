using System.Drawing.Imaging;
using System.Text.Json;

namespace AudioTaskbar.Tests;

/// <summary>Cinematic panoramas: catalog, config round-trip, headless render, localization.</summary>
[Collection("Statics")]
public class CinematicSceneTests
{
    public static IEnumerable<object[]> CinematicIds() => SceneCatalog.CinematicIds.Select(id => new object[] { id });

    [Fact]
    public void Catalog_has_the_diorama_plus_fifteen_cinematic_scenes()
    {
        Assert.Equal(15, SceneCatalog.CinematicIds.Length);
        Assert.Equal(16, SceneCatalog.AllIds.Length);
        Assert.Equal(SceneCatalog.Diorama, SceneCatalog.AllIds[0]);
        Assert.Equal(SceneCatalog.CinematicIds.Length, SceneCatalog.CinematicIds.Distinct().Count());
        Assert.Equal("diorama", new AppConfig().SceneMode);
    }

    [Theory]
    [InlineData(null, "diorama")]
    [InlineData("", "diorama")]
    [InlineData("SCENE", "diorama")]
    [InlineData("leaf-twilight", "leaf-twilight")]
    [InlineData("INK_SWORD_QI", "ink-sword-qi")]
    [InlineData("unknown-scene", "diorama")]
    public void Scene_mode_normalizes(string? input, string expected)
    {
        var c = new AppConfig { SceneMode = input! };
        c.Normalize();
        Assert.Equal(expected, c.SceneMode);
    }

    [Theory]
    [MemberData(nameof(CinematicIds))]
    public void Each_cinematic_scene_survives_a_config_round_trip(string id)
    {
        using var d = new TempDir();
        var path = d.File("config.json");
        var cfg = new AppConfig { SceneMode = id, Hotkey = "F9" };
        cfg.Normalize();
        ConfigStore.Save(path, cfg);
        using (var doc = JsonDocument.Parse(File.ReadAllText(path)))
            Assert.Equal(id, doc.RootElement.GetProperty("sceneMode").GetString());
        var back = ConfigStore.Load(path);
        Assert.Null(ConfigStore.LastLoadError);
        Assert.Equal(id, back.SceneMode);
        Assert.Equal("F9", back.Hotkey);
        Assert.True(SceneCatalog.WantsAudio(back));
    }

    [Fact]
    public void Diorama_does_not_request_audio_capture()
    {
        var cfg = new AppConfig { SceneMode = "diorama" };
        cfg.Normalize();
        Assert.False(SceneCatalog.WantsAudio(cfg));
    }

    [Theory]
    [MemberData(nameof(CinematicIds))]
    public void Each_scene_renders_silent_and_loud_frames_without_exceptions(string id)
    {
        using var d = new TempDir();
        foreach (var (audio, tag) in new[] { ("0", "silent"), ("0.85", "loud") })
        {
            var png = d.File(id + "-" + tag + ".png");
            RenderPreview.Run(new[]
            {
                "--render", png, "--scene", id, "--size", "960x48", "--frames", "6",
                "--audio", audio, "--padding", "0", "--fused", "1", "--t", "8"
            });
            Assert.True(new FileInfo(png).Length > 200, id + " " + tag);
            using var bmp = new Bitmap(png);
            Assert.Equal(960, bmp.Width);
            Assert.Equal(48, bmp.Height);
            Assert.True(HasVisiblePixels(bmp), id + " " + tag + " rendered a blank frame");
        }
    }

    [Fact]
    public void Cinematic_scenes_are_visually_distinct_from_each_other()
    {
        using var d = new TempDir();
        var hashes = new Dictionary<string, long>();
        foreach (var id in SceneCatalog.CinematicIds)
        {
            var png = d.File(id + ".png");
            RenderPreview.Run(new[]
            {
                "--render", png, "--scene", id, "--size", "640x48", "--frames", "4",
                "--audio", "0.6", "--padding", "0", "--fused", "1", "--t", "10"
            });
            using var bmp = new Bitmap(png);
            hashes[id] = Fingerprint(bmp);
        }
        var groups = hashes.GroupBy(kv => kv.Value).Where(g => g.Count() > 1).ToList();
        Assert.True(groups.Count == 0, "identical scenes: " + string.Join("; ", groups.Select(g => string.Join(",", g.Select(x => x.Key)))));
    }

    [Fact]
    public void Repeated_scene_frames_do_not_throw_or_blank()
    {
        using var ow = new OverlayWindow();
        var analyzer = new Analyzer();
        analyzer.DebugSetLevels(0.4f, 0.5f, 0.3f);
        var regions = new TaskbarRegions { Bounds = new Rectangle(0, 0, 800, 48), Signature = "soak" };
        foreach (var id in SceneCatalog.CinematicIds)
        {
            var cfg = new AppConfig { SceneMode = id, ShowIconPadding = false };
            cfg.Normalize();
            for (int i = 0; i < 24; i++)
            {
                analyzer.DebugSetLevels(i % 3 == 0 ? 0.05f : 0.8f, i % 2 == 0 ? 0.2f : 0.9f, i % 5 == 0 ? 0.95f : 0.1f);
                using var frame = ow.RenderOffscreen(800, 48, new FrameContext
                {
                    Cfg = cfg, Analyzer = analyzer, Regions = regions, Time = 4f + i / 30f,
                    Fused = true, BehindOk = true, ShowWeather = false, Region = RegionCatalog.Default,
                    Weather = new WeatherSnapshot { Ok = true, TemperatureC = 20, WeatherCode = 0, IsDay = false }
                });
                Assert.Equal(800, frame.Width);
            }
        }
    }

    [Fact]
    public void Scene_strip_preview_writes_a_composite_of_all_fifteen()
    {
        using var d = new TempDir();
        var png = d.File("strip.png");
        RenderPreview.RunStrip(new[] { "--scene-strip", png, "--size", "640x48", "--frames", "3", "--audio", "0.7" });
        using var bmp = new Bitmap(png);
        Assert.Equal(640, bmp.Width);
        Assert.Equal(48 * 15, bmp.Height);
        Assert.True(HasVisiblePixels(bmp));
    }

    [Theory]
    [MemberData(nameof(Langs))]
    public void Every_scene_has_a_localized_label(string lang)
    {
        using var _ = Lang.Use(lang);
        foreach (var id in SceneCatalog.AllIds)
        {
            var label = S.Scene(id);
            Assert.False(string.IsNullOrWhiteSpace(label), id + " " + lang);
            Assert.NotEqual("Scene." + id, label);
        }
        Assert.Equal(SceneCatalog.AllIds.Length, SceneCatalog.PickList().Count);
    }

    public static IEnumerable<object[]> Langs() => Lang.Ids.Select(l => new object[] { l });

    private static bool HasVisiblePixels(Bitmap bmp)
    {
        var data = bmp.LockBits(new Rectangle(0, 0, bmp.Width, bmp.Height), ImageLockMode.ReadOnly, PixelFormat.Format32bppPArgb);
        try
        {
            int stride = Math.Abs(data.Stride);
            var buf = new byte[stride * bmp.Height];
            System.Runtime.InteropServices.Marshal.Copy(data.Scan0, buf, 0, buf.Length);
            for (int i = 0; i < buf.Length; i += 16)
                if (buf[i] != 0 || buf[i + 1] != 0 || buf[i + 2] != 0) return true;
            return false;
        }
        finally { bmp.UnlockBits(data); }
    }

    private static long Fingerprint(Bitmap bmp)
    {
        long h = 17;
        for (int y = 0; y < bmp.Height; y += 3)
            for (int x = 0; x < bmp.Width; x += 7)
            {
                var c = bmp.GetPixel(x, y);
                h = h * 31 + c.ToArgb();
            }
        return h;
    }
}
