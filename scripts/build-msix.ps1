# Build an unsigned (or optionally test-signed) MSIX for Microsoft Store upload.
# Usage (from repo root, on Windows):
#   powershell -ExecutionPolicy Bypass -File scripts\build-msix.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\build-msix.ps1 -SignTestCert
#   pwsh -File scripts/build-msix.ps1 -OutputDir msix-artifact
# Output:
#   packaging\msix\out\AudioTaskbar_<version>_x64.msix
# The Microsoft Store re-signs the package after certification - a CA cert is not required for upload.
# This script publishes into packaging\msix\publish (never into release\) so the portable
# GitHub Release exe / NSIS flow is left untouched.
[CmdletBinding()]
param(
    [string]$Configuration = "Release",
    [switch]$SignTestCert,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$src = Join-Path $root "src\AudioTaskbar.csproj"
$tapScript = Join-Path $root "src\TaskbarTap\build-dll.ps1"
$tap = Join-Path $root "src\TaskbarTap\TaskbarTap.dll"
$manifestSrc = Join-Path $root "packaging\msix\AppxManifest.xml"
$assetsSrc = Join-Path $root "packaging\msix\Assets"
$payload = Join-Path $root "packaging\msix\payload"
$publishDir = Join-Path $root "packaging\msix\publish"
$defaultOut = Join-Path $root "packaging\msix\out"
if (-not $OutputDir) { $OutputDir = $defaultOut }

function Get-AppVersion {
    [xml]$proj = Get-Content -LiteralPath $src -Raw -Encoding UTF8
    $ver = $proj.Project.PropertyGroup | ForEach-Object { $_.Version } | Where-Object { $_ } | Select-Object -First 1
    if (-not $ver) { throw "Could not read <Version> from $src" }
    return $ver.Trim()
}

function Get-SdkVersionFromPath([string]$path) {
    if ($path -match '\\(?:bin|Bin)\\(\d+(?:\.\d+)+)\\') {
        try { return [version]$Matches[1] } catch { }
    }
    return [version]"0.0"
}

function Find-SdkTool([string]$name) {
    $onPath = Get-Command $name -ErrorAction SilentlyContinue
    if ($onPath -and $onPath.Source) { return $onPath.Source }

    $candidates = @()
    foreach ($base in @(${env:ProgramFiles(x86)}, $env:ProgramFiles)) {
        if ([string]::IsNullOrEmpty($base)) { continue }
        $kit = Join-Path $base "Windows Kits\10\bin"
        if (-not (Test-Path -LiteralPath $kit)) { continue }
        # Prefer the versioned layout used by GitHub windows-latest:
        #   Windows Kits\10\bin\<sdk>\x64\makeappx.exe
        foreach ($verDir in Get-ChildItem -LiteralPath $kit -Directory -ErrorAction SilentlyContinue) {
            $tool = Join-Path $verDir.FullName "x64\$name"
            if (Test-Path -LiteralPath $tool) { $candidates += Get-Item -LiteralPath $tool }
        }
        $candidates += Get-ChildItem -Path $kit -Recurse -Filter $name -ErrorAction SilentlyContinue |
            Where-Object { $_.DirectoryName -match '\\x64$' -or $_.FullName -match '\\x64\\' }
    }
    $tools = Join-Path $root ".tools"
    if (Test-Path -LiteralPath $tools) {
        $candidates += Get-ChildItem -Path $tools -Recurse -Filter $name -ErrorAction SilentlyContinue |
            Where-Object { $_.DirectoryName -match '\\x64$' -or $_.FullName -match '\\x64\\' }
    }
    $best = $candidates |
        Where-Object { $_ -and (Test-Path -LiteralPath $_.FullName) } |
        Sort-Object -Property @{ Expression = { Get-SdkVersionFromPath $_.FullName } }, FullName -Descending |
        Select-Object -First 1
    if ($best) { return $best.FullName }
    return $null
}

function Find-MakeAppx { Find-SdkTool "makeappx.exe" }
function Find-SignTool { Find-SdkTool "signtool.exe" }

function Install-SdkBuildTools {
    $ver = "10.0.26100.6584"
    $id = "microsoft.windows.sdk.buildtools"
    $tools = Join-Path $root ".tools"
    $dest = Join-Path $tools ("Microsoft.Windows.SDK.BuildTools." + $ver)
    $already = Get-ChildItem -Path $dest -Recurse -Filter "makeappx.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($already) { return }
    New-Item -ItemType Directory -Force -Path $tools | Out-Null
    $nupkg = Join-Path $tools ($id + "." + $ver + ".nupkg")
    $url = "https://api.nuget.org/v3-flatcontainer/$id/$ver/$id.$ver.nupkg"
    Write-Host "Downloading Microsoft.Windows.SDK.BuildTools $ver (provides makeappx.exe)..."
    Invoke-WebRequest -Uri $url -OutFile $nupkg -UseBasicParsing
    $zip = $nupkg + ".zip"
    Copy-Item $nupkg $zip -Force
    if (Test-Path -LiteralPath $dest) { Remove-Item $dest -Recurse -Force }
    Expand-Archive -LiteralPath $zip -DestinationPath $dest -Force
    Remove-Item $zip -Force -ErrorAction SilentlyContinue
}

function Save-AppxManifest([xml]$manifest, [string]$path) {
    # XmlDocument.Save defaults to UTF-16; write UTF-8 so makeappx accepts the stamped manifest.
    $settings = New-Object System.Xml.XmlWriterSettings
    $settings.Encoding = New-Object System.Text.UTF8Encoding $false
    $settings.Indent = $true
    $settings.OmitXmlDeclaration = $false
    $writer = [System.Xml.XmlWriter]::Create($path, $settings)
    try { $manifest.Save($writer) } finally { $writer.Dispose() }
}

function Assert-CleanStagingDir([string]$dir) {
    if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force }
    New-Item -ItemType Directory -Path $dir | Out-Null
}

