using System.Collections.Concurrent;
using System.Runtime.InteropServices;

namespace AudioTaskbar;

/// <summary>
/// Cached UI Automation node used by the taskbar layout probe.
/// Values are copied out of COM before the native element is released.
/// </summary>
internal readonly struct UiaNode
{
    public readonly double Left, Top, Width, Height;
    public readonly int ControlType;
    public readonly string ClassName;
    public readonly string AutomationId;
    public readonly bool IsOffscreen;

    public UiaNode(double left, double top, double width, double height, int controlType, string className, string automationId, bool isOffscreen)
    {
        Left = left;
        Top = top;
        Width = width;
        Height = height;
        ControlType = controlType;
        ClassName = className;
        AutomationId = automationId;
        IsOffscreen = isOffscreen;
    }

    public bool IsEmpty => Width <= 0 || Height <= 0 || double.IsInfinity(Width) || double.IsInfinity(Height);
}

/// <summary>
/// UI Automation via the native COM client (<c>CUIAutomation</c> / <c>IUIAutomation</c>).
/// The managed <c>System.Windows.Automation</c> wrapper leaks native heap on Windows 11
/// when <c>FindAll</c> is called in a loop: each returned element keeps ~1 KB of
/// UIAutomationClient / COM proxy memory that GC and finalizers do not return.
/// This path caches the same properties, then <see cref="Marshal.ReleaseComObject"/>
/// every element, array, and temporary RCW before the next probe.
/// </summary>
internal static class UiaTree
{
    public const int BoundingRectanglePropertyId = 30001;
    public const int ControlTypePropertyId = 30003;
    public const int AutomationIdPropertyId = 30011;
    public const int ClassNamePropertyId = 30012;
    public const int IsOffscreenPropertyId = 30022;

    public const int ButtonControlTypeId = 50000;
    public const int CheckBoxControlTypeId = 50002;
    public const int HyperlinkControlTypeId = 50005;
    public const int ListItemControlTypeId = 50007;
    public const int MenuItemControlTypeId = 50011;
    public const int RadioButtonControlTypeId = 50013;
    public const int ToolBarControlTypeId = 50021;
    public const int SplitButtonControlTypeId = 50031;

    private const int TreeScopeDescendants = 0x4;
    /// <summary>Element | Children | Descendants. Cache requests must cover the FindAll scope or cached properties are empty.</summary>
    private const int TreeScopeSubtree = 0x7;
    private const int AutomationElementModeNone = 0;

    [ThreadStatic] private static IUIAutomation? _automation;
    [ThreadStatic] private static IUIAutomationCacheRequest? _cache;
    [ThreadStatic] private static IUIAutomationCondition? _trueCondition;

    /// <summary>Walk every descendant of <paramref name="hwnd"/> and return cached layout properties.</summary>
    public static List<UiaNode> CollectDescendants(IntPtr hwnd)
        => UiaMta.Invoke(() => CollectDescendantsCore(hwnd));

    /// <summary>
    /// UI Automation COM is reliable on MTA. WinForms UI and some test threads are STA,
    /// where <c>FindAllBuildCache</c> can return E_FAIL, so every walk runs on one MTA worker.
    /// </summary>
    private static List<UiaNode> CollectDescendantsCore(IntPtr hwnd)
    {
        var nodes = new List<UiaNode>();
        if (hwnd == IntPtr.Zero) return nodes;

        var uia = Automation();
        var cache = Cache(uia);
        var condition = TrueCondition(uia);
        IUIAutomationElement? root = null;
        IUIAutomationElementArray? all = null;
        try
        {
            root = uia.ElementFromHandleBuildCache(hwnd, cache);
            if (root is null) return nodes;
            all = root.FindAllBuildCache(TreeScopeDescendants, condition, cache);
            if (all is null) return nodes;
            int n = all.Length;
            for (int i = 0; i < n; i++)
            {
                IUIAutomationElement? el = null;
                try
                {
                    el = all.GetElement(i);
                    if (el is null) continue;
                    if (TryRead(el, out var node)) nodes.Add(node);
                }
                catch
                {
                    // A single stale element must not abort the rest of the bar.
                }
                finally { Release(el); }
            }
        }
        finally
        {
            Release(all);
            Release(root);
        }
        return nodes;
    }

