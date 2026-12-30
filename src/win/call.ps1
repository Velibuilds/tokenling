# Starts or ends Claude's own voice call, after a click on the card.
# There is no link for it, so this presses that one button through Windows accessibility.
# It presses nothing else: approvals stay with the person.
param([ValidateSet('start', 'hangup', 'check')][string]$Mode = 'check')
$out = New-Object IO.StreamWriter([Console]::OpenStandardOutput(), (New-Object Text.UTF8Encoding($false)))
$out.AutoFlush = $true
function Say($state, $text) { $out.WriteLine((ConvertTo-Json @{ kind = 'call'; state = $state; status = $text } -Compress)) }
try { Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes } catch { Say 'idle' 'Now press Talk to Claude in the app'; exit }
$A = [System.Windows.Automation.AutomationElement]; $T = [System.Windows.Automation.TreeScope]

function Find($name) {
  $isButton = New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
  $byName = New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name, [System.Windows.Automation.PropertyConditionFlags]::IgnoreCase)
  $both = New-Object System.Windows.Automation.AndCondition($isButton, $byName)
  foreach ($p in (Get-Process -Name claude -ErrorAction SilentlyContinue)) {
    if ($p.MainWindowHandle -eq [IntPtr]::Zero) { continue }
    try { $e = $A::FromHandle($p.MainWindowHandle).FindFirst($T::Descendants, $both); if ($e -and $e.Current.IsEnabled) { return $e } } catch { }
  }
}
function Press($e) { try { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); $true } catch { $false } }

if ($Mode -eq 'check') { if (Find 'End call') { Say 'live' 'Already on a call in Claude' } else { Say 'none' '' }; exit }
if ($Mode -eq 'hangup') { $e = Find 'End call'; if ($e) { [void](Press $e) }; Say 'idle' 'Call ended'; exit }

$start = Get-Date; $pressed = $null; $tries = 0; $live = $false
Start-Sleep -Milliseconds 3500
while (((Get-Date) - $start).TotalSeconds -lt 90) {
  if (Find 'End call') { $live = $true; break }
  $age = ((Get-Date) - $start).TotalSeconds
  if ($pressed) { if (((Get-Date) - $pressed).TotalSeconds -gt 15) { Say 'dialing' 'Check Claude: it may want the microphone' } }
  elseif ($tries -ge 4) { Say 'dialing' 'Press Talk to Claude (sound bars) in the app' }
  else {
    $e = Find 'Talk to Claude'
    if ($e) { $tries++; if (Press $e) { $pressed = Get-Date } }
    elseif ($age -gt 30) { Say 'dialing' 'Press Talk to Claude (sound bars) in the app' }
    elseif ($age -gt 10) { Say 'dialing' 'Waiting: answer any question in Claude' }
  }
  Start-Sleep -Milliseconds 700
}
if (-not $live) { Say 'idle' "The call didn't start. Try again."; exit }
Say 'live' 'On a call. Approvals show in Claude.'
$missed = 0
while ($missed -lt 2) { Start-Sleep -Seconds 2; if (Find 'End call') { $missed = 0 } else { $missed++ } }
Say 'idle' 'Call ended'
