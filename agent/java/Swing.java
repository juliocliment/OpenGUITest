import java.awt.*;
import java.awt.event.*;
import java.lang.reflect.Field;
import java.util.*;
import java.util.List;
import javax.accessibility.AccessibleContext;
import javax.swing.*;
import javax.swing.text.JTextComponent;
import javax.swing.tree.TreeModel;
import javax.swing.tree.TreePath;

/**
 * The same as `Agent` does with JavaFX, for the programs with Swing and AWT. It is only loaded when the program has them: a Java may come without.
 * It is always used in the thread of the events.
 */
class Swing {
    private static boolean open;

    static Object answer(List<?> q) throws Exception {
        if (!open) {
            // What says the window of Windows of each one is closed to others from Java 9.
            Agent.open(Component.class, "java.awt", "sun.awt", "sun.awt.windows", "javax.swing");
            open = true;
        }
        String what = (String) q.get(0);
        if (what.equals("idle")) return true;
        if (what.equals("all")) return all(q.get(1) == null ? null : (Component) Agent.object(q.get(1)));
        if (what.equals("look")) return look();
        if (what.equals("focused")) return focused();
        Object o = Agent.object(q.get(1));
        if (!(o instanceof Component)) return Agent.common(what, o, q);
        Component c = (Component) o;
        switch (what) {
            case "describe": return describe(c);
            case "exists": return c.isDisplayable() || c.isShowing();
            case "focus": if (!c.requestFocusInWindow()) c.requestFocus(); return true;
            case "text": return text(c);
            case "mouse": return mouse(c, q);
            case "key": return key(c, ((Number) q.get(2)).intValue(), (String) q.get(3), ((Number) q.get(4)).intValue());
            case "settext": return write(c, (String) q.get(2));
            case "state": return state(c);
            case "items": return items(c);
            case "selected": return chosen(c);
            case "select": return select(c, ((Number) q.get(2)).intValue());
            case "cell": return cell(c, ((Number) q.get(2)).intValue(), ((Number) q.get(3)).intValue());
            case "row": return row(c, (List<?>) q.get(2), (Boolean) q.get(3));
            case "table": return table(c);
            case "chosen": return item(c);
            case "cellchosen": return c instanceof JTable && ((JTable) c).getSelectedRow() >= 0 ? Arrays.asList((long) ((JTable) c).getSelectedRow(), (long) ((JTable) c).getSelectedColumn()) : null;
            case "unfolded": return c instanceof JComboBox && ((JComboBox<?>) c).isPopupVisible();
            case "menuof": return menuOf(c);
            case "menu": return menu(c, Boolean.TRUE.equals(q.get(2)));
            case "menuitems": return menuItems(c);
            case "menuclick": return menuClick(c, (List<?>) q.get(2), q.get(3));
            default: return Agent.common(what, o, q);
        }
    }

    static void later(Runnable r) { EventQueue.invokeLater(r); }

    // ---- The tree ----

    /** As that of JavaFX: here all that there is in a window is a component. */
    private static List<Object> all(Component from) {
        List<Object> out = new ArrayList<>();
        if (from != null) {
            put(from, -1, new HashMap<>(), out);
            return out;
        }
        Map<String, Integer> count = new HashMap<>();
        for (Window w : Window.getWindows()) if (w.isShowing()) put(w, -1, count, out);
        return out;
    }

    private static void put(Component c, int parent, Map<String, Integer> count, List<Object> out) {
        String type = c.getClass().getName();
        int index = count.merge(type, 1, Integer::sum) - 1, own = out.size();
        out.add(Arrays.asList(Agent.number(c), (long) parent, type, name(c), said(c), (long) index, c.isVisible(), c.isShowing()));
        if (!(c instanceof Container)) return;
        Map<String, Integer> inside = new HashMap<>();
        for (Component k : ((Container) c).getComponents()) put(k, own, inside, out);
    }

