import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.*;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * The same as `Agent` does with JavaFX, for the programs with SWT. All its controls are windows of Windows, so the mouse and the keyboard are of the runner: here is
 * what only the program knows, that is which ones there are, their items and their menus. It is always used in the thread of its `Display`.
 *
 * SWT is of the program, and each version is another library: its classes are only named by reflection.
 */
class Swt {
    private static final String WIDGETS = "org.eclipse.swt.widgets.", CUSTOM = "org.eclipse.swt.custom.";
    /** Those of the class `SWT`: the styles, that mean one thing or another in each kind of control, and the events. */
    private static final int BAR = 2, READ_ONLY = 8, SEPARATOR = 2, TOGGLE = 2, RADIO = 16, CHECK = 32, CASCADE = 64, PASSWORD = 1 << 22, NO_RADIO_GROUP = 1 << 22;
    private static final int SELECTION = 13, EXPAND = 17, COLLAPSE = 18, SHOW = 22, HIDE = 23;

    /** The one of the windows that are seen. A program may have more, each one with its thread, but it is very rare. */
    private static Object display;
    /** Whether it has had a window that is seen: from then on it is this one until it is closed. */
    private static boolean sure;

    static boolean found() { return sure && started(); }

    static boolean started() {
        if (display != null && gone(display)) { display = null; sure = false; }
        return display != null;
    }

    private static boolean gone(Object o) { return Agent.truth(Agent.call(o, "isDisposed")); }

    /** What has been asked to each one and has no answer yet: one that does not attend is waited for only once, and nothing else is left in its queue. */
    private static final Map<Object, CompletableFuture<Boolean>> asked = new WeakHashMap<>();

    /** Looks for the display that has a window of its own that is seen. Asking SWT for the usual one would make it. */
    static boolean look(Class<?> type, long time) throws Exception {
        Method find = type.getMethod("findDisplay", Thread.class);
        for (Thread t : Thread.getAllStackTraces().keySet()) {
            Object d = find.invoke(null, t);
            if (d == null || gone(d)) continue;
            if (display == null) display = d;
            CompletableFuture<Boolean> before = asked.get(d), seen = before == null ? new CompletableFuture<>() : before;
            if (before == null) asked.put(d, seen);
            if (before == null) Agent.call(d, "asyncExec", (Runnable) () -> {
                boolean any = false;
                try {
                    for (Object s : shells(d)) any |= Agent.truth(Agent.call(s, "isVisible"));
                } finally {
                    seen.complete(any);
                }
            });
            try {
                boolean any = seen.get(before == null ? time : 0, TimeUnit.MILLISECONDS);
                asked.remove(d);
                if (!any) continue;
            } catch (TimeoutException e) {
                continue;
            }
            display = d;
            return sure = true;
        }
        return false;
    }

    static void later(Runnable r) throws InvocationTargetException {
        Object d = display;
        try {
            Agent.invoke(d, "asyncExec", Collections.singletonList(r), false);
        } catch (NoSuchMethodException e) {
            throw new Agent.Refused("this version of SWT is not known");
        }
    }

    /** Something that the program does with what it is told: it may not end until a window is closed, and what goes wrong in it is of the program. */
    private static void order(Runnable r) { Agent.call(display, "asyncExec", r); }

    static Object answer(List<?> q) throws Exception {
        String what = (String) q.get(0);
        if (what.equals("idle")) return true;
        if (what.equals("all")) return all(q.get(1) == null ? null : Agent.object(q.get(1)));
        if (what.equals("look")) return look();
        if (what.equals("focused")) return focused();
        Object o = Agent.object(q.get(1));
        if (!Agent.isA(o, WIDGETS + "Widget")) return Agent.common(what, o, q);
        if (gone(o)) {
            if (what.equals("exists")) return false;
            throw new Agent.Refused("the control is no longer there");
        }
        switch (what) {
            case "describe": return describe(o);
            case "kinds": return kinds(o, q);
            case "focus": Agent.call(o, "setFocus"); return true;
            case "text": return text(o);
            case "settext": return write(o, (String) q.get(2));
            case "value": return value(o);
            case "setvalue": return setValue(o, ((Number) q.get(2)).doubleValue());
            case "state": return state(o);
            case "items": return items(o);
            case "selected": return chosen(o);
            case "select": return select(o, number(q.get(2)));
            case "cell": return cell(o, number(q.get(2)), number(q.get(3)));
            case "row": return row(o, (List<?>) q.get(2), (Boolean) q.get(3));
            case "table": return table(o);
            case "chosen": return item(o);
            case "unfolded": return Agent.truth(Agent.call(o, "getListVisible"));
            case "menu": return menu(o, Agent.truth(q.get(2)));
            case "menuitems": return menuItems(o);
            case "menuclick": return menuClick(o, (List<?>) q.get(2), q.get(3));
            default: return Agent.common(what, o, q);
        }
    }

