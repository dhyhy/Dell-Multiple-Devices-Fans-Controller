$ErrorActionPreference = 'Stop'
$csc = "$env:windir\Microsoft.NET\Framework\v4.0.30319\csc.exe"
$dir = Join-Path $env:TEMP ("Fan Test " + [guid]::NewGuid())
New-Item -ItemType Directory "$dir\Dell\SysMgt\bmc" -Force | Out-Null
& $csc /nologo "/out:$dir\Dell\SysMgt\bmc\ipmitool.exe" "$PSScriptRoot\Mock.cs"
if ($LASTEXITCODE) { throw 'Mock compilation failed' }
& $csc /nologo /platform:x86 /main:Smoke /r:System.Web.Extensions.dll /r:System.Security.dll "/out:$dir\Smoke.exe" "$PSScriptRoot\Smoke.cs" "$PSScriptRoot\..\DellFanController\*.cs"
if ($LASTEXITCODE) { throw 'Test compilation failed' }
Push-Location $dir
try {
    Write-Host $dir
    & .\Smoke.exe
    if ($LASTEXITCODE) { throw 'Tests failed' }
} finally { Pop-Location }
