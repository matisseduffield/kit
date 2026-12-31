# Runs what comes in in the shared folder, one after the other, and says when it's done.
$one = New-Object Threading.Mutex($false, 'agent'); if (-not $one.WaitOne(0)) { exit }
$there = '\\host.lan\Data'
while ($true) {
    "$(Get-Date)" | Set-Content "$there\alive.txt" -ErrorAction Ignore
    Get-ChildItem "$there\in\*.go" -ErrorAction Ignore | Sort-Object LastWriteTime | ForEach-Object {
        $name = $_.BaseName
        if (-not (Test-Path "$there\out\$name.done") -and -not (Test-Path "C:\agent\$name")) {
            Copy-Item "$there\in\$name" "C:\agent\$name" -Recurse
            New-Item "C:\agent\$name\out" -ItemType Directory -Force | Out-Null
            $p = Start-Process powershell -ArgumentList "-ExecutionPolicy Bypass -WindowStyle Hidden -File C:\agent\$name\job.ps1" -WorkingDirectory "C:\agent\$name" -RedirectStandardOutput "C:\agent\$name\out\said.txt" -RedirectStandardError "C:\agent\$name\out\wrong.txt" -PassThru
            for ($i = 0; $i -lt 300 -and -not $p.WaitForExit(5000); $i++) { "$(Get-Date) in $name" | Set-Content "$there\alive.txt" -ErrorAction Ignore; if ($i % 4 -eq 3) { New-Item "$there\so-far" -ItemType Directory -Force | Out-Null; Copy-Item "C:\agent\$name\out\*" "$there\so-far" -Recurse -Force -ErrorAction Ignore } }
            if (-not $p.HasExited) { $p.Kill(); Add-Content "C:\agent\$name\out\wrong.txt" 'took too long' }
            Copy-Item "C:\agent\$name\out" "$there\out\$name" -Recurse
            New-Item "$there\out\$name.done" -Force | Out-Null
        }
    }
    Start-Sleep 3
}
