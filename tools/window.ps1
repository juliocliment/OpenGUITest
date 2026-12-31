# Takes a picture of the window of OpenGUITest Studio, even when it is covered, and without taking the focus from anyone.
# It only works with Windows PowerShell 5:
#   $env:OPENGUITEST_STUDIO_BACKGROUND = 1; Start-Process dist\OpenGUITestStudio.exe '<suite.pjs> <test> <step>'
#   powershell.exe -ExecutionPolicy Bypass -File tools\window.ps1 C:\path\picture.png [width height]
# The map of names in an object: $env:OPENGUITEST_STUDIO_INSPECT = '<alias>' before opening it. All the programs, in one of them and on a control: $env:OPENGUITEST_STUDIO_BROWSE = 'javaw/save'. A small window: $env:OPENGUITEST_STUDIO_WINDOW = save, find, about, updates, options, "run options", help, guide, "guide of comparison", "plan values", "take out", fold, names, events, "add events", data, files, xml, images, "images part", invent, table, suite, open, project, item, existing, test, projects, operations or added. The window of the inspector: also
# $env:OPENGUITEST_STUDIO_SPY = 1, and -Title 'OpenGUITest · Inspector'.
# The window of the recording: $env:OPENGUITEST_STUDIO_RECORD = '|one comment|another', with the program that is tested open, and -Title 'OpenGUITest · Recording' (in English).
# With the computer locked the picture comes out empty: open the editor with --graphics=directx.
# With -Process, the one of that process, in case somebody is using another one.
# To click and type there are the tests of src\ui_tests.rs, that do not need a screen.
param([Parameter(Mandatory)][string]$Picture, [int]$Width = 1920, [int]$Height = 1080, [string]$Title = 'OpenGUITest Studio', [int]$Process = 0)
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class W {
 [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
 [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h, out R r);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
 [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
 delegate bool Each(IntPtr h, IntPtr p);
 [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder t, int n);
 public static IntPtr Find(string title, uint process) {
  var found = IntPtr.Zero;
  EnumWindows((h, _) => {
   uint p; GetWindowThreadProcessId(h, out p); var t = new System.Text.StringBuilder(300); GetWindowText(h, t, 300);
   if (!(t.ToString() == title || (title == "OpenGUITest Studio" && (t.ToString().StartsWith("OpenGUITest Studio ") || t.ToString().Contains("· OpenGUITest Studio ")))) || (process != 0 && p != process)) return true;
   found = h; return false;
  }, IntPtr.Zero);
  return found; }
 public struct R { public int L,T,Ri,B; }
 public static void Shot(IntPtr h, string f) { R r; GetClientRect(h, out r);
  using (var b = new Bitmap(r.Ri, r.B)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(h, dc, 3); g.ReleaseHdc(dc); } b.Save(f); } }
}
'@
[void][W]::SetProcessDPIAware()
$h = [W]::Find($Title, $Process)
if ($h -eq 0) { throw 'OpenGUITest Studio is not open' }
[void][W]::ShowWindow($h, 4)
# At the back and without activating it.
[void][W]::SetWindowPos($h, [IntPtr]1, 40, 40, $Width, $Height, 0x10)
Start-Sleep -Milliseconds 900
[W]::Shot($h, $Picture)
