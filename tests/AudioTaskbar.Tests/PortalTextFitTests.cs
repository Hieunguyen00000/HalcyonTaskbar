using System.Drawing.Imaging;

namespace AudioTaskbar.Tests;

/// <summary>
/// v5.4.3: every Button, Label, CheckBox and drop-down of the control panel, at many display scales (headless).
/// The 5.4.2 DPI tests only asked "does the control stay inside the window and is its width at least its preferred width".
/// That cannot see a button whose text is cut at the top, or a value label that is exactly as wide as its text and
/// touches the card edge: the preferred size of a control is what the control itself asks for, so it is always
/// "enough" by definition. These tests measure the text independently (TextRenderer, no padding), add the control's own
/// padding and border, and compare with the room the control really has; they also look at the pixels the control draws.
/// </summary>
[Collection("Statics")]
public partial class PortalTextFitTests
{
    public static IEnumerable<object[]> Scales() =>
        new[] { 1f, 1.1f, 1.25f, 1.33f, 1.5f, 1.75f, 2f, 2.5f }.Select(s => new object[] { s });

    private static void Sta(Action a)
    {
        Exception? err = null;
        var t = new Thread(() => { try { a(); } catch (Exception e) { err = e; } });
        t.SetApartmentState(ApartmentState.STA); t.Start(); t.Join();
        if (err is not null) throw new Exception("STA test failed: " + err, err);
    }

    /// <summary>A scene mix is on and one effect was set by hand, so the "Phối lại theo cảnh" button is enabled and the other 10 rows end in "· tự phối".</summary>
    private static AppConfig MixedConfig(bool handSet)
    {
        // v5.5: the panel is built in the language of its config; the language tests run these checks inside a Lang.Use scope.
        var cfg = new AppConfig { Season = "cycle", WeatherPreview = "random", SoundAutoMix = true, Language = Lang.Current };
        if (handSet) SoundMix.SetManual(cfg, SoundEffects.Ids.First(), 40);
        return cfg;
    }

    private static void WithPanel(float scale, Action<PortalForm> body, bool handSet = true, int? screenHeight = null) => Sta(() =>
    {
        var host = new FakePortalHost(MixedConfig(handSet));
        using var f = new PortalForm(host) { StartPosition = FormStartPosition.Manual, Location = new Point(-32000, -32000), ShowInTaskbar = false };
        f.Show();
        f.SettingsExpanded = true; f.SoundExpanded = true;
        f.ApplyScale(scale);
        f.FitTo(new Rectangle(-32000, -32000, 6000, screenHeight ?? 8000), reposition: false);
        for (int i = 0; i < 3; i++) Application.DoEvents();
        try { body(f); }
        finally { f.ForceClose(); }
    });

    private static readonly TextFormatFlags Raw = TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;

    private static string D(Control c) => c.GetType().Name + " '" + c.Text + "'";

    private static IEnumerable<Control> TextControls(PortalForm f) => f.AllControls()
        .Where(c => c.Visible && c.Width > 0 && c.Height > 0 && !f.IsInCollapsedSection(c)
                    && (c is Label or Button or CheckBox or ComboBox) && c is not ProgressBar);

    private static Rectangle InForm(PortalForm f, Control c) => f.RectangleToClient(c.Parent!.RectangleToScreen(c.Bounds));

