// Roastery.exe: opens Roastery.jar with the Java of this computer, inside of its own process. That way it has a name of its own, and it is not one more javaw.exe.
using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("Roastery")]
[assembly: AssemblyDescription("Example application of OpenGUITest")]
[assembly: AssemblyProduct("OpenGUITest")]

static class Launcher {
    [StructLayout(LayoutKind.Sequential)] struct Option { public IntPtr Text, Extra; }
    [StructLayout(LayoutKind.Sequential)] struct Arguments { public int Version, Count; public IntPtr Options; public byte Ignore; }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr LoadLibraryEx(string file, IntPtr none, uint how);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool SetDllDirectory(string folder);
    [DllImport("kernel32.dll", CharSet = CharSet.Ansi)] static extern IntPtr GetProcAddress(IntPtr library, string name);
    [DllImport("shcore.dll")] static extern int SetProcessDpiAwareness(int how);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int Create(out IntPtr vm, out IntPtr env, ref Arguments a);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr FindClass(IntPtr env, [MarshalAs(UnmanagedType.LPStr)] string name);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr GetMethod(IntPtr env, IntPtr type, [MarshalAs(UnmanagedType.LPStr)] string name, [MarshalAs(UnmanagedType.LPStr)] string signature);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate IntPtr NewArray(IntPtr env, int length, IntPtr type, IntPtr first);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate void Call(IntPtr env, IntPtr type, IntPtr method, ref IntPtr argument);
    [UnmanagedFunctionPointer(CallingConvention.StdCall)] delegate int Destroy(IntPtr vm);

    // Positions of the functions in the tables of JNI, that are always the same.
    const int FIND_CLASS = 6, GET_STATIC_METHOD = 113, CALL_STATIC_VOID = 143, NEW_OBJECT_ARRAY = 172, DESTROY = 3;

    static T Of<T>(IntPtr table, int position) where T : class {
        return Marshal.GetDelegateForFunctionPointer(Marshal.ReadIntPtr(Marshal.ReadIntPtr(table), position * IntPtr.Size), typeof(T)) as T;
    }

    // Where Java may be: what its variable says, the PATH, what it left in the registry, and the folders of the best known ones.
    static IEnumerable<string> Homes() {
        yield return Environment.GetEnvironmentVariable("JAVA_HOME");
        foreach (var folder in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';')) if (folder.TrimEnd('\\').EndsWith("\\bin", StringComparison.OrdinalIgnoreCase)) yield return folder.TrimEnd('\\').Substring(0, folder.TrimEnd('\\').Length - 4);
        foreach (var kind in new[] { "JDK", "JRE", "Java Runtime Environment", "Java Development Kit" }) {
            var version = Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\JavaSoft\" + kind, "CurrentVersion", null) as string;
            if (version != null) yield return Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\JavaSoft\" + kind + "\\" + version, "JavaHome", null) as string;
        }
        foreach (var maker in new[] { "Java", "Eclipse Adoptium", "Microsoft", "Zulu", "Amazon Corretto", "BellSoft" }) {
            var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), maker);
            if (Directory.Exists(folder)) foreach (var home in Directory.GetDirectories(folder)) yield return home;
        }
    }

    static IntPtr Java() {
        foreach (var home in Homes()) {
            if (string.IsNullOrEmpty(home)) continue;
            foreach (var part in new[] { @"bin\server\jvm.dll", @"jre\bin\server\jvm.dll" }) {
                string file;
                try { file = Path.Combine(home.Trim('"'), part); } catch (ArgumentException) { continue; }
                // It needs those of Visual C++, that Java has in its bin: in a Windows that has just been installed they are nowhere else.
                if (File.Exists(file)) SetDllDirectory(Path.GetDirectoryName(Path.GetDirectoryName(file)));
                // One of 32 bits does not go in here: another one is looked for.
                var library = File.Exists(file) ? LoadLibraryEx(file, IntPtr.Zero, 8) : IntPtr.Zero;
                if (library != IntPtr.Zero) return library;
            }
        }
        return IntPtr.Zero;
    }

    static int Fail(string what) {
        MessageBox.Show(what, "Roastery", MessageBoxButtons.OK, MessageBoxIcon.Error);
        return 1;
    }

    [STAThread]
    static int Main() {
        // As java.exe: it knows about screens at more than 100 %. Before Windows 8.1 there is only the other way.
        try { SetProcessDpiAwareness(2); } catch (DllNotFoundException) { SetProcessDPIAware(); }
        var jar = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "Roastery.jar");
        if (!File.Exists(jar)) return Fail("Roastery.jar is not here: build.ps1 makes it, with a JDK.");
        var library = Java();
        if (library == IntPtr.Zero) return Fail("This example needs Java, of 64 bits and from the version 8 on, and it is not in this computer.");
        float scale;
        using (var g = System.Drawing.Graphics.FromHwnd(IntPtr.Zero)) scale = g.DpiX / 96;
        // The program grows by itself in a screen at more than 100 %, and one unit of Java is one pixel: TestComplete does not reach the controls when they are not the same.
        var given = new[] { "-Djava.class.path=" + jar, "-Dsun.java2d.uiScale=1", "-Droastery.scale=" + scale.ToString(System.Globalization.CultureInfo.InvariantCulture) };
        int size = Marshal.SizeOf(typeof(Option));
        var options = Marshal.AllocHGlobal(size * given.Length);
        for (int i = 0; i < given.Length; i++) Marshal.StructureToPtr(new Option { Text = Marshal.StringToHGlobalAnsi(given[i]) }, options + size * i, false);
        var a = new Arguments { Version = 0x00010008, Count = given.Length, Options = options };
        IntPtr vm, env;
        var create = (Create)Marshal.GetDelegateForFunctionPointer(GetProcAddress(library, "JNI_CreateJavaVM"), typeof(Create));
        if (create(out vm, out env, ref a) != 0) return Fail("Java could not begin.");
        var find = Of<FindClass>(env, FIND_CLASS);
        var type = find(env, "Roastery");
        if (type == IntPtr.Zero) return Fail("Roastery.jar is not right.");
        var arguments = Of<NewArray>(env, NEW_OBJECT_ARRAY)(env, 0, find(env, "java/lang/String"), IntPtr.Zero);
        Of<Call>(env, CALL_STATIC_VOID)(env, type, Of<GetMethod>(env, GET_STATIC_METHOD)(env, type, "main", "([Ljava/lang/String;)V"), ref arguments);
        // Until its windows are closed.
        return Of<Destroy>(vm, DESTROY)(vm);
    }
}
