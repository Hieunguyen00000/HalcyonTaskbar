// TaskbarTap.cpp
// Clean-room helper for Halcyon Taskbar (v2 protocol since 5.1.1: persistent, reusable).
// Uses the documented XAML Diagnostics API (xamlom.h / InitializeXamlDiagnosticsEx)
// to make the Windows 11 taskbar background fill transparent.
//
// Written from public Microsoft documentation and the Windows SDK header
// xamlom.h. Not derived from TranslucentTB (GPLv3) or windhawk-mods (GPLv3).
//
// The host process (AudioTaskbar.exe) calls InitializeXamlDiagnosticsEx,
// which loads this DLL into explorer.exe and creates CLSID_TaskbarTap
// (IObjectWithSite). We walk visual-tree mutations, match elements by
// x:Name (BackgroundFill / BackgroundStroke) so we keep working when
// the 26H2/26300 tree wraps TaskbarFrame, replace Fill / Visibility,
// and restore the originals on request.

#define INITGUID
#include <windows.h>
#include <initguid.h>
#include <objbase.h>
#include <ocidl.h>
#include <inspectable.h>
#include <xamlom.h>
#include <shlwapi.h>
#include <shlobj.h>
#include <strsafe.h>
#include <new>
#include <stdlib.h>

// {E8A31B2C-7D4F-4C19-B6A1-9F3E2C8D4A10}
static const CLSID CLSID_TaskbarTap =
{ 0xe8a31b2c, 0x7d4f, 0x4c19, { 0xb6, 0xa1, 0x9f, 0x3e, 0x2c, 0x8d, 0x4a, 0x10 } };

static const wchar_t kReadyEvent[]   = L"Local\\AudioTaskbar.Tap.Ready";
static const wchar_t kRestoreEvent[] = L"Local\\AudioTaskbar.Tap.Restore";
static const wchar_t kStopEvent[]    = L"Local\\AudioTaskbar.Tap.Stop";
static const wchar_t kStoppedEvent[] = L"Local\\AudioTaskbar.Tap.Stopped";
static const wchar_t kAppliedEvent[] = L"Local\\AudioTaskbar.Tap.Applied";
static const wchar_t kApplyEvent[]    = L"Local\\AudioTaskbar.Tap.Apply";
// v2 (AudioTaskbar 5.1.1): the TAP is a persistent in-Explorer service. While this event
// exists the watcher is alive and can be re-enabled with Apply — the host must NOT call
// InitializeXamlDiagnosticsEx again for this Explorer.
// Protocol v3 (5.1.1): all XAML work happens on the XAML UI thread (posted to a message-only
// window created there); the worker thread only waits on events and never touches XAML.
static const wchar_t kAliveEvent[]    = L"Local\\AudioTaskbar.Tap.Alive3";
// Created once at DLL load and never closed: proves a v3 (teardown-safe) copy is in this
// Explorer, so a fresh injection after its site was released is safe.
static const wchar_t kLoadedEvent[]   = L"Local\\AudioTaskbar.Tap.Loaded3";
static const wchar_t kRestoredEvent[] = L"Local\\AudioTaskbar.Tap.Restored";
// Exact-restore TAP: created once at DLL load. Tells the host this copy writes the captured originals back on restore
// (older copies cleared the stock fill) and watches the host lease below.
static const wchar_t kExactRestoreEvent[] = L"Local\\AudioTaskbar.Tap.ExactRestore";
// Host lease: the host owns this mutex for its whole life. When it is free, abandoned or gone while the bar is
// ours (End task, a crash that skipped every handler, an uninstaller that had to kill the process), the
// worker hands the stock taskbar back by itself.
static const wchar_t kHostLeaseMutex[] = L"Local\\AudioTaskbar.Tap.HostLease";
static HANDLE g_exactRestore = nullptr;
// Light-mode tray (v5.5.0): with the stock fill hidden, Windows' black light-mode tray glyphs and clock sit on the
// scene. While the host holds this event set, the tray root gets RequestedTheme=Dark (white glyphs and text, like
// the stock dark taskbar). The value in effect is captured first and written back on restore, like every patch.
static const wchar_t kTrayDarkEvent[] = L"Local\\AudioTaskbar.Tap.TrayDark";
// Created at DLL load; set while at least one tray element carries our RequestedTheme, reset otherwise.
static const wchar_t kTrayThemedEvent[] = L"Local\\AudioTaskbar.Tap.TrayThemed";
static HANDLE g_trayThemed = nullptr;
// White tray text (v5.5.0, second pass): RequestedTheme alone is not trusted to reach every tray text, so each
// TextBlock / FontIcon below the tray root that still renders dark also gets Foreground=white (captured first,
// written back on restore). Created at DLL load: tells the host this copy can do it (an older copy left in Explorer
// cannot, and the host then asks for one Explorer restart).
static const wchar_t kTrayWhiteEvent[] = L"Local\\AudioTaskbar.Tap.TrayWhite2";
static HANDLE g_trayWhite = nullptr;

static bool TrayDarkWanted()
{
    HANDLE h = OpenEventW(SYNCHRONIZE, FALSE, kTrayDarkEvent);
    if (!h) return false;
    bool on = WaitForSingleObject(h, 0) == WAIT_OBJECT_0;
    CloseHandle(h);
    return on;
}

static bool IsTrayRoot(const wchar_t* name, const wchar_t* type)
{
    return lstrcmpiW(type, L"SystemTray.SystemTrayFrame") == 0 || lstrcmpiW(name, L"SystemTrayFrameGrid") == 0;
}

static bool EndsWith(const wchar_t* s, const wchar_t* tail)
{
    size_t n = lstrlenW(s), m = lstrlenW(tail);
    return n >= m && lstrcmpW(s + n - m, tail) == 0;
}

// Text and glyph elements inside the tray: the clock and date, the chevron, network / volume / battery and other
// Segoe Fluent glyphs. Notification-area icons of other apps are bitmaps (Image) and are left alone.
static bool IsTrayTextType(const wchar_t* type)
{
    return EndsWith(type, L".Controls.TextBlock") || EndsWith(type, L".Controls.FontIcon") ||
           EndsWith(type, L".Controls.SymbolIcon") || EndsWith(type, L".Controls.PathIcon") ||
           EndsWith(type, L".Controls.AnimatedIcon");
}

