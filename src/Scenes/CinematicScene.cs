namespace AudioTaskbar;

/// <summary>One original procedural taskbar panorama. Coordinates are logical (height = 48).</summary>
internal abstract class CinematicScene : IDisposable
{
    protected int W = 1, H = 48;
    protected bool Ready;

    public abstract string Id { get; }

    public virtual void Ensure(int w, int h)
    {
        w = Math.Max(1, w);
        h = Math.Max(1, h);
        if (Ready && W == w && H == h) return;
        W = w; H = h;
        Ready = true;
        OnResize();
    }

    protected virtual void OnResize() { }

    public abstract void Draw(Graphics g, ScenePainter p, SceneAudio a, float time);

    public virtual void Dispose() { Ready = false; }
}

/// <summary>Holds the active cinematic renderer and reused painter for one overlay.</summary>
internal sealed class SceneHost : IDisposable
{
    private readonly ScenePainter _painter = new();
    private CinematicScene? _scene;
    private string _id = "";

    public string ActiveId => _id;

    public void Draw(Graphics g, int logicalW, int logicalH, FrameContext ctx, float time)
    {
        string id = SceneCatalog.Normalize(ctx.Cfg.SceneMode);
        if (_scene is null || _id != id)
        {
            _scene?.Dispose();
            _scene = SceneCatalog.Create(id);
            _id = id;
        }
        _scene.Ensure(logicalW, logicalH);
        var audio = SceneAudio.From(ctx.Analyzer, time);
        _scene.Draw(g, _painter, audio, time);
    }

    public void Dispose()
    {
        _scene?.Dispose();
        _scene = null;
        _painter.Dispose();
    }
}