    private static List<Object> look() throws Exception {
        List<Object> out = all(null);
        for (int i = 0; i < out.size(); i++) {
            List<Object> one = new ArrayList<>((List<?>) out.get(i));
            one.add(describe((Component) Agent.object(one.get(0))));
            out.set(i, one);
        }
        return out;
    }

    private static Object focused() {
        Component c = KeyboardFocusManager.getCurrentKeyboardFocusManager().getFocusOwner();
        // With another program in front, nobody has it: the one that will have it when a window comes back.
        for (Window w : Window.getWindows()) if (c == null && w.isShowing()) c = w.getMostRecentFocusOwner();
        return c == null ? null : Agent.number(c);
    }

    private static String name(Component c) {
        String n = c.getName();
        // Those that AWT gives by itself, `frame0`, are not of the program.
        return n == null || n.matches("(frame|dialog|win|panel|button|label|textfield|text|list|choice|checkbox|canvas|scrollpane|scrollbar|filedlg)\\d+") && own(c) ? "" : n;
    }

    private static boolean own(Component c) { return !(c instanceof JComponent); }

    /** What it says of itself to who cannot see it: its text or its title. */
    private static String said(Component c) {
        AccessibleContext a = c.getAccessibleContext();
        String n = a == null ? null : a.getAccessibleName();
        return n == null ? "" : n;
    }

    /** Whether Windows draws it: a button or a list of AWT. */
    private static boolean heavy(Component c) {
        return c instanceof Button || c instanceof Checkbox || c instanceof Choice || c instanceof java.awt.List || c instanceof TextComponent || c instanceof Label || c instanceof Scrollbar;
    }

    private static List<?> describe(Component c) throws Exception {
        Window w = c instanceof Window ? (Window) c : SwingUtilities.getWindowAncestor(c);
        if (w == null || !w.isDisplayable()) throw new Agent.Refused("the control is no longer there");
        boolean itself = c == w || heavy(c);
        Insets border = w.getInsets();
        double width = w.getWidth() - border.left - border.right, height = w.getHeight() - border.top - border.bottom;
        double x = 0, y = 0;
        if (!itself) {
            Point p = SwingUtilities.convertPoint(c, 0, 0, w);
            x = p.x - border.left;
            y = p.y - border.top;
        }
        boolean enabled = c.isEnabled() && !blocked(w);
        return Arrays.asList(handle(itself ? c : w), x, y, (double) c.getWidth(), (double) c.getHeight(), width, height, c.isShowing(), enabled, c instanceof Window ? ((Window) c).isFocused() : c.isFocusOwner(), itself);
    }

    /** Whether a window waits for another one that is open. */
    private static boolean blocked(Window w) {
        for (Window d : Window.getWindows()) {
            if (!(d instanceof Dialog) || d == w || !d.isShowing() || !((Dialog) d).isModal()) continue;
            // Those that come out of the dialog itself can be used.
            boolean inside = false;
            for (Window at = w; at != null; at = at.getOwner()) if (at == d) inside = true;
            if (!inside) return true;
        }
        return false;
    }

    private static long handle(Component c) throws Exception {
        Field f = Component.class.getDeclaredField("peer");
        f.setAccessible(true);
        Object peer = f.get(c), got = peer == null ? null : Agent.hidden(peer, "getHWnd");
        return got instanceof Number ? ((Number) got).longValue() : 0;
    }

    // ---- The mouse and the keyboard ----

