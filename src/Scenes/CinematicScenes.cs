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

        float ground = 40f;
        // Hokage monument cliff
        float cliffX = W * 0.06f, cliffW = Math.Max(70f, W * 0.18f);
        if (p.Poly.Length < 6) p.Poly = new PointF[6];
        p.Poly[0] = new PointF(cliffX, ground);
        p.Poly[1] = new PointF(cliffX + 6f, 14f);
        p.Poly[2] = new PointF(cliffX + cliffW * 0.55f, 10f);
        p.Poly[3] = new PointF(cliffX + cliffW, 16f);
        p.Poly[4] = new PointF(cliffX + cliffW + 4f, ground);
        p.FillPoly(g, ScenePainter.Rgb(92, 68, 52), p.Poly, 5);
        p.FillRect(g, ScenePainter.Rgb(214, 132, 72, 70), cliffX + cliffW - 5f, 12f, 4f, ground - 12f);
        for (int i = 0; i < 6; i++)
            SceneDraw.Face(g, p, ScenePainter.Rgb(120, 92, 72), ScenePainter.Rgb(232, 164, 96),
                cliffX + 10f + (i % 3) * 16f, 16f + (i / 3) * 10f, 0.95f, i % 3);

        // Hidden village
        float vx = W * 0.30f;
        p.FillEllipse(g, ScenePainter.Rgb(78, 52, 40), vx + 28f, ground - 16f, 16f, 10f);
        p.FillRect(g, ScenePainter.Rgb(70, 46, 36), vx + 32f, ground - 20f, 8f, 8f);
        SceneDraw.Pagoda(g, p, ScenePainter.Rgb(58, 40, 32), ScenePainter.Rgb(92, 48, 36), vx + 48f, ground, 0.85f);
        SceneDraw.Torii(g, p, ScenePainter.Rgb(168, 42, 36), vx - 4f, ground, 0.85f);
        for (int i = 0; i < 7; i++)
        {
            float x = vx + 8f + i * 11f;
            SceneDraw.Gable(g, p, ScenePainter.Rgb(64, 44, 36), ScenePainter.Rgb(88, 42, 32), x, ground, 9f, 8f + (i % 3));
            p.FillRect(g, ScenePainter.Rgb(255, 196, 92, ScenePainter.A(90 + 80 * a.Band(i * 6))), x + 3f, ground - 6f, 1.6f, 1.6f);
        }
        p.FillRect(g, ScenePainter.Rgb(48, 34, 28), vx + 22f, ground - 24f, 2.2f, 24f);

        // Valley of the End
        float valley = W * 0.68f;
        p.FillRect(g, ScenePainter.Rgb(36, 48, 62), valley, 22f, W - valley, ground - 22f);
        SceneDraw.Waterfall(g, p, valley + (W - valley) * 0.42f, 16f, ground - 1f, 7f, time, a.Bass);
        SceneDraw.ShinobiStatue(g, p, ScenePainter.Rgb(108, 96, 88), ScenePainter.Rgb(214, 150, 96), valley + 8f, ground, 0.95f, true, true);
        SceneDraw.ShinobiStatue(g, p, ScenePainter.Rgb(96, 88, 84), ScenePainter.Rgb(196, 140, 92), W - 28f, ground, 0.95f, false, false);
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
        p.Poly[0] = new PointF(0, 40f);
        p.Poly[1] = new PointF(18f, 12f);
        p.Poly[2] = new PointF(42f, 18f);
        p.Poly[3] = new PointF(58f, 40f);
        p.FillPoly(g, ScenePainter.Rgb(132, 52, 42), p.Poly, 4);
        p.FillRect(g, ScenePainter.Rgb(168, 72, 52), 8f, 20f, 10f, 18f);

        // tropical island + lighthouse
        float ix = W * 0.38f;
        p.FillEllipse(g, ScenePainter.Rgb(196, 164, 92), ix, 32f, 46f, 10f);
        SceneDraw.Palm(g, p, ix + 8f, 34f, 1f);
        SceneDraw.Palm(g, p, ix + 28f, 34f, 0.85f);
        p.FillRect(g, ScenePainter.Rgb(220, 214, 200), ix + 18f, 20f, 3.2f, 14f);
        p.FillEllipse(g, ScenePainter.Rgb(255, 220, 120, ScenePainter.A(120 + 80 * a.Beat)), ix + 17.4f, 18.2f, 4.4f, 3.2f);
        p.Stroke(g, ScenePainter.Rgb(90, 70, 50), 1f, ix + 36f, 34f, ix + 36f, 24f);
        p.FillEllipse(g, ScenePainter.Rgb(180, 180, 180), ix + 33.5f, 22f, 5.5f, 5.5f);

        // sea fortress
        float fx = W * 0.78f;
        p.FillRect(g, ScenePainter.Rgb(72, 64, 70), fx, 24f, 28f, 16f);
        p.FillRect(g, ScenePainter.Rgb(58, 52, 58), fx + 4f, 16f, 8f, 10f);
        p.FillRect(g, ScenePainter.Rgb(58, 52, 58), fx + 16f, 14f, 8f, 12f);
        p.FillRect(g, ScenePainter.Rgb(40, 36, 42), fx + 7f, 18f, 2f, 3f);

        float sea = 34f + a.Bass;
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(22, 78, 128), W, H, sea, 2.6f + a.Energy * 1.5f, 0.03f, time * 1.3f);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(12, 48, 92), W, H, sea + 6f, 2.4f, 0.026f, time * 1.7f);
        SceneDraw.Galleon(g, p, W * 0.46f, sea + 5f, 1.05f, time);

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
        p.FillRect(g, ScenePainter.Rgb(92, 58, 40), W * 0.08f, 26f, 18f, 16f);
        p.FillRect(g, ScenePainter.Rgb(78, 48, 34), W * 0.12f, 18f, 10f, 10f);
        p.FillEllipse(g, ScenePainter.Rgb(70, 46, 34), W * 0.22f, 22f, 14f, 8f);
        p.FillRect(g, ScenePainter.Rgb(28, 18, 16), 0, 40f, W, 8f);

        SceneDraw.LookoutTower(g, p, W * 0.48f, 40f, 1f);

        // island house
        float ix = W * 0.78f;
        p.FillEllipse(g, ScenePainter.Rgb(196, 164, 88), ix, 34f, 42f, 9f);
        SceneDraw.Gable(g, p, ScenePainter.Rgb(120, 78, 48), ScenePainter.Rgb(72, 48, 36), ix + 12f, 36f, 12f, 8f);
        SceneDraw.Palm(g, p, ix + 30f, 36f, 0.9f);

        SceneDraw.Dragon(g, p, W * 0.18f, 12f, time, a.Energy);
        for (int i = 0; i < 7; i++)
        {
            float x = ScenePainter.Wrap(W * 0.12f + i * (W * 0.12f) + time * 4f, W);
            float y = 8f + (i % 3) * 4f;
            p.Glow(g, ScenePainter.Rgb(255, 168, 48), x, y, 2.3f + a.Band(i * 9), 170);
            p.FillEllipse(g, ScenePainter.Rgb(255, 230, 150), x + 1.4f, y + 1.4f, 1.2f, 1.2f);
        }

        // aura fighters + beam clash
        float left = W * 0.30f, right = W * 0.66f, mid = (left + right) * 0.5f;
        p.FillEllipse(g, ScenePainter.Rgb(255, 196, 48, 90), left - 6f, 18f, 14f, 22f);
        p.FillRect(g, ScenePainter.Rgb(40, 28, 18), left, 26f, 3.2f, 14f);
        p.FillPoly(g, ScenePainter.Rgb(255, 210, 70), SpikyHead(p, left - 1f, 20f), 7);
        p.FillEllipse(g, ScenePainter.Rgb(64, 190, 255, 90), right - 6f, 18f, 14f, 22f);
        p.FillRect(g, ScenePainter.Rgb(20, 28, 40), right, 26f, 3.2f, 14f);
        p.FillPoly(g, ScenePainter.Rgb(90, 210, 255), SpikyHead(p, right - 1f, 20f), 7);
        float thick = 1.6f + a.Bass * 2.4f + a.Beat * 1.6f;
        p.Stroke(g, ScenePainter.Rgb(255, 220, 90, 200), thick, left + 4f, 28f, mid, 27f);
        p.Stroke(g, ScenePainter.Rgb(120, 210, 255, 200), thick, right, 28f, mid, 27f);
        p.Glow(g, ScenePainter.Rgb(255, 255, 255), mid, 27f, 3.2f + a.Beat * 3f, 200);
        if (a.Beat > 0.3f || a.Bass > 0.4f)
        {
            p.Stroke(g, ScenePainter.Rgb(190, 230, 255, 180), 1.2f, mid, 8f, mid + 6f, 18f);
            p.Stroke(g, ScenePainter.Rgb(190, 230, 255, 180), 1.2f, mid + 6f, 18f, mid - 2f, 28f);
        }
    }

    private static PointF[] SpikyHead(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 7) p.Poly = new PointF[7];
        p.Poly[0] = new PointF(x, y + 5f);
        p.Poly[1] = new PointF(x + 0.6f, y + 1f);
        p.Poly[2] = new PointF(x + 1.6f, y + 3f);
        p.Poly[3] = new PointF(x + 2.6f, y);
        p.Poly[4] = new PointF(x + 3.6f, y + 3f);
        p.Poly[5] = new PointF(x + 4.6f, y + 1.2f);
        p.Poly[6] = new PointF(x + 5f, y + 5f);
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

        float ground = 40f;
        SceneDraw.Pagoda(g, p, ScenePainter.Rgb(48, 32, 40), ScenePainter.Rgb(72, 40, 52), W * 0.18f, ground, 1f);
        SceneDraw.Gable(g, p, ScenePainter.Rgb(42, 30, 36), ScenePainter.Rgb(64, 36, 44), W * 0.32f, ground, 16f, 10f);
        p.FillRect(g, ScenePainter.Rgb(36, 26, 32), W * 0.32f + 6f, ground - 14f, 4f, 6f);

        // arched bridge + lanterns
        float bx = W * 0.48f;
        p.Bezier(g, ScenePainter.Rgb(72, 48, 36), 2.2f, bx, ground - 2f, bx + 16f, ground - 12f, bx + 36f, ground - 12f, bx + 52f, ground - 2f);
        p.FillRect(g, ScenePainter.Rgb(48, 86, 110), bx, ground - 1f, 54f, 4f);
        for (int i = 0; i < 4; i++)
        {
            float x = bx + 8f + i * 12f;
            p.Stroke(g, ScenePainter.Rgb(60, 40, 30), 0.8f, x, ground - 8f, x, ground - 4f);
            p.Glow(g, ScenePainter.Rgb(255, 186, 80), x, ground - 8.5f, 1.8f + a.Energy, 150);
        }

        // hanging wisteria
        for (int i = 0; i < 16; i++)
        {
            float x = 8f + i * (W / 16.4f);
            float hang = 11f + ScenePainter.Hash(i, 12) * 10f;
            p.Stroke(g, ScenePainter.Rgb(72, 42, 88), 1f, x, 0, x + MathF.Sin(time + i) * 1.4f, hang);
            for (int k = 0; k < 6; k++)
            {
                float y = 1.6f + k * (hang / 6.2f);
                float ox = MathF.Sin(time * 1.2f + i + k) * 1.3f;
                var bloom = k % 2 == 0 ? ScenePainter.Rgb(168, 92, 210, 220) : ScenePainter.Rgb(196, 140, 230, 210);
                p.FillEllipse(g, bloom, x + ox - 1.4f, y, 2.8f, 3.6f);
            }
        }

        // water waves + flame slashes
        for (int r = 0; r < 3; r++)
        {
            float y = 24f + r * 4.4f;
            for (int i = 0; i < 20; i++)
            {
                float x0 = i * W / 20f, x1 = x0 + W / 20f;
                float yy0 = y + MathF.Sin(x0 * 0.045f + time * 2f + r) * (2.4f + a.Bass * 2f);
                float yy1 = y + MathF.Sin(x1 * 0.045f + time * 2f + r) * (2.4f + a.Bass * 2f);
                p.Stroke(g, ScenePainter.Rgb(80, 180, 230, 150), 1.4f, x0, yy0, x1, yy1);
            }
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
            SceneDraw.Gable(g, p, ScenePainter.Rgb(62, 48, 42), ScenePainter.Rgb(48, 32, 28), x, 28f, 10f, h);
        }
        p.FillRect(g, ScenePainter.Rgb(52, 40, 38), W * 0.42f, 8f, 5f, 20f);
        p.FillPoly(g, ScenePainter.Rgb(52, 40, 38), Steeple(p, W * 0.42f + 2.5f, 8f), 3);
        p.FillRect(g, ScenePainter.Rgb(52, 40, 38), W * 0.55f, 10f, 4f, 18f);

        // massive wall
        p.FillRect(g, ScenePainter.Rgb(78, 70, 64), 0, 26f, W, 15f);
        for (int i = 0; i < W; i += 12)
            p.FillRect(g, ScenePainter.Rgb(62, 56, 52), i, 23.5f, 7f, 3.2f);
        p.FillRect(g, ScenePainter.Rgb(48, 42, 40), W * 0.46f, 30f, 10f, 11f);
        p.FillRect(g, ScenePainter.Rgb(36, 32, 30), 8f, 32f, 6f, 2.2f);
        p.FillRect(g, ScenePainter.Rgb(36, 32, 30), W - 16f, 32f, 6f, 2.2f);

        SceneDraw.Titan(g, p, W * 0.47f, 26f, 1.15f);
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
        p.Poly[0] = new PointF(x - 3.2f, top);
        p.Poly[1] = new PointF(x, top - 6f);
        p.Poly[2] = new PointF(x + 3.2f, top);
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
        float cx = W * 0.62f;
        if (p.Poly.Length < 5) p.Poly = new PointF[5];
        p.Poly[0] = new PointF(cx, 28f);
        p.Poly[1] = new PointF(cx + 8f, 14f);
        p.Poly[2] = new PointF(cx + 28f, 14f);
        p.Poly[3] = new PointF(cx + 36f, 28f);
        p.FillPoly(g, ScenePainter.Rgb(78, 58, 48), p.Poly, 4);
        p.FillRect(g, ScenePainter.Rgb(62, 46, 40), cx + 14f, 18f, 8f, 10f);

        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(176, 112, 56), W, H, 30f, 4.4f, 0.016f, time * 0.12f, 40);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(142, 86, 42), W, H, 36f, 3.6f + a.Bass, 0.02f, time * 0.18f, 40);
        SceneDraw.WaveFill(g, p, ScenePainter.Rgb(112, 66, 32), W, H, 42f, 2.4f, 0.028f, time * 0.24f, 40);

        SceneDraw.Sandworm(g, p, W * 0.28f, 42f, 1.05f, time);
        for (int i = 0; i < 3; i++)
            SceneDraw.Ornithopter(g, p, ScenePainter.Wrap(W * 0.2f + i * 90f + time * (10f + i * 3f), W), 12f + i * 4f, 1f, time + i);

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
        p.Sky(g, W, H, ScenePainter.Rgb(8, 6, 22), ScenePainter.Rgb(24, 12, 42));
        for (int i = 0; i < 36; i++)
            p.FillEllipse(g, ScenePainter.Rgb(220, 220, 255, 90), ScenePainter.Hash(i, 81) * W, ScenePainter.Hash(i, 82) * 28f, 1f, 1f);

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
            p.FillRect(g, ScenePainter.Rgb(16, 18, 32), x, ground - h, 12f, h);
        }
        float tx = W * 0.58f;
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(tx, ground);
        p.Poly[1] = new PointF(tx + 4f, ground - 30f);
        p.Poly[2] = new PointF(tx + 16f, ground - 26f);
        p.Poly[3] = new PointF(tx + 18f, ground);
        p.FillPoly(g, ScenePainter.Rgb(20, 28, 48), p.Poly, 4);
        p.Glow(g, ScenePainter.Rgb(80, 220, 255), tx + 10f, ground - 27f, 2.4f + a.Energy, 160);
        p.Stroke(g, ScenePainter.Rgb(40, 44, 62), 1.4f, W * 0.78f, ground - 8f, W * 0.96f, ground - 8f);
        p.Stroke(g, ScenePainter.Rgb(40, 44, 62), 1.1f, W * 0.80f, ground, W * 0.80f, ground - 10f);
        p.Stroke(g, ScenePainter.Rgb(40, 44, 62), 1.1f, W * 0.94f, ground, W * 0.94f, ground - 10f);

        // sling-ring portal
        float cx = W * 0.36f, cy = 22f;
        p.FillEllipse(g, ScenePainter.Rgb(40, 20, 70, 160), cx - 10f, cy - 10f, 20f, 20f);
        p.Pen.Color = ScenePainter.Rgb(255, 150, 48, 230);
        p.Pen.Width = 2.1f;
        g.DrawEllipse(p.Pen, cx - 11f, cy - 11f, 22f, 22f);
        for (int i = 0; i < 14; i++)
        {
            float ang = time * 2.2f + i * 0.45f;
            float x1 = cx + MathF.Cos(ang) * 11f, y1 = cy + MathF.Sin(ang) * 11f;
            p.Stroke(g, ScenePainter.Rgb(255, 196, 80, 180), 1.1f, x1, y1, x1 + MathF.Cos(ang + 1.2f) * 5f, y1 + MathF.Sin(ang + 1.2f) * 5f);
        }

        // jet
        float jx = ScenePainter.Wrap(time * 36f, W + 30f) - 10f;
        p.FillPoly(g, ScenePainter.Rgb(30, 34, 48), Jet(p, jx, 10f), 4);
        if (a.Beat > 0.3f)
            p.Stroke(g, ScenePainter.Rgb(140, 210, 255, 180), 1.3f, cx + 20f, 6f, cx + 28f, 18f);
        p.FillRect(g, ScenePainter.Rgb(10, 10, 18), 0, ground, W, H - ground);
    }

    private static PointF[] Jet(ScenePainter p, float x, float y)
    {
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(x, y + 2f);
        p.Poly[1] = new PointF(x + 14f, y);
        p.Poly[2] = new PointF(x + 10f, y + 3.4f);
        p.Poly[3] = new PointF(x + 2f, y + 3.2f);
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
        p.Sky(g, W, H, ScenePainter.Rgb(8, 10, 20), ScenePainter.Rgb(18, 20, 36));
        float ground = 41f;
        for (int i = 0; i < 20; i++)
        {
            float x = i * (W / 20f);
            float h = 10f + ScenePainter.Hash(i, 94) * 16f;
            p.FillRect(g, ScenePainter.Rgb(12, 14, 26), x, ground - h, 14f, h);
            p.FillRect(g, ScenePainter.Rgb(255, 70, 70, ScenePainter.A(70 + 90 * a.Band(i * 3))), x + 3f, ground - h + 3f, 1.5f, 1.5f);
        }
        // mega-tower
        float tx = W * 0.46f;
        p.FillRect(g, ScenePainter.Rgb(8, 10, 20), tx, 4f, 22f, ground - 4f);
        for (int i = 0; i < 8; i++)
            p.FillRect(g, ScenePainter.Rgb(80, 160, 220, ScenePainter.A(80 + 80 * a.Band(i * 7))), tx + 4f, 8f + i * 3.6f, 2f, 2.2f);
        p.Glow(g, ScenePainter.Rgb(255, 60, 50), tx + 11f, 4.5f, 2.2f + a.Beat, 180);
        p.FillRect(g, ScenePainter.Rgb(255, 40, 80, 160), tx - 18f, 16f, 12f, 4f);
        p.FillRect(g, ScenePainter.Rgb(40, 200, 255, 140), tx + 26f, 20f, 14f, 3.4f);

        // caped figure + twin lasers
        float hx = tx + 8f, hy = 8f;
        p.FillEllipse(g, ScenePainter.Rgb(20, 16, 22), hx, hy, 4.2f, 4.2f);
        p.FillRect(g, ScenePainter.Rgb(28, 18, 24), hx + 0.6f, hy + 3.6f, 3f, 6f);
        float reach = 40f + a.Beat * 30f;
        p.Stroke(g, ScenePainter.Rgb(255, 36, 36, ScenePainter.A(140 + 100 * a.Beat)), 1.8f, hx + 1.2f, hy + 2f, hx - reach, hy + 10f);
        p.Stroke(g, ScenePainter.Rgb(255, 36, 36, ScenePainter.A(140 + 100 * a.Beat)), 1.8f, hx + 3f, hy + 2f, hx + reach, hy + 12f);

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
        p.FillRect(g, ScenePainter.Rgb(10, 12, 22), 0, ground, W, H - ground);
        p.FillRect(g, ScenePainter.Rgb(40, 70, 110, 50), 0, ground, W, 2.4f);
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
        float ground = 41f;
        // town
        for (int i = 0; i < 8; i++)
            SceneDraw.Gable(g, p, ScenePainter.Rgb(120, 108, 92), ScenePainter.Rgb(88, 64, 52), W * 0.12f + i * 16f, ground, 12f, 8f);
        p.FillRect(g, ScenePainter.Rgb(100, 92, 84), W * 0.28f, ground - 20f, 6f, 20f);
        p.FillPoly(g, ScenePainter.Rgb(80, 70, 64), Roof(p, W * 0.28f + 3f, ground - 20f), 3);
        p.Stroke(g, ScenePainter.Rgb(90, 80, 70), 1.2f, W * 0.42f, ground - 10f, W * 42f / 100f, ground - 10f);
        p.Bezier(g, ScenePainter.Rgb(110, 100, 90), 1.6f, W * 0.40f, ground, W * 0.44f, ground - 8f, W * 0.50f, ground - 8f, W * 0.54f, ground);
        // windmill
        float wx = W * 0.58f;
        p.FillRect(g, ScenePainter.Rgb(130, 118, 100), wx, ground - 14f, 4f, 14f);
        p.Stroke(g, ScenePainter.Rgb(80, 70, 60), 1.1f, wx + 2f, ground - 14f, wx + 2f + MathF.Cos(time) * 7f, ground - 14f + MathF.Sin(time) * 7f);
        p.Stroke(g, ScenePainter.Rgb(80, 70, 60), 1.1f, wx + 2f, ground - 14f, wx + 2f - MathF.Sin(time) * 7f, ground - 14f + MathF.Cos(time) * 7f);

        // floating citadel
        float fx = W * 0.72f, fy = 16f + MathF.Sin(time * 0.4f) * 1.2f;
        p.FillRect(g, ScenePainter.Rgb(120, 124, 140), fx, fy, 28f, 8f);
        p.FillRect(g, ScenePainter.Rgb(100, 104, 120), fx + 4f, fy - 8f, 6f, 8f);
        p.FillRect(g, ScenePainter.Rgb(100, 104, 120), fx + 18f, fy - 10f, 6f, 10f);
        p.FillEllipse(g, ScenePainter.Rgb(200, 210, 220, 80), fx - 4f, fy + 6f, 36f, 6f);

        SceneDraw.MagicCircle(g, p, W * 0.22f, 18f, 9f, ScenePainter.Rgb(90, 210, 255), a.Bass);
        SceneDraw.MagicCircle(g, p, W * 0.48f, 14f, 11f, ScenePainter.Rgb(255, 214, 96), a.Energy);
        SceneDraw.MagicCircle(g, p, W * 0.62f, 20f, 8f, ScenePainter.Rgb(140, 230, 255), a.Beat);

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
        p.Poly[0] = new PointF(x - 4f, top);
        p.Poly[1] = new PointF(x, top - 6f);
        p.Poly[2] = new PointF(x + 4f, top);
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
        p.Sky(g, W, H, ScenePainter.Rgb(12, 8, 16), ScenePainter.Rgb(52, 12, 20));
        SceneDraw.Cloud(g, p, ScenePainter.Rgb(40, 16, 24, 140), W * 0.2f, 6f, 80f, 14f);
        SceneDraw.Ridge(g, p, ScenePainter.Rgb(28, 20, 24), W, H, 30f, 10f, 6, 14);

        // castle
        float cx = W * 0.38f, ground = 41f;
        p.FillRect(g, ScenePainter.Rgb(62, 52, 58), cx, ground - 16f, 36f, 16f);
        p.FillRect(g, ScenePainter.Rgb(52, 44, 50), cx + 4f, ground - 26f, 7f, 12f);
        p.FillRect(g, ScenePainter.Rgb(52, 44, 50), cx + 24f, ground - 28f, 7f, 14f);
        p.FillPoly(g, ScenePainter.Rgb(40, 32, 38), Roof(p, cx + 7.5f, ground - 26f), 3);
        p.FillPoly(g, ScenePainter.Rgb(40, 32, 38), Roof(p, cx + 27.5f, ground - 28f), 3);
        p.FillRect(g, ScenePainter.Rgb(30, 24, 28), cx + 15f, ground - 10f, 6f, 10f);

        // demon skull
        float sx = W * 0.72f;
        p.FillEllipse(g, ScenePainter.Rgb(48, 40, 42), sx, 18f, 28f, 20f);
        p.FillEllipse(g, ScenePainter.Rgb(18, 12, 14), sx + 6f, 24f, 5f, 5.5f);
        p.FillEllipse(g, ScenePainter.Rgb(18, 12, 14), sx + 16f, 24f, 5f, 5.5f);
        p.FillPoly(g, ScenePainter.Rgb(48, 40, 42), Horn(p, sx + 2f, 20f, -1), 3);
        p.FillPoly(g, ScenePainter.Rgb(48, 40, 42), Horn(p, sx + 24f, 20f, 1), 3);
        p.FillRect(g, ScenePainter.Rgb(28, 20, 22), sx + 10f, 32f, 8f, 3f);

        Color[] covers = { ScenePainter.Rgb(48, 12, 16), ScenePainter.Rgb(16, 72, 40), ScenePainter.Rgb(92, 68, 20), ScenePainter.Rgb(28, 16, 36) };
        Color[] glows = { ScenePainter.Rgb(220, 48, 56), ScenePainter.Rgb(60, 220, 120), ScenePainter.Rgb(255, 214, 80), ScenePainter.Rgb(180, 90, 255) };
        for (int i = 0; i < 4; i++)
        {
            float x = W * 0.14f + i * (W * 0.18f);
            float y = 12f + MathF.Sin(time * 1.3f + i) * 2.2f;
            SceneDraw.Grimoire(g, p, x, y, 1.05f, covers[i], glows[i]);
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
        p.Poly[0] = new PointF(x - 4.5f, top);
        p.Poly[1] = new PointF(x, top - 6f);
        p.Poly[2] = new PointF(x + 4.5f, top);
        return p.Poly;
    }

    private static PointF[] Horn(ScenePainter p, float x, float y, int dir)
    {
        if (p.Poly.Length < 3) p.Poly = new PointF[3];
        p.Poly[0] = new PointF(x, y);
        p.Poly[1] = new PointF(x + dir * 6f, y - 8f);
        p.Poly[2] = new PointF(x + dir * 2f, y + 2f);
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

        float ground = 41f;
        // H-shaped academy
        float hx = W * 0.40f;
        p.FillRect(g, ScenePainter.Rgb(70, 120, 150), hx, ground - 26f, 8f, 26f);
        p.FillRect(g, ScenePainter.Rgb(70, 120, 150), hx + 22f, ground - 26f, 8f, 26f);
        p.FillRect(g, ScenePainter.Rgb(90, 150, 180), hx + 8f, ground - 16f, 14f, 6f);
        for (int r = 0; r < 5; r++)
            for (int c = 0; c < 2; c++)
                p.FillRect(g, ScenePainter.Rgb(200, 230, 245, 160), hx + 2f + c * 22f, ground - 23f + r * 4f, 3.2f, 2.2f);

        for (int i = 0; i < 10; i++)
        {
            float x = 8f + i * (W / 12f);
            if (x > hx - 8f && x < hx + 36f) continue;
            p.FillRect(g, ScenePainter.Rgb(56, 72, 88), x, ground - 12f - (i % 3) * 4f, 12f, 12f + (i % 3) * 4f);
        }
        // monorail
        p.Stroke(g, ScenePainter.Rgb(80, 88, 100), 1.6f, 0, ground - 10f, W, ground - 10f);
        float mx = ScenePainter.Wrap(time * 28f, W);
        p.FillRect(g, ScenePainter.Rgb(220, 70, 70), mx, ground - 13.5f, 16f, 4f);

        // blossom trees
        for (int i = 0; i < 6; i++)
        {
            float x = 20f + i * (W / 7f);
            p.FillRect(g, ScenePainter.Rgb(72, 48, 36), x, ground - 8f, 1.6f, 8f);
            p.FillEllipse(g, ScenePainter.Rgb(255, 170, 190, 200), x - 4f, ground - 13f, 10f, 7f);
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
        p.Poly[0] = new PointF(x - 5f, ground);
        p.Poly[1] = new PointF(x, ground - 16f);
        p.Poly[2] = new PointF(x + 5f, ground);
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
        p.Glow(g, ScenePainter.Rgb(220, 36, 36), W * 0.72f, 14f, 14f + a.Bass * 2f, 140);
        p.FillEllipse(g, ScenePainter.Rgb(176, 28, 32), W * 0.72f - 9f, 5f, 18f, 18f);
        p.FillEllipse(g, ScenePainter.Rgb(120, 16, 20, 80), W * 0.72f - 5f, 8f, 6f, 5f);

        float ground = 41f;
        for (int i = 0; i < 14; i++)
        {
            float x = i * (W / 14f);
            float h = 12f + ScenePainter.Hash(i, 126) * 14f;
            p.FillRect(g, ScenePainter.Rgb(16, 10, 12), x, ground - h, 16f, h);
            p.FillRect(g, ScenePainter.Rgb(255, 170, 70, ScenePainter.A(80 + 90 * a.Band(i * 5))), x + 3f, ground - h + 4f, 2.2f, 2.2f);
            if (i % 3 == 0)
                p.FillRect(g, ScenePainter.Rgb(255, 60, 80, 180), x + 10f, ground - h + 2f, 2.2f, 8f);
        }
        // convenience store glow
        p.FillRect(g, ScenePainter.Rgb(40, 28, 20), W * 0.18f, ground - 10f, 18f, 10f);
        p.FillRect(g, ScenePainter.Rgb(255, 210, 120, 160), W * 0.18f + 2f, ground - 8f, 14f, 5f);
        p.FillRect(g, ScenePainter.Rgb(40, 80, 120), W * 0.18f + 16f, ground - 9f, 3.2f, 7f);

        for (int i = 0; i < 7; i++)
        {
            float x = 20f + i * (W / 7.4f);
            SceneDraw.PowerPole(g, p, x, ground);
            if (i < 6)
            {
                float x2 = 20f + (i + 1) * (W / 7.4f);
                p.Bezier(g, ScenePainter.Rgb(20, 16, 16), 1f, x, ground - 20f, (x + x2) * 0.5f, ground - 16f, x2, ground - 20f, x2, ground - 20f);
                p.Bezier(g, ScenePainter.Rgb(20, 16, 16), 1f, x, ground - 17.4f, (x + x2) * 0.5f, ground - 14f, x2, ground - 17.4f, x2, ground - 17.4f);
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
        p.FillEllipse(g, ScenePainter.Rgb(70, 110, 120), W * 0.12f, 26f, 34f, 8f);
        p.FillRect(g, ScenePainter.Rgb(80, 120, 130), W * 0.12f + 12f, 18f, 8f, 10f);
        p.FillEllipse(g, ScenePainter.Rgb(70, 110, 120), W * 0.78f, 28f, 30f, 7f);

        SceneDraw.FloatingFortress(g, p, W * 0.50f, 18f + MathF.Sin(time * 0.35f) * 1.1f, 1.15f);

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
        p.Sky(g, W, H, ScenePainter.Rgb(8, 6, 22), ScenePainter.Rgb(32, 12, 52));
        float ground = 41f;
        for (int i = 0; i < 16; i++)
        {
            float x = i * (W / 16f);
            float h = 10f + ScenePainter.Hash(i, 140) * 16f;
            p.FillRect(g, ScenePainter.Rgb(14, 12, 28), x, ground - h, 14f, h);
        }
        // tapered observation tower
        float tx = W * 0.22f;
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(tx, ground);
        p.Poly[1] = new PointF(tx + 3f, ground - 30f);
        p.Poly[2] = new PointF(tx + 8f, ground - 30f);
        p.Poly[3] = new PointF(tx + 11f, ground);
        p.FillPoly(g, ScenePainter.Rgb(18, 16, 36), p.Poly, 4);
        p.FillEllipse(g, ScenePainter.Rgb(40, 36, 70), tx + 1.5f, ground - 33f, 8f, 4f);

        // dungeon gate
        float gx = W * 0.55f, gy = 16f;
        p.Pen.Color = ScenePainter.Rgb(90, 140, 255, 200);
        p.Pen.Width = 1.8f;
        g.DrawEllipse(p.Pen, gx - 16f, gy - 8f, 32f, 16f);
        p.Pen.Color = ScenePainter.Rgb(170, 90, 255, 180);
        g.DrawEllipse(p.Pen, gx - 11f, gy - 5.5f, 22f, 11f);
        p.Glow(g, ScenePainter.Rgb(120, 160, 255), gx, gy, 4f + a.Bass * 2f, 140);

        // shadow army
        for (int i = 0; i < 8; i++)
            SceneDraw.ShadowKnight(g, p, W * 0.34f + i * 18f, ground, 0.95f, i == 4);
        SceneDraw.ShadowKnight(g, p, W * 0.34f + 4 * 18f, ground, 1.15f, true);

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
        SceneDraw.Karst(g, p, ScenePainter.Rgb(150, 156, 150, 160), W * 0.05f, 34f, 70f, 22f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(110, 118, 114, 190), W * 0.28f, 36f, 90f, 26f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(70, 78, 74, 220), W * 0.55f, 38f, 80f, 24f);
        SceneDraw.Karst(g, p, ScenePainter.Rgb(36, 42, 40), W * 0.78f, 40f, 70f, 20f);

        float ground = 41f;
        p.FillRect(g, ScenePainter.Rgb(168, 176, 170), 0, 34f, W, 8f);
        // pavilion
        float px = W * 0.22f;
        p.FillRect(g, ScenePainter.Rgb(48, 42, 38), px, ground - 10f, 16f, 8f);
        if (p.Poly.Length < 4) p.Poly = new PointF[4];
        p.Poly[0] = new PointF(px - 3f, ground - 10f);
        p.Poly[1] = new PointF(px + 8f, ground - 16f);
        p.Poly[2] = new PointF(px + 19f, ground - 10f);
        p.Poly[3] = new PointF(px + 8f, ground - 8.5f);
        p.FillPoly(g, ScenePainter.Rgb(36, 32, 30), p.Poly, 4);
        // bridge
        p.Bezier(g, ScenePainter.Rgb(54, 50, 46), 1.8f, W * 0.40f, ground - 1f, W * 0.44f, ground - 8f, W * 0.50f, ground - 8f, W * 0.54f, ground - 1f);
        // sampan
        float bx = ScenePainter.Wrap(W * 0.62f + MathF.Sin(time * 0.3f) * 8f, W);
        p.FillEllipse(g, ScenePainter.Rgb(42, 38, 34), bx, 36.5f, 12f, 3.2f);
        p.Stroke(g, ScenePainter.Rgb(42, 38, 34), 1f, bx + 6f, 36.5f, bx + 6f, 32f);

        SceneDraw.Pine(g, p, W * 0.12f, ground, 1.1f);
        SceneDraw.Pine(g, p, W * 0.34f, ground, 0.9f);
        SceneDraw.Pine(g, p, W * 0.86f, ground, 1.05f);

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
}
