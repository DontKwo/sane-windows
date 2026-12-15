Describe "setup.ps1 safety rails" {
    BeforeAll {
        $scriptPath = Join-Path $PSScriptRoot "setup.ps1"
        $ast = [System.Management.Automation.Language.Parser]::ParseInput((Get-Content -Path $scriptPath -Raw), [ref]$null, [ref]$null)
        $funcDefs = $ast.FindAll({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)
        $required = @(
            "ConvertFrom-SimpleYaml", "Test-ConfigFile", "Write-Warn", "ConvertTo-ManagedConfig",
            "Get-ManualUndoSettings", "Restore-ContextMenuSnapshot", "Remove-UserContextMenu", "Write-Skipped"
        )
        foreach ($name in $required) {
            $def = $funcDefs | Where-Object { $_.Name -eq $name } | Select-Object -First 1
            if (-not $def) { throw "Missing required function: $name" }
            Set-Item -Path "Function:global:$name" -Value $def.Body.GetScriptBlock()
        }
        $script:Sections = @('privacy', 'explorer', 'performance', 'ui_debloat', 'developer', 'windows_update', 'network')
    }

    Context "ConvertTo-ManagedConfig" {
        It "Returns seven empty sections for <Name>" -TestCases @(
            @{ Name = "a null config"; Config = $null },
            @{ Name = "an empty config"; Config = @{} },
            @{ Name = "a config whose section is a scalar"; Config = @{ privacy = "oops" } }
        ) {
            param($Name, $Config)
            $managed = ConvertTo-ManagedConfig -Config $Config
            foreach ($section in $script:Sections) {
                $managed[$section] | Should -BeOfType [hashtable]
                $managed[$section].Count | Should -Be 0
            }
        }

        It "Drops false, keeps true, strings and lists" {
            $managed = ConvertTo-ManagedConfig -Config @{
                privacy    = @{ disable_telemetry = $true; disable_bing_search = $false }
                ui_debloat = @{ bloatware_list = @('A', 'B'); left_align_taskbar = $false }
                network    = @{ secure_dns_provider = 'off' }
            }
            $managed['privacy']['disable_telemetry'] | Should -Be $true
            $managed['privacy'].ContainsKey('disable_bing_search') | Should -Be $false
            $managed['ui_debloat'].ContainsKey('left_align_taskbar') | Should -Be $false
            $managed['ui_debloat']['bloatware_list'].Count | Should -Be 2
            $managed['network']['secure_dns_provider'] | Should -Be 'off'
        }

        It "Leaves nothing to manage when every boolean in <File> is set to false" -TestCases @(
            @{ File = "config.yaml" },
            @{ File = "profiles/developer.yaml" }
        ) {
            param($File)
            $yaml = (Get-Content -Path (Join-Path $PSScriptRoot $File) -Raw) -replace '(?m)^(\s{2}[a-z_]+):\s*true\s*$', '$1: false'
            $managed = ConvertTo-ManagedConfig -Config (ConvertFrom-SimpleYaml $yaml)
            foreach ($section in $script:Sections) {
                @($managed[$section].Values | Where-Object { $_ -is [bool] }).Count | Should -Be 0
            }
        }
    }

    Context "Shipped configuration files" {
        It "<File> passes schema validation" -TestCases @(
            @{ File = "config.yaml" },
            @{ File = "profiles/developer.yaml" }
        ) {
            param($File)
            function global:Write-Warn { param([string]$Text) $script:warned = $true }
            $script:warned = $false
            $config = ConvertFrom-SimpleYaml (Get-Content -Path (Join-Path $PSScriptRoot $File) -Raw)
            Test-ConfigFile -Config $config | Should -Be $true
            $script:warned | Should -Be $false
        }

        It "Default config.yaml enables no setting that -Revert cannot undo" {
            $managed = ConvertTo-ManagedConfig -Config (ConvertFrom-SimpleYaml (Get-Content -Path (Join-Path $PSScriptRoot "config.yaml") -Raw))
            foreach ($entry in (Get-ManualUndoSettings)) {
                $section, $key = $entry -split '\.', 2
                $managed[$section].ContainsKey($key) | Should -Be $false -Because "$entry is not undone by -Revert"
            }
        }
    }

    Context "Restore-ContextMenuSnapshot" {
        BeforeEach {
            $script:removedKeys = [System.Collections.ArrayList]@()
            function global:Remove-UserContextMenu { param([string]$SubKeyPath) $null = $script:removedKeys.Add($SubKeyPath) }
        }

        It "Removes only entries that were absent in the snapshot" {
            Mock Test-Path { return $true }
            $snapshot = [PSCustomObject]@{
                vscodeDirectoryBackground   = $true
                vscodeDirectory             = $false
                vscodeFile                  = $false
                vscodeDrive                 = $true
                terminalDirectoryBackground = $false
                terminalDirectory           = $true
                terminalDrive               = $true
            }
            Restore-ContextMenuSnapshot -ContextMenu $snapshot | Should -Be 3
            $script:removedKeys | Should -Contain 'Software\Classes\Directory\shell\VSCode'
            $script:removedKeys | Should -Contain 'Software\Classes\*\shell\VSCode'
            $script:removedKeys | Should -Contain 'Software\Classes\Directory\Background\shell\wt'
            $script:removedKeys | Should -Not -Contain 'Software\Classes\Directory\Background\shell\VSCode'
        }

        It "Removes nothing when no entry exists now" {
            Mock Test-Path { return $false }
            Restore-ContextMenuSnapshot -ContextMenu ([PSCustomObject]@{ vscodeDirectory = $false }) | Should -Be 0
            $script:removedKeys.Count | Should -Be 0
        }

        It "Treats a snapshot without drive keys as absent for those keys" {
            Mock Test-Path { return $true }
            $oldSnapshot = [PSCustomObject]@{
                vscodeDirectoryBackground   = $true
                vscodeDirectory             = $true
                vscodeFile                  = $true
                terminalDirectoryBackground = $true
                terminalDirectory           = $true
            }
            Restore-ContextMenuSnapshot -ContextMenu $oldSnapshot | Should -Be 2
            $script:removedKeys | Should -Contain 'Software\Classes\Drive\shell\VSCode'
            $script:removedKeys | Should -Contain 'Software\Classes\Drive\shell\wt'
        }
    }

    Context "Write-Skipped" {
        It "Records every skipped setting for the plan" {
            $script:skippedChanges = $null
            $VerboseOutput = $false
            Write-Skipped "privacy.disable_telemetry" "Requires Administrator elevation"
            Write-Skipped "developer.enable_long_paths" "Requires Administrator elevation"
            $script:skippedChanges.Count | Should -Be 2
            $script:skippedChanges[0].setting | Should -Be "privacy.disable_telemetry"
            $script:skippedChanges[1].reason | Should -Be "Requires Administrator elevation"
        }
    }

    Context "Static guarantees" {
        It "Declares -PlanJson and exits before the confirmation phase" {
            $paramNames = $ast.ParamBlock.Parameters | ForEach-Object { $_.Name.VariablePath.UserPath }
            $paramNames | Should -Contain "PlanJson"
            $text = Get-Content -Path (Join-Path $PSScriptRoot "setup.ps1") -Raw
            $text.IndexOf('if ($PlanJson) {') | Should -BeGreaterThan 0
            $text.IndexOf('if ($PlanJson) {') | Should -BeLessThan $text.IndexOf('# Confirmation & Execution Phase')
        }

        It "Never reads the nested context menu shape that snapshots do not contain" {
            (Get-Content -Path (Join-Path $PSScriptRoot "setup.ps1") -Raw) | Should -Not -Match 'contextMenu\.(vscode|terminal)\.'
        }
    }
}

Describe "clean-storage.ps1 safety rails" {
    BeforeAll {
        $code = Get-Content -Path (Join-Path $PSScriptRoot "clean-storage.ps1") -Raw
        $cleanAst = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        foreach ($f in $cleanAst.FindAll({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
            Set-Item -Path "Function:global:$($f.Name)" -Value $f.Body.GetScriptBlock()
        }
        $script:MockTargets = @(
            [PSCustomObject]@{ Id = "pip-cache"; Name = "pip Download Cache"; DisplayPath = "C:\Mock\pip"; TargetPath = "C:\Mock\pip"; ActionType = "DeleteFiles"; SizeBytes = 10L; Impact = "Cache is re-downloaded." }  # noqa: 26,91
            [PSCustomObject]@{ Id = "docker-prune"; Name = "Docker System Prune"; DisplayPath = "docker system prune -f"; TargetPath = ""; ActionType = "Command"; ActionCommand = "docker system prune -f"; SizeBytes = 0L; Impact = "Deletes stopped containers." }
            [PSCustomObject]@{ Id = "future-target"; Name = "Unknown Future Target"; DisplayPath = "C:\Mock\x"; TargetPath = "C:\Mock\x"; ActionType = "DeletePath"; SizeBytes = 5L; Impact = "Unknown." }  # noqa: 26,91
        )
    }

    BeforeEach {
        $global:ExportJson = $false
        $global:ExportPath = ""
        $global:WhatIf = $false
        $global:Yes = $false
        $global:Interactive = $false
        $global:MinAgeDays = 0
        $global:TargetIds = @()
        $script:cleanedIds = [System.Collections.ArrayList]@()
        function global:Collect-CleanupTargets { return $script:MockTargets }
        function global:Invoke-CleanupItem { param($Target, $ExecuteDryRun, $MinAgeDays) $null = $script:cleanedIds.Add($Target.Id); return 0L }
    }

    AfterAll {
        foreach ($name in 'ExportJson', 'ExportPath', 'WhatIf', 'Yes', 'Interactive', 'MinAgeDays', 'TargetIds') {
            Remove-Variable -Name $name -Scope Global -ErrorAction SilentlyContinue
        }
    }

    It "Exports Risk and Effect, and marks unknown ids as review" {
        $global:ExportJson = $true
        $parsed = (Main) | ConvertFrom-Json
        ($parsed.Targets | Where-Object { $_.Id -eq "pip-cache" }).Risk | Should -Be "low"
        ($parsed.Targets | Where-Object { $_.Id -eq "docker-prune" }).Risk | Should -Be "review"
        ($parsed.Targets | Where-Object { $_.Id -eq "future-target" }).Risk | Should -Be "review"
        ($parsed.Targets | Where-Object { $_.Id -eq "docker-prune" }).Effect | Should -Be "Deletes stopped containers."
        $script:cleanedIds.Count | Should -Be 0
    }

    It "-Yes without -TargetIds cleans low risk targets only" {
        $global:Yes = $true
        $null = Main 6>$null
        @($script:cleanedIds) | Should -Be @("pip-cache")
    }

    It "-Yes with -TargetIds cleans exactly the named targets" {
        $global:Yes = $true
        $global:TargetIds = @("docker-prune,pip-cache")
        $null = Main 6>$null
        @($script:cleanedIds | Sort-Object) | Should -Be @("docker-prune", "pip-cache")
    }

    It "Docker prune never removes volumes or tagged images" {
        $code | Should -Not -Match 'docker system prune[^"\r\n]*(--volumes|-a\b)'
    }
}