    /// <summary>Everything wrong with the panel at its current scale, as readable lines. Empty = fine.</summary>
    private static List<string> Audit(PortalForm f, float scale)
    {
        var bad = new List<string>();
        string at = $"{scale:0.##}×";
        int gap = Math.Max(2, (int)Math.Round(3 * scale));      // minimum free pixels between the text and the control's edge
        foreach (var c in TextControls(f))
        {
            var cl = c.ClientSize;
            // 1. the text fits, measured independently of what the control claims to need
            if (c is ComboBox cb)
            {
                int tw = cb.Items.Cast<object>().Select(i => TextRenderer.MeasureText(cb.GetItemText(i), cb.Font, new Size(int.MaxValue, int.MaxValue), Raw).Width).DefaultIfEmpty(0).Max();
                int icon = ReferenceEquals(cb, f.SceneBox) ? (int)Math.Round(22 * scale) : 0;   // scene icon + gap
                int need = tw + icon + (int)Math.Round(8 * scale) + (int)Math.Round(24 * scale);        // left inset + chevron
                // A narrow work area can force the closed box smaller than its longest entry; the drop-down list must still fit it.
                int box = f.WidthCapped ? Math.Max(cb.Width, cb.DropDownWidth) : cb.Width;
                if (box < need) bad.Add($"{at}: {D(c)} {cb.Width}px wide (list {cb.DropDownWidth}), its longest entry needs {need}");
                int th = TextRenderer.MeasureText("Ag", cb.Font, new Size(int.MaxValue, int.MaxValue), Raw).Height;
                if (cb.ItemHeight < th + 2) bad.Add($"{at}: {D(c)} entry height {cb.ItemHeight} < text {th}+2");
                if (cb.Height < th + 2 * gap) bad.Add($"{at}: {D(c)} is {cb.Height}px tall, text {th} + 2×{gap}");
            }
            else if (c.Text.Length > 0)
            {
                bool wraps = c is Label && c.MaximumSize.Width > 0;
                var m = wraps
                    ? TextRenderer.MeasureText(c.Text, c.Font, new Size(Math.Max(1, cl.Width - c.Padding.Horizontal), int.MaxValue), TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix | TextFormatFlags.WordBreak)
                    : TextRenderer.MeasureText(c.Text, c.Font, new Size(int.MaxValue, int.MaxValue), Raw);
                int border = c is Button ? 2 : 0;
                int glyph = c is CheckBox ? (int)Math.Ceiling(24 * scale) : 0;
                int needW = m.Width + c.Padding.Horizontal + border + glyph;
                int needH = m.Height + c.Padding.Vertical + border;
                if (cl.Width < needW) bad.Add($"{at}: {D(c)} is {cl.Width}px wide, the text needs {needW} (text {m.Width} + padding {c.Padding.Horizontal} + chrome {border + glyph})");
                if (cl.Height < needH) bad.Add($"{at}: {D(c)} is {cl.Height}px tall, the text needs {needH} (text {m.Height} + padding {c.Padding.Vertical} + chrome {border})");
                // comfortable: a button keeps air above and below the line, a one-line label is a little wider than its text
                if (c is Button && cl.Height < m.Height + border + 2 * gap) bad.Add($"{at}: {D(c)} has {(cl.Height - m.Height - border) / 2}px of air above/below its text, wants {gap}");
                // Comfortable side air is the default; on a width-capped panel the requirement is "the glyphs fit".
                if (c is Button && cl.Width < m.Width + border + (f.WidthCapped ? 0 : 4 * gap))
                    bad.Add($"{at}: {D(c)} has {(cl.Width - m.Width - border) / 2}px of air left/right of its text, wants {(f.WidthCapped ? 0 : 2 * gap)} (width {cl.Width}, text {m.Width})");
                if (c is Label && !wraps && cl.Width < m.Width + gap) bad.Add($"{at}: {D(c)} is only {cl.Width - m.Width}px wider than its text, wants {gap}");
            }

            // 2. fully inside every ancestor's visible area (not only the window)
            var r = InForm(f, c);
            if (r.Left < 0 || r.Right > f.ClientSize.Width) bad.Add($"{at}: {D(c)} spans {r.Left}..{r.Right} in a {f.ClientSize.Width}px window");
            for (var p = c; p.Parent is { } par && par is not Form; p = par)
            {
                if (par.Visible && (p.Right > par.ClientSize.Width || p.Left < 0))
                    bad.Add($"{at}: {D(c)} leaves {D(par)}: {p.Left}..{p.Right} of {par.ClientSize.Width}");
                if (par.Visible && par is not FlowLayoutPanel { FlowDirection: FlowDirection.TopDown } && (p.Bottom > par.ClientSize.Height || p.Top < 0))
                    bad.Add($"{at}: {D(c)} leaves {D(par)} vertically: {p.Top}..{p.Bottom} of {par.ClientSize.Height}");
            }
            // right-hand breathing room: nothing may touch the edge of the card it sits in
            var card = Ancestors(c).FirstOrDefault(a => a.GetType().Name == "Card");
            if (card is not null && c.Text.Length > 0)
            {
                var cr = card.RectangleToClient(c.Parent!.RectangleToScreen(c.Bounds));
                if (card.ClientSize.Width - cr.Right < (int)Math.Round(8 * scale))
                    bad.Add($"{at}: {D(c)} ends {card.ClientSize.Width - cr.Right}px from the right edge of its card, wants {(int)Math.Round(8 * scale)}");
            }

            // 3. no overlap with a visible sibling
            foreach (var s in c.Parent!.Controls.Cast<Control>())
                if (s != c && s.Visible && s.Bounds.IntersectsWith(c.Bounds) && string.CompareOrdinal(D(c), D(s)) < 0)
                    bad.Add($"{at}: {D(c)} {c.Bounds} overlaps {D(s)} {s.Bounds}");
        }
        return bad;
    }

