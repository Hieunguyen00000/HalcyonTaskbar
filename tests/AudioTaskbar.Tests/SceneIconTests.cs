using System.Drawing.Imaging;

namespace AudioTaskbar.Tests;

/// <summary>Procedural scene icons: every catalog id has a distinct bitmap, cache reuse, ComboBox owner-draw, no GDI leak.</summary>
[Collection("Statics")]
public class SceneIconTests
{
    public static IEnumerable<object[]> AllIds() => SceneCatalog.AllIds.Select(id => new object[] { id });

    [Theory]
    [MemberData(nameof(AllIds))]
    public void Every_scene_has_a_non_empty_icon(string id)
    {
        var bmp = SceneIcons.Get(id, 24);
        Assert.Equal(24, bmp.Width);
        Assert.Equal(24, bmp.Height);
        Assert.True(HasInk(bmp), id + " icon is blank");
    }

    [Fact]
    public void Scene_icons_are_visually_distinct()
    {
        var hashes = new Dictionary<string, long>();
        foreach (var id in SceneCatalog.AllIds)
            hashes[id] = Fingerprint(SceneIcons.Get(id, 24));
        var dup = hashes.GroupBy(kv => kv.Value).Where(g => g.Count() > 1).ToList();
        Assert.True(dup.Count == 0, "identical icons: " + string.Join("; ", dup.Select(g => string.Join(",", g.Select(x => x.Key)))));
    }

    [Fact]
    public void Cache_returns_the_same_bitmap_for_the_same_id_and_size()
    {
        var a = SceneIcons.Get("leaf-twilight", 16);
        var b = SceneIcons.Get("leaf-twilight", 16);
        Assert.Same(a, b);
        var c = SceneIcons.Get("leaf-twilight", 24);
        Assert.NotSame(a, c);
        int before = SceneIcons.CachedCount;
        for (int i = 0; i < 40; i++)
            _ = SceneIcons.Get(SceneCatalog.AllIds[i % SceneCatalog.AllIds.Length], 16);
        Assert.True(SceneIcons.CachedCount >= before);
        Assert.Same(a, SceneIcons.Get("leaf-twilight", 16));
    }

    [Fact]
    public void Tray_clone_is_independent_of_the_cache()
    {
        var cached = SceneIcons.Get("cosmic-portal", 16);
        using var clone = SceneIcons.Clone("cosmic-portal", 16);
        Assert.NotSame(cached, clone);
        Assert.Equal(cached.Width, clone.Width);
        clone.Dispose();
        Assert.False(cached.PixelFormat == 0); // cache still usable after the clone is disposed
        Assert.True(HasInk(SceneIcons.Get("cosmic-portal", 16)));
    }

    [Fact]
    public void Scene_combo_is_owner_drawn_and_shows_icons()
    {
        Exception? err = null;
        var t = new Thread(() =>
        {
            try
            {
                var host = new FakePortalHost();
                using var f = new PortalForm(host) { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000), ShowInTaskbar = false };
                f.PromptUnsaved = () => UnsavedChoice.Discard;
                _ = f.Handle;
                f.Show();
                Application.DoEvents();
                Assert.Equal(DrawMode.OwnerDrawFixed, f.SceneBox.DrawMode);
                Assert.True(f.SceneBox.ItemHeight >= 22);
                Assert.Equal(SceneCatalog.AllIds.Length, f.SceneBox.Items.Count);
                using var bmp = new Bitmap(Math.Max(80, f.SceneBox.Width), Math.Max(24, f.SceneBox.Height), PixelFormat.Format32bppPArgb);
                f.SceneBox.DrawToBitmap(bmp, new Rectangle(0, 0, bmp.Width, bmp.Height));
                Assert.True(HasInk(bmp), "closed scene combo rendered blank");
                f.ForceClose();
            }
            catch (Exception e) { err = e; }
        });
        t.SetApartmentState(ApartmentState.STA);
        t.Start();
        t.Join();
        if (err is not null) throw new Exception("STA test failed: " + err, err);
    }

    [Fact]
    public void Repeated_icon_renders_do_not_grow_the_cache_or_gdi()
    {
        Exception? err = null;
        var t = new Thread(() =>
        {
            try
            {
                foreach (var id in SceneCatalog.AllIds)
                {
                    _ = SceneIcons.Get(id, 16);
                    _ = SceneIcons.Get(id, 24);
                }
                int cached = SceneIcons.CachedCount;
                GC.Collect();
                GC.WaitForPendingFinalizers();
                GC.Collect();
                var before = ProcessResources.Capture();
                using var dest = new Bitmap(32, 32, PixelFormat.Format32bppPArgb);
                using var g = Graphics.FromImage(dest);
                for (int i = 0; i < 400; i++)
                    SceneIcons.Draw(g, SceneCatalog.AllIds[i % SceneCatalog.AllIds.Length], new Rectangle(4, 4, 24, 24));
                GC.Collect();
                GC.WaitForPendingFinalizers();
                GC.Collect();
                var after = ProcessResources.Capture();
                Assert.Equal(cached, SceneIcons.CachedCount);
                Assert.True(after.Gdi <= before.Gdi + 12, $"GDI grew {before.Gdi} → {after.Gdi} after 400 cached icon draws");
            }
            catch (Exception e) { err = e; }
        });
        t.SetApartmentState(ApartmentState.STA);
        t.Start();
        t.Join();
        if (err is not null) throw new Exception("STA test failed: " + err, err);
    }

    private static bool HasInk(Bitmap bmp)
    {
        for (int y = 0; y < bmp.Height; y += 2)
            for (int x = 0; x < bmp.Width; x += 2)
            {
                var c = bmp.GetPixel(x, y);
                if (c.A > 20 && (c.R > 8 || c.G > 8 || c.B > 8)) return true;
            }
        return false;
    }

    private static long Fingerprint(Bitmap bmp)
    {
        long h = 23;
        for (int y = 0; y < bmp.Height; y += 2)
            for (int x = 0; x < bmp.Width; x += 2)
                h = h * 31 + bmp.GetPixel(x, y).ToArgb();
        return h;
    }
}
