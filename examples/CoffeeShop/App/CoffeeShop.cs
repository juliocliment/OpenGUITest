// One of the applications of the example: the till of a coffee shop, made with WinForms. build.ps1 compiles it.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

[assembly: AssemblyTitle("Coffee Shop")]
[assembly: AssemblyDescription("Example application of OpenGUITest")]
[assembly: AssemblyProduct("OpenGUITest")]

static class Look {
    public static readonly Color Dark = Color.FromArgb(62, 39, 28), Cream = Color.FromArgb(250, 246, 240), Accent = Color.FromArgb(191, 107, 44), Green = Color.FromArgb(62, 124, 82);
    public static readonly Color Text = Color.FromArgb(52, 42, 36), Soft = Color.FromArgb(130, 112, 100), Line = Color.FromArgb(228, 217, 204), Chosen = Color.FromArgb(246, 226, 204);

    public static Font Letters(float size, FontStyle style = FontStyle.Regular) { return new Font("Segoe UI", size, style); }

    public static Button Button(string name, string text, int left, int top, int width, Color color) {
        var b = new Button { Name = name, Text = text, Left = left, Top = top, Width = width, Height = 34, FlatStyle = FlatStyle.Flat, BackColor = color, ForeColor = Color.White, Font = Letters(9.75f, FontStyle.Bold), Cursor = Cursors.Hand };
        b.FlatAppearance.BorderSize = 0;
        b.FlatAppearance.MouseOverBackColor = ControlPaint.Light(color, 0.2f);
        return b;
    }

    // One that matters less.
    public static Button Plain(string name, string text, int left, int top, int width) {
        var b = Button(name, text, left, top, width, Color.White);
        b.ForeColor = Text;
        b.FlatAppearance.BorderSize = 1;
        b.FlatAppearance.BorderColor = Line;
        b.FlatAppearance.MouseOverBackColor = Chosen;
        return b;
    }

    public static Label Caption(string text, int left, int top, int width = 90) { return new Label { Text = text, Left = left, Top = top, Width = width, ForeColor = Soft }; }

    public static DataGridView Grid(string name, string said, int left, int top, int width, int height, params string[] columns) {
        var g = new DataGridView {
            Name = name, AccessibleName = said, Left = left, Top = top, Width = width, Height = height, ReadOnly = true, AllowUserToAddRows = false, AllowUserToDeleteRows = false, AllowUserToResizeRows = false, RowHeadersVisible = false,
            SelectionMode = DataGridViewSelectionMode.FullRowSelect, MultiSelect = false, AutoSizeColumnsMode = DataGridViewAutoSizeColumnsMode.Fill, AutoSizeRowsMode = DataGridViewAutoSizeRowsMode.AllCells, BackgroundColor = Color.White,
            BorderStyle = BorderStyle.FixedSingle, CellBorderStyle = DataGridViewCellBorderStyle.SingleHorizontal, GridColor = Line, EnableHeadersVisualStyles = false, ColumnHeadersBorderStyle = DataGridViewHeaderBorderStyle.None,
            ColumnHeadersHeightSizeMode = DataGridViewColumnHeadersHeightSizeMode.AutoSize
        };
        g.ColumnHeadersDefaultCellStyle = new DataGridViewCellStyle { BackColor = Chosen, ForeColor = Text, SelectionBackColor = Chosen, SelectionForeColor = Text, Font = Letters(9.75f, FontStyle.Bold), Padding = new Padding(4) };
        g.DefaultCellStyle = new DataGridViewCellStyle { ForeColor = Text, SelectionBackColor = Cream, SelectionForeColor = Text, Padding = new Padding(4) };
        foreach (var c in columns) g.Columns.Add(c.ToLowerInvariant(), c);
        foreach (DataGridViewColumn c in g.Columns) c.SortMode = DataGridViewColumnSortMode.NotSortable;
        return g;
    }

    // The same in every computer, whatever the language of its Windows is.
    public static string Said(decimal value, string format = "0.00") { return value.ToString(format, CultureInfo.InvariantCulture); }

