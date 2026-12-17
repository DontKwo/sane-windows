Describe "check-tooling.ps1" {
    It "Diagnoses tools and outputs table" {
        $output = & "$PSScriptRoot/check-tooling.ps1" | Out-String
        $output | Should -Match "Tool"
        $output | Should -Match "Status"
        $output | Should -Match "Version"
        $output | Should -Match "git"
        $output | Should -Match "grep"
        $output | Should -Match "nano"
    }

    It "Supports -Tool filtering and -Install flag without error" {
        $output = & "$PSScriptRoot/check-tooling.ps1" -Tool git -Install 6>&1 | Out-String
        $output | Should -Match "git"
        $output | Should -Match "already installed"
    }

    It "Exports structured JSON to stdout and to -ExportPath" {
        $jsonText = & "$PSScriptRoot/check-tooling.ps1" -ExportJson | Out-String
        $parsed = $jsonText | ConvertFrom-Json
        $parsed.Tools.Count | Should -BeGreaterThan 5
        ($parsed.Tools | Where-Object { $_.Tool -eq "git" }).Status | Should -Not -BeNullOrEmpty

        $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("tooling_" + [guid]::NewGuid().ToString("N") + ".json")
        try {
            & "$PSScriptRoot/check-tooling.ps1" -ExportJson -ExportPath $tmp | Out-Null
            Test-Path -LiteralPath $tmp | Should -Be $true
            $fileParsed = (Get-Content -LiteralPath $tmp -Raw) | ConvertFrom-Json
            ($fileParsed.Tools | Where-Object { $_.Tool -eq "uv" }).Tool | Should -Be "uv"
        } finally {
            Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
        }
    }

    It "Never runs remote script strings via irm or iex for uv" {
        $code = Get-Content "$PSScriptRoot/check-tooling.ps1" -Raw
        $code | Should -Not -Match 'astral\.sh/uv/install\.ps1'
        $code | Should -Not -Match '\birm\b.*\|.*\biex\b'
        $code | Should -Match 'https://docs\.astral\.sh/uv/getting-started/installation/'  # noqa: 26
    }

    It "Parses script without syntax errors using AST" {
        $code = Get-Content "$PSScriptRoot/check-tooling.ps1" -Raw
        $tokens = $null
        $errs = $null
        [void][System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$tokens, [ref]$errs)
        $errs | Should -BeNullOrEmpty
    }
}
