import java.awt.*;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import javax.swing.*;
import javax.swing.border.EmptyBorder;
import javax.swing.border.MatteBorder;
import javax.swing.table.DefaultTableCellRenderer;
import javax.swing.table.DefaultTableModel;
import javax.swing.table.JTableHeader;
import javax.swing.tree.DefaultMutableTreeNode;
import javax.swing.tree.DefaultTreeCellRenderer;
import javax.swing.tree.TreePath;

/** The other application of the example: the stock of a coffee roastery, made with Swing. build.ps1 compiles it, for Java 8 and later. */
public class Roastery {
    static final Color DARK = new Color(38, 58, 52), CREAM = new Color(247, 248, 244), ACCENT = new Color(46, 125, 107), LINE = new Color(216, 224, 218), TEXT = new Color(38, 46, 43), SOFT = new Color(104, 120, 113), CHOSEN = new Color(222, 238, 231), LOW = new Color(190, 74, 48);
    /** How much bigger than at 100 % everything is. */
    static final double SCALE = Double.parseDouble(System.getProperty("roastery.scale", "1"));
    static final Font LETTERS = new Font("Segoe UI", Font.PLAIN, px(13)), BOLD = LETTERS.deriveFont(Font.BOLD);
    /** With this many kilos or less, it is time to buy. */
    static final int FEW = 10;

    static class Coffee {
        final String name, continent, roast;
        final double price;
        int kilos;

        Coffee(String name, String continent, String roast, int kilos, double price) {
            this.name = name;
            this.continent = continent;
            this.roast = roast;
            this.kilos = kilos;
            this.price = price;
        }
    }

    final List<Coffee> coffees = new ArrayList<>();
    /** What is chosen in the tree: a continent, a coffee, or everything. */
    String place = "Coffees";

    final JFrame frame = named(new JFrame("Roastery"), "MainFrame");
    final JTree origins = named(new JTree(), "origins");
    final JTabbedPane tabs = named(new JTabbedPane(), "tabs");
    final JTextField search = named(new JTextField(16), "search");
    final JCheckBox lowOnly = named(new JCheckBox("Only what is running out"), "lowOnly");
    final DefaultTableModel stockRows = rows("Coffee", "Origin", "Roast", "Kilos", "Price", "State"), movementRows = rows("Kind", "Coffee", "Kilos", "Who", "Details");
    final JTable stock = table(stockRows, "stock"), movements = table(movementRows, "movements");
    final JRadioButton receive = named(new JRadioButton("We receive", true), "receive"), send = named(new JRadioButton("We send"), "send");
    final JTextField who = named(new JTextField(18), "who");
    final JComboBox<String> coffee = named(new JComboBox<>(), "coffee");
    final JSpinner kilos = named(new JSpinner(new SpinnerNumberModel(5, 1, 100, 1)), "kilos");
    final JSlider hurry = named(new JSlider(1, 5, 1), "hurry");
    final JCheckBox tasted = named(new JCheckBox("It has been tasted"), "tasted");
    final JTextArea notes = named(new JTextArea(3, 18), "notes");
    final JLabel status = named(new JLabel("Ready"), "status"), total = named(new JLabel(), "total");

    static int px(int units) { return (int) Math.round(units * SCALE); }

    static EmptyBorder margin(int top, int left, int bottom, int right) { return new EmptyBorder(px(top), px(left), px(bottom), px(right)); }

    static <T extends Component> T named(T c, String name) {
        c.setName(name);
        return c;
    }

    static DefaultTableModel rows(String... columns) {
        return new DefaultTableModel(columns, 0) {
            @Override public boolean isCellEditable(int row, int column) { return false; }
        };
    }

