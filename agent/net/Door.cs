// The way into a program of .NET that is open: the runner makes the program load this library and call Open, and from then on it asks by a pipe for what `Bridge` knows to do, with the controls of
// the program. All is done in the thread of the window, as the program itself does. It is compiled with the .NET Framework, and the modern one takes it as it is.
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Pipes;
using System.Linq;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using System.Threading;

namespace OpenGUITest
{
    public static class Door
    {
        // How to do something in the thread of the window that each thing comes from.
        static readonly Dictionary<int, Action<Action>> homes = new Dictionary<int, Action<Action>>();

        // What was begun without waiting for its end, by its number. Only the thread that attends uses it.
        static readonly Dictionary<int, Begun> begun = new Dictionary<int, Begun>();
        static int calls;
        // What nobody needs any more, but may be of a call that has just begun: the runner forgets the control at once.
        static readonly List<int> unneeded = new List<int>();

        sealed class Begun { public object[] Answer; public readonly ManualResetEvent Done = new ManualResetEvent(false); }

        sealed class Away : Exception { public Away(string why) : base(why) { } }

        // Called by the runner. It ends at once: who answers is another thread, that does not prevent the program from ending.
        public static int Open(string pipe)
        {
            Thread t = new Thread(() => Attend(pipe));
            t.IsBackground = true;
            t.Name = "OpenGUITest";
            t.Start();
            return 1;
        }

        static void Attend(string name)
        {
            try
            {
                using (NamedPipeClientStream pipe = new NamedPipeClientStream(".", name, PipeDirection.InOut))
                {
                    pipe.Connect(10000);
                    BinaryReader r = new BinaryReader(pipe, Encoding.UTF8);
                    while (true)
                    {
                        byte[] body = r.ReadBytes(r.ReadInt32());
                        object[] asked = (object[])Read(new BinaryReader(new MemoryStream(body), Encoding.UTF8));
                        object[] answer;
                        try { answer = new object[] { "ok", Do(asked) }; }
                        catch (Away e) { answer = new object[] { "error", e.Message }; }
                        catch (Exception e) { answer = new object[] { "error", (e.InnerException ?? e).Message }; }
                        MemoryStream said = new MemoryStream();
                        Write(new BinaryWriter(said, Encoding.UTF8), answer);
                        byte[] all = BitConverter.GetBytes((int)said.Length).Concat(said.ToArray()).ToArray();
                        pipe.Write(all, 0, all.Length);
                        pipe.Flush();
                    }
                }
            }
            // The runner has gone.
            catch (Exception) { }
        }

