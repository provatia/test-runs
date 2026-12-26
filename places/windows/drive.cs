// Looks at and acts on whatever desktop has the screen: pictures, windows, the
// tree that UI Automation gives, the mouse, and the keys. A browser of
// examinations makes a desktop of its own, which a program sees only when it
// was started there: so this one starts itself again on the one that has the
// screen.
//
// drive.exe <command> [arguments]
//   desktop                          the name of the desktop that has the screen
//   back                             gives the screen to the usual desktop again
//   shot <file.png>                  a picture of it
//   windows                          its visible windows
//   minimize <regex>                 puts away those whose line of `windows` it matches
//   tree [regex of a window]         what UI Automation gives, a line for each element
//   text [regex of a window]         the names alone, in order
//   focus                            the element that has the focus
//   value <identifier>               what the field of that automation identifier holds
//   wait <seconds> <regex> [type]    until an element of that name is there
//   press <regex> [type] [which]     the mouse at its middle
//   invoke <regex> [type] [which]    its default action, without the mouse
//   select <regex> <text>            chooses an item of a list
//   at <x> <y> [right]               the mouse at a point
//   drag <x> <y> <x> <y>             the mouse, pressed at the first and released at the second
//   carry <regex> <regex>            the same, from one element to another
//   type <text>                      the characters, as a keyboard gives them
//   keys <combination>...            such as Ctrl+A, Tab, Shift+Tab, Alt+F4
//   wheel <notches>                  the wheel of the mouse where it stands
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Automation;

