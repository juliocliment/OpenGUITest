# Reference: agent-java

`agent.jar`: what is loaded in the programs of Java. `Agent` has all of JavaFX and what is common, `Swing` has what is of Swing and AWT, and `Swt`, what is of SWT: here is what each one has inside, by its parts.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand.

## Agent.java

What the runner loads inside of a program with JavaFX, to see its controls and use them. It connects to the pipe that it is given, answers what comes through it with the encoding of `runner/src/agent.rs`, and ends when the runner leaves. Those of Swing and AWT are in `Swing`, and those of SWT in `Swt`. It is compiled for Java 8 and only names the classes of JavaFX and SWT by reflection: they are not in Java itself, but for JavaFX until Java 10.

- `void agentmain(String pipe, Instrumentation i)`
- `void serve(String pipe)`
- `String said(Throwable e)`
- `class Refused extends RuntimeException`: Something that cannot be done, said for whoever reads the log.

**In the thread of JavaFX**

- `List<?> attend(List<?> request) throws Exception`
- `List<?> ended(long which) throws InterruptedException`: Whether it has ended and, then only once, its value and what went wrong.
- `String made() throws Exception`: What its windows are made with, or null when it has none yet. It is looked for among what the program has loaded: asking for a class by its name would start what it does not use. A program may have several: JavaFX goes first and, of the other two, SWT when it has a window of its own that is seen, because one of Swing may only use it to show a web page inside. With SWT, those of Swing and AWT are seen too.
- `boolean opened() throws Exception`
- `void open(Class<?> of, String... names) throws Exception`: From Java 9, what says the window of Windows of each control is closed to others: these packages of the module of a class are opened to this one.
- `Object answer(List<?> q) throws Exception`
- `Object common(String what, Object o, List<?> q) throws Exception`: What is asked in the same way to any object.

**The objects, by their number**

- `synchronized Handle number(Object o)`
- `synchronized Object held(Handle given)`
- `Object object(Object given)`
- `class Handle`
- `boolean isA(Object o, String type)`
- `boolean isControl(Object o, String name)`

**The tree, as TestComplete shows it**

- `List<Object> all(Object from) throws Exception`: The windows with their scenes and, inside, only the controls: a container or a drawing is not there, and what it has inside goes up to the control that contains it. Each one: number, position in this list of the one that contains it (-1 when it is a window), class, id, text, how many of its class come before it in the same place, whether it is visible, and whether all that contains it is too.
- `List<Object> look() throws Exception`: All of it, each one with what `describe` says of it.
- `Object focused() throws Exception`: The control that has the keyboard, in the window that has it.
- `void put(Object o, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception`
- `void below(Object o, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception`
- `void through(Object n, int parent, boolean shown, Map<String, Integer> count, List<Object> out) throws Exception`
- `String caption(Object o)`
- `List<Object> windows() throws Exception`: Public from Java 9; in Java 8, with another name.
- `boolean there(Object o)`: Whether it is in a window that is open, although it may not be seen.
- `boolean shown(Object o)`: Whether it and all that contains it are visible, in a window that is open.
- `List<?> describe(Object o) throws Exception`: The window of Windows; where it is in its scene and the size of the scene, in the units of JavaFX; whether it is seen, enabled and with the focus; and whether it is itself a window.
- `long handle(Object w) throws Exception`
- `Object hidden(Object o, String name) throws Exception`: A method that is not public.

**The mouse**

- `Object mouse(Object o, List<?> q) throws Exception`: What a button does at a point of the scene, the left one or the right one: so many times, with Shift, Ctrl and Alt (1, 2, 4), and moving it so much before it is released; no times is only to be there. It goes in where JavaFX receives what the real mouse does, that finds which control is there and counts the clicks. Messages of Windows do not do for this: JavaFX asks which buttons are down to Windows itself, that only knows the real ones.
- `void send(Object scene, String what, double x, double y, int times, int keys, boolean pressed, boolean right)`

