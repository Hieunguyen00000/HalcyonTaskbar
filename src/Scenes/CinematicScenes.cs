namespace AudioTaskbar;

// ---------------------------------------------------------------------------
// 1. Leaf twilight — monument cliff, village, valley statues
// ---------------------------------------------------------------------------
internal sealed class LeafTwilightScene : CinematicScene
{
    public override string Id => "leaf-twilight";
    private struct Leaf { public float X, Y, Vx, Vy, Phase, Size; }
    private Leaf[] _leaves = Array.Empty<Leaf>();

    protected override void OnResize()
    {
        _leaves = new Leaf[26];
        for (int i = 0; i < _leaves.Length; i++)
            _leaves[i] = new Leaf
            {
                X = ScenePainter.Hash(i, 1) * W, Y = ScenePainter.Hash(i, 2) * H,
                Vx = 7f + ScenePainter.Hash(i, 3) * 9f, Vy = 2.4f + ScenePainter.Hash(i, 4) * 3.2f,
                Phase = ScenePainter.Hash(i, 5) * 6.28f, Size = 1.2f + ScenePainter.Hash(i, 6)
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(28, 22, 58), ScenePainter.Rgb(214, 112, 58));
        p.Glow(g, ScenePainter.Rgb(255, 214, 140), W * 0.78f, 10f, 8f, 110);
        p.FillEllipse(g, ScenePainter.Rgb(244, 236, 214), W * 0.86f, 5.5f, 7.2f, 7.2f);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(62, 42, 58, 180), W, H, 28f, 9f, 3, 16);

        float ground = 44f;
        // Monument cliff: tall rock face with large carved leader profiles.
        float cliffX = W * 0.015f, cliffW = Math.Max(250f, W * 0.32f);
        if (p.Poly.Length < 6) p.Poly = new PointF[6];
        p.Poly[0] = new PointF(cliffX, ground);
        p.Poly[1] = new PointF(cliffX + 8f, 6f);
        p.Poly[2] = new PointF(cliffX + cliffW * 0.52f, 2f);
        p.Poly[3] = new PointF(cliffX + cliffW, 8f);
        p.Poly[4] = new PointF(cliffX + cliffW + 6f, ground);
        p.FillPoly(g, ScenePainter.Rgb(118, 82, 58), p.Poly, 5);
        p.Stroke(g, ScenePainter.Rgb(255, 186, 110), 1.6f, cliffX + cliffW, 8f, cliffX + cliffW + 6f, ground);
        for (int i = 0; i < 5; i++)
            SceneDraw.Face(g, p, ScenePainter.Rgb(206, 162, 122), ScenePainter.Rgb(255, 230, 176),
                cliffX + 10f + i * 48f, 8f, 2.35f, i % 3);

        // Village: large roofs, mansion dome, tower, red gate.
        float vx = cliffX + cliffW + 10f;
        p.FillEllipse(g, ScenePainter.Rgb(96, 62, 46), vx + 36f, ground - 24f, 28f, 16f);
        p.FillRect(g, ScenePainter.Rgb(86, 54, 40), vx + 44f, ground - 30f, 12f, 12f);
        SceneDraw.Pagoda(g, p, ScenePainter.Rgb(72, 48, 38), ScenePainter.Rgb(128, 58, 40), vx + 78f, ground, 1.25f);
        SceneDraw.Torii(g, p, ScenePainter.Rgb(196, 48, 40), vx - 8f, ground, 1.45f);
        for (int i = 0; i < 6; i++)
        {
            float x = vx + 10f + i * 18f;
            SceneDraw.Gable(g, p, ScenePainter.Rgb(92, 62, 48), ScenePainter.Rgb(132, 52, 38), x, ground, 15f, 12f + (i % 3) * 2f);
            p.FillRect(g, ScenePainter.Rgb(255, 206, 96, ScenePainter.A(140 + 80 * a.Band(i * 6))), x + 5f, ground - 8f, 3f, 3f);
        }
        p.FillRect(g, ScenePainter.Rgb(58, 40, 32), vx + 30f, ground - 34f, 4f, 34f);
        p.FillRect(g, ScenePainter.Rgb(255, 196, 96), vx + 29f, ground - 36f, 6f, 3f);

        // Valley: wide waterfall between two tall rival statues.
        float valley = W * 0.62f;
        p.FillRect(g, ScenePainter.Rgb(28, 42, 62), valley, 4f, W - valley, ground - 4f);
        p.FillRect(g, ScenePainter.Rgb(96, 78, 64), valley, 6f, 28f, ground - 6f);
        p.FillRect(g, ScenePainter.Rgb(96, 78, 64), W - 34f, 6f, 34f, ground - 6f);
        float fallX = valley + (W - valley) * 0.36f;
        SceneDraw.Waterfall(g, p, fallX, 2f, ground - 1f, 36f, time, a.Bass);
        SceneDraw.ShinobiStatue(g, p, ScenePainter.Rgb(176, 156, 138), ScenePainter.Rgb(255, 214, 150), valley + 8f, ground, 1.02f, true, true);
        SceneDraw.ShinobiStatue(g, p, ScenePainter.Rgb(164, 148, 134), ScenePainter.Rgb(240, 196, 132), W - 78f, ground, 1.02f, false, false);
        p.FillRect(g, ScenePainter.Rgb(28, 24, 32), 0, ground, W, H - ground);

        for (int i = 0; i < 5; i++)
        {
            float x = ScenePainter.Wrap(time * (14f + i * 3f) + i * 80f, W);
            float y = 12f + i * 3.4f;
            p.Glow(g, ScenePainter.Rgb(80, 190, 255), x, y, 2.2f + a.Bass * 1.4f, ScenePainter.A(90 + 110 * a.Beat));
            p.Bezier(g, ScenePainter.Rgb(255, 140, 48, ScenePainter.A(80 + 100 * a.Band(i * 8))), 1.3f,
                x, y + 6f, x + 8f, y + 2f, x + 14f, y + 8f, x + 20f, y + 4f);
        }
        for (int i = 0; i < _leaves.Length; i++)
        {
            ref var lf = ref _leaves[i];
            float x = ScenePainter.Wrap(lf.X + time * lf.Vx, W);
            float y = (lf.Y + time * lf.Vy) % (H + 3f);
            p.FillEllipse(g, ScenePainter.Rgb(214, 96, 48, 200), x + MathF.Sin(time * 2f + lf.Phase) * 2f, y, lf.Size * 1.6f, lf.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Pirate horizon — galleon, red cliff, island, sea fort
// ---------------------------------------------------------------------------
internal sealed class PirateHorizonScene : CinematicScene
{
    public override string Id => "pirate-horizon";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(255, 156, 72), ScenePainter.Rgb(42, 78, 128));
        p.Glow(g, ScenePainter.Rgb(255, 214, 96), W * 0.22f, 14f, 11f + a.Energy * 2f, 120);
        p.FillEllipse(g, ScenePainter.Rgb(255, 230, 150), W * 0.22f - 5f, 9f, 10f, 10f);
        for (int i = 0; i < 5; i++)
            SceneDraw.Cloud(g, p, ScenePainter.Rgb(255, 206, 140, 80), ScenePainter.Wrap(time * (5f + i) + i * 150f, W + 70f) - 30f, 6f + i * 2.2f, 48f, 12f);

        // Reverse mountain / red cliff
        if (p.Poly.Length < 5) p.Poly = new PointF[5];
        p.Poly[0] = new PointF(0, 42f);
        p.Poly[1] = new PointF(28f, 4f);
        p.Poly[2] = new PointF(78f, 10f);
        p.Poly[3] = new PointF(108f, 42f);
        p.FillPoly(g, ScenePainter.Rgb(156, 58, 44), p.Poly, 4);
        p.Stroke(g, ScenePainter.Rgb(255, 170, 120), 1.5f, 78f, 10f, 108f, 42f);
        p.FillRect(g, ScenePainter.Rgb(188, 78, 54), 16f, 16f, 18f, 24f);

        // tropical island + lighthouse
        float ix = W * 0.34f;
        p.FillEllipse(g, ScenePainter.Rgb(214, 178, 96), ix, 30f, 70f, 14f);
        SceneDraw.Palm(g, p, ix + 10f, 34f, 1.6f);
        SceneDraw.Palm(g, p, ix + 46f, 34f, 1.35f);
        p.FillRect(g, ScenePainter.Rgb(236, 230, 214), ix + 26f, 12f, 6f, 22f);
        p.FillEllipse(g, ScenePainter.Rgb(255, 220, 120, ScenePainter.A(160 + 80 * a.Beat)), ix + 24.5f, 8f, 9f, 6f);
        p.Stroke(g, ScenePainter.Rgb(90, 70, 50), 1.4f, ix + 58f, 34f, ix + 58f, 16f);
        p.FillEllipse(g, ScenePainter.Rgb(210, 210, 210), ix + 53f, 12f, 10f, 10f);

        // sea fortress
        float fx = W * 0.76f;
        p.FillRect(g, ScenePainter.Rgb(92, 82, 88), fx, 16f, 52f, 26f);
        p.FillRect(g, ScenePainter.Rgb(72, 64, 72), fx + 6f, 6f, 14f, 14f);
        p.FillRect(g, ScenePainter.Rgb(72, 64, 72), fx + 30f, 4f, 14f, 16f);
        p.Stroke(g, ScenePainter.Rgb(220, 200, 180), 1.3f, fx + 52f, 16f, fx + 52f, 42f);
        p.FillRect(g, ScenePainter.Rgb(40, 36, 42), fx + 12f, 10f, 3f, 4f);

        float sea = 36f + a.Bass * 0.6f;
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(22, 78, 128), W, H, sea, 2.2f + a.Energy, 0.03f, time * 1.3f);
        SceneDraw.Galleon(g, p, W * 0.38f, 42f, 1.18f, time);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(12, 48, 92, 150), W, H, 43f, 1.6f, 0.026f, time * 1.7f);

