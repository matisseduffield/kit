. "$PSScriptRoot\lib.ps1"
. "$PSScriptRoot\sound.ps1"
# A minute of a soft tone, played by a program that lets Windows choose the output, as most do.
$rate = 22050; $n = $rate * 90; $wav = 'C:\tone.wav'
$w = New-Object IO.BinaryWriter([IO.File]::Create($wav))
$w.Write([Text.Encoding]::ASCII.GetBytes('RIFF')); $w.Write([int](36 + $n * 2)); $w.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt ')); $w.Write(16); $w.Write([int16]1); $w.Write([int16]1); $w.Write($rate); $w.Write($rate * 2); $w.Write([int16]2); $w.Write([int16]16); $w.Write([Text.Encoding]::ASCII.GetBytes('data')); $w.Write([int]($n * 2))
$one = New-Object byte[] ($rate * 2); for ($i = 0; $i -lt $rate; $i++) { $v = [int16](900 * [math]::Sin($i * 0.0570)); [BitConverter]::GetBytes($v).CopyTo($one, $i * 2) }
1..90 | ForEach-Object { $w.Write($one) }; $w.Close()
Add-Type -OutputType ConsoleApplication -OutputAssembly C:\follow.exe -TypeDefinition 'class F { static void Main() { new System.Media.SoundPlayer(@"C:\tone.wav").PlaySync(); } }'
# Once before, so that Windows has it at hand.
$p = Start-Process C:\follow.exe -PassThru -WindowStyle Hidden; Start-Sleep 4; $p.Kill(); Start-Sleep 1
foreach ($t in 1, 2) {
    Start-Process "$PSScriptRoot\tools\own.exe" -ArgumentList 'C:\follow.exe a -- a' -Wait -NoNewWindow -RedirectStandardOutput "$seen\own$t.txt" -RedirectStandardError "$seen\own-wrong.txt"
    Get-Content "$seen\own$t.txt", "$seen\own-wrong.txt" | ForEach-Object { Say "    $_" }
}