**What each kind of control has**

- `String text(Object o)`
- `Object write(Object o, String text)`
- `Long state(Object o)`
- `List<Object> items(Object o)`
- `Long chosen(Object o)`
- `Object item(Object o)`: What is chosen, as a test would say it: by its text or, when that is not of the item but of the object of Java, by its position. In a tree, the path.
- `Object cellChosen(Object o)`
- `Object select(Object o, int i)`
- `List<Object> cells(Object o)`: The cells that are drawn now, that are fewer than the items. Those of a list inside another are not of this one.
- `void gather(Object o, String type, List<Object> out)`
- `Object cell(Object o, int index, int column)`: The cell of an item or, in a table, the one of that column in its row; once it is drawn: until then, nothing.
- `Handle row(Object o, int index)`
- `boolean inside(Object cell, Object list)`: Whether the middle of a cell is in the part of its list that is seen.
- `Object row(Object tree, List<?> path, Boolean open)`: The row of a tree at the end of a path of texts, unfolding what is before. When it is asked for, it is left folded or not.
- `List<?> table(Object o)`: The texts of the header and those of the rows.

**The menus**

- `Object menu(Object o, boolean bar) throws Exception`: That of a bar or, when it is not asked for, the one that is open and, if none is, the own one of a control. Nothing when there is none.
- `boolean within(Object w)`: Whether an open menu has come out of an entry of another one.
- `List<Object> entries(Object menu)`: Those of a menu that are not hidden.
- `List<Object> menuItems(Object menu)`: Each one: number, text, whether it is enabled, checked, one of several, a line, and whether it unfolds others.
- `void tell(Object menu, String what) throws Exception`: Tells a menu that it unfolds, or that it folds: some are filled then.
- `Object menuClick(Object menu, List<?> path, Object state) throws Exception`: Chooses an entry by its path, each step a text as it is written, with its `_`, or its position as `[2]`. The menu is not unfolded, but those of the path are told so. With a state, it is only chosen when it has another one.
- `Object menuAt(long handle, double across, double down) throws Exception`: The entry of an open menu at a point of its window, given as a part of its size: the control that has the menu when it is known, whether it is a bar, the path to it, and whether it unfolds others.
- `String step(Object item, Object parent)`: An entry as it is written in a path: by its text or, without one, by its position.
- `List<Object> bars(Object scene) throws Exception`

**Any member of an object**

- `String string(Object o)`
- `boolean truth(Object o)`
- `double real(Object o)`
- `Object call(Object o, String name, Object... a)`: A public method that is known to be there.
- `List<Method> named(Class<?> type, String name, boolean anyCase)`: Those with that name in the classes and interfaces that can be used from outside.
- `Object invoke(Object o, String name, List<?> a, boolean anyCase) throws NoSuchMethodException, InvocationTargetException`
- `Object as(Object v, Class<?> type)`: A value as a parameter of that type, or null when it cannot be.
- `Object member(Object o, String name, List<?> given) throws Exception`: For the scripts: a method by its name or, without parameters, a property as `getName` or `isName`.
- `Object property(Object o, String name) throws Exception`: A property by its name, without doing anything.
- `List<Object> members(Object o)`: All that can be asked to an object: name, kind, class that declares it, type, whether it can be changed, its value (only of the properties), and its parameters.
- `Object change(Object o, String name, Object value) throws Exception`
- `Object result(Object v)`

**Encoding**

- `Object read(ByteBuffer b)`
- `class Moment`: A date, as the days that go from the last but one of 1899.
- `class Writer`

## Classes.java

What `JavaClasses` of the scripts reaches: the classes that the project has chosen in `Java Bridge`, in a Java of its own that the runner opens. It is asked by its standard input, with the encoding of `runner/src/agent.rs`, the same things as `agent/net/Bridge.cs`: each thing that it gives is a number, that comes back when it is no longer needed.