    // Everything is placed for a screen at 100 %: at 150 % it is half as big again. The letters grow by themselves.
    public static void Grow(Form f) {
        float s;
        using (var g = f.CreateGraphics()) s = g.DpiX / 96;
        f.ClientSize = new Size((int)(f.ClientSize.Width * s), (int)(f.ClientSize.Height * s));
        Grow(f.Controls, s);
    }

    static void Grow(Control.ControlCollection all, float s) {
        foreach (Control c in all) {
            if (c.Dock != DockStyle.None && !(c is MenuStrip)) c.Height = (int)(c.Height * s);
            else if (c.Dock == DockStyle.None && !(c is TabPage)) c.SetBounds((int)(c.Left * s), (int)(c.Top * s), (int)(c.Width * s), (int)(c.Height * s));
            if (c is TabControl || c is TabPage || c is Panel) Grow(c.Controls, s);
        }
    }

    public static Icon Cup() {
        using (var picture = new Bitmap(32, 32)) {
            using (var g = Graphics.FromImage(picture)) Draw(g, new RectangleF(1, 1, 30, 30), Dark);
            return Icon.FromHandle(picture.GetHicon());
        }
    }

    public static void Draw(Graphics g, RectangleF r, Color color) {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        float u = r.Width / 16;
        using (var brush = new SolidBrush(color)) using (var pen = new Pen(color, 1.4f * u)) {
            g.FillPie(brush, r.X + u, r.Y - 1.5f * u, 10 * u, 15 * u, 0, 180);
            g.DrawArc(pen, r.X + 9 * u, r.Y + 6.6f * u, 4.5f * u, 4 * u, -90, 180);
            g.FillRectangle(brush, r.X, r.Y + 14.2f * u, 13 * u, 1.3f * u);
            for (int i = 0; i < 3; i++) g.DrawArc(pen, r.X + (2.2f + 2.6f * i) * u, r.Y + 0.6f * u, 2.6f * u, 3.6f * u, 110, 140);
        }
    }
}

/// The band at the top, with the name of the shop.
class Header : Panel {
    public Header() { DoubleBuffered = true; }

    protected override void OnPaint(PaintEventArgs e) {
        base.OnPaint(e);
        float s = e.Graphics.DpiX / 96;
        Look.Draw(e.Graphics, new RectangleF(20 * s, 14 * s, 36 * s, 36 * s), Color.White);
        using (var cream = new SolidBrush(Look.Chosen)) using (Font big = Look.Letters(17, FontStyle.Bold), small = Look.Letters(9)) {
            e.Graphics.DrawString("Coffee Shop", big, Brushes.White, 64 * s, 6 * s);
            e.Graphics.DrawString("Freshly roasted, every morning", small, cream, 67 * s, 38 * s);
        }
    }
}

class CoffeeShop : Form {
    static readonly string[] Drinks = { "Espresso", "Latte", "Cappuccino", "Tea", "Hot chocolate" };
    static readonly decimal[] Prices = { 1.50m, 2.80m, 3.00m, 2.00m, 3.20m };
    const decimal Large = 0.60m, Shot = 0.50m, Oat = 0.40m;

    readonly TextBox customer = new TextBox { Name = "customer", AccessibleName = "Customer", Left = 110, Top = 18, Width = 200 };
    readonly CheckBox member = new CheckBox { Name = "member", Text = "Loyalty card: 10% off", Left = 110, Top = 48, Width = 200 };
    readonly ComboBox drink = new ComboBox { Name = "drink", AccessibleName = "Drink", Left = 110, Top = 92, Width = 200, DropDownStyle = ComboBoxStyle.DropDownList };
    readonly RadioButton regular = new RadioButton { Name = "regular", Text = "Regular", Left = 0, Top = 0, Width = 84, Checked = true };
    readonly RadioButton large = new RadioButton { Name = "large", Text = "Large (+0.60)", Left = 86, Top = 0, Width = 116 };
    readonly CheckBox extraShot = new CheckBox { Name = "extraShot", Text = "Extra shot (+0.50)", Left = 110, Top = 160, Width = 200 };
    readonly CheckBox oatMilk = new CheckBox { Name = "oatMilk", Text = "Oat milk (+0.40)", Left = 110, Top = 186, Width = 200 };
    readonly NumericUpDown quantity = new NumericUpDown { Name = "quantity", AccessibleName = "Quantity", Left = 110, Top = 220, Width = 70, Minimum = 1, Maximum = 20 };
    readonly TextBox notes = new TextBox { Name = "notes", AccessibleName = "Notes", Left = 110, Top = 256, Width = 200, Height = 58, Multiline = true };
    readonly Button add = Look.Button("add", "Add to the order", 110, 328, 200, Look.Accent);