    private static IEnumerable<Control> Ancestors(Control c) { for (var p = c.Parent; p is not null; p = p.Parent) yield return p; }

    private static void NoProblems(List<string> bad, string what)
        => Assert.True(bad.Count == 0, what + ": " + bad.Count + " problem(s)\n" + string.Join("\n", bad.Distinct().Take(25)));

    [Theory]
    [MemberData(nameof(Scales))]
    public void Every_label_button_checkbox_and_dropdown_fits_its_text_and_its_parent(float scale)
        => WithPanel(scale, f => NoProblems(Audit(f, scale), "natural size, remix enabled"));

    [Theory]
    [MemberData(nameof(Scales))]
    public void The_same_holds_with_the_remix_button_disabled(float scale)
        => WithPanel(scale, f => NoProblems(Audit(f, scale), "natural size, remix disabled"), handSet: false);

    [Theory]
    [MemberData(nameof(Scales))]
    public void The_same_holds_in_the_narrowest_window_a_short_screen_gives(float scale)
        => WithPanel(scale, f =>
        {
            Assert.True(f.Scrolling);
            NoProblems(Audit(f, scale), "short screen with a scroll bar");
        }, screenHeight: 700);

    [Theory]
    [MemberData(nameof(Scales))]
    public void A_1024_by_768_work_area_never_lets_a_control_spill_the_client(float scale)
        => WithPanel(scale, f =>
        {
            f.FitTo(new Rectangle(0, 0, 1024, 768), reposition: false);
            for (int i = 0; i < 3; i++) Application.DoEvents();
            Assert.True(f.Width <= 1024, $"window width {f.Width} exceeds a 1024 px work area");
            Assert.True(f.Height <= 768, $"window height {f.Height} exceeds a 768 px work area");
            int need = f.ContentWidthNeeded + (f.Scrolling ? f.ScrollBarWidth : 0);
            Assert.True(f.ClientSize.Width >= need, $"client {f.ClientSize.Width} < content {f.ContentWidthNeeded} + bar {(f.Scrolling ? f.ScrollBarWidth : 0)}");
            NoProblems(Audit(f, scale), "1024×768 work area");
        });

