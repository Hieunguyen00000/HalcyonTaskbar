using System.Drawing.Imaging;

namespace AudioTaskbar.Tests;

/// <summary>
/// Long-run rendering, repeated control-panel open/close, and GDI / USER / handle retention.
/// These run on Windows CI; they lock the leaks that made RAM and GDI climb over hours.
/// STA helpers time out and run as background threads so a blocked UI call cannot pin the testhost
/// until the workflow's 150-minute job timeout.
/// </summary>
[Collection("Statics")]
public class MemoryRetentionTests
{
    private const int StaTimeoutMs = 45_000;

    private static void Sta(Action a, int timeoutMs = StaTimeoutMs)
    {
        Exception? err = null;
        var t = new Thread(() => { try { a(); } catch (Exception e) { err = e; } })
        {
            IsBackground = true,
            Name = "MemoryRetentionSTA"
        };
        t.SetApartmentState(ApartmentState.STA);
        t.Start();
        if (!t.Join(timeoutMs))
            throw new TimeoutException("STA work did not finish within " + timeoutMs + " ms (possible UI/finalizer deadlock).");
        if (err is not null) throw new Exception("STA test failed: " + err.Message, err);
    }

    /// <summary>
    /// Collect, then wait for finalizers on a worker while the STA thread pumps messages.
    /// Waiting on the STA thread itself deadlocks WinForms finalizers.
    /// </summary>
    private static void Settle()
    {
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, blocking: true, compacting: false);
        using var done = new ManualResetEventSlim(false);
        ThreadPool.QueueUserWorkItem(_ =>
        {
            try { GC.WaitForPendingFinalizers(); }
            finally { done.Set(); }
        });
        var until = DateTime.UtcNow.AddSeconds(5);
        while (!done.Wait(10))
        {
            try { Application.DoEvents(); } catch { }
            if (DateTime.UtcNow >= until) break;
        }
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, blocking: true, compacting: false);
    }

    private static FrameContext Frame(AppConfig cfg, Analyzer an, TaskbarRegions regions, float time, bool fused = true)
        => new()
        {
            Cfg = cfg,
            Analyzer = an,
            Regions = regions,
            Time = time,
            Fused = fused,
            BehindOk = fused,
            ShowWeather = true,
            Region = RegionCatalog.Default,
            Weather = new WeatherSnapshot { Ok = true, TemperatureC = 27, WeatherCode = 3, IsDay = true, LocationName = "Test" }
        };

    [Fact]
    public void MeasureBadge_does_not_leak_gdi_fonts()
    {
        Sta(() =>
        {
            using var bmp = new Bitmap(64, 48, PixelFormat.Format32bppPArgb);
            using var g = Graphics.FromImage(bmp);
            var cfg = new AppConfig { TimeMode = "real", WeatherPreview = "cloudy" };
            cfg.Normalize();
            var mood = SceneClock.Compose(new WeatherSnapshot { Ok = true, TemperatureC = 21, WeatherCode = 3, IsDay = true, LocationName = "Hanoi" }, cfg, DateTime.Now);
            for (int i = 0; i < 40; i++) DioramaRenderer.MeasureBadge(g, mood, 48, i % 3);
            Settle();
            var before = ProcessResources.Capture();
            for (int i = 0; i < 2000; i++) DioramaRenderer.MeasureBadge(g, mood, 48, i % 3);
            Settle();
            var after = ProcessResources.Capture();
            Assert.True(after.Gdi <= before.Gdi + 8, $"GDI grew {before.Gdi} → {after.Gdi} after 2000 MeasureBadge calls");
        });
    }

    [Fact]
    public void Cinematic_scene_draw_keeps_gdi_flat()
    {
        Sta(() =>
        {
            var cfg = new AppConfig { SceneMode = "cosmic-portal", ShowIconPadding = false };
            cfg.Normalize();
            var regions = new TaskbarRegions { Bounds = new Rectangle(0, 0, 1280, 48), Signature = "cine-soak" };
            var an = new Analyzer();
            an.DebugSetLevels(0.55f, 0.6f, 0.4f);
            using var ow = new OverlayWindow { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000) };
            ow.MoveTo(regions.Bounds);
            for (int i = 0; i < 12; i++)
            {
                using var warm = ow.RenderOffscreen(1280, 48, Frame(cfg, an, regions, 8f + i / 30f));
            }
            Settle();
            var before = ProcessResources.Capture();
            foreach (var id in SceneCatalog.CinematicIds)
            {
                cfg.SceneMode = id;
                cfg.Normalize();
                for (int i = 0; i < 30; i++)
                {
                    an.DebugSetLevels(0.2f + (i % 5) * 0.15f, 0.3f, i % 4 == 0 ? 0.9f : 0.1f);
                    using var frame = ow.RenderOffscreen(1280, 48, Frame(cfg, an, regions, 20f + i / 30f, fused: i % 2 == 0));
                }
            }
            Settle();
            var after = ProcessResources.Capture();
            Assert.True(after.Gdi <= before.Gdi + 24, $"GDI grew {before.Gdi} → {after.Gdi} over cinematic scene soak");
            Assert.True(after.Handles <= before.Handles + 40, $"handles grew {before.Handles} → {after.Handles} over cinematic scene soak");
        }, timeoutMs: 80_000);
    }

    [Fact]
    public void Overlay_draw_reuses_one_dib_and_gdi_stays_flat()
    {
        Sta(() =>
        {
            var cfg = new AppConfig { TimeMode = "cycle", WeatherPreview = "rain", ShowTrain = true, ShowAirplane = true, ShowWeatherHud = true };
            cfg.Normalize();
            var regions = new TaskbarRegions { Bounds = new Rectangle(0, 0, 1920, 48), Signature = "soak" };
            var an = new Analyzer();
            using var ow = new OverlayWindow { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000) };
            ow.MoveTo(regions.Bounds);
            // Long soak uses the same renderer as DrawFrame, without UpdateLayeredWindow on every frame.
            for (int i = 0; i < 20; i++)
            {
                using var warm = ow.RenderOffscreen(1920, 48, Frame(cfg, an, regions, 10f + i / 30f));
            }
            Settle();
            var before = ProcessResources.Capture();
            for (int i = 0; i < 240; i++)
            {
                using var frame = ow.RenderOffscreen(1920, 48, Frame(cfg, an, regions, 20f + i / 30f, fused: i % 2 == 0));
            }
            Settle();
            var after = ProcessResources.Capture();
            Assert.True(after.Gdi <= before.Gdi + 20, $"GDI grew {before.Gdi} → {after.Gdi} over 240 offscreen frames");
            Assert.True(after.Handles <= before.Handles + 40, $"handles grew {before.Handles} → {after.Handles} over 240 offscreen frames");

            _ = ow.Handle;
            ow.DrawFrame(Frame(cfg, an, regions, 30f));
            var dib = ow.LayeredDibHandle;
            Assert.NotEqual(IntPtr.Zero, dib);
            for (int i = 0; i < 40; i++)
            {
                ow.DrawFrame(Frame(cfg, an, regions, 31f + i / 30f, fused: i % 2 == 0));
                Assert.Equal(dib, ow.LayeredDibHandle);
            }
        }, timeoutMs: 80_000);
    }

    [Fact]
    public void Hidden_overlay_releases_offscreen_buffers()
    {
        Sta(() =>
        {
            var cfg = new AppConfig { WeatherPreview = "sunny" };
            cfg.Normalize();
            var regions = new TaskbarRegions { Bounds = new Rectangle(0, 0, 800, 48), Signature = "hide" };
            using var ow = new OverlayWindow { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000) };
            ow.MoveTo(regions.Bounds);
            _ = ow.Handle;
            ow.DrawFrame(Frame(cfg, new Analyzer(), regions, 1f));
            Assert.True(ow.HasOffscreenBuffer);
            Assert.NotEqual(IntPtr.Zero, ow.LayeredDibHandle);
            ow.ClearAndHide();
            Assert.False(ow.HasOffscreenBuffer);
            Assert.Equal(IntPtr.Zero, ow.LayeredDibHandle);
        });
    }

    [Fact]
    public void Control_panel_open_close_cycles_do_not_accumulate_user_or_gdi()
    {
        Sta(() =>
        {
            var host = new FakePortalHost();
            void Cycle(bool show)
            {
                using var f = new PortalForm(host) { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000), ShowInTaskbar = false };
                // Never show the unsaved-edits MessageBox: a headless runner has no one to click it.
                f.PromptUnsaved = () => UnsavedChoice.Discard;
                _ = f.Handle;
                if (show)
                {
                    f.Show();
                    Application.DoEvents();
                    f.FitToScreen(reposition: false);
                }
                f.Close(); // Đóng / X: dispose, do not keep the tree alive
                Assert.True(f.IsDisposed);
            }

            Cycle(show: true);
            Cycle(show: false);
            Settle();
            var before = ProcessResources.Capture();
            for (int i = 0; i < 16; i++) Cycle(show: i < 2);
            Settle();
            var after = ProcessResources.Capture();
            Assert.True(after.Gdi <= before.Gdi + 25, $"GDI grew {before.Gdi} → {after.Gdi} after 16 panel cycles");
            Assert.True(after.User <= before.User + 20, $"USER grew {before.User} → {after.User} after 16 panel cycles");
            Assert.True(after.Handles <= before.Handles + 50, $"handles grew {before.Handles} → {after.Handles} after 16 panel cycles");
        }, timeoutMs: 80_000);
    }

    [Fact]
    public void ApplyScale_repeatedly_does_not_leak_fonts()
    {
        Sta(() =>
        {
            var host = new FakePortalHost();
            using var f = new PortalForm(host) { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000), ShowInTaskbar = false };
            f.PromptUnsaved = () => UnsavedChoice.Discard;
            _ = f.Handle;
            f.ApplyScale(1f);
            f.ApplyScale(1.25f);
            Settle();
            var before = ProcessResources.Capture();
            for (int i = 0; i < 24; i++) f.ApplyScale(i % 2 == 0 ? 1.5f : 1f);
            Settle();
            var after = ProcessResources.Capture();
            Assert.True(after.Gdi <= before.Gdi + 20, $"GDI grew {before.Gdi} → {after.Gdi} after 24 ApplyScale calls");
            f.ForceClose();
        });
    }

    [Fact]
    public void Sample_bank_releases_decoded_clips_when_asked()
    {
        var clip = SampleBank.Get(SampleBank.RainLoop);
        Assert.NotNull(clip);
        Assert.True(SampleBank.IsLoaded(SampleBank.RainLoop));
        Assert.True(SampleBank.LoadedCount >= 1);
        SampleBank.ReleaseUnused();
        Assert.False(SampleBank.IsLoaded(SampleBank.RainLoop));
        Assert.Equal(0, SampleBank.LoadedCount);
        var again = SampleBank.Get(SampleBank.RainLoop);
        Assert.NotNull(again);
        Assert.True(again!.Frames > 1000);
    }

    [Fact]
    public void Overlay_source_no_longer_allocates_a_hbitmap_every_frame()
    {
        var overlay = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "OverlayWindow.cs"));
        var backdrop = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "BackdropWindow.cs"));
        Assert.DoesNotContain("GetHbitmap", overlay);
        Assert.DoesNotContain("GetHbitmap", backdrop);
        Assert.Contains("LayeredBlit", overlay);
        Assert.Contains("LayeredBlit", backdrop);
    }

    [Fact]
    public void Closing_the_panel_disposes_it_instead_of_hiding()
    {
        var src = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "PortalForm.cs"));
        Assert.Contains("The form is disposed", src);
        Assert.DoesNotContain("if (ConfirmLeave()) Hide();", src);
        Assert.Contains("base.OnFormClosing(e);", src);
    }
}