    internal static void Release(object? com)
    {
        if (com is null) return;
        try
        {
            if (Marshal.IsComObject(com))
                Marshal.ReleaseComObject(com);
        }
        catch { }
    }

    private static IUIAutomation Automation()
    {
        if (_automation is not null) return _automation;
        _automation = (IUIAutomation)new CUIAutomation();
        return _automation;
    }

    private static IUIAutomationCacheRequest Cache(IUIAutomation uia)
    {
        if (_cache is not null) return _cache;
        var cache = uia.CreateCacheRequest();
        cache.AddProperty(BoundingRectanglePropertyId);
        cache.AddProperty(ControlTypePropertyId);
        cache.AddProperty(ClassNamePropertyId);
        cache.AddProperty(AutomationIdPropertyId);
        cache.AddProperty(IsOffscreenPropertyId);
        cache.TreeScope = TreeScopeSubtree;
        cache.AutomationElementMode = AutomationElementModeNone;
        _cache = cache;
        return cache;
    }

    private static IUIAutomationCondition TrueCondition(IUIAutomation uia)
        => _trueCondition ??= uia.CreateTrueCondition();

    private static bool TryRead(IUIAutomationElement el, out UiaNode node)
    {
        node = default;
        if (!TryRect(el.GetCachedPropertyValue(BoundingRectanglePropertyId), out double l, out double t, out double w, out double h))
            return false;
        int ct = ToInt(el.GetCachedPropertyValue(ControlTypePropertyId));
        string cls = el.GetCachedPropertyValue(ClassNamePropertyId) as string ?? "";
        string aid = el.GetCachedPropertyValue(AutomationIdPropertyId) as string ?? "";
        bool off = ToBool(el.GetCachedPropertyValue(IsOffscreenPropertyId));
        node = new UiaNode(l, t, w, h, ct, cls, aid, off);
        return true;
    }

    internal static bool TryRect(object? value, out double left, out double top, out double width, out double height)
    {
        left = top = width = height = 0;
        switch (value)
        {
            case double[] d when d.Length >= 4:
                left = d[0]; top = d[1]; width = d[2]; height = d[3];
                return true;
            case float[] f when f.Length >= 4:
                left = f[0]; top = f[1]; width = f[2]; height = f[3];
                return true;
            case object[] o when o.Length >= 4:
                left = Convert.ToDouble(o[0]);
                top = Convert.ToDouble(o[1]);
                width = Convert.ToDouble(o[2]);
                height = Convert.ToDouble(o[3]);
                return true;
            default:
                return false;
        }
    }

    private static int ToInt(object? value) => value switch
    {
        int i => i,
        short s => s,
        long l => (int)l,
        _ => 0
    };

    private static bool ToBool(object? value) => value switch
    {
        bool b => b,
        int i => i != 0,
        short s => s != 0,
        _ => false
    };

    private static class UiaMta
    {
        private sealed class Job
        {
            public required Func<List<UiaNode>> Fn;
            public List<UiaNode>? Result;
            public Exception? Error;
            public readonly ManualResetEventSlim Done = new(false);
        }

        private static readonly BlockingCollection<Job> Queue = new();
        private static readonly Thread Worker;

        static UiaMta()
        {
            Worker = new Thread(Loop)
            {
                IsBackground = true,
                Name = "AudioTaskbar.UiaCom"
            };
            Worker.SetApartmentState(ApartmentState.MTA);
            Worker.Start();
        }

        public static List<UiaNode> Invoke(Func<List<UiaNode>> fn)
        {
            if (Thread.CurrentThread == Worker) return fn();
            var job = new Job { Fn = fn };
            Queue.Add(job);
            if (!job.Done.Wait(15_000))
                throw new TimeoutException("UI Automation COM call timed out.");
            if (job.Error is not null) throw job.Error;
            return job.Result ?? new List<UiaNode>();
        }

