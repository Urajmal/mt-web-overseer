# Opens the demo in headless Edge, runs the steps in ui-check.js and saves a screenshot after each.
# Usage: powershell -ExecutionPolicy Bypass -File tests\ui-check.ps1     (after: cargo build --release)
#        -Until 02-interfaces   stops after that step, for a quick look (the download is then not compared)
#        -Steps ui-new          runs the steps of ui-new.js instead, with a demo and a folder of its own, so it can run next to the others
param([int]$Port = 8497, [string]$Until = "", [string]$Steps = "ui-check")
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$out = Join-Path $root $(if ($Steps -eq 'ui-check') { 'target\ui' } else { "target\$Steps" })
$edgeProfile = Join-Path $out 'profile'
New-Item -ItemType Directory -Force $out, $edgeProfile, (Join-Path $out 'downloads') | Out-Null
Get-ChildItem $out -Filter *.png | Remove-Item
Get-ChildItem (Join-Path $out 'downloads') | Remove-Item
$portFile = Join-Path $edgeProfile 'DevToolsActivePort'
if (Test-Path $portFile) { Remove-Item $portFile }

# A RouterOS update that was cut off by a restart: Office updated, Workshop running, Reception not started.
$demoData = Join-Path $out 'data\demo'
New-Item -ItemType Directory -Force $demoData | Out-Null
$step = { param($id, $name, $client, $state) @{ device = $id; name = $name; client = $client; from = '6.49.18'; to = '6.49.19'; state = $state; text = 'Downloading RouterOS'; role = 'normal' } }
$cut = @{ run = 'qdemo'; kind = 'routeros'; started = 1; ended = $null; stopped = $false; steps = @((& $step 'demo1' 'Office' 'Example Bakery' 'updated'), (& $step 'demo3' 'Workshop' 'Example Garage' 'running'), (& $step 'demo4' 'Reception' 'Example Hotel' 'waiting')) }
[IO.File]::WriteAllText((Join-Path $demoData 'queue.json'), ($cut | ConvertTo-Json -Depth 5))

# A certificate and key to push to a demo router, made by the program itself, so no key is kept in the repository.
$pairData = Join-Path $out 'certpair'
if (Test-Path $pairData) { Remove-Item -Recurse -Force $pairData }
& (Join-Path $root 'target\release\mt-web.exe') new-cert --data $pairData | Out-Null
$certJs = ConvertTo-Json ([IO.File]::ReadAllText((Join-Path $pairData 'tls\cert.pem')))
$keyJs = ConvertTo-Json ([IO.File]::ReadAllText((Join-Path $pairData 'tls\key.pem')))

