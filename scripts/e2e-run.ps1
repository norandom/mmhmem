#Requires -Version 5.1
<#
.SYNOPSIS
Driver for the installer end-to-end job (.github/workflows/installer-e2e.yml,
reliable-installers tasks 8.1 and 8.2, Requirement 10).
.DESCRIPTION
One phase per call, so each is a separate, readable CI step. State lives in
-WorkDir (default $env:MMHMEM_E2E_WORKDIR, else <RUNNER_TEMP or TEMP>/mmhmem-e2e):

  site/<tag>/       archives, install.sh, install.ps1, SHA256SUMS(.sig): served
  site/release.json tag, folder, port, base URL, public key and binary hashes
                    of this commit's e2e release; release-old.json the previous
                    version's (same commit, older version number);
                    release-badsig.json this version signed by another key
  home/             the clean user home (seeded)
  seed-manifest.sha256, hkcu-path.json (Windows), state.json, snapshots/, logs/

Phases (harness, task 8.1):

  keygen            new ephemeral zipsign key pair (-KeyFile); prints and
                    exports (GITHUB_OUTPUT public_key) the public key hex
  release           package, sign, render (-BaseUrl http://127.0.0.1:<port>/<folder>),
                    hash and sign SHA256SUMS with the SAME scripts the release
                    uses, from -BinaryDirectory (mmhmem.exe, mmhmem-linux-x86_64,
                    mmhmem-macos-x86_64, mmhmem-macos-aarch64) and -KeyFile.
                    -Role current|old|badsig picks the metadata file and the
                    folder (badsig: badsig-<tag>); -BreakHash renders a wrong
                    SHA-256 into the bootstraps (proves the gate fails)
  seed              create and seed home/, write the SHA-256 manifest and the
                    'seeded' home snapshot; on Windows snapshot
                    HKCU\Environment\Path once per job (a later seed restores it)
  serve             start a local HTTP server (scripts/e2e-http-server.py) on
                    site/; a later phase reuses it, or restarts it if the
                    process in server.pid stopped answering
  agent-diagnostics only after a failure: `claude --version`, `claude mcp get
                    mmhmem` and `claude mcp list` for a throwaway entry in a
                    separate isolated home (diag-home/), env values masked
  install           run the exact user one-liner without a terminal:
                      curl -fsSL <url>/install.sh | sh
                      irm <url>/install.ps1 | iex
                    in the isolated environment of home/ (default path,
                    amended Requirement 4.9: the bootstrap passes --bootstrap)
  assert-installed  for -Run (install, default; menu-install; antigravity;
                     zcode; vibe):
                    exit 0, install record and program in place, every
                    agent's check passed with its own CLI
                    (agent_command=pass), and every seeded file not managed
                    by mmhmem byte-identical
  compare-seed      compare home/ (and HKCU Path) with the manifest;
                    -AllowChanged lists seeded paths that may differ
  stop              stop the server; restore HKCU Path if it changed

Scenarios (task 8.2, scripts/e2e-scenarios.ps1, which describes each):
  pty-selftest cancel-at-review download-404 bad-hash rerun remove
  menu-install install-old bad-signature update update-command invalid-config
  antigravity zcode vibe

Published release (task 9.2, scripts/e2e-published.ps1, which describes each;
.github/workflows/published-install.yml): published-release -Tag <latest>,
published-install (the README one-liner against github.com), assert-published

Isolation (see the workflow header): Linux/macOS get a fresh HOME and TMPDIR,
with XDG_*, CLAUDE_CONFIG_DIR and CODEX_HOME removed so every tool derives its
paths from HOME as on a real machine. Windows cannot get a fresh profile
without admin rights, so USERPROFILE, HOME, HOMEDRIVE/HOMEPATH, APPDATA,
LOCALAPPDATA and TEMP/TMP point into home/, and CODEX_HOME is set to
home\.codex because codex.exe may resolve the profile through the Known
Folder API instead of USERPROFILE. HKCU stays the runner's: the PATH value is
snapshotted by `seed`, compared by `compare-seed` and restored by `stop`.

Windows PowerShell 5.1 and PowerShell 7 (Windows, Linux, macOS) compatible.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory=$true)]
    [ValidateSet('keygen','release','seed','serve','install','assert-installed','compare-seed','stop',
        'pty-selftest','menu-install','rerun','install-old','update','update-command','remove','cancel-at-review',
        'download-404','bad-hash','bad-signature','invalid-config','antigravity','zcode','vibe','agent-diagnostics',
        'published-release','published-install','assert-published')]
    [string]$Phase,
    [string]$WorkDir,
    [string]$Tag,
    [int]$Port=47801,
    [string]$BinaryDirectory,
    [string]$KeyFile,
    [string[]]$AllowChanged=@(),
    [ValidateSet('current','old','badsig')]
    [string]$Role='current',
    [ValidateSet('install','menu-install','antigravity','zcode','vibe','published-install')]
    [string]$Run='install',
    [switch]$BreakHash,
    [int]$TimeoutSeconds=900
)
$ErrorActionPreference='Stop'
$script:Root=Split-Path -Parent $PSScriptRoot
$script:OnWindows=[Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
$script:OnMac=(-not $script:OnWindows) -and ((& uname -s) -ceq 'Darwin')
. (Join-Path $PSScriptRoot 'render-bootstraps.ps1')   # also loads package-release-archives.ps1
. (Join-Path $PSScriptRoot 'sign-release-assets.ps1')
. (Join-Path $PSScriptRoot 'e2e-seed-home.ps1')

if (-not $WorkDir) {
    $WorkDir=$env:MMHMEM_E2E_WORKDIR
    if (-not $WorkDir) {
        $base=$env:RUNNER_TEMP
        if (-not $base) {$base=[IO.Path]::GetTempPath()}
        $WorkDir=Join-Path $base 'mmhmem-e2e'
    }
}
New-Item -ItemType Directory -Path $WorkDir -Force | Out-Null
$WorkDir=(Resolve-Path -LiteralPath $WorkDir).ProviderPath
$script:Site=Join-Path $WorkDir 'site'
$script:SeedHome=Join-Path $WorkDir 'home'
$script:Logs=Join-Path $WorkDir 'logs'
$script:Manifest=Join-Path $WorkDir 'seed-manifest.sha256'
$script:RegistrySnapshot=Join-Path $WorkDir 'hkcu-path.json'
$script:StateFile=Join-Path $WorkDir 'state.json'
$script:WorkDirectory=$WorkDir
New-Item -ItemType Directory -Path $script:Logs -Force | Out-Null
. (Join-Path $PSScriptRoot 'e2e-home-state.ps1')
. (Join-Path $PSScriptRoot 'e2e-scenarios.ps1')
. (Join-Path $PSScriptRoot 'e2e-published.ps1')

function Write-Utf8([string]$Path,[string]$Text) {[IO.File]::WriteAllText($Path,$Text,(New-Object Text.UTF8Encoding($false)))}
function Read-Json([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {throw "Missing $Path (run the earlier phase first)"}
    return ([IO.File]::ReadAllText($Path) | ConvertFrom-Json)
}
function Write-Json([string]$Path,$Value) {Write-Utf8 $Path (($Value | ConvertTo-Json -Depth 8)+"`n")}
function Add-GitHubOutput([string]$Name,[string]$Value) {
    if ($env:GITHUB_OUTPUT) {[IO.File]::AppendAllText($env:GITHUB_OUTPUT,"$Name=$Value`n",(New-Object Text.UTF8Encoding($false)))}
}
function Get-Release {Read-Json (Join-Path $script:Site 'release.json')}

# ---------------------------------------------------------------- keygen ---
function Invoke-KeygenPhase {
    if (-not $KeyFile) {throw '-KeyFile is required'}
    Assert-ZipsignVersion
    if (Test-Path -LiteralPath $KeyFile) {throw "$KeyFile already exists; an ephemeral key is never reused"}
    $parent=Split-Path -Parent $KeyFile
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {New-Item -ItemType Directory -Path $parent -Force | Out-Null}
    $public=$KeyFile+'.pub'
    $null=Invoke-Zipsign @('gen-key',$KeyFile,$public)
    $hex=(([IO.File]::ReadAllBytes($public) | ForEach-Object {$_.ToString('x2')}) -join '')
    if ($hex.Length -ne 64) {throw 'Unexpected public key length'}
    Write-Utf8 ($KeyFile+'.pub.hex') $hex
    Add-GitHubOutput 'public_key' $hex
    Write-Host "Ephemeral e2e release key: $hex"
}

# --------------------------------------------------------------- release ---
# A release_keys.rs-shaped file listing only the ephemeral key, so
# Open-ReleaseSigning's fail-closed "key must be embedded" check passes for
# the e2e build (which embeds this key, see the workflow) and nothing else.
function Write-E2EKeyList([string]$PublicHex,[string]$Path) {
    $bytes=for ($i=0;$i -lt 64;$i+=2) {'0x'+$PublicHex.Substring($i,2)}
    Write-Utf8 $Path ("pub const RELEASE_PUBLIC_KEYS: &[[u8; 32]] = &[`n    [$($bytes -join ', ')],`n];`n")
}
# A deliberately broken release (workflow input sabotage=wrong-hash): the
# bootstraps carry a wrong SHA-256 for every archive, so the job must fail.
function Write-WrongBootstrapHashes([string]$ReleaseTag,[string]$Directory) {
    foreach ($name in @('install.sh','install.ps1')) {
        $path=Join-Path $Directory $name
        $text=[IO.File]::ReadAllText($path)
        foreach ($t in (Get-ReleaseArchiveTargets $ReleaseTag)) {
            $hash=(Get-FileHash -LiteralPath (Join-Path $Directory $t.Archive) -Algorithm SHA256).Hash.ToLowerInvariant()
            $text=$text.Replace($hash,$(if ($hash[0] -ceq '0') {'1'} else {'0'})+$hash.Substring(1))
        }
        Write-Utf8 $path $text
    }
    Write-Host '::warning::SABOTAGE: the bootstraps were rendered with wrong SHA-256 values; this run must fail'
}
function Invoke-ReleasePhase {
    if (-not $Tag -or -not $BinaryDirectory -or -not $KeyFile) {throw '-Tag, -BinaryDirectory and -KeyFile are required'}
    $names=[ordered]@{'windows'='mmhmem.exe';'linux'='mmhmem-linux-x86_64';'macos-x86_64'='mmhmem-macos-x86_64';'macos-aarch64'='mmhmem-macos-aarch64'}
    $sources=@{};$binaries=[ordered]@{}
    foreach ($key in $names.Keys) {
        $sources[$key]=Join-Path $BinaryDirectory $names[$key]
        if (Test-Path -LiteralPath $sources[$key] -PathType Leaf) {$binaries[$key]=(Get-FileHash -LiteralPath $sources[$key] -Algorithm SHA256).Hash.ToLowerInvariant()}
    }
    $folder=if ($Role -ceq 'badsig') {"badsig-$Tag"} else {$Tag}
    $meta=Join-Path $script:Site $(if ($Role -ceq 'current') {'release.json'} else {"release-$Role.json"})
    $baseUrl="http://127.0.0.1:$Port/$folder"
    $tagDir=Join-Path $script:Site $folder
    if (Test-Path -LiteralPath $tagDir) {Remove-Item -LiteralPath $tagDir -Recurse -Force}
    $scratch=Join-Path $WorkDir ('signing-'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $scratch | Out-Null
    $signing=$null
    try {
        $public=Join-Path $scratch 'derived.pub'
        $null=Invoke-Zipsign @('gen-key','--extract',$KeyFile,$public,'--force')
        $publicHex=(([IO.File]::ReadAllBytes($public) | ForEach-Object {$_.ToString('x2')}) -join '')
        $keyList=Join-Path $scratch 'release_keys.rs'
        Write-E2EKeyList $publicHex $keyList
        $signing=Open-ReleaseSigning (Join-Path $scratch 'key') ([Convert]::ToBase64String([IO.File]::ReadAllBytes($KeyFile))) $keyList
        # Same order as publish-ci-release.ps1: archives, sign, render, hash, sign sums.
        $archives=New-ReleaseArchives $Tag $sources $tagDir
        Invoke-ReleaseSigning $archives $signing
        $scripts=Write-RenderedBootstraps $Tag $tagDir $tagDir $baseUrl
        if ($BreakHash) {Write-WrongBootstrapHashes $Tag $tagDir}
        $null=Write-ReleaseChecksums $tagDir
        $null=Write-ReleaseChecksumSignature $tagDir $signing
        $files=[ordered]@{}
        foreach ($f in (Get-ChildItem -LiteralPath $tagDir -File | Sort-Object Name)) {
            $files[$f.Name]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        }
        Write-Json $meta ([ordered]@{tag=$Tag;role=$Role;folder=$folder;port=$Port;base_url=$baseUrl;public_key=$publicHex;binaries=$binaries;files=$files})
        Write-Host "Release $Tag ($Role) staged in $tagDir ($(@($archives).Count) signed archives, $($scripts -join ', '), SHA256SUMS, SHA256SUMS.sig)"
        Write-Host "Base URL: $baseUrl"
    } finally {
        Close-ReleaseSigning $signing
        Remove-Item -LiteralPath $scratch -Recurse -Force -ErrorAction SilentlyContinue
    }
}

# ------------------------------------------------------------------ seed ---
function Get-UserPathSnapshot {
    $key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    try {
        if (-not $key -or ($key.GetValueNames() -notcontains 'Path')) {return [ordered]@{exists=$false;kind='';value=''}}
        return [ordered]@{exists=$true;kind=[string]$key.GetValueKind('Path');value=[string]$key.GetValue('Path','',[Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)}
    } finally {if ($key) {$key.Close()}}
}
# Programs still running from the home (mmhmem stdio started by a check, an
# agent CLI) would keep files open; a new seed starts without them. That
# includes the home's own OpenCode background service, found by the process
# id in its state file (never any other OpenCode service). A scenario that
# left one running has already failed (Wait-NoLeftoverProcesses).
function Stop-HomeProcesses {
    $state=Join-Path $script:SeedHome '.local/state/opencode/service.json'
    if (Test-Path -LiteralPath $state -PathType Leaf) {
        $id=0
        try {$id=[int](Read-Json $state).pid} catch {}
        $p=if ($id) {Get-Process -Id $id -ErrorAction SilentlyContinue} else {$null}
        if ($p -and $p.ProcessName -like 'opencode*') {
            Write-Host "Stopping the home's OpenCode service (pid $id) left from an earlier scenario"
            Stop-Process -Id $id -Force -ErrorAction SilentlyContinue
        }
    }
    $prefix=$script:SeedHome.TrimEnd('\','/')+[IO.Path]::DirectorySeparatorChar
    foreach ($p in @(Get-Process -ErrorAction SilentlyContinue | Where-Object {$_.Path -and $_.Path.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)})) {
        Write-Host "Stopping $($p.Path) (pid $($p.Id)) left from an earlier scenario"
        Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
    }
}
function Invoke-SeedPhase {
    $first=-not (Test-Path -LiteralPath $script:StateFile)
    if (Test-Path -LiteralPath $script:SeedHome) {
        Stop-HomeProcesses
        # An agent CLI's helper may still hold a log file for a moment.
        for ($try=1;;$try++) {
            try {Remove-Item -LiteralPath $script:SeedHome -Recurse -Force -ErrorAction Stop;break}
            catch {if ($try -ge 30) {throw};Start-Sleep -Seconds 1}
        }
    }
    & (Join-Path $PSScriptRoot 'e2e-seed-home.ps1') -Destination $script:SeedHome -Manifest $script:Manifest
    $state=[ordered]@{home=$script:SeedHome;os=$(if ($script:OnWindows) {'windows'} elseif ($script:OnMac) {'macos'} else {'linux'})
        orig_home=$env:HOME;orig_userprofile=$env:USERPROFILE;orig_appdata=$env:APPDATA;orig_localappdata=$env:LOCALAPPDATA}
    # A later seed keeps the runner's original profile variables.
    if (-not $first) {$state=Read-Json $script:StateFile}
    if ($script:OnWindows) {
        if (Test-Path -LiteralPath $script:RegistrySnapshot) {
            # A later seed in the same job starts from the PATH before the job.
            Restore-UserPath
        } else {
            Write-Json $script:RegistrySnapshot (Get-UserPathSnapshot)
            Write-Host 'Snapshotted HKCU\Environment\Path (the runner''s; Windows cannot get a fresh profile without admin rights)'
        }
    }
    Write-Json $script:StateFile $state
    $null=Get-HomeState 'seeded'
}

# ----------------------------------------------------------------- serve ---
function Get-Python {
    foreach ($candidate in @(@('py','-3'),@('python3'),@('python'))) {
        if (Get-Command $candidate[0] -ErrorAction SilentlyContinue) {
            $path=& $candidate[0] @($candidate | Select-Object -Skip 1) -I -c 'import sys;print(sys.executable)' 2>$null
            if ($LASTEXITCODE -eq 0 -and $path) {return ([string]$path).Trim()}
        }
    }
    throw 'No Python 3 found for the local HTTP server'
}
function Test-Port([int]$Number) {
    try {$c=New-Object Net.Sockets.TcpClient('127.0.0.1',$Number);$c.Close();return $true} catch {return $false}
}
function Test-Url([string]$Url) {
    try {$r=Invoke-WebRequest -UseBasicParsing -Uri $Url -Method Head -TimeoutSec 10;return ($r.StatusCode -eq 200)} catch {return $false}
}
# The server this harness started (server.pid, still running as Python), or $null.
function Get-OwnServer {
    $pidFile=Join-Path $WorkDir 'server.pid'
    if (-not (Test-Path -LiteralPath $pidFile -PathType Leaf)) {return $null}
    $id=0
    if (-not [int]::TryParse(([IO.File]::ReadAllText($pidFile)).Trim(),[ref]$id)) {return $null}
    $p=Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($p -and $p.ProcessName -match '^python') {return $p}
    return $null
}
function Start-Server {
    $release=Get-Release
    $url="$($release.base_url)/install.sh"
    if (Test-Url $url) {Write-Host "Server already serving $($release.base_url)";return}
    # Our own server that stopped answering is replaced; only a process this
    # harness did not start makes the port "taken".
    $own=Get-OwnServer
    if ($own) {
        Write-Host "The harness's server (pid $($own.Id)) does not answer $url; restarting it"
        Stop-Process -Id $own.Id -Force
        $null=$own.WaitForExit(10000)
        Remove-Item -LiteralPath (Join-Path $WorkDir 'server.pid') -Force
        for ($i=0;$i -lt 50 -and (Test-Port $release.port);$i++) {Start-Sleep -Milliseconds 200}
    }
    if (Test-Port $release.port) {throw "Port $($release.port) is taken by another program; the bootstraps were rendered for it"}
    $python=Get-Python
    # The server owns its log files (scripts/e2e-http-server.py): it must keep
    # answering after this step's PowerShell, and any pipe it holds, is gone.
    $quote={param([string]$s) '"'+$s+'"'}
    $arguments=@('-I',(& $quote (Join-Path $PSScriptRoot 'e2e-http-server.py')),[string]$release.port,
        (& $quote $script:Site),(& $quote (Join-Path $script:Logs 'server.out')),(& $quote (Join-Path $script:Logs 'server.log')))
    $options=@{FilePath=$python;ArgumentList=$arguments;PassThru=$true}
    if ($script:OnWindows) {$options['WindowStyle']='Hidden'}
    $server=Start-Process @options
    Write-Utf8 (Join-Path $WorkDir 'server.pid') ([string]$server.Id)
    for ($i=0;$i -lt 100;$i++) {
        if (Test-Url $url) {Write-Host "Serving $script:Site on $($release.base_url) (pid $($server.Id))";return}
        Start-Sleep -Milliseconds 200
    }
    throw "The local HTTP server did not come up; see $(Join-Path $script:Logs 'server.log')"
}

# ------------------------------------------------- isolated environment ---
# -HomeDir: another throwaway home (agent-diagnostics); default the seeded one.
function Get-IsolatedEnvironment([string]$HomeDir) {
    $state=Read-Json $script:StateFile
    $h=if ($HomeDir) {$HomeDir} else {$state.home}
    $vars=[ordered]@{}
    foreach ($name in @('XDG_CONFIG_HOME','XDG_DATA_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','CLAUDE_CONFIG_DIR','CODEX_HOME','OPENCODE_CONFIG','OPENCODE_CONFIG_DIR','ZDOTDIR')) {$vars[$name]=$null}
    # No auto-updates or optional traffic from the agent CLIs during the run.
    $vars['DISABLE_AUTOUPDATER']='1'
    $vars['CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC']='1'
    $vars['OPENCODE_DISABLE_AUTOUPDATE']='true'
    $sep=[IO.Path]::PathSeparator
    if ($script:OnWindows) {
        $local=Join-Path $h 'AppData\Local'
        $temp=Join-Path $local 'Temp'
        New-Item -ItemType Directory -Path (Join-Path $h 'AppData\Roaming'),$temp -Force | Out-Null
        $vars['USERPROFILE']=$h;$vars['HOME']=$h
        $vars['HOMEDRIVE']=$h.Substring(0,2);$vars['HOMEPATH']=$h.Substring(2)
        $vars['APPDATA']=Join-Path $h 'AppData\Roaming';$vars['LOCALAPPDATA']=$local
        $vars['TEMP']=$temp;$vars['TMP']=$temp
        $vars['CODEX_HOME']=Join-Path $h '.codex'
        $dropExact=@()
        if ($state.orig_appdata) {$dropExact+=(Join-Path $state.orig_appdata 'npm')}
        if ($state.orig_localappdata) {$dropExact+=(Join-Path $state.orig_localappdata 'Programs\mmhmem')}
        if ($state.orig_userprofile) {$dropExact+=(Join-Path $state.orig_userprofile '.local\bin')}
    } else {
        $temp=Join-Path $WorkDir 'tmp'
        New-Item -ItemType Directory -Path $temp -Force | Out-Null
        $vars['HOME']=$h;$vars['TMPDIR']=$temp
        $dropExact=@()
        if ($state.orig_home) {$dropExact+=(Join-Path $state.orig_home '.local/bin')}
    }
    # Only the user-level program folders of the runner's own profile are
    # removed from PATH (tool caches such as setup-node live elsewhere, or
    # under the runner's home on macOS, and must stay).
    $kept=@($env:PATH -split [regex]::Escape($sep) | Where-Object {
        $entry=$_.TrimEnd('\','/')
        $entry -and -not (@($dropExact | Where-Object {$_.TrimEnd('\','/') -eq $entry}).Count)
    })
    $vars['PATH']=$kept -join $sep
    return $vars
}
# Sets (or, for $null, removes) a variable of this process. A $null passed
# as a [string] reaches .NET as '', and pwsh 7 (.NET 9 and later) then sets
# an EMPTY variable instead of removing it: Claude Code took
# CLAUDE_CONFIG_DIR='' for the current folder (research.md section 8).
# [NullString]::Value removes it in both editions.
function Set-ProcessVariable([string]$Name,$Value) {
    if ($null -eq $Value) {[Environment]::SetEnvironmentVariable($Name,[NullString]::Value)}
    else {[Environment]::SetEnvironmentVariable($Name,[string]$Value)}
}
# Runs a program with the isolated environment, stdin from a file holding
# -StdinText (empty by default, so there is no terminal), output to
# logs/<Name>.out|.err. Returns the exit code.
function Invoke-Isolated([string]$Name,[string]$FilePath,[string]$Arguments,[string]$HomeDir,[string]$StdinText='') {
    $vars=Get-IsolatedEnvironment $HomeDir
    $state=Read-Json $script:StateFile
    if ($HomeDir) {$state.home=$HomeDir}
    $saved=@{}
    foreach ($k in $vars.Keys) {$saved[$k]=[Environment]::GetEnvironmentVariable($k)}
    $stdin=Join-Path $script:Logs "$Name.stdin";Write-Utf8 $stdin $StdinText
    $out=Join-Path $script:Logs "$Name.out";$err=Join-Path $script:Logs "$Name.err"
    try {
        foreach ($k in $vars.Keys) {Set-ProcessVariable $k $vars[$k]}
        $options=@{FilePath=$FilePath;ArgumentList=$Arguments;PassThru=$true;WorkingDirectory=$state.home
            RedirectStandardInput=$stdin;RedirectStandardOutput=$out;RedirectStandardError=$err}
        if ($script:OnWindows) {$options['NoNewWindow']=$true}
        $process=Start-Process @options
        $null=$process.Handle   # keeps ExitCode readable after exit (Windows PowerShell)
        if (-not $process.WaitForExit($TimeoutSeconds*1000)) {
            try {$process.Kill()} catch {}
            throw "$Name did not finish within $TimeoutSeconds s"
        }
        $code=$process.ExitCode
    } finally {
        foreach ($k in $saved.Keys) {Set-ProcessVariable $k $saved[$k]}
    }
    Write-Utf8 (Join-Path $script:Logs "$Name.exit") ([string]$code)
    Write-Host "----- $Name output (exit $code) -----"
    foreach ($file in @($out,$err)) {if ((Test-Path -LiteralPath $file) -and (Get-Item -LiteralPath $file).Length) {Get-Content -LiteralPath $file -Encoding UTF8 | ForEach-Object {Write-Host $_}}}
    return $code
}

# --------------------------------------------------------------- install ---
# The exact user one-liner. -NoProfile/-NonInteractive keep the runner's
# profile out; `exit $LASTEXITCODE` only hands setup's exit code to the
# harness (install.ps1 never calls exit itself, so a terminal stays open).
function Get-OneLiner([string]$BaseUrl) {
    if ($script:OnWindows) {
        $shell=Get-ShellPath   # same edition as this step: powershell.exe 5.1 or pwsh
        return @{File=$shell;Arguments="-NoProfile -NonInteractive -Command `"irm '$BaseUrl/install.ps1' | iex; exit `$LASTEXITCODE`""}
    }
    $line="curl -fsSL '$BaseUrl/install.sh' | sh"
    # setsid: no controlling terminal, so the bootstrap's /dev/tty probe fails
    # as it does for a user piping into sh from a non-interactive session.
    if (Get-Command setsid -ErrorAction SilentlyContinue) {return @{File='setsid';Arguments="-w /bin/sh -c `"$line`""}}
    return @{File='/bin/sh';Arguments="-c `"$line`""}
}
function Invoke-InstallPhase {
    Start-Server
    $release=Get-Release
    $command=Get-OneLiner $release.base_url
    Write-Host "Running the one-liner: $($command.Arguments)"
    $code=Invoke-Isolated 'install' $command.File $command.Arguments
    if ($code -ne 0) {throw "The install one-liner exited with $code"}
}

# ------------------------------------------------------ assert-installed ---
function Get-ExpectedLayout {
    $h=$script:SeedHome
    if ($script:OnWindows) {return @{Record=(Join-Path $h 'AppData\Local\mmhmem\install.json');Binary=(Join-Path $h 'AppData\Local\Programs\mmhmem\mmhmem.exe')}}
    if ($script:OnMac) {return @{Record=(Join-Path $h 'Library/Application Support/mmhmem/install.json');Binary=(Join-Path $h '.local/bin/mmhmem')}}
    return @{Record=(Join-Path $h '.local/state/mmhmem/install.json');Binary=(Join-Path $h '.local/bin/mmhmem')}
}
# Files the default install may change: the three agents' MCP entries and
# OpenCode's read-routing plugin (a new file). OpenCode: setup edits the file
# that already holds an mmhmem entry, else opencode.jsonc (opencode.rs); the
# seed has both files, neither with mmhmem. The Claude Code and Codex hook
# files are compared parsed instead (Compare-ClaudeSettings, Compare-HooksFile).
$script:ManagedSeedFiles=@('.claude.json','.codex/config.toml','.config/opencode/opencode.jsonc','.config/opencode/plugins/mmhmem-read-routing.js')
# Install record keys of the agents the job installs (claude, codex, opencode).
$script:ExpectedAgents=@('claude_code','codex','opencode')
# What each agent's own CLI must answer in the check (the agent_command
# step). The real CLIs are on PATH, so every one must confirm mmhmem:
# `claude mcp get mmhmem` (a stdio server needs no login), `codex mcp get
# mmhmem`, `opencode mcp list`. Change an entry only after reading a runner's
# logs shows that a CLI cannot confirm without an account, and then name the
# reason here; never to make a run pass.
$script:AgentCommandExpectation=@{claude_code='pass';codex='pass';opencode='pass'}
$script:AgentLabels=@{claude_code='Claude Code';codex='Codex';opencode='OpenCode'}
function Invoke-AssertInstalledPhase {
    $exitFile=Join-Path $script:Logs "$Run.exit"
    if (-not (Test-Path -LiteralPath $exitFile)) {throw "No $Run run recorded"}
    $failures=New-Object System.Collections.Generic.List[string]
    if (([IO.File]::ReadAllText($exitFile)).Trim() -ne '0') {$failures.Add("$Run exit code is not 0")}
    $layout=Get-ExpectedLayout
    if (-not (Test-Path -LiteralPath $layout.Record -PathType Leaf)) {$failures.Add("no install record at $($layout.Record)")}
    if (-not (Test-Path -LiteralPath $layout.Binary -PathType Leaf)) {$failures.Add("no program at $($layout.Binary)")}
    if (-not $failures.Count) {
        $record=Read-Json $layout.Record
        $hash=(Get-FileHash -LiteralPath $layout.Binary -Algorithm SHA256).Hash.ToLowerInvariant()
        if (-not $record.binary -or ([string]$record.binary.sha256).ToLowerInvariant() -cne $hash) {$failures.Add('the program does not match the SHA-256 in the install record')}
        $release=Get-Release
        if ([string]$record.release -cne $release.tag) {$failures.Add("the install record names $($record.release), not $($release.tag)")}
        if ($release.binaries -and $hash -cne [string]$release.binaries.(Get-PlatformKey)) {$failures.Add('the installed program is not the released build')}
        $output=Read-Log $Run
        foreach ($agent in $script:ExpectedAgents) {
            $entry=$null
            if ($record.agents) {$entry=$record.agents.$agent}
            if (-not $entry) {$failures.Add("the install record has no $agent entry");continue}
            if (-not (Test-AgentCheckOk $agent $entry)) {$failures.Add("$agent did not pass its check")}
            # The read-routing hook is on by default.
            if (-not $entry.features -or $entry.features.read_hook -ne $true) {$failures.Add("$agent was installed without the read-routing hook")}
            $details=@($entry.last_check.details)
            $steps=@($details | ForEach-Object {"$($_.step)=$($_.outcome)"}) -join ' '
            Write-Host "$agent check: $($entry.last_check.result) ($steps)"
            foreach ($d in $details) {if ([string]$d.outcome -ceq 'fail') {$failures.Add("$agent check step $($d.step) failed")}}
            $own=@($details | Where-Object {[string]$_.step -ceq 'agent_command'} | ForEach-Object {[string]$_.outcome})
            $want=$script:AgentCommandExpectation[$agent]
            if ($own.Count -ne 1 -or $own[0] -cne $want) {$failures.Add("$agent's own CLI check (agent_command) is '$($own -join ',')', expected '$want'")}
            # U+2714 then U+2014, as the results print them.
            $line=[string][char]0x2714+' '+$script:AgentLabels[$agent]+' '+[char]0x2014+' mmhmem connected'
            if (-not $output.Contains($line)) {$failures.Add("the output has no line '$line'")}
        }
    }
    $compare=Compare-Seed ($script:ManagedSeedFiles+$AllowChanged) $true -HooksInstalled
    foreach ($f in $compare) {$failures.Add($f)}
    # Claude Code may rewrite ~/.claude.json itself: compared parsed.
    $seeded=Read-HomeState 'seeded'
    $now=Get-HomeState "after-$Run"
    foreach ($f in (Compare-ClaudeJson $seeded.claude_json $now.claude_json 'installed' $now.claude_settings)) {$failures.Add($f)}
    $failures.AddRange([string[]]@(Get-BootstrapLeftovers | ForEach-Object {"the bootstrap left $_"}))
    # The checks start mmhmem (and, through `opencode mcp list`, OpenCode's
    # background service); setup must not leave either running.
    $failures.AddRange([string[]]@(Wait-NoLeftoverProcesses | ForEach-Object {"still running after setup finished: $_"}))
    if ($failures.Count) {foreach ($f in $failures) {Write-Host "FAIL: $f"};throw "assert-installed: $($failures.Count) failure(s)"}
    Write-Host "assert-installed ($Run): OK"
}

# ---------------------------------------------------------- compare-seed ---
# Returns failure messages. Files outside the manifest (install record,
# backups, program, agent caches) are listed but are not failures.
function Compare-Seed([string[]]$Allowed,[bool]$AllowRegistry,[switch]$HooksInstalled) {
    $expected=Read-SeedManifest $script:Manifest
    $seedDir=Join-Path $script:Root 'ci/e2e/seed/home'
    $failures=New-Object System.Collections.Generic.List[string]
    $same=0
    foreach ($rel in $expected.Keys) {
        $path=Join-Path $script:SeedHome $rel
        $allowedHere=@($Allowed | Where-Object {$_ -and ($rel -like $_)}).Count -gt 0
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
            if ($allowedHere) {Write-Host "allowed-missing  $rel"} else {$failures.Add("seeded file missing: $rel")}
            continue
        }
        $hash=(Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($hash -ceq $expected[$rel]) {$same++;continue}
        if ($allowedHere) {Write-Host "allowed-changed  $rel";continue}
        if ($rel -ceq '.claude.json' -or $rel -ceq '.claude/settings.json') {
            # Claude Code rewrites these files itself (e2e-home-state.ps1): parsed.
            $seedClaude=[IO.File]::ReadAllText((Join-Path $seedDir '.claude.json'))
            # Not @(...): that would wrap the returned array once more.
            $claude=if ($rel -ceq '.claude.json') {
                $settings=Join-Path $script:SeedHome '.claude/settings.json'
                Compare-ClaudeJson $seedClaude ([IO.File]::ReadAllText($path)) 'unchanged' $(if (Test-Path -LiteralPath $settings -PathType Leaf) {[IO.File]::ReadAllText($settings)} else {$null})
            } else {
                Compare-ClaudeSettings ([IO.File]::ReadAllText((Join-Path $seedDir $rel))) ([IO.File]::ReadAllText($path)) $seedClaude -HookInstalled:$HooksInstalled
            }
            if ($claude.Count) {foreach ($f in $claude) {$failures.Add($f)}} else {Write-Host "claude-owned     $rel (rewritten by Claude Code; every unrelated setting equal, parsed)"}
            continue
        }
        if ($HooksInstalled -and $rel -ceq '.codex/hooks.json') {
            $hooks=Compare-HooksFile '~/.codex/hooks.json' ([IO.File]::ReadAllText((Join-Path $seedDir $rel))) ([IO.File]::ReadAllText($path))
            if ($hooks.Count) {foreach ($f in $hooks) {$failures.Add($f)}} else {Write-Host "expected-hook    $rel (only the mmhmem hook added, parsed)"}
            continue
        }
        $failures.Add("seeded file changed: $rel")
    }
    if ($script:OnWindows -and (Test-Path -LiteralPath $script:RegistrySnapshot)) {
        $before=Read-Json $script:RegistrySnapshot
        $now=Get-UserPathSnapshot
        if ($before.exists -ne $now.exists -or $before.kind -cne $now.kind -or $before.value -cne $now.value) {
            if ($AllowRegistry) {Write-Host 'allowed-changed  HKCU\Environment\Path'} else {$failures.Add('HKCU\Environment\Path changed')}
        } else {$same++}
    }
    $extra=@(Get-SeedFiles $script:SeedHome | Where-Object {-not $expected.Contains($_)})
    Write-Host "compare-seed: $same unchanged, $($failures.Count) failure(s), $($extra.Count) file(s) not in the seed"
    foreach ($e in $extra) {Write-Host "  new: $e"}
    return ,$failures.ToArray()
}
function Invoke-CompareSeedPhase {
    $failures=Compare-Seed $AllowChanged $false
    if ($failures.Count) {foreach ($f in $failures) {Write-Host "FAIL: $f"};throw "compare-seed: $($failures.Count) failure(s)"}
    Write-Host 'compare-seed: byte-identical'
}

# ------------------------------------------------------------------ stop ---
function Invoke-StopPhase {
    $pidFile=Join-Path $WorkDir 'server.pid'
    if (Test-Path -LiteralPath $pidFile) {
        $id=[int]([IO.File]::ReadAllText($pidFile).Trim())
        $p=Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) {Stop-Process -Id $id -Force;Write-Host "Stopped the server (pid $id)"}
        Remove-Item -LiteralPath $pidFile -Force
    }
    if ($script:OnWindows) {Restore-UserPath}
}

# ----------------------------------------------------- agent-diagnostics ---
# Runs only after a failed step (workflow `if: failure()`), never an installer:
# which mmhmem and OpenCode service processes are still running (only
# listed), and what the real Claude Code CLI answers for an mmhmem entry, in a throwaway
# isolated home (diag-home/, not the seeded one, so the evidence of the failed
# phase stays as it was). The entry is ours and has no env values, so the
# printed output holds no secrets; any `KEY=value` line is masked anyway.
function Invoke-AgentDiagnosticsPhase {
    $binary=(Get-ExpectedLayout).Binary
    $diag=Join-Path $WorkDir 'diag-home'
    if (Test-Path -LiteralPath $diag) {Remove-Item -LiteralPath $diag -Recurse -Force}
    New-Item -ItemType Directory -Path $diag | Out-Null
    if (Test-Path -LiteralPath $binary -PathType Leaf) {
        $entry=[ordered]@{type='stdio';command=$binary;args=@('stdio');env=[ordered]@{}}
        Write-Json (Join-Path $diag '.claude.json') ([ordered]@{mcpServers=[ordered]@{mmhmem=$entry}})
        Write-Host "Throwaway ~/.claude.json in $diag registers $binary stdio"
    } else {
        Write-Host "No installed program at $binary; claude runs without an mmhmem entry"
    }
    $left=@(Select-LeftoverProcesses (Get-ProcessRows))
    Write-Host "mmhmem and OpenCode service processes still running: $($left.Count)"
    foreach ($l in $left) {Write-Host "  $l"}
    $claude=Get-Command claude -ErrorAction SilentlyContinue
    if (-not $claude) {Write-Host 'claude is not on PATH';return}
    $hints=@('WT_SESSION','TERM','CI') | ForEach-Object {"$_=$(if ([Environment]::GetEnvironmentVariable($_)) {'set'} else {'unset'})"}
    Write-Host "Terminal hints Claude Code reads for its symbols: $($hints -join ', ')"
    foreach ($run in @(@('claude-version','--version'),@('claude-mcp-get','mcp get mmhmem'),@('claude-mcp-list','mcp list'))) {
        try {Invoke-Isolated "diag-$($run[0])" $claude.Source $run[1] $diag 6>&1 | ForEach-Object {
                # Invoke-Isolated echoes the output; mask env values before it reaches the log.
                ([string]$_) -replace '^(\s+[A-Za-z_][A-Za-z0-9_]*)=.*$','$1=[masked]'
            } | Write-Host
        } catch {Write-Host "diag-$($run[0]): $_"}
    }
    foreach ($name in @('claude-mcp-get','claude-mcp-list')) {
        foreach ($stream in @('out','err')) {
            $file=Join-Path $script:Logs "diag-$name.$stream"
            if (Test-Path -LiteralPath $file) {
                $text=[IO.File]::ReadAllText($file) -replace '(?m)^(\s+[A-Za-z_][A-Za-z0-9_]*)=.*$','$1=[masked]'
                Write-Utf8 $file $text
            }
        }
    }
}
# Puts HKCU\Environment\Path back to the snapshot taken by the first seed.
function Restore-UserPath {
    if (-not (Test-Path -LiteralPath $script:RegistrySnapshot)) {return}
    $before=Read-Json $script:RegistrySnapshot
    $now=Get-UserPathSnapshot
    if ($before.exists -ne $now.exists -or $before.kind -cne $now.kind -or $before.value -cne $now.value) {
        $key=[Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment',$true)
        try {
            if ($before.exists) {$key.SetValue('Path',[string]$before.value,[Microsoft.Win32.RegistryValueKind]$before.kind)}
            else {$key.DeleteValue('Path',$false)}
        } finally {$key.Close()}
        Write-Host 'Restored HKCU\Environment\Path to the snapshot taken by seed'
    }
}

# Phases that run the real installer change machine-wide state that a temp
# home cannot isolate (on Windows the user PATH lives in HKCU). They run only
# on a disposable CI runner, or when a maintainer explicitly opts in.
$machinePhases = @('install','menu-install','rerun','install-old','update','update-command','remove','cancel-at-review',
    'download-404','bad-hash','bad-signature','invalid-config','antigravity','zcode','vibe','agent-diagnostics','published-install')
if ($machinePhases -contains $Phase -and $env:GITHUB_ACTIONS -ne 'true' -and
    $env:MMHMEM_E2E_ALLOW_LOCAL -ne 'I understand this changes my user PATH') {
    throw ("Phase '$Phase' runs the real installer, which changes this machine's user PATH. " +
        "It runs only on GitHub Actions runners. To run it locally anyway, set " +
        "MMHMEM_E2E_ALLOW_LOCAL='I understand this changes my user PATH'.")
}

switch ($Phase) {
    'keygen' {Invoke-KeygenPhase}
    'release' {Invoke-ReleasePhase}
    'seed' {Invoke-SeedPhase}
    'serve' {Start-Server}
    'install' {Invoke-InstallPhase}
    'assert-installed' {Invoke-AssertInstalledPhase}
    'compare-seed' {Invoke-CompareSeedPhase}
    'stop' {Invoke-StopPhase}
    'pty-selftest' {Invoke-PtySelfTestPhase}
    'cancel-at-review' {Invoke-CancelAtReviewPhase}
    'download-404' {Invoke-Download404Phase}
    'bad-hash' {Invoke-BadHashPhase}
    'rerun' {Invoke-RerunPhase}
    'remove' {Invoke-RemovePhase}
    'menu-install' {Invoke-MenuInstallPhase}
    'install-old' {Invoke-InstallOldPhase}
    'bad-signature' {Invoke-BadSignaturePhase}
    'update' {Invoke-UpdatePhase}
    'update-command' {Invoke-UpdateCommandPhase}
    'invalid-config' {Invoke-InvalidConfigPhase}
    'antigravity' {Invoke-AntigravityPhase}
    'zcode' {Invoke-ZcodePhase}
    'vibe' {Invoke-VibePhase}
    'agent-diagnostics' {Invoke-AgentDiagnosticsPhase}
    'published-release' {Invoke-PublishedReleasePhase}
    'published-install' {Invoke-PublishedInstallPhase}
    'assert-published' {Invoke-AssertPublishedPhase}
}
# A phase that returns has passed. Native helpers (py, uname, zipsign) leave
# their own exit codes behind, and the Actions PowerShell wrappers exit with
# $LASTEXITCODE, so reset it here.
$global:LASTEXITCODE=0
