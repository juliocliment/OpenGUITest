import java.io.*;
import java.lang.reflect.*;
import java.math.BigDecimal;
import java.math.BigInteger;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.time.LocalDateTime;
import java.time.ZoneId;
import java.time.temporal.ChronoUnit;
import java.util.*;
import java.util.stream.Collectors;

/**
 * What `JavaClasses` of the scripts reaches: the classes that the project has chosen in `Java Bridge`, in a Java of its own that the runner opens. It is asked by its standard input, with the
 * encoding of `runner/src/agent.rs`, the same things as `agent/net/Bridge.cs`: each thing that it gives is a number, that comes back when it is no longer needed.
 */
public class Classes {
    /** What it says when it is ready. What Java may say before does not count. */
    private static final byte[] READY = {1, 'O', 'G', 'T', 'J', 'A', 'V', 2};
    /** How it ended, as `net.rs` knows it. */
    private static final long PLAIN = 0, THING = 1, NOTHING = 2, UNKNOWN = 10, COUNT = 11, KIND = 12, THROWN = 14, READ_ONLY = 15;

    private static final Map<Long, Object> things = new HashMap<>();
    private static final Map<Class<?>, Shape> ofType = new HashMap<>(), ofObject = new HashMap<>();
    private static final Space root = new Space("JavaClasses");
    private static long last;

    /** A package, or all of them: what it has, by its name. */
    private static class Space {
        final String name;
        final Map<String, Object> has = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        Space(String name) { this.name = name; }
    }

    /** A class by itself, with what is static, and not the Class that describes it. */
    private static class Static {
        final Class<?> type;
        Static(Class<?> type) { this.type = type; }
    }

    /** What the members of a class are called. */
    private static class Shape {
        final Map<String, Executable> methods = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        final Map<String, List<Executable>> family = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        final Map<String, Field> fields = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        final Map<String, Class<?>> types = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        final List<Object> names = new ArrayList<>();
    }

    private static class Stop extends RuntimeException {
        final long code;
        Stop(long code) { super(null, null, false, false); this.code = code; }
    }

    public static void main(String[] args) throws IOException {
        DataInputStream in = new DataInputStream(new BufferedInputStream(new FileInputStream(FileDescriptor.in)));
        FileOutputStream to = new FileOutputStream(FileDescriptor.out);
        // What the classes write or read does not go there.
        System.setIn(new ByteArrayInputStream(new byte[0]));
        System.setOut(new PrintStream(new OutputStream() { @Override public void write(int b) { } }));
        to.write(READY);
        byte[] head = new byte[4];
        try {
            while (true) {
                in.readFully(head);
                byte[] body = new byte[ByteBuffer.wrap(head).order(ByteOrder.LITTLE_ENDIAN).getInt()];
                in.readFully(body);
                List<?> asked = (List<?>) Agent.read(ByteBuffer.wrap(body).order(ByteOrder.LITTLE_ENDIAN));
                Agent.Writer out = new Agent.Writer();
                out.value(answer(asked));
                to.write(out.framed());
            }
        } catch (IOException e) {
            // The runner has ended: threads of the classes do not keep this open.
            Runtime.getRuntime().halt(0);
        }
    }

    private static List<Object> answer(List<?> asked) {
        long what = (Long) asked.get(0), of = (Long) asked.get(1);
        String name = (String) asked.get(2), marks = (String) asked.get(3);
        try {
            List<Object> given = new ArrayList<>((List<?>) asked.get(4));
            switch ((int) what) {
                case 0: return Arrays.asList(PLAIN, open((List<?>) given.get(0), (List<?>) given.get(1)));
                case 1: things.remove(of); return Arrays.asList(PLAIN, null);
                case 2: return Arrays.asList(PLAIN, told(find(of)));
                case 3: return Arrays.asList(PLAIN, members(find(of)));
            }
            Object me = find(of);
            String[] numbers = marks.isEmpty() ? new String[0] : marks.split(",");
            for (int i = 0; i < numbers.length; i++) if (!numbers[i].equals("0")) given.set(i, find(Long.parseLong(numbers[i])));
            if (what == 5) {
                put(me, name, given);
                return Arrays.asList(PLAIN, null);
            }
            return get(me, name, given);
        } catch (Stop s) {
            return Arrays.asList(s.code, name);
        } catch (InvocationTargetException e) {
            return Arrays.asList(THROWN, String.valueOf(e.getCause() == null ? e : e.getCause()));
        } catch (Throwable e) {
            return Arrays.asList(THROWN, e.toString());
        }
    }