// "#AARRGGBB" / "#RRGGBB": true when the colour reads as light text (white-ish and mostly opaque).
static bool ParseLightColor(const wchar_t* v, bool* light)
{
    if (!v || v[0] != L'#') return false;
    size_t n = lstrlenW(v + 1);
    if (n != 8 && n != 6) return false;
    wchar_t* end = nullptr;
    unsigned long c = wcstoul(v + 1, &end, 16);
    if (!end || *end) return false;
    unsigned a = n == 8 ? (c >> 24) & 0xFF : 0xFF, r = (c >> 16) & 0xFF, g = (c >> 8) & 0xFF, b = c & 0xFF;
    *light = a >= 0xB0 && (r * 2126 + g * 7152 + b * 722) / 10000 >= 0xC0;
    return true;
}
static HANDLE g_alive = nullptr;
static HANDLE g_loaded = nullptr;
static HWND g_msgWnd = nullptr;
static const UINT WM_TAP_RESTORE = WM_APP + 0x41;
static const UINT WM_TAP_APPLY   = WM_APP + 0x42;
class TapSite;
static TapSite* g_site = nullptr;          // only touched on the XAML UI thread

static LONG g_locks = 0;
static HINSTANCE g_hinst = nullptr;

static void Log(const wchar_t* fmt, ...)
{
    wchar_t line[1024];
    va_list ap;
    va_start(ap, fmt);
    StringCchVPrintfW(line, 1024, fmt, ap);
    va_end(ap);

    wchar_t path[MAX_PATH] = {};
    if (FAILED(SHGetFolderPathW(nullptr, 0x001c /*CSIDL_LOCAL_APPDATA*/, nullptr, 0, path)))
        return;
    StringCchCatW(path, MAX_PATH, L"\\AudioTaskbar");
    CreateDirectoryW(path, nullptr);
    StringCchCatW(path, MAX_PATH, L"\\app.log");

    SYSTEMTIME st;
    GetLocalTime(&st);
    wchar_t stamped[1200];
    StringCchPrintfW(stamped, 1200, L"%04u-%02u-%02u %02u:%02u:%02u  [TAP] %s\r\n",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, line);

    HANDLE h = CreateFileW(path, FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE,
                           nullptr, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return;
    int bytes = WideCharToMultiByte(CP_UTF8, 0, stamped, -1, nullptr, 0, nullptr, nullptr);
    if (bytes > 1)
    {
        char* utf8 = (char*)LocalAlloc(LPTR, bytes);
        if (utf8)
        {
            WideCharToMultiByte(CP_UTF8, 0, stamped, -1, utf8, bytes, nullptr, nullptr);
            DWORD wr = 0;
            WriteFile(h, utf8, (DWORD)bytes - 1, &wr, nullptr);
            LocalFree(utf8);
        }
    }
    CloseHandle(h);
}

static void WriteStatus(const wchar_t* state, int patched, const wchar_t* error)
{
    wchar_t path[MAX_PATH] = {};
    if (FAILED(SHGetFolderPathW(nullptr, 0x001c, nullptr, 0, path)))
        return;
    StringCchCatW(path, MAX_PATH, L"\\AudioTaskbar\\tap-status.txt");
    wchar_t body[512];
    StringCchPrintfW(body, 512, L"state=%s\r\npatched=%d\r\nerror=%s\r\n",
        state ? state : L"unknown", patched, error ? error : L"");
    HANDLE h = CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ, nullptr, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL, nullptr);
    if (h == INVALID_HANDLE_VALUE) return;
    int bytes = WideCharToMultiByte(CP_UTF8, 0, body, -1, nullptr, 0, nullptr, nullptr);
    if (bytes > 1)
    {
        char* utf8 = (char*)LocalAlloc(LPTR, bytes);
        if (utf8)
        {
            WideCharToMultiByte(CP_UTF8, 0, body, -1, utf8, bytes, nullptr, nullptr);
            DWORD wr = 0;
            WriteFile(h, utf8, (DWORD)bytes - 1, &wr, nullptr);
            LocalFree(utf8);
        }
    }
    CloseHandle(h);
}


// ---------- patched element record ----------
// Exact restore: every change keeps what Explorer had right before it, and a restore writes exactly that back.
// Earlier builds always restored with ClearProperty. On the 26H2 taskbar the stock BackgroundFill brush is
// set by the TaskbarBackground template, which XAML reports as the element's own value, so ClearProperty
// removed the stock brush instead of returning to it and the bar stayed see-through after the app quit.
// The main patch is now Opacity=0 on BackgroundFill / BackgroundStroke: Explorer does not set Opacity on
// them, so the stock Fill brush (and its theme binding) is never replaced at all, and the restore is a plain
// ClearProperty of a property we were the only one to set. If Opacity cannot be patched, the older Fill /
// Visibility patch is used, again with the captured original written back on restore.
enum RestoreKind { RestoreClear = 0, RestoreHandle = 1, RestoreText = 2 };

static const int kTextMax = 128;

struct PatchRecord
{
    InstanceHandle element;
    wchar_t elementType[kTextMax];
    bool isFill;              // BackgroundFill, else BackgroundStroke (or the tray root)
    bool isTray;              // tray root or tray text: only while the host asks for a white tray
    bool trayText;            // tray TextBlock / FontIcon: Foreground=white patch (else RequestedTheme on the root)
    bool active;              // our value is on the element right now
    bool removed;             // element left the tree: never touch its handle again
    bool viaOpacity;          // Opacity=0 patch (else legacy Fill / Visibility)
    unsigned int propIndex;   // the property we changed (valid once applied)
    RestoreKind restoreKind;  // how to put the captured original back
    InstanceHandle savedHandle;
    wchar_t savedType[kTextMax];
    wchar_t savedValue[kTextMax];
};

// The effective value of one property, read from GetPropertyValuesChain before we change it.
struct PropSnapshot
{
    bool found;
    unsigned int index;
    int source;               // BaseValueSource of the effective entry
    bool isNull;
    bool isHandle;
    bool textComplete;        // value / type fit in the buffers
    InstanceHandle handle;
    wchar_t valueType[kTextMax];
    wchar_t value[kTextMax];
};