# --- TaskbarTap.dll ---
if (-not (Test-Path -LiteralPath $tap)) {
    if (Test-Path -LiteralPath $tapScript) {
        Write-Host "Building TaskbarTap.dll..."
        & $tapScript
        if ($LASTEXITCODE -ne 0) { throw "TaskbarTap.dll build failed with exit $LASTEXITCODE" }
        if (-not (Test-Path -LiteralPath $tap)) { throw "TaskbarTap.dll was not produced by $tapScript" }
    } else {
        throw "Missing $tap - build it first with src\TaskbarTap\build-dll.ps1"
    }
}

$version = Get-AppVersion
$packageVersion = "$version.0"
$msixName = "AudioTaskbar_${packageVersion}_x64.msix"
Write-Host "Packaging Halcyon Taskbar $packageVersion (Store build, win-x64, not single-file)..."

# --- publish (not single-file; TaskbarTap.dll must remain a loose PE in the package) ---
# Store publish stays under packaging\msix\ so the portable GitHub Release folder is never rewritten.
Assert-CleanStagingDir $publishDir

dotnet publish $src -c $Configuration -r win-x64 --self-contained true `
    -p:StoreBuild=true `
    -p:PublishSingleFile=false `
    -p:DebugType=none `
    -o $publishDir
if ($LASTEXITCODE -ne 0) { throw "dotnet publish (StoreBuild) failed." }

$exe = Join-Path $publishDir "AudioTaskbar.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw "Publish succeeded but AudioTaskbar.exe is missing." }
$publishedTap = Join-Path $publishDir "TaskbarTap.dll"
if (-not (Test-Path -LiteralPath $publishedTap)) {
    Copy-Item $tap $publishedTap -Force
    Write-Host "Copied TaskbarTap.dll into the publish folder."
}
if (-not (Test-Path -LiteralPath $publishedTap)) { throw "TaskbarTap.dll is missing from the publish folder." }