    private static Object find(long of) {
        Object o = things.get(of);
        if (o == null) throw new Stop(UNKNOWN);
        return o;
    }

    private static List<Object> kept(Object o) {
        things.put(++last, o);
        return Arrays.asList(THING, last);
    }

    /** Letters, numbers and `_`: a name that would begin with it begins with `z`. */
    private static String called(String name) {
        StringBuilder b = new StringBuilder(name.length());
        for (char c : name.toCharArray()) b.append(Character.isLetterOrDigit(c) ? c : '_');
        if (b.length() > 0 && b.charAt(0) == '_') b.setCharAt(0, 'z');
        return b.toString();
    }

    /** Looks for the classes. What cannot be found is said, and the rest goes on. */
    private static Object open(List<?> classes, List<?> paths) throws IOException {
        List<Object> wrong = new ArrayList<>();
        List<URL> urls = new ArrayList<>();
        for (Object p : paths) {
            File f = new File((String) p);
            if (!f.exists()) wrong.add(p + " does not exist");
            urls.add(f.toURI().toURL());
        }
        // Without what is only of this program.
        ClassLoader loader = new URLClassLoader(urls.toArray(new URL[0]), ClassLoader.getSystemClassLoader().getParent());
        Thread.currentThread().setContextClassLoader(loader);
        for (Object c : classes) {
            try {
                Class<?> type = named((String) c, loader);
                Class<?> outer = type;
                while (outer.getDeclaringClass() != null) outer = outer.getDeclaringClass();
                String space = outer.getName().contains(".") ? outer.getName().substring(0, outer.getName().lastIndexOf('.')) : "";
                Space in = space.isEmpty() ? root : (Space) root.has.computeIfAbsent(called(space), Space::new);
                in.has.put(called(outer.getSimpleName()), new Static(outer));
            } catch (ClassNotFoundException | LinkageError e) {
                wrong.add("the class " + c + ": " + e);
            }
        }
        return Arrays.asList(kept(root).get(1), wrong);
    }

    /** One inside of another one may come with a point, as it is written in Java. */
    private static Class<?> named(String name, ClassLoader loader) throws ClassNotFoundException {
        try {
            return Class.forName(name, false, loader);
        } catch (ClassNotFoundException e) {
            int point = name.lastIndexOf('.');
            if (point < 0) throw e;
            try { return named(name.substring(0, point) + "$" + name.substring(point + 1), loader); } catch (ClassNotFoundException other) { throw e; }
        }
    }

    // ---- What there is ----

    private static String signature(Executable m) {
        return Arrays.stream(m.getParameterTypes()).map(Class::getName).collect(Collectors.joining("\u0001"));
    }

    private static Shape shape(Object me) {
        boolean type = me instanceof Static;
        Class<?> c = type ? ((Static) me).type : me.getClass();
        return (type ? ofType : ofObject).computeIfAbsent(c, k -> made(k, type));
    }

