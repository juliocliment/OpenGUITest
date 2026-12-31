import java.io.RandomAccessFile;
import java.lang.instrument.Instrumentation;
import java.lang.ref.WeakReference;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * What the runner loads inside of a program with JavaFX, to see its controls and use them. It connects to the pipe that it is given, answers what
 * comes through it with the encoding of `runner/src/agent.rs`, and ends when the runner leaves. Those of Swing and AWT are in `Swing`, and those of SWT in `Swt`.
 *
 * It is compiled for Java 8 and only names the classes of JavaFX and SWT by reflection: they are not in Java itself, but for JavaFX until Java 10.
 */
public class Agent {
    /** How long the thread of JavaFX may take to attend a question. After it, the runner is told that the program is busy, and it asks again. */
    private static final long BUSY = 1000;

    private static Instrumentation instrumentation;
    private static Class<?> platform, window;

    public static void agentmain(String pipe, Instrumentation i) {
        instrumentation = i;
        Thread t = new Thread(() -> serve(pipe), "openguitest");
        t.setDaemon(true);
        t.start();
    }

    private static void serve(String pipe) {
        try (RandomAccessFile file = new RandomAccessFile(pipe, "rw")) {
            byte[] head = new byte[4];
            while (true) {
                file.readFully(head);
                byte[] body = new byte[ByteBuffer.wrap(head).order(ByteOrder.LITTLE_ENDIAN).getInt()];
                file.readFully(body);
                Writer out = new Writer();
                Object answer;
                try {
                    answer = attend((List<?>) read(ByteBuffer.wrap(body).order(ByteOrder.LITTLE_ENDIAN)));
                } catch (Throwable e) {
                    answer = Arrays.asList("error", said(e));
                }
                out.value(answer);
                file.write(out.framed());
            }
        } catch (java.io.IOException e) {
            // The runner has ended.
        }
    }

    private static String said(Throwable e) {
        while (e instanceof InvocationTargetException && e.getCause() != null) e = e.getCause();
        return e instanceof Refused ? e.getMessage() : e.getClass().getName() + (e.getMessage() == null ? "" : ": " + e.getMessage());
    }

    /** Something that cannot be done, said for whoever reads the log. */
    static class Refused extends RuntimeException {
        Refused(String why) { super(why); }
    }

    // ---- In the thread of JavaFX ----

    private static List<?> attend(List<?> request) throws Exception {
        // Only when it is asked: looking for it goes through all that the program has loaded, and may have to wait for it.
        boolean wanted = "made".equals(request.get(0));
        if (wanted || made == null) made = made();
        // Never busy: that is what the agents that do not know the question say.
        if (wanted) return Arrays.asList("ok", made == null ? "" : made);
        if (made == null) return Arrays.asList("busy", "the application is loading");
        if ("ended".equals(request.get(0))) return ended((Long) request.get(1));
        // begin, another question: it is done without waiting for its end, that `ended` tells.
        boolean apart = "begin".equals(request.get(0));
        List<?> told = apart ? (List<?>) request.get(1) : request;
        // awt, another question: in a program with SWT, for its windows of Swing and AWT. What is asked of one of their controls goes to them without saying it.
        boolean aside = "awt".equals(told.get(0));
        List<?> asked = aside ? (List<?>) told.get(1) : told;
        boolean swing = aside || made.equals("Swing") || made.equals(BOTH) && asked.size() > 1 && asked.get(1) instanceof Handle && isA(held((Handle) asked.get(1)), "java.awt.Component");
        boolean swt = !swing && made.startsWith("SWT");
        // 0: waiting for its turn; 1: being done; 2: given up.
        AtomicInteger state = new AtomicInteger();
        CompletableFuture<Object> done = new CompletableFuture<>();
        Runnable work = () -> {
            if (!state.compareAndSet(0, 1)) return;
            try {
                done.complete(swt ? Swt.answer(asked) : swing ? Swing.answer(asked) : answer(asked));
            } catch (Throwable e) {
                done.completeExceptionally(e);
            }
        };
        try {
            if (swt) Swt.later(work); else if (swing) Swing.later(work); else platform.getMethod("runLater", Runnable.class).invoke(null, work);
        } catch (InvocationTargetException e) {
            return Arrays.asList("busy", swt ? "the windows of SWT are closed" : "JavaFX has not started");
        }
        if (apart) {
            // Until it has begun, the program still looks as if it had nothing to do.
            for (long end = System.nanoTime() + BUSY * 1000000; state.get() == 0 && System.nanoTime() < end; ) Thread.sleep(5);
            if (state.compareAndSet(0, 2)) return Arrays.asList("busy", "the application does not attend");
            begun.put(++calls, done);
            return Arrays.asList("ok", calls);
        }
        try {
            return Arrays.asList("ok", done.get(BUSY, TimeUnit.MILLISECONDS));
        } catch (TimeoutException e) {
            if (state.compareAndSet(0, 2)) return Arrays.asList("busy", "the application does not attend");
            // It has begun: doing it twice would be another thing.
            return Arrays.asList("ok", done.get());
        } catch (ExecutionException e) {
            return Arrays.asList("error", said(e.getCause()));
        }
    }

    /** What was begun and has not been collected. Only the thread that attends uses it. */
    private static final Map<Long, CompletableFuture<Object>> begun = new HashMap<>();
    private static long calls;

    /** Whether it has ended and, then only once, its value and what went wrong. */
    private static List<?> ended(long which) throws InterruptedException {
        CompletableFuture<Object> done = begun.get(which);
        if (!done.isDone()) return Arrays.asList("ok", Arrays.asList(false));
        begun.remove(which);
        try {
            return Arrays.asList("ok", Arrays.asList(true, done.get(), ""));
        } catch (ExecutionException e) {
            return Arrays.asList("ok", Arrays.asList(true, null, said(e.getCause())));
        }
    }

    /** What it said the last time. */
    private static String made;
    private static final String BOTH = "SWT+Swing";

