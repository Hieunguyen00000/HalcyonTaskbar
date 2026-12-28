namespace AudioTaskbar;

/// <summary>
/// Audio levels for cinematic scenes. When the analyzer is silent, a gentle idle pulse keeps the
/// panorama alive without looking frozen.
/// </summary>
internal readonly struct SceneAudio
{
    public readonly float Energy;
    public readonly float Bass;
    public readonly float Beat;
    public readonly float Time;
    private readonly float[]? _bars;
    private readonly bool _live;

    public SceneAudio(float energy, float bass, float beat, float time, float[]? bars, bool live)
    {
        Energy = energy;
        Bass = bass;
        Beat = beat;
        Time = time;
        _bars = bars;
        _live = live;
    }

    public bool Live => _live;

    public float Band(int index)
    {
        if (_bars is { Length: > 0 })
        {
            int i = Math.Clamp(index, 0, _bars.Length - 1);
            float v = _bars[i];
            if (float.IsFinite(v)) return Math.Clamp(v, 0f, 1f);
        }
        float wobble = 0.5f + 0.5f * MathF.Sin(Time * (1.3f + index * 0.17f) + index);
        return Math.Clamp(0.12f + 0.22f * wobble + Energy * 0.4f, 0f, 1f);
    }

    public float Band01(float t) => Band((int)MathF.Round(Math.Clamp(t, 0f, 1f) * 71f));

    public static SceneAudio From(Analyzer analyzer, float time)
    {
        float energy = Finite01(analyzer.Energy);
        float bass = Finite01(analyzer.Bass);
        float beat = Finite01(analyzer.Beat);
        bool live = energy > 0.025f || bass > 0.025f || beat > 0.04f;
        if (!live)
        {
            float idle = 0.16f + 0.10f * (0.5f + 0.5f * MathF.Sin(time * 1.55f));
            energy = idle * 0.85f;
            bass = idle * 0.62f;
            beat = idle * 0.40f * (0.45f + 0.55f * (0.5f + 0.5f * MathF.Sin(time * 3.05f)));
        }
        return new SceneAudio(energy, bass, beat, time, analyzer.Bars, live);
    }

    private static float Finite01(float v) => float.IsFinite(v) ? Math.Clamp(v, 0f, 1f) : 0f;
}