# --- stage payload ---
Assert-CleanStagingDir $payload
Get-ChildItem -LiteralPath $publishDir | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $payload $_.Name) -Recurse -Force
}
Copy-Item $manifestSrc (Join-Path $payload "AppxManifest.xml") -Force
# Stamp Identity/@Version from the csproj if it drifted.
$manifestPath = Join-Path $payload "AppxManifest.xml"
[xml]$manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8
$manifest.Package.Identity.Version = $packageVersion
Save-AppxManifest $manifest $manifestPath
$assetsDest = Join-Path $payload "Assets"
New-Item -ItemType Directory -Path $assetsDest -Force | Out-Null
Copy-Item (Join-Path $assetsSrc "*") $assetsDest -Force

foreach ($required in @(
        (Join-Path $payload "AudioTaskbar.exe"),
        (Join-Path $payload "TaskbarTap.dll"),
        (Join-Path $payload "AppxManifest.xml"),
        (Join-Path $payload "Assets\StoreLogo.png"),
        (Join-Path $payload "Assets\Square44x44Logo.png"),
        (Join-Path $payload "Assets\Square150x150Logo.png")
    )) {
    if (-not (Test-Path -LiteralPath $required)) { throw "MSIX payload is missing $required" }
}

# --- makeappx ---
$makeappx = Find-MakeAppx
if (-not $makeappx) {
    Install-SdkBuildTools
    $makeappx = Find-MakeAppx
}
if (-not $makeappx) { throw "makeappx.exe not found. Install the Windows SDK or allow the script to restore Microsoft.Windows.SDK.BuildTools." }
Write-Host "Using makeappx: $makeappx"

New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
$msix = Join-Path $OutputDir $msixName
if (Test-Path -LiteralPath $msix) { Remove-Item -LiteralPath $msix -Force }

& $makeappx pack /d $payload /p $msix /o
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $msix)) { throw "makeappx pack failed." }
if ((Get-Item -LiteralPath $msix).Length -le 0) { throw "makeappx produced an empty package: $msix" }

if ($SignTestCert) {
    $signtool = Find-SignTool
    if (-not $signtool) { throw "-SignTestCert was set but signtool.exe was not found (install the Windows SDK)." }
    $certDir = Join-Path $root ".tools\certs"
    New-Item -ItemType Directory -Path $certDir -Force | Out-Null
    $pfx = Join-Path $certDir "AudioTaskbar-Test.pfx"
    $cer = Join-Path $certDir "AudioTaskbar-Test.cer"
    $pwdPlain = "AudioTaskbar-Test"
    $pwd = ConvertTo-SecureString $pwdPlain -AsPlainText -Force
    if (-not (Test-Path -LiteralPath $pfx)) {
        Write-Host "Creating a local code-signing test certificate (not for Store upload)..."
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=Halcyon Taskbar Test" -CertStoreLocation Cert:\CurrentUser\My -HashAlgorithm SHA256 -KeyExportPolicy Exportable
        Export-PfxCertificate -Cert $cert -FilePath $pfx -Password $pwd | Out-Null
        Export-Certificate -Cert $cert -FilePath $cer | Out-Null
        Write-Host "Test cert exported to $cer - import it as Trusted People / Trusted Root on this machine to sideload."
    }
    & $signtool sign /fd SHA256 /a /f $pfx /p $pwdPlain $msix
    if ($LASTEXITCODE -ne 0) { throw "signtool sign failed." }
    Write-Host "Test-signed $msix"
} else {
    Write-Host "Unsigned package (ready to upload to Partner Center; the Store will re-sign it)."
}

$item = Get-Item -LiteralPath $msix
Write-Host ("Xong: {0}  size={1:N0} bytes" -f $item.FullName, $item.Length)
Write-Host $item.FullName
if ($env:GITHUB_OUTPUT) {
    "msix=$($item.FullName)" >> $env:GITHUB_OUTPUT
    "msix_name=$msixName" >> $env:GITHUB_OUTPUT
    "package_version=$packageVersion" >> $env:GITHUB_OUTPUT
}