static const int kMaxPatches = 384;
static const int kMaxTrayNodes = 4096;
static const int kMaxLogNames = 48;
static const int kMaxLogTray = 24;

static void FreeChain(PropertyChainSource* sources, unsigned int sourceCount,
                      PropertyChainValue* props, unsigned int propCount)
{
    if (sources)
    {
        for (unsigned int i = 0; i < sourceCount; ++i)
        {
            SysFreeString(sources[i].TargetType);
            SysFreeString(sources[i].Name);
            SysFreeString(sources[i].SrcInfo.FileName);
            SysFreeString(sources[i].SrcInfo.Hash);
        }
        CoTaskMemFree(sources);
    }
    if (props)
    {
        for (unsigned int i = 0; i < propCount; ++i)
        {
            SysFreeString(props[i].Type);
            SysFreeString(props[i].DeclaringType);
            SysFreeString(props[i].ValueType);
            SysFreeString(props[i].ItemType);
            SysFreeString(props[i].Value);
            SysFreeString(props[i].PropertyName);
        }
        CoTaskMemFree(props);
    }
}

static bool CopyText(wchar_t* dst, const wchar_t* src)
{
    dst[0] = 0;
    if (!src) return true;
    return SUCCEEDED(StringCchCopyW(dst, kTextMax, src));
}

// Sources whose value is not the element's own (local) value: ClearProperty returns to them exactly.
static bool ClearRestoresSource(int source)
{
    switch (source)
    {
    case BaseValueSourceDefault:
    case BaseValueSourceBuiltInStyle:
    case BaseValueSourceStyle:
    case Inherited:
    case DefaultStyleTrigger:
    case StyleTrigger:
    case ImplicitStyleReference:
        return true;
    default:
        // Local, ParentTemplate (reported as local on UWP XAML), triggers, visual states, unknown:
        // write the captured value back instead of clearing it.
        return false;
    }
}

class TapSite;

class TreeWatcher : public IVisualTreeServiceCallback2
{
public:
    TreeWatcher() : m_ref(1), m_diag(nullptr), m_svc(nullptr),
                    m_patchCount(0), m_loggedNames(0), m_advised(false), m_enabled(true) {}

    void Init(IXamlDiagnostics* diag, IVisualTreeService* svc)
    {
        if (m_diag) m_diag->Release();
        if (m_svc) m_svc->Release();
        m_diag = diag;
        m_svc = svc;
        if (m_diag) m_diag->AddRef();
        if (m_svc) m_svc->AddRef();
    }

    HRESULT Advise()
    {
        if (!m_svc) return E_POINTER;
        HRESULT hr = m_svc->AdviseVisualTreeChange(this);
        m_advised = SUCCEEDED(hr);
        return hr;
    }

    bool Enabled() const { return m_enabled; }

    void RestoreAll()
    {
        m_enabled = false; // new BackgroundFill elements are only remembered until Apply
        int n = 0;
        if (m_svc)
        {
            for (int i = 0; i < m_patchCount; ++i)
            {
                PatchRecord& r = m_patches[i];
                if (!r.active || r.removed) continue;
                RestoreRecord(r);
                ++n;
            }
        }
        Log(L"Restored %d patched element(s) to their captured originals.", n);
        UpdateTrayThemedSignal();
        WriteStatus(L"restored", 0, L"");
        HANDLE ev = OpenEventW(EVENT_MODIFY_STATE, FALSE, kRestoredEvent);
        if (ev) { SetEvent(ev); CloseHandle(ev); }
    }

    void ReapplyAll()
    {
        m_enabled = true;
        if (!m_svc) return;
        int n = 0;
        bool wantTray = TrayDarkWanted();
        for (int i = 0; i < m_patchCount; ++i)
        {
            PatchRecord& r = m_patches[i];
            if (r.removed) continue;
            if (r.isTray)
            {
                // Follows the host's request on every Apply: on when asked, back to the original when not.
                if (wantTray && !r.active) ApplyRecord(r);
                else if (!wantTray && r.active) RestoreRecord(r);
                continue;
            }
            // Already ours: patching again would capture our own value as the "original".
            if (r.active || SUCCEEDED(ApplyRecord(r))) ++n;
        }
        UpdateTrayThemedSignal();
        Log(L"Reapplied %d element(s); light-mode tray %s (%d white text).", n, wantTray ? L"on" : L"off", ActiveTrayText());
        WriteStatus(n > 0 ? L"patched" : L"reapply-empty", n, L"");
        HANDLE ev = OpenEventW(EVENT_MODIFY_STATE, FALSE, kAppliedEvent);
        if (ev) { SetEvent(ev); CloseHandle(ev); }
    }

    void Shutdown()
    {
        RestoreAll();
        if (m_advised && m_svc)
        {
            m_svc->UnadviseVisualTreeChange(this);
            m_advised = false;
        }
        if (m_diag) { m_diag->Release(); m_diag = nullptr; }
        if (m_svc) { m_svc->Release(); m_svc = nullptr; }
    }

    // Background patches only: the host treats "patched > 0" as a working fill patch.
    int ActivePatches() const
    {
        int n = 0;
        for (int i = 0; i < m_patchCount; ++i)
            if (m_patches[i].active && !m_patches[i].isTray) ++n;
        return n;
    }

    int ActiveTrayText() const
    {
        int n = 0;
        for (int i = 0; i < m_patchCount; ++i)
            if (m_patches[i].active && m_patches[i].trayText && !m_patches[i].removed) ++n;
        return n;
    }

    void UpdateTrayThemedSignal()
    {
        if (!g_trayThemed) return;
        bool any = false;
        for (int i = 0; i < m_patchCount && !any; ++i)
            any = m_patches[i].isTray && m_patches[i].active && !m_patches[i].removed;
        if (any) SetEvent(g_trayThemed); else ResetEvent(g_trayThemed);
    }