        // sea creature ridge + birds
        p.Bezier(g, ScenePainter.Rgb(18, 36, 58), 2.2f, W * 0.18f, sea + 2f, W * 0.22f, sea - 5f, W * 0.28f, sea - 4f, W * 0.32f, sea + 2f);
        for (int i = 0; i < 6; i++)
        {
            float x = ScenePainter.Wrap(time * 16f + i * 70f, W);
            float y = 10f + (i % 3) * 3f;
            p.Stroke(g, ScenePainter.Rgb(40, 32, 36), 1f, x, y, x + 3.2f, y - 1.4f);
            p.Stroke(g, ScenePainter.Rgb(40, 32, 36), 1f, x + 3.2f, y - 1.4f, x + 6.2f, y);
        }
        for (int i = 0; i < 16; i++)
        {
            float x = ScenePainter.Wrap(i * 61f + time * 10f, W);
            p.FillEllipse(g, ScenePainter.Rgb(255, 240, 190, ScenePainter.A(40 + 160 * a.Beat * ScenePainter.Hash(i, 9))), x, sea + 2f + (i % 4), 1.3f, 1.3f);
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Martial aura — mesas, lookout, island house, dragon, beam clash
// ---------------------------------------------------------------------------
internal sealed class MartialAuraScene : CinematicScene
{
    public override string Id => "martial-aura";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(18, 12, 32), ScenePainter.Rgb(78, 32, 22));
        SceneDraw.Cloud(g, p, ScenePainter.Rgb(48, 28, 36, 140), W * 0.2f, 8f, 70f, 14f);
        SceneDraw.Cloud(g, p, ScenePainter.Rgb(40, 24, 32, 140), W * 0.62f, 6f, 80f, 16f);

        // mesas
        p.FillRect(g, ScenePainter.Rgb(132, 82, 52), W * 0.04f, 16f, 36f, 28f);
        p.FillRect(g, ScenePainter.Rgb(112, 68, 44), W * 0.08f, 6f, 22f, 16f);
        p.Stroke(g, ScenePainter.Rgb(232, 176, 110), 1.4f, W * 0.08f + 22f, 6f, W * 0.08f + 22f, 22f);
        p.FillEllipse(g, ScenePainter.Rgb(120, 74, 48), W * 0.18f, 18f, 28f, 14f);
        p.FillRect(g, ScenePainter.Rgb(28, 18, 16), 0, 42f, W, 6f);

        SceneDraw.LookoutTower(g, p, W * 0.50f, 42f, 0.95f);

        // island house
        float ix = W * 0.74f;
        p.FillEllipse(g, ScenePainter.Rgb(214, 178, 96), ix, 32f, 70f, 14f);
        SceneDraw.Gable(g, p, ScenePainter.Rgb(150, 96, 58), ScenePainter.Rgb(88, 52, 36), ix + 16f, 38f, 22f, 14f);
        SceneDraw.Palm(g, p, ix + 50f, 38f, 1.5f);

        SceneDraw.Dragon(g, p, W * 0.16f, 14f, time, a.Energy);
        for (int i = 0; i < 7; i++)
        {
            float x = ScenePainter.Wrap(W * 0.12f + i * (W * 0.12f) + time * 4f, W);
            float y = 8f + (i % 3) * 4f;
            p.Glow(g, ScenePainter.Rgb(255, 168, 48), x, y, 2.3f + a.Band(i * 9), 170);
            p.FillEllipse(g, ScenePainter.Rgb(255, 230, 150), x + 1.4f, y + 1.4f, 1.2f, 1.2f);
        }

        // aura fighters + beam clash
        float left = W * 0.26f, right = W * 0.70f, mid = (left + right) * 0.5f;
        p.FillEllipse(g, ScenePainter.Rgb(255, 196, 48, 140), left - 16f, 4f, 36f, 40f);
        p.FillRect(g, ScenePainter.Rgb(36, 24, 14), left, 18f, 8f, 24f);
        p.FillEllipse(g, ScenePainter.Rgb(48, 32, 18), left - 1f, 8f, 10f, 11f);
        p.FillPoly(g, ScenePainter.Rgb(255, 220, 80), SpikyHead(p, left - 4f, 2f), 7);
        p.FillEllipse(g, ScenePainter.Rgb(64, 190, 255, 140), right - 16f, 4f, 36f, 40f);
        p.FillRect(g, ScenePainter.Rgb(16, 24, 40), right, 18f, 8f, 24f);
        p.FillEllipse(g, ScenePainter.Rgb(20, 28, 48), right - 1f, 8f, 10f, 11f);
        p.FillPoly(g, ScenePainter.Rgb(120, 220, 255), SpikyHead(p, right - 4f, 2f), 7);
        float thick = 4.5f + a.Bass * 3f + a.Beat * 2.5f;
        Beam(g, p, ScenePainter.Rgb(255, 214, 72, 235), left + 12f, mid, 25f, thick);
        Beam(g, p, ScenePainter.Rgb(96, 196, 255, 235), right - 2f, mid, 25f, thick);
        p.Glow(g, ScenePainter.Rgb(255, 255, 255), mid, 25f, 9f + a.Beat * 5f, 240);
        p.FillEllipse(g, ScenePainter.Rgb(255, 252, 230), mid - 5f, 20f, 10f, 10f);
        for (int i = 0; i < 6; i++)
        {
            float ang = i * 1.05f + time;
            p.Stroke(g, ScenePainter.Rgb(255, 240, 180, 200), 1.3f, mid, 25f, mid + MathF.Cos(ang) * 12f, 25f + MathF.Sin(ang) * 8f);
        }
        if (a.Beat > 0.3f || a.Bass > 0.4f)
        {
            p.Stroke(g, ScenePainter.Rgb(190, 230, 255, 180), 1.2f, mid, 8f, mid + 6f, 18f);
            p.Stroke(g, ScenePainter.Rgb(190, 230, 255, 180), 1.2f, mid + 6f, 18f, mid - 2f, 28f);
        }
    }

    private static void Beam(Graphics g, ScenePainter p, Color c, float from, float to, float y, float thick)
    {
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(from, y - thick * 0.55f);
        p.Poly[1] = new PointF(to, y - thick * 0.18f);
        p.Poly[2] = new PointF(to, y + thick * 0.18f);
        p.Poly[3] = new PointF(from, y + thick * 0.55f);
        p.FillPoly(g, c, p.Poly, 4);
    }

