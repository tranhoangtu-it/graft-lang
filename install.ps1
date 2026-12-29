# Installs the Graft compiler for the current user. No administrator rights are needed, and
# nothing but the folder below is written to.
#
#   irm https://raw.githubusercontent.com/tranhoangtu-it/graft-lang/main/install.ps1 | iex
#
# GRAFT_INSTALL_DIR  where graft.exe goes, by default %LOCALAPPDATA%\Programs\graft
# GRAFT_BASE_URL     where the files of a release are, as an address or a folder

# In a block of its own, so that `iex` leaves no settings behind in the session.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $base = $env:GRAFT_BASE_URL
    if (-not $base) { $base = 'https://github.com/tranhoangtu-it/graft-lang/releases/latest/download' }
    $dir = $env:GRAFT_INSTALL_DIR
    if (-not $dir) { $dir = Join-Path $env:LOCALAPPDATA 'Programs\graft' }
    $name = 'graft-windows-x86_64.zip'

    if (-not [Environment]::Is64BitOperatingSystem) {
        throw 'Graft needs a 64-bit x86 processor.'
    }

    $temp = Join-Path ([IO.Path]::GetTempPath()) ('graft-install-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $temp | Out-Null
    try {
        foreach ($file in $name, 'SHA256SUMS') {
            $target = Join-Path $temp $file
            if (Test-Path -LiteralPath $base -PathType Container) {
                Copy-Item -LiteralPath (Join-Path $base $file) -Destination $target
            } else {
                [Net.ServicePointManager]::SecurityProtocol =
                    [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
                Invoke-WebRequest -UseBasicParsing -Uri "$($base.TrimEnd('/'))/$file" -OutFile $target
            }
        }

        $want = $null
        foreach ($line in Get-Content -LiteralPath (Join-Path $temp 'SHA256SUMS')) {
            $hash, $of = $line.Trim() -split '\s+', 2
            if ($of -and $of.TrimStart('*') -eq $name) { $want = $hash }
        }
        if (-not $want) { throw "SHA256SUMS has no line for $name, so nothing was installed." }
        $got = (Get-FileHash -LiteralPath (Join-Path $temp $name) -Algorithm SHA256).Hash
        if ($got -ne $want) {
            throw "The checksum of $name is $got and SHA256SUMS says $want. Nothing was installed."
        }

        Expand-Archive -LiteralPath (Join-Path $temp $name) -DestinationPath $temp
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $temp 'graft\graft.exe') -Destination $dir -Force
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    $exe = Join-Path $dir 'graft.exe'
    Write-Host "installed $(& $exe --version) in $dir"
    if (($env:Path -split ';') -notcontains $dir) {
        Write-Host ''
        Write-Host 'The folder is not on your PATH. For this window:'
        Write-Host "  `$env:Path += `";$dir`""
        Write-Host 'and for every window that you open later:'
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';$dir', 'User')"
    }
}