    // IUnknown
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (IsEqualIID(riid, IID_IUnknown) ||
            IsEqualIID(riid, IID_IVisualTreeServiceCallback) ||
            IsEqualIID(riid, IID_IVisualTreeServiceCallback2))
        {
            *ppv = static_cast<IVisualTreeServiceCallback2*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return (ULONG)InterlockedIncrement(&m_ref); }
    ULONG STDMETHODCALLTYPE Release() override
    {
        LONG c = InterlockedDecrement(&m_ref);
        if (c == 0) delete this;
        return (ULONG)c;
    }

    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(
        ParentChildRelation relation, VisualElement element, VisualMutationType mutation) override
    {
        // Never throw, never abort — an unhandled error here can take down Explorer.
        if (!m_svc) return S_OK;

        if (mutation == Remove)
        {
            for (int i = 0; i < m_patchCount; ++i)
            {
                if (m_patches[i].element == element.Handle)
                {
                    m_patches[i].active = false;
                    m_patches[i].removed = true;
                }
            }
            ForgetTrayNode(element.Handle);
            UpdateTrayThemedSignal();
            return S_OK;
        }

        const wchar_t* name = element.Name ? element.Name : L"";
        const wchar_t* type = element.Type ? element.Type : L"";

        if (m_loggedNames < kMaxLogNames)
        {
            if (lstrcmpiW(name, L"BackgroundFill") == 0 ||
                lstrcmpiW(name, L"BackgroundStroke") == 0 ||
                lstrcmpiW(name, L"TaskbarFrame") == 0 ||
                lstrcmpiW(name, L"BackgroundControl") == 0)
            {
                Log(L"tree add name='%s' type='%s' children=%u", name, type, element.NumChildren);
                ++m_loggedNames;
            }
        }

        if (m_loggedTray < kMaxLogTray && wcsncmp(type, L"SystemTray.", 11) == 0)
        {
            Log(L"tray add name='%s' type='%s'", name, type);
            ++m_loggedTray;
        }

        bool isFill = (lstrcmpiW(name, L"BackgroundFill") == 0);
        bool isStroke = (lstrcmpiW(name, L"BackgroundStroke") == 0);
        bool isTray = !isFill && !isStroke && IsTrayRoot(name, type);
        // Everything added below the tray root belongs to the tray (Explorer reports a parent before its children).
        bool inTray = isTray || (relation.Parent && IsTrayNode(relation.Parent));
        if (inTray) RememberTrayNode(element.Handle);
        bool isTrayText = !isFill && !isStroke && !isTray && inTray && IsTrayTextType(type);
        if (isTrayText) isTray = true;
        if (!isFill && !isStroke && !isTray) return S_OK;

        PatchRecord* r = FindOrAddRecord(element.Handle, type, isFill, isTray);
        if (r && isTrayText) r->trayText = true;
        if (!r) { Log(L"No room to track %s.", name); return S_OK; }

        if (!m_enabled)
        {
            // Host is not running (or asked for restore): remember the element so a later
            // Apply can patch it, but leave the stock taskbar background untouched.
            if (!isTrayText) Log(L"Remembered %s while disabled.", name);
            return S_OK;
        }
        if (r->active) return S_OK;
        if (isTray)
        {
            if (TrayDarkWanted() && SUCCEEDED(ApplyRecord(*r)) && !isTrayText)
                Log(L"Light-mode tray: RequestedTheme=Dark on '%s' type='%s'", name, type);
            UpdateTrayThemedSignal();
            return S_OK;
        }

        HRESULT hr = ApplyRecord(*r);
        if (SUCCEEDED(hr))
        {
            int n = ActivePatches();
            WriteStatus(L"patched", n, L"");
            HANDLE ev = OpenEventW(EVENT_MODIFY_STATE, FALSE, kAppliedEvent);
            if (ev) { SetEvent(ev); CloseHandle(ev); }
            Log(L"Patched %s via %s (active=%d) type='%s'", name, r->viaOpacity ? L"Opacity" : (isFill ? L"Fill" : L"Visibility"), n, type);
        }
        else
        {
            Log(L"Failed to patch %s hr=0x%08X type='%s'", name, hr, type);
        }
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE OnElementStateChanged(
        InstanceHandle, VisualElementState, LPCWSTR) noexcept override
    {
        return S_OK;
    }

private:
    bool IsTrayNode(InstanceHandle h) const
    {
        for (int i = 0; i < m_trayNodeCount; ++i)
            if (m_trayNodes[i] == h) return true;
        return false;
    }
    void RememberTrayNode(InstanceHandle h)
    {
        if (!h || IsTrayNode(h)) return;
        if (m_trayNodeCount < kMaxTrayNodes) m_trayNodes[m_trayNodeCount++] = h;
        else if (!m_trayNodesFull) { m_trayNodesFull = true; Log(L"Tray tree larger than %d nodes; later tray text is not tracked.", kMaxTrayNodes); }
    }
    void ForgetTrayNode(InstanceHandle h)
    {
        for (int i = 0; i < m_trayNodeCount; ++i)
            if (m_trayNodes[i] == h) { m_trayNodes[i] = m_trayNodes[--m_trayNodeCount]; return; }
    }

    PatchRecord* FindOrAddRecord(InstanceHandle element, const wchar_t* type, bool isFill, bool isTray)
    {
        for (int i = 0; i < m_patchCount; ++i)
            if (m_patches[i].element == element && !m_patches[i].removed)
                return &m_patches[i];
        if (m_patchCount >= kMaxPatches) Compact();
        if (m_patchCount >= kMaxPatches) return nullptr;
        PatchRecord& rec = m_patches[m_patchCount++];
        ZeroMemory(&rec, sizeof(rec));
        rec.element = element;
        CopyText(rec.elementType, type);
        rec.isFill = isFill;
        rec.isTray = isTray;
        return &rec;
    }

    HRESULT ReadProperty(InstanceHandle handle, const wchar_t* propName, PropSnapshot* snap)
    {
        ZeroMemory(snap, sizeof(*snap));
        snap->source = BaseValueSourceUnknown;
        unsigned int sourceCount = 0, propCount = 0;
        PropertyChainSource* sources = nullptr;
        PropertyChainValue* props = nullptr;
        HRESULT hr = m_svc->GetPropertyValuesChain(handle, &sourceCount, &sources, &propCount, &props);
        if (FAILED(hr)) return hr;
        int pick = -1;
        for (unsigned int i = 0; i < propCount; ++i)
        {
            if (!props[i].PropertyName || lstrcmpiW(props[i].PropertyName, propName) != 0) continue;
            if (pick < 0) pick = (int)i;
            // The chain lists every source of the property; the one that is not overridden is in effect.
            if (!props[i].Overridden) { pick = (int)i; break; }
        }
        if (pick >= 0)
        {
            const PropertyChainValue& v = props[pick];
            snap->found = true;
            snap->index = v.Index;
            if (v.PropertyChainIndex < sourceCount) snap->source = sources[v.PropertyChainIndex].Source;
            snap->isNull = (v.MetadataBits & IsValueNull) != 0;
            snap->isHandle = (v.MetadataBits & IsValueHandle) != 0;
            snap->textComplete = CopyText(snap->valueType, v.ValueType) && CopyText(snap->value, v.Value);
            if (snap->isHandle && v.Value && v.Value[0])
            {
                wchar_t* end = nullptr;
                unsigned long long h = _wcstoui64(v.Value, &end, 0);
                if (end && end != v.Value && *end == 0) snap->handle = (InstanceHandle)h;
            }
            hr = S_OK;
        }
        else hr = E_NOTFOUND;
        FreeChain(sources, sourceCount, props, propCount);
        return hr;
    }

    // Decide how the value in effect now will be written back. Called right before each change.
    void Capture(PatchRecord& r, const PropSnapshot& snap, const wchar_t* what)
    {
        r.savedHandle = 0;
        r.savedType[0] = 0;
        r.savedValue[0] = 0;
        if (ClearRestoresSource(snap.source) || snap.isNull)
            r.restoreKind = RestoreClear;
        else if (snap.isHandle && snap.handle)
        {
            r.restoreKind = RestoreHandle;
            r.savedHandle = snap.handle;
        }
        else if (!snap.isHandle && snap.textComplete && snap.valueType[0] && snap.value[0])
        {
            r.restoreKind = RestoreText;
            CopyText(r.savedType, snap.valueType);
            CopyText(r.savedValue, snap.value);
        }
        else
            r.restoreKind = RestoreClear; // nothing we can hold on to: best effort
        if (r.trayText && m_loggedText >= kMaxLogTray) return;
        if (r.trayText) ++m_loggedText;
        Log(L"Captured %s %s: source=%d null=%d handle=%d restore=%s value='%s'",
            r.trayText ? r.elementType : (r.isTray ? L"SystemTray" : (r.isFill ? L"BackgroundFill" : L"BackgroundStroke")), what, snap.source, snap.isNull ? 1 : 0,
            snap.isHandle ? 1 : 0,
            r.restoreKind == RestoreClear ? L"clear" : (r.restoreKind == RestoreHandle ? L"handle" : L"text"),
            snap.value);
    }

    void RestoreRecord(PatchRecord& r)
    {
        HRESULT hr = E_FAIL;
        if (r.restoreKind == RestoreHandle && r.savedHandle)
            hr = m_svc->SetProperty(r.element, r.savedHandle, r.propIndex);
        else if (r.restoreKind == RestoreText)
        {
            InstanceHandle val = 0;
            BSTR t = SysAllocString(r.savedType);
            BSTR v = SysAllocString(r.savedValue);
            if (t && v) hr = m_svc->CreateInstance(t, v, &val);
            if (t) SysFreeString(t);
            if (v) SysFreeString(v);
            if (SUCCEEDED(hr)) hr = m_svc->SetProperty(r.element, val, r.propIndex);
        }
        if (r.restoreKind == RestoreClear || FAILED(hr))
        {
            if (r.restoreKind != RestoreClear)
                Log(L"Writing the captured original back failed hr=0x%08X; clearing instead.", hr);
            m_svc->ClearProperty(r.element, r.propIndex);
        }
        r.active = false;
    }

    HRESULT CreateZeroOpacity(const wchar_t* reportedType, InstanceHandle* out)
    {
        const wchar_t* types[] = { reportedType, L"Double", L"Windows.Foundation.Double", L"System.Double" };
        HRESULT hr = E_FAIL;
        for (int i = 0; i < 4 && FAILED(hr); ++i)
        {
            if (!types[i] || !types[i][0]) continue;
            BSTR t = SysAllocString(types[i]);
            BSTR v = SysAllocString(L"0");
            if (t && v) hr = m_svc->CreateInstance(t, v, out);
            if (t) SysFreeString(t);
            if (v) SysFreeString(v);
        }
        return hr;
    }

    // Tray root: capture RequestedTheme, then set Dark so the light-mode glyphs and clock render white.
    HRESULT ApplyTrayTheme(PatchRecord& r)
    {
        PropSnapshot snap;
        HRESULT hr = ReadProperty(r.element, L"RequestedTheme", &snap);
        if (FAILED(hr)) { Log(L"Light-mode tray: RequestedTheme not found hr=0x%08X", hr); return hr; }
        const wchar_t* types[] = { snap.valueType, L"Windows.UI.Xaml.ElementTheme", L"Microsoft.UI.Xaml.ElementTheme" };
        InstanceHandle val = 0;
        hr = E_FAIL;
        for (int i = 0; i < 3 && FAILED(hr); ++i)
        {
            if (!types[i] || !types[i][0]) continue;
            BSTR t = SysAllocString(types[i]);
            BSTR v = SysAllocString(L"Dark");
            if (t && v) hr = m_svc->CreateInstance(t, v, &val);
            if (t) SysFreeString(t);
            if (v) SysFreeString(v);
        }
        if (FAILED(hr)) { Log(L"Light-mode tray: could not create ElementTheme.Dark hr=0x%08X", hr); return hr; }
        Capture(r, snap, L"RequestedTheme");
        hr = m_svc->SetProperty(r.element, val, snap.index);
        if (FAILED(hr)) { Log(L"Light-mode tray: SetProperty failed hr=0x%08X", hr); return hr; }
        r.viaOpacity = false;
        r.propIndex = snap.index;
        r.active = true;
        return S_OK;
    }

    // Tray text / glyph: capture Foreground, then put a white brush on it. Text that already renders light (for
    // example because RequestedTheme=Dark on the root reached it) is left alone, so its theme binding is kept.
    HRESULT ApplyTrayText(PatchRecord& r)
    {
        PropSnapshot snap;
        HRESULT hr = ReadProperty(r.element, L"Foreground", &snap);
        if (FAILED(hr)) return hr;
        if (snap.isHandle && snap.handle && BrushIsLight(snap.handle)) return S_FALSE;
        InstanceHandle val = 0;
        hr = CreateSolidBrush(r.elementType, L"#FFFFFFFF", L"White", &val);
        if (FAILED(hr)) { Log(L"Tray text: could not create a white brush hr=0x%08X", hr); return hr; }
        Capture(r, snap, L"Foreground");
        hr = m_svc->SetProperty(r.element, val, snap.index);
        if (FAILED(hr)) { Log(L"Tray text: SetProperty(Foreground) failed hr=0x%08X type='%s'", hr, r.elementType); return hr; }
        r.viaOpacity = false;
        r.propIndex = snap.index;
        r.active = true;
        return S_OK;
    }

    // Solid brush whose Color reads as light text. Unknown (not a solid brush, unreadable) = not light.
    bool BrushIsLight(InstanceHandle brush)
    {
        PropSnapshot c;
        if (FAILED(ReadProperty(brush, L"Color", &c)) || c.isHandle) return false;
        bool light = false;
        return ParseLightColor(c.value, &light) && light;
    }

    // Capture the value in effect, then put ours on. Opacity first; Fill / Visibility only as a fallback.
    HRESULT ApplyRecord(PatchRecord& r)
    {
        if (!m_svc || r.removed) return E_FAIL;
        if (r.trayText) return ApplyTrayText(r);
        if (r.isTray) return ApplyTrayTheme(r);
        PropSnapshot snap;
        InstanceHandle val = 0;
        HRESULT hr = ReadProperty(r.element, L"Opacity", &snap);
        if (SUCCEEDED(hr)) hr = CreateZeroOpacity(snap.valueType, &val);
        if (SUCCEEDED(hr))
        {
            Capture(r, snap, L"Opacity");
            hr = m_svc->SetProperty(r.element, val, snap.index);
            if (SUCCEEDED(hr))
            {
                r.viaOpacity = true;
                r.propIndex = snap.index;
                r.active = true;
                return S_OK;
            }
        }
        Log(L"Opacity patch unavailable (hr=0x%08X); using the %s patch.", hr, r.isFill ? L"Fill" : L"Visibility");

        const wchar_t* prop = r.isFill ? L"Fill" : L"Visibility";
        hr = ReadProperty(r.element, prop, &snap);
        if (FAILED(hr) && !r.isFill) { prop = L"Fill"; hr = ReadProperty(r.element, prop, &snap); }
        if (FAILED(hr)) return hr;
        bool fillProp = lstrcmpiW(prop, L"Fill") == 0;
        hr = fillProp ? CreateTransparentBrush(r.elementType, &val) : CreateCollapsed(&val);
        if (FAILED(hr)) return hr;
        Capture(r, snap, prop);
        hr = m_svc->SetProperty(r.element, val, snap.index);
        if (FAILED(hr)) return hr;
        r.viaOpacity = false;
        r.propIndex = snap.index;
        r.active = true;
        return S_OK;
    }

    const wchar_t* BrushTypeFromElementType(const wchar_t* type)
    {
        if (type && wcsstr(type, L"Microsoft.UI.Xaml"))
            return L"Microsoft.UI.Xaml.Media.SolidColorBrush";
        return L"Windows.UI.Xaml.Media.SolidColorBrush";
    }

    HRESULT CreateTransparentBrush(const wchar_t* elementType, InstanceHandle* outHandle)
    {
        return CreateSolidBrush(elementType, L"#00000000", L"Transparent", outHandle);
    }

    HRESULT CreateSolidBrush(const wchar_t* elementType, const wchar_t* argb, const wchar_t* named, InstanceHandle* outHandle)
    {
        const wchar_t* typ = BrushTypeFromElementType(elementType);
        BSTR t = SysAllocString(typ);
        BSTR v = SysAllocString(argb);
        HRESULT hr = E_FAIL;
        if (t && v)
            hr = m_svc->CreateInstance(t, v, outHandle);
        if (FAILED(hr) && t)
        {
            SysFreeString(v);
            v = SysAllocString(named);
            if (v) hr = m_svc->CreateInstance(t, v, outHandle);
        }
        if (t) SysFreeString(t);
        if (v) SysFreeString(v);
        return hr;
    }

    HRESULT CreateCollapsed(InstanceHandle* outHandle)
    {
        // Try both XAML stacks.
        const wchar_t* types[] = {
            L"Windows.UI.Xaml.Visibility",
            L"Microsoft.UI.Xaml.Visibility"
        };
        HRESULT hr = E_FAIL;
        for (int i = 0; i < 2 && FAILED(hr); ++i)
        {
            BSTR t = SysAllocString(types[i]);
            BSTR v = SysAllocString(L"Collapsed");
            if (t && v) hr = m_svc->CreateInstance(t, v, outHandle);
            if (t) SysFreeString(t);
            if (v) SysFreeString(v);
        }
        return hr;
    }

    void Compact()
    {
        int w = 0;
        for (int i = 0; i < m_patchCount; ++i)
            if (!m_patches[i].removed) m_patches[w++] = m_patches[i];
        m_patchCount = w;
    }

    LONG m_ref;
    IXamlDiagnostics* m_diag;
    IVisualTreeService* m_svc;
    PatchRecord m_patches[kMaxPatches];
    int m_patchCount;
    int m_loggedNames;
    int m_loggedTray = 0;
    int m_loggedText = 0;
    InstanceHandle m_trayNodes[kMaxTrayNodes] = {};
    int m_trayNodeCount = 0;
    bool m_trayNodesFull = false;
    bool m_advised;
    volatile bool m_enabled;
};

class TapSite : public IObjectWithSite
{
public:
    TapSite() : m_ref(1), m_site(nullptr), m_watcher(nullptr), m_worker(nullptr), m_stop(FALSE) {}

    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (IsEqualIID(riid, IID_IUnknown) || IsEqualIID(riid, IID_IObjectWithSite))
        {
            *ppv = static_cast<IObjectWithSite*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return (ULONG)InterlockedIncrement(&m_ref); }
    ULONG STDMETHODCALLTYPE Release() override
    {
        LONG c = InterlockedDecrement(&m_ref);
        if (c == 0) delete this;
        return (ULONG)c;
    }

