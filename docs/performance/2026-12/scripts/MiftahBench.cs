// Measurement helpers for the Miftah benchmark. Compiled by PowerShell's Add-Type; nothing is
// installed. Read-only towards other processes, except the input/window helpers used by the
// typing tests, which act only on a Notepad window the script itself opened.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class MB
{
    // ---------- processes ----------
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct PROCESSENTRY32W
    {
        public uint dwSize; public uint cntUsage; public uint th32ProcessID; public IntPtr th32DefaultHeapID;
        public uint th32ModuleID; public uint cntThreads; public uint th32ParentProcessID; public int pcPriClassBase;
        public uint dwFlags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string szExeFile;
    }
    [DllImport("kernel32.dll", SetLastError = true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32FirstW(IntPtr snap, ref PROCESSENTRY32W e);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool Process32NextW(IntPtr snap, ref PROCESSENTRY32W e);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll")] static extern bool GetProcessTimes(IntPtr p, out long c, out long e, out long k, out long u);

    [StructLayout(LayoutKind.Sequential)]
    struct PMC_EX2
    {
        public uint cb; public uint PageFaultCount; public UIntPtr PeakWorkingSetSize; public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage; public UIntPtr QuotaPagedPoolUsage; public UIntPtr QuotaPeakNonPagedPoolUsage;
        public UIntPtr QuotaNonPagedPoolUsage; public UIntPtr PagefileUsage; public UIntPtr PeakPagefileUsage;
        public UIntPtr PrivateUsage; public UIntPtr PrivateWorkingSetSize; public ulong SharedCommitUsage;
    }
    [DllImport("psapi.dll")] static extern bool GetProcessMemoryInfo(IntPtr p, ref PMC_EX2 c, uint size);

    public class P { public uint Pid, Ppid; public string Name; }

    public static List<P> All()
    {
        var list = new List<P>();
        IntPtr snap = CreateToolhelp32Snapshot(0x2, 0);
        var e = new PROCESSENTRY32W(); e.dwSize = (uint)Marshal.SizeOf(typeof(PROCESSENTRY32W));
        if (Process32FirstW(snap, ref e))
            do { list.Add(new P { Pid = e.th32ProcessID, Ppid = e.th32ParentProcessID, Name = e.szExeFile }); }
            while (Process32NextW(snap, ref e));
        CloseHandle(snap);
        return list;
    }

    /// The root and every process below it (by parent id), root first.
    public static List<P> Tree(uint root)
    {
        var all = All(); var result = new List<P>(); var ids = new HashSet<uint>();
        foreach (var p in all) if (p.Pid == root) { result.Add(p); ids.Add(p.Pid); }
        if (result.Count == 0) return result;
        bool grew = true;
        while (grew)
        {
            grew = false;
            foreach (var p in all)
                if (!ids.Contains(p.Pid) && ids.Contains(p.Ppid) && p.Pid != p.Ppid) { result.Add(p); ids.Add(p.Pid); grew = true; }
        }
        return result;
    }

    public class M { public bool Ok; public long Ws, PrivWs, PrivBytes, CpuTicks; }

    public static M Mem(uint pid)
    {
        var m = new M();
        IntPtr h = OpenProcess(0x1000 /*QUERY_LIMITED*/ | 0x0010 /*VM_READ*/, false, pid);
        if (h == IntPtr.Zero) h = OpenProcess(0x1000, false, pid);
        if (h == IntPtr.Zero) return m;
        var c = new PMC_EX2(); c.cb = (uint)Marshal.SizeOf(typeof(PMC_EX2));
        if (GetProcessMemoryInfo(h, ref c, c.cb))
        {
            m.Ok = true; m.Ws = (long)c.WorkingSetSize; m.PrivWs = (long)c.PrivateWorkingSetSize; m.PrivBytes = (long)c.PrivateUsage;
        }
        long cr, ex, k, u;
        if (GetProcessTimes(h, out cr, out ex, out k, out u)) m.CpuTicks = k + u; // 100 ns units
        CloseHandle(h);
        return m;
    }

    /// Samples the tree under root every intervalMs for seconds, appending CSV rows to path:
    /// iso_time,elapsed_s,label,pid,ppid,name,ws,priv_ws,priv_bytes,cpu_100ns
    public static void Sample(uint root, string label, int seconds, int intervalMs, string path)
    {
        var sw = Stopwatch.StartNew();
        bool header = !File.Exists(path);
        using (var w = new StreamWriter(path, true, new UTF8Encoding(false)))
        {
            if (header) w.WriteLine("iso_time,elapsed_s,label,pid,ppid,name,ws,priv_ws,priv_bytes,cpu_100ns");
            long next = 0;
            while (sw.ElapsedMilliseconds < seconds * 1000L)
            {
                string now = DateTime.Now.ToString("o"); double t = sw.ElapsedMilliseconds / 1000.0;
                foreach (var p in Tree(root))
                {
                    var m = Mem(p.Pid);
                    w.WriteLine(string.Format(System.Globalization.CultureInfo.InvariantCulture,
                        "{0},{1:F3},{2},{3},{4},{5},{6},{7},{8},{9}", now, t, label, p.Pid, p.Ppid, p.Name,
                        m.Ok ? m.Ws : -1, m.Ok ? m.PrivWs : -1, m.Ok ? m.PrivBytes : -1, m.CpuTicks));
                }
                w.Flush();
                next += intervalMs;
                long wait = next - sw.ElapsedMilliseconds;
                if (wait > 0) Thread.Sleep((int)wait);
            }
        }
    }

    // ---------- windows ----------
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, StringBuilder l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);

    public static string Title(IntPtr h) { var s = new StringBuilder(512); GetWindowTextW(h, s, 512); return s.ToString(); }
    public static string Class(IntPtr h) { var s = new StringBuilder(256); GetClassNameW(h, s, 256); return s.ToString(); }

    /// A visible top-level window of pid whose title is exactly title, or zero.
    public static IntPtr VisibleWindow(uint pid, string title)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) =>
        {
            uint p; GetWindowThreadProcessId(h, out p);
            if (p == pid && IsWindowVisible(h) && Title(h) == title) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    /// All top-level windows (visible or not) of a process.
    public static int WindowCount(uint pid)
    {
        int n = 0;
        EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) n++; return true; }, IntPtr.Zero);
        return n;
    }

    public static void Close(IntPtr h) { PostMessageW(h, 0x0010 /*WM_CLOSE*/, IntPtr.Zero, IntPtr.Zero); }

    /// Depth-first search for a child window of a class.
    public static IntPtr FindChild(IntPtr parent, string cls)
    {
        IntPtr child = IntPtr.Zero;
        while ((child = FindWindowExW(parent, child, null, null)) != IntPtr.Zero)
        {
            if (Class(child) == cls) return child;
            IntPtr deeper = FindChild(child, cls);
            if (deeper != IntPtr.Zero) return deeper;
        }
        return IntPtr.Zero;
    }

    /// The visible child window of a class, or zero. Notepad keeps one text box per tab and shows
    /// only the active tab's, so this is the active tab's text box.
    public static IntPtr FindVisibleChild(IntPtr parent, string cls)
    {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(parent, (h, l) => { if (Class(h) == cls && IsWindowVisible(h)) { found = h; return false; } return true; }, IntPtr.Zero);
        return found;
    }
    public delegate bool EnumChildProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumChildProc proc, IntPtr l);

    /// The text of an edit control, through WM_GETTEXT (works across processes for edit controls).
    public static string Text(IntPtr edit)
    {
        IntPtr res;
        SendMessageTimeoutW(edit, 0x000E /*WM_GETTEXTLENGTH*/, IntPtr.Zero, IntPtr.Zero, 0x2, 1000, out res);
        int len = (int)res;
        var s = new StringBuilder(len + 2);
        SendMessageTimeoutW(edit, 0x000D /*WM_GETTEXT*/, (IntPtr)(len + 1), s, 0x2, 1000, out res);
        return s.ToString();
    }

    public static long LayoutOf(IntPtr window) { uint pid; uint t = GetWindowThreadProcessId(window, out pid); return GetKeyboardLayout(t).ToInt64(); }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint flags, uint timeout, out IntPtr result);
    [DllImport("user32.dll")] static extern int GetKeyboardLayoutList(int n, IntPtr[] list);

    /// Replaces an edit control's text (WM_SETTEXT) and selects all of it (EM_SETSEL 0, -1).
    public static void SetTextSelected(IntPtr edit, string text)
    {
        IntPtr res;
        SendMessageTimeoutW(edit, 0x000C /*WM_SETTEXT*/, IntPtr.Zero, text, 0x2, 2000, out res);
        SendMessageTimeoutW(edit, 0x00B1 /*EM_SETSEL*/, IntPtr.Zero, (IntPtr)(-1), 0x2, 2000, out res);
    }

    public static long[] Layouts()
    {
        int n = GetKeyboardLayoutList(0, null); var a = new IntPtr[n]; GetKeyboardLayoutList(n, a);
        var r = new long[n]; for (int i = 0; i < n; i++) r[i] = a[i].ToInt64(); return r;
    }

    /// Asks the window to switch its keyboard, as the language bar does (WM_INPUTLANGCHANGEREQUEST).
    public static void RequestLayout(IntPtr window, long hkl) { PostMessageW(window, 0x0050, IntPtr.Zero, (IntPtr)hkl); }

    // ---------- input ----------
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Sequential)] struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit)] struct UNION { [FieldOffset(0)] public KEYBDINPUT ki; [FieldOffset(0)] public MOUSEINPUT mi; }
    [StructLayout(LayoutKind.Sequential)] struct INPUT { public uint type; public UNION u; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] inputs, int size);

    static INPUT Key(ushort vk, ushort scan, uint flags)
    {
        var i = new INPUT(); i.type = 1; i.u.ki.wVk = vk; i.u.ki.wScan = scan; i.u.ki.dwFlags = flags; return i;
    }
    static uint Send(List<INPUT> list) { var a = list.ToArray(); return SendInput((uint)a.Length, a, Marshal.SizeOf(typeof(INPUT))); }

    /// Types text as Unicode characters (layout-independent); \n becomes Enter.
    public static uint TypeUnicode(string text)
    {
        var list = new List<INPUT>();
        foreach (char ch in text)
        {
            if (ch == '\n') { list.Add(Key(0x0D, 0, 0)); list.Add(Key(0x0D, 0, 2)); continue; }
            list.Add(Key(0, ch, 4 /*UNICODE*/)); list.Add(Key(0, ch, 4 | 2));
        }
        return Send(list);
    }

    /// Presses modifiers + key and releases them in reverse order.
    public static uint Chord(ushort[] modifiers, ushort vk)
    {
        var list = new List<INPUT>();
        foreach (var m in modifiers) list.Add(Key(m, 0, 0));
        list.Add(Key(vk, 0, 0)); list.Add(Key(vk, 0, 2));
        for (int i = modifiers.Length - 1; i >= 0; i--) list.Add(Key(modifiers[i], 0, 2));
        return Send(list);
    }

    /// One key tap by virtual key (used to type at a steady pace for the hook-overhead run).
    public static uint Tap(ushort vk) { return Send(new List<INPUT> { Key(vk, 0, 0), Key(vk, 0, 2) }); }

    [DllImport("user32.dll")] static extern uint MapVirtualKeyW(uint code, uint type);
    /// The clipboard's change counter (reading it doesn't open or touch the clipboard).
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();

    static INPUT KeyS(ushort vk, uint flags, bool scan)
    {
        return Key(vk, scan ? (ushort)MapVirtualKeyW(vk, 0) : (ushort)0, flags);
    }

    /// Presses modifiers + key at a person's pace: gapMs between presses, the key held for holdMs,
    /// then released in reverse order, gapMs apart. Returns {ms the key went down, ms the last key
    /// went up} on sw's clock.
    public static double[] ChordPaced(ushort[] modifiers, ushort vk, bool scan, int gapMs, int holdMs, Stopwatch sw)
    {
        foreach (var m in modifiers) { Send(new List<INPUT> { KeyS(m, 0, scan) }); Thread.Sleep(gapMs); }
        double down = sw.Elapsed.TotalMilliseconds;
        Send(new List<INPUT> { KeyS(vk, 0, scan) });
        Thread.Sleep(holdMs);
        Send(new List<INPUT> { KeyS(vk, 2, scan) });
        for (int i = modifiers.Length - 1; i >= 0; i--) { Thread.Sleep(gapMs); Send(new List<INPUT> { KeyS(modifiers[i], 2, scan) }); }
        return new double[] { down, sw.Elapsed.TotalMilliseconds };
    }

    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint a, uint b, bool attach);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr h);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);

    /// Brings the window to the front: attaches to the foreground window's input thread for the
    /// call (Windows' foreground lock otherwise refuses a background process), restores it if
    /// minimized, and raises it. Returns whether it is in front afterwards.
    public static bool Front(IntPtr h)
    {
        IntPtr fg = GetForegroundWindow();
        if (fg == h) return true;
        uint pid; uint fgThread = GetWindowThreadProcessId(fg, out pid);
        uint me = GetCurrentThreadId();
        bool attached = fgThread != 0 && fgThread != me && AttachThreadInput(me, fgThread, true);
        try
        {
            if (IsIconic(h)) ShowWindow(h, 9 /*SW_RESTORE*/);
            BringWindowToTop(h);
            SetForegroundWindow(h);
        }
        finally { if (attached) AttachThreadInput(me, fgThread, false); }
        Thread.Sleep(200);
        return GetForegroundWindow() == h;
    }

    /// Polls until text != before (or timeout); returns elapsed ms or -1.
    public static double WaitTextChange(IntPtr edit, string before, int timeoutMs, Stopwatch sw)
    {
        while (sw.ElapsedMilliseconds < timeoutMs)
        {
            if (Text(edit) != before) return sw.Elapsed.TotalMilliseconds;
            Thread.SpinWait(2000);
        }
        return -1;
    }

    /// Like WaitTextChange, but asks the window for its text at most once per intervalUs
    /// (spinning in this process in between), so the target app isn't flooded with WM_GETTEXT,
    /// which it must answer ahead of keyboard input.
    public static double WaitTextChangePaced(IntPtr edit, string before, int timeoutMs, Stopwatch sw, int intervalUs)
    {
        double step = intervalUs / 1000.0, next = sw.Elapsed.TotalMilliseconds;
        while (sw.ElapsedMilliseconds < timeoutMs)
        {
            double now = sw.Elapsed.TotalMilliseconds;
            if (now >= next)
            {
                if (Text(edit) != before) return sw.Elapsed.TotalMilliseconds;
                next = now + step;
            }
            Thread.SpinWait(50);
        }
        return -1;
    }

    public static double WaitLayoutChange(IntPtr window, long before, int timeoutMs, Stopwatch sw)
    {
        while (sw.ElapsedMilliseconds < timeoutMs)
        {
            if (LayoutOf(window) != before) return sw.Elapsed.TotalMilliseconds;
            Thread.Sleep(1);
        }
        return -1;
    }
}