        private static void Loop()
        {
            foreach (var job in Queue.GetConsumingEnumerable())
            {
                try { job.Result = job.Fn(); }
                catch (Exception ex) { job.Error = ex; }
                finally { job.Done.Set(); }
            }
        }
    }
}

[ComImport, Guid("FF48DBA4-60EF-4201-AA87-54103EEF594E")]
internal class CUIAutomation
{
}

[ComImport, Guid("352FFBA8-0973-437C-A61F-F64CAFD81DF9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IUIAutomationCondition
{
}

[ComImport, Guid("B32A92B5-BC25-4078-9C08-D7EE95C48E03"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IUIAutomationCacheRequest
{
    void AddProperty(int propertyId);
    void AddPattern(int patternId);
    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationCacheRequest Clone();
    int TreeScope { get; set; }
    IUIAutomationCondition TreeFilter
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
        set;
    }
    int AutomationElementMode { get; set; }
}

[ComImport, Guid("14314595-B4BC-4055-95F2-58F2E42C9855"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IUIAutomationElementArray
{
    int Length { get; }
    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement GetElement(int index);
}

/// <summary>
/// Prefix of <c>IUIAutomationElement</c> through <c>GetCachedPropertyValue</c>.
/// Later vtable slots are unused and intentionally omitted.
/// </summary>
[ComImport, Guid("D22108AA-8AC5-49A5-837B-37BBB3D7591E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IUIAutomationElement
{
    void SetFocus();

    [return: MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)]
    int[] GetRuntimeId();

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement FindFirst(int scope, IUIAutomationCondition condition);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElementArray FindAll(int scope, IUIAutomationCondition condition);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement FindFirstBuildCache(int scope, IUIAutomationCondition condition, IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElementArray FindAllBuildCache(
        int scope,
        [MarshalAs(UnmanagedType.Interface)] IUIAutomationCondition condition,
        [MarshalAs(UnmanagedType.Interface)] IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement BuildUpdatedCache(IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Struct)]
    object GetCurrentPropertyValue(int propertyId);

    [return: MarshalAs(UnmanagedType.Struct)]
    object GetCurrentPropertyValueEx(int propertyId, int ignoreDefaultValue);

    [return: MarshalAs(UnmanagedType.Struct)]
    object GetCachedPropertyValue(int propertyId);
}

/// <summary>
/// Prefix of <c>IUIAutomation</c> through <c>CreateTrueCondition</c>.
/// Unused later slots are omitted; declared methods stay in SDK vtable order.
/// </summary>
[ComImport, Guid("30CBE57D-D9D0-452A-AB13-7AC5AC4825EE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
internal interface IUIAutomation
{
    int CompareElements(IUIAutomationElement el1, IUIAutomationElement el2);
    int CompareRuntimeIds(
        [MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)] int[] runtimeId1,
        [MarshalAs(UnmanagedType.SafeArray, SafeArraySubType = VarEnum.VT_I4)] int[] runtimeId2);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement GetRootElement();

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement ElementFromHandle(IntPtr hwnd);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement ElementFromPoint(UiaPoint pt);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement GetFocusedElement();

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement GetRootElementBuildCache(IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement ElementFromHandleBuildCache(IntPtr hwnd, [MarshalAs(UnmanagedType.Interface)] IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement ElementFromPointBuildCache(UiaPoint pt, IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationElement GetFocusedElementBuildCache(IUIAutomationCacheRequest cacheRequest);

    [return: MarshalAs(UnmanagedType.Interface)]
    object CreateTreeWalker(IUIAutomationCondition pCondition);

    object ControlViewWalker
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    object ContentViewWalker
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    object RawViewWalker
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    IUIAutomationCondition RawViewCondition
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    IUIAutomationCondition ControlViewCondition
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    IUIAutomationCondition ContentViewCondition
    {
        [return: MarshalAs(UnmanagedType.Interface)]
        get;
    }

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationCacheRequest CreateCacheRequest();

    [return: MarshalAs(UnmanagedType.Interface)]
    IUIAutomationCondition CreateTrueCondition();
}

[StructLayout(LayoutKind.Sequential)]
internal struct UiaPoint
{
    public int X;
    public int Y;
}
