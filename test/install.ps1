# Copyright 2026 Contextual, Inc. https://agentrq.com
# This notice may not be modified or removed.
# SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

# Exercise the real script with a fake release and per-user installation.
$ErrorActionPreference = 'Stop'
$env:PROCESSOR_ARCHITECTURE = 'AMD64'
function Invoke-RestMethod($Uri) {
    if ($Uri -notlike "*/tags/v$number") { throw "Unexpected release $Uri" }
    $assets = foreach ($name in $names) {
        @{ name = $name; browser_download_url = "https://example.invalid/$name" }
    }
    @{ tag_name = "v$number"; assets = $assets }
}
function Get-Process {}
function Get-ItemProperty { @{ DisplayVersion = $number } }
function Invoke-WebRequest($Uri) {
    if ($Uri -ne "https://example.invalid/$want") { throw "Unexpected download $Uri" }
}
function Start-Process($FilePath) {
    if ((Split-Path -Leaf $FilePath) -ne $want) { throw "Unexpected installer $FilePath" }
    @{ ExitCode = 0 }
}

function Test-Download($number, $names, $want) {
    $output = & "$PSScriptRoot/../install.ps1" -Version $number -Force *>&1 | Out-String
    if (-not $output.Contains("Downloading AgentRQ $number for Windows x64") -or $output.Contains('.exe')) {
        throw $output
    }
    Write-Host "Passed $want"
}

$old = 'AgentRQ-Tauri-1.2.3-x64.exe'
$new = 'AgentRQ-1.2.3-x64.exe'
Test-Download '1.2.3' @($old, 'AgentRQ-Preview-1.2.3-x64.exe', $new) $new
Test-Download '1.2.3' @($old) $old
Test-Download '0.19.4' @('AgentRQ-0.19.4-x64.exe', 'AgentRQ-Tauri-0.19.4-x64.exe') 'AgentRQ-Tauri-0.19.4-x64.exe'
