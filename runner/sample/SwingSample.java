import java.awt.*;
import java.awt.event.*;
import java.util.function.Consumer;
import javax.swing.*;
import javax.swing.table.DefaultTableModel;
import javax.swing.tree.DefaultMutableTreeNode;

/** A window with the usual controls of Swing and, with `awt`, another one with those of AWT. What is done is said in the label `status`. */
public class SwingSample {
    /** A button of the program, with a method that does not end until its window is closed. */
    public static class Own extends JButton {
        public Own() { super("Own"); }
        public String question(String text) { return "said " + JOptionPane.showConfirmDialog(this, text, "Question", JOptionPane.YES_NO_OPTION); }
    }

    static JLabel status = named(new JLabel("Ready"), "status");

    static <T extends Component> T named(T c, String name) { c.setName(name); return c; }

    static JMenuItem item(String text) {
        JMenuItem i = new JMenuItem(text);
        i.addActionListener(e -> status.setText(text + " chosen"));
        return i;
    }

    static void swing() {
        JFrame f = named(new JFrame("Sample (Swing)"), "MainFrame");
        JTextField customer = named(new JTextField("Ana", 14), "customer");
        JPasswordField secret = named(new JPasswordField(10), "secret");
        JComboBox<String> city = named(new JComboBox<>(new String[] { "Alicante", "Madrid", "Málaga" }), "city");
        JCheckBox vip = named(new JCheckBox("VIP"), "vip");
        JRadioButton cash = named(new JRadioButton("Cash"), "cash"), card = named(new JRadioButton("Card"), "card");
        ButtonGroup pay = new ButtonGroup();
        pay.add(cash);
        pay.add(card);
        JList<String> extras = named(new JList<>(new String[] { "GPS", "Baby seat", "Chains" }), "extras");
        JTable lines = named(new JTable(new DefaultTableModel(new Object[][] { { "Car", 100 }, { "Fuel", 40 } }, new Object[] { "Item", "Price" })), "lines");
        JTextArea notes = named(new JTextArea("one\ntwo", 4, 20), "notes");
        DefaultMutableTreeNode root = new DefaultMutableTreeNode("Fleet"), cars = new DefaultMutableTreeNode("Cars");
        cars.add(new DefaultMutableTreeNode("Small"));
        cars.add(new DefaultMutableTreeNode("Big"));
        root.add(cars);
        root.add(new DefaultMutableTreeNode("Vans"));
        JTree fleet = named(new JTree(root), "fleet");
        JTabbedPane tabs = named(new JTabbedPane(), "tabs");
        tabs.addTab("Lines", new JScrollPane(lines));
        tabs.addTab("Notes", new JScrollPane(notes));
        tabs.addTab("Fleet", new JScrollPane(fleet));
        tabs.setPreferredSize(new Dimension(480, 140));
        JSpinner count = named(new JSpinner(new SpinnerNumberModel(1, 0, 9, 1)), "count");
        JSlider level = named(new JSlider(0, 100, 20), "level");
        JToggleButton hold = named(new JToggleButton("Hold"), "hold");
        JButton save = named(new JButton("Save"), "save"), ask = named(new JButton("Ask"), "ask");
        // Without a name, two of them with the same text.
        JButton add1 = new JButton("Add"), add2 = new JButton("Add"), off = named(new JButton("Off"), "off");
        off.setEnabled(false);
        save.addActionListener(e -> status.setText("Saved: " + customer.getText() + ", " + city.getSelectedItem() + ", " + vip.isSelected() + ", " + (card.isSelected() ? "card" : cash.isSelected() ? "cash" : "none") + ", " + extras.getSelectedValue()));
        ask.addActionListener(e -> status.setText(JOptionPane.showConfirmDialog(f, "Sure?", "Question", JOptionPane.YES_NO_OPTION) == 0 ? "Yes" : "No"));
        add1.addActionListener(e -> status.setText("Add 1"));
        add2.addActionListener(e -> status.setText("Add 2"));
        level.addChangeListener(e -> status.setText("Level " + level.getValue()));
        count.addChangeListener(e -> status.setText("Count " + (Integer) count.getValue()));
        JPopupMenu popup = new JPopupMenu();
        popup.add(item("Copy it"));
        status.setComponentPopupMenu(popup);
        JMenuBar bar = named(new JMenuBar(), "bar");
        JMenu file = new JMenu("File"), recent = new JMenu("Recent"), edit = new JMenu("Edit");
        recent.add(item("One.txt"));
        file.add(item("New"));
        file.add(recent);
        file.addSeparator();
        JMenuItem never = item("Never");
        never.setEnabled(false);
        file.add(never);
        edit.add(new JCheckBoxMenuItem("Bold"));
        bar.add(file);
        bar.add(edit);
        f.setJMenuBar(bar);
        JPanel all = named(new JPanel(new FlowLayout(FlowLayout.LEFT)), "all");
        // For TestComplete, one that extends another is not a button.
        JButton own = named(new Own(), "own");
        own.addActionListener(e -> status.setText("Own pressed"));
        for (Component c : new Component[] { new JLabel("Customer"), customer, secret, own, city, vip, cash, card, new JScrollPane(extras), tabs, count, level, hold, save, ask, add1, add2, off, status }) all.add(c);
        f.setContentPane(all);
        f.setSize(640, 460);
        f.setLocation(100, 100);
        f.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        f.setVisible(true);
    }

    static void awt() {
        Frame f = named(new Frame("Sample (AWT)"), "AwtFrame");
        Label said = named(new Label("Ready        "), "said");
        TextField who = named(new TextField("Eva", 12), "who");
        TextArea more = named(new TextArea("one\ntwo", 3, 20), "more");
        Checkbox agree = named(new Checkbox("Agree"), "agree");
        Choice day = named(new Choice(), "day");
        for (String d : new String[] { "Monday", "Tuesday" }) day.add(d);
        List pets = named(new List(3), "pets");
        for (String p : new String[] { "Cat", "Dog", "Bird" }) pets.add(p);
        Button send = named(new Button("Send"), "send");
        Consumer<String> say = said::setText;
        send.addActionListener(e -> say.accept("Sent " + who.getText() + " " + agree.getState() + " " + day.getSelectedItem() + " " + pets.getSelectedItem()));
        f.setLayout(new FlowLayout(FlowLayout.LEFT));
        for (Component c : new Component[] { who, agree, day, pets, send, more, said }) f.add(c);
        MenuBar bar = new MenuBar();
        Menu file = new Menu("File");
        MenuItem fresh = new MenuItem("New");
        fresh.addActionListener(e -> say.accept("New chosen"));
        file.add(fresh);
        bar.add(file);
        f.setMenuBar(bar);
        f.setSize(420, 260);
        f.setLocation(720, 100);
        f.addWindowListener(new WindowAdapter() { public void windowClosing(WindowEvent e) { f.dispose(); } });
        f.setVisible(true);
    }

    public static void main(String[] args) {
        SwingUtilities.invokeLater(() -> {
            swing();
            if (args.length > 0 && args[0].equals("awt")) awt();
        });
    }
}
