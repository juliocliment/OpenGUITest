// A program that is not of Delphi, for the tests of the runner: the same window made with WinForms or with WPF. sample.ps1 compiles it.
//   openguitest-sample.exe forms|wpf|classic|task|columns|drawn|many|late      classic: as forms, with a menu of those that Windows draws; task: only a dialog of Windows, that ends with 1 with its OK
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Windows;
using WF = System.Windows.Forms;
using WC = System.Windows.Controls;

// A button with a method that does not end until its window is closed, and a property too.
public class FormsAsker : WF.Button {
    public string Question(string text) { return "said " + WF.MessageBox.Show(this, text, "Question", WF.MessageBoxButtons.YesNo); }
    public object Broken() { throw new InvalidOperationException("broken"); }
    public string Slow { get { return ""; } set { Text = Question(value); } }
}
public class WpfAsker : WC.Button {
    public string Question(string text) { return "said " + MessageBox.Show(text, "Question", MessageBoxButton.YesNo); }
}

static class Sample {
    static readonly string[] Cities = { "Alicante", "Madrid", "Málaga" };

    [STAThread]
    static void Main(string[] args) {
        if (args.Length > 0 && args[0] == "task") { Environment.ExitCode = Task(); return; }
        if (args.Length > 0 && args[0] == "columns") { Columns(); return; }
        if (args.Length > 0 && args[0] == "drawn") { Drawn(); return; }
        if (args.Length > 0 && args[0] == "many") { Many(); return; }
        if (args.Length > 2 && args[0] == "late") { Late(args[1] == "wpf", int.Parse(args[2])); return; }
        if (args.Length > 0 && args[0] == "wpf") Wpf(); else Forms(args.Length > 0 && args[0] == "classic");
    }

