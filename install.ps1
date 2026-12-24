# Installs charify on Windows. Without options, the program comes with the neural networks.
param(
    [switch]$Lite,     # without the neural networks
    [switch]$Networks  # only the neural networks, for a lite charify
)

function Install-Charify([bool]$Lite, [bool]$Networks) {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    if ($Lite -and $Networks) { throw 'Use -Lite or -Networks, not both' }
    if (-not [Environment]::Is64BitOperatingSystem) { throw 'charify needs a 64-bit Windows' }

    $url = 'https://github.com/Irithell/charify/releases/latest/download'
    $asset = if ($Networks) { 'charify-networks.tar.gz' } elseif ($Lite) { 'charify-lite-windows-amd64.exe' } else { 'charify-windows-amd64.exe' }
    $temp = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid())
    New-Item -ItemType Directory $temp | Out-Null
    try {
        Write-Host "Downloading $asset from Irithell/charify..."
        $file = Join-Path $temp $asset
        $sums = Join-Path $temp 'checksums.sha256'
        Invoke-WebRequest -Uri "$url/$asset" -OutFile $file -UseBasicParsing
        Invoke-WebRequest -Uri "$url/checksums.sha256" -OutFile $sums -UseBasicParsing

        $expected = Get-Content $sums | ForEach-Object { , ($_ -split '\s+') } | Where-Object { $_[1] -eq $asset } | ForEach-Object { $_[0] }
        if (-not $expected) { throw "Checksum entry not found for $asset" }
        $actual = (Get-FileHash $file -Algorithm SHA256).Hash
        if ($actual -ne $expected) { throw "Checksum mismatch for ${asset}: expected $expected, got $actual" }

        if ($Networks) {
            # the same folder where charify looks for them
            $dir = if ($env:CHARIFY_NETWORKS_DIR) { $env:CHARIFY_NETWORKS_DIR } else { Join-Path $env:LOCALAPPDATA 'charify\networks' }
            New-Item -ItemType Directory -Force $dir | Out-Null
            & "$env:SystemRoot\System32\tar.exe" -xzf $file -C $dir
            if ($LASTEXITCODE) { throw "Could not extract $asset" }
            Write-Host "Installed the neural networks to $dir"
            return
        }

        $dir = if ($env:CHARIFY_INSTALL_DIR) { $env:CHARIFY_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\charify' }
        New-Item -ItemType Directory -Force $dir | Out-Null
        Move-Item -Force $file (Join-Path $dir 'charify.exe')
        Write-Host "Installed charify to $dir\charify.exe"

        # read and written as it is, so that names such as %USERPROFILE% stay in the PATH
        $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
        $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
        if (($path -split ';') -notcontains $dir) {
            $key.SetValue('Path', ((@($path.TrimEnd(';'), $dir) | Where-Object { $_ }) -join ';'), 'ExpandString')
            # tells the open programs that the PATH changed
            [Environment]::SetEnvironmentVariable('CHARIFY_INSTALLER', $null, 'User')
        }
        $key.Close()
        if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
    } finally {
        Remove-Item -Recurse -Force $temp
    }
}

Install-Charify $Lite $Networks
