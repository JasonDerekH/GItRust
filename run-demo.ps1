param(
    [switch]$KeepDemo
)

$ErrorActionPreference = "Stop"
$projectRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$demoRoot = Join-Path $env:TEMP ("rustgit-demo-" + [Guid]::NewGuid().ToString("N"))
$linkedRoot = Join-Path $env:TEMP ("rustgit-demo-feature-" + [Guid]::NewGuid().ToString("N"))

function Invoke-RustGit {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments)

    & $script:rustGitExecutable @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "rustgit failed with exit code $LASTEXITCODE"
    }
}

try {
    Push-Location $projectRoot

    Write-Host "Running tests..." -ForegroundColor Cyan
    cargo test

    Write-Host "Building rustgit..." -ForegroundColor Cyan
    cargo build
    $rustGitExecutable = Join-Path $projectRoot "target\debug\rustgit.exe"

    New-Item -ItemType Directory -Path $demoRoot | Out-Null
    Push-Location $demoRoot

    Write-Host "Initializing demo repository..." -ForegroundColor Cyan
    Invoke-RustGit init
    Get-ChildItem -Force .rustgit
    Get-Content .rustgit\HEAD
    Set-Content -Path "hello.txt" -NoNewline -Value "Hello from RustGit"

    Write-Host "Hashing and staging file..." -ForegroundColor Cyan
    $blobId = (& $rustGitExecutable hash-object hello.txt).Trim()
    Write-Host "Blob: $blobId" -ForegroundColor Green
    Invoke-RustGit cat-file $blobId
    Invoke-RustGit add hello.txt

    $treeId = (& $rustGitExecutable write-tree).Trim()
    Write-Host "Tree: $treeId" -ForegroundColor Green
    Invoke-RustGit ls-tree $treeId

    $commitId = (& $rustGitExecutable commit -m "Demo commit").Trim()
    Write-Host "Initial commit: $commitId" -ForegroundColor Green
    Invoke-RustGit log
    Get-Content .rustgit\refs\heads\main

    Set-Content -Path "hello.txt" -NoNewline -Value "Hello from RustGit - updated"
    Invoke-RustGit add hello.txt
    $updatedTreeId = (& $rustGitExecutable write-tree).Trim()
    Write-Host "Updated tree: $updatedTreeId" -ForegroundColor Green
    Invoke-RustGit ls-tree $updatedTreeId

    $updatedCommitId = (& $rustGitExecutable commit -m "Update demo file").Trim()
    Write-Host "Second commit: $updatedCommitId" -ForegroundColor Green
    Write-Host "Commit history:" -ForegroundColor Cyan
    Invoke-RustGit log
    Get-Content .rustgit\refs\heads\main

    Invoke-RustGit branch feature
    Invoke-RustGit branch
    Invoke-RustGit checkout feature
    Get-Content .rustgit\HEAD
    Invoke-RustGit checkout main
    Invoke-RustGit worktree add $linkedRoot feature
    Write-Host "Linked worktree: $linkedRoot" -ForegroundColor Green
    Get-Content (Join-Path $linkedRoot ".rustgit")

    Pop-Location
    Push-Location $linkedRoot
    Write-Host "Linked worktree log:" -ForegroundColor Cyan
    Invoke-RustGit log

    Write-Host "Demo completed successfully." -ForegroundColor Green
}
finally {
    Pop-Location -ErrorAction SilentlyContinue
    Pop-Location -ErrorAction SilentlyContinue

    if (-not $KeepDemo) {
        if (Test-Path -LiteralPath $linkedRoot) {
            Remove-Item -LiteralPath $linkedRoot -Recurse -Force
        }
        if (Test-Path -LiteralPath $demoRoot) {
            Remove-Item -LiteralPath $demoRoot -Recurse -Force
        }
    }
    else {
        Write-Host "Demo files kept at: $demoRoot" -ForegroundColor Yellow
        Write-Host "Linked worktree kept at: $linkedRoot" -ForegroundColor Yellow
    }
}
