# Runs beside the cards on Windows. Tells them what is playing, and keeps them just above the wallpaper.
# Reads one command per line, writes one JSON object per line. Ends when the cards close.
$ErrorActionPreference = 'Continue'
$out = New-Object IO.StreamWriter([Console]::OpenStandardOutput(), (New-Object Text.UTF8Encoding($false)))
$out.AutoFlush = $true
$in = New-Object IO.StreamReader([Console]::OpenStandardInput())
function Send($o) { $out.WriteLine((ConvertTo-Json $o -Compress -Depth 4)) }

Add-Type -TypeDefinition @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Desk {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint c);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int g, uint f);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct DD { public int cb;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string Name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string Text; public int Flags;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string ID; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string Key; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern bool EnumDisplayDevicesW(string d, uint i, ref DD o, uint f);
  static string Cls(IntPtr h) { var b = new StringBuilder(64); GetClassNameW(h, b, 64); return b.ToString(); }
  public static void Aware() { try { SetProcessDpiAwarenessContext(new IntPtr(-4)); } catch {} }
  public static string Id(string dev) { var d = new DD(); d.cb = Marshal.SizeOf(typeof(DD)); return EnumDisplayDevicesW(dev, 0, ref d, 1) ? d.ID : ""; }
  // Same rule as PixelWidgets: right above the desktop, below every normal window.
  public static void Settle(long[] list) {
    var ours = new HashSet<long>(list); IntPtr desk = FindWindowW("Progman", null);
    foreach (long v in list) {
      IntPtr h = new IntPtr(v); if (!IsWindowVisible(h)) continue; bool good = false;
      for (IntPtr n = GetWindow(h, 2); n != IntPtr.Zero; n = GetWindow(n, 2)) {
        if (ours.Contains(n.ToInt64()) || !IsWindowVisible(n)) continue;
        string c = Cls(n); good = c == "Progman" || c == "WorkerW"; break; }
      if (desk != IntPtr.Zero && good) continue;
      IntPtr after = new IntPtr(1);
      if (desk != IntPtr.Zero) { after = GetWindow(desk, 3); while (after != IntPtr.Zero && (ours.Contains(after.ToInt64()) || Cls(after) == "WorkerW")) after = GetWindow(after, 3); }
      SetWindowPos(h, after, 0, 0, 0, 0, 0x13); } }
}
'@
[Desk]::Aware()

# Which screen shows the moon wallpaper (WinRust keeps the list in wallpaper.txt).
try {
  Add-Type -AssemblyName System.Windows.Forms
  $list = Join-Path $env:APPDATA 'WinRust\wallpaper.txt'
  if (Test-Path -LiteralPath $list) {
    foreach ($l in (Get-Content -LiteralPath $list -Encoding UTF8)) {
      if ($l.Trim() -match '^monitor=([^\t]+)\t(.+)$') {
        $id = $matches[1]; $file = [IO.Path]::GetFileName($matches[2])
        if ($file -like '*moon*') { foreach ($s in [Windows.Forms.Screen]::AllScreens) { if ([Desk]::Id($s.DeviceName) -eq $id) {
          Send @{ kind = 'moon'; x = $s.Bounds.X + [int]($s.Bounds.Width / 2); y = $s.Bounds.Y + [int]($s.Bounds.Height / 2) } } } }
      }
    }
  }
} catch { Send @{ kind = 'log'; text = "screen: $_" } }

$manager = $null
try {
  Add-Type -AssemblyName System.Runtime.WindowsRuntime
  $asTask = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
  $asStream = ([System.IO.WindowsRuntimeStreamExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsStreamForRead' -and $_.GetParameters().Count -eq 1 })[0]
  function Await($op, $type) { $t = $asTask.MakeGenericMethod($type).Invoke($null, @($op)); if ($t.Wait(3000)) { return $t.Result } }
  $M = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
  $P = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties, Windows.Media.Control, ContentType = WindowsRuntime]
  $R = [Windows.Storage.Streams.IRandomAccessStreamReference, Windows.Storage.Streams, ContentType = WindowsRuntime]
  $C = [Windows.Storage.Streams.IRandomAccessStreamWithContentType, Windows.Storage.Streams, ContentType = WindowsRuntime]
  $manager = Await ($M::RequestAsync()) $M
} catch { Send @{ kind = 'log'; text = "music: $_" } }

function Cover($props) {
  try {
    if (-not $props.Thumbnail) { return '' }
    $s = Await ($R.GetMethod('OpenReadAsync').Invoke($props.Thumbnail, $null)) $C
    if (-not $s) { return '' }
    $n = $asStream.Invoke($null, @($s)); $m = New-Object IO.MemoryStream; $n.CopyTo($m); $n.Dispose()
    if ($m.Length -eq 0 -or $m.Length -gt 8MB) { return '' }
    return [Convert]::ToBase64String($m.ToArray())
  } catch { return '' }
}

$key = $null; $art = ''; $tries = 0; $last = ''; $next = [DateTime]::MinValue
$line = $in.ReadLineAsync()
while ($true) {
  if ($line.IsCompleted) {
    $cmd = $line.Result; if ($null -eq $cmd) { break }
    $line = $in.ReadLineAsync()
    try {
      if ($cmd -like 'settle *') { [Desk]::Settle([long[]]($cmd.Substring(7).Split(','))) }
      elseif ($manager -and 'play', 'next', 'prev' -contains $cmd) {
        $s = $manager.GetCurrentSession()
        if ($s) {
          if ($cmd -eq 'play') { $op = $s.TryTogglePlayPauseAsync() } elseif ($cmd -eq 'next') { $op = $s.TrySkipNextAsync() } else { $op = $s.TrySkipPreviousAsync() }
          [void](Await $op ([bool])); Start-Sleep -Milliseconds 150; $next = [DateTime]::MinValue
        }
      }
    } catch { Send @{ kind = 'log'; text = "${cmd}: $_" } }
    continue
  }
  if ($manager -and [DateTime]::Now -ge $next) {
    $next = [DateTime]::Now.AddSeconds(1)
    try {
      $s = $manager.GetCurrentSession(); $o = @{ kind = 'media'; has = $false }
      if ($s) {
        $props = Await ($s.TryGetMediaPropertiesAsync()) $P
        $artist = $props.Artist; if (-not $artist) { $artist = $props.AlbumArtist }
        $playing = "$($s.GetPlaybackInfo().PlaybackStatus)" -eq 'Playing'; $t = $s.GetTimelineProperties()
        $pos = ($t.Position - $t.StartTime).TotalSeconds; $dur = ($t.EndTime - $t.StartTime).TotalSeconds
        if ($playing -and $t.LastUpdatedTime.Year -gt 2000) { $pos += ([DateTimeOffset]::Now - $t.LastUpdatedTime).TotalSeconds }
        $o = @{ kind = 'media'; has = $true; playing = $playing; title = "$($props.Title)"; artist = "$artist"; pos = [Math]::Round([Math]::Max(0, [Math]::Min($pos, $dur)), 1); dur = [Math]::Round($dur, 1) }
        $k = "$($props.Title)|$artist"
        if ($k -ne $key) { $key = $k; $art = ''; $tries = 0; Send @{ kind = 'art'; data = '' } }
        if (-not $art -and $tries -lt 5) { $tries++; $art = Cover $props; if ($art) { Send @{ kind = 'art'; data = $art } } }
      }
      $j = ConvertTo-Json $o -Compress; if ($j -ne $last) { $last = $j; $out.WriteLine($j) }
    } catch { }
  }
  Start-Sleep -Milliseconds 60
}