    private static Shape made(Class<?> c, boolean type) {
        Shape shape = new Shape();
        List<Method> all = new ArrayList<>();
        List<Field> fields = new ArrayList<>();
        if (type) {
            // What is public and static, also what it inherits.
            for (Method m : c.getMethods()) if (Modifier.isStatic(m.getModifiers())) all.add(m);
            for (Field f : c.getFields()) if (Modifier.isStatic(f.getModifiers())) fields.add(f);
            for (Class<?> k : c.getClasses()) shape.types.put(called(k.getSimpleName()), k);
        } else {
            // Of an object, also what is private: one with the same parameters hides those of the classes that its own comes from.
            for (Class<?> b = c; b != null; b = b.getSuperclass()) {
                all.addAll(Arrays.asList(b.getDeclaredMethods()));
                fields.addAll(Arrays.asList(b.getDeclaredFields()));
            }
            all.addAll(Arrays.asList(c.getMethods()));
        }
        Map<String, List<Executable>> families = new TreeMap<>(String.CASE_INSENSITIVE_ORDER);
        Set<String> seen = new HashSet<>();
        for (Method m : all)
            if (!m.isSynthetic() && !m.isBridge() && seen.add(m.getName() + "(" + signature(m))) families.computeIfAbsent(called(m.getName()), k -> new ArrayList<>()).add(m);
        // First those of the farthest class, and of each one, those with less parameters, and then by the names of their types.
        Comparator<Executable> order = Comparator.<Executable>comparingInt(m -> depth(c, m)).thenComparingInt(Executable::getParameterCount).thenComparing(Classes::signature);
        families.forEach((name, family) -> {
            family.sort(order);
            number(shape, name, family);
        });
        if (type && !Modifier.isAbstract(c.getModifiers())) {
            List<Executable> made = new ArrayList<>(Arrays.asList(c.getConstructors()));
            made.sort(Comparator.comparingInt(Executable::getParameterCount).thenComparing(Classes::signature));
            number(shape, "newInstance", made);
        }
        for (Field f : fields) if (!f.isSynthetic() && shape.fields.putIfAbsent(called(f.getName()), f) == null) shape.names.add("F" + called(f.getName()));
        for (String k : shape.types.keySet()) shape.names.add("P" + k);
        return shape;
    }

    /** How far from `Object` is the first class that has it. */
    private static int depth(Class<?> c, Executable m) {
        List<Class<?>> line = new ArrayList<>();
        for (Class<?> b = c; b != null; b = b.getSuperclass()) line.add(0, b);
        for (int i = 0; i < line.size(); i++) {
            try {
                line.get(i).getDeclaredMethod(m.getName(), m.getParameterTypes());
                return i;
            } catch (NoSuchMethodException e) {
                // It is nearer.
            }
        }
        return 0;
    }

    private static void number(Shape shape, String name, List<Executable> family) {
        for (int i = 0; i < family.size(); i++) {
            String own = i == 0 ? name : name + "_" + (i + 1);
            shape.methods.put(own, family.get(i));
            shape.family.put(own, family);
            shape.names.add("M" + own + Arrays.stream(family.get(i).getParameters()).map(p -> "," + p.getName()).collect(Collectors.joining()));
        }
    }

    private static List<Object> members(Object me) {
        if (me instanceof Space) return ((Space) me).has.keySet().stream().map(k -> "P" + k).collect(Collectors.toList());
        List<Object> out = new ArrayList<>(shape(me).names);
        if (!(me instanceof Static)) out.addAll(Arrays.asList("PJavaClassName", "PJavaFullClassName"));
        if (hasValue(me)) out.add("POleValue");
        if (me.getClass().isArray()) out.addAll(Arrays.asList("PItems,Index", "PLength"));
        return out;
    }

    private static String told(Object me) {
        return me instanceof Space ? ((Space) me).name : me instanceof Static ? ((Static) me).type.getName() : String.valueOf(me);
    }

    // ---- What goes out ----

    private static boolean isPlain(Object o) { return o instanceof Boolean || o instanceof Character || o instanceof Byte || o instanceof Short || o instanceof Integer || o instanceof Long || o instanceof Float || o instanceof Double; }

    /** What is an object with its value in `OleValue`. */
    private static boolean hasValue(Object o) { return o instanceof String || o instanceof Number || o instanceof Date || o instanceof Enum || o.getClass().isArray(); }

    private static Object value(Object o) {
        if (o == null || o instanceof Boolean || o instanceof String || o instanceof Double) return o;
        if (o instanceof Character) return (long) (Character) o;
        if (o instanceof Enum) return ((Enum<?>) o).name();
        if (o instanceof Date) return new Agent.Moment(ChronoUnit.MILLIS.between(ZERO, LocalDateTime.ofInstant(new Date(((Date) o).getTime()).toInstant(), ZoneId.systemDefault())) / 86400000.0);
        // As it is written, and not with a tail of decimals.
        if (o instanceof Float || o instanceof BigDecimal) return Double.parseDouble(o.toString());
        if (o instanceof Number) return ((Number) o).longValue();
        if (o.getClass().isArray()) {
            List<Object> all = new ArrayList<>();
            for (int i = 0; i < Array.getLength(o); i++) {
                Object v = Array.get(o, i);
                all.add(v == null || isPlain(v) || hasValue(v) ? value(v) : v.toString());
            }
            return all;
        }
        return o.toString();
    }