    static JTable table(DefaultTableModel rows, String name) {
        JTable t = named(new JTable(rows), name);
        t.setRowHeight(px(28));
        t.setFont(LETTERS);
        t.setGridColor(LINE);
        t.setShowVerticalLines(false);
        t.setSelectionBackground(CHOSEN);
        t.setSelectionForeground(TEXT);
        t.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        t.setFillsViewportHeight(true);
        t.getTableHeader().setReorderingAllowed(false);
        t.getTableHeader().setDefaultRenderer(new DefaultTableCellRenderer() {
            @Override public Component getTableCellRendererComponent(JTable table, Object value, boolean chosen, boolean focus, int row, int column) {
                JLabel l = (JLabel) super.getTableCellRendererComponent(table, value, false, false, row, column);
                l.setFont(BOLD);
                l.setBackground(CHOSEN);
                l.setBorder(margin(7, 6, 7, 6));
                return l;
            }
        });
        t.setDefaultRenderer(Object.class, new DefaultTableCellRenderer() {
            @Override public Component getTableCellRendererComponent(JTable table, Object value, boolean chosen, boolean focus, int row, int column) {
                JLabel l = (JLabel) super.getTableCellRendererComponent(table, value, chosen, false, row, column);
                boolean low = "Low".equals(value);
                l.setForeground(low ? LOW : TEXT);
                l.setFont(low ? BOLD : LETTERS);
                l.setBorder(margin(0, 6, 0, 6));
                return l;
            }
        });
        return t;
    }

    static JButton button(String name, String text, Color color, Color letters) {
        JButton b = named(new JButton(text) {
            @Override protected void paintComponent(Graphics g) {
                Graphics2D d = (Graphics2D) g.create();
                d.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
                d.setColor(getModel().isRollover() ? getBackground().brighter() : getBackground());
                d.fillRoundRect(0, 0, getWidth(), getHeight(), px(8), px(8));
                d.dispose();
                super.paintComponent(g);
            }
        }, name);
        b.setFont(BOLD);
        b.setBackground(color);
        b.setForeground(letters);
        b.setContentAreaFilled(false);
        b.setBorderPainted(false);
        b.setFocusPainted(false);
        b.setBorder(margin(9, 20, 9, 20));
        b.setCursor(Cursor.getPredefinedCursor(Cursor.HAND_CURSOR));
        return b;
    }

    static JScrollPane scroll(Component inside, String name) {
        JScrollPane s = named(new JScrollPane(inside), name);
        s.getViewport().setName(name + "View");
        s.setBorder(BorderFactory.createLineBorder(LINE));
        return s;
    }

    static JPanel panel(String name, LayoutManager layout, int margin) {
        JPanel p = named(new JPanel(layout), name);
        p.setBackground(Color.WHITE);
        p.setBorder(margin(margin, margin, margin, margin));
        return p;
    }

    static String money(double value) { return String.format(Locale.ROOT, "%.2f", value); }

    JMenuItem entry(String text, Runnable what) {
        JMenuItem i = new JMenuItem(text);
        i.addActionListener(e -> what.run());
        return i;
    }

    void open() {
        JMenuBar bar = named(new JMenuBar(), "bar");
        JMenu stockMenu = new JMenu("Stock"), help = new JMenu("Help");
        stockMenu.add(entry("Start again", this::startAgain));
        stockMenu.addSeparator();
        stockMenu.add(entry("Exit", () -> System.exit(0)));
        help.add(entry("About", () -> message("About", "The stock of a roastery that does not exist: an example of OpenGUITest.")));
        bar.add(stockMenu);
        bar.add(help);
        frame.setJMenuBar(bar);

        JPanel all = panel("all", new BorderLayout(), 0);
        all.setBackground(CREAM);
        all.add(header(), BorderLayout.NORTH);
        all.add(side(), BorderLayout.WEST);
        tabs.addTab("Stock", stockPage());
        tabs.addTab("New movement", movementPage());
        tabs.addTab("Movements", movementsPage());
        JPanel middle = panel("middle", new BorderLayout(), 12);
        middle.setBackground(CREAM);
        middle.add(tabs);
        all.add(middle, BorderLayout.CENTER);
        all.add(footer(), BorderLayout.SOUTH);
        frame.setContentPane(all);

        startAgain();
        frame.setIconImages(java.util.Arrays.asList(bean(16), bean(32), bean(64)));
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        frame.setSize(px(920), px(660));
        frame.setMinimumSize(new Dimension(px(820), px(660)));
        frame.setLocationRelativeTo(null);
        frame.setVisible(true);
    }