    private static PointF[] SpikyHead(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 7) p.Poly = new PointF[7];
        p.Poly[0] = new PointF(x, y + 9f);
        p.Poly[1] = new PointF(x + 1.2f, y + 2f);
        p.Poly[2] = new PointF(x + 3.2f, y + 5.5f);
        p.Poly[3] = new PointF(x + 5.2f, y);
        p.Poly[4] = new PointF(x + 7.2f, y + 5.5f);
        p.Poly[5] = new PointF(x + 9.2f, y + 2.2f);
        p.Poly[6] = new PointF(x + 10.5f, y + 9f);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 4. Wisteria breath — shrine, hanging blossoms, water/flame trails
// ---------------------------------------------------------------------------
internal sealed class WisteriaBreathScene : CinematicScene
{
    public override string Id => "wisteria-breath";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(28, 16, 48), ScenePainter.Rgb(22, 32, 56));
        p.Glow(g, ScenePainter.Rgb(230, 226, 255), W * 0.82f, 11f, 8f, 100);
        p.FillEllipse(g, ScenePainter.Rgb(236, 232, 255), W * 0.82f, 7f, 7.4f, 7.4f);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(36, 28, 52), W, H, 30f, 10f, 5, 14);

        float ground = 44f;
        // hanging wisteria stays in the sky band so the shrine and bridge remain readable
        for (int i = 0; i < 14; i++)
        {
            float x = 8f + i * (W / 14.4f);
            float hang = 8f + ScenePainter.Hash(i, 12) * 6f;
            p.Stroke(g, ScenePainter.Rgb(92, 52, 112), 1.2f, x, 0, x + MathF.Sin(time + i) * 1.4f, hang);
            for (int k = 0; k < 5; k++)
            {
                float y = 1.4f + k * (hang / 5.2f);
                float ox = MathF.Sin(time * 1.2f + i + k) * 1.3f;
                var bloom = k % 2 == 0 ? ScenePainter.Rgb(186, 108, 224, 230) : ScenePainter.Rgb(214, 160, 240, 220);
                p.FillEllipse(g, bloom, x + ox - 1.6f, y, 3.2f, 4.0f);
            }
        }

        // water waves sit behind the shrine so the architecture stays readable
        for (int r = 0; r < 3; r++)
        {
            float y = 26f + r * 4.2f;
            for (int i = 0; i < 20; i++)
            {
                float x0 = i * W / 20f, x1 = x0 + W / 20f;
                float yy0 = y + MathF.Sin(x0 * 0.045f + time * 2f + r) * (2.2f + a.Bass * 1.6f);
                float yy1 = y + MathF.Sin(x1 * 0.045f + time * 2f + r) * (2.2f + a.Bass * 1.6f);
                p.Stroke(g, ScenePainter.Rgb(80, 180, 230, 110), 1.3f, x0, yy0, x1, yy1);
            }
        }

        SceneDraw.Pagoda(g, p, ScenePainter.Rgb(132, 86, 88), ScenePainter.Rgb(184, 84, 90), W * 0.10f, ground, 1.75f);
        SceneDraw.Gable(g, p, ScenePainter.Rgb(136, 92, 92), ScenePainter.Rgb(168, 82, 86), W * 0.26f, ground, 36f, 20f);
        p.FillRect(g, ScenePainter.Rgb(255, 206, 120, 220), W * 0.26f + 14f, ground - 13f, 7f, 7f);

        // arched bridge + lanterns
        float bx = W * 0.46f;
        p.Bezier(g, ScenePainter.Rgb(168, 112, 72), 4.2f, bx, ground - 2f, bx + 32f, ground - 24f, bx + 70f, ground - 24f, bx + 104f, ground - 2f);
        p.FillRect(g, ScenePainter.Rgb(64, 128, 158), bx, ground - 1f, 106f, 5f);
        for (int i = 0; i < 5; i++)
        {
            float x = bx + 12f + i * 18f;
            p.Stroke(g, ScenePainter.Rgb(92, 60, 40), 1.4f, x, ground - 20f, x, ground - 6f);
            p.FillRect(g, ScenePainter.Rgb(255, 214, 120), x - 3.2f, ground - 22f, 6.4f, 8f);
            p.Glow(g, ScenePainter.Rgb(255, 206, 100), x, ground - 18f, 4f + a.Energy, 200);
        }
        for (int i = 0; i < 4; i++)
        {
            float x = ScenePainter.Wrap(time * (22f + i * 4f) + i * 90f, W);
            p.Bezier(g, ScenePainter.Rgb(255, 120, 48, ScenePainter.A(100 + 120 * a.Beat)), 1.8f,
                x, 30f, x + 10f, 22f, x + 18f, 34f, x + 28f, 26f);
        }
        p.FillRect(g, ScenePainter.Rgb(18, 22, 32), 0, ground, W, H - ground);
    }
}

// ---------------------------------------------------------------------------
// 5. Beyond the walls — city, titan, scout wires
// ---------------------------------------------------------------------------
internal sealed class BeyondWallsScene : CinematicScene
{
    public override string Id => "beyond-walls";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(48, 18, 22), ScenePainter.Rgb(176, 84, 40));
        float flash = Math.Max(a.Bass, a.Beat);
        if (flash > 0.35f)
            p.FillRect(g, ScenePainter.Rgb(255, 230, 160, ScenePainter.A(30 + 70 * flash)), 0, 0, W, H);

        float ground = 41f;
        // city behind wall
        for (int i = 0; i < 18; i++)
        {
            float x = 6f + i * (W / 19f);
            float h = 8f + ScenePainter.Hash(i, 21) * 12f;
            SceneDraw.Gable(g, p, ScenePainter.Rgb(92, 70, 58), ScenePainter.Rgb(68, 42, 36), x, 28f, 12f, h + 4f);
        }
        p.FillRect(g, ScenePainter.Rgb(78, 58, 50), W * 0.18f, 4f, 8f, 24f);
        p.FillPoly(g, ScenePainter.Rgb(78, 58, 50), Steeple(p, W * 0.18f + 4f, 4f), 3);
        p.FillRect(g, ScenePainter.Rgb(78, 58, 50), W * 0.72f, 6f, 7f, 22f);

        // massive wall
        p.FillRect(g, ScenePainter.Rgb(118, 106, 96), 0, 28f, W, 14f);
        p.Stroke(g, ScenePainter.Rgb(220, 200, 176), 1.3f, 0, 28f, W, 28f);
        for (int i = 0; i < W; i += 12)
            p.FillRect(g, ScenePainter.Rgb(86, 76, 68), i, 25.2f, 7f, 3.4f);
        p.FillRect(g, ScenePainter.Rgb(48, 42, 40), W * 0.46f, 30f, 10f, 11f);
        p.FillRect(g, ScenePainter.Rgb(36, 32, 30), 8f, 32f, 6f, 2.2f);
        p.FillRect(g, ScenePainter.Rgb(36, 32, 30), W - 16f, 32f, 6f, 2.2f);

        SceneDraw.Titan(g, p, W * 0.40f, 32f, 1.22f);
        if (flash > 0.25f)
        {
            p.Stroke(g, ScenePainter.Rgb(255, 220, 90, ScenePainter.A(120 + 120 * flash)), 1.6f, W * 0.52f, 2f, W * 0.50f, 12f);
            p.Stroke(g, ScenePainter.Rgb(255, 220, 90, ScenePainter.A(120 + 120 * flash)), 1.6f, W * 0.50f, 12f, W * 0.54f, 22f);
        }

        // scouts on wires
        for (int i = 0; i < 4; i++)
        {
            float x = ScenePainter.Wrap(time * (28f + i * 6f) + i * 120f, W);
            float y = 10f + i * 3.2f;
            p.Stroke(g, ScenePainter.Rgb(200, 200, 210, 140), 0.8f, x - 18f, y + 8f, x, y);
            p.FillEllipse(g, ScenePainter.Rgb(28, 24, 26), x, y, 3.2f, 4.4f);
            p.FillEllipse(g, ScenePainter.Rgb(220, 220, 230, ScenePainter.A(50 + 80 * a.Energy)), x - 2f, y + 3f, 3f, 2f);
        }
        p.FillRect(g, ScenePainter.Rgb(32, 26, 24), 0, ground, W, H - ground);
    }

    private static PointF[] Steeple(ScenePainter p, float x, float top)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x - 5.5f, top);
        p.Poly[1] = new PointF(x, top - 10f);
        p.Poly[2] = new PointF(x + 5.5f, top);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 6. Spice dunes — worm, citadel, ornithopters