    private static final LocalDateTime ZERO = LocalDateTime.of(1899, 12, 30, 0, 0);

    private static List<Object> give(Object v, boolean nothing) {
        if (nothing) return Arrays.asList(PLAIN, null);
        if (v == null) return Arrays.asList(NOTHING, null);
        return isPlain(v) ? Arrays.asList(PLAIN, value(v)) : kept(v);
    }

    private static List<Object> get(Object me, String name, List<Object> args) throws Exception {
        if (me instanceof Space) {
            Object has = ((Space) me).has.get(name);
            if (has == null) throw new Stop(UNKNOWN);
            if (!args.isEmpty()) throw new Stop(COUNT);
            return kept(has);
        }
        Object self = me instanceof Static ? null : me;
        if (self != null && args.isEmpty()) {
            if (name.equalsIgnoreCase("OleValue") && hasValue(me)) return Arrays.asList(PLAIN, value(me));
            if (name.equalsIgnoreCase("JavaClassName")) return Arrays.asList(PLAIN, me.getClass().getSimpleName());
            if (name.equalsIgnoreCase("JavaFullClassName")) return Arrays.asList(PLAIN, me.getClass().getName());
            if (name.equalsIgnoreCase("Length") && me.getClass().isArray()) return Arrays.asList(PLAIN, (long) Array.getLength(me));
        }
        if (self != null && args.size() == 1 && name.equalsIgnoreCase("Items") && me.getClass().isArray()) return give(Array.get(me, (Integer) as(args.get(0), int.class)), false);
        Shape shape = shape(me);
        Executable method = shape.methods.get(name);
        if (method != null) {
            if (method.getParameterCount() != args.size()) method = shape.family.get(name).stream().filter(m -> m.getParameterCount() == args.size()).findFirst().orElseThrow(() -> new Stop(COUNT));
            Object[] given = new Object[args.size()];
            for (int i = 0; i < given.length; i++) given[i] = as(args.get(i), method.getParameterTypes()[i]);
            if (method instanceof Constructor) return give(((Constructor<?>) method).newInstance(given), false);
            Method m = reached((Method) method, me);
            return give(m.invoke(self, given), m.getReturnType() == void.class);
        }
        Field f = shape.fields.get(name);
        if (f != null && args.isEmpty()) {
            if (!Modifier.isPublic(f.getModifiers()) || !Modifier.isPublic(f.getDeclaringClass().getModifiers())) f.setAccessible(true);
            return give(f.get(self), false);
        }
        Class<?> inside = shape.types.get(name);
        if (inside != null && args.isEmpty()) return kept(new Static(inside));
        throw new Stop(UNKNOWN);
    }

    /** A method that can be called: what is public in a class that is not, or that its module keeps, is called as a class or an interface that anybody can use has it. */
    private static Method reached(Method m, Object me) {
        try {
            m.setAccessible(true);
            return m;
        } catch (RuntimeException e) {
            Deque<Class<?>> all = new ArrayDeque<>();
            for (Class<?> b = me.getClass(); b != null; b = b.getSuperclass()) all.add(b);
            while (!all.isEmpty()) {
                Class<?> c = all.poll();
                all.addAll(Arrays.asList(c.getInterfaces()));
                if (!Modifier.isPublic(c.getModifiers())) continue;
                try {
                    Method other = c.getMethod(m.getName(), m.getParameterTypes());
                    other.setAccessible(true);
                    return other;
                } catch (NoSuchMethodException | RuntimeException next) {
                    // Not this one.
                }
            }
            throw e;
        }
    }

    /** The last one is the value. */
    private static void put(Object me, String name, List<Object> args) throws Exception {
        if (me instanceof Space) throw new Stop(((Space) me).has.containsKey(name) ? READ_ONLY : UNKNOWN);
        Object value = args.get(args.size() - 1);
        if (args.size() == 2 && name.equalsIgnoreCase("Items") && me.getClass().isArray()) {
            Array.set(me, (Integer) as(args.get(0), int.class), as(value, me.getClass().getComponentType()));
            return;
        }
        Shape shape = shape(me);
        Field f = shape.fields.get(name);
        if (f == null) throw new Stop(shape.methods.containsKey(name) || shape.types.containsKey(name) ? READ_ONLY : UNKNOWN);
        if (args.size() != 1) throw new Stop(COUNT);
        if (Modifier.isFinal(f.getModifiers())) throw new Stop(READ_ONLY);
        if (!Modifier.isPublic(f.getModifiers()) || !Modifier.isPublic(f.getDeclaringClass().getModifiers())) f.setAccessible(true);
        f.set(me instanceof Static ? null : me, as(value, f.getType()));
    }

