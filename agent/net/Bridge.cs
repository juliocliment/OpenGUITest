// What `dotNET` of the scripts reaches: the types of the libraries of .NET, with the names that TestComplete gives them. The runner loads it and calls Ask; each thing that it is given is a
// number, that it gives back when it no longer needs it. It is compiled by build.rs, with the compiler that Windows has: that is why it is of C# 5.
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;

namespace OpenGUITest
{
    public static class Bridge
    {
        [UnmanagedFunctionPointer(CallingConvention.StdCall)]
        delegate int Asked(int what, int of, [MarshalAs(UnmanagedType.LPWStr)] string name, [MarshalAs(UnmanagedType.LPWStr)] string marks, ref object args, out object result, out object back);

        // How it ended, as `net.rs` knows it.
        const int Plain = 0, Thing = 1, Nothing = 2, Unknown = 10, Count = 11, Kind = 12, ArrayKind = 13, Thrown = 14, ReadOnly = 15;
        const BindingFlags All = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static | BindingFlags.FlattenHierarchy;
        const BindingFlags OfType = BindingFlags.Public | BindingFlags.Static | BindingFlags.FlattenHierarchy;

        static readonly Asked asked = Ask;
        static readonly ConcurrentDictionary<int, object> things = new ConcurrentDictionary<int, object>();
        static readonly Dictionary<string, Space> spaces = new Dictionary<string, Space>(StringComparer.OrdinalIgnoreCase);
        static readonly Dictionary<Type, Shape>[] shapes = { new Dictionary<Type, Shape>(), new Dictionary<Type, Shape>() };
        static int last;

        sealed class Space { public string Name; public Dictionary<string, Type> Types = new Dictionary<string, Type>(StringComparer.OrdinalIgnoreCase); public List<string> Names = new List<string>(); }

        // A type by itself, with what is static, and not the System.Type that describes it.
        sealed class Static { public Type Type; }

        sealed class Stop : Exception { public int Code; public Stop(int code) { Code = code; } }

        // What the members of a type are called.
        sealed class Shape
        {
            public Dictionary<string, MethodBase> Methods = new Dictionary<string, MethodBase>(StringComparer.OrdinalIgnoreCase);
            public Dictionary<string, List<MethodBase>> Families = new Dictionary<string, List<MethodBase>>(StringComparer.OrdinalIgnoreCase);
            public Dictionary<string, List<MethodBase>> Of = new Dictionary<string, List<MethodBase>>(StringComparer.OrdinalIgnoreCase);
            public Dictionary<string, List<PropertyInfo>> Properties = new Dictionary<string, List<PropertyInfo>>(StringComparer.OrdinalIgnoreCase);
            public Dictionary<string, FieldInfo> Fields = new Dictionary<string, FieldInfo>(StringComparer.OrdinalIgnoreCase);
            public List<string> Names = new List<string>();
        }

        // The runner gives the place where it wants the address of Ask.
        public static int Start(string place)
        {
            Marshal.WriteIntPtr(new IntPtr(long.Parse(place, CultureInfo.InvariantCulture)), Marshal.GetFunctionPointerForDelegate(asked));
            return 1;
        }

        internal static int Ask(int what, int of, string name, string marks, ref object args, out object result, out object back)
        {
            result = back = null;
            try
            {
                object[] given = args as object[] ?? new object[0];
                object me;
                switch (what)
                {
                    case 0: return Open(given, out result);
                    case 1: object gone; things.TryRemove(of, out gone); return Plain;
                    case 2: result = Told(Find(of)); return Plain;
                    case 3: result = Members(Find(of)); return Plain;
                }
                me = Find(of);
                given = given.Zip(Marks(marks, given.Length), (v, m) => m > 0 ? Find(m) : v).ToArray();
                if (what == 5) { Put(me, name, given); return Plain; }
                return Get(me, name, given, out result, out back);
            }
            catch (Stop s) { result = name; return s.Code; }
            catch (TargetInvocationException e) { result = Said(e.InnerException ?? e); return Thrown; }
            catch (Exception e) { result = Said(e); return Thrown; }
        }

        static IEnumerable<int> Marks(string marks, int count)
        {
            return marks.Length == 0 ? Enumerable.Repeat(0, count) : marks.Split(',').Select(int.Parse);
        }

        static string Said(Exception e) { return e.Source + "\r\n" + e; }

        static object Find(int of)
        {
            object o;
            if (!things.TryGetValue(of, out o)) throw new Stop(Unknown);
            return o;
        }

        static object Kept(object o) { return Keep(o); }

        internal static int Keep(object o) { things[++last] = o; return last; }

        // Whether a method has been called, that may have changed something.
        internal static bool Acted;