        static object Do(object[] asked)
        {
            if ((string)asked[0] == "find")
            {
                IntPtr window = new IntPtr(Convert.ToInt64(asked[1]));
                int[] id = ((object[])asked[2]).Select(Convert.ToInt32).ToArray();
                Action<Action> home;
                object found = null;
                if ((string)asked[3] == "WPF") found = InWpf(window, id, out home);
                else found = InForms(window, out home);
                return found == null ? 0 : Known(found, home);
            }
            if ((string)asked[0] == "ended")
            {
                // Whether it has ended and, then only once, what it gave.
                int which = Convert.ToInt32(asked[1]);
                Begun call = begun[which];
                if (!call.Done.WaitOne(0)) return new object[] { false };
                begun.Remove(which);
                return new object[] { true, call.Answer };
            }
            int what = Convert.ToInt32(asked[1]), of = Convert.ToInt32(asked[2]);
            bool busy = begun.Values.Any(c => !c.Done.WaitOne(0));
            if (!busy && unneeded.Count > 0)
            {
                foreach (int n in unneeded) Forget(n);
                unneeded.Clear();
            }
            if (what == 1 && busy)
            {
                unneeded.Add(of);
                return new object[] { 0, null, null, false };
            }
            Action<Action> own;
            lock (homes) homes.TryGetValue(of, out own);
            if (what == 1) lock (homes) homes.Remove(of);
            bool look = (string)asked[0] == "look";
            string named = look ? "" : (string)asked[3], marks = look ? "" : (string)asked[4];
            object[] result = null;
            int before = 0, after = 0;
            Action act = () =>
            {
                before = Bridge.Last;
                if (look) { result = Bridge.Look(of); after = Bridge.Last; return; }
                object args = asked[5], value, back;
                Bridge.Acted = false;
                int how = Bridge.Ask(what, of, named, marks, ref args, out value, out back);
                after = Bridge.Last;
                result = new object[] { how, value, back, Bridge.Acted };
            };
            if ((string)asked[0] == "begin" && own != null)
            {
                Begun call = new Begun();
                ManualResetEvent started = new ManualResetEvent(false);
                own(() =>
                {
                    started.Set();
                    try { act(); lock (homes) for (int i = before + 1; i <= after; i++) homes[i] = own; call.Answer = result; }
                    catch (Exception e) { call.Answer = new object[] { -1, e.Message, null, true }; }
                    call.Done.Set();
                });
                // Until it has begun, the program still looks as if it had nothing to do.
                started.WaitOne(5000);
                begun[++calls] = call;
                return calls;
            }
            if ((string)asked[0] == "begin")
            {
                // Without a thread of its own it is done here, and it has already ended.
                Begun call = new Begun();
                try { act(); call.Answer = result; }
                catch (Exception e) { call.Answer = new object[] { -1, e.Message, null, true }; }
                call.Done.Set();
                begun[++calls] = call;
                return calls;
            }
            if (own == null || what == 1) act();
            else if (!Within(own, act)) return look ? new object[0] : new object[] { 0, null, null, true };
            // What it gives is of the same window.
            lock (homes) for (int i = before + 1; i <= after; i++) homes[i] = own;
            return result;
        }

        static void Forget(int n)
        {
            object args = new object[0], value, back;
            lock (homes) homes.Remove(n);
            Bridge.Ask(1, n, "", "", ref args, out value, out back);
        }

        static int Known(object o, Action<Action> home)
        {
            int n = Bridge.Keep(o);
            lock (homes) homes[n] = home;
            return n;
        }

        // Does it in the thread of the window. It is false when it has not ended, but the window attends to other things: it has opened a dialog, that waits for its answer.
        static bool Within(Action<Action> home, Action act)
        {
            Exception wrong = null;
            ManualResetEvent done = new ManualResetEvent(false);
            home(() => { try { act(); } catch (Exception e) { wrong = e; } done.Set(); });
            DateTime begun = DateTime.UtcNow;
            while (!done.WaitOne(300))
            {
                ManualResetEvent other = new ManualResetEvent(false);
                home(() => other.Set());
                // It may have ended just then.
                if (WaitHandle.WaitAny(new WaitHandle[] { done, other }, 1000) == 1 && !done.WaitOne(50)) return false;
                if ((DateTime.UtcNow - begun).TotalSeconds > 60) throw new Away("the application does not attend");
            }
            if (wrong != null) throw new Away(wrong.Message);
            return true;
        }

        // Each one apart, because the libraries that they use are loaded when they are called: a program may have only one of them.
        [MethodImpl(MethodImplOptions.NoInlining)]
        static object InForms(IntPtr window, out Action<Action> home)
        {
            System.Windows.Forms.Control c = System.Windows.Forms.Control.FromHandle(window);
            home = null;
            if (c == null) return null;
            home = a => c.BeginInvoke(a);
            return c;
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        static object InWpf(IntPtr window, int[] id, out Action<Action> home)
        {
            System.Windows.Interop.HwndSource source = null;
            home = null;
            // Its table is of each thread: it is asked in all of them.
            foreach (System.Windows.PresentationSource s in Sources())
            {
                System.Windows.Interop.HwndSource h = s as System.Windows.Interop.HwndSource;
                if (h != null && !h.IsDisposed && h.Handle == window) source = h;
            }
            if (source == null) return null;
            System.Windows.Threading.Dispatcher thread = source.Dispatcher;
            home = a => thread.BeginInvoke(a);
            object found = null;
            Within(home, () => found = Search(source.RootVisual, id));
            return found;
        }