    // Called on the XAML UI thread via the message window.
    void OnRestore() { if (m_watcher) m_watcher->RestoreAll(); }
    void OnApply()   { if (m_watcher) m_watcher->ReapplyAll(); }

    static LRESULT CALLBACK MsgWndProc(HWND h, UINT msg, WPARAM wp, LPARAM lp)
    {
        if (msg == WM_TAP_RESTORE || msg == WM_TAP_APPLY)
        {
            TapSite* site = g_site;
            if (!site) { Log(L"%s ignored: no active site.", msg == WM_TAP_RESTORE ? L"Restore" : L"Apply"); return 0; }
            site->AddRef();
            if (msg == WM_TAP_RESTORE) site->OnRestore(); else site->OnApply();
            site->Release();
            return 0;
        }
        return DefWindowProcW(h, msg, wp, lp);
    }

    static void EnsureMsgWindow()
    {
        if (g_msgWnd && IsWindow(g_msgWnd)) return;
        WNDCLASSW wc{};
        wc.lpfnWndProc = MsgWndProc;
        wc.hInstance = g_hinst;
        wc.lpszClassName = L"AudioTaskbarTapMsg3";
        RegisterClassW(&wc); // may already exist: fine
        g_msgWnd = CreateWindowExW(0, L"AudioTaskbarTapMsg3", L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, g_hinst, nullptr);
        Log(L"UI-thread message window %s (tid %u).", g_msgWnd ? L"ready" : L"FAILED", GetCurrentThreadId());
    }

    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* pUnkSite) override
    {
        if (m_site) { m_site->Release(); m_site = nullptr; }

        if (!pUnkSite)
        {
            Log(L"SetSite(null) — tearing down (tid %u).", GetCurrentThreadId());
            Teardown();
            return S_OK;
        }

        m_site = pUnkSite;
        m_site->AddRef();
        // SetSite runs on the XAML UI thread: host the message window here so Restore/Apply
        // are executed on this thread (IVisualTreeService is not thread-safe).
        EnsureMsgWindow();
        g_site = this;

        IXamlDiagnostics* diag = nullptr;
        IVisualTreeService* svc = nullptr;
        HRESULT hr = pUnkSite->QueryInterface(IID_IXamlDiagnostics, (void**)&diag);
        if (FAILED(hr))
        {
            Log(L"QI IXamlDiagnostics failed 0x%08X", hr);
            WriteStatus(L"error", 0, L"QI IXamlDiagnostics failed");
            return hr;
        }
        hr = pUnkSite->QueryInterface(IID_IVisualTreeService, (void**)&svc);
        if (FAILED(hr))
        {
            Log(L"QI IVisualTreeService failed 0x%08X", hr);
            WriteStatus(L"error", 0, L"QI IVisualTreeService failed");
            diag->Release();
            return hr;
        }

        if (m_watcher)
        {
            m_watcher->Shutdown();
            m_watcher->Release();
            m_watcher = nullptr;
        }
        m_watcher = new (std::nothrow) TreeWatcher();
        if (!m_watcher)
        {
            diag->Release();
            svc->Release();
            return E_OUTOFMEMORY;
        }
        m_watcher->Init(diag, svc);
        diag->Release();
        svc->Release();

        // Advise on a fresh thread — calling it on the SetSite thread can hang.
        InterlockedIncrement(&g_locks);
        HANDLE th = CreateThread(nullptr, 0, AdviseProc, this, 0, nullptr);
        if (th) CloseHandle(th);
        else InterlockedDecrement(&g_locks);

        if (!m_worker)
        {
            m_stop = FALSE;
            InterlockedIncrement(&g_locks);
            AddRef(); // the worker holds a reference until it exits
            m_worker = CreateThread(nullptr, 0, WorkerProc, this, 0, nullptr);
            if (!m_worker) { Release(); InterlockedDecrement(&g_locks); }
        }
        return S_OK;
    }