    readonly DataGridView order = Look.Grid("order", "Order", 340, 18, 510, 240, "Drink", "Details", "Quantity", "Price");
    readonly Button remove = Look.Plain("remove", "Remove line", 340, 270, 120);
    readonly Label subtotal = new Label { Name = "subtotal", Left = 620, Top = 266, Width = 230, Text = "Subtotal: 0.00", TextAlign = ContentAlignment.MiddleRight, ForeColor = Look.Soft };
    readonly Label discount = new Label { Name = "discount", Left = 620, Top = 288, Width = 230, Text = "Discount: 0.00", TextAlign = ContentAlignment.MiddleRight, ForeColor = Look.Soft };
    readonly Label total = new Label { Name = "total", Left = 560, Top = 310, Width = 290, Height = 36, Text = "Total: 0.00", TextAlign = ContentAlignment.MiddleRight, Font = Look.Letters(16, FontStyle.Bold) };
    readonly ComboBox payment = new ComboBox { Name = "payment", AccessibleName = "Payment", Left = 590, Top = 360, Width = 120, DropDownStyle = ComboBoxStyle.DropDownList };
    readonly Button pay = Look.Button("pay", "Pay", 730, 356, 120, Look.Green);

    readonly DataGridView sales = Look.Grid("sales", "Sales", 18, 18, 832, 330, "Number", "Customer", "Items", "Payment", "Total");
    readonly Label sold = new Label { Name = "sold", Left = 18, Top = 362, Width = 400, Height = 28, Text = "Nothing sold yet", Font = Look.Letters(12, FontStyle.Bold) };
    readonly Button export = Look.Plain("export", "Export the sales", 700, 358, 150);

    readonly TabControl tabs = new TabControl { Name = "tabs", Left = 12, Top = 102, Width = 876, Height = 434, Padding = new Point(18, 6) };
    readonly Label status = new Label { Name = "status", Dock = DockStyle.Bottom, Height = 30, Text = "Ready", BackColor = Look.Chosen, TextAlign = ContentAlignment.MiddleLeft, Padding = new Padding(14, 0, 0, 0) };

