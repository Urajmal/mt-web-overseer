# Tests the page "Updates and backups" in headless Edge, in the states a real server meets, not only the demo.
# For each state: a fresh data folder under target\updates-check, prepared files, a login made with set-login,
# the program started on it, then the steps of updates-check.js whose pattern matches the state.
# After every step the page is checked for a JavaScript exception, a console error, an error banner or error text in
# the view, because render() turns errors into a banner and repeat() swallows them.
# Usage: powershell -ExecutionPolicy Bypass -File tests\updates-check.ps1     (after: cargo build --release)
#        -Exe PATH tests another build, -Only REGEX runs only the matching states.
param([int]$Port = 8498, [string]$Exe = '', [string]$Only = '')
$ErrorActionPreference = 'Stop'
# In a UTF-8 console, Windows PowerShell would put a byte order mark before the username it pipes to set-login.
try { [Console]::InputEncoding = New-Object Text.UTF8Encoding $false } catch { }
$root = Split-Path $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $root 'target\release\mt-web.exe' }
$out = Join-Path $root 'target\updates-check'
$edgeProfile = Join-Path $out 'profile'
New-Item -ItemType Directory -Force $out, $edgeProfile | Out-Null
Get-ChildItem $out -Filter *.png | Remove-Item
$portFile = Join-Path $edgeProfile 'DevToolsActivePort'
if (Test-Path $portFile) { Remove-Item $portFile }

# A throw-away login, only for these test folders.
$user = 'tester'
$password = 'check-Only-2026-pass'
$now = [int][double]::Parse((Get-Date -UFormat %s))

function Json($v) { $v | ConvertTo-Json -Depth 8 -Compress }
$step = @{ device = 'gone1'; name = 'Old router'; client = 'Old client'; from = '7.1'; to = '7.2'; state = 'paused' }
$real = 'export of a router' * 40
$entry = { param($id, $name, $size) @{ id = $id; time = $now - 3600; kind = 'rsc'; name = $name; folder = 'cx-Old client'; size = $size; client = 'cx'; device = 'gone1'; 'client-name' = 'Old client'; 'device-name' = 'Old router' } }

# name, files written before the start (path below the data folder = content), demo or not.
$states = @(
  @{ name = 'a-empty'; files = @{} },
  @{ name = 'b-first-router'; files = @{} },
  @{ name = 'c-filters'; files = @{} },
  @{ name = 'd-deleted-choice'; files = @{} },
  @{ name = 'e-read'; files = @{} },
  @{ name = 'f-queue-null'; files = @{ 'queue.json' = 'null' } },
  @{ name = 'f-queue-empty-object'; files = @{ 'queue.json' = '{}' } },
  @{ name = 'f-queue-steps-null'; files = @{ 'queue.json' = '{"steps":null}' } },
  @{ name = 'f-queue-no-steps'; files = @{ 'queue.json' = '{"run":"x","kind":"routeros"}' } },
  @{ name = 'f-queue-damaged'; files = @{ 'queue.json' = '{"run":' } },
  @{ name = 'f-queue-odd-step'; files = @{ 'queue.json' = (Json @{ run = 'q0'; kind = 'routeros'; started = $now - 7200; ended = $now - 7000; steps = @($step, @{}) }) } },
  @{ name = 'g-backups-missing-file'; files = @{ 'backups\index.json' = (Json @((& $entry 'breal' 'real.rsc' $real.Length), (& $entry 'bgone' 'missing.rsc' 5))); 'backups\cx-Old client\real.rsc' = $real } },
  @{ name = 'g-backups-empty-folder'; files = @{ 'backups\.keep' = '' } },
  @{ name = 'h-checks'; files = @{} },
  @{ name = 'demo'; demo = $true; files = @{} }
)
if ($Only) { $states = @($states | Where-Object { $_.name -match $Only }) }

