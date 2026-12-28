using System.Drawing.Drawing2D;
using System.Drawing.Imaging;

namespace AudioTaskbar;

/// <summary>
/// Original procedural vector icons for the scene picker and tray menu.
/// Bitmaps are cached by (scene id, pixel size) and must not be disposed by callers.
/// Tray items receive a clone so menu teardown cannot dispose the cache.
/// </summary>
internal static class SceneIcons
{
    private static readonly object Gate = new();
    private static readonly Dictionary<(string Id, int Size), Bitmap> Cache = new();

    public static int CachedCount
    {
        get { lock (Gate) return Cache.Count; }
    }

    public static Bitmap Get(string? id, int sizePx)
    {
        string key = SceneCatalog.Normalize(id);
        int size = Math.Clamp(sizePx, 12, 64);
        lock (Gate)
        {
            if (Cache.TryGetValue((key, size), out var hit)) return hit;
            var bmp = Render(key, size);
            Cache[(key, size)] = bmp;
            return bmp;
        }
    }

    public static Bitmap Clone(string? id, int sizePx) => (Bitmap)Get(id, sizePx).Clone();

    public static void Draw(Graphics g, string? id, Rectangle dest)
    {
        if (dest.Width <= 0 || dest.Height <= 0) return;
        int size = Math.Max(dest.Width, dest.Height);
        var bmp = Get(id, size);
        var old = g.InterpolationMode;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.DrawImage(bmp, dest);
        g.InterpolationMode = old;
    }

    public static void Clear()
    {
        lock (Gate)
        {
            foreach (var bmp in Cache.Values)
            {
                try { bmp.Dispose(); } catch { }
            }
            Cache.Clear();
        }
    }