    CoffeeShop() {
        AutoScaleMode = AutoScaleMode.None;
        Name = "MainForm";
        Text = "Coffee Shop";
        Icon = Look.Cup();
        ClientSize = new Size(900, 576);
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        Font = Look.Letters(9.75f);
        BackColor = Look.Cream;
        ForeColor = Look.Text;

        var menu = new MenuStrip { Name = "menu", BackColor = Color.White, Font = Font };
        menu.Items.Add(Unfolds("Order", Entry("New", () => Clear("Ready")), Entry("Receipt", Receipt), new ToolStripSeparator(), Entry("Exit", Close)));
        menu.Items.Add(Unfolds("Day", Entry("Export the sales", Export), Entry("Start again", StartAgain)));
        menu.Items.Add(Unfolds("Help", Entry("About", About)));
        MainMenuStrip = menu;

        drink.Items.AddRange(Drinks);
        payment.Items.AddRange(new object[] { "Cash", "Card" });
        drink.SelectedIndex = payment.SelectedIndex = 0;
        var size = new Panel { Name = "size", AccessibleName = "Size", Left = 110, Top = 128, Width = 204, Height = 26 };
        size.Controls.AddRange(new Control[] { regular, large });

        add.Click += (s, e) => Add();
        remove.Click += (s, e) => Remove();
        member.CheckedChanged += (s, e) => Count();
        pay.Click += (s, e) => Pay();
        export.Click += (s, e) => Export();

        var till = new TabPage("Till") { Name = "till", BackColor = Color.White };
        till.Controls.AddRange(new Control[] {
            Look.Caption("Customer", 18, 21), customer, member, Look.Caption("Drink", 18, 95), drink, Look.Caption("Size", 18, 130), size, Look.Caption("Extras", 18, 162), extraShot, oatMilk,
            Look.Caption("Quantity", 18, 222), quantity, Look.Caption("Notes", 18, 258), notes, add, order, remove, subtotal, discount, total, Look.Caption("Payment", 524, 363, 64), payment, pay
        });
        var day = new TabPage("Sales of the day") { Name = "day", BackColor = Color.White };
        day.Controls.AddRange(new Control[] { sales, sold, export });
        tabs.TabPages.AddRange(new[] { till, day });
        Controls.AddRange(new Control[] { tabs, new Header { Name = "header", Dock = DockStyle.Top, Height = 66, BackColor = Look.Dark }, menu, status });
        Look.Grow(this);
    }

    static ToolStripMenuItem Unfolds(string text, params ToolStripItem[] entries) {
        var m = new ToolStripMenuItem(text);
        m.DropDownItems.AddRange(entries);
        return m;
    }

    static ToolStripMenuItem Entry(string text, Action what) { return new ToolStripMenuItem(text, null, (s, e) => what()); }

    static decimal Price(DataGridViewRow r) { return decimal.Parse((string)r.Cells["price"].Value, CultureInfo.InvariantCulture); }

    decimal Subtotal() { return order.Rows.Cast<DataGridViewRow>().Sum(r => Price(r)); }
    decimal Discount() { return member.Checked ? Math.Round(Subtotal() * 0.1m, 2, MidpointRounding.AwayFromZero) : 0; }

    void Count() {
        subtotal.Text = "Subtotal: " + Look.Said(Subtotal());
        discount.Text = "Discount: " + Look.Said(Discount());
        total.Text = "Total: " + Look.Said(Subtotal() - Discount());
    }

    void Add() {
        var details = new List<string>();
        decimal each = Prices[drink.SelectedIndex];
        if (large.Checked) { each += Large; details.Add("large"); }
        if (extraShot.Checked) { each += Shot; details.Add("extra shot"); }
        if (oatMilk.Checked) { each += Oat; details.Add("oat milk"); }
        if (notes.Text.Trim() != "") details.Add(notes.Text.Trim());
        order.Rows.Add(drink.Text, string.Join(", ", details), Look.Said(quantity.Value, "0"), Look.Said(each * quantity.Value));
        order.ClearSelection();
        status.Text = "Added: " + Look.Said(quantity.Value, "0") + " x " + drink.Text;
        // The next drink begins without extras.
        Choose();
        Count();
    }

    void Choose() {
        regular.Checked = true;
        extraShot.Checked = oatMilk.Checked = false;
        notes.Text = "";
        quantity.Value = 1;
    }

    void Remove() {
        if (order.SelectedRows.Count == 0) { status.Text = "Choose a line first"; return; }
        var line = order.SelectedRows[0];
        status.Text = "Removed: " + line.Cells["drink"].Value;
        order.Rows.Remove(line);
        order.ClearSelection();
        Count();
    }

    void Pay() {
        if (order.Rows.Count == 0) { status.Text = "There is nothing to pay"; return; }
        if (customer.Text.Trim() == "") { status.Text = "Who is it for?"; return; }
        string who = customer.Text.Trim(), sum = Look.Said(Subtotal() - Discount());
        int items = order.Rows.Cast<DataGridViewRow>().Sum(r => int.Parse((string)r.Cells["quantity"].Value));
        sales.Rows.Add((sales.Rows.Count + 1).ToString(), who, items.ToString(), payment.Text, sum);
        sales.ClearSelection();
        CountSales();
        Clear("Thank you, " + who + ": " + sum + " paid");
    }

