import java.awt.Component;
import java.awt.Container;
import java.awt.Window;
import java.io.PrintWriter;
import java.lang.instrument.Instrumentation;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

/**
 * First test of an agent inside a Java program: it writes the controls that the program has in the file it is given, and nothing else.
 * It is compiled for Java 8 and only names the classes of JavaFX by reflection: from Java 11 they are not in Java itself.
 */
public class Agent {
    public static void premain(String file, Instrumentation i) { later(file, i); }
    public static void agentmain(String file, Instrumentation i) { later(file, i); }

    /** Not in the thread that loads it: at the start, the program has no windows yet. */
    private static void later(String file, Instrumentation i) {
        Thread t = new Thread(() -> {
            try {
                String said = "";
                for (int n = 0; n < 60 && said.isEmpty(); n++) {
                    Thread.sleep(250);
                    said = swing(i) + fx(i);
                }
                write(file, "Java " + System.getProperty("java.version") + " " + System.getProperty("os.arch") + "\n" + said);
            } catch (Throwable e) {
                write(file, "error " + e);
            }
        }, "openguitest");
        t.setDaemon(true);
        t.start();
    }

    private static void write(String file, String text) {
        try (PrintWriter w = new PrintWriter(file, "UTF-8")) {
            w.print(text);
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    /** A class that the program has already loaded: asking for others would start what it does not use. */
    private static Class<?> loaded(Instrumentation i, String name) {
        for (Class<?> c : i.getAllLoadedClasses()) if (c.getName().equals(name)) return c;
        return null;
    }

    private static String swing(Instrumentation i) throws Exception {
        if (loaded(i, "java.awt.Window") == null) return "";
        CompletableFuture<String> out = new CompletableFuture<>();
        java.awt.EventQueue.invokeLater(() -> {
            StringBuilder b = new StringBuilder();
            for (Window w : Window.getWindows()) if (w.isShowing()) component(w, 0, b);
            out.complete(b.toString());
        });
        return out.get(5, TimeUnit.SECONDS);
    }

    private static void component(Component c, int depth, StringBuilder b) {
        Object text = call(c, "getText");
        line(b, depth, c.getClass().getName(), c.getName(), text != null ? text : call(c, "getTitle"));
        if (c instanceof Container) for (Component k : ((Container) c).getComponents()) component(k, depth + 1, b);
        if (c instanceof Window) for (Window w : ((Window) c).getOwnedWindows()) if (w.isShowing()) component(w, depth + 1, b);
    }

    private static String fx(Instrumentation i) throws Exception {
        Class<?> platform = loaded(i, "javafx.application.Platform"), window = loaded(i, "javafx.stage.Window");
        if (platform == null || window == null) return "";
        CompletableFuture<String> out = new CompletableFuture<>();
        Runnable look = () -> {
            StringBuilder b = new StringBuilder();
            try {
                for (Object w : windows(window)) {
                    line(b, 0, w.getClass().getName(), null, call(w, "getTitle"));
                    Object scene = call(w, "getScene");
                    if (scene != null) node(call(scene, "getRoot"), 1, b);
                }
            } catch (Throwable e) {
                b.append("error ").append(e).append('\n');
            }
            out.complete(b.toString());
        };
        platform.getMethod("runLater", Runnable.class).invoke(null, look);
        return out.get(5, TimeUnit.SECONDS);
    }

    /** Public from Java 9; in Java 8, with another name. */
    private static List<Object> windows(Class<?> window) throws Exception {
        List<Object> all = new ArrayList<>();
        Object found;
        try {
            found = window.getMethod("getWindows").invoke(null);
        } catch (NoSuchMethodException e) {
            found = window.getMethod("impl_getWindows").invoke(null);
        }
        if (found instanceof Iterable) for (Object w : (Iterable<?>) found) all.add(w);
        else for (java.util.Iterator<?> it = (java.util.Iterator<?>) found; it.hasNext(); ) all.add(it.next());
        return all;
    }

    private static void node(Object n, int depth, StringBuilder b) {
        if (n == null) return;
        Object id = call(n, "getId");
        line(b, depth, n.getClass().getName(), id, call(n, "getText"));
        Object inside = call(n, "getChildrenUnmodifiable");
        if (inside instanceof Iterable) for (Object k : (Iterable<?>) inside) node(k, depth + 1, b);
    }

    private static void line(StringBuilder b, int depth, String type, Object name, Object text) {
        for (int i = 0; i < depth; i++) b.append("  ");
        b.append(type).append(" name=").append(name).append(" text=").append(text).append('\n');
    }

    /** A getter, by its public declaration. Null when it does not have it. */
    private static Object call(Object o, String name) {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            try {
                Method m = c.getMethod(name);
                if (java.lang.reflect.Modifier.isPublic(m.getDeclaringClass().getModifiers())) return m.invoke(o);
            } catch (ReflectiveOperationException | RuntimeException e) {
                // Another class may let it be used.
            }
        }
        return null;
    }
}