    private static int number(Object o) { return ((Number) o).intValue(); }
    private static boolean is(Object o, String... names) {
        for (String n : names) if (Agent.isA(o, WIDGETS + n) || Agent.isA(o, CUSTOM + n)) return true;
        return false;
    }
    private static boolean has(Object o, int style) { return (number(Agent.call(o, "getStyle")) & style) != 0; }
    private static Object[] list(Object o, String name) { return (Object[]) Agent.call(o, name); }
    private static String string(Object o, String name) { return Agent.string(Agent.call(o, name)); }

    /** Something that is not public, or that SWT gives without a method. */
    private static Object field(Object o, String name) {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            try {
                java.lang.reflect.Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.get(o);
            } catch (NoSuchFieldException e) {
                // In one of those that it extends.
            } catch (ReflectiveOperationException | RuntimeException e) {
                return null;
            }
        }
        return null;
    }

    private static int side(Object of, String name) { return number(field(of, name)); }

    // ---- The tree ----

    /** The windows of a display, without those that SWT puts inside of one of AWT, that are not windows by themselves. */
    private static List<Object> shells(Object d) {
        List<Object> out = new ArrayList<>();
        for (Object s : list(d, "getShells")) if (!inside(s)) out.add(s);
        return out;
    }

    private static boolean inside(Object shell) {
        try {
            Class<?> os = Class.forName("org.eclipse.swt.internal.win32.OS", true, shell.getClass().getClassLoader());
            // The style of its window; those of inside have WS_CHILD.
            for (Method m : os.getMethods()) if (m.getName().equals("GetWindowLong") && m.getParameterCount() == 2) return (number(m.invoke(null, field(shell, "handle"), -16)) & 0x40000000) != 0;
        } catch (ReflectiveOperationException | RuntimeException e) {
            // Another version: it is taken as any other.
        }
        return false;
    }

    /**
     * As that of JavaFX: here all that there is in a window is a control. The items of a list, of a table or of a menu are not: they have no window. The windows that
     * are hidden are there too. Neither the text nor the position are said, that are those of Windows: instead, the last things are which window it is and the one that has it.
     */
    private static List<Object> all(Object from) {
        List<Object> out = new ArrayList<>();
        if (from != null) put(from, -1, out); else for (Object s : shells(display)) put(s, -1, out);
        return out;
    }

    private static void put(Object c, int parent, List<Object> out) {
        int own = out.size();
        out.add(Arrays.asList(Agent.number(c), (long) parent, c.getClass().getName(), "", "", 0L, Agent.truth(Agent.call(c, "getVisible")), Agent.truth(Agent.call(c, "isVisible")), window(c), outer(c)));
        if (is(c, "Composite")) for (Object k : list(c, "getChildren")) put(k, own, out);
    }

    /** A tree with columns is inside of another window that SWT makes for it, with its header. The one that contains it, or itself. */
    private static long outer(Object c) {
        Object outer = is(c, "Tree") ? field(c, "hwndParent") : null;
        return outer == null || ((Number) outer).longValue() == 0 ? window(c) : ((Number) outer).longValue();
    }

    private static long window(Object c) { return ((Number) field(c, "handle")).longValue(); }

    private static List<Object> look() {
        List<Object> out = all(null);
        for (int i = 0; i < out.size(); i++) {
            List<Object> one = new ArrayList<>((List<?>) out.get(i));
            one.add(describe(Agent.object(one.get(0))));
            out.set(i, one);
        }
        return out;
    }

    private static Object focused() {
        Object c = Agent.call(display, "getFocusControl");
        // With another program in front, nobody may have it: the one that will have it when a window comes back.
        for (Object s : shells(display)) if (c == null && Agent.truth(Agent.call(s, "isVisible"))) c = field(s, "savedFocus");
        return c == null || gone(c) ? null : Agent.number(c);
    }

    /** Its classes and, because one of SWT is several controls, which one it is: `org.eclipse.swt.widgets.Button#CHECK`. */
    private static List<?> kinds(Object c, List<?> q) throws Exception {
        List<Object> out = new ArrayList<>((List<?>) Agent.common("kinds", c, q));
        if (is(c, "Button")) out.add(WIDGETS + "Button#" + (has(c, CHECK) ? "CHECK" : has(c, RADIO) ? "RADIO" : has(c, TOGGLE) ? "TOGGLE" : "PUSH"));
        if (is(c, "Text") && has(c, PASSWORD)) out.add(WIDGETS + "Text#PASSWORD");
        if (is(c, "Shell") && Agent.call(c, "getMenuBar") != null) out.add(WIDGETS + "Shell#BAR");
        return out;
    }

    /** SWT gives its measures without the scale of the screen: only the size goes, that is compared with that of its window. */
    private static List<?> describe(Object c) {
        if (!is(c, "Control")) throw new Agent.Refused("it is not a control");
        Object size = Agent.call(c, "getSize");
        boolean focus = is(c, "Shell") ? Agent.call(display, "getActiveShell") == c : Agent.truth(Agent.call(c, "isFocusControl"));
        return Arrays.asList(window(c), 0.0, 0.0, (double) side(size, "x"), (double) side(size, "y"), 0.0, 0.0, Agent.truth(Agent.call(c, "isVisible")), Agent.truth(Agent.call(c, "isEnabled")), focus, true);
    }

    // ---- What each kind of control has ----

    private static String text(Object c) {
        if (is(c, "List", "Table", "Tree")) {
            int i = chosen(c).intValue();
            List<Object> all = items(c);
            return i >= 0 && i < all.size() ? (String) all.get(i) : "";
        }
        if (!is(c, "Text", "StyledText", "Combo", "CCombo", "Spinner", "Button", "Label", "CLabel", "Group", "Link", "Shell")) throw new Agent.Refused("the control has no text");
        return string(c, "getText");
    }

    private static Object write(Object c, String text) {
        if (!is(c, "Text", "StyledText", "Combo", "CCombo", "Spinner")) throw new Agent.Refused("the control cannot be written in");
        if (is(c, "Spinner")) {
            try {
                return setValue(c, Double.parseDouble(text.trim().replace(',', '.')));
            } catch (NumberFormatException e) {
                throw new Agent.Refused("'" + text + "' is not a value of the control");
            }
        }
        if (is(c, "Combo") ? has(c, READ_ONLY) : !Agent.truth(Agent.call(c, "getEditable"))) throw new Agent.Refused("the control is read-only");
        Agent.call(c, "setFocus");
        Agent.call(c, "setText", text);
        if (is(c, "Text", "StyledText")) Agent.call(c, "setSelection", string(c, "getText").length());
        return true;
    }

    private static int decimals(Object c) { return is(c, "Spinner") ? (int) Math.pow(10, number(Agent.call(c, "getDigits"))) : 1; }

    /** That of a counter, a slider or a bar. A counter keeps its decimals as a whole number. */
    private static Object value(Object c) {
        if (!is(c, "Spinner", "Scale", "Slider", "ProgressBar")) throw new Agent.Refused("the control has no value");
        int whole = number(Agent.call(c, "getSelection")), by = decimals(c);
        return by == 1 ? (Object) (long) whole : (Object) ((double) whole / by);
    }

    private static Object setValue(Object c, double value) {
        value(c);
        if (is(c, "ProgressBar")) throw new Agent.Refused("a progress bar is only moved by its program");
        double exact = value * decimals(c);
        int wanted = (int) Math.round(exact);
        if (Math.abs(exact - wanted) > 1e-6) throw new Agent.Refused("the control does not have so many decimals: " + value);
        if (wanted < number(Agent.call(c, "getMinimum")) || wanted > number(Agent.call(c, "getMaximum"))) throw new Agent.Refused("the value is out of the limits of the control");
        if (wanted == number(Agent.call(c, "getSelection"))) return true;
        order(() -> {
            Agent.call(c, "setSelection", wanted);
            tell(c, SELECTION, null);
        });
        return true;
    }

    private static Long state(Object c) {
        if (!is(c, "Button") || !has(c, CHECK | RADIO | TOGGLE)) throw new Agent.Refused("the control cannot be checked");
        if (has(c, CHECK) && Agent.truth(Agent.call(c, "getGrayed"))) return 2L;
        return Agent.truth(Agent.call(c, "getSelection")) ? 1L : 0L;
    }

    /** Those of a tree that are unfolded, from the first one. */
    private static List<Object> rows(Object tree) {
        List<Object> out = new ArrayList<>();
        for (Object i : list(tree, "getItems")) rows(i, out);
        return out;
    }

    private static void rows(Object item, List<Object> out) {
        out.add(item);
        if (Agent.truth(Agent.call(item, "getExpanded"))) for (Object i : list(item, "getItems")) rows(i, out);
    }

    /** What has an item with a text of its own. */
    private static List<Object> parts(Object c) {
        if (is(c, "Tree")) return rows(c);
        if (is(c, "Table", "TabFolder", "CTabFolder", "ToolBar")) return Arrays.asList(list(c, "getItems"));
        throw new Agent.Refused("the control has no items");
    }

    private static List<Object> items(Object c) {
        if (is(c, "List", "Combo", "CCombo")) return new ArrayList<>(Arrays.asList(list(c, "getItems")));
        List<Object> out = new ArrayList<>();
        for (Object i : parts(c)) {
            String text = string(i, "getText");
            // A button of a bar may only have a picture.
            out.add(text.isEmpty() && is(i, "ToolItem") ? string(i, "getToolTipText") : is(i, "ToolItem", "TabItem", "CTabItem") ? plain(text) : text);
        }
        return out;
    }

    private static Long chosen(Object c) {
        if (is(c, "Tree")) {
            Object[] all = list(c, "getSelection");
            return all.length == 0 ? -1L : (long) rows(c).indexOf(all[0]);
        }
        if (!is(c, "List", "Combo", "CCombo", "Table", "TabFolder", "CTabFolder")) throw new Agent.Refused("the control has no items");
        return (long) number(Agent.call(c, "getSelectionIndex"));
    }

    private static Object item(Object c) {
        if (is(c, "Tree")) {
            Object[] all = list(c, "getSelection");
            if (all.length == 0) return null;
            StringBuilder path = new StringBuilder();
            for (Object at = all[0]; at != null; at = Agent.call(at, "getParentItem")) path.insert(0, "|" + string(at, "getText"));
            return path.toString();
        }
        int i = chosen(c).intValue();
        if (i < 0) return null;
        List<Object> all = items(c);
        String text = (String) all.get(i);
        return text.isEmpty() || Collections.frequency(all, text) > 1 ? (Object) (long) i : text;
    }

    /** Tells the program that something has happened in a control, as SWT does. What is changed by a method is only known by who changes it. */
    private static void tell(Object widget, int what, Object item) {
        try {
            Class<?> type = Class.forName(WIDGETS + "Event", true, display.getClass().getClassLoader());
            Object event = type.getConstructor().newInstance();
            if (item != null) type.getField("item").set(event, item);
            Agent.invoke(widget, "notifyListeners", Arrays.asList(what, event), false);
        } catch (InvocationTargetException e) {
            // Of the program: it goes where the others of it.
            if (e.getCause() instanceof RuntimeException) throw (RuntimeException) e.getCause();
            if (e.getCause() instanceof Error) throw (Error) e.getCause();
            throw new Agent.Refused(e.getCause().toString());
        } catch (ReflectiveOperationException e) {
            throw new Agent.Refused("this version of SWT is not known");
        }
    }

    private static Object select(Object c, int i) {
        boolean tabs = is(c, "TabFolder", "CTabFolder");
        if (!tabs && !is(c, "Combo", "CCombo")) throw new Agent.Refused("the control has no items");
        Agent.call(c, "setFocus");
        if (tabs && chosen(c) == i) return true;
        order(() -> {
            if (gone(c)) return;
            Agent.call(c, tabs ? "setSelection" : "select", i);
            tell(c, SELECTION, tabs ? list(c, "getItems")[i] : null);
        });
        return true;
    }

    /** Where an item or a cell is in its control, once it is brought into view: left, top, width and height, without the border. */
    private static Object cell(Object c, int row, int column) {
        Object area = Agent.call(c, "getClientArea");
        int width = side(area, "width"), height = side(area, "height");
        if (is(c, "List")) {
            int high = number(Agent.call(c, "getItemHeight")), top = number(Agent.call(c, "getTopIndex"));
            if (row < top || (row - top + 1) * high > height) {
                Agent.call(c, "setTopIndex", row);
                top = number(Agent.call(c, "getTopIndex"));
            }
            return Arrays.asList(0.0, (double) (row - top) * high, (double) width, (double) high);
        }
        List<Object> all = parts(c);
        if (row < 0 || row >= all.size() || is(c, "Table") && column >= Math.max(1, number(Agent.call(c, "getColumnCount")))) throw new Agent.Refused("the table has no cell (" + row + ", " + column + ")");
        Object item = all.get(row), at;
        if (is(c, "ToolBar")) {
            if (!Agent.truth(Agent.call(item, "isEnabled"))) throw new Agent.Refused("the item '" + items(c).get(row) + "' is disabled");
        } else {
            Agent.call(c, "showItem", item);
        }
        if (is(c, "Table")) {
            if (column >= 0 && number(Agent.call(c, "getColumnCount")) > 0) Agent.call(c, "showColumn", Agent.call(c, "getColumn", column));
            at = Agent.call(item, "getBounds", Math.max(column, 0));
        } else {
            at = Agent.call(item, "getBounds");
        }
        // Only the part that is seen can be clicked.
        int left = Math.max(side(at, "x"), 0), top = Math.max(side(at, "y"), 0), right = Math.min(side(at, "x") + side(at, "width"), width), bottom = Math.min(side(at, "y") + side(at, "height"), height);
        if (right <= left || bottom <= top) return null;
        return Arrays.asList((double) left, (double) top, (double) right - left, (double) bottom - top);
    }

    private static Object row(Object tree, List<?> path, Boolean open) {
        if (!is(tree, "Tree")) throw new Agent.Refused("the control is not a tree");
        Object at = null;
        for (Object step : path) {
            if (at != null) unfold(tree, at, true);
            Object found = null;
            for (Object i : list(at == null ? tree : at, "getItems")) if (found == null && string(i, "getText").equals(step)) found = i;
            if (found == null) throw new Agent.Refused("the item '" + step + "' is not in the tree");
            at = found;
        }
        if (at == null) throw new Agent.Refused("the item is missing");
        if (open != null) unfold(tree, at, open);
        return (long) rows(tree).indexOf(at);
    }

    /** The program is told before, as when somebody does it: many fill an item then. */
    private static void unfold(Object tree, Object item, boolean open) {
        if (Agent.truth(Agent.call(item, "getExpanded")) == open || number(Agent.call(item, "getItemCount")) == 0) return;
        tell(tree, open ? EXPAND : COLLAPSE, item);
        if (!gone(item)) Agent.call(item, "setExpanded", open);
    }

    private static List<?> table(Object c) {
        if (!is(c, "Table")) throw new Agent.Refused("the control is not a table");
        List<Object> header = new ArrayList<>(), rows = new ArrayList<>();
        for (Object k : list(c, "getColumns")) header.add(string(k, "getText"));
        // Without columns it is a list with only one.
        if (header.isEmpty()) header.add("");
        for (Object i : list(c, "getItems")) {
            List<Object> row = new ArrayList<>();
            for (int k = 0; k < header.size(); k++) row.add(Agent.string(Agent.call(i, "getText", k)));
            rows.add(row);
        }
        return Arrays.asList(header, rows);
    }

    // ---- The menus ----

    private static Object menu(Object c, boolean bar) {
        if (bar) {
            Object own = is(c, "Shell") ? Agent.call(c, "getMenuBar") : null;
            return own == null ? null : Agent.number(own);
        }
        // The one that is open.
        for (Object s : shells(display)) {
            Object root = root(field(s, "activeMenu"));
            if (root != null && !has(root, BAR)) return Agent.number(root);
        }
        // Windows asks what contains a control when it has none.
        for (Object at = c; at != null; at = is(at, "Shell") ? null : Agent.call(at, "getParent")) {
            Object own = Agent.call(at, "getMenu");
            if (own != null) return Agent.number(own);
        }
        return null;
    }

    private static Object root(Object menu) {
        if (menu == null || gone(menu)) return null;
        for (Object up = Agent.call(menu, "getParentMenu"); up != null; up = Agent.call(menu, "getParentMenu")) menu = up;
        return menu;
    }

    /** `Open` of `&Open\tCtrl+O`, as Windows shows it. */
    private static String plain(String text) {
        int end = text.indexOf('\t');
        return (end < 0 ? text : text.substring(0, end)).replaceAll("&(.)", "$1");
    }

    /** What an entry unfolds, or a menu itself. */
    private static Object unfolds(Object o) { return is(o, "Menu") ? o : has(o, CASCADE) ? Agent.call(o, "getMenu") : null; }

    private static List<Object> entries(Object o) {
        Object menu = unfolds(o);
        return menu == null ? Collections.emptyList() : Arrays.asList(list(menu, "getItems"));
    }

    private static List<Object> menuItems(Object menu) {
        List<Object> out = new ArrayList<>();
        for (Object i : entries(menu)) {
            boolean radio = has(i, RADIO), box = has(i, CHECK);
            out.add(Arrays.asList(Agent.number(i), plain(string(i, "getText")), Agent.truth(Agent.call(i, "isEnabled")), (radio || box) && Agent.truth(Agent.call(i, "getSelection")), radio, has(i, SEPARATOR), has(i, CASCADE)));
        }
        return out;
    }

    private static Object menuClick(Object menu, List<?> path, Object state) {
        Object at = menu;
        List<Object> open = new ArrayList<>();
        for (Object step : path) {
            // Some are filled when they unfold.
            Object own = unfolds(at);
            if (own != null) { tell(own, SHOW, null); open.add(own); }
            List<Object> all = entries(at);
            String wanted = (String) step;
            Object found = null;
            if (wanted.matches("\\[\\d+\\]")) {
                int i = Integer.parseInt(wanted.substring(1, wanted.length() - 1));
                found = i < all.size() ? all.get(i) : null;
            }
            List<String> texts = new ArrayList<>();
            for (Object i : all) {
                String text = string(i, "getText");
                if (found == null && !has(i, SEPARATOR) && (plain(text).equals(wanted) || text.equals(wanted))) found = i;
                if (!text.isEmpty()) texts.add(plain(text));
            }
            if (found == null) throw refused(open, "the menu has no '" + wanted + "': it has '" + String.join("', '", texts) + "'");
            if (!Agent.truth(Agent.call(found, "isEnabled"))) throw refused(open, "the menu item '" + wanted + "' is disabled");
            at = found;
        }
        Object item = at;
        if (!is(item, "MenuItem") || has(item, SEPARATOR)) throw refused(open, "the menu item cannot be chosen");
        // One with more inside only unfolds.
        if (has(item, CASCADE)) { fold(open); return true; }
        if (state != null) {
            if (!has(item, CHECK | RADIO)) throw refused(open, "the menu item cannot be checked");
            if (state.equals(Agent.call(item, "getSelection"))) { fold(open); return true; }
        }
        // The one that is open closes before, as Windows does: what comes then may be another window.
        if (Agent.truth(Agent.call(menu, "isVisible")) && !has(menu, BAR)) Agent.call(menu, "setVisible", false);
        order(() -> {
            fold(open);
            order(() -> press(item));
        });
        return true;
    }

    private static Agent.Refused refused(List<Object> open, String why) {
        fold(open);
        return new Agent.Refused(why);
    }

    private static void fold(List<Object> open) {
        for (int i = open.size() - 1; i >= 0; i--) if (!gone(open.get(i))) tell(open.get(i), HIDE, null);
    }

    /** What SWT does when Windows says that an entry has been chosen. */
    private static void press(Object item) {
        if (gone(item)) return;
        boolean on = has(item, CHECK | RADIO) && Agent.truth(Agent.call(item, "getSelection"));
        if (has(item, CHECK)) Agent.call(item, "setSelection", !on);
        if (has(item, RADIO)) {
            Object in = Agent.call(item, "getParent");
            if (has(in, NO_RADIO_GROUP)) {
                Agent.call(item, "setSelection", !on);
            } else {
                // The others of its group, that ends where one of another kind is. They are told too, those that were chosen.
                List<Object> all = entries(in);
                int own = all.indexOf(item);
                for (int by : new int[] { -1, 1 }) for (int i = own + by; i >= 0 && i < all.size() && has(all.get(i), RADIO); i += by) {
                    if (!Agent.truth(Agent.call(all.get(i), "getSelection"))) continue;
                    Agent.call(all.get(i), "setSelection", false);
                    tell(all.get(i), SELECTION, null);
                }
                Agent.call(item, "setSelection", true);
            }
        }
        tell(item, SELECTION, null);
    }
}