    /** Goes in by the window, that finds which control is there, as what comes from Windows. */
    private static Object mouse(Component c, List<?> q) {
        if (c instanceof Button || c instanceof Checkbox) return press(c, Boolean.TRUE.equals(q.get(8)));
        Window w = c instanceof Window ? (Window) c : SwingUtilities.getWindowAncestor(c);
        if (w == null) throw new Agent.Refused("the control is no longer there");
        Insets border = w.getInsets();
        int x = (int) Math.floor(((Number) q.get(2)).doubleValue()) + border.left, y = (int) Math.floor(((Number) q.get(3)).doubleValue()) + border.top;
        int across = (int) Math.round(((Number) q.get(6)).doubleValue()), down = (int) Math.round(((Number) q.get(7)).doubleValue());
        int times = ((Number) q.get(4)).intValue(), given = ((Number) q.get(5)).intValue();
        boolean right = Boolean.TRUE.equals(q.get(8));
        int keys = held(given), button = right ? MouseEvent.BUTTON3 : MouseEvent.BUTTON1, pressed = keys | (right ? InputEvent.BUTTON3_DOWN_MASK : InputEvent.BUTTON1_DOWN_MASK);
        send(w, MouseEvent.MOUSE_MOVED, keys, x, y, 0, false, MouseEvent.NOBUTTON);
        for (int n = 1; n <= times; n++) {
            send(w, MouseEvent.MOUSE_PRESSED, pressed, x, y, n, false, button);
            if (across != 0 || down != 0) for (int s = 1; s <= 8; s++) send(w, MouseEvent.MOUSE_DRAGGED, pressed, x + across * s / 8, y + down * s / 8, n, false, MouseEvent.NOBUTTON);
            // In Windows, the menu of a control comes out when the button is released.
            send(w, MouseEvent.MOUSE_RELEASED, keys, x + across, y + down, n, right, button);
            if (across == 0 && down == 0) send(w, MouseEvent.MOUSE_CLICKED, keys, x, y, n, false, button);
        }
        return true;
    }

    /** The buttons of AWT look at where the real mouse is before they act: here they are told that they were pressed, as they do themselves afterwards. */
    private static Object press(Component c, boolean right) {
        int x = c.getWidth() / 2, y = c.getHeight() / 2, button = right ? MouseEvent.BUTTON3 : MouseEvent.BUTTON1;
        if (!right) c.requestFocusInWindow();
        send(c, MouseEvent.MOUSE_PRESSED, right ? InputEvent.BUTTON3_DOWN_MASK : InputEvent.BUTTON1_DOWN_MASK, x, y, 1, false, button);
        send(c, MouseEvent.MOUSE_RELEASED, 0, x, y, 1, right, button);
        send(c, MouseEvent.MOUSE_CLICKED, 0, x, y, 1, false, button);
        if (right) return true;
        later(() -> {
            if (c instanceof Button) {
                c.dispatchEvent(new ActionEvent(c, ActionEvent.ACTION_PERFORMED, ((Button) c).getActionCommand(), System.currentTimeMillis(), 0));
                return;
            }
            Checkbox b = (Checkbox) c;
            boolean on = !b.getState();
            // One of a group is not left by pressing it.
            if (!on && b.getCheckboxGroup() != null) return;
            b.setState(on);
            c.dispatchEvent(new ItemEvent(b, ItemEvent.ITEM_STATE_CHANGED, b.getLabel(), on ? ItemEvent.SELECTED : ItemEvent.DESELECTED));
        });
        return true;
    }

    private static int held(int keys) {
        return ((keys & 1) != 0 ? InputEvent.SHIFT_DOWN_MASK : 0) | ((keys & 2) != 0 ? InputEvent.CTRL_DOWN_MASK : 0) | ((keys & 4) != 0 ? InputEvent.ALT_DOWN_MASK : 0);
    }

    private static void send(Component w, int what, int keys, int x, int y, int times, boolean menu, int button) {
        Toolkit.getDefaultToolkit().getSystemEventQueue().postEvent(new MouseEvent(w, what, System.currentTimeMillis(), keys, x, y, times, menu, button));
    }

