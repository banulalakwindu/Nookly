# Measures the drawing test (see main.rs): each version in turn, a few rounds,
# and nothing shown ("none") to know what the rest of the PC does meanwhile.
# Own CPU and memory come from the test itself; DWM's CPU, both programs' GPU
# time on the main screen's GPU and that GPU's power are what it costs Windows.
#   powershell -File examples\island\measure.ps1 -Exe <island.exe> -Out <csv> -Cases none,'--draw comp --move'
param([string]$Exe, [string]$Out, [int]$Rounds = 1, [int]$Secs = 6, [string[]]$Cases)
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Win {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
}
// All the counters, kept open (.NET's own reader takes seconds).
public static class Pdh {
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhOpenQuery(string s, IntPtr u, out IntPtr q);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhAddEnglishCounter(IntPtr q, string p, IntPtr u, out IntPtr c);
    [DllImport("pdh.dll")] static extern int PdhCollectQueryData(IntPtr q);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhGetRawCounterArray(IntPtr c, ref int size, out int n, IntPtr buf);
    static IntPtr q; static List<IntPtr> cs = new List<IntPtr>();
    public static void Open(params string[] all) {
        PdhOpenQuery(null, IntPtr.Zero, out q);
        foreach (var p in all) { IntPtr c; int e = PdhAddEnglishCounter(q, p, IntPtr.Zero, out c); if (e != 0) throw new Exception(p + " " + e.ToString("X")); cs.Add(c); }
    }
    public static Dictionary<string, long> Read() {
        int e = PdhCollectQueryData(q); if (e != 0) throw new Exception(e.ToString("X"));
        var d = new Dictionary<string, long>();
        foreach (var c in cs) {
            int s = 0, n; PdhGetRawCounterArray(c, ref s, out n, IntPtr.Zero);
            IntPtr b = Marshal.AllocHGlobal(s); PdhGetRawCounterArray(c, ref s, out n, b);
            for (int i = 0; i < n; i++) { IntPtr p = b + i * 48; d[Marshal.PtrToStringUni(Marshal.ReadIntPtr(p))] = Marshal.ReadInt64(p, 24); }
            Marshal.FreeHGlobal(b);
        }
        return d;
    }
}
'@
$dwm = (Get-Process dwm | Select-Object -First 1).Id
$tmp = [IO.Path]::GetTempFileName()
[Pdh]::Open('\GPU Engine(*)\Running Time', '\Energy Meter(rapl_package0_pp1)\Energy', "\Process V2(dwm:$dwm)\% Processor Time")
# GPU time so far (all of its engines) of the test and of DWM, on each GPU.
function Read-Now($id) {
    $r = @{ own = 0.0; dwm = 0.0; dwm_other = 0.0; at = [Diagnostics.Stopwatch]::GetTimestamp() / [Diagnostics.Stopwatch]::Frequency }
    $all = [Pdh]::Read()
    foreach ($k in $all.Keys) {
        # (The Intel GPU, which drives the main screen here, is adapter 0x00000000_0x00011e23.)
        if ($k -like "pid_${id}_*") { $r.own += $all[$k] }
        elseif ($k -like "pid_${dwm}_*") { if ($k -like '*_0x00011e23_*') { $r.dwm += $all[$k] } else { $r.dwm_other += $all[$k] } }
    }
    $r.power = $all['rapl_package0_pp1']
    $r.cpu = $all["dwm:$dwm"]
    $r
}
$rows = foreach ($round in 1..$Rounds) {
    foreach ($case in $Cases) {
        $p = $null
        if ($case -ne 'none') { $p = Start-Process $Exe -ArgumentList "$case --secs 20 --out `"$tmp`"" -PassThru }
        Start-Sleep -Milliseconds 1500
        $id = if ($p) { $p.Id } else { 0 }
        $a = Read-Now $id
        Start-Sleep -Seconds $Secs
        $b = Read-Now $id
        $t = $b.at - $a.at
        if ($p) {
            if ($p.HasExited) { throw 'the test ended too early' }
            [void][Win]::PostMessage([Win]::FindWindow('NooklyIslandTest', [NullString]::Value), 0x10, [IntPtr]::Zero, [IntPtr]::Zero)
            $p.WaitForExit()
        }
        $f = if ($p) { (Get-Content $tmp -Raw).Trim() -split ' ' } else { @(0) * 12 }
        [pscustomobject]@{
            case = $case
            cpu_ms_s = [math]::Round([double]$f[3] / [math]::Max(1, [double]$f[1]) / 2592000, 2)  # (cycles at this PC's 2592 MHz clock)
            private_mb = [math]::Round([double]$f[5] / 1024, 1); frames_s = [math]::Round([double]$f[9] / [math]::Max(1, [double]$f[1]))
            gpu_own_ms_s = [math]::Round(($b.own - $a.own) / 1e4 / $t, 1); gpu_dwm_ms_s = [math]::Round(($b.dwm - $a.dwm) / 1e4 / $t, 1)
            dwm_cpu_ms_s = [math]::Round(($b.cpu - $a.cpu) / 1e4 / $t, 1)
            # (The meter counts picowatt-hours.)
            igpu_mw = [math]::Round(($b.power - $a.power) / $t / 277778)
        }
    }
}
Remove-Item $tmp
$rows | Export-Csv $Out -NoTypeInformation
$rows | Format-Table -AutoSize | Out-String -Width 250
