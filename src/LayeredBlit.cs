using System.Drawing.Imaging;
using System.Runtime.InteropServices;

namespace AudioTaskbar;

/// <summary>
/// Reusable 32-bpp DIB + memory DC for <see cref="Native.UpdateLayeredWindow"/>.
/// The old path called <c>Bitmap.GetHbitmap</c> every frame, which allocated and
/// destroyed a GDI HBITMAP at the animation rate. This surface is created once
/// per size and only the pixels are copied.
/// </summary>
internal sealed class LayeredBlit : IDisposable
{
    private IntPtr _screenDc;
    private IntPtr _memDc;
    private IntPtr _dib;
    private IntPtr _old;
    private IntPtr _bits;
    private int _w, _h, _stride;
    private byte[]? _scratch;

    public int Width => _w;
    public int Height => _h;
    public IntPtr DibHandle => _dib;
    public bool HasSurface => _dib != IntPtr.Zero;

    public void Ensure(int w, int h)
    {
        w = Math.Max(1, w);
        h = Math.Max(1, h);
        if (_dib != IntPtr.Zero && _w == w && _h == h) return;
        ReleaseSurface();
        EnsureDc();
        var info = new Native.BITMAPINFO
        {
            bmiHeader = new Native.BITMAPINFOHEADER
            {
                biSize = Marshal.SizeOf<Native.BITMAPINFOHEADER>(),
                biWidth = w,
                biHeight = -h, // top-down, same as GDI+ Format32bppPArgb
                biPlanes = 1,
                biBitCount = 32,
                biCompression = Native.BI_RGB
            }
        };
        _dib = Native.CreateDIBSection(_screenDc, ref info, Native.DIB_RGB_COLORS, out _bits, IntPtr.Zero, 0);
        if (_dib == IntPtr.Zero || _bits == IntPtr.Zero)
        {
            _dib = IntPtr.Zero;
            _bits = IntPtr.Zero;
            return;
        }
        _old = Native.SelectObject(_memDc, _dib);
        _w = w;
        _h = h;
        _stride = w * 4;
    }

    public void CopyFrom(Bitmap bmp)
    {
        if (_bits == IntPtr.Zero || bmp.Width != _w || bmp.Height != _h) return;
        var data = bmp.LockBits(new Rectangle(0, 0, _w, _h), ImageLockMode.ReadOnly, PixelFormat.Format32bppPArgb);
        try
        {
            int srcStride = data.Stride;
            int bytes = _stride * _h;
            if (srcStride == _stride)
            {
                Marshal.Copy(data.Scan0, EnsureScratch(bytes), 0, bytes);
                Marshal.Copy(_scratch!, 0, _bits, bytes);
            }
            else
            {
                int srcAbs = Math.Abs(srcStride);
                var row = EnsureScratch(_stride);
                for (int y = 0; y < _h; y++)
                {
                    IntPtr src = srcStride >= 0
                        ? data.Scan0 + y * srcStride
                        : data.Scan0 + (_h - 1 - y) * srcAbs;
                    Marshal.Copy(src, row, 0, _stride);
                    Marshal.Copy(row, 0, _bits + y * _stride, _stride);
                }
            }
        }
        finally { bmp.UnlockBits(data); }
    }

    public bool Push(IntPtr hwnd, int x, int y)
    {
        if (hwnd == IntPtr.Zero || _memDc == IntPtr.Zero || _dib == IntPtr.Zero) return false;
        var loc = new Native.POINT { X = x, Y = y };
        var size = new Native.SIZE { Cx = _w, Cy = _h };
        var src = new Native.POINT { X = 0, Y = 0 };
        var blend = new Native.BLENDFUNCTION
        {
            BlendOp = Native.AC_SRC_OVER,
            BlendFlags = 0,
            SourceConstantAlpha = 255,
            AlphaFormat = Native.AC_SRC_ALPHA
        };
        return Native.UpdateLayeredWindow(hwnd, _screenDc, ref loc, ref size, _memDc, ref src, 0, ref blend, Native.ULW_ALPHA);
    }

    public void ReleaseSurface()
    {
        if (_memDc != IntPtr.Zero && _old != IntPtr.Zero)
        {
            Native.SelectObject(_memDc, _old);
            _old = IntPtr.Zero;
        }
        if (_dib != IntPtr.Zero)
        {
            Native.DeleteObject(_dib);
            _dib = IntPtr.Zero;
        }
        _bits = IntPtr.Zero;
        _w = _h = _stride = 0;
        _scratch = null;
    }

    public void Dispose()
    {
        ReleaseSurface();
        if (_memDc != IntPtr.Zero) { Native.DeleteDC(_memDc); _memDc = IntPtr.Zero; }
        if (_screenDc != IntPtr.Zero) { Native.ReleaseDC(IntPtr.Zero, _screenDc); _screenDc = IntPtr.Zero; }
    }

    private void EnsureDc()
    {
        if (_screenDc == IntPtr.Zero) _screenDc = Native.GetDC(IntPtr.Zero);
        if (_memDc == IntPtr.Zero && _screenDc != IntPtr.Zero) _memDc = Native.CreateCompatibleDC(_screenDc);
    }

    private byte[] EnsureScratch(int bytes)
    {
        if (_scratch is null || _scratch.Length < bytes) _scratch = new byte[bytes];
        return _scratch;
    }
}