    HRESULT STDMETHODCALLTYPE GetSite(REFIID riid, void** ppvSite) override
    {
        if (!ppvSite) return E_POINTER;
        *ppvSite = nullptr;
        if (!m_site) return E_FAIL;
        return m_site->QueryInterface(riid, ppvSite);
    }

private:
    static DWORD WINAPI AdviseProc(LPVOID param)
    {
        TapSite* self = static_cast<TapSite*>(param);
        CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
        if (self->m_watcher)
        {
            HRESULT hr = self->m_watcher->Advise();
            Log(L"AdviseVisualTreeChange hr=0x%08X", hr);
            int n = self->m_watcher->ActivePatches();
            if (SUCCEEDED(hr) || n > 0)
            {
                if (FAILED(hr))
                    Log(L"Advise returned 0x%08X but %d element(s) were already patched — continuing.", hr, n);
                WriteStatus(n > 0 ? L"patched" : L"advised", n, L"");
                HANDLE ev = OpenEventW(EVENT_MODIFY_STATE, FALSE, kReadyEvent);
                if (ev) { SetEvent(ev); CloseHandle(ev); }
                else Log(L"OpenEvent Ready failed %u", GetLastError());
            }
            else
            {
                wchar_t err[64];
                StringCchPrintfW(err, 64, L"Advise failed 0x%08X", hr);
                WriteStatus(L"error", 0, err);
            }
        }
        CoUninitialize();
        InterlockedDecrement(&g_locks);
        return 0;
    }