// ---------------------------------------------------------------------------
internal sealed class SpiceDunesScene : CinematicScene
{
    public override string Id => "spice-dunes";
    private struct Dust { public float X, Y, Vx, Size, Phase; }
    private Dust[] _dust = Array.Empty<Dust>();

    protected override void OnResize()
    {
        _dust = new Dust[28];
        for (int i = 0; i < _dust.Length; i++)
            _dust[i] = new Dust
            {
                X = ScenePainter.Hash(i, 71) * W, Y = 10f + ScenePainter.Hash(i, 72) * 28f,
                Vx = 10f + ScenePainter.Hash(i, 73) * 14f, Size = 0.8f + ScenePainter.Hash(i, 74),
                Phase = ScenePainter.Hash(i, 75) * 6.28f
            };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(42, 28, 64), ScenePainter.Rgb(214, 132, 62));
        p.FillEllipse(g, ScenePainter.Rgb(230, 224, 210), W * 0.16f, 6f, 5.4f, 5.4f);
        p.FillEllipse(g, ScenePainter.Rgb(190, 198, 214), W * 0.24f, 10f, 3.4f, 3.4f);
        p.Glow(g, ScenePainter.Rgb(255, 176, 72), W * 0.72f, 14f, 9f, 110);

        // shield wall + citadel
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(92, 64, 48), W, H, 26f, 10f, 4, 12);
        float cx = W * 0.58f;
        if (p.Poly.Length < 5) p.Poly = new PointF[5];
        p.Poly[0] = new PointF(cx, 34f);
        p.Poly[1] = new PointF(cx + 14f, 6f);
        p.Poly[2] = new PointF(cx + 58f, 6f);
        p.Poly[3] = new PointF(cx + 72f, 34f);
        p.FillPoly(g, ScenePainter.Rgb(96, 70, 54), p.Poly, 4);
        p.Stroke(g, ScenePainter.Rgb(232, 186, 120), 1.4f, cx + 58f, 6f, cx + 72f, 34f);
        p.FillRect(g, ScenePainter.Rgb(62, 42, 34), cx + 28f, 14f, 16f, 18f);
        p.FillRect(g, ScenePainter.Rgb(214, 150, 72, 180), cx + 33f, 18f, 5f, 6f);

        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(176, 112, 56), W, H, 30f, 4.4f, 0.016f, time * 0.12f, 40);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(142, 86, 42), W, H, 36f, 3.6f + a.Bass, 0.02f, time * 0.18f, 40);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(112, 66, 32), W, H, 42f, 2.4f, 0.028f, time * 0.24f, 40);

        SceneDraw.Sandworm(g, p, W * 0.18f, 44f, 1.05f, time);
        for (int i = 0; i < 3; i++)
            SceneDraw.Ornithopter(g, p, ScenePainter.Wrap(W * 0.48f + i * 110f + time * (10f + i * 3f), W), 10f + i * 5f, 1.45f, time + i);

        for (int i = 0; i < _dust.Length; i++)
        {
            ref var d = ref _dust[i];
            float x = ScenePainter.Wrap(d.X + time * d.Vx * (0.7f + a.Energy), W);
            float y = d.Y + MathF.Sin(time * 1.4f + d.Phase) * 1.6f;
            var col = i % 3 == 0 ? ScenePainter.Rgb(90, 170, 220, 170) : ScenePainter.Rgb(236, 196, 110, 160);
            p.FillEllipse(g, col, x, y, d.Size, d.Size);
        }
    }
}

