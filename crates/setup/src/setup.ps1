<#
.SYNOPSIS
omnipad's one-click setup: the virtual pad driver, HidHide, and HidHide's configuration.

.DESCRIPTION
omnipad runs this elevated (`omnipad.exe --setup`, after one UAC prompt) and shows its progress.
It can also be run by hand from an elevated PowerShell:

  powershell -ExecutionPolicy Bypass -File setup.ps1 -Driver -HidHide -Configure -AppPath C:\...\omnipad.exe
  powershell -ExecutionPolicy Bypass -File setup.ps1 -Configure -AppPath ... -DryRun
  powershell -ExecutionPolicy Bypass -File setup.ps1 -Uninstall

-Driver     Downloads the pinned libvirtualgamepad release and checks its SHA-256. Signs its
            catalog and setup tool with a fresh self-signed certificate, trusts that certificate
            in LocalMachine\Root and TrustedPublisher, then deletes its private key. Installs the
            root device. A UMDF driver whose catalog chains to a trusted root installs without
            test-signing mode, with Secure Boot on.
-HidHide    Installs the pinned HidHide release (hash and publisher checked) unless HidHide is
            already installed. Its own setup would uninstall an existing copy, so it never runs
            over one.
-Configure  Lets -AppPath see hidden pads, hides every gaming device present now except virtual
            ones, and turns cloaking on.

Progress lines start with "@@ <step> <state> <text>". Steps are driver, hidhide, hide and done.
States are start, ok, reboot, skip and fail. omnipad parses these lines; everything else is log.
#>
param(
    [switch] $Driver,
    [switch] $HidHide,
    [switch] $Configure,
    [string] $AppPath,
    [switch] $Uninstall,
    [switch] $DryRun,
    [string] $WorkDir = (Join-Path $env:ProgramData 'omnipad')
)

$ErrorActionPreference = 'Stop'
# Invoke-WebRequest's progress bar slows downloads by an order of magnitude.
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$DriverVersion = '0.1.0-beta.11'
$DriverZip = "libvirtualgamepad-$DriverVersion-windows-x64.zip"
$DriverUrl = "https://github.com/nonary/libvirtualgamepad/releases/download/v$DriverVersion/$DriverZip"
$DriverSha256 = 'A23716E933753B9EEF8E87675C388CC326FF61C0EF943E1C1D99BA6E7E28992C'
$CertSubject = 'CN=omnipad dev driver'
$HardwareId = 'ROOT\VIBESHINEVIRTUALGAMEPAD'
$TrustStores = @('Cert:\LocalMachine\Root', 'Cert:\LocalMachine\TrustedPublisher')

$HidHideExe = 'HidHide_1.5.230_x64.exe'
$HidHideUrl = "https://github.com/nefarius/HidHide/releases/download/v1.5.230.0/$HidHideExe"
$HidHideSha256 = 'F4BBBCB82E6258641B887C74BC81C4C5F66E4AA811808DFC304347687B7605F6'
$HidHideCli = Join-Path $env:ProgramFiles 'Nefarius Software Solutions\HidHide\x64\HidHideCLI.exe'
# Pads omnipad configured HidHide for, one executable path per line. omnipad reads it unelevated
# to tell "HidHide installed" from "HidHide set up for this omnipad".
$ConfiguredList = Join-Path $WorkDir 'hidhide-apps.txt'

$PackageDir = Join-Path $WorkDir 'driver\package'
$Inf = Join-Path $PackageDir 'driver\VibeshineVhfGamepad.inf'
$Catalog = Join-Path $PackageDir 'driver\VibeshineVhfGamepad.cat'
$Setup = Join-Path $PackageDir 'tools\VibeshineVhfGamepadDeviceSetup.exe'

$script:Current = 'setup'
$script:Reboot = $false

# Straight to stdout, never into a function's return value.
function Log([string] $Line) { [Console]::Out.WriteLine($Line) }

function Report([string] $Step, [string] $State, [string] $Text = '') {
    Log "@@ $Step $State $($Text -replace '\s+', ' ')"
}