        [MethodImpl(MethodImplOptions.NoInlining)]
        static IEnumerable<System.Windows.PresentationSource> Sources()
        {
            // CurrentSources is of the thread that asks, but the list is one for all.
            System.Collections.IEnumerable all = System.Windows.PresentationSource.CurrentSources;
            List<System.Windows.PresentationSource> known = new List<System.Windows.PresentationSource>();
            foreach (object s in all) known.Add((System.Windows.PresentationSource)s);
            if (known.Count > 0) return known;
            FieldInfo list = typeof(System.Windows.PresentationSource).GetFields(BindingFlags.NonPublic | BindingFlags.Static).FirstOrDefault(f => f.Name.IndexOf("sources", StringComparison.OrdinalIgnoreCase) >= 0);
            if (list == null) return known;
            foreach (object s in (System.Collections.IEnumerable)list.GetValue(null))
            {
                WeakReference w = s as WeakReference;
                System.Windows.PresentationSource p = (w != null ? w.Target : s) as System.Windows.PresentationSource;
                if (p != null) known.Add(p);
            }
            return known;
        }

        // The last number of what the accessibility calls it by is that of its peer, that exists since it was looked at.
        [MethodImpl(MethodImplOptions.NoInlining)]
        static object Search(System.Windows.DependencyObject at, int[] id)
        {
            if (at == null) return null;
            System.Windows.UIElement e = at as System.Windows.UIElement;
            System.Windows.Automation.Peers.AutomationPeer peer = e != null ? System.Windows.Automation.Peers.UIElementAutomationPeer.FromElement(e) : null;
            if (peer != null && id.Length > 0 && (peer.GetHashCode() == id[id.Length - 1] || peer.EventsSource != null && peer.EventsSource.GetHashCode() == id[id.Length - 1])) return e;
            for (int i = 0, n = System.Windows.Media.VisualTreeHelper.GetChildrenCount(at); i < n; i++)
            {
                object found = Search(System.Windows.Media.VisualTreeHelper.GetChild(at, i), id);
                if (found != null) return found;
            }
            return null;
        }

        // The values, as `agent.rs` of the runner writes them.
        static object Read(BinaryReader r)
        {
            switch (r.ReadByte())
            {
                case 1: long n = r.ReadInt64(); return n >= int.MinValue && n <= int.MaxValue ? (object)(int)n : n;
                case 2: return r.ReadDouble();
                case 3: return r.ReadByte() != 0;
                case 4: return Encoding.UTF8.GetString(r.ReadBytes(r.ReadInt32()));
                case 5: return r.ReadInt32();
                case 6: object[] all = new object[r.ReadInt32()]; for (int i = 0; i < all.Length; i++) all[i] = Read(r); return all;
                case 7: return DateTime.FromOADate(r.ReadDouble());
                default: return null;
            }
        }

        static void Write(BinaryWriter w, object v)
        {
            if (v == null) { w.Write((byte)0); return; }
            Array all = v as Array;
            if (all != null) { w.Write((byte)6); w.Write(all.Length); foreach (object o in all) Write(w, o); return; }
            if (v is bool) { w.Write((byte)3); w.Write((bool)v ? (byte)1 : (byte)0); return; }
            if (v is DateTime) { DateTime d = (DateTime)v; w.Write((byte)7); w.Write(d.Year < 100 ? 0.0 : d.ToOADate()); return; }
            if (v is float || v is double || v is decimal || v is ulong) { w.Write((byte)2); w.Write(Convert.ToDouble(v)); return; }
            if (v is sbyte || v is byte || v is short || v is ushort || v is int || v is uint || v is long || v is char) { w.Write((byte)1); w.Write(v is char ? (long)(char)v : Convert.ToInt64(v)); return; }
            byte[] text = Encoding.UTF8.GetBytes(v.ToString());
            w.Write((byte)4);
            w.Write(text.Length);
            w.Write(text);
        }
    }
}