    [Theory]
    [MemberData(nameof(Scales))]
    public void Every_effect_value_label_has_room_for_its_longest_text_and_keeps_clear_of_the_card_edge(float scale)
        => WithPanel(scale, f =>
        {
            var master = f.AllControls().OfType<Label>().Single(l => l.Text.EndsWith('%') && !l.Text.Contains('·') && l.Parent is FlowLayoutPanel fl && fl.Controls.Contains(f.MasterSlider));
            int need = new[] { "100%", "100% · tự phối" }.Max(t => TextRenderer.MeasureText(t, master.Font, new Size(int.MaxValue, int.MaxValue), Raw).Width);
            int worst = TextRenderer.MeasureText("100% · tự phối", master.Font, new Size(int.MaxValue, int.MaxValue), Raw).Width;
            var card = Ancestors(master).First(a => a.GetType().Name == "Card");
            foreach (var id in SoundEffects.Ids)
            {
                var v = f.EffectValueLabel(id);
                Assert.True(v.Visible);
                Assert.True(v.ClientSize.Width >= worst + (int)Math.Round(4 * scale), $"{scale:0.##}×: value label of {id} is {v.ClientSize.Width}px, '100% · tự phối' is {worst}px");
                Assert.True(v.ClientSize.Height >= TextRenderer.MeasureText("55% · tự phối", v.Font, new Size(int.MaxValue, int.MaxValue), Raw).Height);
                var r = card.RectangleToClient(v.Parent!.RectangleToScreen(v.Bounds));
                Assert.True(card.ClientSize.Width - r.Right >= (int)Math.Round(8 * scale), $"{scale:0.##}×: value label of {id} ends {card.ClientSize.Width - r.Right}px from the card edge");
            }
        });

    [Theory]
    [MemberData(nameof(Scales))]
    public void Every_button_has_the_same_air_around_its_text(float scale)
        => WithPanel(scale, f =>
        {
            int min = (int)Math.Round(3 * scale);
            var bad = f.AllControls().OfType<Button>().Where(b => b.AutoSize && b.Text.Length > 0)
                .Where(b => b.Padding.Top < min || b.Padding.Bottom < min || b.Padding.Left < 2 * min)
                .Select(b => $"{scale:0.##}×: {D(b)} padding {b.Padding} is tighter than {min}px above/below and {2 * min}px left/right").ToList();
            NoProblems(bad, "button padding");
        });

    [Theory]
    [MemberData(nameof(Scales))]
    public void Items_that_share_a_row_share_a_centre_line(float scale)
        => WithPanel(scale, f =>
        {
            var bad = new List<string>();
            void Same(Control a, Control b, string what)
            {
                Assert.Same(a.Parent, b.Parent);
                // On a narrow work area a flow may wrap; items on different lines cannot share a centre.
                if (a.Parent is FlowLayoutPanel { WrapContents: true } && Math.Abs(a.Top - b.Top) > Math.Max(a.Height, b.Height) / 2)
                    return;
                int d = Math.Abs((a.Top + a.Height / 2) - (b.Top + b.Height / 2));
                if (d > 1) bad.Add($"{scale:0.##}×: {what}: {D(a)} centre {a.Top + a.Height / 2} vs {D(b)} centre {b.Top + b.Height / 2}");
            }
            Same(f.AutoMixBox, f.RemixButton, "Phối âm row");
            Same(f.MasterSlider, f.MasterSlider.Parent!.Controls.OfType<Label>().Single(), "master volume row");
            foreach (var (id, slider) in f.EffectSliders) Same(slider, f.EffectValueLabel(id), "effect " + id);
            NoProblems(bad, "row alignment");
        });