function Start-Step([string] $Step, [string] $Text) {
    $script:Current = $Step
    Report $Step 'start' $Text
}

trap {
    Report $script:Current 'fail' $_.Exception.Message
    exit 1
}

# Runs $Action unless -DryRun, which logs $What instead. Every system change goes through here.
function Change([string] $What, [scriptblock] $Action) {
    if ($DryRun) { Log "DRY RUN, would: $What"; return }
    & $Action
}

# Runs a native tool, logs its output, returns its exit code, throws outside $Ok.
function Native([string] $Exe, [string[]] $Arguments, [int[]] $Ok = @(0)) {
    $out = & $Exe @Arguments 2>&1
    $out | ForEach-Object { Log "  $_" }
    if ($LASTEXITCODE -notin $Ok) { throw "$(Split-Path $Exe -Leaf) $($Arguments -join ' ') failed with exit code $LASTEXITCODE" }
    $script:LastNativeOutput = ($out | Out-String)
    return $LASTEXITCODE
}

function Get-Verified([string] $Url, [string] $Path, [string] $Sha256) {
    New-Item -ItemType Directory -Force (Split-Path $Path) | Out-Null
    if (-not (Test-Path $Path) -or (Get-FileHash $Path -Algorithm SHA256).Hash -ne $Sha256) {
        Log "Downloading $Url"
        Invoke-WebRequest $Url -OutFile $Path -UseBasicParsing
    }
    $actual = (Get-FileHash $Path -Algorithm SHA256).Hash
    if ($actual -ne $Sha256) {
        Remove-Item $Path -Force
        throw "The download of $(Split-Path $Path -Leaf) doesn't match its pinned hash (got $actual)"
    }
    Log "Verified $(Split-Path $Path -Leaf) (sha256 $actual)"
}

function Install-Driver {
    Start-Step 'driver' 'Downloading the virtual controller driver'
    $zip = Join-Path $WorkDir "driver\$DriverZip"
    Get-Verified $DriverUrl $zip $DriverSha256
    # Fresh extraction every run, so signing always starts from the release's own bytes.
    if (Test-Path $PackageDir) { Remove-Item $PackageDir -Recurse -Force }
    Expand-Archive $zip $PackageDir
    $manifest = Get-Content (Join-Path $PackageDir 'manifest.json') -Raw | ConvertFrom-Json
    if ($manifest.protocol_version -ne 2) { throw "The driver package speaks protocol $($manifest.protocol_version); omnipad needs 2" }

    Report 'driver' 'start' 'Signing the driver for this PC'
    Change "create a code-signing certificate, trust it, sign the catalog and setup tool, delete its key" {
        # A fresh certificate each run: its private key exists only for the two signatures below.
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $CertSubject `
            -CertStoreLocation Cert:\LocalMachine\My -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 `
            -KeyExportPolicy NonExportable -NotAfter (Get-Date).AddYears(20)
        try {
            $cer = Join-Path $WorkDir 'driver\omnipad-driver.cer'
            Export-Certificate -Cert $cert -FilePath $cer | Out-Null
            foreach ($store in $TrustStores) { Import-Certificate -FilePath $cer -CertStoreLocation $store | Out-Null }
            foreach ($file in @($Catalog, $Setup)) {
                $sig = Set-AuthenticodeSignature -FilePath $file -Certificate $cert -HashAlgorithm SHA256
                if ($sig.Status -ne 'Valid') { throw "Signing $(Split-Path $file -Leaf) failed: $($sig.StatusMessage)" }
            }
            Log "Signed with certificate $($cert.Thumbprint)"
        } finally {
            # The public certificate stays trusted; the key that could sign anything else is gone.
            Remove-Item "Cert:\LocalMachine\My\$($cert.Thumbprint)" -DeleteKey -Force
        }
    }

    Report 'driver' 'start' 'Installing the virtual controller driver'
    Change "run '$Setup install --inf $Inf'" {
        $code = Native $Setup @('install', '--inf', $Inf) -Ok @(0, 3010)
        Native $Setup @('status') -Ok @(0, 2, 3) | Out-Null
        $status = $script:LastNativeOutput | ConvertFrom-Json
        if ($code -eq 3010 -or -not $status.source_interface_ready) {
            $script:Reboot = $true
            Report 'driver' 'reboot' 'Installed; Windows loads it after a restart'
            return
        }
        if ($status.problem_code -ne 0) { throw "The driver installed but Windows reports problem code $($status.problem_code)" }
    }
    if ($script:Current -eq 'driver' -and -not $script:Reboot) { Report 'driver' 'ok' 'Installed' }
}