    private static Bitmap Render(string id, int size)
    {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppPArgb);
        using var g = Graphics.FromImage(bmp);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.PixelOffsetMode = PixelOffsetMode.HighQuality;
        g.Clear(Color.Transparent);
        float s = size / 24f;
        g.ScaleTransform(s, s);
        DrawGlyph(g, id);
        return bmp;
    }

    private static void DrawGlyph(Graphics g, string id)
    {
        switch (id)
        {
            case "leaf-twilight": DrawLeaf(g); break;
            case "pirate-horizon": DrawHat(g); break;
            case "martial-aura": DrawOrb(g); break;
            case "wisteria-breath": DrawWisteria(g); break;
            case "beyond-walls": DrawWallWings(g); break;
            case "spice-dunes": DrawDunes(g); break;
            case "cosmic-portal": DrawPortal(g); break;
            case "neon-metropolis": DrawNeon(g); break;
            case "mana-sky": DrawMana(g); break;
            case "grimoire-storm": DrawClover(g); break;
            case "heroic-dawn": DrawHero(g); break;
            case "blood-moon-alley": DrawBloodMoon(g); break;
            case "floating-castle": DrawCastle(g); break;
            case "shadow-monarch": DrawShadow(g); break;
            case "ink-sword-qi": DrawInkSword(g); break;
            default: DrawWeather(g); break;
        }
    }

    private static void Badge(Graphics g, Color fill)
    {
        using var br = new SolidBrush(fill);
        g.FillEllipse(br, 1.2f, 1.2f, 21.6f, 21.6f);
    }

    private static void DrawWeather(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 36, 78, 128));
        using var sun = new SolidBrush(Color.FromArgb(255, 255, 206, 84));
        g.FillEllipse(sun, 12.2f, 5.2f, 7.2f, 7.2f);
        using var cloud = new SolidBrush(Color.FromArgb(255, 226, 236, 248));
        g.FillEllipse(cloud, 4.4f, 11.2f, 8.2f, 6.4f);
        g.FillEllipse(cloud, 8.6f, 9.4f, 9.4f, 7.6f);
        g.FillEllipse(cloud, 13.4f, 11.6f, 6.4f, 5.6f);
    }

    private static void DrawLeaf(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 92, 42, 18));
        using var leaf = new SolidBrush(Color.FromArgb(255, 242, 146, 48));
        using var path = new GraphicsPath();
        path.AddBezier(12f, 4.4f, 19.5f, 7.2f, 18.8f, 16.8f, 12f, 19.6f);
        path.AddBezier(12f, 19.6f, 5.2f, 16.8f, 4.5f, 7.2f, 12f, 4.4f);
        g.FillPath(leaf, path);
        using var vein = new Pen(Color.FromArgb(220, 255, 214, 140), 1.2f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawBezier(vein, 12f, 6.2f, 13.8f, 10f, 10.4f, 13.6f, 12f, 18.2f);
        g.DrawLine(vein, 12f, 11.2f, 15.4f, 9.4f);
        g.DrawLine(vein, 12f, 13.6f, 8.8f, 12.2f);
    }

    private static void DrawHat(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 28, 62, 108));
        using var brim = new SolidBrush(Color.FromArgb(255, 232, 196, 112));
        g.FillEllipse(brim, 3.4f, 13.2f, 17.2f, 5.2f);
        using var crown = new SolidBrush(Color.FromArgb(255, 214, 168, 78));
        g.FillEllipse(crown, 7.2f, 6.4f, 9.6f, 9.2f);
        using var band = new SolidBrush(Color.FromArgb(255, 196, 48, 42));
        g.FillRectangle(band, 7.4f, 12.2f, 9.2f, 1.8f);
    }

    private static void DrawOrb(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 48, 22, 12));
        using var glow = new SolidBrush(Color.FromArgb(90, 255, 176, 48));
        g.FillEllipse(glow, 4.2f, 4.2f, 15.6f, 15.6f);
        using var orb = new SolidBrush(Color.FromArgb(255, 255, 168, 42));
        g.FillEllipse(orb, 6.2f, 6.2f, 11.6f, 11.6f);
        using var star = new SolidBrush(Color.FromArgb(255, 255, 236, 170));
        FillStar(g, star, 12f, 12f, 3.4f, 1.5f);
    }

    private static void DrawWisteria(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 42, 22, 64));
        using var stem = new Pen(Color.FromArgb(255, 92, 58, 120), 1.2f);
        g.DrawLine(stem, 12f, 4.2f, 12f, 8.2f);
        using var bloom = new SolidBrush(Color.FromArgb(255, 176, 96, 214));
        g.FillEllipse(bloom, 8.2f, 7.4f, 3.4f, 4.6f);
        g.FillEllipse(bloom, 12.4f, 7.4f, 3.4f, 4.6f);
        g.FillEllipse(bloom, 10.2f, 11.2f, 3.6f, 4.8f);
        using var wave = new Pen(Color.FromArgb(255, 92, 196, 230), 1.5f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawBezier(wave, 4.4f, 18.2f, 8f, 15.6f, 12f, 20.4f, 19.6f, 17.4f);
    }

    private static void DrawWallWings(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 48, 28, 24));
        using var wall = new SolidBrush(Color.FromArgb(255, 92, 78, 70));
        g.FillRectangle(wall, 5.2f, 13.6f, 13.6f, 5.4f);
        g.FillRectangle(wall, 6.4f, 11.6f, 2.4f, 2.2f);
        g.FillRectangle(wall, 10.8f, 11.6f, 2.4f, 2.2f);
        g.FillRectangle(wall, 15.2f, 11.6f, 2.4f, 2.2f);
        using var wing = new SolidBrush(Color.FromArgb(255, 226, 214, 196));
        using var left = new GraphicsPath();
        left.AddPolygon(new[] { new PointF(11.4f, 12.4f), new PointF(4.2f, 7.2f), new PointF(6.6f, 12.8f), new PointF(4.8f, 14.6f) });
        using var right = new GraphicsPath();
        right.AddPolygon(new[] { new PointF(12.6f, 12.4f), new PointF(19.8f, 7.2f), new PointF(17.4f, 12.8f), new PointF(19.2f, 14.6f) });
        g.FillPath(wing, left);
        g.FillPath(wing, right);
    }

    private static void DrawDunes(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 42, 28, 58));
        using var moon = new SolidBrush(Color.FromArgb(255, 230, 226, 214));
        g.FillEllipse(moon, 5.2f, 4.6f, 4.2f, 4.2f);
        g.FillEllipse(moon, 10.2f, 6.2f, 2.8f, 2.8f);
        using var dune = new SolidBrush(Color.FromArgb(255, 214, 154, 72));
        using var path = new GraphicsPath();
        path.AddBezier(3.4f, 18.6f, 8f, 11.4f, 14f, 12.2f, 20.6f, 18.8f);
        path.AddLine(20.6f, 18.8f, 3.4f, 18.6f);
        g.FillPath(dune, path);
        using var spice = new SolidBrush(Color.FromArgb(255, 90, 186, 230));
        g.FillEllipse(spice, 14.6f, 14.8f, 1.8f, 1.8f);
        g.FillEllipse(spice, 16.8f, 16.2f, 1.3f, 1.3f);
    }

    private static void DrawPortal(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 16, 10, 36));
        using var ring = new Pen(Color.FromArgb(255, 255, 206, 84), 1.8f);
        g.DrawEllipse(ring, 5.2f, 5.2f, 13.6f, 13.6f);
        using var inner = new Pen(Color.FromArgb(200, 255, 236, 170), 1.1f);
        g.DrawEllipse(inner, 8f, 8f, 8f, 8f);
        using var mote = new SolidBrush(Color.FromArgb(255, 255, 220, 120));
        g.FillEllipse(mote, 11.1f, 4.2f, 1.8f, 1.8f);
        g.FillEllipse(mote, 17.6f, 11.2f, 1.6f, 1.6f);
        g.FillEllipse(mote, 6.2f, 15.4f, 1.5f, 1.5f);
        using var core = new SolidBrush(Color.FromArgb(255, 255, 244, 200));
        g.FillEllipse(core, 10.6f, 10.6f, 2.8f, 2.8f);
    }

    private static void DrawNeon(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 10, 12, 22));
        using var bldg = new SolidBrush(Color.FromArgb(255, 28, 34, 52));
        g.FillRectangle(bldg, 4.4f, 12.4f, 3.2f, 6.4f);
        g.FillRectangle(bldg, 8.2f, 9.6f, 3.6f, 9.2f);
        g.FillRectangle(bldg, 12.6f, 11.2f, 3.2f, 7.6f);
        g.FillRectangle(bldg, 16.4f, 13.2f, 3.2f, 5.6f);
        using var laser = new Pen(Color.FromArgb(255, 255, 72, 56), 1.8f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(laser, 4.2f, 7.2f, 19.6f, 15.4f);
        using var bolt = new Pen(Color.FromArgb(255, 255, 176, 64), 1.3f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLines(bolt, new[] { new PointF(13.8f, 4.6f), new PointF(11.6f, 8.4f), new PointF(14.2f, 8.4f), new PointF(11.8f, 12.2f) });
    }

    private static void DrawMana(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 18, 48, 78));
        using var ring = new Pen(Color.FromArgb(255, 110, 220, 255), 1.4f);
        g.DrawEllipse(ring, 4.8f, 4.8f, 14.4f, 14.4f);
        g.DrawEllipse(ring, 7.6f, 7.6f, 8.8f, 8.8f);
        using var star = new SolidBrush(Color.FromArgb(255, 186, 240, 255));
        FillStar(g, star, 12f, 12f, 3.6f, 1.6f);
    }

    private static void DrawClover(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 18, 12, 16));
        using var leaf = new SolidBrush(Color.FromArgb(255, 36, 176, 96));
        g.FillEllipse(leaf, 8.8f, 4.8f, 6.4f, 6.4f);
        g.FillEllipse(leaf, 4.8f, 9.2f, 6.4f, 6.4f);
        g.FillEllipse(leaf, 12.8f, 9.2f, 6.4f, 6.4f);
        using var stem = new Pen(Color.FromArgb(255, 220, 176, 64), 1.4f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(stem, 12f, 14.2f, 12f, 19.2f);
        using var slash = new Pen(Color.FromArgb(255, 196, 36, 48), 1.5f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(slash, 6.2f, 17.8f, 17.8f, 6.4f);
    }

    private static void DrawHero(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 28, 72, 48));
        using var burst = new SolidBrush(Color.FromArgb(255, 255, 214, 72));
        FillStar(g, burst, 12f, 12f, 8.2f, 3.6f);
        using var bolt = new SolidBrush(Color.FromArgb(255, 72, 220, 120));
        using var path = new GraphicsPath();
        path.AddPolygon(new[]
        {
            new PointF(13.4f, 5.2f), new PointF(8.6f, 12.4f), new PointF(11.6f, 12.4f),
            new PointF(10.4f, 18.8f), new PointF(15.6f, 11.2f), new PointF(12.4f, 11.2f)
        });
        g.FillPath(bolt, path);
    }

    private static void DrawBloodMoon(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 28, 8, 12));
        using var moon = new SolidBrush(Color.FromArgb(255, 196, 36, 42));
        g.FillEllipse(moon, 5.4f, 4.8f, 11.2f, 11.2f);
        using var shade = new SolidBrush(Color.FromArgb(255, 28, 8, 12));
        g.FillEllipse(shade, 8.6f, 4.4f, 10.2f, 10.2f);
        using var spark = new Pen(Color.FromArgb(255, 255, 164, 56), 1.4f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(spark, 13.2f, 14.6f, 18.8f, 18.8f);
        g.DrawLine(spark, 15.4f, 13.2f, 19.4f, 15.6f);
        g.DrawLine(spark, 12.2f, 16.8f, 16.4f, 19.6f);
    }

    private static void DrawCastle(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 24, 64, 92));
        using var island = new SolidBrush(Color.FromArgb(255, 120, 210, 230));
        using var diamond = new GraphicsPath();
        diamond.AddPolygon(new[] { new PointF(12f, 4.6f), new PointF(18.6f, 11.2f), new PointF(12f, 14.4f), new PointF(5.4f, 11.2f) });
        g.FillPath(island, diamond);
        using var blade = new Pen(Color.FromArgb(255, 220, 246, 255), 1.5f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(blade, 6.2f, 18.6f, 17.8f, 8.4f);
        using var blade2 = new Pen(Color.FromArgb(255, 28, 36, 52), 1.5f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(blade2, 6.2f, 8.4f, 17.8f, 18.6f);
    }

    private static void DrawShadow(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 14, 8, 28));
        using var flame = new SolidBrush(Color.FromArgb(255, 92, 86, 255));
        using var path = new GraphicsPath();
        path.AddBezier(12f, 4.4f, 17.6f, 9.2f, 16.4f, 15.6f, 12f, 19.4f);
        path.AddBezier(12f, 19.4f, 7.6f, 15.6f, 6.4f, 9.2f, 12f, 4.4f);
        g.FillPath(flame, path);
        using var core = new SolidBrush(Color.FromArgb(255, 176, 120, 255));
        g.FillEllipse(core, 10.2f, 10.4f, 3.6f, 5.2f);
        using var crown = new Pen(Color.FromArgb(255, 186, 210, 255), 1.3f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLines(crown, new[] { new PointF(7.4f, 8.2f), new PointF(9.2f, 5.6f), new PointF(12f, 7.6f), new PointF(14.8f, 5.6f), new PointF(16.6f, 8.2f) });
    }

    private static void DrawInkSword(Graphics g)
    {
        Badge(g, Color.FromArgb(255, 46, 54, 52));
        using var blade = new Pen(Color.FromArgb(255, 72, 176, 132), 1.8f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(blade, 6.2f, 17.8f, 17.6f, 6.2f);
        using var hilt = new Pen(Color.FromArgb(255, 214, 176, 72), 1.6f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawLine(hilt, 5.4f, 15.2f, 8.8f, 18.6f);
        using var swirl = new Pen(Color.FromArgb(220, 28, 32, 32), 1.3f) { StartCap = LineCap.Round, EndCap = LineCap.Round };
        g.DrawBezier(swirl, 8.4f, 8.2f, 12.2f, 5.4f, 16.8f, 9.6f, 13.4f, 13.2f);
    }

    private static void FillStar(Graphics g, Brush brush, float cx, float cy, float outer, float inner)
    {
        var pts = new PointF[10];
        for (int i = 0; i < 10; i++)
        {
            float ang = -MathF.PI / 2f + i * MathF.PI / 5f;
            float r = (i % 2 == 0) ? outer : inner;
            pts[i] = new PointF(cx + MathF.Cos(ang) * r, cy + MathF.Sin(ang) * r);
        }
        g.FillPolygon(brush, pts);
    }
}