- `class Space`: A package, or all of them: what it has, by its name.
- `class Static`: A class by itself, with what is static, and not the Class that describes it.
- `class Shape`: What the members of a class are called.
- `class Stop extends RuntimeException`
- `void main(String[] args) throws IOException`
- `List<Object> answer(List<?> asked)`
- `Object find(long of)`
- `List<Object> kept(Object o)`
- `String called(String name)`: Letters, numbers and `_`: a name that would begin with it begins with `z`.
- `Object open(List<?> classes, List<?> paths) throws IOException`: Looks for the classes. What cannot be found is said, and the rest goes on.
- `Class<?> named(String name, ClassLoader loader) throws ClassNotFoundException`: One inside of another one may come with a point, as it is written in Java.

**What there is**

- `String signature(Executable m)`
- `Shape shape(Object me)`
- `Shape made(Class<?> c, boolean type)`
- `int depth(Class<?> c, Executable m)`: How far from `Object` is the first class that has it.
- `void number(Shape shape, String name, List<Executable> family)`
- `List<Object> members(Object me)`
- `String told(Object me)`

**What goes out**

- `boolean isPlain(Object o)`
- `boolean hasValue(Object o)`: What is an object with its value in `OleValue`.
- `Object value(Object o)`
- `List<Object> give(Object v, boolean nothing)`
- `List<Object> get(Object me, String name, List<Object> args) throws Exception`
- `Method reached(Method m, Object me)`: A method that can be called: what is public in a class that is not, or that its module keeps, is called as a class or an interface that anybody can use has it.
- `void put(Object me, String name, List<Object> args) throws Exception`: The last one is the value.

**What comes in**

- `Object as(Object v, Class<?> declared)`
- `BigDecimal decimal(Object v)`

## Swing.java

- `Object answer(List<?> q) throws Exception`
- `void later(Runnable r)`

**The tree**

- `List<Object> all(Component from)`: As that of JavaFX: here all that there is in a window is a component.
- `void put(Component c, int parent, Map<String, Integer> count, List<Object> out)`
- `List<Object> look() throws Exception`
- `Object focused()`
- `String name(Component c)`
- `boolean own(Component c)`
- `String said(Component c)`: What it says of itself to who cannot see it: its text or its title.
- `boolean heavy(Component c)`: Whether Windows draws it: a button or a list of AWT.
- `List<?> describe(Component c) throws Exception`
- `boolean blocked(Window w)`: Whether a window waits for another one that is open.
- `long handle(Component c) throws Exception`

**The mouse and the keyboard**

- `Object mouse(Component c, List<?> q)`: Goes in by the window, that finds which control is there, as what comes from Windows.
- `Object press(Component c, boolean right)`: The buttons of AWT look at where the real mouse is before they act: here they are told that they were pressed, as they do themselves afterwards.
- `int held(int keys)`
- `void send(Component w, int what, int keys, int x, int y, int times, boolean menu, int button)`
- `Object key(Component c, int code, String text, int given)`: A key for who has the focus in the window of a control, although another program has that of Windows: `text` is what it writes, if it does.

**What each kind of control has**

- `String string(Object o)`
- `String text(Component c)`
- `Object write(Component c, String text)`
- `Long state(Component c)`
- `List<Object> items(Component c)`
- `String drawn(ListCellRenderer r, JList l, Object item, int i)`: What is seen of an item: who draws it may write something else.
- `String shown(JTree t, Object node)`
- `Long chosen(Component c)`
- `Object item(Component c)`
- `Object select(Component c, int i)`
- `Object cell(Component c, int row, int column)`: Where an item or a cell is in its control, once it is brought into view: left, top, width and height.
- `Object row(Component c, List<?> path, Boolean open)`
- `List<?> table(Component c)`

**The menus**