    /** A key for who has the focus in the window of a control, although another program has that of Windows: `text` is what it writes, if it does. */
    private static Object key(Component c, int code, String text, int given) {
        Window w = c instanceof Window ? (Window) c : SwingUtilities.getWindowAncestor(c);
        int keys = held(given);
        // The numbers of Windows, but for these.
        int own = code == 0x0D ? KeyEvent.VK_ENTER : code == 0x2E ? KeyEvent.VK_DELETE : code == 0x2D ? KeyEvent.VK_INSERT : code;
        later(() -> {
            Component to = w == null ? c : w.getMostRecentFocusOwner();
            if (to == null) to = c;
            KeyboardFocusManager m = KeyboardFocusManager.getCurrentKeyboardFocusManager();
            char typed = text.isEmpty() ? KeyEvent.CHAR_UNDEFINED : text.charAt(0);
            long now = System.currentTimeMillis();
            if (own != 0) m.redispatchEvent(to, new KeyEvent(to, KeyEvent.KEY_PRESSED, now, keys, own, typed));
            if (typed != KeyEvent.CHAR_UNDEFINED) m.redispatchEvent(to, new KeyEvent(to, KeyEvent.KEY_TYPED, now, keys, KeyEvent.VK_UNDEFINED, typed));
            if (own != 0) m.redispatchEvent(to, new KeyEvent(to, KeyEvent.KEY_RELEASED, now, keys, own, typed));
        });
        return true;
    }

    // ---- What each kind of control has ----

    private static String string(Object o) { return o == null ? "" : o.toString(); }

    private static String text(Component c) {
        if (c instanceof JTextComponent) return string(((JTextComponent) c).getText());
        if (c instanceof TextComponent) return ((TextComponent) c).getText();
        if (c instanceof AbstractButton) return string(((AbstractButton) c).getText());
        if (c instanceof JLabel) return string(((JLabel) c).getText());
        if (c instanceof Label) return ((Label) c).getText();
        if (c instanceof Button) return ((Button) c).getLabel();
        if (c instanceof Checkbox) return ((Checkbox) c).getLabel();
        if (c instanceof JComboBox) {
            JComboBox<?> b = (JComboBox<?>) c;
            if (b.isEditable() && b.getEditor().getEditorComponent() instanceof JTextComponent) return ((JTextComponent) b.getEditor().getEditorComponent()).getText();
            return b.getSelectedIndex() < 0 ? string(b.getSelectedItem()) : (String) items(c).get(b.getSelectedIndex());
        }
        if (c instanceof JList || c instanceof Choice || c instanceof java.awt.List) { int i = chosen(c).intValue(); List<Object> all = items(c); return i >= 0 && i < all.size() ? (String) all.get(i) : ""; }
        if (c instanceof JSpinner) return string(((JSpinner) c).getValue());
        throw new Agent.Refused("the control has no text");
    }

    private static Object write(Component c, String text) {
        Component box = c instanceof JComboBox && ((JComboBox<?>) c).isEditable() ? ((JComboBox<?>) c).getEditor().getEditorComponent() : c instanceof JSpinner && ((JSpinner) c).getEditor() instanceof JSpinner.DefaultEditor ? ((JSpinner.DefaultEditor) ((JSpinner) c).getEditor()).getTextField() : c;
        if (box instanceof TextComponent) {
            if (!((TextComponent) box).isEditable()) throw new Agent.Refused("the control is read-only");
            ((TextComponent) box).setText(text);
            return true;
        }
        if (!(box instanceof JTextComponent)) throw new Agent.Refused("the control cannot be written in");
        JTextComponent t = (JTextComponent) box;
        if (!t.isEditable()) throw new Agent.Refused("the control is read-only");
        t.requestFocusInWindow();
        t.setText(text);
        t.setCaretPosition(t.getDocument().getLength());
        if (c instanceof JSpinner) try { ((JSpinner) c).commitEdit(); } catch (java.text.ParseException e) { throw new Agent.Refused("'" + text + "' is not a value of the control"); }
        return true;
    }

    private static Long state(Component c) {
        if (c instanceof Checkbox) return ((Checkbox) c).getState() ? 1L : 0L;
        if (c instanceof JToggleButton || c instanceof JCheckBoxMenuItem || c instanceof JRadioButtonMenuItem) return ((AbstractButton) c).isSelected() ? 1L : 0L;
        throw new Agent.Refused("the control cannot be checked");
    }