// ---------------------------------------------------------------------------
// 7. Cosmic portal — skyline, sling ring, rainbow beam
// ---------------------------------------------------------------------------
internal sealed class CosmicPortalScene : CinematicScene
{
    public override string Id => "cosmic-portal";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(18, 16, 42), ScenePainter.Rgb(48, 28, 72));
        for (int i = 0; i < 36; i++)
            p.FillEllipse(g, ScenePainter.Rgb(230, 230, 255, 140), ScenePainter.Hash(i, 81) * W, ScenePainter.Hash(i, 82) * 28f, 1.3f, 1.3f);

        // rainbow beam
        Color[] hues =
        {
            ScenePainter.Rgb(255, 80, 80, 90), ScenePainter.Rgb(255, 170, 40, 90), ScenePainter.Rgb(255, 230, 70, 90),
            ScenePainter.Rgb(70, 210, 110, 90), ScenePainter.Rgb(70, 150, 255, 90), ScenePainter.Rgb(180, 90, 255, 90)
        };
        for (int i = 0; i < 6; i++)
            p.FillRect(g, hues[i], 10f + i * 2.1f, 0, 2f, H);

        // skyline + slanted tower + bridge
        float ground = 41f;
        for (int i = 0; i < 16; i++)
        {
            float x = 28f + i * (W / 18f);
            float h = 10f + ScenePainter.Hash(i, 84) * 16f;
            p.FillRect(g, ScenePainter.Rgb(36, 42, 68), x, ground - h, 14f, h);
            p.Stroke(g, ScenePainter.Rgb(120, 150, 190), 1f, x + 14f, ground - h, x + 14f, ground);
            p.FillRect(g, ScenePainter.Rgb(255, 214, 120, ScenePainter.A(90 + 90 * a.Band(i * 4))), x + 4f, ground - h + 4f, 2.4f, 2.4f);
        }
        float tx = W * 0.58f;
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(tx, ground);
        p.Poly[1] = new PointF(tx + 6f, 6f);
        p.Poly[2] = new PointF(tx + 28f, 10f);
        p.Poly[3] = new PointF(tx + 32f, ground);
        p.FillPoly(g, ScenePainter.Rgb(48, 62, 96), p.Poly, 4);
        p.Stroke(g, ScenePainter.Rgb(160, 210, 255), 1.4f, tx + 28f, 10f, tx + 32f, ground);
        p.Glow(g, ScenePainter.Rgb(80, 220, 255), tx + 16f, 8f, 4.2f + a.Energy, 200);
        p.Stroke(g, ScenePainter.Rgb(180, 190, 210), 2.2f, W * 0.76f, ground - 14f, W * 0.98f, ground - 14f);
        p.Stroke(g, ScenePainter.Rgb(160, 170, 190), 1.6f, W * 0.80f, ground, W * 0.80f, ground - 18f);
        p.Stroke(g, ScenePainter.Rgb(160, 170, 190), 1.6f, W * 0.94f, ground, W * 0.94f, ground - 18f);

        // sling-ring portal
        float cx = W * 0.34f, cy = 22f;
        p.FillEllipse(g, ScenePainter.Rgb(70, 32, 110, 180), cx - 18f, cy - 18f, 36f, 36f);
        p.Pen.Color = ScenePainter.Rgb(255, 168, 56, 245);
        p.Pen.Width = 3.2f;
        g.DrawEllipse(p.Pen, cx - 19f, cy - 19f, 38f, 38f);
        for (int i = 0; i < 16; i++)
        {
            float ang = time * 2.2f + i * 0.4f;
            float x1 = cx + MathF.Cos(ang) * 19f, y1 = cy + MathF.Sin(ang) * 19f;
            p.Stroke(g, ScenePainter.Rgb(255, 210, 90, 210), 1.5f, x1, y1, x1 + MathF.Cos(ang + 1.2f) * 8f, y1 + MathF.Sin(ang + 1.2f) * 8f);
        }

        // jet
        float jx = ScenePainter.Wrap(time * 36f, W + 40f) - 12f;
        p.FillPoly(g, ScenePainter.Rgb(210, 216, 230), Jet(p, jx, 8f), 4);
        if (a.Beat > 0.3f)
            p.Stroke(g, ScenePainter.Rgb(140, 210, 255, 180), 1.3f, cx + 20f, 6f, cx + 28f, 18f);
        p.FillRect(g, ScenePainter.Rgb(10, 10, 18), 0, ground, W, H - ground);
    }

    private static PointF[] Jet(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(x, y + 3f);
        p.Poly[1] = new PointF(x + 26f, y);
        p.Poly[2] = new PointF(x + 18f, y + 6f);
        p.Poly[3] = new PointF(x + 3f, y + 5.4f);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 8. Neon metropolis — mega-tower, laser eyes, rain
// ---------------------------------------------------------------------------
internal sealed class NeonMetropolisScene : CinematicScene
{
    public override string Id => "neon-metropolis";
    private struct Drop { public float X, Y, Speed; }
    private Drop[] _rain = Array.Empty<Drop>();

    protected override void OnResize()
    {
        _rain = new Drop[40];
        for (int i = 0; i < _rain.Length; i++)
            _rain[i] = new Drop { X = ScenePainter.Hash(i, 91) * W, Y = ScenePainter.Hash(i, 92) * H, Speed = 30f + ScenePainter.Hash(i, 93) * 22f };
    }

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(16, 18, 36), ScenePainter.Rgb(36, 28, 52));
        float ground = 42f;
        for (int i = 0; i < 18; i++)
        {
            float x = i * (W / 18f);
            float h = 14f + ScenePainter.Hash(i, 94) * 16f;
            p.FillRect(g, ScenePainter.Rgb(28, 32, 52), x, ground - h, 16f, h);
            p.Stroke(g, ScenePainter.Rgb(90, 110, 150), 1f, x + 16f, ground - h, x + 16f, ground);
            p.FillRect(g, ScenePainter.Rgb(255, 90, 80, ScenePainter.A(110 + 90 * a.Band(i * 3))), x + 4f, ground - h + 4f, 2.4f, 2.4f);
        }
        // mega-tower
        float tx = W * 0.44f;
        p.FillRect(g, ScenePainter.Rgb(18, 20, 34), tx, 2f, 36f, ground - 2f);
        p.Stroke(g, ScenePainter.Rgb(120, 160, 210), 1.5f, tx + 36f, 2f, tx + 36f, ground);
        for (int i = 0; i < 9; i++)
            p.FillRect(g, ScenePainter.Rgb(120, 200, 255, ScenePainter.A(140 + 80 * a.Band(i * 7))), tx + 8f, 6f + i * 3.6f, 4f, 2.4f);
        p.Glow(g, ScenePainter.Rgb(255, 70, 60), tx + 18f, 3.5f, 3.6f + a.Beat, 210);
        p.FillRect(g, ScenePainter.Rgb(255, 50, 90, 200), tx - 28f, 14f, 22f, 6f);
        p.FillRect(g, ScenePainter.Rgb(50, 210, 255, 190), tx + 42f, 18f, 24f, 5f);

        // caped figure + twin lasers
        float hx = tx + 12f, hy = 4f;
        p.FillEllipse(g, ScenePainter.Rgb(8, 6, 12), hx, hy, 8f, 8f);
        p.FillRect(g, ScenePainter.Rgb(12, 8, 16), hx + 1.4f, hy + 7f, 5.4f, 12f);
        p.FillPoly(g, ScenePainter.Rgb(28, 10, 18), Cape(p, hx, hy + 8f), 4);
        float reach = 70f + a.Beat * 40f;
        p.Stroke(g, ScenePainter.Rgb(255, 48, 48, ScenePainter.A(180 + 70 * a.Beat)), 2.8f, hx + 2.2f, hy + 3.4f, hx - reach, hy + 14f);
        p.Stroke(g, ScenePainter.Rgb(255, 48, 48, ScenePainter.A(180 + 70 * a.Beat)), 2.8f, hx + 5.6f, hy + 3.4f, hx + reach, hy + 16f);

        for (int i = 0; i < 3; i++)
        {
            float x = W * (0.18f + i * 0.3f) + MathF.Sin(time * 0.6f + i) * 24f;
            p.Stroke(g, ScenePainter.Rgb(220, 230, 255, 45), 7f, x, H, x + 16f, 0);
        }
        for (int i = 0; i < _rain.Length; i++)
        {
            ref var d = ref _rain[i];
            float y = (d.Y + time * d.Speed) % (H + 6f);
            p.Stroke(g, ScenePainter.Rgb(160, 190, 220, 90), 1f, d.X, y, d.X - 1.3f, y + 4.6f);
        }
        p.FillRect(g, ScenePainter.Rgb(12, 14, 26), 0, ground, W, H - ground);
        p.FillRect(g, ScenePainter.Rgb(40, 70, 110, 50), 0, ground, W, 2.4f);
    }

    private static PointF[] Cape(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(x + 1f, y);
        p.Poly[1] = new PointF(x - 8f, y + 14f);
        p.Poly[2] = new PointF(x + 12f, y + 14f);
        p.Poly[3] = new PointF(x + 6f, y);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 9. Mana sky — town, floating citadel, rune circles, rift
// ---------------------------------------------------------------------------
internal sealed class ManaSkyScene : CinematicScene
{
    public override string Id => "mana-sky";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(92, 168, 230), ScenePainter.Rgb(186, 220, 160));
        p.Glow(g, ScenePainter.Rgb(255, 236, 170), W * 0.18f, 10f, 8f, 100);
        SceneDraw.Cloud(g, p, ScenePainter.Rgb(240, 248, 255, 140), W * 0.4f, 8f, 60f, 12f);

        // mana disaster rift
        for (int i = 0; i < 18; i++)
        {
            float x0 = i * W / 18f, x1 = x0 + W / 18f;
            float y0 = 8f + MathF.Sin(x0 * 0.03f + time) * 3f;
            float y1 = 8f + MathF.Sin(x1 * 0.03f + time) * 3f;
            p.Stroke(g, ScenePainter.Rgb(120, 220, 255, 140), 2.2f, x0, y0, x1, y1);
            p.Stroke(g, ScenePainter.Rgb(180, 120, 255, 110), 1.3f, x0, y0 + 2.4f, x1, y1 + 2.4f);
        }

        SceneDraw.Ridge(g, p, ScenePainter.Rgb(86, 140, 92), W, H, 32f, 8f, 4, 14);
        float ground = 42f;
        // town
        for (int i = 0; i < 6; i++)
            SceneDraw.Gable(g, p, ScenePainter.Rgb(186, 166, 136), ScenePainter.Rgb(124, 76, 52), W * 0.06f + i * 26f, ground, 22f, 16f);
        p.FillRect(g, ScenePainter.Rgb(148, 134, 118), W * 0.24f, ground - 36f, 12f, 36f);
        p.FillPoly(g, ScenePainter.Rgb(104, 82, 66), Roof(p, W * 0.24f + 6f, ground - 36f), 3);
        p.Bezier(g, ScenePainter.Rgb(92, 78, 64), 2.4f, W * 0.38f, ground, W * 0.43f, ground - 14f, W * 0.50f, ground - 14f, W * 0.55f, ground);
        // windmill
        float wx = W * 0.58f;
        p.FillRect(g, ScenePainter.Rgb(196, 176, 146), wx, ground - 30f, 9f, 30f);
        p.Stroke(g, ScenePainter.Rgb(52, 42, 34), 2f, wx + 4.5f, ground - 30f, wx + 4.5f + MathF.Cos(time) * 16f, ground - 30f + MathF.Sin(time) * 16f);
        p.Stroke(g, ScenePainter.Rgb(52, 42, 34), 2f, wx + 4.5f, ground - 30f, wx + 4.5f - MathF.Sin(time) * 16f, ground - 30f + MathF.Cos(time) * 16f);

        // floating citadel
        float fx = W * 0.68f, fy = 20f + MathF.Sin(time * 0.4f) * 1.2f;
        p.FillRect(g, ScenePainter.Rgb(188, 194, 210), fx, fy, 68f, 16f);
        p.FillRect(g, ScenePainter.Rgb(148, 154, 172), fx + 8f, fy - 20f, 14f, 20f);
        p.FillRect(g, ScenePainter.Rgb(148, 154, 172), fx + 42f, fy - 24f, 14f, 24f);
        p.Stroke(g, ScenePainter.Rgb(240, 244, 255), 1.3f, fx + 52f, fy, fx + 52f, fy + 14f);
        p.FillEllipse(g, ScenePainter.Rgb(220, 230, 240, 120), fx - 8f, fy + 10f, 68f, 10f);

        SceneDraw.MagicCircle(g, p, W * 0.20f, 18f, 16f, ScenePainter.Rgb(40, 140, 220), a.Bass);
        SceneDraw.MagicCircle(g, p, W * 0.46f, 14f, 18f, ScenePainter.Rgb(210, 150, 40), a.Energy);
        SceneDraw.MagicCircle(g, p, W * 0.62f, 22f, 14f, ScenePainter.Rgb(40, 150, 210), a.Beat);

        for (int i = 0; i < 18; i++)
        {
            float x = ScenePainter.Wrap(ScenePainter.Hash(i, 101) * W + time * 6f, W);
            float y = 10f + ScenePainter.Hash(i, 102) * 24f;
            p.Glow(g, ScenePainter.Rgb(255, 220, 140), x, y, 1.2f, ScenePainter.A(70 + 110 * a.Energy));
        }
        p.FillRect(g, ScenePainter.Rgb(64, 112, 62), 0, ground, W, H - ground);
    }

    private static PointF[] Roof(ScenePainter p, float x, float top)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x - 7f, top);
        p.Poly[1] = new PointF(x, top - 10f);
        p.Poly[2] = new PointF(x + 7f, top);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 10. Grimoire storm — castle, demon skull, floating books, clash