$outFile = Join-Path $out 'program.txt'
$app = Start-Process (Join-Path $root 'target\release\mt-web.exe') "--demo --port $Port" -WorkingDirectory $out -PassThru -WindowStyle Hidden -RedirectStandardOutput $outFile
$edge = Start-Process "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" "--headless=new --remote-debugging-port=0 --user-data-dir=`"$edgeProfile`" --no-first-run --ignore-certificate-errors --window-size=1440,900 about:blank" -PassThru
$failed = $false
try {
  for ($i = 0; $i -lt 100 -and -not (Test-Path $portFile); $i++) { Start-Sleep -Milliseconds 200 }
  Start-Sleep -Milliseconds 500
  $debug = (Get-Content $portFile)[0]
  $page = (Invoke-RestMethod "http://127.0.0.1:$debug/json/list") | Where-Object { $_.type -eq 'page' } | Select-Object -First 1
  $ws = New-Object System.Net.WebSockets.ClientWebSocket
  $none = [Threading.CancellationToken]::None
  $ws.ConnectAsync([Uri]$page.webSocketDebuggerUrl, $none).Wait()
  $script:id = 0
  $script:problems = @()

  function Send-Cdp($method, $params = @{}) {
    $script:id++
    $json = @{ id = $script:id; method = $method; params = $params } | ConvertTo-Json -Depth 8 -Compress
    $bytes = [Text.Encoding]::UTF8.GetBytes($json)
    $ws.SendAsync([ArraySegment[byte]]::new($bytes), 'Text', $true, $none).Wait()
    while ($true) {
      $stream = New-Object IO.MemoryStream
      do {
        $buffer = [ArraySegment[byte]]::new((New-Object byte[] 65536))
        $task = $ws.ReceiveAsync($buffer, $none)
        if (-not $task.Wait(60000)) { throw "No answer to $method" }
        $stream.Write($buffer.Array, 0, $task.Result.Count)
      } until ($task.Result.EndOfMessage)
      $msg = [Text.Encoding]::UTF8.GetString($stream.ToArray()) | ConvertFrom-Json
      if ($msg.method -eq 'Runtime.exceptionThrown') { $script:problems += $msg.params.exceptionDetails.exception.description }
      if ($msg.method -eq 'Log.entryAdded' -and $msg.params.entry.level -eq 'error' -and $msg.params.entry.text -notmatch 'status of (502|409|401)' -and -not ($msg.params.entry.text -match 'status of 400' -and $msg.params.entry.url -match '/api/(os|import|timers)$')) { $script:problems += "$($msg.params.entry.text) $($msg.params.entry.url)" }
      if ($msg.id -eq $script:id) {
        if ($msg.error) { throw "$method : $($msg.error.message)" }
        return $msg.result
      }
    }
  }

  # Some steps provoke an error on purpose, so 502, 409 and 401 answers, and 400 of a wrong export key or server name, are not counted as problems.
  Send-Cdp 'Runtime.enable' | Out-Null
  Send-Cdp 'Log.enable' | Out-Null
  Send-Cdp 'Page.enable' | Out-Null
  Send-Cdp 'Browser.setDownloadBehavior' @{ behavior = 'allow'; downloadPath = (Join-Path $out 'downloads') } | Out-Null
  Send-Cdp 'Emulation.setDeviceMetricsOverride' @{ width = 1440; height = 900; deviceScaleFactor = 1; mobile = $false } | Out-Null
  # A run that was stopped may have left a folded menu or another theme behind.
  Send-Cdp 'Storage.clearDataForOrigin' @{ origin = "https://127.0.0.1:$Port"; storageTypes = 'local_storage' } | Out-Null
  Send-Cdp 'Page.navigate' @{ url = "https://127.0.0.1:$Port/" } | Out-Null
  Start-Sleep -Seconds 1

  $parts = [regex]::Split((Get-Content -Raw (Join-Path $PSScriptRoot "$Steps.js")), '(?m)^//# ')
  $helpers = [regex]::Split((Get-Content -Raw (Join-Path $PSScriptRoot 'ui-check.js')), '(?m)^//# ')[0]
  $password = [regex]::Match((Get-Content -Raw $outFile), 'Password: (\S+)').Groups[1].Value
  if (-not $password) { throw 'The demo printed no password' }
  foreach ($part in $parts[1..($parts.Length - 1)]) {
    $name, $code = $part -split "\r?\n", 2
    $name = $name.Trim()
    $code = $code.Replace('__PASSWORD__', $password).Replace('__CERT__', $certJs).Replace('__KEY__', $keyJs)
    if ($name -like '*phone*') { Send-Cdp 'Emulation.setDeviceMetricsOverride' @{ width = 390; height = 844; deviceScaleFactor = 1; mobile = $true } | Out-Null }
    $r = Send-Cdp 'Runtime.evaluate' @{ expression = "(async () => { $helpers`n$code`n})()"; awaitPromise = $true; returnByValue = $true }
    if ($r.exceptionDetails) { $failed = $true; Write-Output "FAIL $name : $($r.exceptionDetails.exception.description) $($r.exceptionDetails.exception.value)" }
    else { Write-Output "ok   $name $($r.result.value)" }
    $shot = Send-Cdp 'Page.captureScreenshot' @{ format = 'png' }
    [IO.File]::WriteAllBytes((Join-Path $out "$name.png"), [Convert]::FromBase64String($shot.data))
    if ($name -eq $Until) { break }
  }
  if ($script:problems) { $failed = $true; Write-Output 'Errors in the browser console:'; $script:problems | Select-Object -Unique }
  if ($Until -or $Steps -ne 'ui-check') { return }
  # The simulated backup has 70001 bytes: byte i is (i * 7 + i / 256) modulo 256.
  $file = Join-Path $out 'downloads\daily.backup'
  $data = if (Test-Path $file) { [IO.File]::ReadAllBytes($file) } else { @() }
  $same = $data.Length -eq 70001
  for ($i = 0; $same -and $i -lt $data.Length; $i++) { $same = $data[$i] -eq (($i * 7 + [math]::Floor($i / 256)) % 256) }
  if ($same) { Write-Output 'ok   downloaded file is identical' } else { $failed = $true; Write-Output "FAIL downloaded file ($($data.Length) bytes)" }
}
finally {
  try { Send-Cdp 'Browser.close' | Out-Null } catch { }
  Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
  Stop-Process -Id $edge.Id -ErrorAction SilentlyContinue
}
if ($failed) { exit 1 }
Write-Output "Screenshots: $out"
