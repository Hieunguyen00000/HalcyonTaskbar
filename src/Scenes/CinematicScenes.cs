namespace AudioTaskbar;

/// <summary>Shared silhouette / particle helpers for the cinematic panoramas.</summary>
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

    public static void Pagoda(Graphics g, ScenePainter p, Color c, float x, float ground, float s)
    {
        p.FillRect(g, c, x + 3.2f * s, ground - 16f * s, 5.2f * s, 16f * s);
        for (int i = 0; i < 3; i++)
        {
            float y = ground - (8f + i * 4.2f) * s;
            float ww = (11f - i * 1.6f) * s;
            p.FillRect(g, c, x + 5.8f * s - ww * 0.5f, y, ww, 1.5f * s);
        }
        p.FillRect(g, c, x + 5.4f * s, ground - 19.2f * s, 0.8f * s, 3.2f * s);
    }

    public static void Building(Graphics g, ScenePainter p, Color c, float x, float ground, float w, float h)
    {
        p.FillRect(g, c, x, ground - h, w, h);
    }
}

// ---------------------------------------------------------------------------
// 1. Ninja twilight — moonlit village, sakura, chakra wisps
// ---------------------------------------------------------------------------
internal sealed class LeafTwilightScene : CinematicScene
{
    public override string Id => "leaf-twilight";
    private struct Petal { public float X, Y, Vx, Vy, Phase, Size; }
    private struct Orb { public float X, Y, R, Phase, Speed; }
    private Petal[] _petals = Array.Empty<Petal>();
    private Orb[] _orbs = Array.Empty<Orb>();

