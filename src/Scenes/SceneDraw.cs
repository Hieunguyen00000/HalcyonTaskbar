namespace AudioTaskbar;

/// <summary>Shared multi-part landmark helpers for the cinematic panoramas. Coordinates are logical (height = 48).</summary>
internal static class SceneDraw
{
    public static void WaveFill(Graphics g, ScenePainter p, Color c, int w, int h, float baseY, float amp, float freq, float phase, int steps = 48)
    {
        int n = Math.Clamp(steps, 8, 80);
        if (p.Poly.Length < n + 2) p.Poly = new PointF[n + 2];
        for (int i = 0; i <= n; i++)
        {
            float x = w * i / (float)n;
            float y = baseY + MathF.Sin(x * freq + phase) * amp + MathF.Sin(x * freq * 2.3f + phase * 1.4f) * amp * 0.35f;
            p.Poly[i] = new PointF(x, y);
        }
        p.Poly[n + 1] = new PointF(w, h);
        p.Poly[n + 2] = new PointF(0, h);
        p.FillPoly(g, c, p.Poly, n + 3);
    }

    public static void Ridge(Graphics g, ScenePainter p, Color c, int w, int h, float baseY, float amp, int seed, int peaks)
    {
        int n = Math.Max(8, peaks);
        if (p.Poly.Length < n + 3) p.Poly = new PointF[n + 3];
        p.Poly[0] = new PointF(0, h);
        for (int i = 0; i <= n; i++)
        {
            float x = w * i / (float)n;
            float y = baseY - amp * (0.35f + 0.65f * ScenePainter.Hash(i, seed));
            p.Poly[i + 1] = new PointF(x, y);
        }
        p.Poly[n + 2] = new PointF(w, h);
        p.FillPoly(g, c, p.Poly, n + 3);
    }

    public static void Cloud(Graphics g, ScenePainter p, Color c, float x, float y, float w, float h)
    {
        p.FillEllipse(g, c, x, y + h * 0.25f, w * 0.55f, h * 0.7f);
        p.FillEllipse(g, c, x + w * 0.28f, y, w * 0.5f, h);
        p.FillEllipse(g, c, x + w * 0.55f, y + h * 0.3f, w * 0.45f, h * 0.65f);
    }