    /** A coffee bean: an oval with its line. */
    static void draw(Graphics2D g, double size, Color color, Color line) {
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        g.rotate(Math.PI / 5, size / 2, size / 2);
        g.setColor(color);
        g.fill(new java.awt.geom.Ellipse2D.Double(size * 0.2, size * 0.05, size * 0.6, size * 0.9));
        g.setColor(line);
        g.setStroke(new BasicStroke((float) size / 14));
        g.draw(new java.awt.geom.CubicCurve2D.Double(size / 2, size * 0.08, size * 0.3, size * 0.4, size * 0.7, size * 0.6, size / 2, size * 0.92));
    }

    static Image bean(int size) {
        java.awt.image.BufferedImage i = new java.awt.image.BufferedImage(size, size, java.awt.image.BufferedImage.TYPE_INT_ARGB);
        draw(i.createGraphics(), size, ACCENT, Color.WHITE);
        return i;
    }

    JPanel header() {
        JPanel p = named(new JPanel(new GridLayout(2, 1)) {
            @Override protected void paintComponent(Graphics g) {
                super.paintComponent(g);
                Graphics2D d = (Graphics2D) g.create();
                d.translate(px(18), px(14));
                draw(d, px(40), Color.WHITE, DARK);
                d.dispose();
            }
        }, "header");
        p.setBackground(DARK);
        p.setBorder(margin(9, 72, 11, 12));
        JLabel title = named(new JLabel("Roastery"), "title"), about = named(new JLabel("Green coffee in, roasted coffee out"), "about");
        title.setFont(LETTERS.deriveFont(Font.BOLD, px(22)));
        title.setForeground(Color.WHITE);
        about.setFont(LETTERS);
        about.setForeground(CHOSEN);
        p.add(title);
        p.add(about);
        return p;
    }

    JPanel side() {
        DefaultTreeCellRenderer look = new DefaultTreeCellRenderer();
        look.setLeafIcon(null);
        look.setOpenIcon(null);
        look.setClosedIcon(null);
        look.setBackgroundSelectionColor(CHOSEN);
        look.setBorderSelectionColor(CHOSEN);
        look.setTextSelectionColor(TEXT);
        look.setTextNonSelectionColor(TEXT);
        origins.setCellRenderer(look);
        origins.setFont(LETTERS);
        origins.setRowHeight(px(26));
        origins.setBorder(margin(8, 8, 8, 8));
        origins.addTreeSelectionListener(e -> {
            TreePath chosen = origins.getSelectionPath();
            place = chosen == null ? "Coffees" : chosen.getLastPathComponent().toString();
            show();
        });
        JPanel p = panel("side", new BorderLayout(), 12);
        p.setBackground(CREAM);
        p.setBorder(margin(12, 12, 12, 0));
        JScrollPane s = scroll(origins, "originsScroll");
        s.setPreferredSize(new Dimension(px(180), px(100)));
        p.add(s);
        return p;
    }