        internal static int Last { get { return last; } }

        // Letters, numbers and `_`: a name that would begin with it begins with `z`.
        static string Called(string name)
        {
            StringBuilder b = new StringBuilder(name.Length);
            foreach (char c in name) b.Append(char.IsLetterOrDigit(c) ? c : '_');
            if (b.Length > 0 && b[0] == '_') b[0] = 'z';
            return b.ToString();
        }

        // Reads the libraries; the first one is always that of the basic types. What cannot be read is said, and the rest goes on.
        static int Open(object[] names, out object result)
        {
            List<string> wrong = new List<string>();
            List<Assembly> all = new List<Assembly> { typeof(object).Assembly };
            foreach (string n in names)
            {
                try { all.Add(File.Exists(n) ? Assembly.LoadFrom(n) : Assembly.Load(n)); }
                catch (Exception e) { wrong.Add(n + ": " + e.Message); }
            }
            foreach (Assembly a in all)
            {
                Type[] types;
                try { types = a.GetTypes(); }
                catch (ReflectionTypeLoadException e) { types = e.Types; }
                foreach (Type t in types)
                {
                    if (t == null || t.IsInterface) continue;
                    string space = string.IsNullOrEmpty(t.Namespace) ? "EmptyNamespace" : Called(t.Namespace), name = Called(t.Name);
                    Space s;
                    if (!spaces.TryGetValue(space, out s)) spaces[space] = s = new Space { Name = space };
                    // Two with the same name are told apart as the methods are.
                    string own = name;
                    for (int n = 2; s.Types.ContainsKey(own); n++) own = name + "_" + n;
                    s.Types[own] = t;
                    s.Names.Add(own);
                }
            }
            result = new object[] { Kept(spaces), wrong.Cast<object>().ToArray() };
            return Plain;
        }

        static Shape ShapeOf(object me)
        {
            Static s = me as Static;
            Type t = s != null ? s.Type : me.GetType();
            Shape shape;
            Dictionary<Type, Shape> known = shapes[s != null ? 1 : 0];
            if (known.TryGetValue(t, out shape)) return shape;
            known[t] = shape = new Shape();
            BindingFlags seen = s != null ? OfType : All;
            List<MethodBase> methods = new List<MethodBase>();
            HashSet<string> signatures = new HashSet<string>();
            // Those of an object, also the private ones of what its type comes from: one with the same parameters hides them.
            if (s != null) methods.AddRange(t.GetMethods(seen));
            else for (Type b = t; b != null; b = b.BaseType)
                foreach (MethodInfo m in b.GetMethods(All | BindingFlags.DeclaredOnly)) if (signatures.Add(m.ToString())) methods.Add(m);
            // First those of the farthest type, and of each one, those with less parameters.
            foreach (IGrouping<string, MethodBase> g in methods.GroupBy(m => Called(m.Name), StringComparer.OrdinalIgnoreCase))
                Number(shape, g.Key, g.OrderBy(m => Depth(((MethodInfo)m).GetBaseDefinition().DeclaringType)).ThenBy(m => m.GetParameters().Length).ThenBy(m => m.IsGenericMethodDefinition)
                    .ThenBy(m => string.Join("\u0001", m.GetParameters().Select(p => p.ParameterType.ToString())), StringComparer.Ordinal).ToList());
            // Its constructors are as it has them.
            if (s != null) Number(shape, "zctor", t.GetConstructors().Cast<MethodBase>().ToList());
            foreach (PropertyInfo p in t.GetProperties(seen))
            {
                string name = Called(p.Name);
                List<PropertyInfo> all;
                if (!shape.Properties.TryGetValue(name, out all)) { shape.Properties[name] = all = new List<PropertyInfo>(); if (p.GetAccessors().Length > 0) shape.Names.Add("P" + name + "," + string.Join(",", p.GetIndexParameters().Select(i => i.Name))); }
                all.Add(p);
            }
            foreach (FieldInfo f in t.GetFields(seen))
            {
                string name = Called(f.Name);
                if (!shape.Fields.ContainsKey(name)) { shape.Fields[name] = f; shape.Names.Add("F" + name); }
            }
            return shape;
        }

        static int Depth(Type t) { return t == null || t.BaseType == null ? 0 : 1 + Depth(t.BaseType); }

        static void Number(Shape shape, string name, List<MethodBase> family)
        {
            for (int i = 0; i < family.Count; i++)
            {
                string own = i == 0 ? name : name + "_" + (i + 1);
                shape.Methods[own] = family[i];
                shape.Of[own] = family;
                shape.Names.Add("M" + own + "," + string.Join(",", family[i].GetParameters().Select(p => p.Name)));
            }
        }