static class Drive
{
    const int UOI_NAME = 2;

    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr OpenInputDesktop(uint flags, bool inherit, uint access);
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern IntPtr OpenDesktop(string name, uint flags, bool inherit, uint access);
    [DllImport("user32.dll", SetLastError = true)] static extern bool SwitchDesktop(IntPtr desktop);
    [DllImport("user32.dll", SetLastError = true)] static extern IntPtr GetThreadDesktop(uint thread);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool GetUserObjectInformation(IntPtr handle, int index, StringBuilder info, int length, out int needed);
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int which);
    [DllImport("kernel32.dll", SetLastError = true)] static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetExitCodeProcess(IntPtr handle, out int code);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool TerminateProcess(IntPtr handle, uint code);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool SetHandleInformation(IntPtr handle, uint mask, uint flags);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcess(string application, StringBuilder line, IntPtr process, IntPtr thread, bool inherit, uint flags, IntPtr environment, string directory, ref StartupInfo startup, out ProcessInformation information);
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr window);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr window, IntPtr context);
    [DllImport("gdi32.dll")] static extern bool BitBlt(IntPtr to, int x, int y, int width, int height, IntPtr from, int fromX, int fromY, uint operation);
    [DllImport("user32.dll")] static extern int GetSystemMetrics(int index);
    delegate bool EnumWindow(IntPtr window, IntPtr parameter);
    [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr desktop, EnumWindow callback, IntPtr parameter);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Bounds bounds);
    [DllImport("user32.dll")] static extern bool GetWindowDisplayAffinity(IntPtr window, out uint affinity);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint count, Input[] inputs, int size);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint type);

    [StructLayout(LayoutKind.Sequential)] struct Bounds { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo
    {
        public int Size; public string Reserved; public string Desktop; public string Title;
        public int X, Y, XSize, YSize, XChars, YChars, Fill, Flags; public short Show, Reserved2;
        public IntPtr Reserved3, Input, Output, Error;
    }
    [StructLayout(LayoutKind.Sequential)] struct ProcessInformation { public IntPtr Process, Thread; public int ProcessId, ThreadId; }
    [StructLayout(LayoutKind.Sequential)] struct MouseInput { public int X, Y; public uint Data, Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Sequential)] struct KeyInput { public ushort Key, Scan; public uint Flags, Time; public IntPtr Extra; }
    [StructLayout(LayoutKind.Explicit)]
    struct Input
    {
        [FieldOffset(0)] public uint Type;
        [FieldOffset(8)] public MouseInput Mouse;
        [FieldOffset(8)] public KeyInput Key;
    }

    static string NameOf(IntPtr desktop)
    {
        var name = new StringBuilder(256);
        int needed;
        return GetUserObjectInformation(desktop, UOI_NAME, name, 512, out needed) ? name.ToString() : "";
    }

    static int Main(string[] arguments)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        SetProcessDPIAware();
        var input = OpenInputDesktop(0, false, 0x10000000);
        if (input == IntPtr.Zero)
        {
            Console.Error.WriteLine("no desktop to open: " + Marshal.GetLastWin32Error());
            return 3;
        }
        var name = NameOf(input);
        if (name != NameOf(GetThreadDesktop(GetCurrentThreadId())) && Environment.GetEnvironmentVariable("DRIVE_THERE") == null)
        {
            return StartThere(name);
        }
        try
        {
            return Run(arguments, name);
        }
        catch (Exception exception)
        {
            Console.Error.WriteLine("drive: " + exception.GetType().Name + ": " + exception.Message);
            return 4;
        }
    }

    static int StartThere(string name)
    {
        Environment.SetEnvironmentVariable("DRIVE_THERE", "1");
        var startup = new StartupInfo();
        startup.Size = Marshal.SizeOf(typeof(StartupInfo));
        startup.Desktop = "WinSta0\\" + name;
        startup.Flags = 0x100;
        startup.Input = GetStdHandle(-10);
        startup.Output = GetStdHandle(-11);
        startup.Error = GetStdHandle(-12);
        foreach (var handle in new[] { startup.Input, startup.Output, startup.Error }) SetHandleInformation(handle, 1, 1);
        ProcessInformation started;
        if (!CreateProcess(null, new StringBuilder(Environment.CommandLine), IntPtr.Zero, IntPtr.Zero, true, 0x08000000, IntPtr.Zero, null, ref startup, out started))
        {
            Console.Error.WriteLine("not started on " + name + ": " + Marshal.GetLastWin32Error());
            return 3;
        }
        if (WaitForSingleObject(started.Process, 120000) != 0) TerminateProcess(started.Process, 5);
        int code;
        GetExitCodeProcess(started.Process, out code);
        return code;
    }

    static int Run(string[] arguments, string desktop)
    {
        switch (arguments[0])
        {
            case "desktop": Console.WriteLine(desktop); return 0;
            case "back":
                Console.WriteLine(SwitchDesktop(OpenDesktop("Default", 0, false, 0x10000000)) ? "back" : "not back: " + Marshal.GetLastWin32Error());
                return 0;
            case "shot": Shot(arguments[1]); return 0;
            case "windows":
                foreach (var window in Windows()) Console.WriteLine(Describe(window));
                return 0;
            case "minimize":
                foreach (var window in Windows()) if (Regex.IsMatch(Describe(window), arguments[1])) ShowWindow(window, 6);
                return 0;
            case "value":
                foreach (var found in Elements(null))
                {
                    object pattern;
                    try { if (found.Element.Current.AutomationId != arguments[1] || !found.Element.TryGetCurrentPattern(ValuePattern.Pattern, out pattern)) continue; } catch (Exception) { continue; }
                    Console.WriteLine(((ValuePattern)pattern).Current.Value);
                    return 0;
                }
                return 1;
            case "set":
                {
                    var found = Find(arguments[1], "Edit", 1, 10);
                    object pattern;
                    if (found == null || !found.TryGetCurrentPattern(ValuePattern.Pattern, out pattern)) { Console.WriteLine("not there: " + arguments[1]); return 1; }
                    ((ValuePattern)pattern).SetValue(arguments[2]);
                    Console.WriteLine("set " + Describe(found));
                    return 0;
                }
            case "tree":
                foreach (var found in Elements(arguments.Length > 1 ? arguments[1] : null)) Console.WriteLine(new string(' ', found.Depth) + Describe(found.Element));
                return 0;
            case "text":
                foreach (var found in Elements(arguments.Length > 1 ? arguments[1] : null))
                {
                    var text = NameOrValue(found.Element);
                    if (text != "") Console.WriteLine(TypeOf(found.Element) + ": " + text);
                }
                return 0;
            case "focus":
                Console.WriteLine(Describe(AutomationElement.FocusedElement));
                return 0;
            case "wait":
                {
                    var found = Find(arguments[2], arguments.Length > 3 ? arguments[3] : null, 1, double.Parse(arguments[1]));
                    if (found == null) { Console.WriteLine("not there: " + arguments[2]); return 1; }
                    Console.WriteLine(Describe(found));
                    return 0;
                }
            case "press":
            case "invoke":
                {
                    var found = Find(arguments[1], arguments.Length > 2 && arguments[2] != "" ? arguments[2] : null, arguments.Length > 3 ? int.Parse(arguments[3]) : 1, 10);
                    if (found == null) { Console.WriteLine("not there: " + arguments[1]); return 1; }
                    if (arguments[0] == "invoke") Act(found); else Press(found);
                    Console.WriteLine(arguments[0] + " " + Describe(found));
                    return 0;
                }
            case "select":
                {
                    var found = Find(arguments[1], null, 1, 10);
                    if (found == null) { Console.WriteLine("not there: " + arguments[1]); return 1; }
                    Press(found);
                    Thread.Sleep(400);
                    var item = Find(arguments[2], "ListItem", 1, 5);
                    if (item == null) { Console.WriteLine("no item: " + arguments[2]); return 1; }
                    Press(item);
                    return 0;
                }
            case "at": Click(int.Parse(arguments[1]), int.Parse(arguments[2]), arguments.Length > 3); return 0;
            case "drag": Carry(int.Parse(arguments[1]), int.Parse(arguments[2]), int.Parse(arguments[3]), int.Parse(arguments[4])); return 0;
            case "carry":
                {
                    var from = Find(arguments[1], null, 1, 10);
                    var to = Find(arguments[2], null, 1, 10);
                    if (from == null || to == null) { Console.WriteLine("not there: " + (from == null ? arguments[1] : arguments[2])); return 1; }
                    var a = Middle(from); var b = Middle(to);
                    Carry(a.X, a.Y, b.X, b.Y);
                    Console.WriteLine("carried " + a + " to " + b);
                    return 0;
                }
            case "type": Type(arguments[1]); return 0;
            case "keys":
                for (var index = 1; index < arguments.Length; index++) Keys(arguments[index]);
                return 0;
            case "wheel": Wheel(int.Parse(arguments[1])); return 0;
            default: Console.Error.WriteLine("no command " + arguments[0]); return 2;
        }
    }

    static void Shot(string file)
    {
        int left = GetSystemMetrics(76), top = GetSystemMetrics(77), width = GetSystemMetrics(78), height = GetSystemMetrics(79);
        using (var picture = new Bitmap(width, height, PixelFormat.Format24bppRgb))
        using (var graphics = Graphics.FromImage(picture))
        {
            var screen = GetDC(IntPtr.Zero);
            var target = graphics.GetHdc();
            var copied = BitBlt(target, 0, 0, width, height, screen, left, top, 0x00CC0020 | 0x40000000);
            graphics.ReleaseHdc(target);
            ReleaseDC(IntPtr.Zero, screen);
            picture.Save(file, ImageFormat.Png);
            if (!copied) Console.WriteLine("the screen was not copied: " + Marshal.GetLastWin32Error());
        }
    }

    static List<IntPtr> Windows()
    {
        var windows = new List<IntPtr>();
        EnumDesktopWindows(IntPtr.Zero, delegate (IntPtr window, IntPtr parameter)
        {
            Bounds bounds;
            if (IsWindowVisible(window) && GetWindowRect(window, out bounds) && bounds.Right > bounds.Left && bounds.Bottom > bounds.Top) windows.Add(window);
            return true;
        }, IntPtr.Zero);
        return windows;
    }

    static string Describe(IntPtr window)
    {
        var title = new StringBuilder(512);
        var kind = new StringBuilder(256);
        uint process, affinity;
        Bounds bounds;
        GetWindowText(window, title, 512);
        GetClassName(window, kind, 256);
        GetWindowThreadProcessId(window, out process);
        GetWindowRect(window, out bounds);
        GetWindowDisplayAffinity(window, out affinity);
        string program;
        try { program = Process.GetProcessById((int)process).ProcessName; } catch (Exception) { program = "?"; }
        return (window == GetForegroundWindow() ? "* " : "  ") + program + " [" + kind + "] \"" + title + "\" " + bounds.Left + "," + bounds.Top + " " +
            (bounds.Right - bounds.Left) + "x" + (bounds.Bottom - bounds.Top) + (affinity == 0 ? "" : " kept out of pictures (" + affinity + ")");
    }

    struct Found { public AutomationElement Element; public int Depth; }

    static IEnumerable<Found> Elements(string window)
    {
        foreach (var handle in Windows())
        {
            var title = new StringBuilder(512);
            GetWindowText(handle, title, 512);
            if (window != null && window != "" && !Regex.IsMatch(title.ToString(), window)) continue;
            AutomationElement root;
            try { root = AutomationElement.FromHandle(handle); } catch (Exception) { continue; }
            foreach (var found in Below(root, 0)) yield return found;
        }
    }

    static IEnumerable<Found> Below(AutomationElement element, int depth)
    {
        yield return new Found { Element = element, Depth = depth };
        if (depth > 60) yield break;
        AutomationElement child = null;
        try { child = TreeWalker.ControlViewWalker.GetFirstChild(element); } catch (Exception) { }
        while (child != null)
        {
            foreach (var found in Below(child, depth + 1)) yield return found;
            try { child = TreeWalker.ControlViewWalker.GetNextSibling(child); } catch (Exception) { child = null; }
        }
    }

    static string TypeOf(AutomationElement element)
    {
        try { return element.Current.ControlType.ProgrammaticName.Replace("ControlType.", ""); } catch (Exception) { return "?"; }
    }

    static string NameOrValue(AutomationElement element)
    {
        try
        {
            var name = element.Current.Name ?? "";
            object pattern;
            if (element.TryGetCurrentPattern(ValuePattern.Pattern, out pattern))
            {
                var value = ((ValuePattern)pattern).Current.Value;
                if (!string.IsNullOrEmpty(value) && value != name) name += " = " + value;
            }
            return name.Replace("\r", " ").Replace("\n", " ").Trim();
        }
        catch (Exception) { return ""; }
    }

    static string Describe(AutomationElement element)
    {
        try
        {
            var current = element.Current;
            var bounds = current.BoundingRectangle;
            var state = "";
            object pattern;
            if (element.TryGetCurrentPattern(TogglePattern.Pattern, out pattern)) state += " " + ((TogglePattern)pattern).Current.ToggleState;
            if (element.TryGetCurrentPattern(SelectionItemPattern.Pattern, out pattern) && ((SelectionItemPattern)pattern).Current.IsSelected) state += " selected";
            return TypeOf(element) + " \"" + NameOrValue(element) + "\"" + (current.HelpText != "" ? " help \"" + current.HelpText + "\"" : "") + state +
                (current.IsEnabled ? "" : " disabled") + (current.HasKeyboardFocus ? " focused" : "") + (current.IsOffscreen ? " out of sight" : "") +
                (bounds.IsEmpty ? "" : " " + (int)bounds.X + "," + (int)bounds.Y + " " + (int)bounds.Width + "x" + (int)bounds.Height);
        }
        catch (Exception exception) { return "gone (" + exception.GetType().Name + ")"; }
    }

    static AutomationElement Find(string name, string type, int which, double seconds)
    {
        var expression = new Regex(name);
        var until = DateTime.UtcNow.AddSeconds(seconds);
        do
        {
            var left = which;
            foreach (var found in Elements(null))
            {
                if (type != null && TypeOf(found.Element) != type) continue;
                string text;
                try { text = found.Element.Current.Name ?? ""; } catch (Exception) { continue; }
                if (expression.IsMatch(text) && --left == 0) return found.Element;
            }
            Thread.Sleep(300);
        } while (DateTime.UtcNow < until);
        return null;
    }

    static void Act(AutomationElement element)
    {
        object pattern;
        if (element.TryGetCurrentPattern(InvokePattern.Pattern, out pattern)) ((InvokePattern)pattern).Invoke();
        else if (element.TryGetCurrentPattern(TogglePattern.Pattern, out pattern)) ((TogglePattern)pattern).Toggle();
        else if (element.TryGetCurrentPattern(SelectionItemPattern.Pattern, out pattern)) ((SelectionItemPattern)pattern).Select();
        else throw new InvalidOperationException("nothing to invoke at " + Describe(element));
    }

    static Point Middle(AutomationElement element)
    {
        object pattern;
        if (element.Current.IsOffscreen && element.TryGetCurrentPattern(ScrollItemPattern.Pattern, out pattern))
        {
            ((ScrollItemPattern)pattern).ScrollIntoView();
            Thread.Sleep(400);
        }
        var bounds = element.Current.BoundingRectangle;
        if (bounds.IsEmpty) throw new InvalidOperationException("it has no place on the screen");
        return new Point((int)(bounds.X + bounds.Width / 2), (int)(bounds.Y + bounds.Height / 2));
    }

    static void Press(AutomationElement element)
    {
        var middle = Middle(element);
        Click(middle.X, middle.Y, false);
    }

    static void Send(params Input[] inputs)
    {
        var sent = SendInput((uint)inputs.Length, inputs, Marshal.SizeOf(typeof(Input)));
        if (sent != inputs.Length) Console.WriteLine("only " + sent + " of " + inputs.Length + " were taken: " + Marshal.GetLastWin32Error());
    }

    static Input MouseAt(int x, int y, uint flags)
    {
        int width = GetSystemMetrics(0), height = GetSystemMetrics(1);
        var input = new Input();
        input.Mouse.X = (int)((x + 0.5) * 65536 / width);
        input.Mouse.Y = (int)((y + 0.5) * 65536 / height);
        input.Mouse.Flags = 0x8001 | flags;
        return input;
    }

    static void Click(int x, int y, bool right)
    {
        Send(MouseAt(x, y, 0));
        Thread.Sleep(60);
        Send(MouseAt(x, y, right ? 0x0008u : 0x0002u));
        Thread.Sleep(60);
        Send(MouseAt(x, y, right ? 0x0010u : 0x0004u));
        Thread.Sleep(120);
    }

    static void Carry(int fromX, int fromY, int toX, int toY)
    {
        Send(MouseAt(fromX, fromY, 0));
        Thread.Sleep(80);
        Send(MouseAt(fromX, fromY, 0x0002));
        for (var step = 1; step <= 20; step++)
        {
            Thread.Sleep(25);
            Send(MouseAt(fromX + (toX - fromX) * step / 20, fromY + (toY - fromY) * step / 20, 0));
        }
        Thread.Sleep(150);
        Send(MouseAt(toX, toY, 0x0004));
        Thread.Sleep(150);
    }

    static void Wheel(int notches)
    {
        var input = new Input();
        input.Mouse.Flags = 0x0800;
        input.Mouse.Data = unchecked((uint)(notches * 120));
        Send(input);
        Thread.Sleep(200);
    }

    static void Type(string text)
    {
        foreach (var character in text)
        {
            if (character == '\n') { Keys("Enter"); continue; }
            var down = new Input { Type = 1 };
            down.Key.Scan = character;
            down.Key.Flags = 4;
            var up = down;
            up.Key.Flags = 4 | 2;
            Send(down, up);
            Thread.Sleep(12);
        }
        Thread.Sleep(100);
    }

    static readonly Dictionary<string, ushort> Named = new Dictionary<string, ushort>(StringComparer.OrdinalIgnoreCase)
    {
        { "Ctrl", 0x11 }, { "Shift", 0x10 }, { "Alt", 0x12 }, { "Win", 0x5B }, { "Tab", 0x09 }, { "Enter", 0x0D }, { "Escape", 0x1B },
        { "Space", 0x20 }, { "Left", 0x25 }, { "Up", 0x26 }, { "Right", 0x27 }, { "Down", 0x28 }, { "Home", 0x24 }, { "End", 0x23 },
        { "PageUp", 0x21 }, { "PageDown", 0x22 }, { "Delete", 0x2E }, { "Backspace", 0x08 }, { "Insert", 0x2D }, { "CapsLock", 0x14 },
        { "PrintScreen", 0x2C }, { "NumPad0", 0x60 }, { "Plus", 0xBB }, { "Minus", 0xBD },
        { "Period", 0xBE }, { "Semicolon", 0xBA }, { "Backslash", 0xDC }, { "Slash", 0xBF }, { "Comma", 0xBC },
    };

    static Input KeyOf(ushort key, bool up)
    {
        var input = new Input { Type = 1 };
        input.Key.Key = key;
        input.Key.Scan = (ushort)MapVirtualKey(key, 0);
        var extended = (key >= 0x21 && key <= 0x2E) || key == 0x5B;
        input.Key.Flags = (up ? 2u : 0u) | (extended ? 1u : 0u);
        return input;
    }

    static void Keys(string combination)
    {
        var keys = new List<ushort>();
        foreach (var part in combination.Split('+'))
        {
            ushort key;
            if (Named.TryGetValue(part, out key)) keys.Add(key);
            else if (Regex.IsMatch(part, "^F[0-9]+$")) keys.Add((ushort)(0x6F + int.Parse(part.Substring(1))));
            else keys.Add(char.ToUpperInvariant(part[0]));
        }
        foreach (var key in keys) { Send(KeyOf(key, false)); Thread.Sleep(25); }
        keys.Reverse();
        foreach (var key in keys) { Send(KeyOf(key, true)); Thread.Sleep(25); }
        Thread.Sleep(120);
    }
}