    JPanel stockPage() {
        JPanel top = panel("filters", new FlowLayout(FlowLayout.LEFT, px(8), 0), 0);
        top.add(new JLabel("Search"));
        top.add(search);
        lowOnly.setOpaque(false);
        top.add(lowOnly);
        search.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            @Override public void insertUpdate(javax.swing.event.DocumentEvent e) { show(); }
            @Override public void removeUpdate(javax.swing.event.DocumentEvent e) { show(); }
            @Override public void changedUpdate(javax.swing.event.DocumentEvent e) { show(); }
        });
        lowOnly.addActionListener(e -> show());
        JPanel p = panel("stockPage", new BorderLayout(0, px(12)), 14);
        p.add(top, BorderLayout.NORTH);
        p.add(scroll(stock, "stockScroll"));
        return p;
    }

    void row(JPanel form, int row, String caption, Component c) {
        GridBagConstraints g = new GridBagConstraints();
        g.gridy = row;
        g.insets = new Insets(px(5), 0, px(5), px(16));
        g.anchor = GridBagConstraints.NORTHWEST;
        JLabel l = new JLabel(caption);
        l.setForeground(SOFT);
        form.add(l, g);
        g.gridx = 1;
        g.weightx = 1;
        form.add(c, g);
    }

    JPanel movementPage() {
        ButtonGroup kinds = new ButtonGroup();
        JPanel kind = panel("kind", new FlowLayout(FlowLayout.LEFT, 0, 0), 0), buttons = panel("buttons", new FlowLayout(FlowLayout.LEFT, 0, 0), 0);
        for (JRadioButton b : new JRadioButton[] { receive, send }) {
            kinds.add(b);
            b.setOpaque(false);
            kind.add(b);
        }
        hurry.setMajorTickSpacing(1);
        hurry.setPaintTicks(true);
        hurry.setPaintLabels(true);
        hurry.setSnapToTicks(true);
        hurry.setOpaque(false);
        tasted.setOpaque(false);
        notes.setLineWrap(true);
        notes.setFont(LETTERS);
        JButton save = button("save", "Save the movement", ACCENT, Color.WHITE), clear = button("clear", "Clear", CHOSEN, TEXT);
        save.addActionListener(e -> save());
        clear.addActionListener(e -> clear());
        buttons.add(save);
        buttons.add(Box.createHorizontalStrut(px(10)));
        buttons.add(clear);
        JPanel form = panel("form", new GridBagLayout(), 0);
        row(form, 0, "Kind", kind);
        row(form, 1, "Who", who);
        row(form, 2, "Coffee", coffee);
        row(form, 3, "Kilos", kilos);
        row(form, 4, "Hurry", hurry);
        row(form, 5, "", tasted);
        row(form, 6, "Notes", scroll(notes, "notesScroll"));
        row(form, 7, "", buttons);
        JPanel p = panel("movementPage", new BorderLayout(), 14);
        p.add(form, BorderLayout.NORTH);
        return p;
    }

    JPanel movementsPage() {
        JPanel p = panel("movementsPage", new BorderLayout(), 14);
        p.add(scroll(movements, "movementsScroll"));
        return p;
    }

    JPanel footer() {
        JPanel p = panel("footer", new BorderLayout(), 8);
        p.setBackground(CHOSEN);
        p.setBorder(margin(8, 14, 8, 14));
        total.setFont(BOLD);
        p.add(status, BorderLayout.WEST);
        p.add(total, BorderLayout.EAST);
        return p;
    }

    void startAgain() {
        coffees.clear();
        coffees.add(new Coffee("Colombia", "America", "Medium", 40, 11.50));
        coffees.add(new Coffee("Brazil", "America", "Dark", 60, 9.00));
        coffees.add(new Coffee("Guatemala", "America", "Medium", 25, 12.00));
        coffees.add(new Coffee("Ethiopia", "Africa", "Light", 30, 14.50));
        coffees.add(new Coffee("Kenya", "Africa", "Light", 8, 16.00));
        coffees.add(new Coffee("Sumatra", "Asia", "Dark", 20, 13.00));
        DefaultMutableTreeNode root = new DefaultMutableTreeNode("Coffees"), continent = null;
        coffee.removeAllItems();
        for (Coffee c : coffees) {
            if (continent == null || !continent.toString().equals(c.continent)) root.add(continent = new DefaultMutableTreeNode(c.continent));
            continent.add(new DefaultMutableTreeNode(c.name));
            coffee.addItem(c.name);
        }
        origins.setModel(new javax.swing.tree.DefaultTreeModel(root));
        for (int i = 0; i < origins.getRowCount(); i++) origins.expandRow(i);
        place = "Coffees";
        movementRows.setRowCount(0);
        lowOnly.setSelected(false);
        search.setText("");
        tabs.setSelectedIndex(0);
        clear();
        show();
        status.setText("Ready");
    }

    void clear() {
        receive.setSelected(true);
        who.setText("");
        coffee.setSelectedIndex(0);
        kilos.setValue(5);
        hurry.setValue(1);
        tasted.setSelected(false);
        notes.setText("");
        status.setText("Ready");
    }

    /** Puts in the table what has been asked for, and adds up all that there is. */
    void show() {
        stockRows.setRowCount(0);
        int all = 0;
        double value = 0;
        String wanted = search.getText().trim().toLowerCase(Locale.ROOT);
        for (Coffee c : coffees) {
            all += c.kilos;
            value += c.kilos * c.price;
            boolean here = place.equals("Coffees") || place.equals(c.continent) || place.equals(c.name);
            if (here && c.name.toLowerCase(Locale.ROOT).contains(wanted) && (!lowOnly.isSelected() || c.kilos <= FEW)) {
                stockRows.addRow(new Object[] { c.name, c.continent, c.roast, String.valueOf(c.kilos), money(c.price), c.kilos <= FEW ? "Low" : "Enough" });
            }
        }
        total.setText(all + " kg, worth " + money(value));
    }

    void save() {
        Coffee c = coffees.get(coffee.getSelectedIndex());
        int many = (Integer) kilos.getValue();
        String name = who.getText().trim();
        if (name.isEmpty()) {
            message("Something is missing", "Say who it comes from, or who it is for.");
            return;
        }
        if (send.isSelected() && many > c.kilos) {
            message("Not enough coffee", "There are only " + c.kilos + " kg of " + c.name + ".");
            return;
        }
        c.kilos += send.isSelected() ? -many : many;
        List<String> details = new ArrayList<>();
        if (hurry.getValue() > 3) details.add("urgent");
        if (tasted.isSelected()) details.add("tasted");
        if (!notes.getText().trim().isEmpty()) details.add(notes.getText().trim());
        movementRows.addRow(new Object[] { send.isSelected() ? "Sent" : "Received", c.name, String.valueOf(many), name, String.join(", ", details) });
        String said = (send.isSelected() ? "Sent " : "Received ") + many + " kg of " + c.name;
        show();
        clear();
        status.setText(said);
    }

    /** The program waits until it is closed. */
    void message(String title, String text) {
        status.setText(title);
        JDialog d = named(new JDialog(frame, title, true), "message");
        JPanel all = panel("messageAll", new BorderLayout(0, px(18)), 20), below = panel("messageButtons", new FlowLayout(FlowLayout.RIGHT, 0, 0), 0);
        JLabel said = named(new JLabel(text), "said");
        JButton close = button("close", "Close", ACCENT, Color.WHITE);
        close.addActionListener(e -> d.dispose());
        below.add(close);
        all.add(said, BorderLayout.CENTER);
        all.add(below, BorderLayout.SOUTH);
        d.setContentPane(all);
        d.getRootPane().setDefaultButton(close);
        d.pack();
        d.setResizable(false);
        d.setLocationRelativeTo(frame);
        d.setVisible(true);
    }

    public static void main(String[] args) throws Exception {
        UIManager.setLookAndFeel(UIManager.getSystemLookAndFeelClassName());
        for (Object key : java.util.Collections.list(UIManager.getDefaults().keys())) if (key.toString().endsWith(".font")) UIManager.put(key, new javax.swing.plaf.FontUIResource(LETTERS));
        UIManager.put("Tree.paintLines", false);
        SwingUtilities.invokeLater(() -> new Roastery().open());
    }
}