    protected override void OnResize()
    {
        _petals = new Petal[28];
        _orbs = new Orb[7];
        for (int i = 0; i < _petals.Length; i++)
            _petals[i] = new Petal
            {
                X = ScenePainter.Hash(i, 1) * W, Y = ScenePainter.Hash(i, 2) * H,
                Vx = 8f + ScenePainter.Hash(i, 3) * 10f, Vy = 3f + ScenePainter.Hash(i, 4) * 4f,
                Phase = ScenePainter.Hash(i, 5) * 6.28f, Size = 1.1f + ScenePainter.Hash(i, 6) * 1.1f
            };
        for (int i = 0; i < _orbs.Length; i++)
            _orbs[i] = new Orb
            {
                X = ScenePainter.Hash(i, 11) * W, Y = 8f + ScenePainter.Hash(i, 12) * 22f,
                R = 1.6f + ScenePainter.Hash(i, 13) * 1.8f, Phase = ScenePainter.Hash(i, 14) * 6.28f,
                Speed = 6f + ScenePainter.Hash(i, 15) * 10f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(12, 16, 42), ScenePainter.Rgb(48, 28, 62));
        p.Glow(g, ScenePainter.Rgb(230, 220, 255), W * 0.82f, 11f, 7.5f + a.Energy * 1.5f, 90);
        p.FillEllipse(g, ScenePainter.Rgb(236, 232, 255), W * 0.82f - 4.2f, 6.6f, 8.4f, 8.4f);

        SceneDraw.Ridge(g, p, ScenePainter.Rgb(22, 18, 40), W, H, 30f, 10f, 3, 18);
        float ground = 38.5f;
        p.FillRect(g, ScenePainter.Rgb(16, 14, 28), 0, ground, W, H - ground);
        var sil = ScenePainter.Rgb(10, 10, 22);
        for (int i = 0; i < 9; i++)
        {
            float x = ScenePainter.Wrap(i * (W / 9f) + 18f, W);
            SceneDraw.Pagoda(g, p, sil, x, ground + 1f, 0.85f + ScenePainter.Hash(i, 21) * 0.35f);
        }

        for (int i = 0; i < 5; i++)
        {
            float x = ScenePainter.Wrap(time * (12f + i * 3f) + i * 90f, W + 40f) - 20f;
            float y = 18f + i * 3.2f + MathF.Sin(time * 1.4f + i) * 2.2f;
            float pulse = 0.55f + 0.45f * a.Band(i * 8);
            p.Stroke(g, ScenePainter.Rgb(255, 168, 64, ScenePainter.A(70 + 90 * pulse)), 1.3f + pulse,
                x, y, x + 18f + a.Bass * 10f, y - 4f + MathF.Sin(time * 2f + i) * 3f);
        }

        for (int i = 0; i < _orbs.Length; i++)
        {
            ref var o = ref _orbs[i];
            float x = ScenePainter.Wrap(o.X + time * o.Speed, W);
            float y = o.Y + MathF.Sin(time * 1.1f + o.Phase) * 2.4f;
            float r = o.R * (0.85f + 0.45f * a.Bass);
            p.Glow(g, ScenePainter.Rgb(80, 190, 255), x, y, r, ScenePainter.A(90 + 120 * a.Band(i * 9)));
        }

        for (int i = 0; i < _petals.Length; i++)
        {
            ref var pt = ref _petals[i];
            float x = ScenePainter.Wrap(pt.X + time * pt.Vx, W);
            float y = (pt.Y + time * pt.Vy) % (H + 4f);
            float sway = MathF.Sin(time * 2.2f + pt.Phase) * 2.2f;
            p.FillEllipse(g, ScenePainter.Rgb(255, 176, 196, 200), x + sway, y, pt.Size * 1.6f, pt.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Pirate horizon — ocean, sunset, sails, spray
// ---------------------------------------------------------------------------
internal sealed class PirateHorizonScene : CinematicScene
{
    public override string Id => "pirate-horizon";
    private struct Spark { public float X, Y, Phase, Size; }
    private Spark[] _sparks = Array.Empty<Spark>();

    protected override void OnResize()
    {
        _sparks = new Spark[22];
        for (int i = 0; i < _sparks.Length; i++)
            _sparks[i] = new Spark
            {
                X = ScenePainter.Hash(i, 31) * W, Y = 28f + ScenePainter.Hash(i, 32) * 16f,
                Phase = ScenePainter.Hash(i, 33) * 6.28f, Size = 0.8f + ScenePainter.Hash(i, 34)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(255, 148, 72), ScenePainter.Rgb(48, 78, 128));
        p.Glow(g, ScenePainter.Rgb(255, 210, 90), W * 0.28f, 16f, 10f + a.Energy * 2f, 110);
        p.FillEllipse(g, ScenePainter.Rgb(255, 226, 140), W * 0.28f - 5f, 11f, 10f, 10f);

        for (int i = 0; i < 4; i++)
        {
            float x = ScenePainter.Wrap(time * (6f + i) + i * 140f, W + 80f) - 40f;
            p.FillEllipse(g, ScenePainter.Rgb(255, 196, 120, 70), x, 8f + i * 2.4f, 46f, 8f);
        }

        float sea = 29f + a.Bass * 1.2f;
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(18, 62, 108), W, H, sea, 2.4f + a.Energy * 1.6f, 0.035f, time * 1.3f);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(12, 44, 86), W, H, sea + 5.5f, 2.8f + a.Bass * 1.8f, 0.028f, time * 1.7f + 1.2f);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(8, 30, 64), W, H, sea + 11f, 2.2f, 0.04f, time * 2.1f);

        var sail = ScenePainter.Rgb(28, 22, 30, 210);
        for (int i = 0; i < 4; i++)
        {
            float x = ScenePainter.Wrap(40f + i * (W / 4.2f) + MathF.Sin(time * 0.3f + i) * 6f, W);
            float y = sea - 1f;
            p.Stroke(g, sail, 1.1f, x, y, x, y - 11f);
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(x, y - 10.5f);
            p.Poly[1] = new PointF(x + 8.5f, y - 3.2f);
            p.Poly[2] = new PointF(x, y - 2.4f);
            p.FillPoly(g, ScenePainter.Rgb(236, 220, 190, 200), p.Poly, 3);
            p.FillRect(g, sail, x - 5f, y - 1.6f, 11f, 2.2f);
        }

        for (int i = 0; i < _sparks.Length; i++)
        {
            ref var s = ref _sparks[i];
            float tw = 0.35f + 0.65f * (0.5f + 0.5f * MathF.Sin(time * 4f + s.Phase));
            float beat = a.Beat * tw;
            p.FillEllipse(g, ScenePainter.Rgb(255, 236, 170, ScenePainter.A(40 + 180 * beat + 40 * a.Band(i))),
                ScenePainter.Wrap(s.X + time * 8f, W), s.Y + MathF.Sin(time + s.Phase) * 1.4f, s.Size, s.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Martial aura sky — ki flames, pebbles, lightning, seven star-orbs
// ---------------------------------------------------------------------------
internal sealed class MartialAuraScene : CinematicScene
{
    public override string Id => "martial-aura";
    private struct Pebble { public float X, Y, Vy, Size, Phase; }
    private Pebble[] _pebbles = Array.Empty<Pebble>();
    private PointF[] _bolt = new PointF[8];

    protected override void OnResize()
    {
        _pebbles = new Pebble[18];
        for (int i = 0; i < _pebbles.Length; i++)
            _pebbles[i] = new Pebble
            {
                X = ScenePainter.Hash(i, 41) * W, Y = ScenePainter.Hash(i, 42) * H,
                Vy = 6f + ScenePainter.Hash(i, 43) * 10f, Size = 1.1f + ScenePainter.Hash(i, 44) * 1.4f,
                Phase = ScenePainter.Hash(i, 45) * 6.28f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(18, 10, 28), ScenePainter.Rgb(72, 28, 18));
        p.FillRect(g, ScenePainter.Rgb(28, 16, 14), 0, 40f, W, 8f);

        for (int i = 0; i < 10; i++)
        {
            float x = (i + 0.5f) * W / 10f;
            float h = 10f + 16f * a.Band(i * 6) + 8f * a.Bass;
            bool gold = i % 2 == 0;
            var col = gold ? ScenePainter.Rgb(255, 176, 48, 150) : ScenePainter.Rgb(64, 170, 255, 150);
            p.FillEllipse(g, col, x - 5f, 42f - h, 10f, h);
            p.FillEllipse(g, ScenePainter.Rgb(255, 240, 200, 90), x - 2.2f, 42f - h * 0.7f, 4.4f, h * 0.55f);
        }

        for (int i = 0; i < 7; i++)
        {
            float x = ScenePainter.Wrap(time * (10f + i) + i * (W / 7f), W);
            float y = 10f + MathF.Sin(time * 0.8f + i) * 3.5f;
            float r = 2.1f + a.Band(i * 10) * 1.4f;
            p.Glow(g, ScenePainter.Rgb(255, 214, 90), x, y, r, 160);
            p.FillEllipse(g, ScenePainter.Rgb(255, 244, 200), x - 0.7f, y - 0.7f, 1.4f, 1.4f);
        }

        if (a.Beat > 0.35f || a.Bass > 0.45f)
        {
            float x0 = W * (0.2f + 0.6f * ScenePainter.Hash((int)(time * 3f), 9));
            _bolt[0] = new PointF(x0, 2f);
            for (int i = 1; i < _bolt.Length; i++)
                _bolt[i] = new PointF(x0 + (ScenePainter.Hash(i, (int)(time * 10f)) - 0.5f) * 16f, 2f + i * 5.2f);
            p.StrokePoly(g, ScenePainter.Rgb(180, 230, 255, ScenePainter.A(80 + 160 * a.Beat)), 1.4f, _bolt, _bolt.Length);
        }

        for (int i = 0; i < _pebbles.Length; i++)
        {
            ref var pb = ref _pebbles[i];
            float y = H - ((pb.Y + time * pb.Vy * (0.6f + a.Energy)) % (H + 6f));
            float x = pb.X + MathF.Sin(time + pb.Phase) * 2f;
            p.FillEllipse(g, ScenePainter.Rgb(210, 190, 150, 200), x, y, pb.Size, pb.Size * 0.8f);
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Wisteria & flowing breath — blossoms, water crests, ember ribbons
// ---------------------------------------------------------------------------
internal sealed class WisteriaBreathScene : CinematicScene
{
    public override string Id => "wisteria-breath";
    private struct Ember { public float X, Y, Phase, Size; }
    private Ember[] _embers = Array.Empty<Ember>();

    protected override void OnResize()
    {
        _embers = new Ember[20];
        for (int i = 0; i < _embers.Length; i++)
            _embers[i] = new Ember
            {
                X = ScenePainter.Hash(i, 51) * W, Y = ScenePainter.Hash(i, 52) * H,
                Phase = ScenePainter.Hash(i, 53) * 6.28f, Size = 0.9f + ScenePainter.Hash(i, 54)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(36, 18, 52), ScenePainter.Rgb(18, 28, 48));
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(28, 78, 118, 180), W, H, 30f, 3.2f + a.Energy, 0.04f, time * 1.5f);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(18, 52, 92), W, H, 36f, 2.4f, 0.05f, time * 1.9f + 0.8f);

        for (int i = 0; i < 14; i++)
        {
            float x = (i + 0.4f) * W / 14f;
            float hang = 10f + ScenePainter.Hash(i, 55) * 12f + a.Band(i * 4) * 3f;
            p.Stroke(g, ScenePainter.Rgb(92, 48, 120, 180), 1f, x, 0, x + MathF.Sin(time + i) * 1.5f, hang);
            for (int k = 0; k < 5; k++)
            {
                float y = 2.2f + k * (hang / 5.2f);
                float ox = MathF.Sin(time * 1.3f + i + k) * 1.4f;
                p.FillEllipse(g, ScenePainter.Rgb(168, 92, 210, 210), x + ox - 1.3f, y, 2.6f, 3.4f);
            }
        }

        for (int r = 0; r < 3; r++)
        {
            float y = 22f + r * 5f;
            for (int i = 0; i < 24; i++)
            {
                float x0 = i * W / 24f;
                float x1 = x0 + W / 24f;
                float yy0 = y + MathF.Sin(x0 * 0.05f + time * 2f + r) * (2.2f + a.Bass * 2f);
                float yy1 = y + MathF.Sin(x1 * 0.05f + time * 2f + r) * (2.2f + a.Bass * 2f);
                var col = r == 1 ? ScenePainter.Rgb(255, 120, 48, 150) : ScenePainter.Rgb(90, 190, 230, 140);
                p.Stroke(g, col, 1.3f, x0, yy0, x1, yy1);
            }
        }

        for (int i = 0; i < _embers.Length; i++)
        {
            ref var e = ref _embers[i];
            float x = ScenePainter.Wrap(e.X + time * 7f, W);
            float y = H - ((e.Y + time * 9f) % (H + 4f));
            p.Glow(g, ScenePainter.Rgb(255, 170, 70), x, y, e.Size, ScenePainter.A(70 + 140 * a.Beat));
        }

        for (int i = 0; i < 6; i++)
        {
            float x = 30f + i * (W / 6.2f);
            p.FillRect(g, ScenePainter.Rgb(40, 24, 18), x, 34f, 3.2f, 8f);
            p.Glow(g, ScenePainter.Rgb(255, 186, 80), x + 1.6f, 33f, 2.2f + a.Energy, 140);
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Beyond the walls — stone ramparts, storm dusk, lightning, embers
// ---------------------------------------------------------------------------
internal sealed class BeyondWallsScene : CinematicScene
{
    public override string Id => "beyond-walls";
    private struct Ember { public float X, Y, Vx, Vy, Size; }
    private Ember[] _embers = Array.Empty<Ember>();
    private PointF[] _bolt = new PointF[7];

    protected override void OnResize()
    {
        _embers = new Ember[24];
        for (int i = 0; i < _embers.Length; i++)
            _embers[i] = new Ember
            {
                X = ScenePainter.Hash(i, 61) * W, Y = ScenePainter.Hash(i, 62) * H,
                Vx = 4f + ScenePainter.Hash(i, 63) * 8f, Vy = -3f - ScenePainter.Hash(i, 64) * 5f,
                Size = 0.8f + ScenePainter.Hash(i, 65)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(48, 18, 22), ScenePainter.Rgb(168, 78, 36));
        float flash = a.Bass > 0.4f || a.Beat > 0.45f ? Math.Max(a.Bass, a.Beat) : 0f;
        if (flash > 0f)
            p.FillRect(g, ScenePainter.Rgb(255, 230, 160, ScenePainter.A(40 + 90 * flash)), 0, 0, W, H);

        var wall = ScenePainter.Rgb(38, 32, 30);
        p.FillRect(g, wall, 0, 18f, W, 22f);
        for (int i = 0; i < W; i += 14)
            p.FillRect(g, ScenePainter.Rgb(28, 24, 22), i, 14f, 8f, 5f);
        p.FillRect(g, ScenePainter.Rgb(22, 18, 16), 0, 38f, W, 10f);

        SceneDraw.Ridge(g, p, ScenePainter.Rgb(54, 28, 24, 160), W, H, 16f, 8f, 8, 12);

        if (flash > 0.2f)
        {
            float x0 = W * 0.55f;
            _bolt[0] = new PointF(x0, 1f);
            for (int i = 1; i < _bolt.Length; i++)
                _bolt[i] = new PointF(x0 + (ScenePainter.Hash(i, (int)(time * 8f)) - 0.5f) * 18f, 1f + i * 5.5f);
            p.StrokePoly(g, ScenePainter.Rgb(255, 236, 170, ScenePainter.A(120 + 120 * flash)), 1.6f, _bolt, _bolt.Length);
        }

        for (int i = 0; i < 5; i++)
        {
            float x = ScenePainter.Wrap(time * (40f + i * 8f) + i * 70f, W + 30f) - 15f;
            float y = 8f + i * 3f;
            p.Stroke(g, ScenePainter.Rgb(255, 210, 140, 140), 1.2f, x, y, x + 16f, y - 2f);
        }

        for (int i = 0; i < _embers.Length; i++)
        {
            ref var e = ref _embers[i];
            float x = ScenePainter.Wrap(e.X + time * e.Vx, W);
            float y = ScenePainter.Wrap(e.Y + time * e.Vy, H);
            p.FillEllipse(g, ScenePainter.Rgb(255, 140, 60, ScenePainter.A(90 + 100 * a.Energy)), x, y, e.Size, e.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Spice dunes — desert, twin moons, spice dust, sand ripples
// ---------------------------------------------------------------------------
internal sealed class SpiceDunesScene : CinematicScene
{
    public override string Id => "spice-dunes";
    private struct Dust { public float X, Y, Vx, Size, Phase; }
    private Dust[] _dust = Array.Empty<Dust>();

    protected override void OnResize()
    {
        _dust = new Dust[32];
        for (int i = 0; i < _dust.Length; i++)
            _dust[i] = new Dust
            {
                X = ScenePainter.Hash(i, 71) * W, Y = 10f + ScenePainter.Hash(i, 72) * 30f,
                Vx = 10f + ScenePainter.Hash(i, 73) * 16f, Size = 0.7f + ScenePainter.Hash(i, 74) * 1.1f,
                Phase = ScenePainter.Hash(i, 75) * 6.28f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(42, 28, 64), ScenePainter.Rgb(214, 132, 62));
        p.Glow(g, ScenePainter.Rgb(255, 176, 72), W * 0.7f, 14f, 9f + a.Energy, 120);
        p.FillEllipse(g, ScenePainter.Rgb(255, 206, 120), W * 0.7f - 5f, 9f, 10f, 10f);
        p.FillEllipse(g, ScenePainter.Rgb(220, 214, 200), W * 0.18f, 7f, 5.2f, 5.2f);
        p.FillEllipse(g, ScenePainter.Rgb(186, 196, 210), W * 0.26f, 11f, 3.4f, 3.4f);

        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(168, 104, 52), W, H, 26f, 4.5f, 0.018f, time * 0.15f, 36);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(138, 82, 40), W, H, 33f, 3.8f + a.Bass, 0.022f, time * 0.22f + 1f, 36);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(112, 64, 32), W, H, 40f, 2.6f, 0.03f, time * 0.3f, 36);

        for (int i = 0; i < 8; i++)
        {
            float y = 36f + i * 1.3f;
            float amp = 0.6f + a.Band(i * 7) * 1.1f;
            p.Stroke(g, ScenePainter.Rgb(196, 140, 72, 90), 1f, 0, y, W, y + MathF.Sin(time + i) * amp);
        }

        for (int i = 0; i < _dust.Length; i++)
        {
            ref var d = ref _dust[i];
            float x = ScenePainter.Wrap(d.X + time * d.Vx * (0.7f + a.Energy), W);
            float y = d.Y + MathF.Sin(time * 1.4f + d.Phase) * 1.8f;
            bool spice = i % 3 == 0;
            var col = spice ? ScenePainter.Rgb(90, 170, 220, 170) : ScenePainter.Rgb(236, 196, 110, 160);
            p.FillEllipse(g, col, x, y, d.Size, d.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 7. Cosmic portal — mystic rings, nebula streams, six gem motes
// ---------------------------------------------------------------------------
internal sealed class CosmicPortalScene : CinematicScene
{
    public override string Id => "cosmic-portal";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(8, 6, 22), ScenePainter.Rgb(22, 10, 40));
        for (int i = 0; i < 40; i++)
        {
            float x = ScenePainter.Hash(i, 81) * W;
            float y = ScenePainter.Hash(i, 82) * H;
            p.FillEllipse(g, ScenePainter.Rgb(220, 220, 255, 90), x, y, 1f, 1f);
        }

        Color[] gems =
        {
            ScenePainter.Rgb(255, 80, 80), ScenePainter.Rgb(255, 170, 40), ScenePainter.Rgb(255, 230, 70),
            ScenePainter.Rgb(70, 210, 110), ScenePainter.Rgb(70, 150, 255), ScenePainter.Rgb(180, 90, 255)
        };
        for (int s = 0; s < 6; s++)
        {
            float y = 8f + s * 6.2f;
            var c = gems[s];
            for (int i = 0; i < 20; i++)
            {
                float x0 = i * W / 20f;
                float x1 = x0 + W / 20f;
                float yy0 = y + MathF.Sin(x0 * 0.03f + time * 1.4f + s) * (2f + a.Band(s * 10) * 2.5f);
                float yy1 = y + MathF.Sin(x1 * 0.03f + time * 1.4f + s) * (2f + a.Band(s * 10) * 2.5f);
                p.Stroke(g, Color.FromArgb(ScenePainter.A(70 + 120 * a.Band(s * 10)), c), 1.4f, x0, yy0, x1, yy1);
            }
        }

        float cx = W * 0.5f, cy = 24f;
        for (int r = 0; r < 4; r++)
        {
            float rad = 8f + r * 4.5f + a.Bass * 3f;
            p.Pen.Color = ScenePainter.Rgb(255, 206, 90, ScenePainter.A(90 + 40 * r));
            p.Pen.Width = 1.3f;
            g.DrawEllipse(p.Pen, cx - rad * 1.6f, cy - rad * 0.55f, rad * 3.2f, rad * 1.1f);
        }
        p.Glow(g, ScenePainter.Rgb(255, 220, 120), cx, cy, 5f + a.Beat * 3f, 160);

        for (int i = 0; i < 6; i++)
        {
            float ang = time * 0.7f + i * MathF.PI / 3f;
            float x = cx + MathF.Cos(ang) * (18f + a.Energy * 6f);
            float y = cy + MathF.Sin(ang) * (7f + a.Bass * 2f);
            p.Glow(g, gems[i], x, y, 2.2f + a.Band(i * 12), 180);
        }
    }
}

// ---------------------------------------------------------------------------
// 8. Neon metropolis — rain city, laser sweeps, searchlights
// ---------------------------------------------------------------------------
internal sealed class NeonMetropolisScene : CinematicScene
{
    public override string Id => "neon-metropolis";
    private struct Drop { public float X, Y, Speed; }
    private Drop[] _rain = Array.Empty<Drop>();

    protected override void OnResize()
    {
        _rain = new Drop[36];
        for (int i = 0; i < _rain.Length; i++)
            _rain[i] = new Drop
            {
                X = ScenePainter.Hash(i, 91) * W, Y = ScenePainter.Hash(i, 92) * H,
                Speed = 28f + ScenePainter.Hash(i, 93) * 22f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(6, 8, 18), ScenePainter.Rgb(16, 18, 32));
        var sil = ScenePainter.Rgb(10, 12, 22);
        float ground = 40f;
        for (int i = 0; i < 22; i++)
        {
            float x = i * (W / 22f);
            float h = 10f + ScenePainter.Hash(i, 94) * 22f;
            float w = 8f + ScenePainter.Hash(i, 95) * 10f;
            SceneDraw.Building(g, p, sil, x, ground, w, h);
            if (i % 2 == 0)
                p.FillRect(g, ScenePainter.Rgb(255, 70, 70, ScenePainter.A(80 + 100 * a.Band(i * 3))), x + 2f, ground - h + 3f, 1.4f, 1.4f);
        }
        p.FillRect(g, ScenePainter.Rgb(12, 16, 28), 0, ground, W, H - ground);
        p.FillRect(g, ScenePainter.Rgb(40, 70, 110, 50), 0, ground, W, 3f);

        float lx = ScenePainter.Wrap(time * 55f, W + 40f) - 20f;
        p.Stroke(g, ScenePainter.Rgb(255, 64, 48, ScenePainter.A(90 + 140 * a.Beat)), 1.8f, lx, 6f, lx + 70f, 28f);
        p.Stroke(g, ScenePainter.Rgb(255, 150, 60, 120), 1.1f, lx + 8f, 8f, lx + 78f, 30f);

        if (a.Beat > 0.3f)
            p.FillRect(g, ScenePainter.Rgb(180, 230, 255, ScenePainter.A(30 + 90 * a.Beat)), 0, 0, W, H);

        for (int i = 0; i < 3; i++)
        {
            float x = W * (0.2f + i * 0.3f) + MathF.Sin(time * 0.6f + i) * 30f;
            p.Stroke(g, ScenePainter.Rgb(220, 230, 255, 50), 6f, x, H, x + 18f, 0);
        }

        for (int i = 0; i < _rain.Length; i++)
        {
            ref var d = ref _rain[i];
            float y = (d.Y + time * d.Speed) % (H + 6f);
            p.Stroke(g, ScenePainter.Rgb(160, 190, 220, 90), 1f, d.X, y, d.X - 1.2f, y + 4.5f);
        }
    }
}

// ---------------------------------------------------------------------------
// 9. Mana sky — fantasy plains, mana currents, arcane circles
// ---------------------------------------------------------------------------
internal sealed class ManaSkyScene : CinematicScene
{
    public override string Id => "mana-sky";
    private struct Mote { public float X, Y, Phase, Size; }
    private Mote[] _motes = Array.Empty<Mote>();

    protected override void OnResize()
    {
        _motes = new Mote[26];
        for (int i = 0; i < _motes.Length; i++)
            _motes[i] = new Mote
            {
                X = ScenePainter.Hash(i, 101) * W, Y = ScenePainter.Hash(i, 102) * H,
                Phase = ScenePainter.Hash(i, 103) * 6.28f, Size = 1f + ScenePainter.Hash(i, 104)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(92, 168, 230), ScenePainter.Rgb(186, 220, 160));
        p.Glow(g, ScenePainter.Rgb(255, 236, 170), W * 0.2f, 10f, 8f, 100);
        p.FillEllipse(g, ScenePainter.Rgb(255, 244, 200), W * 0.2f - 4f, 6f, 8f, 8f);

        SceneDraw.Ridge(g, p, ScenePainter.Rgb(86, 140, 92), W, H, 32f, 8f, 4, 14);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(72, 128, 70), W, H, 36f, 2.2f, 0.02f, time * 0.2f);
        p.FillRect(g, ScenePainter.Rgb(64, 112, 62), 0, 42f, W, 6f);

        for (int i = 0; i < 4; i++)
        {
            float y = 14f + i * 5f;
            for (int k = 0; k < 18; k++)
            {
                float x0 = k * W / 18f;
                float x1 = x0 + W / 18f;
                float yy0 = y + MathF.Sin(x0 * 0.025f + time * 1.1f + i) * (2f + a.Band(i * 12) * 2f);
                float yy1 = y + MathF.Sin(x1 * 0.025f + time * 1.1f + i) * (2f + a.Band(i * 12) * 2f);
                p.Stroke(g, ScenePainter.Rgb(90, 210, 255, 130), 1.5f, x0, yy0, x1, yy1);
            }
        }

        for (int i = 0; i < 3; i++)
        {
            float cx = W * (0.28f + i * 0.22f);
            float cy = 16f + MathF.Sin(time * 0.5f + i) * 1.5f;
            float rad = 6f + a.Bass * 2f;
            p.Pen.Color = ScenePainter.Rgb(180, 230, 255, 140);
            p.Pen.Width = 1.1f;
            g.DrawEllipse(p.Pen, cx - rad, cy - rad * 0.45f, rad * 2f, rad * 0.9f);
            g.DrawEllipse(p.Pen, cx - rad * 0.55f, cy - rad * 0.25f, rad * 1.1f, rad * 0.5f);
        }

        for (int i = 0; i < _motes.Length; i++)
        {
            ref var m = ref _motes[i];
            float x = ScenePainter.Wrap(m.X + time * 6f, W);
            float y = m.Y + MathF.Sin(time + m.Phase) * 2f;
            p.Glow(g, ScenePainter.Rgb(255, 220, 140), x, y, m.Size, ScenePainter.A(70 + 110 * a.Energy));
        }
    }
}

// ---------------------------------------------------------------------------
// 10. Grimoire storm — crimson/emerald mana, clover embers, slash arcs
// ---------------------------------------------------------------------------
internal sealed class GrimoireStormScene : CinematicScene
{
    public override string Id => "grimoire-storm";
    private struct Clover { public float X, Y, Phase, Size; }
    private Clover[] _clovers = Array.Empty<Clover>();

    protected override void OnResize()
    {
        _clovers = new Clover[18];
        for (int i = 0; i < _clovers.Length; i++)
            _clovers[i] = new Clover
            {
                X = ScenePainter.Hash(i, 111) * W, Y = ScenePainter.Hash(i, 112) * H,
                Phase = ScenePainter.Hash(i, 113) * 6.28f, Size = 1.4f + ScenePainter.Hash(i, 114)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(12, 8, 14), ScenePainter.Rgb(48, 10, 18));
        for (int i = 0; i < 8; i++)
        {
            float x = ScenePainter.Wrap(time * (8f + i) + i * 80f, W);
            var col = i % 2 == 0 ? ScenePainter.Rgb(180, 24, 40, 70) : ScenePainter.Rgb(20, 140, 80, 70);
            p.FillEllipse(g, col, x, 6f + i * 3f, 50f, 16f);
        }

        for (int s = 0; s < 4; s++)
        {
            float y = 12f + s * 8f + MathF.Sin(time * 1.6f + s) * 2f;
            float x0 = ScenePainter.Wrap(time * (30f + s * 8f) + s * 60f, W);
            p.Stroke(g, ScenePainter.Rgb(20, 8, 10, ScenePainter.A(140 + 80 * a.Beat)), 2.2f, x0, y, x0 + 28f, y - 6f - a.Bass * 4f);
            p.Stroke(g, ScenePainter.Rgb(220, 40, 50, 160), 1.1f, x0, y, x0 + 28f, y - 6f - a.Bass * 4f);
        }

        for (int i = 0; i < _clovers.Length; i++)
        {
            ref var c = ref _clovers[i];
            float x = ScenePainter.Wrap(c.X + time * 9f, W);
            float y = (c.Y + time * 5f) % H;
            var col = i % 2 == 0 ? ScenePainter.Rgb(40, 200, 110, 200) : ScenePainter.Rgb(230, 180, 60, 200);
            p.FillEllipse(g, col, x, y, c.Size, c.Size);
            p.FillEllipse(g, col, x + c.Size * 0.7f, y, c.Size, c.Size);
            p.FillEllipse(g, col, x + c.Size * 0.35f, y - c.Size * 0.6f, c.Size, c.Size);
        }

        for (int i = 0; i < 16; i++)
        {
            float x = ScenePainter.Hash(i, 115) * W;
            float y = 8f + ScenePainter.Hash(i, 116) * 32f;
            float tw = 0.5f + 0.5f * MathF.Sin(time * 5f + i);
            p.FillRect(g, ScenePainter.Rgb(255, 220, 120, ScenePainter.A(40 + 160 * tw * a.Energy)), x, y, 1.4f, 1.4f);
        }
    }
}

// ---------------------------------------------------------------------------
// 11. Heroic dawn — sunrise, emerald lightning, fire/frost, speed-lines
// ---------------------------------------------------------------------------
internal sealed class HeroicDawnScene : CinematicScene
{
    public override string Id => "heroic-dawn";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(70, 140, 220), ScenePainter.Rgb(255, 176, 92));
        p.Glow(g, ScenePainter.Rgb(255, 220, 120), W * 0.5f, 28f, 14f + a.Energy * 3f, 130);
        p.FillEllipse(g, ScenePainter.Rgb(255, 236, 170), W * 0.5f - 7f, 20f, 14f, 14f);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(48, 72, 58), W, H, 36f, 7f, 6, 16);
        p.FillRect(g, ScenePainter.Rgb(36, 52, 42), 0, 42f, W, 6f);

        float cx = W * 0.5f, cy = 24f;
        for (int i = 0; i < 18; i++)
        {
            float ang = i * MathF.PI / 9f + time * 0.15f;
            float len = 18f + a.Band(i * 3) * 16f;
            p.Stroke(g, ScenePainter.Rgb(255, 255, 255, 50), 1f,
                cx + MathF.Cos(ang) * 8f, cy + MathF.Sin(ang) * 4f,
                cx + MathF.Cos(ang) * len, cy + MathF.Sin(ang) * len * 0.45f);
        }

        for (int i = 0; i < 6; i++)
        {
            float x = ScenePainter.Wrap(time * (24f + i * 4f) + i * 70f, W);
            float y = 12f + i * 4f;
            p.Stroke(g, ScenePainter.Rgb(60, 230, 120, ScenePainter.A(90 + 120 * a.Beat)), 1.6f, x, y, x + 22f, y + 3f);
        }

        for (int i = 0; i < 5; i++)
        {
            float x = 40f + i * (W / 5.2f);
            p.FillEllipse(g, ScenePainter.Rgb(255, 110, 40, ScenePainter.A(90 + 100 * a.Bass)), x, 30f - a.Band(i * 8) * 8f, 8f, 10f);
            p.FillEllipse(g, ScenePainter.Rgb(140, 220, 255, 150), x + 10f, 32f - a.Band(i * 8 + 2) * 6f, 6f, 8f);
        }
    }
}

// ---------------------------------------------------------------------------
// 12. Blood moon alley — crimson dusk, saw-sparks, energy waves
// ---------------------------------------------------------------------------
internal sealed class BloodMoonAlleyScene : CinematicScene
{
    public override string Id => "blood-moon-alley";
    private struct Spark { public float X, Y, Vx, Vy, Life; }
    private Spark[] _sparks = Array.Empty<Spark>();

    protected override void OnResize()
    {
        _sparks = new Spark[26];
        for (int i = 0; i < _sparks.Length; i++)
            _sparks[i] = new Spark
            {
                X = ScenePainter.Hash(i, 121) * W, Y = ScenePainter.Hash(i, 122) * H,
                Vx = 12f + ScenePainter.Hash(i, 123) * 18f, Vy = -8f - ScenePainter.Hash(i, 124) * 10f,
                Life = ScenePainter.Hash(i, 125)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(28, 8, 12), ScenePainter.Rgb(92, 28, 18));
        p.Glow(g, ScenePainter.Rgb(220, 40, 40), W * 0.78f, 12f, 9f + a.Bass * 2f, 130);
        p.FillEllipse(g, ScenePainter.Rgb(190, 36, 36), W * 0.78f - 5.5f, 6.5f, 11f, 11f);

        var sil = ScenePainter.Rgb(14, 8, 10);
        float ground = 40f;
        p.FillRect(g, sil, 0, 16f, 18f, 24f);
        p.FillRect(g, sil, W - 22f, 12f, 22f, 28f);
        for (int i = 0; i < 10; i++)
        {
            float x = 24f + i * ((W - 50f) / 10f);
            float h = 12f + ScenePainter.Hash(i, 126) * 16f;
            SceneDraw.Building(g, p, sil, x, ground, 10f + ScenePainter.Hash(i, 127) * 8f, h);
            p.FillRect(g, ScenePainter.Rgb(255, 150, 50, ScenePainter.A(70 + 90 * a.Band(i * 6))), x + 3f, ground - h + 4f, 1.6f, 1.6f);
        }
        p.FillRect(g, ScenePainter.Rgb(18, 10, 12), 0, ground, W, 8f);

        for (int w = 0; w < 3; w++)
        {
            float y = 34f + w * 3.2f;
            for (int i = 0; i < 16; i++)
            {
                float x0 = i * W / 16f;
                float x1 = x0 + W / 16f;
                float yy0 = y + MathF.Sin(x0 * 0.04f + time * 2.4f + w) * (1.6f + a.Bass * 2f);
                float yy1 = y + MathF.Sin(x1 * 0.04f + time * 2.4f + w) * (1.6f + a.Bass * 2f);
                p.Stroke(g, ScenePainter.Rgb(220, 50, 40, 120), 1.3f, x0, yy0, x1, yy1);
            }
        }

        for (int i = 0; i < _sparks.Length; i++)
        {
            ref var s = ref _sparks[i];
            float x = ScenePainter.Wrap(s.X + time * s.Vx, W);
            float y = ScenePainter.Wrap(s.Y + time * s.Vy, H);
            p.Stroke(g, ScenePainter.Rgb(255, 176, 60, ScenePainter.A(80 + 140 * a.Beat)), 1.1f, x, y, x + 3.5f, y - 1.4f);
        }
    }
}

// ---------------------------------------------------------------------------
// 13. Floating sky castle — cloud islands, crystal shards, dual-blade trails
// ---------------------------------------------------------------------------
internal sealed class FloatingCastleScene : CinematicScene
{
    public override string Id => "floating-castle";
    private struct Shard { public float X, Y, Phase, Size; }
    private Shard[] _shards = Array.Empty<Shard>();

    protected override void OnResize()
    {
        _shards = new Shard[16];
        for (int i = 0; i < _shards.Length; i++)
            _shards[i] = new Shard
            {
                X = ScenePainter.Hash(i, 131) * W, Y = ScenePainter.Hash(i, 132) * H,
                Phase = ScenePainter.Hash(i, 133) * 6.28f, Size = 1.6f + ScenePainter.Hash(i, 134) * 1.8f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(70, 150, 210), ScenePainter.Rgb(190, 220, 240));
        for (int i = 0; i < 7; i++)
        {
            float x = ScenePainter.Wrap(time * (5f + i) + i * 110f, W + 60f) - 30f;
            p.FillEllipse(g, ScenePainter.Rgb(240, 248, 255, 120), x, 10f + (i % 3) * 6f, 54f, 12f);
        }

        for (int i = 0; i < 5; i++)
        {
            float x = 30f + i * (W / 5.2f);
            float y = 22f + MathF.Sin(time * 0.4f + i) * 2f;
            var isle = ScenePainter.Rgb(70, 120, 140, 210);
            p.FillEllipse(g, isle, x, y, 36f, 8f);
            p.FillRect(g, ScenePainter.Rgb(90, 150, 170, 220), x + 12f, y - 10f, 10f, 12f);
            p.FillRect(g, ScenePainter.Rgb(120, 190, 210, 220), x + 15f, y - 16f, 4f, 7f);
        }

        float dissolve = a.Beat;
        for (int i = 0; i < _shards.Length; i++)
        {
            ref var s = ref _shards[i];
            float x = ScenePainter.Wrap(s.X + time * 7f, W);
            float y = s.Y + MathF.Sin(time + s.Phase) * 2.4f;
            float sz = s.Size * (1f - 0.45f * dissolve);
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(x, y - sz);
            p.Poly[1] = new PointF(x + sz * 0.7f, y);
            p.Poly[2] = new PointF(x, y + sz);
            p.Poly[3] = new PointF(x - sz * 0.7f, y);
            p.FillPoly(g, ScenePainter.Rgb(180, 240, 255, ScenePainter.A(160 - 80 * dissolve)), p.Poly, 4);
        }

        float t1 = ScenePainter.Wrap(time * 40f, W + 40f) - 20f;
        p.Stroke(g, ScenePainter.Rgb(80, 200, 255, 180), 1.8f, t1, 14f, t1 + 36f, 30f);
        p.Stroke(g, ScenePainter.Rgb(20, 24, 36, 200), 1.8f, t1 + 10f, 32f, t1 + 46f, 16f);
    }
}

// ---------------------------------------------------------------------------
// 14. Shadow sovereign — indigo mist, shadow flames, runes, smoke
// ---------------------------------------------------------------------------
internal sealed class ShadowMonarchScene : CinematicScene
{
    public override string Id => "shadow-monarch";
    private struct Flame { public float X, Phase, H; }
    private Flame[] _flames = Array.Empty<Flame>();

    protected override void OnResize()
    {
        _flames = new Flame[16];
        for (int i = 0; i < _flames.Length; i++)
            _flames[i] = new Flame
            {
                X = (i + 0.5f) * W / 16f, Phase = ScenePainter.Hash(i, 141) * 6.28f,
                H = 8f + ScenePainter.Hash(i, 142) * 10f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(8, 6, 22), ScenePainter.Rgb(28, 12, 48));
        for (int i = 0; i < 6; i++)
        {
            float x = ScenePainter.Wrap(time * (4f + i) + i * 90f, W + 50f) - 25f;
            p.FillEllipse(g, ScenePainter.Rgb(40, 20, 70, 80), x, 18f + i * 3f, 70f, 16f);
        }

        for (int i = 0; i < _flames.Length; i++)
        {
            ref var f = ref _flames[i];
            float h = f.H * (0.7f + 0.6f * a.Band(i * 4));
            float x = f.X + MathF.Sin(time * 1.5f + f.Phase) * 2f;
            var col = i % 2 == 0 ? ScenePainter.Rgb(70, 90, 255, 150) : ScenePainter.Rgb(150, 70, 230, 150);
            p.FillEllipse(g, col, x - 3.5f, 42f - h, 7f, h);
        }

        float eye = a.Bass > 0.35f ? a.Bass : 0.15f + 0.1f * MathF.Sin(time * 2f);
        for (int i = 0; i < 5; i++)
        {
            float x = W * (0.15f + i * 0.17f);
            float y = 14f + (i % 2) * 6f;
            p.Glow(g, ScenePainter.Rgb(90, 140, 255), x, y, 2.4f + eye * 2f, ScenePainter.A(60 + 160 * eye));
            p.FillEllipse(g, ScenePainter.Rgb(10, 8, 20), x - 0.7f, y - 0.7f, 1.4f, 1.4f);
        }

        for (int i = 0; i < 7; i++)
        {
            float x = ScenePainter.Wrap(time * 6f + i * 80f, W);
            p.Stroke(g, ScenePainter.Rgb(20, 12, 30, 140), 2.4f, x, 40f, x + 8f, 18f + MathF.Sin(time + i) * 4f);
        }
    }
}

// ---------------------------------------------------------------------------
// 15. Ink-wash sword qi — mountains, jade/gold streaks, bamboo, ink ripples
// ---------------------------------------------------------------------------
internal sealed class InkSwordQiScene : CinematicScene
{
    public override string Id => "ink-sword-qi";
    private struct Leaf { public float X, Y, Vx, Phase, Size; }
    private Leaf[] _leaves = Array.Empty<Leaf>();

    protected override void OnResize()
    {
        _leaves = new Leaf[20];
        for (int i = 0; i < _leaves.Length; i++)
            _leaves[i] = new Leaf
            {
                X = ScenePainter.Hash(i, 151) * W, Y = ScenePainter.Hash(i, 152) * H,
                Vx = 7f + ScenePainter.Hash(i, 153) * 9f, Phase = ScenePainter.Hash(i, 154) * 6.28f,
                Size = 1.4f + ScenePainter.Hash(i, 155)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(214, 216, 210), ScenePainter.Rgb(168, 176, 168));
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(92, 104, 100, 180), W, H, 28f, 14f, 2, 12);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(54, 64, 62, 210), W, H, 34f, 12f, 7, 14);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(28, 34, 34), W, H, 40f, 8f, 11, 16);

        for (int i = 0; i < 5; i++)
        {
            float x = ScenePainter.Wrap(time * (28f + i * 6f) + i * 90f, W + 40f) - 20f;
            float y = 12f + i * 5f + MathF.Sin(time + i) * 2f;
            var col = i % 2 == 0 ? ScenePainter.Rgb(40, 160, 120, ScenePainter.A(120 + 100 * a.Beat))
                                 : ScenePainter.Rgb(210, 170, 60, ScenePainter.A(120 + 100 * a.Energy));
            p.Stroke(g, col, 1.5f, x, y, x + 26f + a.Bass * 10f, y - 5f);
        }

        for (int i = 0; i < 4; i++)
        {
            float cx = 50f + i * (W / 4.3f);
            float cy = 36f;
            float rad = 4f + ((time * 8f + i * 7f) % 10f) + a.Bass * 3f;
            p.Pen.Color = ScenePainter.Rgb(30, 34, 34, 90);
            p.Pen.Width = 1.1f;
            g.DrawEllipse(p.Pen, cx - rad, cy - rad * 0.35f, rad * 2f, rad * 0.7f);
        }

        for (int i = 0; i < _leaves.Length; i++)
        {
            ref var lf = ref _leaves[i];
            float x = ScenePainter.Wrap(lf.X + time * lf.Vx, W);
            float y = (lf.Y + time * 4f) % H;
            p.FillEllipse(g, ScenePainter.Rgb(46, 92, 58, 200), x, y + MathF.Sin(time + lf.Phase), lf.Size * 1.8f, lf.Size * 0.7f);
        }
    }
}