    @SuppressWarnings({ "unchecked", "rawtypes" })
    private static List<Object> items(Component c) {
        List<Object> out = new ArrayList<>();
        if (c instanceof JTabbedPane) for (int i = 0; i < ((JTabbedPane) c).getTabCount(); i++) out.add(string(((JTabbedPane) c).getTitleAt(i)));
        else if (c instanceof JTree) for (int i = 0; i < ((JTree) c).getRowCount(); i++) out.add(shown((JTree) c, ((JTree) c).getPathForRow(i).getLastPathComponent()));
        else if (c instanceof JList) {
            JList l = (JList) c;
            for (int i = 0; i < l.getModel().getSize(); i++) out.add(drawn(l.getCellRenderer(), l, l.getModel().getElementAt(i), i));
        } else if (c instanceof JComboBox) {
            JComboBox b = (JComboBox) c;
            JList l = new JList(b.getModel());
            for (int i = 0; i < b.getItemCount(); i++) out.add(drawn(b.getRenderer(), l, b.getItemAt(i), i));
        } else if (c instanceof Choice) for (int i = 0; i < ((Choice) c).getItemCount(); i++) out.add(((Choice) c).getItem(i));
        else if (c instanceof java.awt.List) out.addAll(Arrays.asList(((java.awt.List) c).getItems()));
        else throw new Agent.Refused("the control has no items");
        return out;
    }

    /** What is seen of an item: who draws it may write something else. */
    @SuppressWarnings({ "unchecked", "rawtypes" })
    private static String drawn(ListCellRenderer r, JList l, Object item, int i) {
        try {
            Component c = r == null ? null : r.getListCellRendererComponent(l, item, i, false, false);
            if (c instanceof JLabel && !string(((JLabel) c).getText()).trim().isEmpty()) return ((JLabel) c).getText();
        } catch (RuntimeException e) {
            // It only knows how to draw in its own list.
        }
        return string(item);
    }

    private static String shown(JTree t, Object node) { return string(t.convertValueToText(node, false, false, t.getModel().isLeaf(node), 0, false)); }

    private static Long chosen(Component c) {
        if (c instanceof JTabbedPane) return (long) ((JTabbedPane) c).getSelectedIndex();
        if (c instanceof JList) return (long) ((JList<?>) c).getSelectedIndex();
        if (c instanceof JComboBox) return (long) ((JComboBox<?>) c).getSelectedIndex();
        if (c instanceof JTree) return (long) ((JTree) c).getLeadSelectionRow();
        if (c instanceof JTable) return (long) ((JTable) c).getSelectedRow();
        if (c instanceof Choice) return (long) ((Choice) c).getSelectedIndex();
        if (c instanceof java.awt.List) return (long) ((java.awt.List) c).getSelectedIndex();
        throw new Agent.Refused("the control has no items");
    }

    private static Object item(Component c) {
        int i = chosen(c).intValue();
        if (i < 0) return null;
        if (c instanceof JTree) {
            JTree t = (JTree) c;
            StringBuilder path = new StringBuilder();
            Object[] all = t.getPathForRow(i).getPath();
            for (int k = t.isRootVisible() ? 0 : 1; k < all.length; k++) path.append('|').append(shown(t, all[k]));
            return path.toString();
        }
        List<Object> all = items(c);
        String text = i < all.size() ? (String) all.get(i) : "";
        return text.isEmpty() || text.matches("(?s).*@[0-9a-f]+") || Collections.frequency(all, text) > 1 ? (Object) (long) i : text;
    }

    private static Object select(Component c, int i) {
        c.requestFocusInWindow();
        // Later: what the program does with it may not end until a window is closed.
        later(() -> {
            if (c instanceof JTabbedPane) ((JTabbedPane) c).setSelectedIndex(i);
            else if (c instanceof JComboBox) ((JComboBox<?>) c).setSelectedIndex(i);
            else if (c instanceof JList) ((JList<?>) c).setSelectedIndex(i);
            else if (c instanceof JTree) ((JTree) c).setSelectionRow(i);
        });
        return true;
    }

