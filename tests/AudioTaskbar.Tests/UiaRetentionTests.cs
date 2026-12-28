using System.Diagnostics;

namespace AudioTaskbar.Tests;

/// <summary>
/// The 5.5.1 multi-day leak was native heap from managed UI Automation FindAll,
/// not GDI/USER handles. These tests lock the COM release path and soak the probe.
/// </summary>
[Collection("Statics")]
public class UiaRetentionTests
{
    [Fact]
    public void Layout_probe_no_longer_uses_the_managed_uia_wrapper()
    {
        var layout = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "TaskbarLayout.cs"));
        var com = File.ReadAllText(Path.Combine(TestPaths.RepoRoot(), "src", "UiaCom.cs"));
        Assert.DoesNotContain("System.Windows.Automation", layout);
        Assert.DoesNotContain("AutomationElement.FromHandle", layout);
        Assert.DoesNotContain("FindAll(TreeScope.Descendants", layout);
        Assert.Contains("UiaTree.CollectDescendants", layout);
        Assert.Contains("FinalReleaseComObject", com);
        Assert.Contains("FindAll(", com);
        Assert.Contains("ElementFromHandle(", com);
    }

    [Fact]
    public void Bounding_rectangle_parser_accepts_uia_double_arrays()
    {
        Assert.True(UiaTree.TryRect(new double[] { 10, 20, 30, 40 }, out var l, out var t, out var w, out var h));
        Assert.Equal(10, l);
        Assert.Equal(20, t);
        Assert.Equal(30, w);
        Assert.Equal(40, h);
        Assert.False(UiaTree.TryRect("nope", out _, out _, out _, out _));
        Assert.False(UiaTree.TryRect(new double[] { 1, 2 }, out _, out _, out _, out _));
    }

    [Fact]
    public void Repeated_uia_probes_do_not_grow_private_bytes()
    {
        Exception? err = null;
        var thread = new Thread(() =>
        {
            try { SoakProbe(); }
            catch (Exception e) { err = e; }
        })
        {
            IsBackground = true,
            Name = "UiaRetentionSTA"
        };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        if (!thread.Join(90_000))
            throw new TimeoutException("UIA soak did not finish within 90 s.");
        if (err is not null) throw new Exception("UIA soak failed: " + err.Message, err);
    }

    private static void SoakProbe()
    {
        using var form = new Form
        {
            StartPosition = FormStartPosition.Manual,
            Location = new Point(-32000, -32000),
            Size = new Size(640, 80),
            ShowInTaskbar = false,
            FormBorderStyle = FormBorderStyle.FixedToolWindow
        };
        for (int i = 0; i < 24; i++)
        {
            form.Controls.Add(new Button
            {
                Text = "B" + i,
                Left = 4 + i * 26,
                Top = 8,
                Width = 24,
                Height = 28
            });
        }
        _ = form.Handle;
        form.Show();
        Application.DoEvents();

        var hwnd = form.Handle;
        var tray = Native.FindWindow("Shell_TrayWnd", null);
        Exception? probeErr = null;
        var done = new ManualResetEventSlim(false);
        var probe = new Thread(() =>
        {
            try { SoakProbeCore(hwnd, tray); }
            catch (Exception e) { probeErr = e; }
            finally { done.Set(); }
        })
        {
            IsBackground = true,
            Name = "UiaRetentionProbe"
        };
        probe.SetApartmentState(ApartmentState.MTA);
        probe.Start();
        // Same-process UIA providers answer on this STA thread; keep pumping while the MTA walk runs.
        while (!done.Wait(10))
        {
            try { Application.DoEvents(); } catch { }
        }
        if (probeErr is not null) throw new Exception(probeErr.ToString(), probeErr);
        form.Close();
    }

    private static void SoakProbeCore(IntPtr hwnd, IntPtr tray)
    {
        var nodes = UiaTree.CollectDescendants(hwnd);
        Assert.True(nodes.Count > 0, "COM UIA CollectDescendants returned no nodes for the test form.");
        Assert.Contains(nodes, n => n.ControlType == UiaTree.ButtonControlTypeId && n.Width >= 2 && n.Height >= 2);
        var first = TaskbarLayoutProbe.Probe(hwnd);
        Assert.True(first.UiaCount > 0, "COM UIA probe saw no controls on the test form (source=" + first.Source + ", nodes=" + nodes.Count + ").");

        // Retention is measured on the real taskbar when the runner has one: that is the
        // production walk, and it does not also exercise this process's own UIA provider.
        IntPtr soak = tray != IntPtr.Zero ? tray : hwnd;
        for (int i = 0; i < 40; i++)
            _ = TaskbarLayoutProbe.Probe(soak);
        Settle();
        long before = PrivateBytes();
        for (int i = 0; i < 800; i++)
            _ = TaskbarLayoutProbe.Probe(soak);
        Settle();
        long after = PrivateBytes();
        long grew = after - before;
        Assert.True(grew < 3_000_000,
            $"Private bytes grew {grew} ({before} → {after}) over 800 UIA probes of {(tray != IntPtr.Zero ? "Shell_TrayWnd" : "the test form")}; native heap is still leaking.");
    }

    private static void Settle()
    {
        // Compact so a long suite's fragmented heap is not counted as UIA growth.
        // A real COM/native leak still remains after compaction and still fails the 3 MB cap.
        System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce;
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, blocking: true, compacting: true);
        using var done = new ManualResetEventSlim(false);
        ThreadPool.QueueUserWorkItem(_ =>
        {
            try { GC.WaitForPendingFinalizers(); }
            finally { done.Set(); }
        });
        var until = DateTime.UtcNow.AddSeconds(5);
        while (!done.Wait(10))
        {
            try { Application.DoEvents(); } catch { }
            if (DateTime.UtcNow >= until) break;
        }
        System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce;
        GC.Collect(GC.MaxGeneration, GCCollectionMode.Forced, blocking: true, compacting: true);
    }

    private static long PrivateBytes()
    {
        using var p = Process.GetCurrentProcess();
        p.Refresh();
        return p.PrivateMemorySize64;
    }
}
