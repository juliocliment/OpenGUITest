import org.eclipse.swt.SWT;
import org.eclipse.swt.awt.SWT_AWT;
import org.eclipse.swt.custom.CCombo;
import org.eclipse.swt.layout.RowData;
import org.eclipse.swt.layout.RowLayout;
import org.eclipse.swt.widgets.*;

/** A window with the usual controls of SWT. What is done is said in the label of the end. */
public class SwtSample {
    static Label status;

    static MenuItem item(Menu menu, String text) {
        MenuItem i = new MenuItem(menu, SWT.PUSH);
        i.setText(text);
        i.addListener(SWT.Selection, e -> status.setText(text.replace("&", "") + " chosen"));
        return i;
    }

    static MenuItem inside(Menu menu, String text) {
        MenuItem i = new MenuItem(menu, SWT.CASCADE);
        i.setText(text);
        i.setMenu(new Menu(menu));
        return i;
    }

    static Button button(Composite in, int style, String text) {
        Button b = new Button(in, style);
        b.setText(text);
        return b;
    }

    /** A window of Swing with something of SWT inside, as those that show a page of the web. */
    static void insideSwing(Display display, boolean busy) {
        java.awt.Canvas canvas = new java.awt.Canvas();
        java.awt.EventQueue.invokeLater(() -> {
            javax.swing.JFrame frame = new javax.swing.JFrame("Sample (Swing)");
            javax.swing.JButton press = new javax.swing.JButton("Press");
            press.setName("press");
            press.addActionListener(e -> press.setText("Pressed"));
            frame.add(press, "North");
            frame.add(canvas);
            frame.setSize(400, 300);
            frame.setVisible(true);
            display.asyncExec(() -> {
                Shell inside = SWT_AWT.new_Shell(display, canvas);
                inside.setLayout(new RowLayout());
                button(inside, SWT.PUSH, "Inside");
                inside.setSize(300, 100);
                inside.setVisible(true);
            });
        });
        // With `inside-swing busy`, the thread of SWT never attends.
        while (busy) try { Thread.sleep(1000); } catch (InterruptedException e) { return; }
        while (!display.isDisposed()) if (!display.readAndDispatch()) display.sleep();
    }