$parts = [regex]::Split((Get-Content -Raw (Join-Path $PSScriptRoot 'updates-check.js')), '(?m)^//# ')
$helpers = $parts[0]
$steps = foreach ($part in $parts[1..($parts.Length - 1)]) {
  $head, $code = $part -split "\r?\n", 2
  $pattern, $name = $head.Trim() -split ' ', 2
  @{ pattern = $pattern; name = $name; code = $code }
}
$health = @'
const v = document.getElementById('view');
const out = [];
const bad = [...v.querySelectorAll('.banner')].filter((b) => !b.classList.contains('note') && !b.classList.contains('warn'));
if (bad.length) out.push('error banner: ' + bad.map((b) => b.textContent).join(' | '));
if (/Cannot read propert|is not a function|is not iterable|TypeError|ReferenceError/.test(v.textContent)) out.push('JavaScript error text in the view');
if (/\bNaN\b|Invalid Date|undefined/.test(v.textContent)) out.push('NaN, Invalid Date or undefined in the view');
if (document.getElementById('login').hidden && v.dataset.section === 'updates' && !document.getElementById('routers')) out.push('no routers table');
return out.join('; ');
'@

$edge = Start-Process "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe" "--headless=new --remote-debugging-port=0 --user-data-dir=`"$edgeProfile`" --no-first-run --ignore-certificate-errors --window-size=1440,900 about:blank" -PassThru
$script:app = $null
$total = 0
$passed = 0
$failures = @()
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
        if (-not $task.Wait(120000)) { throw "No answer to $method" }
        $stream.Write($buffer.Array, 0, $task.Result.Count)
      } until ($task.Result.EndOfMessage)
      $msg = [Text.Encoding]::UTF8.GetString($stream.ToArray()) | ConvertFrom-Json
      if ($msg.method -eq 'Runtime.exceptionThrown') { $script:problems += "exception: $($msg.params.exceptionDetails.exception.description) $($msg.params.exceptionDetails.text)" }
      # A router at a documentation address never answers, so its update check fails with 502 or 504 on purpose.
      if ($msg.method -eq 'Log.entryAdded' -and $msg.params.entry.level -eq 'error' -and $msg.params.entry.text -notmatch 'status of (502|504|401)') { $script:problems += "console: $($msg.params.entry.text) $($msg.params.entry.url)" }
      if ($msg.id -eq $script:id) {
        if ($msg.error) { throw "$method : $($msg.error.message)" }
        return $msg.result
      }
    }
  }
  function Eval($code) {
    $r = Send-Cdp 'Runtime.evaluate' @{ expression = "(async () => { $helpers`n$code`n})()"; awaitPromise = $true; returnByValue = $true }
    if ($r.exceptionDetails) { return @{ ok = $false; text = "$($r.exceptionDetails.exception.description) $($r.exceptionDetails.exception.value)" } }
    return @{ ok = $true; text = [string]$r.result.value }
  }
  function Open-Page {
    # Through about:blank, because a navigation that changes only the part after # would not load the page again.
    Send-Cdp 'Page.navigate' @{ url = 'about:blank' } | Out-Null
    Start-Sleep -Milliseconds 200
    Send-Cdp 'Page.navigate' @{ url = "https://127.0.0.1:$Port/#/updates" } | Out-Null
    Start-Sleep -Milliseconds 800
  }
  function Stop-App {
    if ($script:app) { Stop-Process -Id $script:app.Id -ErrorAction SilentlyContinue; $script:app.WaitForExit(10000) | Out-Null; $script:app = $null }
  }
  function Start-App($dir, $demo) {
    $argList = if ($demo) { "--demo --port $Port" } else { "--data `"$dir`" --port $Port" }
    $script:app = Start-Process $Exe $argList -WorkingDirectory $dir -PassThru -WindowStyle Hidden -RedirectStandardOutput (Join-Path $dir 'program.txt') -RedirectStandardError (Join-Path $dir 'errors.txt')
    for ($i = 0; $i -lt 100; $i++) {
      try { $c = New-Object Net.Sockets.TcpClient('127.0.0.1', $Port); $c.Close(); return } catch { Start-Sleep -Milliseconds 100 }
      if ($script:app.HasExited) { throw "the program stopped at start: $(Get-Content -Raw (Join-Path $dir 'errors.txt'))" }
    }
    throw 'the program does not listen'
  }
  function Write-Files($dir, $files) {
    foreach ($k in $files.Keys) {
      $path = Join-Path $dir $k
      New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
      $text = if ($files[$k] -is [string]) { $files[$k] } else { Json $files[$k] }
      [IO.File]::WriteAllText($path, $text)
    }
  }
  function Shot($name) {
    $shot = Send-Cdp 'Page.captureScreenshot' @{ format = 'png' }
    [IO.File]::WriteAllBytes((Join-Path $out "$name.png"), [Convert]::FromBase64String($shot.data))
  }

  Send-Cdp 'Runtime.enable' | Out-Null
  Send-Cdp 'Log.enable' | Out-Null
  Send-Cdp 'Page.enable' | Out-Null
  $desk = @{ width = 1440; height = 900; deviceScaleFactor = 1; mobile = $false }
  $phone = @{ width = 390; height = 844; deviceScaleFactor = 1; mobile = $true }

  foreach ($st in $states) {
    $dir = Join-Path $out "data\$($st.name)"
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory -Force $dir | Out-Null
    Write-Files $dir $st.files
    $login = "$user`n$password"
    if ($st.demo) { $login = $null } else { $login | & $Exe set-login --data $dir --stdin | Out-Null; if ($LASTEXITCODE) { throw "set-login failed in $($st.name)" } }
    Start-App $dir $st.demo
    $pass = if ($st.demo) { Start-Sleep -Milliseconds 500; [regex]::Match((Get-Content -Raw (Join-Path $dir 'program.txt')), 'Password: (\S+)').Groups[1].Value } else { $password }
    $who = if ($st.demo) { 'demo' } else { $user }
    Send-Cdp 'Emulation.setDeviceMetricsOverride' $desk | Out-Null
    Open-Page
    $mine = @($steps | Where-Object { $st.name -match $_.pattern })
    if (-not $mine) { throw "no steps for $($st.name)" }
    foreach ($s in $mine) {
      $total++
      $script:problems = @()
      $code = $s.code.Replace('__USER__', $user).Replace('__PASSWORD__', $password).Replace('__LOGIN__', $who).Replace('__LOGINPASS__', $pass)
      $r = Eval $code
      $said = $r.text
      # Steps can ask for a reload of the page, or for a restart of the program with changed files.
      if ($r.ok -and $said -like 'RESTART *') {
        Stop-App
        Write-Files $dir ($said.Substring(8) | ConvertFrom-Json | ForEach-Object { $h = @{}; $_.PSObject.Properties | ForEach-Object { $h[$_.Name] = $_.Value }; $h })
        Start-App $dir $st.demo
        Open-Page
        $said = 'restarted'
      } elseif ($r.ok -and $said -eq 'RELOAD') { Open-Page; $said = 'reloaded' }
      Start-Sleep -Milliseconds 300
      $h = Eval $health
      $why = @()
      if (-not $r.ok) { $why += $r.text }
      if ($h.text) { $why += $h.text }
      $why += $script:problems | Select-Object -Unique
      if ($why) { $failures += "FAIL: $($st.name) $($s.name) $($why -join '; ')"; Write-Output "FAIL $($st.name) $($s.name): $($why -join '; ')" }
      else { $passed++; Write-Output "ok   $($st.name) $($s.name) $said" }
    }
    Shot "$($st.name)"
    Send-Cdp 'Emulation.setDeviceMetricsOverride' $phone | Out-Null
    Start-Sleep -Milliseconds 600
    $total++
    $script:problems = @()
    $h = Eval $health
    $why = @($h.text) + @($script:problems) | Where-Object { $_ }
    if ($why) { $failures += "FAIL: $($st.name) phone $($why -join '; ')"; Write-Output "FAIL $($st.name) phone: $($why -join '; ')" } else { $passed++; Write-Output "ok   $($st.name) phone" }
    Shot "$($st.name)-phone"
    Stop-App
  }
}
finally {
  try { Send-Cdp 'Browser.close' | Out-Null } catch { }
  Stop-App
  Stop-Process -Id $edge.Id -ErrorAction SilentlyContinue
}
Write-Output "Screenshots: $out"
if ($failures) { $failures | ForEach-Object { Write-Output $_ }; Write-Output "RESULT: FAIL $passed/$total"; exit 1 }
Write-Output "RESULT: PASS $passed/$total"
exit 0