function Install-HidHide {
    Start-Step 'hidhide' 'Checking HidHide'
    if (Get-Service HidHide -ErrorAction SilentlyContinue) { Report 'hidhide' 'skip' 'Already installed'; return }
    Report 'hidhide' 'start' 'Downloading HidHide'
    $exe = Join-Path $WorkDir "hidhide\$HidHideExe"
    Get-Verified $HidHideUrl $exe $HidHideSha256
    $sig = Get-AuthenticodeSignature $exe
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike '*Nefarius*') {
        throw "HidHide's installer isn't signed by Nefarius ($($sig.Status), $($sig.SignerCertificate.Subject))"
    }
    Report 'hidhide' 'start' 'Installing HidHide'
    Change "run '$exe /quiet /norestart'" {
        $p = Start-Process $exe -ArgumentList '/quiet', '/norestart' -Wait -PassThru
        Log "HidHide setup exited with $($p.ExitCode)"
        if ($p.ExitCode -notin @(0, 1641, 3010)) { throw "HidHide's installer failed with exit code $($p.ExitCode)" }
        $svc = Get-Service HidHide -ErrorAction SilentlyContinue
        if (-not $svc) { throw "HidHide's installer finished but HidHide isn't installed (exit code $($p.ExitCode))" }
        if ($p.ExitCode -ne 0 -or $svc.Status -ne 'Running') {
            $script:Reboot = $true
            Report 'hidhide' 'reboot' 'Installed; it starts after a restart'
            return
        }
        Report 'hidhide' 'ok' 'Installed'
    }
}

function Configure-HidHide {
    Start-Step 'hide' 'Hiding your controllers from games'
    if (-not $AppPath) { throw 'No -AppPath to let through HidHide' }
    $svc = Get-Service HidHide -ErrorAction SilentlyContinue
    if (-not $svc -or -not (Test-Path $HidHideCli)) { throw 'HidHide is not installed' }
    if ($svc.Status -ne 'Running') {
        $script:Reboot = $true
        Report 'hide' 'reboot' 'Finishes after a restart'
        return
    }
    Native $HidHideCli @('--dev-gaming') | Out-Null
    $groups = $script:LastNativeOutput | ConvertFrom-Json
    # Physical gaming devices only: virtual pads (ours, ViGEm's) hang off root-enumerated devices.
    $devices = @($groups | ForEach-Object { $_.devices } | Where-Object {
        $_.present -and $_.gamingDevice -and $_.baseContainerDeviceInstancePath -notlike 'ROOT\*'
    })
    $cliArgs = @('--app-reg', $AppPath)
    foreach ($d in $devices) {
        $name = if ($d.product) { $d.product } else { $d.description }
        Log "Hiding $name ($($d.deviceInstancePath))"
        $cliArgs += @('--dev-hide', $d.deviceInstancePath)
    }
    $cliArgs += '--cloak-on'
    Change "HidHideCLI $($cliArgs -join ' ')" {
        Native $HidHideCli $cliArgs | Out-Null
        $known = if (Test-Path $ConfiguredList) { @(Get-Content $ConfiguredList -Encoding UTF8) } else { @() }
        if ($known -notcontains $AppPath) { Add-Content -Path $ConfiguredList -Value $AppPath -Encoding UTF8 }
    }
    $n = $devices.Count
    Report 'hide' 'ok' "$n controller$(if ($n -ne 1) { 's' }) hidden"
}