// ---------------------------------------------------------------------------
internal sealed class GrimoireStormScene : CinematicScene
{
    public override string Id => "grimoire-storm";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(28, 16, 32), ScenePainter.Rgb(78, 24, 32));
        SceneDraw.Cloud(g, p, ScenePainter.Rgb(56, 24, 32, 150), W * 0.2f, 6f, 80f, 14f);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(42, 28, 34), W, H, 30f, 10f, 6, 14);

        // castle
        float cx = W * 0.36f, ground = 42f;
        p.FillRect(g, ScenePainter.Rgb(118, 102, 108), cx, ground - 22f, 64f, 22f);
        p.FillRect(g, ScenePainter.Rgb(96, 82, 90), cx + 6f, ground - 36f, 12f, 16f);
        p.FillRect(g, ScenePainter.Rgb(96, 82, 90), cx + 44f, ground - 38f, 12f, 18f);
        p.FillPoly(g, ScenePainter.Rgb(64, 48, 56), Roof(p, cx + 12f, ground - 36f), 3);
        p.FillPoly(g, ScenePainter.Rgb(64, 48, 56), Roof(p, cx + 50f, ground - 38f), 3);
        p.Stroke(g, ScenePainter.Rgb(230, 200, 170), 1.3f, cx + 64f, ground - 22f, cx + 64f, ground);
        p.FillRect(g, ScenePainter.Rgb(40, 28, 32), cx + 26f, ground - 14f, 10f, 14f);
        p.FillRect(g, ScenePainter.Rgb(255, 196, 90, 180), cx + 14f, ground - 16f, 4f, 4f);

        // demon skull
        float sx = W * 0.70f;
        p.FillEllipse(g, ScenePainter.Rgb(168, 150, 142), sx, 8f, 48f, 34f);
        p.FillEllipse(g, ScenePainter.Rgb(24, 12, 14), sx + 10f, 18f, 9f, 10f);
        p.FillEllipse(g, ScenePainter.Rgb(24, 12, 14), sx + 28f, 18f, 9f, 10f);
        p.FillPoly(g, ScenePainter.Rgb(148, 128, 120), Horn(p, sx + 4f, 14f, -1), 3);
        p.FillPoly(g, ScenePainter.Rgb(148, 128, 120), Horn(p, sx + 42f, 14f, 1), 3);
        p.FillRect(g, ScenePainter.Rgb(48, 28, 28), sx + 18f, 32f, 14f, 5f);

        Color[] covers = { ScenePainter.Rgb(92, 18, 24), ScenePainter.Rgb(18, 96, 52), ScenePainter.Rgb(132, 92, 24), ScenePainter.Rgb(52, 24, 72) };
        Color[] glows = { ScenePainter.Rgb(255, 72, 80), ScenePainter.Rgb(80, 240, 140), ScenePainter.Rgb(255, 220, 90), ScenePainter.Rgb(200, 120, 255) };
        for (int i = 0; i < 4; i++)
        {
            float x = W * 0.08f + i * (W * 0.16f);
            float y = 8f + MathF.Sin(time * 1.3f + i) * 2.2f;
            SceneDraw.Grimoire(g, p, x, y, 1.55f, covers[i], glows[i]);
        }

        for (int i = 0; i < 4; i++)
        {
            float x = ScenePainter.Wrap(time * (26f + i * 5f) + i * 70f, W);
            p.Stroke(g, ScenePainter.Rgb(12, 6, 8, 200), 2.2f, x, 28f, x + 22f, 20f - a.Bass * 4f);
            p.Stroke(g, ScenePainter.Rgb(220, 40, 50, 180), 1.1f, x, 28f, x + 22f, 20f - a.Bass * 4f);
            p.Bezier(g, ScenePainter.Rgb(40, 200, 110, ScenePainter.A(100 + 100 * a.Beat)), 1.6f,
                x + 10f, 18f, x + 18f, 12f, x + 26f, 22f, x + 34f, 16f);
        }
        p.FillRect(g, ScenePainter.Rgb(16, 10, 14), 0, ground, W, H - ground);
    }

    private static PointF[] Roof(ScenePainter p, float x, float top)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x - 8f, top);
        p.Poly[1] = new PointF(x, top - 10f);
        p.Poly[2] = new PointF(x + 8f, top);
        return p.Poly;
    }

    private static PointF[] Horn(ScenePainter p, float x, float y, int dir)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x, y);
        p.Poly[1] = new PointF(x + dir * 12f, y - 14f);
        p.Poly[2] = new PointF(x + dir * 4f, y + 3f);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 11. Heroic dawn — H academy, monorail, quirk spectacle