    /**
     * What its windows are made with, or null when it has none yet. It is looked for among what the program has loaded: asking for a class by its name would
     * start what it does not use. A program may have several: JavaFX goes first and, of the other two, SWT when it has a window of its own that is seen, because
     * one of Swing may only use it to show a web page inside. With SWT, those of Swing and AWT are seen too.
     */
    private static String made() throws Exception {
        if (window != null) return "JavaFX";
        boolean found = Swt.found();
        if (found && BOTH.equals(made)) return made;
        Class<?> display = null;
        boolean swing = false;
        for (Class<?> c : instrumentation.getAllLoadedClasses()) {
            switch (c.getName()) {
                case "javafx.application.Platform": platform = c; break;
                case "javafx.stage.Window": window = c; break;
                case "org.eclipse.swt.widgets.Display": display = c; break;
                case "java.awt.Window": swing = true; break;
                default:
            }
        }
        if (opened()) return "JavaFX";
        if (found || display != null && Swt.look(display, BUSY) || display != null && !swing && Swt.started()) return swing ? BOTH : "SWT";
        return swing ? "Swing" : null;
    }

    private static boolean opened() throws Exception {
        if (platform == null || window == null) {
            window = null;
            return false;
        }
        open(window, "com.sun.javafx.scene", "com.sun.javafx.stage", "com.sun.javafx.tk", "com.sun.javafx.tk.quantum", "com.sun.glass.ui");
        return true;
    }

    /** From Java 9, what says the window of Windows of each control is closed to others: these packages of the module of a class are opened to this one. */
    static void open(Class<?> of, String... names) throws Exception {
        try {
            Class<?> type = Class.forName("java.lang.Module");
            Object theirs = Class.class.getMethod("getModule").invoke(of), own = Class.class.getMethod("getModule").invoke(Agent.class);
            if ((Boolean) type.getMethod("isNamed").invoke(theirs)) {
                Map<String, Set<?>> open = new HashMap<>();
                Set<?> packages = (Set<?>) type.getMethod("getPackages").invoke(theirs);
                for (String p : names)
                    if (packages.contains(p)) open.put(p, Collections.singleton(own));
                Instrumentation.class.getMethod("redefineModule", type, Set.class, Map.class, Map.class, Set.class, Map.class)
                    .invoke(instrumentation, theirs, Collections.emptySet(), open, open, Collections.emptySet(), Collections.emptyMap());
            }
        } catch (ClassNotFoundException e) {
            // Java 8.
        }
    }

    private static Object answer(List<?> q) throws Exception {
        String what = (String) q.get(0);
        if (what.equals("idle")) return true;
        if (what.equals("all")) return all(q.get(1) == null ? null : object(q.get(1)));
        if (what.equals("look")) return look();
        if (what.equals("focused")) return focused();
        if (what.equals("menuat")) return menuAt((Long) q.get(1), real(q.get(2)), real(q.get(3)));
        Object o = object(q.get(1));
        switch (what) {
            case "describe": return describe(o);
            case "exists": return isA(o, "javafx.scene.Node") || isA(o, "javafx.scene.Scene") || isA(o, "javafx.stage.Window") ? there(o) : true;
            case "focus": call(o, "requestFocus"); return true;
            case "text": return text(o);
            case "mouse": return mouse(o, q);
            case "settext": return write(o, (String) q.get(2));
            case "state": return state(o);
            case "items": return items(o);
            case "selected": return chosen(o);
            case "select": return select(o, ((Number) q.get(2)).intValue());
            case "cell": return cell(o, ((Number) q.get(2)).intValue(), ((Number) q.get(3)).intValue());
            case "row": return row(o, (List<?>) q.get(2), (Boolean) q.get(3));
            case "table": return table(o);
            case "chosen": return item(o);
            case "menu": return menu(o, truth(q.get(2)));
            case "menuitems": return menuItems(o);
            case "menuclick": return menuClick(o, (List<?>) q.get(2), q.get(3));
            case "cellchosen": return cellChosen(o);
            case "unfolded": return truth(call(o, "isShowing"));
            default: return common(what, o, q);
        }
    }