function Uninstall-Driver {
    Start-Step 'driver' 'Removing the virtual controller driver'
    foreach ($d in Get-PnpDevice | Where-Object { $_.HardwareID -contains $HardwareId }) {
        Change "remove device $($d.InstanceId)" { Native pnputil.exe @('/remove-device', $d.InstanceId) | Out-Null }
    }
    # Only driver-store packages whose catalog our certificate signed, never another app's copy.
    $packages = Get-WindowsDriver -Online | Where-Object { $_.OriginalFileName -like '*\vibeshinevhfgamepad.inf' }
    foreach ($p in $packages) {
        $cat = Join-Path (Split-Path $p.OriginalFileName) 'VibeshineVhfGamepad.cat'
        $signer = (Get-AuthenticodeSignature $cat).SignerCertificate
        if (-not $signer -or $signer.Subject -ne $CertSubject) { Log "Keeping $($p.Driver): not signed by omnipad"; continue }
        Change "delete driver package $($p.Driver)" { Native pnputil.exe @('/delete-driver', $p.Driver, '/uninstall') | Out-Null }
    }
    foreach ($store in $TrustStores + @('Cert:\LocalMachine\My')) {
        foreach ($c in Get-ChildItem $store | Where-Object Subject -eq $CertSubject) {
            Change "remove certificate $($c.Thumbprint) from $store" { Remove-Item "$store\$($c.Thumbprint)" -DeleteKey -Force }
        }
    }
    Report 'driver' 'ok' 'Removed'
}

# This script runs what it downloads into $WorkDir as an administrator, so only administrators
# may write there. A folder someone else made first (or a link to elsewhere) is thrown away.
function Protect-WorkDir {
    $system = [Security.Principal.SecurityIdentifier]::new('S-1-5-18')
    $admins = [Security.Principal.SecurityIdentifier]::new('S-1-5-32-544')
    $users = [Security.Principal.SecurityIdentifier]::new('S-1-5-32-545')
    if (Test-Path -LiteralPath $WorkDir) {
        $item = Get-Item -LiteralPath $WorkDir -Force
        $owner = (Get-Acl -LiteralPath $WorkDir).GetOwner([Security.Principal.SecurityIdentifier])
        $link = $item.Attributes -band [IO.FileAttributes]::ReparsePoint
        if ($link -or $owner -notin @($system, $admins)) {
            Log "Replacing $WorkDir (owner $owner): only administrators may write there"
            # rmdir removes a link itself and never follows links inside the folder.
            cmd.exe /c rmdir /s /q "$WorkDir"
            if (Test-Path -LiteralPath $WorkDir) { throw "Couldn't remove $WorkDir" }
        }
    }
    New-Item -ItemType Directory -Force $WorkDir | Out-Null
    $acl = [Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($admins)
    $acl.SetAccessRuleProtection($true, $false)
    $inherit = [Security.AccessControl.InheritanceFlags]'ContainerInherit, ObjectInherit'
    foreach ($rule in @(@($system, 'FullControl'), @($admins, 'FullControl'), @($users, 'ReadAndExecute'))) {
        $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($rule[0], $rule[1], $inherit, 'None', 'Allow'))
    }
    Set-Acl -LiteralPath $WorkDir -AclObject $acl
    New-Item -ItemType Directory -Force (Join-Path $WorkDir 'logs') | Out-Null
}

$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Setup needs administrator rights'
}
Protect-WorkDir
# omnipad opens its log at the first line, once $WorkDir is safe to write.
Report 'setup' 'start' 'Preparing'

if ($Uninstall) {
    Uninstall-Driver
} else {
    if ($Driver) { Install-Driver }
    if ($HidHide) { Install-HidHide }
    if ($Configure) { Configure-HidHide }
}
$script:Current = 'done'
Report 'done' $(if ($script:Reboot) { 'reboot' } else { 'ok' })
