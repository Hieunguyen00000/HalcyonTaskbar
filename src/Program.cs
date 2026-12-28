namespace AudioTaskbar;

internal static class Program
{
    internal const string MutexName = "Local\\Hieunv1.AudioTaskbar.Singleton";
    /// <summary>v5.3: set by a second launch so the running instance brings its portal forward.</summary>
    public const string ShowPortalEventName = "Local\\AudioTaskbar.Cmd.ShowPortal";

    [STAThread]
    private static void Main(string[] args)
    {
        if (args.Length > 0 && args[0] == "--render")
        {
            try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch { }
            RenderPreview.Run(args);
            return;
        }
        if (args.Length > 0 && args[0] == "--scene-strip")
        {
            try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch { }
            RenderPreview.RunStrip(args);
            return;
        }
        if (args.Length > 0 && args[0] == "--dump-portal")
        {
            // Debug aid: the real panel at the real DPI, drawn with DrawToBitmap only (never a screen capture).
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            PortalDump.Run(args);
            return;
        }
        if (args.Length > 0 && args[0] == "--render-portal")
        {
            // Headless preview of the control panel (fake host, nothing touches the taskbar or the real config).
            Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
            Application.EnableVisualStyles();
            PortalPreview.Run(args);
            return;
        }
        using var mutex = new Mutex(true, MutexName, out bool created);
        bool minimizedArg = args.Any(a => a.Equals("--minimized", StringComparison.OrdinalIgnoreCase) || a.Equals("/minimized", StringComparison.OrdinalIgnoreCase));
        if (StoreEdition.LaunchedByStartupTask())
            minimizedArg = true;
        bool updatedArg = args.Any(a => a.Equals("--updated", StringComparison.OrdinalIgnoreCase));
        if (!created)
        {
            // Already running (UniKey-style): a manual launch brings the portal to the front;
            // autostart / updater relaunches (--minimized) stay silent.
            if (!minimizedArg)
            {
                try
                {
                    using var ev = EventWaitHandle.OpenExisting(ShowPortalEventName);
                    ev.Set();
                }
                catch { /* older instance without a portal */ }
            }
            return;
        }

        // Per-Monitor V2 before any window exists: UIA rects, GetWindowRect and our
        // layered windows then all speak the same physical pixels at 100/125/150 %.
        try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch { }
        // Taken before anything can patch the taskbar and held by this (main) thread until Main returns, so the
        // TAP in Explorer can tell when this process is gone without having restored the bar.
        using var hostLease = TapHostLease.Acquire(LogLine);
        Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
        Application.ThreadException += (_, e) => LogCrash(e.Exception);
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            if (e.ExceptionObject is Exception ex) LogCrash(ex);
            // The process is going down: hand the stock taskbar back before Explorer is left with our patch.
            // (UI-thread exceptions go to ThreadException and the app keeps running, so they do not restore.)
            if (e.IsTerminating) EmergencyRestore("crash");
        };
        // Last chance on any orderly process exit (Environment.Exit, end of Main). A no-op when ExitApp
        // already restored: the gate knows nothing is patched.
        AppDomain.CurrentDomain.ProcessExit += (_, _) => EmergencyRestore("process exit");

        try
        {
            bool startMinimized = minimizedArg;
            if (!startMinimized)
            {
                try { startMinimized = ConfigStore.Load(ConfigStore.LocalConfigPath()).StartMinimized && File.Exists(ConfigStore.LocalConfigPath()); }
                catch { }
            }
            Application.Run(new TrayApp(startMinimized, updatedArg));
        }
        catch (Exception ex)
        {
            LogCrash(ex);
            EmergencyRestore("crash");
            try
            {
                MessageBox.Show(
                    S.CrashMessage(ex.Message),
                    S.AppName,
                    MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
            catch { /* headless */ }
        }
        finally
        {
            GC.KeepAlive(mutex);
            GC.KeepAlive(hostLease);
        }
    }

    [System.Runtime.InteropServices.DllImport("user32.dll")]
    private static extern bool SetProcessDpiAwarenessContext(IntPtr value);

    private static void EmergencyRestore(string reason)
    {
        try
        {
            TaskbarTapHost.EmergencyRestore(m => LogLine("Taskbar restore (" + reason + "): " + m));
        }
        catch { }
    }

    private static void LogLine(string message)
    {
        try
        {
            var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "AudioTaskbar");
            Directory.CreateDirectory(dir);
            File.AppendAllText(Path.Combine(dir, "app.log"), DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  " + message + Environment.NewLine);
        }
        catch { }
    }

    private static void LogCrash(Exception ex)
    {
        try
        {
            var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "AudioTaskbar");
            Directory.CreateDirectory(dir);
            File.AppendAllText(Path.Combine(dir, "app.log"),
                DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  CRASH: " + ex + Environment.NewLine);
        }
        catch { }
    }
}