    // ---- contrast ----

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void Every_button_text_has_at_least_4_5_to_1_contrast_enabled_and_disabled(bool handSet)
        => WithPanel(1f, f =>
        {
            var bad = new List<string>();
            var buttons = f.AllControls().OfType<Button>().Where(b => b.Text.Length > 0).ToList();
            Assert.True(buttons.Count >= 4, "buttons found: " + buttons.Count);
            foreach (var b in buttons)
                foreach (bool enabled in new[] { true, false })
                {
                    bool was = b.Enabled;
                    b.Enabled = enabled;
                    var (text, fill, border) = f.ButtonColors(b);
                    b.Enabled = was;
                    double c = PortalForm.Contrast(text, fill);
                    if (c < 4.5) bad.Add($"{D(b)} {(enabled ? "enabled" : "disabled")}: text {text.R},{text.G},{text.B} on {fill.R},{fill.G},{fill.B} is only {c:0.0}:1");
                    if (PortalForm.Contrast(border, fill) < 1.5) bad.Add($"{D(b)} {(enabled ? "enabled" : "disabled")}: border is not visible on its fill");
                }
            NoProblems(bad, "button contrast");
        }, handSet: handSet);

    [Theory]
    [MemberData(nameof(Scales))]
    public void The_remix_button_text_really_drawn_has_strong_contrast_in_both_states(float scale)
    {
        foreach (bool handSet in new[] { true, false })
            WithPanel(scale, f =>
            {
                var b = f.RemixButton;
                Assert.Equal(handSet, b.Enabled);
                var root = f.Content;
                using var win = new Bitmap(root.Width, root.Height);
                root.DrawToBitmap(win, new Rectangle(0, 0, root.Width, root.Height));
                var r = root.RectangleToClient(b.Parent!.RectangleToScreen(b.Bounds));
                r.Inflate(-3, -3);
                var fill = win.GetPixel(r.Left + 1, r.Top + 1);
                double best = 0;
                for (int y = r.Top; y < r.Bottom; y++)
                    for (int x = r.Left; x < r.Right; x++)
                        best = Math.Max(best, PortalForm.Contrast(win.GetPixel(x, y), fill));
                // anti-aliased thin strokes never reach the full text colour, so the pixels are held to 4:1, the colours (above) to 4.5:1
                Assert.True(best >= 4.0, $"{scale:0.##}×: remix button ({(handSet ? "enabled" : "disabled")}) strongest text pixel only {best:0.0}:1 against its fill");
            }, handSet: handSet);
    }

    // ---- pixels: text that reaches the edge of the control that draws it is text that has been cut ----

    private static bool Differs(Color p, Color bg) => Math.Abs(p.R - bg.R) + Math.Abs(p.G - bg.G) + Math.Abs(p.B - bg.B) > 48;

    /// <summary>Number of "ink" pixels on the 1-px frame of <paramref name="r"/> (the outermost row and column of the control's own area).</summary>
    private static (int Top, int Bottom, int Left, int Right) EdgeInk(Bitmap b, Rectangle r, Color bg)
    {
        int top = 0, bottom = 0, left = 0, right = 0;
        for (int x = r.Left; x < r.Right; x++)
        {
            if (Differs(b.GetPixel(x, r.Top), bg)) top++;
            if (Differs(b.GetPixel(x, r.Bottom - 1), bg)) bottom++;
        }
        for (int y = r.Top; y < r.Bottom; y++)
        {
            if (Differs(b.GetPixel(r.Left, y), bg)) left++;
            if (Differs(b.GetPixel(r.Right - 1, y), bg)) right++;
        }
        return (top, bottom, left, right);
    }