    // A TaskDialog needs the version 6 of the controls of Windows, that a program without a manifest only has with the one of another: that of shell32.dll.
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct ActCtx { public int size; public uint flags; public string source; public ushort processor, language; public string directory; public IntPtr resource; public string application; public IntPtr module; }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateActCtx(ref ActCtx context);
    [DllImport("kernel32.dll")] static extern bool ActivateActCtx(IntPtr context, out IntPtr cookie);
    [DllImport("comctl32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
    static extern void TaskDialog(IntPtr owner, IntPtr module, string title, string main, string content, int buttons, IntPtr icon, out int button);

    // A table that no program sees but in its picture, and that says which row is clicked.
    static void Drawn() {
        var rows = new[] { new[] { "Product", "Units", "City" }, new[] { "Coffee", "250", "Seville" }, new[] { "Sugar", "480", "Bilbao" }, new[] { "Milk", "175", "Madrid" } };
        var f = new WF.Form { Text = "Sample (Drawn)", Name = "MainForm", Width = 520, Height = 320 };
        var drawn = new WF.PictureBox { Name = "drawn", Left = 10, Top = 10, Width = 480, Height = 200, BackColor = System.Drawing.Color.White };
        var where = new WF.Label { Name = "where", Left = 10, Top = 230, Width = 300 };
        drawn.Paint += (s, e) => {
            var letters = new System.Drawing.Font("Segoe UI", 14);
            for (int i = 0; i < rows.Length; i++) for (int j = 0; j < 3; j++) {
                var cell = new System.Drawing.RectangleF(10 + j * 150, 10 + i * 40, 150, 40);
                e.Graphics.DrawRectangle(System.Drawing.Pens.Gray, cell.X, cell.Y, cell.Width, cell.Height);
                e.Graphics.DrawString(rows[i][j], letters, System.Drawing.Brushes.Black, cell.X + 8, cell.Y + 6);
            }
        };
        drawn.MouseClick += (s, e) => where.Text = "row " + (e.Y - 10) / 40;
        f.Controls.Add(drawn); f.Controls.Add(where);
        // Two that are called the same. The first one is hidden once it has its window: before, it would have none.
        var hidden = new WF.Button { Text = "Same", Left = 330, Top = 230 };
        f.Controls.Add(hidden); f.Controls.Add(new WF.Button { Text = "Same", Left = 330, Top = 230 });
        f.Shown += (s, e) => hidden.Visible = false;
        WF.Application.Run(f);
    }

    static int Task() {
        IntPtr cookie; int button;
        var context = new ActCtx { flags = 8, source = Environment.SystemDirectory + "\\shell32.dll", resource = new IntPtr(124) };
        context.size = Marshal.SizeOf(context);
        ActivateActCtx(CreateActCtx(ref context), out cookie);
        TaskDialog(IntPtr.Zero, IntPtr.Zero, "Sample (Task)", null, "Something has gone wrong", 1, IntPtr.Zero, out button);
        return button;
    }

    // Apart: the modern .NET does not have this menu, and it looks for it when what uses it is called.
    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    static void Classic(WF.Form f, WF.Label status) {
        var more = new WF.MenuItem("&More", new[] { new WF.MenuItem("&Deep", (s, e) => status.Text = "Deep chosen") });
        var off = new WF.MenuItem("&Off") { Enabled = false };
        f.Menu = new WF.MainMenu(new[] { new WF.MenuItem("&File", new[] { new WF.MenuItem("&New\tCtrl+N", (s, e) => status.Text = "New chosen"), more, off }), new WF.MenuItem("&Direct", (s, e) => status.Text = "Direct chosen") });
    }

    static void Forms(bool classic) {
        WF.Application.EnableVisualStyles();
        var f = new WF.Form { Text = "Sample (Forms)", Name = "MainForm", Width = 520, Height = 420 };
        var menu = new WF.MenuStrip { Name = "menu", Text = "menu" };
        var file = new WF.ToolStripMenuItem("File");
        var status = new WF.Label { Name = "status", Left = 10, Top = 340, Width = 480, Text = "Ready" };
        file.DropDownItems.Add("New", null, (s, e) => status.Text = "New chosen");
        file.DropDownItems.Add("About", null, (s, e) => WF.MessageBox.Show(f, "About this", "About"));
        menu.Items.Add(file);
        var name = new WF.TextBox { Name = "customer", AccessibleName = "Customer", Left = 10, Top = 40, Width = 200 };
        var secret = new WF.TextBox { Name = "secret", AccessibleName = "Secret", Left = 230, Top = 40, Width = 200, UseSystemPasswordChar = true };
        var city = new WF.ComboBox { Name = "city", AccessibleName = "City", Left = 10, Top = 75, Width = 200, DropDownStyle = WF.ComboBoxStyle.DropDownList };
        city.Items.AddRange(Cities);
        var vip = new WF.CheckBox { Name = "vip", Text = "VIP", Left = 230, Top = 75 };
        var list = new WF.ListBox { Name = "extras", AccessibleName = "Extras", Left = 10, Top = 110, Width = 200, Height = 60 };
        list.Items.AddRange(new object[] { "GPS", "Baby seat", "Chains" });
        var one = new WF.RadioButton { Name = "cash", Text = "Cash", Left = 230, Top = 110 };
        var two = new WF.RadioButton { Name = "card", Text = "Card", Left = 340, Top = 110 };
        var tabs = new WF.TabControl { Name = "tabs", Left = 10, Top = 180, Width = 480, Height = 120 };
        var first = new WF.TabPage("Lines"); var second = new WF.TabPage("Notes");
        var grid = new WF.DataGridView { Name = "lines", Dock = WF.DockStyle.Fill, AllowUserToAddRows = false };
        grid.Columns.Add("item", "Item"); grid.Columns.Add("price", "Price"); grid.Rows.Add("Car", "100"); grid.Rows.Add("Fuel", "40");
        first.Controls.Add(grid);
        second.Controls.Add(new WF.TextBox { Name = "notes", AccessibleName = "Notes text", Multiline = true, Dock = WF.DockStyle.Fill });
        tabs.TabPages.Add(first); tabs.TabPages.Add(second);
        var save = new WF.Button { Name = "save", Text = "Save", Left = 10, Top = 308 };
        save.Click += (s, e) => status.Text = "Saved: " + name.Text + ", " + city.Text + ", " + vip.Checked + ", " + (one.Checked ? "cash" : two.Checked ? "card" : "?") + ", " + list.Text;
        var ask = new FormsAsker { Name = "ask", Text = "Ask", Left = 100, Top = 308 };
        ask.Click += (s, e) => status.Text = WF.MessageBox.Show(f, "Continue?", "Question", WF.MessageBoxButtons.YesNo).ToString();
        // What they say comes from the program: a value that only its window knows does not change it.
        var count = new WF.NumericUpDown { Name = "count", AccessibleName = "Count", Left = 200, Top = 308, Width = 70, Value = 1 };
        count.ValueChanged += (s, e) => status.Text = "Count: " + count.Value;
        var day = new WF.DateTimePicker { Name = "day", Left = 280, Top = 308, Width = 150, Format = WF.DateTimePickerFormat.Short, Value = new DateTime(2005, 6, 4, 10, 30, 0), MinDate = new DateTime(1990, 1, 1) };
        day.ValueChanged += (s, e) => status.Text = "Day: " + day.Value.ToString("yyyy-MM-dd HH:mm");
        f.Controls.AddRange(new WF.Control[] { name, secret, city, vip, list, one, two, tabs, save, ask, status, menu, count, day });
        if (classic) {
            f.Controls.Remove(menu);
            Classic(f, status);
        } else f.MainMenuStrip = menu;
        WF.Application.Run(f);
    }

    static T Named<T>(T c, string id, string name) where T : FrameworkElement {
        c.Name = id;
        if (name != null) System.Windows.Automation.AutomationProperties.SetName(c, name);
        c.Margin = new Thickness(3);
        return c;
    }

    public class Line { public string Item { get; set; } public string Price { get; set; } }

    // A list with columns: its rows only answer over their texts, and it says which one has been clicked twice.
    static void Columns() {
        var form = new System.Windows.Forms.Form { Name = "Form1", Text = "Sample (Columns)", Width = 520, Height = 260 };
        var said = new System.Windows.Forms.Label { Name = "said", Text = "nothing", Dock = System.Windows.Forms.DockStyle.Bottom };
        var list = new System.Windows.Forms.ListView { Name = "trips", View = System.Windows.Forms.View.Details, Dock = System.Windows.Forms.DockStyle.Fill };
        // Another one that it has opened, when it has been seen for a while.
        form.Shown += (s, e) => {
            var later = new System.Windows.Forms.Timer { Interval = 1500, Enabled = true };
            later.Tick += (o, a) => { later.Stop(); var own = new System.Windows.Forms.Form { Name = "Later", Text = "Later (Columns)", Width = 200, Height = 120, ShowInTaskbar = false, StartPosition = System.Windows.Forms.FormStartPosition.Manual, Left = form.Left, Top = form.Bottom + 20 }; own.Controls.Add(new System.Windows.Forms.Button { Name = "fine", Text = "Fine" }); own.Show(form); };
        };
        foreach (var c in new[] { "Who", "Where", "Days" }) list.Columns.Add(c, 140);
        list.Items.Add(new System.Windows.Forms.ListViewItem(new[] { "Ana", "Lugo", "3" }));
        list.Items.Add(new System.Windows.Forms.ListViewItem(new[] { "Eva", "Vigo", "5" }));
        list.DoubleClick += (o, e) => said.Text = list.SelectedItems.Count == 0 ? "no one" : "opened " + list.SelectedItems[0].Text;
        form.Controls.Add(list); form.Controls.Add(said);
        System.Windows.Forms.Application.Run(form);
    }

    // What is not there at first: late0, late1... come one after another, each one after this time. The fifth and the seventh are windows.
    static void Late(bool wpf, int every) {
        int n = 0;
        var clock = new WF.Timer { Interval = every, Enabled = true };
        if (!wpf) {
            var form = new WF.Form { Name = "MainForm", Text = "Sample (Late)", Width = 520, Height = 300 };
            clock.Tick += (s, e) => {
                string name = "late" + n++;
                if (n == 5 || n == 7) new WF.Form { Name = name, Text = name, Width = 200, Height = 120, ShowInTaskbar = false }.Show();
                else form.Controls.Add(new WF.Button { Name = name, Text = name, Top = 25 * n, Width = 100 });
                if (n == 8) clock.Stop();
            };
            WF.Application.Run(form);
            return;
        }
        var panel = new WC.StackPanel();
        clock.Tick += (s, e) => {
            string name = "late" + n++;
            if (n == 5 || n == 7) new Window { Name = name, Title = name, Width = 200, Height = 120, ShowInTaskbar = false }.Show();
            else panel.Children.Add(new WC.Button { Name = name, Content = name });
            if (n == 8) clock.Stop();
        };
        new Application { ShutdownMode = ShutdownMode.OnMainWindowClose }.Run(new Window { Name = "MainForm", Title = "Sample (Late)", Width = 520, Height = 300, Content = panel });
    }

    // Two thousand controls, to see how long it takes to look for one.
    static void Many() {
        var panel = new WC.WrapPanel();
        for (int i = 0; i < 2000; i++) panel.Children.Add(new WC.Button { Name = "b" + i, Content = i.ToString(), Width = 30, Height = 14, FontSize = 8 });
        // Another one before all of them, in the same window.
        ((WC.Button)panel.Children[0]).Click += (s, e) => panel.Children.Insert(0, new WC.Button { Content = "new", Width = 30, Height = 14, FontSize = 8 });
        new Application().Run(new Window { Title = "Sample (Many)", Name = "MainForm", Width = 1000, Height = 700, Content = new WC.ScrollViewer { Content = panel } });
    }

    static void Wpf() {
        var w = new Window { Title = "Sample (WPF)", Name = "MainForm", Width = 520, Height = 520 };
        var p = new WC.StackPanel();
        var status = Named(new WC.TextBlock { Text = "Ready" }, "status", null);
        var menu = new WC.Menu(); var file = new WC.MenuItem { Header = "File" }; var fresh = new WC.MenuItem { Header = "New" }; var about = new WC.MenuItem { Header = "About" };
        fresh.Click += (s, e) => status.Text = "New chosen"; about.Click += (s, e) => MessageBox.Show(w, "About this", "About");
        file.Items.Add(fresh); file.Items.Add(about); menu.Items.Add(file);
        var name = Named(new WC.TextBox(), "customer", "Customer");
        var secret = Named(new WC.PasswordBox(), "secret", "Secret");
        var city = Named(new WC.ComboBox { ItemsSource = Cities }, "city", "City");
        var vip = Named(new WC.CheckBox { Content = "VIP" }, "vip", null);
        var list = Named(new WC.ListBox { ItemsSource = new[] { "GPS", "Baby seat", "Chains" } }, "extras", "Extras");
        var one = Named(new WC.RadioButton { Content = "Cash" }, "cash", null); var two = Named(new WC.RadioButton { Content = "Card" }, "card", null);
        var grid = Named(new WC.DataGrid { ItemsSource = new List<Line> { new Line { Item = "Car", Price = "100" }, new Line { Item = "Fuel", Price = "40" } }, Height = 90, CanUserAddRows = false }, "lines", "Lines grid");
        var tabs = Named(new WC.TabControl { Height = 130 }, "tabs", "Tabs");
        tabs.Items.Add(new WC.TabItem { Header = "Lines", Content = grid });
        tabs.Items.Add(new WC.TabItem { Header = "Notes", Content = Named(new WC.TextBox { AcceptsReturn = true }, "notes", "Notes text") });
        var save = Named(new WC.Button { Content = "Save" }, "save", null);
        save.Click += (s, e) => status.Text = "Saved: " + name.Text + ", " + city.Text + ", " + (vip.IsChecked == true) + ", " + (one.IsChecked == true ? "cash" : two.IsChecked == true ? "card" : "?") + ", " + list.SelectedItem;
        var ask = Named(new WpfAsker { Content = "Ask" }, "ask", null);
        ask.Click += (s, e) => status.Text = MessageBox.Show(w, "Continue?", "Question", MessageBoxButton.YesNo).ToString();
        foreach (var c in new UIElement[] { menu, name, secret, city, vip, list, one, two, tabs, save, ask, status }) p.Children.Add(c);
        w.Content = p;
        new Application().Run(w);
    }
}