- `Object menu(Component c, boolean bar)`
- `Object menuOf(Component c)`: For the recording: of whom is the menu of an entry that is seen, whether it is a bar, how it is reached and whether it unfolds more.
- `List<Component> entries(Component menu)`
- `String caption(Component c)`
- `List<Object> menuItems(Component menu)`
- `Object menuClick(Component menu, List<?> path, Object state) throws Exception`

## Swt.java

- `boolean found()`
- `boolean started()`
- `boolean gone(Object o)`
- `boolean look(Class<?> type, long time) throws Exception`: Looks for the display that has a window of its own that is seen. Asking SWT for the usual one would make it.
- `void later(Runnable r) throws InvocationTargetException`
- `void order(Runnable r)`: Something that the program does with what it is told: it may not end until a window is closed, and what goes wrong in it is of the program.
- `Object answer(List<?> q) throws Exception`
- `int number(Object o)`
- `boolean is(Object o, String... names)`
- `boolean has(Object o, int style)`
- `Object[] list(Object o, String name)`
- `String string(Object o, String name)`
- `Object field(Object o, String name)`: Something that is not public, or that SWT gives without a method.
- `int side(Object of, String name)`

**The tree**

- `List<Object> shells(Object d)`: The windows of a display, without those that SWT puts inside of one of AWT, that are not windows by themselves.
- `boolean inside(Object shell)`
- `List<Object> all(Object from)`: As that of JavaFX: here all that there is in a window is a control. The items of a list, of a table or of a menu are not: they have no window. The windows that are hidden are there too. Neither the text nor the position are said, that are those of Windows: instead, the last things are which window it is and the one that has it.
- `void put(Object c, int parent, List<Object> out)`
- `long outer(Object c)`: A tree with columns is inside of another window that SWT makes for it, with its header. The one that contains it, or itself.
- `long window(Object c)`
- `List<Object> look()`
- `Object focused()`
- `List<?> kinds(Object c, List<?> q) throws Exception`: Its classes and, because one of SWT is several controls, which one it is: `org.eclipse.swt.widgets.Button#CHECK`.
- `List<?> describe(Object c)`: SWT gives its measures without the scale of the screen: only the size goes, that is compared with that of its window.

**What each kind of control has**

- `String text(Object c)`
- `Object write(Object c, String text)`
- `int decimals(Object c)`
- `Object value(Object c)`: That of a counter, a slider or a bar. A counter keeps its decimals as a whole number.
- `Object setValue(Object c, double value)`
- `Long state(Object c)`
- `List<Object> rows(Object tree)`: Those of a tree that are unfolded, from the first one.
- `void rows(Object item, List<Object> out)`
- `List<Object> parts(Object c)`: What has an item with a text of its own.
- `List<Object> items(Object c)`
- `Long chosen(Object c)`
- `Object item(Object c)`
- `void tell(Object widget, int what, Object item)`: Tells the program that something has happened in a control, as SWT does. What is changed by a method is only known by who changes it.
- `Object select(Object c, int i)`
- `Object cell(Object c, int row, int column)`: Where an item or a cell is in its control, once it is brought into view: left, top, width and height, without the border.
- `Object row(Object tree, List<?> path, Boolean open)`
- `void unfold(Object tree, Object item, boolean open)`: The program is told before, as when somebody does it: many fill an item then.
- `List<?> table(Object c)`

**The menus**

- `Object menu(Object c, boolean bar)`
- `Object root(Object menu)`
- `String plain(String text)`: `Open` of `&Open\tCtrl+O`, as Windows shows it.
- `Object unfolds(Object o)`: What an entry unfolds, or a menu itself.
- `List<Object> entries(Object o)`
- `List<Object> menuItems(Object menu)`
- `Object menuClick(Object menu, List<?> path, Object state)`
- `Agent.Refused refused(List<Object> open, String why)`
- `void fold(List<Object> open)`
- `void press(Object item)`: What SWT does when Windows says that an entry has been chosen.