    // ---- What comes in ----

    private static final Map<Class<?>, Class<?>> BOXES = new HashMap<>();
    static {
        Class<?>[] all = {boolean.class, Boolean.class, char.class, Character.class, byte.class, Byte.class, short.class, Short.class, int.class, Integer.class, long.class, Long.class, float.class, Float.class, double.class, Double.class};
        for (int i = 0; i < all.length; i += 2) BOXES.put(all[i], all[i + 1]);
    }

    private static Object as(Object v, Class<?> declared) {
        Class<?> to = BOXES.getOrDefault(declared, declared);
        if (v == null) return declared.isPrimitive() ? Array.get(Array.newInstance(declared, 1), 0) : null;
        if (v instanceof Space || v instanceof Static) throw new Stop(KIND);
        // The numbers of the scripts are the plain ones of Java, and not the long ones, for what takes anything.
        if (v instanceof Long && to.isAssignableFrom(Integer.class) && (Long) v == ((Long) v).intValue()) return ((Long) v).intValue();
        if (v instanceof List && !to.isArray()) {
            List<Object> all = new ArrayList<>();
            for (Object x : (List<?>) v) all.add(as(x, Object.class));
            if (to.isInstance(all)) return all;
            throw new Stop(KIND);
        }
        if (to.isInstance(v)) return v;
        try {
            if (to.isArray() && v instanceof List) {
                List<?> from = (List<?>) v;
                Object made = Array.newInstance(to.getComponentType(), from.size());
                for (int i = 0; i < from.size(); i++) Array.set(made, i, as(from.get(i), to.getComponentType()));
                return made;
            }
            if (to == String.class && (isPlain(v) || v instanceof Number)) return v instanceof Double ? new BigDecimal((Double) v).stripTrailingZeros().scale() <= 0 ? new BigDecimal((Double) v).toPlainString() : v.toString() : v.toString();
            if (to == Boolean.class) {
                if (v instanceof Number) return ((Number) v).doubleValue() != 0;
                if ("true".equalsIgnoreCase(v.toString()) || "false".equalsIgnoreCase(v.toString())) return Boolean.valueOf(v.toString());
                throw new Stop(KIND);
            }
            if (to == Character.class) return v instanceof String && ((String) v).length() == 1 ? ((String) v).charAt(0) : (char) decimal(v).intValueExact();
            if (to.isEnum()) {
                for (Object e : to.getEnumConstants()) if (v instanceof Long ? ((Enum<?>) e).ordinal() == (Long) v : ((Enum<?>) e).name().equalsIgnoreCase(v.toString())) return e;
                throw new Stop(KIND);
            }
            if (to == Date.class && v instanceof Number) return Date.from(ZERO.plus(Math.round(((Number) v).doubleValue() * 86400000), ChronoUnit.MILLIS).atZone(ZoneId.systemDefault()).toInstant());
            if (Number.class.isAssignableFrom(to)) {
                BigDecimal n = decimal(v);
                if (to == Double.class) return n.doubleValue();
                if (to == Float.class) return n.floatValue();
                if (to == BigDecimal.class) return n;
                BigInteger whole = n.setScale(0, java.math.RoundingMode.HALF_EVEN).toBigIntegerExact();
                if (to == BigInteger.class) return whole;
                if (to == Long.class) return whole.longValueExact();
                if (to == Integer.class) return whole.intValueExact();
                if (to == Short.class) return whole.shortValueExact();
                if (to == Byte.class) return whole.byteValueExact();
            }
        } catch (ArithmeticException | NumberFormatException e) {
            throw new Stop(KIND);
        }
        throw new Stop(KIND);
    }

    private static BigDecimal decimal(Object v) {
        if (v instanceof Boolean) return (Boolean) v ? BigDecimal.ONE : BigDecimal.ZERO;
        if (v instanceof Character) return BigDecimal.valueOf((Character) v);
        return new BigDecimal(v.toString().trim());
    }
}
