using System.Diagnostics;
using System.Runtime.InteropServices;

namespace AudioTaskbar;

/// <summary>Process GDI / USER / handle counts used by soak tests and diagnostics.</summary>
internal readonly struct ProcessResources
{
    public readonly int Gdi;
    public readonly int User;
    public readonly int Handles;
    public readonly long WorkingSet;
    public readonly long PrivateBytes;
    public readonly long ManagedBytes;

    public ProcessResources(int gdi, int user, int handles, long workingSet, long privateBytes, long managedBytes)
    {
        Gdi = gdi;
        User = user;
        Handles = handles;
        WorkingSet = workingSet;
        PrivateBytes = privateBytes;
        ManagedBytes = managedBytes;
    }

    public static ProcessResources Capture()
    {
        using var p = Process.GetCurrentProcess();
        p.Refresh();
        int gdi = 0, user = 0;
        try
        {
            gdi = (int)Native.GetGuiResources(p.Handle, Native.GR_GDIOBJECTS);
            user = (int)Native.GetGuiResources(p.Handle, Native.GR_USEROBJECTS);
        }
        catch { }
        return new ProcessResources(gdi, user, p.HandleCount, p.WorkingSet64, p.PrivateMemorySize64, GC.GetTotalMemory(false));
    }
}

/// <summary>Collect managed garbage and return unused pages to the OS after a panel close or effect-off.</summary>
internal static class MemoryTrim
{
    public static void Release()
    {
        try
        {
            GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
            GC.WaitForPendingFinalizers();
            GC.Collect(GC.MaxGeneration, GCCollectionMode.Aggressive, blocking: true, compacting: true);
        }
        catch { }
        try
        {
            using var p = Process.GetCurrentProcess();
            Native.EmptyWorkingSet(p.Handle);
        }
        catch { }
    }
}
