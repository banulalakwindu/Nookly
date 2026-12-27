# Memory of the drawing test: moving, at rest 2.5 s after the last move, and
# after it gave back what it could (3 s after).
param([string]$Exe, [string[]]$Cases)
$cat = New-Object Diagnostics.PerformanceCounterCategory 'GPU Process Memory'
$rows = foreach ($case in $Cases) {
    $p = Start-Process $Exe -ArgumentList "$case --move --stop 4 --trim --secs 14" -PassThru
    $w = [Diagnostics.Stopwatch]::StartNew()
    foreach ($s in @(3.3, 'moving'), @(6.5, 'rest'), @(9.0, 'released')) {
        Start-Sleep -Milliseconds ([math]::Max(0, $s[0] * 1000 - $w.ElapsedMilliseconds))
        $at = [math]::Round($w.Elapsed.TotalSeconds, 1)
        $names = $cat.GetInstanceNames() | Where-Object { $_ -like "pid_$($p.Id)_*" }
        $sum = { param($c) [math]::Round((($names | ForEach-Object { (New-Object Diagnostics.PerformanceCounter 'GPU Process Memory', $c, $_, $true).RawValue } | Measure-Object -Sum).Sum) / 1MB, 1) }
        $q = Get-Process -Id $p.Id
        [pscustomobject]@{ case = $case; when = $s[1]; at_s = $at; private_mb = [math]::Round($q.PrivateMemorySize64 / 1MB, 1); gpu_dedicated_mb = & $sum 'Dedicated Usage'; gpu_shared_mb = & $sum 'Shared Usage'; threads = $q.Threads.Count }
    }
    $p.WaitForExit()
}
$rows | Format-Table -AutoSize | Out-String -Width 200