        static object Members(object me)
        {
            if (me == (object)spaces) return spaces.Keys.Select(k => (object)("P" + k)).ToArray();
            Space s = me as Space;
            if (s != null) return s.Names.Select(k => (object)("P" + k)).ToArray();
            return ShapeOf(me).Names.Cast<object>().Concat(me is Static ? new object[0] : new object[] { "PClrClassName", "PClrFullClassName" }).Concat(HasValue(me) ? new object[] { "POleValue" } : new object[0]).ToArray();
        }

        // What the inspector shows: the public ones, with the value of the properties, and another number for the objects.
        internal static object[] Look(int of)
        {
            object me = Find(of);
            List<object> all = new List<object>();
            Func<ParameterInfo[], object> named = l => l.Select(p => (object)new object[] { p.Name, p.ParameterType.Name }).ToArray();
            foreach (PropertyInfo p in me.GetType().GetProperties(BindingFlags.Public | BindingFlags.Instance))
            {
                ParameterInfo[] index = p.GetIndexParameters();
                object text = null, number = null;
                if (index.Length == 0 && p.CanRead && p.GetGetMethod() != null)
                    try
                    {
                        object v = p.GetValue(me, null);
                        if (v != null) { text = HasValue(v) && !(v is Array) ? Convert.ToString(v, CultureInfo.InvariantCulture) : v.ToString(); if (!HasValue(v)) number = Keep(v); }
                    }
                    catch (Exception) { }
                all.Add(new object[] { index.Length > 0 ? "indexed" : "property", p.DeclaringType.Name, p.Name, p.PropertyType.Name, text, number, named(index), "" });
            }
            foreach (MethodInfo m in me.GetType().GetMethods(BindingFlags.Public | BindingFlags.Instance))
                if (!m.IsSpecialName) all.Add(new object[] { "method", m.DeclaringType.Name, m.Name, "", null, null, named(m.GetParameters()), m.ReturnType == typeof(void) ? "" : m.ReturnType.Name });
            return all.ToArray();
        }

        static string Told(object me)
        {
            if (me == (object)spaces) return "dotNET";
            Space s = me as Space;
            if (s != null) return s.Name;
            Static t = me as Static;
            return t != null ? t.Type.ToString() : Convert.ToString(me, CultureInfo.CurrentCulture) ?? "";
        }

        // What a script can have as it is.
        static bool HasValue(object o) { return o is string || o is DateTime || o is decimal || o is Enum || o is Array || o.GetType().IsPrimitive && !(o is IntPtr || o is UIntPtr); }

        static object Value(object o)
        {
            if (o is Enum) return o.ToString();
            if (o is char) return (int)(char)o;
            Array a = o as Array;
            if (a != null) return a.Cast<object>().Select(x => x == null ? null : HasValue(x) ? Value(x) : x.ToString()).ToArray();
            return o;
        }

        static int Give(object value, Type declared, out object result)
        {
            result = null;
            if (declared == typeof(void)) return Plain;
            if (value == null || value is DBNull) return Nothing;
            // The plain ones are given as they are, and a text and a date as objects, with their value in OleValue; also a number that is declared as any object.
            if (declared.IsByRef) declared = declared.GetElementType();
            if (declared.IsPrimitive && HasValue(value)) { result = Value(value); return Plain; }
            result = Kept(value);
            return Thing;
        }

        static int Get(object me, string name, object[] args, out object result, out object back)
        {
            result = back = null;
            if (me == (object)spaces)
            {
                Space s;
                if (!spaces.TryGetValue(name, out s)) throw new Stop(Unknown);
                result = Kept(s);
                return Thing;
            }
            Space space = me as Space;
            if (space != null)
            {
                Type t;
                if (!space.Types.TryGetValue(name, out t)) throw new Stop(Unknown);
                result = Kept(new Static { Type = t });
                return Thing;
            }
            object self = me is Static ? null : me;
            if (self != null && args.Length == 0 && name.Equals("OleValue", StringComparison.OrdinalIgnoreCase) && HasValue(me)) { result = Value(me); return Plain; }
            if (self != null && args.Length == 0 && name.Equals("ClrClassName", StringComparison.OrdinalIgnoreCase)) { result = me.GetType().Name; return Plain; }
            if (self != null && args.Length == 0 && name.Equals("ClrFullClassName", StringComparison.OrdinalIgnoreCase)) { result = me.GetType().FullName; return Plain; }
            Shape shape = ShapeOf(me);
            MethodBase method;
            if (shape.Methods.TryGetValue(name, out method))
            {
                method = Fitting(method, shape.Of[name], args.Length);
                object[] now = Converted(method.GetParameters(), args);
                Acted = true;
                ConstructorInfo made = method as ConstructorInfo;
                object done = made != null ? made.Invoke(now) : method.Invoke(self, now);
                ParameterInfo[] all = method.GetParameters();
                // What goes out by its parameters: its place, and then the value.
                List<object> changed = new List<object>();
                for (int i = 0; i < all.Length; i++)
                    if (all[i].ParameterType.IsByRef) { object v; int how = Give(now[i], all[i].ParameterType, out v); changed.Add(new object[] { i, how, v }); }
                if (changed.Count > 0) back = changed.ToArray();
                return Give(done, made != null ? typeof(object) : ((MethodInfo)method).ReturnType, out result);
            }
            List<PropertyInfo> properties;
            if (shape.Properties.TryGetValue(name, out properties))
            {
                PropertyInfo p = properties.FirstOrDefault(x => x.GetIndexParameters().Length == args.Length);
                if (p == null) throw new Stop(Count);
                if (!p.CanRead) throw new Stop(ReadOnly);
                return Give(p.GetValue(self, Converted(p.GetIndexParameters(), args)), p.PropertyType, out result);
            }
            FieldInfo f;
            if (shape.Fields.TryGetValue(name, out f) && args.Length == 0) return Give(f.GetValue(self), f.FieldType, out result);
            throw new Stop(Unknown);
        }