    /** What is asked in the same way to any object. */
    static Object common(String what, Object o, List<?> q) throws Exception {
        switch (what) {
            case "kinds": {
                List<Object> names = new ArrayList<>();
                for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) names.add(c.getName());
                return names;
            }
            case "get": return result(member(o, (String) q.get(2), (List<?>) q.get(3)));
            case "set": return change(o, (String) q.get(2), q.get(3));
            case "members": return members(o);
            case "read": return result(property(o, (String) q.get(2)));
            case "exists": return true;
            default: throw new Refused("unknown order '" + what + "'");
        }
    }

    // ---- The objects, by their number ----

    /** A control: its number stays while it lives, and it is not kept alive. */
    private static final Map<Object, Handle> numbers = new WeakHashMap<>();
    private static final Map<Integer, WeakReference<Object>> live = new HashMap<>();
    /** Anything else that a member gives, as a list or a colour: nobody else may hold it. Only the last ones. */
    private static final Map<Integer, Object> held = new LinkedHashMap<Integer, Object>() {
        @Override protected boolean removeEldestEntry(Map.Entry<Integer, Object> e) { return size() > 5000; }
    };
    /** From here on: those below are of the controls that the runner sees from outside, as the dialogs of Windows. */
    private static int last = 0x10000;

    // Those of a program with SWT and AWT come from the threads of both.
    static synchronized Handle number(Object o) {
        boolean lasting = isA(o, "java.awt.Component") || isA(o, "javafx.scene.Node") || isA(o, "javafx.scene.Scene") || isA(o, "javafx.stage.Window") || isA(o, "org.eclipse.swt.widgets.Widget");
        Handle h = lasting ? numbers.get(o) : null;
        if (h == null) {
            h = new Handle(++last);
            if (lasting) {
                numbers.put(o, h);
                live.put(h.number, new WeakReference<>(o));
                if (last % 1000 == 0) live.values().removeIf(r -> r.get() == null);
            } else {
                held.put(h.number, o);
            }
        }
        return h;
    }

    private static synchronized Object held(Handle given) {
        WeakReference<Object> r = live.get(given.number);
        return r != null ? r.get() : held.get(given.number);
    }

    static Object object(Object given) {
        Object o = held((Handle) given);
        if (o == null) throw new Refused("the control is no longer there");
        return o;
    }

    static final class Handle {
        final int number;
        Handle(int number) { this.number = number; }
    }

    static boolean isA(Object o, String type) {
        if (o == null) return false;
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) if (c.getName().equals(type)) return true;
        return false;
    }

    private static boolean isControl(Object o, String name) { return isA(o, "javafx.scene.control." + name); }

    // ---- The tree, as TestComplete shows it ----

    /**
     * The windows with their scenes and, inside, only the controls: a container or a drawing is not there, and what it has inside goes up to the control
     * that contains it. Each one: number, position in this list of the one that contains it (-1 when it is a window), class, id, text, how many of its
     * class come before it in the same place, whether it is visible, and whether all that contains it is too.
     */
    private static List<Object> all(Object from) throws Exception {
        List<Object> out = new ArrayList<>();
        Map<String, Integer> count = new HashMap<>();
        if (from != null) {
            // The one that is asked for goes first, without saying where it is.
            put(from, -1, shown(from), new HashMap<>(), out);
            return out;
        }
        for (Object w : windows()) if (truth(call(w, "isShowing"))) put(w, -1, true, count, out);
        return out;
    }

    /** All of it, each one with what `describe` says of it. */
    private static List<Object> look() throws Exception {
        List<Object> out = all(null);
        for (int i = 0; i < out.size(); i++) {
            List<Object> one = new ArrayList<>((List<?>) out.get(i));
            one.add(describe(object(one.get(0))));
            out.set(i, one);
        }
        return out;
    }

    /** The control that has the keyboard, in the window that has it. */
    private static Object focused() throws Exception {
        for (Object w : windows()) {
            Object scene = truth(call(w, "isShowing")) && truth(call(w, "isFocused")) ? call(w, "getScene") : null;
            Object at = scene == null ? null : call(scene, "getFocusOwner");
            while (at != null && !isControl(at, "Control")) at = call(at, "getParent");
            if (at != null) return number(at);
        }
        return null;
    }

    private static void put(Object o, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception {
        String type = o.getClass().getName();
        int index = count.merge(type, 1, Integer::sum) - 1, own = out.size();
        boolean node = isA(o, "javafx.scene.Node"), visible = node ? truth(call(o, "isVisible")) : true;
        out.add(Arrays.asList(number(o), (long) parent, type, node ? string(call(o, "getId")) : "", caption(o), (long) index, visible, shown && visible));
        Map<String, Integer> inside = new HashMap<>();
        if (node) {
            below(o, own, shown && visible, inside, out);
            return;
        }
        Object next = call(o, isA(o, "javafx.scene.Scene") ? "getRoot" : "getScene");
        if (next == null) return;
        if (isA(next, "javafx.scene.Scene")) put(next, own, shown, inside, out);
        else through(next, own, shown, inside, out);
    }

    private static void below(Object o, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception {
        if (isA(o, "javafx.scene.SubScene")) through(call(o, "getRoot"), parent, shown, count, out);
        if (!isA(o, "javafx.scene.Parent")) return;
        for (Object k : (Iterable<?>) call(o, "getChildrenUnmodifiable")) through(k, parent, shown, count, out);
    }

    private static void through(Object n, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception {
        if (n == null) return;
        if (isControl(n, "Control")) put(n, parent, shown, count, out);
        else below(n, parent, shown && truth(call(n, "isVisible")), count, out);
    }

    private static String caption(Object o) {
        return isA(o, "javafx.stage.Stage") ? string(call(o, "getTitle")) : isControl(o, "Labeled") ? string(call(o, "getText")) : "";
    }

    /** Public from Java 9; in Java 8, with another name. */
    private static List<Object> windows() throws Exception {
        List<Object> all = new ArrayList<>();
        Object found;
        try {
            found = window.getMethod("getWindows").invoke(null);
        } catch (NoSuchMethodException e) {
            found = window.getMethod("impl_getWindows").invoke(null);
        }
        Iterator<?> it = found instanceof Iterator ? (Iterator<?>) found : ((Iterable<?>) found).iterator();
        while (it.hasNext()) all.add(it.next());
        return all;
    }

    /** Whether it is in a window that is open, although it may not be seen. */
    private static boolean there(Object o) {
        if (isA(o, "javafx.stage.Window")) return truth(call(o, "isShowing"));
        Object in = call(o, isA(o, "javafx.scene.Scene") ? "getWindow" : "getScene");
        return in != null && there(in);
    }

    /** Whether it and all that contains it are visible, in a window that is open. */
    private static boolean shown(Object o) {
        if (isA(o, "javafx.stage.Window")) return truth(call(o, "isShowing"));
        if (isA(o, "javafx.scene.Scene")) { Object w = call(o, "getWindow"); return w != null && shown(w); }
        for (Object at = o; at != null; at = call(at, "getParent")) if (!truth(call(at, "isVisible"))) return false;
        Object scene = call(o, "getScene");
        return scene != null && shown(scene);
    }

    /**
     * The window of Windows; where it is in its scene and the size of the scene, in the units of JavaFX; whether it is seen, enabled and with the focus;
     * and whether it is itself a window.
     */
    private static List<?> describe(Object o) throws Exception {
        boolean stage = isA(o, "javafx.stage.Window"), scene = isA(o, "javafx.scene.Scene");
        Object in = stage ? call(o, "getScene") : scene ? o : call(o, "getScene");
        Object w = stage ? o : in == null ? null : call(in, "getWindow");
        if (w == null) throw new Refused("the control is no longer there");
        double width = in == null ? 0 : real(call(in, "getWidth")), height = in == null ? 0 : real(call(in, "getHeight"));
        double x = 0, y = 0, wide = width, high = height;
        if (!stage && !scene) {
            Object area = call(o, "localToScene", call(o, "getLayoutBounds"));
            x = real(call(area, "getMinX")); y = real(call(area, "getMinY")); wide = real(call(area, "getWidth")); high = real(call(area, "getHeight"));
        }
        boolean enabled = stage || scene || !truth(call(o, "isDisabled"));
        return Arrays.asList(handle(w), x, y, wide, high, width, height, shown(o), enabled, stage || scene ? truth(call(w, "isFocused")) : truth(call(o, "isFocused")), stage);
    }

    private static long handle(Object w) throws Exception {
        Object peer;
        try {
            Class<?> helper = Class.forName("com.sun.javafx.stage.WindowHelper", true, window.getClassLoader());
            peer = helper.getMethod("getPeer", window).invoke(null, w);
        } catch (ClassNotFoundException | NoSuchMethodException e) {
            peer = call(w, "impl_getPeer");
        }
        if (peer == null) return 0;
        for (String name : new String[] { "getRawHandle", "getPlatformWindow", "getNativeWindow", "getNativeHandle" }) {
            Object got = hidden(peer, name);
            if (got instanceof Number) return ((Number) got).longValue();
            if (got != null) peer = got;
        }
        throw new Refused("this version of JavaFX does not say which window it uses");
    }

    /** A method that is not public. */
    static Object hidden(Object o, String name) throws Exception {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            for (Method m : c.getDeclaredMethods()) if (m.getName().equals(name) && m.getParameterCount() == 0 && !Modifier.isAbstract(m.getModifiers())) {
                m.setAccessible(true);
                return m.invoke(o);
            }
        }
        return null;
    }

    // ---- The mouse ----

    /**
     * What a button does at a point of the scene, the left one or the right one: so many times, with Shift, Ctrl and Alt (1, 2, 4), and moving it so much before it is released;
     * no times is only to be there. It goes in where JavaFX receives what the real mouse does, that finds which control is there and counts the clicks.
     * Messages of Windows do not do for this: JavaFX asks which buttons are down to Windows itself, that only knows the real ones.
     */
    private static Object mouse(Object o, List<?> q) throws Exception {
        Object scene = isA(o, "javafx.scene.Scene") ? o : call(o, "getScene");
        if (scene == null) throw new Refused("the control is no longer there");
        double x = real(q.get(2)), y = real(q.get(3)), across = real(q.get(6)), down = real(q.get(7));
        int times = ((Number) q.get(4)).intValue(), keys = ((Number) q.get(5)).intValue();
        boolean right = truth(q.get(8));
        List<Runnable> all = new ArrayList<>();
        all.add(() -> send(scene, "MOUSE_MOVED", x, y, 0, keys, false, right));
        for (int i = 1; i <= times; i++) {
            int n = i;
            all.add(() -> send(scene, "MOUSE_PRESSED", x, y, n, keys, true, right));
            // Little by little: some controls only follow the mouse so.
            if (across != 0 || down != 0) for (int s = 1; s <= 8; s++) {
                double to = s / 8.0;
                all.add(() -> send(scene, "MOUSE_DRAGGED", x + across * to, y + down * to, n, keys, true, right));
            }
            all.add(() -> send(scene, "MOUSE_RELEASED", x + across, y + down, n, keys, false, right));
        }
        // Later, and each thing by itself: what the program does with a click may not end until a window is closed.
        Method later = platform.getMethod("runLater", Runnable.class);
        for (Runnable r : all) later.invoke(null, r);
        return true;
    }

    private static void send(Object scene, String what, double x, double y, int times, int keys, boolean pressed, boolean right) {
        try {
            ClassLoader from = window.getClassLoader();
            Class<?> type = Class.forName("javafx.scene.input.MouseEvent", true, from), button = Class.forName("javafx.scene.input.MouseButton", true, from);
            Object w = call(scene, "getWindow");
            if (w == null) return;
            double left = real(call(w, "getX")) + real(call(scene, "getX")), top = real(call(w, "getY")) + real(call(scene, "getY"));
            Object which = button.getField(what.equals("MOUSE_MOVED") ? "NONE" : right ? "SECONDARY" : "PRIMARY").get(null), event = null;
            for (java.lang.reflect.Constructor<?> c : type.getConstructors()) if (c.getParameterCount() == 18 && c.getParameterTypes()[1] == double.class)
                event = c.newInstance(type.getField(what).get(null), x, y, left + x, top + y, which, times, (keys & 1) != 0, (keys & 2) != 0, (keys & 4) != 0, false,
                    pressed && !right, false, pressed && right, false, right && what.equals("MOUSE_RELEASED"), true, null);
            Class<?> own = Class.forName("javafx.scene.Scene", true, from);
            boolean menu = right && what.equals("MOUSE_RELEASED");
            // The control that is there, to ask it for its menu afterwards: it is Windows who does it with the real mouse.
            Object[] under = new Object[1];
            Class<?> handler = Class.forName("javafx.event.EventHandler", true, from), kind = Class.forName("javafx.event.EventType", true, from);
            Object watch = java.lang.reflect.Proxy.newProxyInstance(from, new Class<?>[] { handler }, (p, m, a) -> {
                if (m.getName().equals("handle")) under[0] = call(a[0], "getTarget");
                return m.getName().equals("hashCode") ? (Object) System.identityHashCode(p) : m.getName().equals("equals") ? (Object) (p == a[0]) : null;
            });
            Object released = type.getField("MOUSE_RELEASED").get(null);
            if (menu) own.getMethod("addEventFilter", kind, handler).invoke(scene, released, watch);
            try {
                Class.forName("com.sun.javafx.scene.SceneHelper", true, from).getMethod("processMouseEvent", own, type).invoke(null, scene, event);
            } catch (ClassNotFoundException | NoSuchMethodException e) {
                own.getMethod("impl_processMouseEvent", type).invoke(scene, event);
            }
            if (menu) {
                own.getMethod("removeEventFilter", kind, handler).invoke(scene, released, watch);
                Class<?> asked = Class.forName("javafx.scene.input.ContextMenuEvent", true, from), all = Class.forName("javafx.event.Event", true, from);
                for (java.lang.reflect.Constructor<?> c : asked.getConstructors()) if (under[0] != null && c.getParameterCount() == 7)
                    all.getMethod("fireEvent", Class.forName("javafx.event.EventTarget", true, from), all).invoke(null, under[0], c.newInstance(asked.getField("CONTEXT_MENU_REQUESTED").get(null), x, y, left + x, top + y, false, null));
            }
        } catch (ReflectiveOperationException e) {
            // An exception of the program goes where the others of it.
            Throwable of = e.getCause() == null ? e : e.getCause();
            Thread t = Thread.currentThread();
            t.getUncaughtExceptionHandler().uncaughtException(t, of);
        }
    }

    // ---- What each kind of control has ----

    private static String text(Object o) {
        if (isControl(o, "ComboBoxBase")) {
            Object value = call(o, "getValue"), converter = value == null ? null : call(o, "getConverter");
            if (isControl(o, "ComboBox") && truth(call(o, "isEditable"))) return string(call(call(o, "getEditor"), "getText"));
            return converter == null ? string(value) : string(call(converter, "toString", value));
        }
        if (isControl(o, "ChoiceBox")) return string(call(o, "getValue"));
        if (isControl(o, "TextInputControl") || isControl(o, "Labeled")) return string(call(o, "getText"));
        if (isControl(o, "ListView")) { int i = chosen(o).intValue(); List<Object> all = items(o); return i >= 0 && i < all.size() ? (String) all.get(i) : ""; }
        throw new Refused("the control has no text");
    }

    private static Object write(Object o, String text) {
        Object box = isControl(o, "ComboBoxBase") && truth(call(o, "isEditable")) ? call(o, "getEditor") : o;
        if (!isControl(box, "TextInputControl")) throw new Refused("the control cannot be written in");
        if (!truth(call(box, "isEditable"))) throw new Refused("the control is read-only");
        call(o, "requestFocus");
        call(box, "setText", text);
        call(box, "end");
        return true;
    }

    private static Long state(Object o) {
        if (isControl(o, "CheckBox") && truth(call(o, "isIndeterminate"))) return 2L;
        if (!isControl(o, "CheckBox") && !isControl(o, "ToggleButton")) throw new Refused("the control cannot be checked");
        return truth(call(o, "isSelected")) ? 1L : 0L;
    }

    private static List<Object> items(Object o) {
        List<Object> out = new ArrayList<>();
        if (isControl(o, "TabPane")) {
            for (Object t : (Iterable<?>) call(o, "getTabs")) out.add(string(call(t, "getText")));
            return out;
        }
        if (isControl(o, "TreeView")) {
            long n = ((Number) call(o, "getExpandedItemCount")).longValue();
            for (int i = 0; i < n; i++) out.add(string(call(call(o, "getTreeItem", i), "getValue")));
            return out;
        }
        if (!isControl(o, "ListView") && !isControl(o, "ComboBox") && !isControl(o, "ChoiceBox")) throw new Refused("the control has no items");
        Object converter = isControl(o, "ListView") ? null : call(o, "getConverter");
        for (Object i : (Iterable<?>) call(o, "getItems")) out.add(converter == null || i == null ? string(i) : string(call(converter, "toString", i)));
        // A cell may write something else than its item.
        if (isControl(o, "ListView")) for (Object c : cells(o)) {
            int i = ((Number) call(c, "getIndex")).intValue();
            String written = string(call(c, "getText"));
            if (i >= 0 && i < out.size() && !written.isEmpty()) out.set(i, written);
        }
        return out;
    }

    private static Long chosen(Object o) {
        Object model = call(o, "getSelectionModel");
        if (model == null) throw new Refused("the control has no items");
        return ((Number) call(model, "getSelectedIndex")).longValue();
    }

    /** What is chosen, as a test would say it: by its text or, when that is not of the item but of the object of Java, by its position. In a tree, the path. */
    private static Object item(Object o) {
        long i = chosen(o);
        if (i < 0) return null;
        if (isControl(o, "TreeView")) {
            StringBuilder path = new StringBuilder();
            Object root = truth(call(o, "isShowRoot")) ? null : call(o, "getRoot");
            for (Object at = call(o, "getTreeItem", (int) i); at != null && at != root; at = call(at, "getParent")) path.insert(0, "|" + string(call(at, "getValue")));
            return path.toString();
        }
        List<Object> all = items(o);
        String text = i < all.size() ? (String) all.get((int) i) : "";
        return text.isEmpty() || text.matches("(?s).*@[0-9a-f]+") || Collections.frequency(all, text) > 1 ? (Object) i : text;
    }

    private static Object cellChosen(Object o) {
        Object at = call(call(o, "getFocusModel"), "getFocusedCell");
        long row = ((Number) call(at, "getRow")).longValue(), column = ((Number) call(at, "getColumn")).longValue();
        return row < 0 || column < 0 ? null : Arrays.asList(row, column);
    }

    private static Object select(Object o, int i) {
        Object model = call(o, "getSelectionModel");
        if (model == null) throw new Refused("the control has no items");
        call(o, "requestFocus");
        call(model, "select", i);
        return true;
    }

    /** The cells that are drawn now, that are fewer than the items. Those of a list inside another are not of this one. */
    private static List<Object> cells(Object o) {
        List<Object> out = new ArrayList<>();
        gather(o, isControl(o, "TableView") || isControl(o, "TreeTableView") ? "TableRow" : "IndexedCell", out);
        return out;
    }

    private static void gather(Object o, String type, List<Object> out) {
        if (!isA(o, "javafx.scene.Parent")) return;
        for (Object k : (Iterable<?>) call(o, "getChildrenUnmodifiable")) {
            if (isControl(k, type) || type.equals("TableRow") && isControl(k, "TreeTableRow")) {
                if (truth(call(k, "isVisible")) && !truth(call(k, "isEmpty"))) out.add(k);
            } else {
                gather(k, type, out);
            }
        }
    }

    /** The cell of an item or, in a table, the one of that column in its row; once it is drawn: until then, nothing. */
    private static Object cell(Object o, int index, int column) {
        Handle row = row(o, index);
        if (row == null || column < 0) return row;
        Object wanted = ((List<?>) call(o, "getVisibleLeafColumns")).get(column);
        List<Object> all = new ArrayList<>();
        gather(object(row), "TableCell", all);
        for (Object c : all) if (call(c, "getTableColumn") == wanted) return number(c);
        return null;
    }

    private static Handle row(Object o, int index) {
        for (int turn = 0; turn < 2; turn++) {
            for (Object c : cells(o)) if (((Number) call(c, "getIndex")).intValue() == index && inside(c, o)) return number(c);
            if (turn == 0) {
                call(o, "scrollTo", index);
                call(o, "applyCss");
                call(o, "layout");
            }
        }
        return null;
    }

    /** Whether the middle of a cell is in the part of its list that is seen. */
    private static boolean inside(Object cell, Object list) {
        Object c = call(cell, "localToScene", call(cell, "getLayoutBounds")), l = call(list, "localToScene", call(list, "getLayoutBounds"));
        double y = (real(call(c, "getMinY")) + real(call(c, "getMaxY"))) / 2, x = real(call(c, "getMinX"));
        return y > real(call(l, "getMinY")) && y < real(call(l, "getMaxY")) && x < real(call(l, "getMaxX"));
    }

    /** The row of a tree at the end of a path of texts, unfolding what is before. When it is asked for, it is left folded or not. */
    private static Object row(Object tree, List<?> path, Boolean open) {
        if (!isControl(tree, "TreeView")) throw new Refused("the control is not a tree");
        Object at = null;
        for (Object step : path) {
            List<Object> near = new ArrayList<>();
            if (at == null) {
                Object root = call(tree, "getRoot");
                if (truth(call(tree, "isShowRoot"))) near.add(root); else for (Object k : (Iterable<?>) call(root, "getChildren")) near.add(k);
            } else {
                call(at, "setExpanded", true);
                for (Object k : (Iterable<?>) call(at, "getChildren")) near.add(k);
            }
            at = null;
            for (Object k : near) if (at == null && string(call(k, "getValue")).equals(step)) at = k;
            if (at == null) throw new Refused("the item '" + step + "' is not in the tree");
        }
        if (open != null) call(at, "setExpanded", open);
        return ((Number) call(tree, "getRow", at)).longValue();
    }

    /** The texts of the header and those of the rows. */
    private static List<?> table(Object o) {
        if (!isControl(o, "TableView")) throw new Refused("the control is not a table");
        List<Object> header = new ArrayList<>(), rows = new ArrayList<>(), columns = new ArrayList<>();
        for (Object c : (Iterable<?>) call(o, "getVisibleLeafColumns")) { columns.add(c); header.add(string(call(c, "getText"))); }
        int n = ((Collection<?>) call(o, "getItems")).size();
        for (int r = 0; r < n; r++) {
            List<Object> row = new ArrayList<>();
            for (Object c : columns) row.add(string(call(c, "getCellData", r)));
            rows.add(row);
        }
        return Arrays.asList(header, rows);
    }

    // ---- The menus ----

    /** That of a bar or, when it is not asked for, the one that is open and, if none is, the own one of a control. Nothing when there is none. */
    private static Object menu(Object o, boolean bar) throws Exception {
        if (bar) {
            if (!isControl(o, "MenuBar")) throw new Refused("the control is not a menu bar");
            return number(o);
        }
        for (Object w : windows()) if (isControl(w, "ContextMenu") && truth(call(w, "isShowing")) && !within(w)) return number(w);
        if (isControl(o, "MenuButton")) return number(o);
        Object own = isControl(o, "Control") ? call(o, "getContextMenu") : null;
        return own == null ? null : number(own);
    }

    /** Whether an open menu has come out of an entry of another one. */
    private static boolean within(Object w) {
        for (Object i : (Iterable<?>) call(w, "getItems")) if (call(i, "getParentMenu") != null) return true;
        return false;
    }

    /** Those of a menu that are not hidden. */
    private static List<Object> entries(Object menu) {
        List<Object> out = new ArrayList<>();
        if (!isControl(menu, "MenuBar") && !isControl(menu, "ContextMenu") && !isControl(menu, "Menu") && !isControl(menu, "MenuButton")) return out;
        for (Object i : (Iterable<?>) call(menu, isControl(menu, "MenuBar") ? "getMenus" : "getItems")) if (truth(call(i, "isVisible"))) out.add(i);
        return out;
    }

    /** Each one: number, text, whether it is enabled, checked, one of several, a line, and whether it unfolds others. */
    private static List<Object> menuItems(Object menu) {
        List<Object> out = new ArrayList<>();
        for (Object i : entries(menu)) {
            boolean radio = isControl(i, "RadioMenuItem"), box = isControl(i, "CheckMenuItem");
            out.add(Arrays.asList(number(i), string(call(i, "getText")), !truth(call(i, "isDisable")), (radio || box) && truth(call(i, "isSelected")), radio, isControl(i, "SeparatorMenuItem"), isControl(i, "Menu")));
        }
        return out;
    }

    /** Tells a menu that it unfolds, or that it folds: some are filled then. */
    private static void tell(Object menu, String what) throws Exception {
        if (!isControl(menu, "Menu") && !isControl(menu, "ContextMenu") && !isControl(menu, "MenuButton")) return;
        ClassLoader from = window.getClassLoader();
        // Each kind has its own, but the names are the same.
        String of = isControl(menu, "Menu") ? "Menu" : isControl(menu, "MenuButton") ? "MenuButton" : null;
        Object kind = of == null ? Class.forName("javafx.stage.WindowEvent", true, from).getField("WINDOW_" + what).get(null) : Class.forName("javafx.scene.control." + of, true, menu.getClass().getClassLoader()).getField("ON_" + what).get(null);
        Class<?> event = Class.forName("javafx.event.Event", true, from), target = Class.forName("javafx.event.EventTarget", true, from), type = Class.forName("javafx.event.EventType", true, from);
        event.getMethod("fireEvent", target, event).invoke(null, menu, event.getConstructor(type).newInstance(kind));
    }

    /**
     * Chooses an entry by its path, each step a text as it is written, with its `_`, or its position as `[2]`. The menu is not unfolded, but those of the
     * path are told so. With a state, it is only chosen when it has another one.
     */
    private static Object menuClick(Object menu, List<?> path, Object state) throws Exception {
        List<Object> open = new ArrayList<>();
        Object at = menu;
        for (Object step : path) {
            open.add(at);
            tell(at, "SHOWING");
            List<Object> all = entries(at);
            Object found = null;
            String wanted = (String) step;
            if (wanted.matches("\\[\\d+\\]")) {
                int i = Integer.parseInt(wanted.substring(1, wanted.length() - 1));
                found = i < all.size() ? all.get(i) : null;
            }
            List<String> texts = new ArrayList<>();
            for (Object i : all) {
                String text = string(call(i, "getText"));
                if (found == null && text.equals(wanted) && !isControl(i, "SeparatorMenuItem")) found = i;
                if (!text.isEmpty()) texts.add(text);
            }
            if (found == null) throw new Refused("the menu has no '" + wanted + "': it has '" + String.join("', '", texts) + "'");
            if (truth(call(found, "isDisable"))) throw new Refused("the menu item '" + wanted + "' is disabled");
            at = found;
        }
        Object chosen = at;
        // One with more inside only unfolds.
        if (isControl(chosen, "Menu")) { tell(chosen, "SHOWING"); return true; }
        boolean radio = isControl(chosen, "RadioMenuItem"), box = isControl(chosen, "CheckMenuItem");
        if (state != null) {
            if (!radio && !box) throw new Refused("the menu item cannot be checked");
            if (state.equals(call(chosen, "isSelected"))) return true;
        }
        // Later: what it does may not end until a window is closed.
        platform.getMethod("runLater", Runnable.class).invoke(null, (Runnable) () -> {
            try {
                for (Object w : windows()) if (isControl(w, "ContextMenu") && truth(call(w, "isShowing"))) call(w, "hide");
                for (int i = open.size() - 1; i >= 0; i--) tell(open.get(i), "HIDDEN");
                if (box) call(chosen, "setSelected", !truth(call(chosen, "isSelected")));
                if (radio) call(chosen, "setSelected", call(chosen, "getToggleGroup") != null || !truth(call(chosen, "isSelected")));
                call(chosen, "fire");
            } catch (Exception e) {
                Thread t = Thread.currentThread();
                t.getUncaughtExceptionHandler().uncaughtException(t, e);
            }
        });
        return true;
    }

    /**
     * The entry of an open menu at a point of its window, given as a part of its size: the control that has the menu when it is known, whether it is a bar, the path to it, and
     * whether it unfolds others.
     */
    private static Object menuAt(long handle, double across, double down) throws Exception {
        for (Object w : windows()) {
            if (!isControl(w, "ContextMenu") || !truth(call(w, "isShowing")) || handle(w) != handle) continue;
            Object scene = call(w, "getScene");
            double x = across * real(call(scene, "getWidth")), y = down * real(call(scene, "getHeight"));
            for (Object i : entries(w)) {
                Object n = named(i.getClass(), "getStyleableNode", false).isEmpty() ? call(i, "impl_styleableGetNode") : call(i, "getStyleableNode");
                if (n == null || !truth(call(call(n, "localToScene", call(n, "getLayoutBounds")), "contains", x, y))) continue;
                StringBuilder path = new StringBuilder();
                Object top = i, owner = null;
                for (Object at = i; at != null; at = call(at, "getParentMenu")) {
                    top = at;
                    path.insert(0, "|" + step(at, call(at, "getParentMenu")));
                }
                // The first one is of a bar, of a button or of the control that was pressed.
                Object popup = top == i ? w : null;
                for (Object p : windows()) if (popup == null && isControl(p, "ContextMenu") && entries(p).contains(top)) popup = p;
                boolean bar = false;
                for (Object s : windows()) for (Object b : bars(call(s, "getScene"))) if (entries(b).contains(top)) { owner = b; bar = true; }
                for (Object at = popup == null ? null : call(popup, "getOwnerNode"); owner == null && at != null; at = call(at, "getParent"))
                    if (isControl(at, "MenuButton")) owner = at;
                // One that comes out with the other button does not say of whom it is.
                if (owner == null) for (Object row : all(null)) {
                    Object at = object(((List<?>) row).get(0));
                    if (isControl(at, "Control") && call(at, "getContextMenu") == popup) owner = at;
                }
                return Arrays.asList(owner == null ? null : number(owner), bar, path.substring(1), isControl(i, "Menu") || isControl(i, "SeparatorMenuItem") || truth(call(i, "isDisable")));
            }
        }
        return null;
    }

    /** An entry as it is written in a path: by its text or, without one, by its position. */
    private static String step(Object item, Object parent) {
        String text = string(call(item, "getText"));
        return text.isEmpty() && parent != null ? "[" + entries(parent).indexOf(item) + "]" : text;
    }

    private static List<Object> bars(Object scene) throws Exception {
        List<Object> out = new ArrayList<>();
        Deque<Object> pending = new ArrayDeque<>();
        if (scene != null) pending.add(call(scene, "getRoot"));
        while (!pending.isEmpty()) {
            Object n = pending.poll();
            if (isControl(n, "MenuBar")) out.add(n);
            else if (isA(n, "javafx.scene.Parent")) for (Object k : (Iterable<?>) call(n, "getChildrenUnmodifiable")) pending.add(k);
        }
        return out;
    }

    // ---- Any member of an object ----

    static String string(Object o) { return o == null ? "" : o.toString(); }
    static boolean truth(Object o) { return Boolean.TRUE.equals(o); }
    private static double real(Object o) { return ((Number) o).doubleValue(); }

    /** A public method that is known to be there. */
    static Object call(Object o, String name, Object... a) {
        try {
            return invoke(o, name, Arrays.asList(a), false);
        } catch (InvocationTargetException e) {
            throw new Refused(said(e));
        } catch (NoSuchMethodException e) {
            throw new Refused(o.getClass().getName() + " has no '" + name + "'");
        }
    }

    private static final Map<String, List<Method>> methods = new HashMap<>();

    /** Those with that name in the classes and interfaces that can be used from outside. */
    private static List<Method> named(Class<?> type, String name, boolean anyCase) {
        return methods.computeIfAbsent(System.identityHashCode(type) + type.getName() + "." + name + anyCase, k -> {
            List<Method> out = new ArrayList<>();
            Deque<Class<?>> pending = new ArrayDeque<>();
            for (Class<?> c = type; c != null; c = c.getSuperclass()) { pending.add(c); }
            Set<Class<?>> seen = new HashSet<>();
            while (!pending.isEmpty()) {
                Class<?> c = pending.poll();
                if (!seen.add(c)) continue;
                pending.addAll(Arrays.asList(c.getInterfaces()));
                if (Modifier.isPublic(c.getModifiers())) for (Method m : c.getDeclaredMethods())
                    if (Modifier.isPublic(m.getModifiers()) && !m.isBridge() && (anyCase ? m.getName().equalsIgnoreCase(name) : m.getName().equals(name))) out.add(m);
            }
            // `select(int)` before `select(Object)`, that takes anything: Java gives them in any order.
            out.sort(Comparator.comparingLong(m -> Arrays.stream(m.getParameterTypes()).filter(p -> p == Object.class).count()));
            return out;
        });
    }

    static Object invoke(Object o, String name, List<?> a, boolean anyCase) throws NoSuchMethodException, InvocationTargetException {
        for (Method m : named(o.getClass(), name, anyCase)) {
            Class<?>[] types = m.getParameterTypes();
            if (types.length != a.size()) continue;
            Object[] given = new Object[types.length];
            boolean fits = true;
            for (int i = 0; i < types.length && fits; i++) {
                given[i] = as(a.get(i), types[i]);
                fits = given[i] != null || a.get(i) == null && !types[i].isPrimitive();
            }
            if (!fits) continue;
            try {
                return m.invoke(o, given);
            } catch (IllegalAccessException e) {
                // Of a package that is not for others: one of the classes above may declare it.
            }
        }
        throw new NoSuchMethodException(name);
    }

    /** A value as a parameter of that type, or null when it cannot be. */
    private static Object as(Object v, Class<?> type) {
        if (v instanceof Number) {
            Number n = (Number) v;
            if (type == int.class || type == Integer.class) return n.intValue();
            if (type == long.class || type == Long.class) return n.longValue();
            if (type == double.class || type == Double.class) return n.doubleValue();
            if (type == float.class || type == Float.class) return n.floatValue();
        }
        if (v instanceof Boolean && type == boolean.class) return v;
        if (v instanceof String && type.isEnum()) {
            for (Object k : type.getEnumConstants()) if (((Enum<?>) k).name().equalsIgnoreCase((String) v)) return k;
            return null;
        }
        return type.isInstance(v) ? v : null;
    }

    /** For the scripts: a method by its name or, without parameters, a property as `getName` or `isName`. */
    private static Object member(Object o, String name, List<?> given) throws Exception {
        List<Object> a = new ArrayList<>();
        for (Object v : given) a.add(v instanceof Handle ? object(v) : v);
        String[] ways = a.isEmpty() ? new String[] { "get" + name, "is" + name, name } : new String[] { name };
        for (String w : ways) {
            try {
                return invoke(o, w, a, true);
            } catch (NoSuchMethodException e) {
                // Another way.
            }
        }
        throw new Refused("has no '" + name + "'");
    }

    /** A property by its name, without doing anything. */
    private static Object property(Object o, String name) throws Exception {
        for (String w : new String[] { "get" + name, "is" + name }) {
            try {
                return invoke(o, w, Collections.emptyList(), true);
            } catch (NoSuchMethodException e) {
                // The other way.
            }
        }
        throw new Refused("has no property '" + name + "'");
    }

    /** All that can be asked to an object: name, kind, class that declares it, type, whether it can be changed, its value (only of the properties), and its parameters. */
    static List<Object> members(Object o) {
        Map<String, List<Object>> properties = new TreeMap<>(), methods = new TreeMap<>();
        Set<String> changed = new HashSet<>();
        for (Class<?> c = o.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
            if (!Modifier.isPublic(c.getModifiers())) continue;
            for (Method m : c.getDeclaredMethods()) {
                String n = m.getName();
                if (!Modifier.isPublic(m.getModifiers()) || Modifier.isStatic(m.getModifiers()) || m.isBridge() || m.isSynthetic() || n.startsWith("impl_")) continue;
                if (n.startsWith("set") && m.getParameterCount() == 1) changed.add(n.substring(3));
                boolean is = n.startsWith("is") && m.getReturnType() == boolean.class;
                // Only what is of JavaFX, of Java or of SWT is asked for its value: what the program itself does when it is asked is not known. In SWT, asking for the
                // accessibility of a control makes it.
                if (m.getParameterCount() == 0 && (c.getName().startsWith("java") || c.getName().startsWith("org.eclipse.swt.") && !n.equals("getAccessible")) && (is || n.startsWith("get")) && n.length() > (is ? 2 : 3)) {
                    String name = n.substring(is ? 2 : 3);
                    if (properties.containsKey(name)) continue;
                    Object v;
                    try { v = result(m.invoke(o)); } catch (ReflectiveOperationException | RuntimeException e) { continue; }
                    properties.put(name, new ArrayList<>(Arrays.asList(Character.toLowerCase(name.charAt(0)) + name.substring(1), "property", c.getName(), m.getReturnType().getSimpleName(), false, v, Collections.emptyList())));
                } else if (!n.endsWith("Property") && !(n.startsWith("set") && m.getParameterCount() == 1)) {
                    List<Object> given = new ArrayList<>();
                    for (Class<?> p : m.getParameterTypes()) given.add(p.getSimpleName());
                    methods.putIfAbsent(n + given, Arrays.asList(n, "method", c.getName(), m.getReturnType() == void.class ? "" : m.getReturnType().getSimpleName(), false, null, given));
                }
            }
        }
        properties.forEach((n, p) -> p.set(4, changed.contains(n)));
        List<Object> out = new ArrayList<>(properties.values());
        out.addAll(methods.values());
        return out;
    }

    private static Object change(Object o, String name, Object value) throws Exception {
        // What takes anything, as a JSpinner, keeps the kind of number that it has: the program may only understand that one.
        if (value instanceof Long) {
            try {
                Object now = invoke(o, "get" + name, Collections.emptyList(), true), same = now instanceof Number ? as(value, now.getClass()) : null;
                if (same != null) value = same;
            } catch (NoSuchMethodException e) {
                // It cannot be read.
            }
        }
        try {
            return result(invoke(o, "set" + name, Collections.singletonList(value instanceof Handle ? object(value) : value), true));
        } catch (NoSuchMethodException e) {
            throw new Refused("'" + name + "' cannot be changed");
        }
    }

    private static Object result(Object v) {
        if (v == null || v instanceof Boolean || v instanceof String || v instanceof Double) return v;
        if (v instanceof Float) return ((Number) v).doubleValue();
        if (v instanceof Integer || v instanceof Long || v instanceof Short || v instanceof Byte) return ((Number) v).longValue();
        if (v instanceof Character || v instanceof Enum) return v.toString();
        return number(v);
    }

    // ---- Encoding ----

    static Object read(ByteBuffer b) {
        switch (b.get()) {
            case 1: return b.getLong();
            case 2: case 7: return b.getDouble();
            case 3: return b.get() != 0;
            case 4: { byte[] t = new byte[b.getInt()]; b.get(t); return new String(t, StandardCharsets.UTF_8); }
            case 5: return new Handle(b.getInt());
            case 6: { int n = b.getInt(); List<Object> l = new ArrayList<>(); for (int i = 0; i < n; i++) l.add(read(b)); return l; }
            default: return null;
        }
    }

    /** A date, as the days that go from the last but one of 1899. */
    static class Moment {
        final double days;
        Moment(double days) { this.days = days; }
    }

    static class Writer {
        private ByteBuffer b = ByteBuffer.allocate(4096).order(ByteOrder.LITTLE_ENDIAN);

        Writer() { b.putInt(0); }

        private ByteBuffer room(int n) {
            if (b.remaining() < n) {
                b.flip();
                b = ByteBuffer.allocate(b.limit() * 2 + n).order(ByteOrder.LITTLE_ENDIAN).put(b);
            }
            return b;
        }

        void value(Object v) {
            if (v == null) room(1).put((byte) 0);
            else if (v instanceof Long) room(9).put((byte) 1).putLong((Long) v);
            else if (v instanceof Double) room(9).put((byte) 2).putDouble((Double) v);
            else if (v instanceof Boolean) room(2).put((byte) 3).put((byte) ((Boolean) v ? 1 : 0));
            else if (v instanceof String) { byte[] t = ((String) v).getBytes(StandardCharsets.UTF_8); room(5 + t.length).put((byte) 4).putInt(t.length).put(t); }
            else if (v instanceof Moment) room(9).put((byte) 7).putDouble(((Moment) v).days);
            else if (v instanceof Handle) room(5).put((byte) 5).putInt(((Handle) v).number);
            else { List<?> l = (List<?>) v; room(5).put((byte) 6).putInt(l.size()); for (Object k : l) value(k); }
        }

        byte[] framed() {
            b.putInt(0, b.position() - 4);
            return Arrays.copyOf(b.array(), b.position());
        }
    }
}