    /** Where an item or a cell is in its control, once it is brought into view: left, top, width and height. */
    private static Object cell(Component c, int row, int column) {
        Rectangle r = null;
        if (c instanceof JList) { ((JList<?>) c).ensureIndexIsVisible(row); r = ((JList<?>) c).getCellBounds(row, row); }
        if (c instanceof JTree) { ((JTree) c).scrollRowToVisible(row); r = ((JTree) c).getRowBounds(row); }
        if (c instanceof JTable) {
            JTable t = (JTable) c;
            if (row < 0 || row >= t.getRowCount() || column >= t.getColumnCount()) throw new Agent.Refused("the table has no cell (" + row + ", " + column + ")");
            r = t.getCellRect(row, Math.max(column, 0), false);
            t.scrollRectToVisible(r);
        }
        if (r == null) return null;
        // Only the part that is seen can be clicked.
        if (c instanceof JComponent) { Rectangle seen = r.intersection(((JComponent) c).getVisibleRect()); if (!seen.isEmpty()) r = seen; }
        return Arrays.asList((double) r.x, (double) r.y, (double) r.width, (double) r.height);
    }

    private static Object row(Component c, List<?> path, Boolean open) {
        if (!(c instanceof JTree)) throw new Agent.Refused("the control is not a tree");
        JTree t = (JTree) c;
        TreeModel m = t.getModel();
        TreePath at = null;
        for (Object step : path) {
            List<TreePath> near = new ArrayList<>();
            if (at == null && t.isRootVisible()) near.add(new TreePath(m.getRoot()));
            else {
                TreePath from = at == null ? new TreePath(m.getRoot()) : at;
                t.expandPath(from);
                for (int i = 0; i < m.getChildCount(from.getLastPathComponent()); i++) near.add(from.pathByAddingChild(m.getChild(from.getLastPathComponent(), i)));
            }
            at = null;
            for (TreePath p : near) if (at == null && shown(t, p.getLastPathComponent()).equals(step)) at = p;
            if (at == null) throw new Agent.Refused("the item '" + step + "' is not in the tree");
        }
        if (open != null) { if (open) t.expandPath(at); else t.collapsePath(at); }
        return (long) t.getRowForPath(at);
    }

    private static List<?> table(Component c) {
        if (!(c instanceof JTable)) throw new Agent.Refused("the control is not a table");
        JTable t = (JTable) c;
        List<Object> header = new ArrayList<>(), rows = new ArrayList<>();
        for (int i = 0; i < t.getColumnCount(); i++) header.add(string(t.getColumnName(i)));
        for (int r = 0; r < t.getRowCount(); r++) {
            List<Object> row = new ArrayList<>();
            for (int i = 0; i < t.getColumnCount(); i++) row.add(string(t.getValueAt(r, i)));
            rows.add(row);
        }
        return Arrays.asList(header, rows);
    }

    // ---- The menus ----

    private static Object menu(Component c, boolean bar) {
        if (bar) {
            if (!(c instanceof JMenuBar)) throw new Agent.Refused("the control is not a menu bar");
            return Agent.number(c);
        }
        // The one that is open.
        for (MenuElement e : MenuSelectionManager.defaultManager().getSelectedPath()) if (e instanceof JPopupMenu && !(((JPopupMenu) e).getInvoker() instanceof JMenu)) return Agent.number(e);
        for (Component at = c; at instanceof JComponent; at = at.getParent()) {
            JPopupMenu own = ((JComponent) at).getComponentPopupMenu();
            if (own != null) return Agent.number(own);
            if (!((JComponent) at).getInheritsPopupMenu()) break;
        }
        return null;
    }