    public static void Gable(Graphics g, ScenePainter p, Color wall, Color roof, float x, float ground, float w, float h)
    {
        p.FillRect(g, wall, x, ground - h, w, h);
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x - 1.2f, ground - h);
        p.Poly[1] = new PointF(x + w * 0.5f, ground - h - w * 0.38f);
        p.Poly[2] = new PointF(x + w + 1.2f, ground - h);
        p.FillPoly(g, roof, p.Poly, 3);
    }

    public static void Pagoda(Graphics g, ScenePainter p, Color body, Color roof, float x, float ground, float s)
    {
        p.FillRect(g, body, x + 3.4f * s, ground - 18f * s, 5.4f * s, 18f * s);
        for (int i = 0; i < 4; i++)
        {
            float y = ground - (7.2f + i * 4.1f) * s;
            float ww = (13.2f - i * 1.7f) * s;
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(x + 6.1f * s - ww * 0.5f, y + 1.6f * s);
            p.Poly[1] = new PointF(x + 6.1f * s, y - 1.1f * s);
            p.Poly[2] = new PointF(x + 6.1f * s + ww * 0.5f, y + 1.6f * s);
            p.Poly[3] = new PointF(x + 6.1f * s, y + 2.2f * s);
            p.FillPoly(g, roof, p.Poly, 4);
        }
        p.FillRect(g, roof, x + 5.7f * s, ground - 22.4f * s, 0.8f * s, 3.4f * s);
    }

    public static void Torii(Graphics g, ScenePainter p, Color c, float x, float ground, float s)
    {
        p.FillRect(g, c, x, ground - 14f * s, 1.5f * s, 14f * s);
        p.FillRect(g, c, x + 10f * s, ground - 14f * s, 1.5f * s, 14f * s);
        p.FillRect(g, c, x - 1.6f * s, ground - 15.2f * s, 14.6f * s, 1.7f * s);
        p.FillRect(g, c, x - 0.6f * s, ground - 12.2f * s, 12.6f * s, 1.2f * s);
    }

    public static void Face(Graphics g, ScenePainter p, Color stone, Color rim, float x, float y, float s, int style)
    {
        // Side profile with a clear nose, lips, chin, hair, and headband.
        var shade = ScenePainter.Rgb(86, 58, 40);
        if (p.Poly.Length < 11) p.Poly = new PointF[11];
        p.Poly[0] = new PointF(x + 0.6f * s, y + 4.2f * s);
        p.Poly[1] = new PointF(x + 1.8f * s, y + 1.0f * s);
        p.Poly[2] = new PointF(x + 6.2f * s, y + 0.4f * s);
        p.Poly[3] = new PointF(x + 8.0f * s, y + 2.4f * s);
        p.Poly[4] = new PointF(x + 8.6f * s, y + 4.0f * s);
        p.Poly[5] = new PointF(x + 12.2f * s, y + 5.4f * s); // nose tip
        p.Poly[6] = new PointF(x + 8.4f * s, y + 6.4f * s);
        p.Poly[7] = new PointF(x + 9.2f * s, y + 7.6f * s);
        p.Poly[8] = new PointF(x + 7.6f * s, y + 10.4f * s); // chin
        p.Poly[9] = new PointF(x + 2.4f * s, y + 10.6f * s);
        p.Poly[10] = new PointF(x + 0.8f * s, y + 7.6f * s);
        p.FillPoly(g, shade, p.Poly, 11);
        for (int i = 0; i < 11; i++)
            p.Poly[i] = new PointF(p.Poly[i].X - 0.5f * s, p.Poly[i].Y - 0.35f * s);
        p.FillPoly(g, stone, p.Poly, 11);
        p.Stroke(g, rim, 1.6f, x + 11.2f * s, y + 4.6f * s, x + 8.8f * s, y + 10.0f * s);
        if (style == 0)
            p.FillPoly(g, stone, Spikes(p, x + 0.2f * s, y - 2.6f * s, s * 1.7f), 7);
        else if (style == 1)
        {
            p.FillEllipse(g, stone, x - 1.6f * s, y + 1.2f * s, 4.4f * s, 11f * s);
            p.FillRect(g, stone, x + 0.4f * s, y + 8.4f * s, 5.5f * s, 3.2f * s);
        }
        else
            p.FillEllipse(g, stone, x + 1.2f * s, y - 2.2f * s, 6.4f * s, 3.6f * s);
        p.FillRect(g, rim, x + 2.0f * s, y + 3.0f * s, 6.2f * s, 1.7f * s);
        p.FillRect(g, ScenePainter.Rgb(32, 20, 16), x + 6.6f * s, y + 3.8f * s, 1.7f * s, 1.3f * s);
    }

    private static PointF[] Spikes(ScenePainter p, float x, float y, float s)
    {
        if (p.Poly.Length < 7) p.Poly = new PointF[7];
        p.Poly[0] = new PointF(x, y + 2.2f * s);
        p.Poly[1] = new PointF(x + 0.8f * s, y - 1.6f * s);
        p.Poly[2] = new PointF(x + 1.8f * s, y + 0.6f * s);
        p.Poly[3] = new PointF(x + 2.8f * s, y - 2.0f * s);
        p.Poly[4] = new PointF(x + 3.8f * s, y + 0.5f * s);
        p.Poly[5] = new PointF(x + 4.8f * s, y - 1.4f * s);
        p.Poly[6] = new PointF(x + 5.2f * s, y + 2.2f * s);
        return p.Poly;
    }

    public static void ShinobiStatue(Graphics g, ScenePainter p, Color stone, Color rim, float x, float ground, float s, bool faceRight, bool spiky)
    {
        float bodyW = 18f * s;
        var shade = ScenePainter.Rgb(78, 68, 60);
        p.FillRect(g, shade, x - 3f * s, ground - 5f * s, bodyW + 6f * s, 5f * s);
        // legs, torso, shoulders
        p.FillRect(g, stone, x + 2f * s, ground - 16f * s, 5.5f * s, 12f * s);
        p.FillRect(g, stone, x + 10f * s, ground - 16f * s, 5.5f * s, 12f * s);
        p.FillRect(g, stone, x + 3f * s, ground - 28f * s, 12f * s, 14f * s);
        p.FillRect(g, stone, x, ground - 26f * s, bodyW, 6f * s);
        p.FillEllipse(g, stone, x + 4.2f * s, ground - 40f * s, 10f * s, 12f * s);
        if (spiky)
            p.FillPoly(g, stone, Spikes(p, x + 3.2f * s, ground - 43.5f * s, s * 1.9f), 7);
        else
        {
            p.FillEllipse(g, stone, x + 0.4f * s, ground - 38f * s, 6f * s, 16f * s);
            p.FillRect(g, stone, x + 2f * s, ground - 26f * s, 14f * s, 7f * s);
        }
        p.Stroke(g, rim, 1.8f, x + bodyW - 1.2f * s, ground - 38f * s, x + bodyW - 1.2f * s, ground - 6f * s);
        float armX = faceRight ? x + bodyW - 2f * s : x - 10f * s;
        p.FillRect(g, stone, armX, ground - 24f * s, 12f * s, 4.2f * s);
        p.FillEllipse(g, stone, faceRight ? armX + 9f * s : armX - 2f * s, ground - 27f * s, 6f * s, 6f * s);
        p.FillRect(g, rim, x + 5.4f * s, ground - 35.5f * s, 7.2f * s, 1.8f * s);
        p.FillRect(g, ScenePainter.Rgb(40, 30, 24), x + (faceRight ? 11f : 6f) * s, ground - 36.5f * s, 2f * s, 1.4f * s);
    }

    public static void Waterfall(Graphics g, ScenePainter p, float x, float top, float bot, float w, float time, float bass)
    {
        p.FillRect(g, ScenePainter.Rgb(214, 232, 244, 230), x, top, w, bot - top);
        p.FillRect(g, ScenePainter.Rgb(255, 255, 255, 180), x + w * 0.35f, top, w * 0.22f, bot - top);
        for (int i = 0; i < 5; i++)
        {
            float yy = top + ((time * (18f + i * 3f) + i * 7f) % Math.Max(4f, bot - top));
            p.Stroke(g, ScenePainter.Rgb(236, 246, 255, ScenePainter.A(90 + 80 * bass)), 1.1f, x + 0.6f + i * (w / 5.2f), yy, x + 0.6f + i * (w / 5.2f), yy + 4.5f);
        }
        p.FillEllipse(g, ScenePainter.Rgb(220, 232, 240, 90), x - 3f, bot - 2.4f, w + 6f, 5.2f);
    }

    public static void Galleon(Graphics g, ScenePainter p, float x, float water, float s, float time)
    {
        var hull = ScenePainter.Rgb(48, 28, 16);
        var sail = ScenePainter.Rgb(248, 242, 226, 245);
        if (p.Poly.Length < 6) p.Poly = new PointF[6];
        p.Poly[0] = new PointF(x, water - 6f * s);
        p.Poly[1] = new PointF(x + 8f * s, water - 14f * s);
        p.Poly[2] = new PointF(x + 62f * s, water - 13.5f * s);
        p.Poly[3] = new PointF(x + 76f * s, water - 6f * s);
        p.Poly[4] = new PointF(x + 68f * s, water);
        p.Poly[5] = new PointF(x + 6f * s, water);
        p.FillPoly(g, hull, p.Poly, 6);
        p.Stroke(g, ScenePainter.Rgb(214, 168, 96), 1.2f, x + 10f * s, water - 12.5f * s, x + 60f * s, water - 12.2f * s);
        p.FillEllipse(g, ScenePainter.Rgb(92, 58, 32), x + 70f * s, water - 12f * s, 8f * s, 6f * s);
        float[] masts = { 20f, 38f, 56f };
        float[] mh = { 18f, 22f, 16f };
        for (int i = 0; i < 3; i++)
        {
            float mx = x + masts[i] * s;
            p.Stroke(g, ScenePainter.Rgb(36, 22, 14), 1.6f * s, mx, water - 13f * s, mx, water - (13f + mh[i]) * s);
            float billow = 1f + 0.08f * MathF.Sin(time * 1.6f + i);
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(mx, water - (12f + mh[i]) * s);
            p.Poly[1] = new PointF(mx + 16f * s * billow, water - (8f + mh[i] * 0.55f) * s);
            p.Poly[2] = new PointF(mx, water - 15f * s);
            p.FillPoly(g, sail, p.Poly, 3);
            p.Stroke(g, ScenePainter.Rgb(90, 70, 48), 0.9f, mx, water - (12f + mh[i]) * s, mx + 16f * s * billow, water - (8f + mh[i] * 0.55f) * s);
        }
        p.FillRect(g, hull, x + 36f * s, water - 36f * s, 4.2f * s, 3.4f * s);
        p.Stroke(g, ScenePainter.Rgb(40, 24, 16), 1f, x + 20f * s, water - 28f * s, x + 56f * s, water - 26f * s);
        p.FillRect(g, ScenePainter.Rgb(28, 18, 14), x + 38f * s, water - 39f * s, 10f * s, 2.2f * s);
    }

    public static void Palm(Graphics g, ScenePainter p, float x, float ground, float s)
    {
        p.Stroke(g, ScenePainter.Rgb(92, 62, 32), 1.3f * s, x, ground, x + 1.2f * s, ground - 10f * s);
        var leaf = ScenePainter.Rgb(36, 110, 58);
        p.Bezier(g, leaf, 1.4f * s, x + 1.2f * s, ground - 10f * s, x - 5f * s, ground - 12f * s, x - 6f * s, ground - 8f * s, x - 4f * s, ground - 7f * s);
        p.Bezier(g, leaf, 1.4f * s, x + 1.2f * s, ground - 10f * s, x + 6f * s, ground - 13f * s, x + 8f * s, ground - 9f * s, x + 5f * s, ground - 7.4f * s);
        p.Bezier(g, leaf, 1.3f * s, x + 1.2f * s, ground - 10f * s, x + 1f * s, ground - 15f * s, x + 3f * s, ground - 14f * s, x + 2f * s, ground - 11f * s);
    }

    public static void LookoutTower(Graphics g, ScenePainter p, float x, float ground, float s)
    {
        p.FillRect(g, ScenePainter.Rgb(214, 200, 176), x, ground - 34f * s, 5.2f * s, 34f * s);
        p.Stroke(g, ScenePainter.Rgb(255, 236, 210), 1.2f, x + 5.2f * s, ground - 34f * s, x + 5.2f * s, ground);
        p.FillEllipse(g, ScenePainter.Rgb(236, 228, 210), x - 7f * s, ground - 42f * s, 19f * s, 10f * s);
        p.FillRect(g, ScenePainter.Rgb(92, 78, 62), x - 6f * s, ground - 35.4f * s, 17f * s, 2.2f * s);
        p.FillRect(g, ScenePainter.Rgb(70, 58, 46), x + 1.4f * s, ground - 39.2f * s, 2.4f * s, 3.4f * s);
    }

    public static void Dragon(Graphics g, ScenePainter p, float x, float y, float time, float energy)
    {
        var body = ScenePainter.Rgb(24, 156, 78, 245);
        var gold = ScenePainter.Rgb(236, 196, 64, 250);
        for (int i = 0; i < 22; i++)
        {
            float t = i / 21f;
            float px = x + t * 210f;
            float py = y + MathF.Sin(t * 8.2f + time * 1.4f) * (7.5f + energy * 2f);
            float r = 8.2f - t * 3.4f;
            p.FillEllipse(g, ScenePainter.Rgb(10, 36, 22), px - 1f, py - 1f, r * 2.3f, r * 1.7f);
            p.FillEllipse(g, i % 2 == 0 ? body : gold, px, py, r * 2.05f, r * 1.45f);
        }
        p.FillEllipse(g, body, x - 8f, y - 5f, 18f, 13f);
        p.FillEllipse(g, ScenePainter.Rgb(255, 236, 90), x + 4f, y - 1f, 3.4f, 3.4f);
        p.FillPoly(g, gold, Horn(p, x, y - 4f), 3);
        p.FillPoly(g, gold, Horn(p, x + 6f, y - 5f), 3);
    }

    private static PointF[] Horn(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x, y + 2f);
        p.Poly[1] = new PointF(x + 2f, y - 4f);
        p.Poly[2] = new PointF(x + 4.5f, y + 1.5f);
        return p.Poly;
    }

    public static void Titan(Graphics g, ScenePainter p, float x, float wallTop, float s)
    {
        var skin = ScenePainter.Rgb(214, 168, 140);
        p.FillEllipse(g, ScenePainter.Rgb(48, 28, 22), x - 8f * s, wallTop - 8f * s, 18f * s, 16f * s);
        p.FillEllipse(g, ScenePainter.Rgb(48, 28, 22), x + 22f * s, wallTop - 8f * s, 18f * s, 16f * s);
        p.FillEllipse(g, skin, x - 6f * s, wallTop - 6f * s, 16f * s, 14f * s);
        p.FillEllipse(g, skin, x + 22f * s, wallTop - 6f * s, 16f * s, 14f * s);
        p.FillEllipse(g, ScenePainter.Rgb(40, 22, 18), x - 1.4f * s, wallTop - 34f * s, 34f * s, 36f * s);
        p.FillEllipse(g, skin, x, wallTop - 33f * s, 32f * s, 34f * s);
        p.FillRect(g, skin, x + 4f * s, wallTop - 8f * s, 24f * s, 14f * s);
        p.FillEllipse(g, ScenePainter.Rgb(24, 12, 10), x + 6.5f * s, wallTop - 23f * s, 5.6f * s, 6.2f * s);
        p.FillEllipse(g, ScenePainter.Rgb(24, 12, 10), x + 19.5f * s, wallTop - 23f * s, 5.6f * s, 6.2f * s);
        p.FillRect(g, ScenePainter.Rgb(96, 36, 32), x + 10f * s, wallTop - 12f * s, 12f * s, 3f * s);
        p.Stroke(g, ScenePainter.Rgb(255, 224, 186), 1.8f, x + 30f * s, wallTop - 28f * s, x + 30f * s, wallTop + 4f * s);
        p.FillEllipse(g, ScenePainter.Rgb(240, 240, 240, 120), x - 14f * s, wallTop - 16f * s, 16f * s, 12f * s);
        p.FillEllipse(g, ScenePainter.Rgb(240, 240, 240, 120), x + 28f * s, wallTop - 18f * s, 18f * s, 13f * s);
    }

    public static void Sandworm(Graphics g, ScenePainter p, float x, float ground, float s, float time)
    {
        var hide = ScenePainter.Rgb(78, 50, 28);
        for (int i = 0; i < 8; i++)
        {
            float yy = ground - 6f * s - i * 4.0f * s + MathF.Sin(time * 1.2f) * 0.8f;
            float ww = (34f - i * 1.6f) * s;
            p.FillEllipse(g, ScenePainter.Rgb(42, 26, 14), x + i * 0.6f * s - 1.4f, yy - 0.8f, ww + 2.8f, 7.2f * s);
            p.FillEllipse(g, hide, x + i * 0.6f * s, yy, ww, 6.4f * s);
            p.Stroke(g, ScenePainter.Rgb(214, 168, 96), 1.1f, x + 2f * s, yy + 2.2f * s, x + ww - 2f * s, yy + 2.2f * s);
        }
        p.FillEllipse(g, ScenePainter.Rgb(56, 32, 18), x + 4f * s, ground - 42f * s, 22f * s, 18f * s);
        p.FillEllipse(g, ScenePainter.Rgb(24, 12, 8), x + 9f * s, ground - 38.5f * s, 12f * s, 11f * s);
        p.FillEllipse(g, ScenePainter.Rgb(196, 160, 96, 160), x - 10f * s, ground - 9f * s, 48f * s, 11f * s);
    }

    public static void Ornithopter(Graphics g, ScenePainter p, float x, float y, float s, float time)
    {
        float flap = MathF.Sin(time * 10f + x) * 2.2f * s;
        p.FillEllipse(g, ScenePainter.Rgb(28, 24, 22), x, y, 12f * s, 4.2f * s);
        p.Stroke(g, ScenePainter.Rgb(70, 64, 58), 1.1f * s, x + 1.4f * s, y + 1.1f * s, x - 4f * s, y - 1.4f * s + flap);
        p.Stroke(g, ScenePainter.Rgb(70, 64, 58), 1.1f * s, x + 5.6f * s, y + 1.1f * s, x + 11f * s, y - 1.4f * s - flap);
        p.FillEllipse(g, ScenePainter.Rgb(180, 150, 70), x + 5.6f * s, y + 0.4f * s, 1.4f * s, 1.4f * s);
    }

    public static void MagicCircle(Graphics g, ScenePainter p, float cx, float cy, float r, Color c, float pulse)
    {
        p.Pen.Color = Color.FromArgb(ScenePainter.A(110 + 100 * pulse), c);
        p.Pen.Width = 1.15f;
        g.DrawEllipse(p.Pen, cx - r, cy - r * 0.42f, r * 2f, r * 0.84f);
        g.DrawEllipse(p.Pen, cx - r * 0.62f, cy - r * 0.26f, r * 1.24f, r * 0.52f);
        for (int i = 0; i < 6; i++)
        {
            float a0 = i * MathF.PI / 3f;
            float a1 = a0 + MathF.PI / 3f;
            p.Stroke(g, Color.FromArgb(ScenePainter.A(90 + 90 * pulse), c), 1f,
                cx + MathF.Cos(a0) * r * 0.62f, cy + MathF.Sin(a0) * r * 0.26f,
                cx + MathF.Cos(a1) * r * 0.62f, cy + MathF.Sin(a1) * r * 0.26f);
        }
    }

    public static void Grimoire(Graphics g, ScenePainter p, float x, float y, float s, Color cover, Color glow)
    {
        p.FillRect(g, cover, x, y, 16f * s, 11f * s);
        p.FillRect(g, glow, x + 7.4f * s, y + 0.5f * s, 1.2f * s, 10f * s);
        p.FillRect(g, ScenePainter.Rgb(244, 234, 210, 230), x + 1f * s, y + 1f * s, 6f * s, 9f * s);
        p.FillRect(g, ScenePainter.Rgb(244, 234, 210, 230), x + 9f * s, y + 1f * s, 6f * s, 9f * s);
    }

    public static void PowerPole(Graphics g, ScenePainter p, float x, float ground)
    {
        p.FillRect(g, ScenePainter.Rgb(18, 14, 14), x, ground - 34f, 2.4f, 34f);
        p.FillRect(g, ScenePainter.Rgb(18, 14, 14), x - 7f, ground - 31.5f, 16f, 1.6f);
        p.FillRect(g, ScenePainter.Rgb(18, 14, 14), x - 5.5f, ground - 27.5f, 13f, 1.4f);
    }

    public static void FloatingFortress(Graphics g, ScenePainter p, float cx, float cy, float s)
    {
        var steel = ScenePainter.Rgb(72, 96, 118);
        var rim = ScenePainter.Rgb(196, 226, 240);
        for (int i = 0; i < 6; i++)
        {
            float ww = (78f - i * 9f) * s;
            float yy = cy + 14f * s - i * 5.2f * s;
            p.FillEllipse(g, ScenePainter.Rgb(24, 32, 44), cx - ww * 0.5f - 1f, yy - 0.6f, ww + 2f, 7.2f * s);
            p.FillEllipse(g, steel, cx - ww * 0.5f, yy, ww, 6.4f * s);
            p.FillRect(g, rim, cx - ww * 0.42f, yy + 1.6f * s, ww * 0.84f, 1.1f * s);
        }
        p.FillRect(g, steel, cx - 4f * s, cy - 24f * s, 8f * s, 12f * s);
        p.FillPoly(g, rim, Spire(p, cx, cy - 24f * s, s * 1.4f), 3);
        p.Stroke(g, ScenePainter.Rgb(186, 220, 236, 160), 1.1f, cx - 8f * s, cy + 10f * s, cx - 8f * s, cy + 16f * s);
        p.Stroke(g, ScenePainter.Rgb(186, 220, 236, 160), 1.1f, cx + 7f * s, cy + 10f * s, cx + 7f * s, cy + 16f * s);
    }

    private static PointF[] Spire(ScenePainter p, float cx, float top, float s)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(cx - 3.2f * s, top);
        p.Poly[1] = new PointF(cx, top - 5.2f * s);
        p.Poly[2] = new PointF(cx + 3.2f * s, top);
        return p.Poly;
    }

    public static void ShadowKnight(Graphics g, ScenePainter p, float x, float ground, float s, bool commander)
    {
        var dark = ScenePainter.Rgb(12, 8, 22);
        float h = commander ? 30f * s : 24f * s;
        p.FillRect(g, ScenePainter.Rgb(90, 120, 210, 90), x - 2f * s, ground - h - 2f, 14f * s, h + 4f);
        p.FillRect(g, dark, x + 1.5f * s, ground - h, 9f * s, h);
        p.FillRect(g, dark, x, ground - h + 4f * s, 12f * s, 5f * s);
        p.FillEllipse(g, dark, x + 1.6f * s, ground - h - 9f * s, 8.6f * s, 9.4f * s);
        p.FillPoly(g, dark, Crest(p, x + 1.2f * s, ground - h - 8.4f * s, s * 1.6f), 3);
        p.FillEllipse(g, ScenePainter.Rgb(160, 250, 255), x + 3.2f * s, ground - h - 5.6f * s, 2.4f * s, 2.4f * s);
        p.FillEllipse(g, ScenePainter.Rgb(160, 250, 255), x + 6.6f * s, ground - h - 5.6f * s, 2.4f * s, 2.4f * s);
        if (commander)
            p.FillRect(g, ScenePainter.Rgb(28, 18, 48), x - 2f * s, ground - h + 3f * s, 14f * s, 7f * s);
    }

    private static PointF[] Crest(ScenePainter p, float x, float y, float s)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x + 1.2f * s, y);
        p.Poly[1] = new PointF(x + 2.6f * s, y - 3.2f * s);
        p.Poly[2] = new PointF(x + 4.0f * s, y);
        return p.Poly;
    }

    public static void Karst(Graphics g, ScenePainter p, Color c, float x, float ground, float w, float h)
    {
        if (p.Poly.Length < 5) p.Poly = new PointF[5];
        p.Poly[0] = new PointF(x, ground);
        p.Poly[1] = new PointF(x + w * 0.22f, ground - h * 0.72f);
        p.Poly[2] = new PointF(x + w * 0.48f, ground - h);
        p.Poly[3] = new PointF(x + w * 0.78f, ground - h * 0.58f);
        p.Poly[4] = new PointF(x + w, ground);
        p.FillPoly(g, c, p.Poly, 5);
    }

    public static void Pine(Graphics g, ScenePainter p, float x, float ground, float s)
    {
        p.FillRect(g, ScenePainter.Rgb(42, 36, 32), x, ground - 6f * s, 1.4f * s, 6f * s);
        var leaf = ScenePainter.Rgb(36, 48, 42);
        for (int i = 0; i < 3; i++)
        {
            float y = ground - (6f + i * 2.6f) * s;
            float ww = (7.2f - i * 1.5f) * s;
            if (p.Poly.Length < 3) p.Poly = new PointF[3];
            p.Poly[0] = new PointF(x + 0.5f * s - ww * 0.5f, y + 2.4f * s);
            p.Poly[1] = new PointF(x + 0.5f * s, y - 1.2f * s);
            p.Poly[2] = new PointF(x + 0.5f * s + ww * 0.5f, y + 2.4f * s);
            p.FillPoly(g, leaf, p.Poly, 3);
        }
    }
}