    // True while a host process owns the lease. Takes the mutex for an instant when it is free (or abandoned
    // by a host that died) and releases it right away, so a starting host can always take it.
    static bool HostLeaseHeld()
    {
        HANDLE m = OpenMutexW(SYNCHRONIZE | MUTEX_MODIFY_STATE, FALSE, kHostLeaseMutex);
        if (!m) return false;
        DWORD w = WaitForSingleObject(m, 0);
        bool held = (w == WAIT_TIMEOUT);
        if (w == WAIT_OBJECT_0 || w == WAIT_ABANDONED) ReleaseMutex(m);
        CloseHandle(m);
        return held;
    }

    static DWORD WINAPI WorkerProc(LPVOID param)
    {
        TapSite* self = static_cast<TapSite*>(param);
        HANDLE evRestore = CreateEventW(nullptr, TRUE, FALSE, kRestoreEvent);
        HANDLE evApply = CreateEventW(nullptr, TRUE, FALSE, kApplyEvent);
        HANDLE evStop = CreateEventW(nullptr, TRUE, FALSE, kStopEvent);
        HANDLE handles[3] = { evRestore, evApply, evStop };
        // Persistent-service marker: exists while this worker (and its XAML site) is alive.
        if (!g_alive) g_alive = CreateEventW(nullptr, TRUE, FALSE, kAliveEvent);
        Log(L"TAP service alive (v3: reusable, UI-thread dispatch, host lease watch).");
        bool hostSeen = false;   // armed once a host holding the lease was seen
        for (;;)
        {
            DWORD w = WaitForMultipleObjects(3, handles, FALSE, 500);
            if (self->m_stop) break;
            if (w == WAIT_TIMEOUT)
            {
                if (HostLeaseHeld()) hostSeen = true;
                else if (hostSeen)
                {
                    // Hosts without the lease (older builds) never take the lease, so this only fires for a host that had it.
                    hostSeen = false;
                    Log(L"Host left without handing the taskbar back — restoring the stock taskbar.");
                    if (g_msgWnd) PostMessageW(g_msgWnd, WM_TAP_RESTORE, 0, 0);
                }
            }
            else if (w == WAIT_OBJECT_0)
            {
                ResetEvent(evRestore);
                // The host asked for the stock bar back. A later lease drop is a
                // clean exit, not a crash that skipped every handler.
                hostSeen = false;
                Log(L"Restore requested.");
                if (g_msgWnd) PostMessageW(g_msgWnd, WM_TAP_RESTORE, 0, 0);
            }
            else if (w == WAIT_OBJECT_0 + 1)
            {
                ResetEvent(evApply);
                Log(L"Reapply requested.");
                if (g_msgWnd) PostMessageW(g_msgWnd, WM_TAP_APPLY, 0, 0);
            }
            else if (w == WAIT_OBJECT_0 + 2)
            {
                // v3 hosts never send Stop; ignore stray signals (e.g. from an old host build).
                ResetEvent(evStop);
                Log(L"Stop ignored (v3 TAP is persistent; restore instead).");
                if (g_msgWnd) PostMessageW(g_msgWnd, WM_TAP_RESTORE, 0, 0);
            }
        }
        // Only reached after Teardown (SetSite(null)) on the UI thread; never touch XAML here.
        if (g_alive) { CloseHandle(g_alive); g_alive = nullptr; }
        Log(L"Worker exit (site released).");
        if (evRestore) CloseHandle(evRestore);
        if (evApply) CloseHandle(evApply);
        if (evStop) CloseHandle(evStop);
        HANDLE evStopped = OpenEventW(EVENT_MODIFY_STATE, FALSE, kStoppedEvent);
        if (evStopped) { SetEvent(evStopped); CloseHandle(evStopped); }
        self->Release();
        InterlockedDecrement(&g_locks);
        return 0;
    }