    /** For the recording: of whom is the menu of an entry that is seen, whether it is a bar, how it is reached and whether it unfolds more. */
    private static Object menuOf(Component c) {
        if (c instanceof JMenuBar) return Arrays.asList(Agent.number(c), true, "", true);
        if (!(c instanceof JMenuItem) && !(c instanceof JPopupMenu) && !(c instanceof JSeparator && c.getParent() instanceof JPopupMenu)) return null;
        String path = "";
        Component at = c;
        while (true) {
            if (at instanceof JMenuItem) {
                String own = caption(at);
                Container in = at.getParent();
                if (own.isEmpty() && in != null) own = "[" + entries(in).indexOf(at) + "]";
                path = path.isEmpty() ? own : own + "|" + path;
            }
            Component up = at instanceof JPopupMenu ? ((JPopupMenu) at).getInvoker() : at.getParent();
            if (at instanceof JMenuBar || up == null || at instanceof JPopupMenu && !(up instanceof JMenu)) break;
            at = up;
        }
        Component of = at instanceof JPopupMenu ? ((JPopupMenu) at).getInvoker() : at;
        // The list of a box is in one too.
        if (of instanceof JComboBox) return null;
        return Arrays.asList(of == null ? null : Agent.number(of), at instanceof JMenuBar, path, !(c instanceof JMenuItem) || c instanceof JMenu);
    }

    private static List<Component> entries(Component menu) {
        List<Component> out = new ArrayList<>();
        Component[] all = menu instanceof JMenu ? ((JMenu) menu).getMenuComponents() : menu instanceof JMenuBar || menu instanceof JPopupMenu ? ((Container) menu).getComponents() : new Component[0];
        for (Component c : all) if (c.isVisible() && (c instanceof JMenuItem || c instanceof JSeparator)) out.add(c);
        return out;
    }

    private static String caption(Component c) { return c instanceof JMenuItem ? string(((JMenuItem) c).getText()) : ""; }

    private static List<Object> menuItems(Component menu) {
        List<Object> out = new ArrayList<>();
        for (Component i : entries(menu)) {
            boolean radio = i instanceof JRadioButtonMenuItem, box = i instanceof JCheckBoxMenuItem;
            out.add(Arrays.asList(Agent.number(i), caption(i), i.isEnabled(), (radio || box) && ((JMenuItem) i).isSelected(), radio, i instanceof JSeparator, i instanceof JMenu));
        }
        return out;
    }

    private static Object menuClick(Component menu, List<?> path, Object state) throws Exception {
        Component at = menu;
        for (Object step : path) {
            // Some are filled when they unfold.
            if (at instanceof JMenu) Agent.hidden(at, "fireMenuSelected");
            List<Component> all = entries(at);
            String wanted = (String) step;
            Component found = null;
            if (wanted.matches("\\[\\d+\\]")) {
                int i = Integer.parseInt(wanted.substring(1, wanted.length() - 1));
                found = i < all.size() ? all.get(i) : null;
            }
            List<String> texts = new ArrayList<>();
            for (Component i : all) {
                if (found == null && i instanceof JMenuItem && caption(i).equals(wanted)) found = i;
                if (!caption(i).isEmpty()) texts.add(caption(i));
            }
            if (found == null) throw new Agent.Refused("the menu has no '" + wanted + "': it has '" + String.join("', '", texts) + "'");
            if (!found.isEnabled()) throw new Agent.Refused("the menu item '" + wanted + "' is disabled");
            at = found;
        }
        if (at instanceof JMenu) { Agent.hidden(at, "fireMenuSelected"); return true; }
        if (!(at instanceof JMenuItem)) throw new Agent.Refused("the menu item cannot be chosen");
        JMenuItem item = (JMenuItem) at;
        if (state != null) {
            if (!(item instanceof JCheckBoxMenuItem) && !(item instanceof JRadioButtonMenuItem)) throw new Agent.Refused("the menu item cannot be checked");
            if (state.equals(item.isSelected())) return true;
        }
        later(() -> {
            MenuSelectionManager.defaultManager().clearSelectedPath();
            item.doClick(0);
        });
        return true;
    }
}