// ---------------------------------------------------------------------------
internal sealed class HeroicDawnScene : CinematicScene
{
    public override string Id => "heroic-dawn";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(70, 140, 220), ScenePainter.Rgb(255, 176, 92));
        p.Glow(g, ScenePainter.Rgb(255, 220, 120), W * 0.5f, 26f, 14f + a.Energy * 3f, 130);
        p.FillEllipse(g, ScenePainter.Rgb(255, 236, 170), W * 0.5f - 7f, 18f, 14f, 14f);
        for (int i = 0; i < 10; i++)
        {
            float ang = -0.9f + i * 0.18f;
            p.Stroke(g, ScenePainter.Rgb(255, 230, 150, 50), 1.2f, W * 0.5f, 26f, W * 0.5f + MathF.Cos(ang) * 80f, 26f + MathF.Sin(ang) * 30f);
        }

        float ground = 42f;
        // H-shaped academy
        float hx = W * 0.38f;
        p.FillRect(g, ScenePainter.Rgb(48, 96, 132), hx, 4f, 14f, ground - 4f);
        p.FillRect(g, ScenePainter.Rgb(48, 96, 132), hx + 36f, 4f, 14f, ground - 4f);
        p.FillRect(g, ScenePainter.Rgb(72, 132, 168), hx + 14f, ground - 24f, 22f, 10f);
        p.Stroke(g, ScenePainter.Rgb(220, 240, 255), 1.4f, hx + 50f, 4f, hx + 50f, ground);
        for (int r = 0; r < 7; r++)
            for (int c = 0; c < 2; c++)
                p.FillRect(g, ScenePainter.Rgb(230, 246, 255, 200), hx + 3.5f + c * 36f, 8f + r * 4.4f, 5f, 2.6f);

        for (int i = 0; i < 10; i++)
        {
            float x = 8f + i * (W / 12f);
            if (x > hx - 10f && x < hx + 58f) continue;
            p.FillRect(g, ScenePainter.Rgb(64, 84, 104), x, ground - 16f - (i % 3) * 5f, 16f, 16f + (i % 3) * 5f);
        }
        // monorail
        p.Stroke(g, ScenePainter.Rgb(70, 78, 92), 2.2f, 0, ground - 12f, W, ground - 12f);
        float mx = ScenePainter.Wrap(time * 28f, W);
        p.FillRect(g, ScenePainter.Rgb(230, 64, 64), mx, ground - 17f, 28f, 6f);

        // blossom trees
        for (int i = 0; i < 6; i++)
        {
            float x = 20f + i * (W / 7f);
            p.FillRect(g, ScenePainter.Rgb(72, 48, 36), x, ground - 12f, 2.4f, 12f);
            p.FillEllipse(g, ScenePainter.Rgb(255, 160, 186, 220), x - 8f, ground - 22f, 18f, 12f);
        }

        for (int i = 0; i < 6; i++)
        {
            float x = ScenePainter.Wrap(time * (24f + i * 4f) + i * 70f, W);
            p.Stroke(g, ScenePainter.Rgb(60, 230, 140, ScenePainter.A(90 + 120 * a.Beat)), 1.6f, x, 14f + i, x + 18f, 18f + i);
        }
        // ice spire + fire wave
        p.FillPoly(g, ScenePainter.Rgb(170, 230, 255, 200), Ice(p, W * 0.22f, ground), 3);
        p.Bezier(g, ScenePainter.Rgb(255, 110, 40, ScenePainter.A(120 + 100 * a.Bass)), 2.2f,
            W * 0.70f, ground - 2f, W * 0.76f, ground - 14f, W * 0.84f, ground - 6f, W * 0.90f, ground - 12f);
        p.FillRect(g, ScenePainter.Rgb(36, 52, 42), 0, ground, W, H - ground);
    }

    private static PointF[] Ice(ScenePainter p, float x, float ground)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x - 10f, ground);
        p.Poly[1] = new PointF(x, ground - 32f);
        p.Poly[2] = new PointF(x + 10f, ground);
        return p.Poly;
    }
}

// ---------------------------------------------------------------------------
// 12. Blood moon alley — rooftops, power lines, blood moon, sparks
// ---------------------------------------------------------------------------
internal sealed class BloodMoonAlleyScene : CinematicScene
{
    public override string Id => "blood-moon-alley";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(22, 6, 10), ScenePainter.Rgb(78, 22, 16));
        p.Glow(g, ScenePainter.Rgb(230, 48, 42), W * 0.74f, 16f, 18f + a.Bass * 2f, 170);
        p.FillEllipse(g, ScenePainter.Rgb(196, 36, 40), W * 0.74f - 15f, 2f, 30f, 30f);
        p.FillEllipse(g, ScenePainter.Rgb(120, 16, 20, 90), W * 0.74f - 8f, 8f, 10f, 8f);

        float ground = 42f;
        for (int i = 0; i < 12; i++)
        {
            float x = i * (W / 12f);
            float h = 16f + ScenePainter.Hash(i, 126) * 16f;
            p.FillRect(g, ScenePainter.Rgb(28, 16, 18), x, ground - h, 18f, h);
            p.Stroke(g, ScenePainter.Rgb(90, 48, 42), 1f, x + 18f, ground - h, x + 18f, ground);
            p.FillRect(g, ScenePainter.Rgb(255, 186, 80, ScenePainter.A(120 + 90 * a.Band(i * 5))), x + 4f, ground - h + 5f, 3.2f, 3.2f);
            if (i % 3 == 0)
                p.FillRect(g, ScenePainter.Rgb(255, 70, 90, 210), x + 12f, ground - h + 3f, 3.2f, 12f);
        }
        // convenience store glow
        p.FillRect(g, ScenePainter.Rgb(56, 36, 24), W * 0.16f, ground - 16f, 32f, 16f);
        p.FillRect(g, ScenePainter.Rgb(255, 220, 130, 210), W * 0.16f + 3f, ground - 13f, 24f, 8f);
        p.FillRect(g, ScenePainter.Rgb(40, 90, 140), W * 0.16f + 28f, ground - 14f, 5f, 12f);

        for (int i = 0; i < 7; i++)
        {
            float x = 20f + i * (W / 7.4f);
            SceneDraw.PowerPole(g, p, x, ground);
            if (i < 6)
            {
                float x2 = 20f + (i + 1) * (W / 7.4f);
                p.Bezier(g, ScenePainter.Rgb(12, 8, 10), 1.4f, x, ground - 31f, (x + x2) * 0.5f, ground - 24f, x2, ground - 31f, x2, ground - 31f);
                p.Bezier(g, ScenePainter.Rgb(12, 8, 10), 1.4f, x, ground - 27f, (x + x2) * 0.5f, ground - 21f, x2, ground - 27f, x2, ground - 27f);
            }
        }

        for (int i = 0; i < 16; i++)
        {
            float x = ScenePainter.Wrap(time * (30f + i) + i * 40f, W);
            float y = 18f + (i % 5) * 4f;
            p.Stroke(g, ScenePainter.Rgb(255, 160, 48, ScenePainter.A(80 + 140 * a.Beat)), 1.2f, x, y, x + 5f, y - 2f);
            p.Stroke(g, ScenePainter.Rgb(220, 40, 40, 140), 1.1f, x - 8f, y + 6f, x + 10f, y + 4f);
        }
        p.FillRect(g, ScenePainter.Rgb(14, 8, 10), 0, ground, W, H - ground);
    }
}

// ---------------------------------------------------------------------------
// 13. Floating castle — tiered fortress, islands, sword arcs
// ---------------------------------------------------------------------------
internal sealed class FloatingCastleScene : CinematicScene
{
    public override string Id => "floating-castle";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(70, 150, 210), ScenePainter.Rgb(196, 224, 240));
        for (int i = 0; i < 7; i++)
            SceneDraw.Cloud(g, p, ScenePainter.Rgb(240, 248, 255, 140), ScenePainter.Wrap(time * (4f + i) + i * 120f, W + 60f) - 20f, 28f + (i % 3) * 3f, 56f, 12f);

        // flanking islands
        p.FillEllipse(g, ScenePainter.Rgb(62, 104, 112), W * 0.08f, 28f, 56f, 12f);
        p.FillRect(g, ScenePainter.Rgb(78, 118, 126), W * 0.08f + 18f, 16f, 14f, 16f);
        p.FillEllipse(g, ScenePainter.Rgb(62, 104, 112), W * 0.78f, 30f, 52f, 11f);

        SceneDraw.FloatingFortress(g, p, W * 0.50f, 28f + MathF.Sin(time * 0.35f) * 1.1f, 1.02f);

        float dissolve = a.Beat;
        for (int i = 0; i < 12; i++)
        {
            float x = ScenePainter.Wrap(ScenePainter.Hash(i, 131) * W + time * 8f, W);
            float y = 10f + ScenePainter.Hash(i, 132) * 24f;
            float sz = (1.6f + ScenePainter.Hash(i, 133)) * (1f - 0.4f * dissolve);
            if (p.Poly.Length < 4) p.Poly = new PointF[4];
            p.Poly[0] = new PointF(x, y - sz);
            p.Poly[1] = new PointF(x + sz * 0.7f, y);
            p.Poly[2] = new PointF(x, y + sz);
            p.Poly[3] = new PointF(x - sz * 0.7f, y);
            p.FillPoly(g, ScenePainter.Rgb(180, 240, 255, ScenePainter.A(160 - 70 * dissolve)), p.Poly, 4);
        }

        float t1 = ScenePainter.Wrap(time * 34f, W + 40f) - 16f;
        p.Bezier(g, ScenePainter.Rgb(80, 210, 255, 200), 2f, t1, 12f, t1 + 16f, 8f, t1 + 28f, 28f, t1 + 40f, 22f);
        p.Bezier(g, ScenePainter.Rgb(40, 90, 200, 210), 2f, t1 + 8f, 30f, t1 + 20f, 34f, t1 + 32f, 14f, t1 + 46f, 18f);
    }
}