    [Theory]
    [MemberData(nameof(Scales))]
    public void No_label_or_button_text_touches_the_edge_of_its_control_in_the_pixels_really_drawn(float scale)
        => WithPanel(scale, f =>
        {
            var root = f.Content;
            using var win = new Bitmap(root.Width, root.Height);
            root.DrawToBitmap(win, new Rectangle(0, 0, root.Width, root.Height));
            var bad = new List<string>();
            int n = 0;
            foreach (var c in TextControls(f).Where(c => c is Label or Button && c.Text.Length > 0 && c.Enabled && c.MaximumSize.Width == 0))
            {
                var r = root.RectangleToClient(c.Parent!.RectangleToScreen(c.Bounds));
                if (c is Button) r.Inflate(-2, -2);                               // the 1-px border (and focus frame) is not text
                r.Intersect(new Rectangle(1, 1, win.Width - 2, win.Height - 2));
                if (r.Width < 4 || r.Height < 4) continue;
                Color back = win.GetPixel(r.Left + 1, r.Top + 1);
                if (c is Button) back = win.GetPixel(r.Left + 2, r.Top + 2);
                var e = EdgeInk(win, r, back);
                n++;
                if (Math.Max(Math.Max(e.Top, e.Bottom), Math.Max(e.Left, e.Right)) >= 2)    // one faint pixel is glyph overhang, two or more is a cut
                    bad.Add($"{scale:0.##}×: {D(c)} draws on its own edge (top {e.Top}, bottom {e.Bottom}, left {e.Left}, right {e.Right} px): the text is cut off");
            }
            Assert.True(n > 30, "checked " + n + " controls");
            NoProblems(bad, "pixels");
        });

    [Theory]
    [MemberData(nameof(Scales))]
    public void The_disabled_remix_button_draws_its_whole_text_too(float scale)
        => WithPanel(scale, f =>
        {
            var b = f.RemixButton;
            Assert.False(b.Enabled);
            var root = f.Content;
            using var win = new Bitmap(root.Width, root.Height);
            root.DrawToBitmap(win, new Rectangle(0, 0, root.Width, root.Height));
            var r = root.RectangleToClient(b.Parent!.RectangleToScreen(b.Bounds));
            r.Inflate(-2, -2);
            var e = EdgeInk(win, r, win.GetPixel(r.Left + 2, r.Top + 2));
            Assert.True(Math.Max(Math.Max(e.Top, e.Bottom), Math.Max(e.Left, e.Right)) < 2, $"{scale:0.##}×: disabled remix button text touches its edge {e}");
            // and the text really is inside: there is ink in the button
            int ink = 0;
            for (int y = r.Top; y < r.Bottom; y++) for (int x = r.Left; x < r.Right; x++) if (Differs(win.GetPixel(x, y), win.GetPixel(r.Left + 2, r.Top + 2))) ink++;
            Assert.True(ink > 100, $"{scale:0.##}×: the disabled button shows no text ({ink} px)");
        }, handSet: false);

    // Found on a laptop with several monitors at different scales (v5.4.3 investigation): the panel can be moved between them, and
    // WinForms' own rescale then runs before ours. Every text must still fit at the NEW scale and the layout must equal a fresh one.
    [Theory]
    [InlineData(120, 96)]
    [InlineData(96, 120)]
    [InlineData(96, 144)]
    [InlineData(144, 96)]
    [InlineData(120, 144)]
    [InlineData(192, 120)]
    public void After_the_window_moves_to_a_monitor_with_another_scale_every_text_still_fits_like_a_fresh_layout(int fromDpi, int toDpi)
        => WithPanel(fromDpi / 96f, f =>
        {
            // the test host is not per-monitor aware, so Windows would ignore a real WM_DPICHANGED here; call the handler's own step
            // (the real message path is exercised on a per-monitor-aware process by `--dump-portal --simulate-dpi`)
            f.RescaleTo(toDpi);
            f.FitTo(new Rectangle(-32000, -32000, 6000, 8000), reposition: false);
            for (int i = 0; i < 3; i++) Application.DoEvents();
            float scale = toDpi / 96f;
            NoProblems(Audit(f, scale), $"after a DPI change {fromDpi}->{toDpi}");
            var (card, col) = (f.CardWidthPx, f.LabelColumnPx);
            f.RescaleTo(fromDpi); f.RescaleTo(toDpi);
            f.FitTo(new Rectangle(-32000, -32000, 6000, 8000), reposition: false);
            Assert.Equal((card, col), (f.CardWidthPx, f.LabelColumnPx));
            NoProblems(Audit(f, scale), $"after a DPI round trip {fromDpi}->{toDpi}");
        });
}