    /** With `with-swing`, another window of Swing and something of AWT inside; with `inside-swing`, only one of Swing that has something of SWT. */
    public static void main(String[] args) {
        Display display = new Display();
        if (args.length > 0 && args[0].equals("inside-swing")) { insideSwing(display, args.length > 1); return; }
        Shell shell = new Shell(display);
        shell.setText("Sample (SWT)");
        shell.setLayout(new RowLayout(SWT.HORIZONTAL));
        new Label(shell, SWT.NONE).setText("Customer");
        Text customer = new Text(shell, SWT.BORDER), secret = new Text(shell, SWT.BORDER | SWT.PASSWORD);
        customer.setText("Ana");
        customer.setLayoutData(new RowData(120, SWT.DEFAULT));
        secret.setLayoutData(new RowData(80, SWT.DEFAULT));
        Combo city = new Combo(shell, SWT.READ_ONLY);
        city.setItems("Alicante", "Madrid", "Málaga");
        Button vip = button(shell, SWT.CHECK, "VIP");
        Group pay = new Group(shell, SWT.NONE);
        pay.setText("Payment");
        pay.setLayout(new RowLayout());
        Button cash = button(pay, SWT.RADIO, "Cash"), card = button(pay, SWT.RADIO, "Card");
        List extras = new List(shell, SWT.BORDER | SWT.SINGLE);
        for (String s : new String[] { "GPS", "Baby seat", "Chains" }) extras.add(s);
        TabFolder tabs = new TabFolder(shell, SWT.NONE);
        tabs.setLayoutData(new RowData(420, 120));
        Table lines = new Table(tabs, SWT.BORDER | SWT.FULL_SELECTION);
        lines.setHeaderVisible(true);
        for (String s : new String[] { "Item", "Price" }) {
            TableColumn c = new TableColumn(lines, SWT.NONE);
            c.setText(s);
            c.setWidth(120);
        }
        for (String[] row : new String[][] { { "Car", "100" }, { "Fuel", "40" } }) new TableItem(lines, SWT.NONE).setText(row);
        Text notes = new Text(tabs, SWT.MULTI | SWT.V_SCROLL);
        notes.setText("one\ntwo");
        Tree fleet = new Tree(tabs, SWT.BORDER);
        TreeItem root = new TreeItem(fleet, SWT.NONE), cars = new TreeItem(root, SWT.NONE);
        root.setText("Fleet");
        cars.setText("Cars");
        for (String s : new String[] { "Small", "Big" }) new TreeItem(cars, SWT.NONE).setText(s);
        new TreeItem(root, SWT.NONE).setText("Vans");
        // With columns, SWT puts it inside of another window.
        Tree costs = new Tree(tabs, SWT.BORDER);
        costs.setHeaderVisible(true);
        for (String s : new String[] { "What", "Price" }) {
            TreeColumn c = new TreeColumn(costs, SWT.NONE);
            c.setText(s);
            c.setWidth(120);
        }
        TreeItem year = new TreeItem(costs, SWT.NONE);
        year.setText(new String[] { "Year", "900" });
        new TreeItem(year, SWT.NONE).setText(new String[] { "Taxes", "300" });
        Object[][] pages = { { "Lines", lines }, { "Notes", notes }, { "Fleet", fleet }, { "Costs", costs } };
        for (Object[] p : pages) {
            TabItem t = new TabItem(tabs, SWT.NONE);
            t.setText((String) p[0]);
            t.setControl((Control) p[1]);
        }
        Spinner count = new Spinner(shell, SWT.BORDER);
        count.setMaximum(9);
        count.setSelection(1);
        Scale level = new Scale(shell, SWT.NONE);
        level.setSelection(20);
        Button hold = button(shell, SWT.TOGGLE, "Hold"), save = button(shell, SWT.PUSH, "Save"), ask = button(shell, SWT.PUSH, "Ask");
        // Two of them with the same text.
        Button add1 = button(shell, SWT.PUSH, "Add"), add2 = button(shell, SWT.PUSH, "Add"), off = button(shell, SWT.PUSH, "Off");
        off.setEnabled(false);
        ToolBar tools = new ToolBar(shell, SWT.FLAT);
        for (String s : new String[] { "Print", "Mail" }) {
            ToolItem t = new ToolItem(tools, SWT.PUSH);
            t.setText(s);
            t.addListener(SWT.Selection, e -> status.setText(s + " pressed"));
        }
        DateTime day = new DateTime(shell, SWT.DATE | SWT.DROP_DOWN);
        day.setDate(2025, 4, 6);
        CCombo color = new CCombo(shell, SWT.BORDER | SWT.READ_ONLY);
        color.setItems(new String[] { "Red", "Green", "Blue" });
        Button more = button(shell, SWT.PUSH, "More...");
        ProgressBar done = new ProgressBar(shell, SWT.NONE);
        done.setSelection(30);
        new Label(shell, SWT.NONE).setText("two\nlines");
        status = new Label(shell, SWT.NONE);
        status.setText("Ready");
        status.setLayoutData(new RowData(400, SWT.DEFAULT));
        save.addListener(SWT.Selection, e -> status.setText("Saved: " + customer.getText() + ", " + city.getText() + ", " + vip.getSelection() + ", "
            + (card.getSelection() ? "card" : cash.getSelection() ? "cash" : "none") + ", " + (extras.getSelectionCount() == 0 ? "null" : extras.getSelection()[0])));
        ask.addListener(SWT.Selection, e -> {
            MessageBox box = new MessageBox(shell, SWT.YES | SWT.NO | SWT.ICON_QUESTION);
            box.setText("Question");
            box.setMessage("Sure?");
            status.setText(box.open() == SWT.YES ? "Yes" : "No");
        });
        more.addListener(SWT.Selection, e -> {
            Shell dialog = new Shell(shell, SWT.DIALOG_TRIM | SWT.APPLICATION_MODAL);
            dialog.setText("More");
            dialog.setLayout(new RowLayout());
            button(dialog, SWT.PUSH, "&Close it").addListener(SWT.Selection, f -> dialog.close());
            dialog.setSize(260, 120);
            dialog.open();
            while (!dialog.isDisposed()) if (!display.readAndDispatch()) display.sleep();
            status.setText("Closed");
        });
        color.addListener(SWT.Selection, e -> status.setText(color.getText()));
        lines.addListener(SWT.DefaultSelection, e -> status.setText("Opened " + ((TableItem) e.item).getText()));
        extras.addListener(SWT.DefaultSelection, e -> status.setText("Opened " + extras.getSelection()[0]));
        fleet.addListener(SWT.Expand, e -> status.setText("Unfolded " + ((TreeItem) e.item).getText()));
        add1.addListener(SWT.Selection, e -> status.setText("Add 1"));
        add2.addListener(SWT.Selection, e -> status.setText("Add 2"));
        hold.addListener(SWT.Selection, e -> status.setText("Hold " + hold.getSelection()));
        level.addListener(SWT.Selection, e -> status.setText("Level " + level.getSelection()));
        count.addListener(SWT.Modify, e -> status.setText("Count " + count.getSelection()));
        Menu popup = new Menu(status);
        item(popup, "Copy it");
        status.setMenu(popup);
        Menu bar = new Menu(shell, SWT.BAR);
        shell.setMenuBar(bar);
        MenuItem file = inside(bar, "&File"), edit = inside(bar, "&Edit");
        item(file.getMenu(), "&New");
        item(inside(file.getMenu(), "&Recent").getMenu(), "One.txt");
        new MenuItem(file.getMenu(), SWT.SEPARATOR);
        item(file.getMenu(), "Never").setEnabled(false);
        MenuItem bold = new MenuItem(edit.getMenu(), SWT.CHECK);
        bold.setText("Bold");
        if (args.length > 0) {
            Composite holder = new Composite(shell, SWT.EMBEDDED);
            holder.setLayoutData(new RowData(100, 60));
            holder.moveAbove(status);
            java.awt.Label said = new java.awt.Label("Waiting");
            said.setName("ofAwt");
            java.awt.Button press = new java.awt.Button("Of AWT");
            press.setName("pressAwt");
            press.addActionListener(e -> said.setText("Pressed"));
            java.awt.Frame frame = SWT_AWT.new_Frame(holder);
            frame.add(press, "North");
            frame.add(said);
            java.awt.EventQueue.invokeLater(() -> {
                javax.swing.JFrame other = new javax.swing.JFrame("Other");
                javax.swing.JButton own = new javax.swing.JButton("Own");
                own.setName("own");
                own.addActionListener(e -> own.setText("Done"));
                other.add(own);
                other.setBounds(800, 100, 200, 100);
                other.setVisible(true);
            });
        }
        shell.setSize(640, 560);
        shell.setLocation(100, 100);
        shell.open();
        while (!shell.isDisposed()) {
            if (!display.readAndDispatch()) display.sleep();
        }
        display.dispose();
    }
}
