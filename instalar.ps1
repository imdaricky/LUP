# Copyright 2026-2027 imdaricky. Code to look at, not to take: you may not modify, copy or publish it. See PERMISSIONS.md.
#
# Installs Lup on this computer, or updates it. / Pone Lup en este ordenador, o lo pone al dia.
#
#   irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1 | iex
#
# What it does, and nothing else: downloads Lup.zip from this same page, checks that it arrived whole, puts it in
# %LOCALAPPDATA%\Programs\Lup, and adds a Start menu shortcut and the "lup" command. It never asks to be administrator.
# Mr. Lup, or removing it / Mr. Lup, o quitarlo:
#
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1))) -MrLup
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/imdaricky/lup/main/instalar.ps1))) -Quitar
#
# Sin acentos: PowerShell 5.1 los rompe si el archivo se guarda y se abre a mano.
param([switch]$MrLup, [switch]$Quitar, [string]$Desde = 'https://raw.githubusercontent.com/imdaricky/lup/main',
    [string]$Inicio = [Environment]::GetFolderPath('Programs'))

& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $ingles = (Get-UICulture).TwoLetterISOLanguageName -ne 'es'
    function Di([string]$es, [string]$en) { if ($ingles) { Write-Host $en } else { Write-Host $es } }

    $zip, $orden, $nombre = if ($MrLup) { 'Mr-Lup.zip', 'mrlup', 'Mr. Lup' } else { 'Lup.zip', 'lup', 'Lup' }
    $sitio = Join-Path $env:LOCALAPPDATA "Programs\$nombre"
    $programa = Join-Path $sitio "$nombre.exe"
    $acceso = Join-Path $Inicio "$nombre.lnk"
    # Esta carpeta ya esta en el PATH de Windows: asi no hay que tocarlo.
    $atajo = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\$orden.cmd"

    if ($Quitar) {
        if (Get-Process | Where-Object { $_.Path -eq $programa }) {
            Di "Cierra $nombre antes, y vuelve a probar." "Close $nombre first, and try again."
            return
        }
        foreach ($uno in $acceso, $atajo) { if (Test-Path -LiteralPath $uno) { Remove-Item -LiteralPath $uno } }
        if (Test-Path -LiteralPath $sitio) { Remove-Item -LiteralPath $sitio -Recurse -Force }
        $datos = Join-Path $env:APPDATA ($nombre -replace '[. ]', '')
        Di "$nombre ya no esta. Tus chats y tus gustos siguen en $datos" "$nombre is gone. Your chats and settings are still in $datos"
        return
    }

    $aparte = Join-Path ([IO.Path]::GetTempPath()) ("lup-" + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $aparte | Out-Null
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
        Di "Bajando $nombre..." "Downloading $nombre..."
        $bajado = Join-Path $aparte $zip
        Invoke-WebRequest "$Desde/$zip" -OutFile $bajado -UseBasicParsing
        Invoke-WebRequest "$Desde/$zip.sha256" -OutFile "$bajado.sha256" -UseBasicParsing
        $buena = ((Get-Content -LiteralPath "$bajado.sha256" -Raw).Trim() -split '\s+')[0]
        if ((Get-FileHash -LiteralPath $bajado -Algorithm SHA256).Hash -ne $buena) {
            throw $(if ($ingles) { 'The download did not arrive whole. Nothing has been changed: try again.' } else { 'La descarga no ha llegado entera. No se ha cambiado nada: vuelve a probar.' })
        }
        Expand-Archive -LiteralPath $bajado -DestinationPath (Join-Path $aparte 'dentro')
        $nuevo = Get-ChildItem -LiteralPath (Join-Path $aparte 'dentro') -Recurse -Filter "$nombre.exe" | Select-Object -First 1
        if (-not $nuevo) { throw "No $nombre.exe in $zip" }

        New-Item -ItemType Directory -Path $sitio -Force | Out-Null
        # El que esta abierto no se puede pisar, pero si apartar: sigue hasta que se cierre.
        $antes = Join-Path $sitio "$nombre-anterior.exe"
        if (Test-Path -LiteralPath $antes) { Remove-Item -LiteralPath $antes -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $programa) {
            if (Test-Path -LiteralPath $antes) { $antes = Join-Path $sitio ("$nombre-anterior-" + (Get-Date -Format 'HHmmss') + '.exe') }
            Move-Item -LiteralPath $programa -Destination $antes
        }
        Copy-Item -Path (Join-Path $nuevo.Directory.FullName '*') -Destination $sitio -Recurse -Force
        Get-ChildItem -LiteralPath $sitio -Filter "$nombre-anterior*.exe" | Remove-Item -Force -ErrorAction SilentlyContinue

        $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut($acceso)
        $lnk.TargetPath = $programa
        $lnk.WorkingDirectory = $sitio
        $lnk.IconLocation = "$programa,0"
        $lnk.Save()
        $hayAtajo = Test-Path -LiteralPath (Split-Path $atajo)
        if ($hayAtajo) { Set-Content -LiteralPath $atajo -Encoding ASCII -Value "@start `"`" `"%LOCALAPPDATA%\Programs\$nombre\$nombre.exe`" %*" }

        $version = (Get-Item -LiteralPath $programa).VersionInfo.ProductVersion
        Di "Listo: $nombre $version, en $sitio" "Done: $nombre $version, in $sitio"
        if ($hayAtajo) { Di "Para abrirlo en la carpeta en la que estes: $orden ." "To open it in the folder you are in: $orden ." }
        if (Get-Process | Where-Object { $_.Path -like "$sitio\*" }) {
            Di "$nombre esta abierto: cierralo y vuelve a abrirlo para tener el nuevo." "$nombre is open: close it and open it again to get the new one."
        }
    } finally {
        Remove-Item -LiteralPath $aparte -Recurse -Force -ErrorAction SilentlyContinue
    }
}