    void CountSales() {
        decimal all = sales.Rows.Cast<DataGridViewRow>().Sum(r => Price(r, "total"));
        sold.Text = sales.Rows.Count == 0 ? "Nothing sold yet" : "Sold today: " + Look.Said(all);
    }

    static decimal Price(DataGridViewRow r, string column) { return decimal.Parse((string)r.Cells[column].Value, CultureInfo.InvariantCulture); }

    void Clear(string said) {
        order.Rows.Clear();
        customer.Text = "";
        drink.SelectedIndex = payment.SelectedIndex = 0;
        member.Checked = false;
        Choose();
        Count();
        status.Text = said;
    }

    void StartAgain() {
        sales.Rows.Clear();
        CountSales();
        Clear("Ready");
    }

    // It always goes to the same place, in the temporary folder.
    void Export() {
        if (sales.Rows.Count == 0) { status.Text = "There are no sales to export"; return; }
        string folder = Path.Combine(Path.GetTempPath(), "CoffeeShop");
        Directory.CreateDirectory(folder);
        var lines = new List<string> { "Number,Customer,Items,Payment,Total" };
        foreach (DataGridViewRow r in sales.Rows) lines.Add(string.Join(",", r.Cells.Cast<DataGridViewCell>().Select(c => c.Value)));
        File.WriteAllText(Path.Combine(folder, "sales.csv"), string.Join("\r\n", lines) + "\r\n", new UTF8Encoding(false));
        status.Text = "Exported: " + sales.Rows.Count + (sales.Rows.Count == 1 ? " sale" : " sales");
    }

    // The till waits until these windows are closed.
    void Dialog(string name, string title, int height, params Control[] inside) {
        using (var window = new Form {
            Name = name, Text = title, FormBorderStyle = FormBorderStyle.FixedDialog, MaximizeBox = false, MinimizeBox = false, ShowInTaskbar = false, StartPosition = FormStartPosition.CenterParent, BackColor = Color.White, ForeColor = ForeColor, Font = Font
        }) {
            window.AutoScaleMode = AutoScaleMode.None;
            window.ClientSize = new Size(320, height);
            var close = Look.Button("close", "Close", 205, height - 49, 100, Look.Accent);
            close.DialogResult = DialogResult.OK;
            window.Controls.AddRange(inside);
            window.Controls.Add(close);
            window.AcceptButton = window.CancelButton = close;
            Look.Grow(window);
            window.ShowDialog(this);
        }
    }

    void Receipt() {
        var lines = new ListBox { Name = "lines", AccessibleName = "Lines", Left = 15, Top = 48, Width = 290, Height = 150, BorderStyle = BorderStyle.None, BackColor = Look.Cream, IntegralHeight = false };
        foreach (DataGridViewRow r in order.Rows) lines.Items.Add(r.Cells["quantity"].Value + " x " + r.Cells["drink"].Value + ": " + r.Cells["price"].Value);
        Dialog("Receipt", "Receipt", 285,
            new Label { Name = "whose", Left = 12, Top = 12, Width = 290, Height = 26, Text = customer.Text.Trim() == "" ? "Order" : "Order of " + customer.Text.Trim(), Font = Look.Letters(12, FontStyle.Bold) }, lines,
            new Label { Name = "sum", Left = 12, Top = 206, Width = 290, Text = total.Text, Font = Look.Letters(9.75f, FontStyle.Bold) });
    }

    void About() {
        Dialog("About", "About", 150, new Label { Name = "what", Left = 15, Top = 18, Width = 290, Height = 70, Text = "The till of a coffee shop that does not exist: an example of OpenGUITest, to try its tests." });
    }

    [DllImport("user32.dll")]
    static extern bool SetProcessDPIAware();

    [STAThread]
    static void Main() {
        SetProcessDPIAware();
        Application.EnableVisualStyles();
        Application.Run(new CoffeeShop());
    }
}
