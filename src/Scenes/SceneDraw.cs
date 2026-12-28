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
        p.FillEllipse(g, stone, x, y, 5.2f * s, 6.2f * s);
        p.FillEllipse(g, rim, x + 3.4f * s, y + 0.6f * s, 1.4f * s, 4.6f * s);
        if (style == 0)
        {
            p.FillPoly(g, stone, Spikes(p, x + 0.4f * s, y - 0.2f * s, s), 7);
        }
        else if (style == 1)
        {
            p.FillEllipse(g, stone, x - 0.6f * s, y + 1.4f * s, 2.2f * s, 5.4f * s);
            p.FillEllipse(g, stone, x + 3.6f * s, y + 1.4f * s, 2.2f * s, 5.4f * s);
        }
        else
        {
            p.FillRect(g, stone, x + 0.4f * s, y - 0.8f * s, 4.4f * s, 1.6f * s);
        }
        p.FillRect(g, rim, x + 0.6f * s, y + 2.3f * s, 4.0f * s, 0.7f * s);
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
        float dir = faceRight ? 1f : -1f;
        p.FillRect(g, stone, x, ground - 16f * s, 5.4f * s, 16f * s);
        p.FillEllipse(g, stone, x + 0.4f * s, ground - 22.2f * s, 4.8f * s, 6.2f * s);
        if (spiky)
            p.FillPoly(g, stone, Spikes(p, x + 0.2f * s, ground - 23.4f * s, s), 7);
        else
        {
            p.FillEllipse(g, stone, x - 1.2f * s, ground - 20.4f * s, 2.4f * s, 8.5f * s);
            p.FillRect(g, stone, x - 0.4f * s, ground - 14.5f * s, 6.4f * s, 3.2f * s);
        }
        p.Stroke(g, rim, 1.1f * s, x + 2.6f * s, ground - 12f * s, x + 2.6f * s + dir * 6.5f * s, ground - 15.5f * s);
        p.FillEllipse(g, stone, x + 2.2f * s + dir * 5.6f * s, ground - 17.2f * s, 2.2f * s, 2.2f * s);
        p.FillRect(g, rim, x + 4.2f * s, ground - 21.2f * s, 0.8f * s, 4.4f * s);
    }

    public static void Waterfall(Graphics g, ScenePainter p, float x, float top, float bot, float w, float time, float bass)
    {
        p.FillRect(g, ScenePainter.Rgb(186, 214, 230, 170), x, top, w, bot - top);
        for (int i = 0; i < 5; i++)
        {
            float yy = top + ((time * (18f + i * 3f) + i * 7f) % Math.Max(4f, bot - top));
            p.Stroke(g, ScenePainter.Rgb(236, 246, 255, ScenePainter.A(90 + 80 * bass)), 1.1f, x + 0.6f + i * (w / 5.2f), yy, x + 0.6f + i * (w / 5.2f), yy + 4.5f);
        }
        p.FillEllipse(g, ScenePainter.Rgb(220, 232, 240, 90), x - 3f, bot - 2.4f, w + 6f, 5.2f);
    }

    public static void Galleon(Graphics g, ScenePainter p, float x, float water, float s, float time)
    {
        var hull = ScenePainter.Rgb(62, 38, 24);
        var sail = ScenePainter.Rgb(236, 228, 210, 230);
        if (p.Poly.Length < 6) p.Poly = new PointF[6];
        p.Poly[0] = new PointF(x, water - 3.2f * s);
        p.Poly[1] = new PointF(x + 4f * s, water - 7.4f * s);
        p.Poly[2] = new PointF(x + 28f * s, water - 7.2f * s);
        p.Poly[3] = new PointF(x + 34f * s, water - 3.4f * s);
        p.Poly[4] = new PointF(x + 30f * s, water);
        p.Poly[5] = new PointF(x + 3f * s, water);
        p.FillPoly(g, hull, p.Poly, 6);
        p.FillEllipse(g, ScenePainter.Rgb(92, 58, 32), x + 31.5f * s, water - 6.4f * s, 4.2f * s, 3.2f * s);
        float[] masts = { 9f, 17f, 25f };
        float[] mh = { 18f, 22f, 16f };
        for (int i = 0; i < 3; i++)
        {
            float mx = x + masts[i] * s;
            p.Stroke(g, hull, 1.2f * s, mx, water - 7f * s, mx, water - (7f + mh[i]) * s);
            float billow = 1f + 0.08f * MathF.Sin(time * 1.6f + i);
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(mx, water - (6f + mh[i]) * s);
            p.Poly[1] = new PointF(mx + 8.4f * s * billow, water - (4f + mh[i] * 0.55f) * s);
            p.Poly[2] = new PointF(mx, water - 8.2f * s);
            p.FillPoly(g, sail, p.Poly, 3);
        }
        p.FillRect(g, hull, x + 16.2f * s, water - 30.4f * s, 2.4f * s, 2.2f * s);
        p.Stroke(g, ScenePainter.Rgb(40, 24, 16), 0.8f, x + 9f * s, water - 24f * s, x + 25f * s, water - 22f * s);
        p.FillRect(g, ScenePainter.Rgb(28, 18, 14), x + 17.2f * s, water - 32.6f * s, 5.5f * s, 1.6f * s);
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
        p.FillRect(g, ScenePainter.Rgb(168, 154, 132), x, ground - 28f * s, 3.2f * s, 28f * s);
        p.FillEllipse(g, ScenePainter.Rgb(214, 206, 188), x - 4.2f * s, ground - 33.5f * s, 11.6f * s, 6.4f * s);
        p.FillRect(g, ScenePainter.Rgb(92, 78, 62), x - 3.4f * s, ground - 29.2f * s, 10f * s, 1.6f * s);
        p.FillRect(g, ScenePainter.Rgb(70, 58, 46), x + 0.8f * s, ground - 31.6f * s, 1.6f * s, 2.2f * s);
    }

    public static void Dragon(Graphics g, ScenePainter p, float x, float y, float time, float energy)
    {
        var body = ScenePainter.Rgb(36, 140, 78, 220);
        var gold = ScenePainter.Rgb(220, 186, 64, 230);
        for (int i = 0; i < 14; i++)
        {
            float t = i / 13f;
            float px = x + t * 78f;
            float py = y + MathF.Sin(t * 6.2f + time * 1.4f) * (4.2f + energy * 1.6f);
            float r = 2.6f - t * 0.8f;
            p.FillEllipse(g, i % 2 == 0 ? body : gold, px, py, r * 2.1f, r * 1.5f);
        }
        p.FillEllipse(g, body, x - 2f, y - 1.2f, 6.2f, 4.4f);
        p.FillEllipse(g, ScenePainter.Rgb(255, 230, 90), x + 1.6f, y + 0.2f, 1.3f, 1.3f);
    }

    public static void Titan(Graphics g, ScenePainter p, float x, float wallTop, float s)
    {
        var skin = ScenePainter.Rgb(168, 132, 112);
        p.FillEllipse(g, skin, x, wallTop - 16f * s, 14f * s, 16f * s);
        p.FillRect(g, skin, x + 1.4f * s, wallTop - 4f * s, 11.2f * s, 8f * s);
        p.FillEllipse(g, ScenePainter.Rgb(40, 28, 24), x + 3.2f * s, wallTop - 11.4f * s, 2.2f * s, 2.4f * s);
        p.FillEllipse(g, ScenePainter.Rgb(40, 28, 24), x + 8.4f * s, wallTop - 11.4f * s, 2.2f * s, 2.4f * s);
        p.FillRect(g, ScenePainter.Rgb(90, 48, 42), x + 4.4f * s, wallTop - 6.2f * s, 5.2f * s, 1.4f * s);
        p.FillEllipse(g, ScenePainter.Rgb(230, 230, 230, 70), x - 4f * s, wallTop - 8f * s, 8f * s, 6f * s);
        p.FillEllipse(g, ScenePainter.Rgb(230, 230, 230, 70), x + 10f * s, wallTop - 10f * s, 9f * s, 7f * s);
    }

    public static void Sandworm(Graphics g, ScenePainter p, float x, float ground, float s, float time)
    {
        var hide = ScenePainter.Rgb(92, 62, 36);
        for (int i = 0; i < 7; i++)
        {
            float yy = ground - 4f * s - i * 3.1f * s + MathF.Sin(time * 1.2f) * 0.6f;
            float ww = (10f - i * 0.55f) * s;
            p.FillEllipse(g, hide, x + i * 0.4f * s, yy, ww, 4.2f * s);
            p.Stroke(g, ScenePainter.Rgb(62, 40, 24), 0.8f, x + 1.2f * s, yy + 1.6f * s, x + ww - 1f * s, yy + 1.6f * s);
        }
        p.FillEllipse(g, ScenePainter.Rgb(48, 28, 18), x + 2.2f * s, ground - 28f * s, 6.4f * s, 6.4f * s);
        p.FillEllipse(g, ScenePainter.Rgb(28, 16, 12), x + 3.6f * s, ground - 26.6f * s, 3.6f * s, 3.6f * s);
        p.FillEllipse(g, ScenePainter.Rgb(196, 160, 96, 120), x - 4f * s, ground - 6f * s, 16f * s, 6f * s);
    }

    public static void Ornithopter(Graphics g, ScenePainter p, float x, float y, float s, float time)
    {
        float flap = MathF.Sin(time * 10f + x) * 2.2f * s;
        p.FillEllipse(g, ScenePainter.Rgb(48, 42, 38), x, y, 7.2f * s, 2.4f * s);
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
        p.FillRect(g, cover, x, y, 7.2f * s, 5.2f * s);
        p.FillRect(g, glow, x + 3.3f * s, y + 0.3f * s, 0.6f * s, 4.6f * s);
        p.FillRect(g, ScenePainter.Rgb(236, 226, 200, 200), x + 0.5f * s, y + 0.5f * s, 2.6f * s, 4.2f * s);
        p.FillRect(g, ScenePainter.Rgb(236, 226, 200, 200), x + 4.1f * s, y + 0.5f * s, 2.6f * s, 4.2f * s);
    }

    public static void PowerPole(Graphics g, ScenePainter p, float x, float ground)
    {
        p.FillRect(g, ScenePainter.Rgb(28, 24, 22), x, ground - 22f, 1.5f, 22f);
        p.FillRect(g, ScenePainter.Rgb(28, 24, 22), x - 4.2f, ground - 20.4f, 10f, 1.1f);
        p.FillRect(g, ScenePainter.Rgb(28, 24, 22), x - 3.2f, ground - 17.6f, 8f, 1f);
    }

    public static void FloatingFortress(Graphics g, ScenePainter p, float cx, float cy, float s)
    {
        var steel = ScenePainter.Rgb(58, 72, 88);
        var rim = ScenePainter.Rgb(120, 168, 188);
        for (int i = 0; i < 6; i++)
        {
            float ww = (28f - i * 3.2f) * s;
            float yy = cy + 8f * s - i * 3.3f * s;
            p.FillEllipse(g, steel, cx - ww * 0.5f, yy, ww, 4.2f * s);
            p.FillRect(g, rim, cx - ww * 0.42f, yy + 1.1f * s, ww * 0.84f, 0.7f * s);
        }
        p.FillRect(g, steel, cx - 2.2f * s, cy - 16f * s, 4.4f * s, 8f * s);
        p.FillPoly(g, rim, Spire(p, cx, cy - 16f * s, s), 3);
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
        float h = commander ? 20f * s : 14f * s;
        p.FillRect(g, dark, x, ground - h, 5.2f * s, h);
        p.FillEllipse(g, dark, x + 0.4f * s, ground - h - 4.4f * s, 4.6f * s, 4.8f * s);
        p.FillPoly(g, dark, Crest(p, x, ground - h - 4.2f * s, s), 3);
        p.FillEllipse(g, ScenePainter.Rgb(120, 230, 255), x + 1.3f * s, ground - h - 2.6f * s, 1.1f * s, 1.1f * s);
        p.FillEllipse(g, ScenePainter.Rgb(120, 230, 255), x + 3.0f * s, ground - h - 2.6f * s, 1.1f * s, 1.1f * s);
        if (commander)
            p.FillRect(g, dark, x - 1.4f * s, ground - h + 2f * s, 8f * s, 5f * s);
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
        p.FillRect(g, ScenePainter.Rgb(42, 36, 32), x, ground - 5f * s, 1.1f * s, 5f * s);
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
