// The application of the example: a till for a coffee shop, made with WinForms. build.ps1 compiles it.
using System;
using System.Drawing;
using System.Globalization;
using System.Linq;
using System.Reflection;
using System.Windows.Forms;

[assembly: AssemblyTitle("Coffee Shop")]
[assembly: AssemblyDescription("Example application of OpenGUITest")]

class CoffeeShop : Form {
    static readonly string[] Drinks = { "Espresso", "Latte", "Cappuccino", "Tea" };
    static readonly decimal[] Prices = { 1.50m, 2.80m, 3.00m, 2.00m };

    readonly TextBox customer = new TextBox { Name = "customer", AccessibleName = "Customer", Left = 110, Top = 40, Width = 200 };
    readonly ComboBox drink = new ComboBox { Name = "drink", AccessibleName = "Drink", Left = 110, Top = 75, Width = 200, DropDownStyle = ComboBoxStyle.DropDownList };
    readonly NumericUpDown quantity = new NumericUpDown { Name = "quantity", AccessibleName = "Quantity", Left = 110, Top = 110, Width = 70, Minimum = 1, Maximum = 20 };
    readonly CheckBox member = new CheckBox { Name = "member", Text = "Loyalty card: 10% off", Left = 330, Top = 40, Width = 200 };
    readonly Button add = new Button { Name = "add", Text = "Add", Left = 330, Top = 108, Width = 90 };
    readonly DataGridView order = new DataGridView {
        Name = "order", AccessibleName = "Order", Left = 15, Top = 150, Width = 510, Height = 170, ReadOnly = true, AllowUserToAddRows = false, RowHeadersVisible = false,
        SelectionMode = DataGridViewSelectionMode.FullRowSelect, AutoSizeColumnsMode = DataGridViewAutoSizeColumnsMode.Fill, BackgroundColor = SystemColors.Window
    };
    readonly Label total = new Label { Name = "total", Left = 15, Top = 335, Width = 200, Text = "Total: 0.00", Font = new Font("Segoe UI", 12, FontStyle.Bold), Height = 28 };
    readonly Button pay = new Button { Name = "pay", Text = "Pay", Left = 435, Top = 335, Width = 90 };
    readonly Label status = new Label { Name = "status", Left = 15, Top = 372, Width = 510, Text = "Ready" };

    CoffeeShop() {
        Name = "MainForm";
        Text = "Coffee Shop";
        ClientSize = new Size(540, 400);
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 9);
        var menu = new MenuStrip { Name = "menu" };
        var orders = new ToolStripMenuItem("Order");
        orders.DropDownItems.Add("New", null, (s, e) => Clear("Ready"));
        orders.DropDownItems.Add("Exit", null, (s, e) => Close());
        menu.Items.Add(orders);
        MainMenuStrip = menu;
        drink.Items.AddRange(Drinks);
        drink.SelectedIndex = 0;
        order.Columns.Add("drink", "Drink");
        order.Columns.Add("quantity", "Quantity");
        order.Columns.Add("price", "Price");
        add.Click += (s, e) => {
            order.Rows.Add(drink.Text, Said(quantity.Value, "0"), Said(Prices[drink.SelectedIndex] * quantity.Value, "0.00"));
            Count();
        };
        member.CheckedChanged += (s, e) => Count();
        pay.Click += (s, e) => Pay();
        Controls.AddRange(new Control[] { Caption("Customer", 43), customer, member, Caption("Drink", 78), drink, Caption("Quantity", 112), quantity, add, order, total, pay, status, menu });
    }

    static Label Caption(string text, int top) { return new Label { Text = text, Left = 15, Top = top, Width = 90 }; }

    // The same in every computer, whatever the language of its Windows is.
    static string Said(decimal value, string format) { return value.ToString(format, CultureInfo.InvariantCulture); }

    decimal Sum() {
        var sum = order.Rows.Cast<DataGridViewRow>().Sum(r => decimal.Parse((string)r.Cells["price"].Value, CultureInfo.InvariantCulture));
        return member.Checked ? Math.Round(sum * 0.9m, 2, MidpointRounding.AwayFromZero) : sum;
    }

    void Count() { total.Text = "Total: " + Said(Sum(), "0.00"); }

    void Pay() {
        if (order.Rows.Count == 0) status.Text = "There is nothing to pay";
        else if (customer.Text.Trim() == "") status.Text = "Who is it for?";
        else Clear("Thank you, " + customer.Text.Trim() + ": " + Said(Sum(), "0.00") + " paid");
    }

    void Clear(string said) {
        order.Rows.Clear();
        customer.Text = "";
        drink.SelectedIndex = 0;
        quantity.Value = 1;
        member.Checked = false;
        Count();
        status.Text = said;
    }

    [STAThread]
    static void Main() {
        Application.EnableVisualStyles();
        Application.Run(new CoffeeShop());
    }
}