        // The last one is the value.
        static void Put(object me, string name, object[] args)
        {
            object self = me is Static ? null : me, value = args[args.Length - 1];
            Shape shape = me == (object)spaces || me is Space ? new Shape() : ShapeOf(me);
            List<PropertyInfo> properties;
            FieldInfo f;
            if (shape.Properties.TryGetValue(name, out properties))
            {
                PropertyInfo p = properties.FirstOrDefault(x => x.GetIndexParameters().Length == args.Length - 1);
                if (p == null) throw new Stop(Count);
                if (!p.CanWrite) throw new Stop(ReadOnly);
                p.SetValue(self, As(value, p.PropertyType), Converted(p.GetIndexParameters(), args.Take(args.Length - 1).ToArray()));
            }
            else if (shape.Fields.TryGetValue(name, out f))
            {
                if (f.IsInitOnly || f.IsLiteral) throw new Stop(ReadOnly);
                f.SetValue(self, As(value, f.FieldType));
            }
            else throw new Stop(shape.Methods.ContainsKey(name) ? ReadOnly : Unknown);
        }

        // The one that is named or, when it has another number of parameters, the first one that has as many.
        static MethodBase Fitting(MethodBase named, List<MethodBase> family, int count)
        {
            if (named.GetParameters().Length == count) return named;
            MethodBase other = family.FirstOrDefault(m => m.GetParameters().Length == count);
            if (other == null) throw new Stop(Count);
            return other;
        }

        static object[] Converted(ParameterInfo[] all, object[] args)
        {
            return args.Select((a, i) => As(a, all[i].ParameterType)).ToArray();
        }

        static object As(object value, Type to)
        {
            if (to.IsByRef) to = to.GetElementType();
            // A date is a number for what takes anything, as for the scripts.
            if (value is DateTime && to != typeof(DateTime) && !to.IsArray) value = ((DateTime)value).ToOADate();
            if (value == null) return to == typeof(object) ? (object)0 : to.IsValueType && Nullable.GetUnderlyingType(to) == null ? Activator.CreateInstance(to) : null;
            if (to.IsInstanceOfType(value)) return value;
            if (to.IsArray)
            {
                Array from = value as Array;
                if (from == null) throw new Stop(ArrayKind);
                Array made = Array.CreateInstance(to.GetElementType(), from.Length);
                for (int i = 0; i < from.Length; i++) made.SetValue(As(from.GetValue(i), to.GetElementType()), i);
                return made;
            }
            try
            {
                if (to.IsEnum) { string s = value as string; return s != null ? Enum.Parse(to, s, true) : Enum.ToObject(to, Convert.ToInt64(value)); }
                if (to == typeof(DateTime)) { return value is string ? Convert.ChangeType(value, to, CultureInfo.CurrentCulture) : DateTime.FromOADate(Convert.ToDouble(value)); }
                if (to == typeof(IntPtr)) return new IntPtr(Convert.ToInt64(value));
                if (to == typeof(char) && !(value is string)) return (char)Convert.ToInt32(value);
                if (to == typeof(string) && !value.GetType().IsPrimitive && !(value is decimal)) return value;
                if (to.IsPrimitive || to == typeof(decimal) || to == typeof(string)) return Convert.ChangeType(value, to, CultureInfo.CurrentCulture);
            }
            catch (Exception) { throw new Stop(Kind); }
            // What does not fit is said by .NET itself, when it is called.
            return value;
        }
    }
}
