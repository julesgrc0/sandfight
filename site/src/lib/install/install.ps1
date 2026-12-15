$ErrorActionPreference = 'Stop'

$repo = '__REPO__'

if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    Write-Error "Architecture non prise en charge : $env:PROCESSOR_ARCHITECTURE. Seul Windows x64 est disponible."
    exit 1
}

if ($env:SANDFIGHT_VERSION) {
    $base = "https://github.com/$repo/releases/download/$env:SANDFIGHT_VERSION"
} else {
    $base = "https://github.com/$repo/releases/latest/download"
}

$archive = 'sandfight-windows-x64.zip'
$url = "$base/$archive"
$target = Join-Path $env:LOCALAPPDATA 'SandFight'
$temp = Join-Path ([System.IO.Path]::GetTempPath()) $archive

Write-Host "Téléchargement de $url"
Invoke-WebRequest -Uri $url -OutFile $temp -UseBasicParsing

$extract = Join-Path ([System.IO.Path]::GetTempPath()) 'sandfight-extract'
if (Test-Path $extract) {
    Remove-Item -Recurse -Force $extract
}
Expand-Archive -Path $temp -DestinationPath $extract -Force
New-Item -ItemType Directory -Force -Path $target | Out-Null
foreach ($item in 'sandfight.exe', 'README.md', 'CREDITS.md') {
    $source = Join-Path $extract $item
    if (Test-Path $source) {
        Copy-Item -Force -Path $source -Destination (Join-Path $target $item)
    }
}
Remove-Item -Recurse -Force $extract
Remove-Item -Force $temp

$shell = New-Object -ComObject WScript.Shell
$shortcutPath = Join-Path ([Environment]::GetFolderPath('Programs')) 'Sand Fight.lnk'
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = Join-Path $target 'sandfight.exe'
$shortcut.WorkingDirectory = $target
$shortcut.Save()

$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (-not (($userPath -split ';') -contains $target)) {
    [Environment]::SetEnvironmentVariable('Path', "$userPath;$target", 'User')
    Write-Host 'Le dossier a été ajouté à votre PATH. Ouvrez un nouveau terminal pour utiliser sandfight.'
}

Write-Host "Sand Fight est installé dans $target"
Write-Host 'Lancez le jeu depuis le menu Démarrer : Sand Fight'
