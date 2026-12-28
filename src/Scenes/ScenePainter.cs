using System.Drawing.Drawing2D;

namespace AudioTaskbar;

/// <summary>
/// Reused GDI+ objects for cinematic scenes. One painter lives for the overlay lifetime so frames
/// never allocate Pens, Brushes or GraphicsPaths.
/// </summary>
internal sealed class ScenePainter : IDisposable
{
    public readonly SolidBrush Brush = new(Color.White);
    public readonly Pen Pen = new(Color.White, 1f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
    public readonly GraphicsPath Path = new();
    public PointF[] Poly = new PointF[96];
    private readonly Dictionary<int, PointF[]> _exact = new();
    private LinearGradientBrush? _sky;
    private int _skyW, _skyH;
    private int _skyTop, _skyBot;

    public void Dispose()
    {
        try { Brush.Dispose(); } catch { }
        try { Pen.Dispose(); } catch { }
        try { Path.Dispose(); } catch { }
        try { _sky?.Dispose(); } catch { }
        _sky = null;
        _exact.Clear();
    }

    public void FillRect(Graphics g, Color c, float x, float y, float w, float h)
    {
        Brush.Color = c;
        g.FillRectangle(Brush, x, y, w, h);
    }

    public void FillEllipse(Graphics g, Color c, float x, float y, float w, float h)
    {
        Brush.Color = c;
        g.FillEllipse(Brush, x, y, w, h);
    }

    public void FillPoly(Graphics g, Color c, PointF[] pts, int count)
    {
        if (count < 3) return;
        var exact = Exact(count);
        Array.Copy(pts, exact, count);
        Path.Reset();
        Path.AddPolygon(exact);
        Brush.Color = c;
        g.FillPath(Brush, Path);
    }

    public void Stroke(Graphics g, Color c, float width, float x1, float y1, float x2, float y2)
    {
        Pen.Color = c;
        Pen.Width = Math.Max(0.6f, width);
        g.DrawLine(Pen, x1, y1, x2, y2);
    }

    public void Bezier(Graphics g, Color c, float width, float x1, float y1, float cx1, float cy1, float cx2, float cy2, float x2, float y2)
    {
        Path.Reset();
        Path.AddBezier(x1, y1, cx1, cy1, cx2, cy2, x2, y2);
        Pen.Color = c;
        Pen.Width = Math.Max(0.6f, width);
        g.DrawPath(Pen, Path);
    }

    public void StrokePoly(Graphics g, Color c, float width, PointF[] pts, int count)
    {
        if (count < 2) return;
        var exact = Exact(count);
        Array.Copy(pts, exact, count);
        Pen.Color = c;
        Pen.Width = Math.Max(0.6f, width);
        g.DrawLines(Pen, exact);
    }

    private PointF[] Exact(int n)
    {
        if (_exact.TryGetValue(n, out var a)) return a;
        a = new PointF[n];
        _exact[n] = a;
        return a;
    }

    public void Sky(Graphics g, int w, int h, Color top, Color bot)
    {
        int tw = w, th = h;
        int t = top.ToArgb(), b = bot.ToArgb();
        if (_sky is null || _skyW != tw || _skyH != th || _skyTop != t || _skyBot != b)
        {
            _sky?.Dispose();
            _sky = new LinearGradientBrush(new Rectangle(0, 0, Math.Max(1, tw), Math.Max(1, th)), top, bot, LinearGradientMode.Vertical);
            _skyW = tw; _skyH = th; _skyTop = t; _skyBot = b;
        }
        g.FillRectangle(_sky, 0, 0, w, h);
    }

    public void Glow(Graphics g, Color c, float cx, float cy, float r, int alpha)
    {
        if (r < 0.4f || alpha <= 0) return;
        FillEllipse(g, Color.FromArgb(Math.Clamp(alpha / 3, 0, 255), c), cx - r * 1.8f, cy - r * 1.8f, r * 3.6f, r * 3.6f);
        FillEllipse(g, Color.FromArgb(Math.Clamp(alpha, 0, 255), c), cx - r, cy - r, r * 2f, r * 2f);
    }

    public static float Hash(int i, int salt = 0)
    {
        uint x = (uint)(i * 747796405 + salt * 2891336453);
        x = (x ^ (x >> 16)) * 2246822519u;
        x = (x ^ (x >> 13)) * 3266489917u;
        x ^= x >> 16;
        return (x & 0xFFFFFF) / 16777215f;
    }

    public static float Wrap(float x, float w)
    {
        if (w <= 0) return 0;
        x %= w;
        return x < 0 ? x + w : x;
    }

    public static int A(float a) => Math.Clamp((int)MathF.Round(a), 0, 255);

    public static Color Rgb(int r, int g, int b, int a = 255)
        => Color.FromArgb(Math.Clamp(a, 0, 255), Math.Clamp(r, 0, 255), Math.Clamp(g, 0, 255), Math.Clamp(b, 0, 255));
}