// ---------------------------------------------------------------------------
// 14. Shadow monarch — Seoul skyline, dungeon gate, shadow army
// ---------------------------------------------------------------------------
internal sealed class ShadowMonarchScene : CinematicScene
{
    public override string Id => "shadow-monarch";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(22, 16, 48), ScenePainter.Rgb(56, 28, 84));
        float ground = 43f;
        for (int i = 0; i < 14; i++)
        {
            float x = i * (W / 14f);
            float h = 14f + ScenePainter.Hash(i, 140) * 16f;
            p.FillRect(g, ScenePainter.Rgb(36, 32, 62), x, ground - h, 16f, h);
            p.Stroke(g, ScenePainter.Rgb(110, 120, 180), 1f, x + 16f, ground - h, x + 16f, ground);
        }
        // tapered observation tower
        float tx = W * 0.16f;
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(tx, ground);
        p.Poly[1] = new PointF(tx + 5f, 6f);
        p.Poly[2] = new PointF(tx + 14f, 6f);
        p.Poly[3] = new PointF(tx + 20f, ground);
        p.FillPoly(g, ScenePainter.Rgb(48, 44, 82), p.Poly, 4);
        p.Stroke(g, ScenePainter.Rgb(170, 180, 230), 1.3f, tx + 14f, 6f, tx + 20f, ground);
        p.FillEllipse(g, ScenePainter.Rgb(90, 86, 140), tx + 3f, 2f, 14f, 7f);

        // dungeon gate
        float gx = W * 0.58f, gy = 18f;
        p.FillEllipse(g, ScenePainter.Rgb(40, 30, 90, 160), gx - 22f, gy - 16f, 44f, 36f);
        p.Pen.Color = ScenePainter.Rgb(120, 180, 255, 240);
        p.Pen.Width = 2.6f;
        g.DrawEllipse(p.Pen, gx - 24f, gy - 18f, 48f, 38f);
        p.Pen.Color = ScenePainter.Rgb(200, 120, 255, 220);
        g.DrawEllipse(p.Pen, gx - 16f, gy - 12f, 32f, 26f);
        p.Glow(g, ScenePainter.Rgb(140, 180, 255), gx, gy, 7f + a.Bass * 3f, 180);

        // shadow army
        for (int i = 0; i < 6; i++)
            SceneDraw.ShadowKnight(g, p, W * 0.28f + i * 28f, ground, 1.02f, false);
        SceneDraw.ShadowKnight(g, p, W * 0.28f + 2 * 28f, ground, 1.12f, true);

        for (int i = 0; i < 10; i++)
        {
            float x = (i + 0.5f) * W / 10f;
            float h = 8f + 12f * a.Band(i * 6);
            var col = i % 2 == 0 ? ScenePainter.Rgb(70, 90, 255, 150) : ScenePainter.Rgb(150, 70, 230, 150);
            p.FillEllipse(g, col, x - 3.4f, ground - h, 6.8f, h);
        }
        p.FillRect(g, ScenePainter.Rgb(10, 8, 18), 0, ground, W, H - ground);
    }
}

// ---------------------------------------------------------------------------
// 15. Ink sword qi — shan-shui landscape, pavilion, flying swords
// ---------------------------------------------------------------------------
internal sealed class InkSwordQiScene : CinematicScene
{
    public override string Id => "ink-sword-qi";

    public override void Draw(Graphics g, ScenePainter p, SceneAudio a, float time)
    {
        p.Sky(g, W, H, ScenePainter.Rgb(220, 222, 216), ScenePainter.Rgb(176, 182, 174));
        SceneDraw.Karst(g, p, ScenePainter.Rgb(168, 172, 166, 180), W * 0.02f, 36f, 120f, 32f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(120, 128, 122, 210), W * 0.24f, 38f, 150f, 36f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(72, 80, 76, 230), W * 0.50f, 40f, 140f, 34f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(28, 34, 32), W * 0.74f, 42f, 130f, 30f);
        for (int i = 0; i < 10; i++)
        {
            float x = W * 0.26f + i * 12f;
            p.Stroke(g, ScenePainter.Rgb(48, 54, 50, 90), 1.1f, x, 14f + (i % 3) * 3f, x + 8f, 28f);
        }

        float ground = 43f;
        p.FillRect(g, ScenePainter.Rgb(176, 184, 178), 0, 34f, W, 10f);
        // pavilion
        float px = W * 0.18f;
        p.FillRect(g, ScenePainter.Rgb(42, 36, 32), px, ground - 18f, 34f, 16f);
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(px - 8f, ground - 18f);
        p.Poly[1] = new PointF(px + 17f, ground - 32f);
        p.Poly[2] = new PointF(px + 42f, ground - 18f);
        p.Poly[3] = new PointF(px + 17f, ground - 14f);
        p.FillPoly(g, ScenePainter.Rgb(28, 24, 22), p.Poly, 4);
        // bridge
        p.Bezier(g, ScenePainter.Rgb(28, 24, 22), 3.2f, W * 0.36f, ground - 1f, W * 0.43f, ground - 18f, W * 0.52f, ground - 18f, W * 0.60f, ground - 1f);
        // sampan
        float bx = ScenePainter.Wrap(W * 0.62f + MathF.Sin(time * 0.3f) * 8f, W);
        p.FillEllipse(g, ScenePainter.Rgb(32, 28, 26), bx, 36f, 24f, 6f);
        p.Stroke(g, ScenePainter.Rgb(32, 28, 26), 1.4f, bx + 12f, 36f, bx + 12f, 26f);
        p.FillPoly(g, ScenePainter.Rgb(48, 42, 36), Sail(p, bx + 12f, 27f), 3);

        SceneDraw.Pine(g, p, W * 0.10f, ground, 2.1f);
        SceneDraw.Pine(g, p, W * 0.34f, ground, 1.8f);
        SceneDraw.Pine(g, p, W * 0.88f, ground, 2.0f);

        for (int i = 0; i < 5; i++)
        {
            float x = ScenePainter.Wrap(time * (26f + i * 5f) + i * 90f, W + 40f) - 16f;
            float y = 12f + i * 4.4f;
            var edge = i % 2 == 0 ? ScenePainter.Rgb(40, 160, 120, ScenePainter.A(130 + 90 * a.Beat))
                                  : ScenePainter.Rgb(210, 170, 60, ScenePainter.A(130 + 90 * a.Energy));
            p.Stroke(g, ScenePainter.Rgb(28, 30, 30, 180), 2.2f, x, y, x + 28f + a.Bass * 8f, y - 6f);
            p.Stroke(g, edge, 1.1f, x, y, x + 28f + a.Bass * 8f, y - 6f);
        }

        for (int i = 0; i < 4; i++)
        {
            float cx = 40f + i * (W / 4.4f);
            float rad = 4f + ((time * 8f + i * 7f) % 10f) + a.Bass * 2f;
            p.Pen.Color = ScenePainter.Rgb(30, 34, 34, 90);
            p.Pen.Width = 1.1f;
            g.DrawEllipse(p.Pen, cx - rad, 36f - rad * 0.3f, rad * 2f, rad * 0.6f);
        }

        // seal stamp
        p.FillRect(g, ScenePainter.Rgb(168, 36, 36, 200), W - 14f, H - 12f, 8f, 8f);
        p.FillRect(g, ScenePainter.Rgb(220, 200, 190, 80), W - 12.4f, H - 10.4f, 4.8f, 4.8f);
        p.FillRect(g, ScenePainter.Rgb(28, 32, 30), 0, ground, W, H - ground);
    }

    private static PointF[] Sail(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x, y);
        p.Poly[1] = new PointF(x + 10f, y + 8f);
        p.Poly[2] = new PointF(x, y + 9f);
        return p.Poly;
    }
}