    void Teardown()
    {
        // UI thread. The worker only polls m_stop, it never calls into the watcher.
        m_stop = TRUE;
        if (g_site == this) g_site = nullptr;
        if (g_alive) { CloseHandle(g_alive); g_alive = nullptr; } // host will inject a fresh copy
        if (m_worker) { CloseHandle(m_worker); m_worker = nullptr; }
        if (m_watcher)
        {
            m_watcher->Shutdown();
            m_watcher->Release();
            m_watcher = nullptr;
        }
    }

    LONG m_ref;
    IUnknown* m_site;
    TreeWatcher* m_watcher;
    HANDLE m_worker;
    volatile BOOL m_stop;
};

class ClassFactory : public IClassFactory
{
public:
    ClassFactory() : m_ref(1) {}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID riid, void** ppv) override
    {
        if (!ppv) return E_POINTER;
        *ppv = nullptr;
        if (IsEqualIID(riid, IID_IUnknown) || IsEqualIID(riid, IID_IClassFactory))
        {
            *ppv = static_cast<IClassFactory*>(this);
            AddRef();
            return S_OK;
        }
        return E_NOINTERFACE;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return (ULONG)InterlockedIncrement(&m_ref); }
    ULONG STDMETHODCALLTYPE Release() override
    {
        LONG c = InterlockedDecrement(&m_ref);
        if (c == 0) delete this;
        return (ULONG)c;
    }
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID riid, void** ppv) override
    {
        if (outer) return CLASS_E_NOAGGREGATION;
        TapSite* obj = new (std::nothrow) TapSite();
        if (!obj) return E_OUTOFMEMORY;
        HRESULT hr = obj->QueryInterface(riid, ppv);
        obj->Release();
        return hr;
    }
    HRESULT STDMETHODCALLTYPE LockServer(BOOL lock) override
    {
        if (lock) InterlockedIncrement(&g_locks);
        else InterlockedDecrement(&g_locks);
        return S_OK;
    }
private:
    LONG m_ref;
};

extern "C" BOOL WINAPI DllMain(HINSTANCE h, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH)
    {
        g_hinst = h;
        DisableThreadLibraryCalls(h);
        if (!g_loaded) g_loaded = CreateEventW(nullptr, TRUE, FALSE, kLoadedEvent);
        if (!g_exactRestore) g_exactRestore = CreateEventW(nullptr, TRUE, FALSE, kExactRestoreEvent);
        if (!g_trayThemed) g_trayThemed = CreateEventW(nullptr, TRUE, FALSE, kTrayThemedEvent);
        if (!g_trayWhite) g_trayWhite = CreateEventW(nullptr, TRUE, FALSE, kTrayWhiteEvent);
        Log(L"TaskbarTap loaded in PID %u", GetCurrentProcessId());
    }
    else if (reason == DLL_PROCESS_DETACH)
    {
        Log(L"TaskbarTap unloading from PID %u", GetCurrentProcessId());
    }
    return TRUE;
}

extern "C" HRESULT WINAPI DllGetClassObject(REFCLSID clsid, REFIID riid, void** ppv)
{
    if (!IsEqualCLSID(clsid, CLSID_TaskbarTap))
        return CLASS_E_CLASSNOTAVAILABLE;
    ClassFactory* f = new (std::nothrow) ClassFactory();
    if (!f) return E_OUTOFMEMORY;
    HRESULT hr = f->QueryInterface(riid, ppv);
    f->Release();
    return hr;
}

extern "C" HRESULT WINAPI DllCanUnloadNow()
{
    return g_locks == 0 ? S_OK : S_FALSE;
}
