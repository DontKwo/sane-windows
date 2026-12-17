Describe "Get-RegistryTargets" {
    BeforeAll {
        # Extract Get-RegistryTargets from setup.ps1
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq 'Get-RegistryTargets' }, $true)
        if ($func) {
            Invoke-Expression $func.Extent.Text
        } else {
            throw "Could not extract Get-RegistryTargets from setup.ps1"
        }
    }

    It "Returns expected categories" {
        $targets = Get-RegistryTargets
        $sections = $targets | ForEach-Object { $_.Section } | Select-Object -Unique

        $sections | Should -Contain "privacy"
        $sections | Should -Contain "explorer"
        $sections | Should -Contain "performance"
        $sections | Should -Contain "ui_debloat"
        $sections | Should -Contain "developer"
        $sections | Should -Contain "windows_update"
    }

    It "Returns expected keys and types (DWord vs String)" {
        $targets = Get-RegistryTargets

        # Test DWord conversion
        $telemetry = $targets | Where-Object { $_.Key -eq "disable_telemetry_hklm1" }
        $telemetry.Type | Should -Be "DWord"
        $telemetry.Path | Should -Be "HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection"  # noqa: 26

        # Test String conversion
        $stickyKeys = $targets | Where-Object { $_.Key -eq "sticky_keys" }
        $stickyKeys.Type | Should -Be "String"
        $stickyKeys.Name | Should -Be "Flags"
    }
}

Describe "Get-HumanReadableSettingDescription" {
    BeforeAll {
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq 'Get-HumanReadableSettingDescription' }, $true)
        if ($func) {
            Invoke-Expression $func.Extent.Text
        } else {
            throw "Could not extract Get-HumanReadableSettingDescription from setup.ps1"
        }
    }

    It "Returns human-readable descriptions for configured settings" {
        $descExp = Get-HumanReadableSettingDescription -Category "explorer" -SettingName "show_file_extensions"
        $descExp | Should -Be "Show file extensions for known file types"

        $descPriv = Get-HumanReadableSettingDescription -Category "privacy" -SettingName "disable_telemetry_policies"
        $descPriv | Should -Be "Disable Windows telemetry policies"

        $descUI = Get-HumanReadableSettingDescription -Category "ui_debloat" -SettingName "classic_context_menu"
        $descUI | Should -Be "Restore classic Windows 10 right-click context menu"

        $descTab = Get-HumanReadableSettingDescription -Category "developer" -SettingName "show_cwd_in_tab_title"
        $descTab | Should -Be "Show current folder path in Terminal tab title"

        $descUnix = Get-HumanReadableSettingDescription -Category "developer" -SettingName "enable_unix_commands"
        $descUnix | Should -Be "Enable GNU/Linux commands (rm, grep, nano, ls, cat, find, sed, awk) in Terminal"
    }

    It "Falls back gracefully for unknown settings" {
        $fallback = Get-HumanReadableSettingDescription -Category "custom" -SettingName "my_cool_setting"
        $fallback | Should -Be "my cool setting"
    }
}

Describe "Format-HumanReadableValue" {
    BeforeAll {
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq 'Format-HumanReadableValue' }, $true)
        if ($func) {
            Invoke-Expression $func.Extent.Text
        } else {
            throw "Could not extract Format-HumanReadableValue from setup.ps1"
        }
    }

    It "Formats null and missing values as <none>" {
        Format-HumanReadableValue -Value $null | Should -Be "<none>"
    }

    It "Formats standard booleans and numeric 0/1 to true and false" {
        Format-HumanReadableValue -Value 1 | Should -Be "true"
        Format-HumanReadableValue -Value 0 | Should -Be "false"
        Format-HumanReadableValue -Value "1" | Should -Be "true"
        Format-HumanReadableValue -Value "0" | Should -Be "false"
        Format-HumanReadableValue -Value "True" | Should -Be "true"
        Format-HumanReadableValue -Value "False" | Should -Be "false"
    }

    It "Handles inverted registry values properly" {
        Format-HumanReadableValue -Value 0 -Category "explorer" -SettingName "show_file_extensions" | Should -Be "true"
        Format-HumanReadableValue -Value 1 -Category "explorer" -SettingName "show_file_extensions" | Should -Be "false"

        Format-HumanReadableValue -Value 1 -Category "explorer" -SettingName "launch_to_this_pc" | Should -Be "true"
        Format-HumanReadableValue -Value 2 -Category "explorer" -SettingName "launch_to_this_pc" | Should -Be "false"

        Format-HumanReadableValue -Value 4 -Category "privacy" -SettingName "disable_diagtrack_service" | Should -Be "true"
        Format-HumanReadableValue -Value 2 -Category "privacy" -SettingName "disable_diagtrack_service" | Should -Be "false"
    }

    It "Preserves descriptive strings or complex values" {
        Format-HumanReadableValue -Value "Windows 10 Classic Style" | Should -Be "Windows 10 Classic Style"
        Format-HumanReadableValue -Value "Uninstall" | Should -Be "Uninstall"
    }
}

Describe "Format-TabTitlePath and Terminal Tab Title CWD" {
    BeforeAll {
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        foreach ($fnName in @('Remove-JsonComments', 'Write-Warn', 'Get-PowerShellProfilePaths', 'Get-WindowsTerminalSettingsPaths', 'Format-TabTitlePath', 'Get-TerminalTabTitleConfigured', 'Set-TerminalTabTitleCwd')) {
            $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq $fnName }, $true)
            if ($func) {
                Invoke-Expression $func.Extent.Text
            } else {
                throw "Could not extract $fnName from setup.ps1"
            }
        }
    }

    It "Formats short paths under HOME with ~ and forward slashes without truncation" {
        Format-TabTitlePath -ProviderPath "C:\Users\Devx\projects" -HomePath "C:\Users\Devx" | Should -Be "~/projects"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "C:\Users\Devx" -HomePath "C:\Users\Devx" | Should -Be "~"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath ("C:\Users\Devx" + [System.IO.Path]::DirectorySeparatorChar) -HomePath "C:\Users\Devx" | Should -Be "~"  # noqa: 26,91
    }

    It "Truncates long paths from the left to keep the current folder visible" {
        Format-TabTitlePath -ProviderPath "C:\Users\Devx\projects\sane-windows" -HomePath "C:\Users\Devx" | Should -Be "...s/sane-windows"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "C:\Users\Devxua\projects" -HomePath "C:\Users\Devx" | Should -Be "...evxua/projects"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "C:\Users\Devx\projects\sane-windows" -HomePath "C:\Users\Devx" -MaxLength 21 | Should -Be "...jects/sane-windows"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "C:\Users\Devx\projects\sane-windows" -HomePath "C:\Users\Devx" -MaxLength 0 | Should -Be "~/projects/sane-windows"  # noqa: 26,91
    }

    It "Does not false-match sibling user directories or non-HOME drives" {
        Format-TabTitlePath -ProviderPath "C:\Users\Devxua\projects" -HomePath "C:\Users\Devx" -MaxLength 0 | Should -Be "C:/Users/Devxua/projects"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "D:\work\repo" -HomePath "C:\Users\Devx" | Should -Be "D:/work/repo"  # noqa: 26,91
        Format-TabTitlePath -ProviderPath "" -HomePath "C:\Users\Devx" | Should -Be ""  # noqa: 26,91
    }

    It "Installs, detects, upgrades, and removes CWD tab title hook across profiles and Terminal settings" {
        $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("sane_win_test_" + [guid]::NewGuid().ToString("N"))
        $null = New-Item -ItemType Directory -Path $tempDir -Force
        try {
            $prof1 = Join-Path $tempDir "WindowsPowerShell\Microsoft.PowerShell_profile.ps1"
            $prof2 = Join-Path $tempDir "PowerShell\Microsoft.PowerShell_profile.ps1"
            $wtJson = Join-Path $tempDir "settings.json"

            [System.IO.File]::WriteAllText($wtJson, '{"profiles":{"defaults":{"suppressApplicationTitle":true},"list":[{"name":"Windows PowerShell","suppressApplicationTitle":true}]}}', [System.Text.Encoding]::UTF8)

            Get-TerminalTabTitleConfigured -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson) | Should -Be $false

            Set-TerminalTabTitleCwd -Enable $true -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson)

            Get-TerminalTabTitleConfigured -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson) | Should -Be $true
            $profContent = Get-Content -LiteralPath $prof1 -Raw
            $profContent | Should -Match '\[Console\]::Write\("\$esc\]0;'
            $profContent | Should -Match '\$maxLen = 17'
            $parsedWt = Get-Content -LiteralPath $wtJson -Raw | ConvertFrom-Json
            $parsedWt.profiles.defaults.suppressApplicationTitle | Should -Be $false
            $parsedWt.profiles.list[0].suppressApplicationTitle | Should -Be $false

            $legacyBlock = "# >>> Sane Windows Tab Title CWD >>>`r`nfunction global:prompt { 'old' }`r`n# <<< Sane Windows Tab Title CWD <<<"
            [System.IO.File]::WriteAllText($prof1, $legacyBlock, [System.Text.Encoding]::UTF8)
            Get-TerminalTabTitleConfigured -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson) | Should -Be $false

            Set-TerminalTabTitleCwd -Enable $true -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson)
            Get-TerminalTabTitleConfigured -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson) | Should -Be $true

            Set-TerminalTabTitleCwd -Enable $false -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson)
            Get-TerminalTabTitleConfigured -ProfilePaths @($prof1, $prof2) -WtSettingsPaths @($wtJson) | Should -Be $false
        } finally {
            if (Test-Path -LiteralPath $tempDir) {
                Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }
}

Describe "Unix/Linux Commands in Terminal (enable_unix_commands)" {
    BeforeAll {
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        foreach ($fnName in @('Write-Warn', 'Get-PowerShellProfilePaths', 'Find-GitUsrBinPath', 'Test-PathEntryPresent', 'Add-PathEntry', 'Remove-PathEntry', 'Get-UnixCommandsProfileSnippet', 'Get-UnixCommandsConfigured', 'Set-UnixCommands')) {
            $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq $fnName }, $true)
            if ($func) {
                Invoke-Expression $func.Extent.Text
            } else {
                throw "Could not extract $fnName from setup.ps1"
            }
        }
    }

    It "Tests, adds, and removes PATH entries idempotently and case-insensitively" {
        $base = Join-Path ([System.IO.Path]::GetTempPath()) "sw_path_test"
        $entry = Join-Path $base "Git\usr\bin"
        $sysDir = Join-Path $base "SystemBin"
        $toolsDir = Join-Path $base "Tools"
        $lowerEntry = $entry.ToLowerInvariant() + "\"

        Test-PathEntryPresent -PathString "" -Entry $entry | Should -Be $false
        Test-PathEntryPresent -PathString "$sysDir;$lowerEntry" -Entry $entry | Should -Be $true

        $added1 = Add-PathEntry -PathString "$sysDir;" -Entry $entry
        $added1 | Should -Be "$sysDir;$entry"

        $added2 = Add-PathEntry -PathString $added1 -Entry $lowerEntry
        $added2 | Should -Be $added1

        $addedEmpty = Add-PathEntry -PathString "" -Entry $entry
        $addedEmpty | Should -Be $entry

        $removed = Remove-PathEntry -PathString "$sysDir;$lowerEntry;$toolsDir" -Entry $entry
        $removed | Should -Be "$sysDir;$toolsDir"
    }

    It "Detects valid Git usr\bin directories containing rm.exe and grep.exe" {
        $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("sane_win_usrbin_" + [guid]::NewGuid().ToString("N"))
        $incompleteDir = Join-Path $tempDir "incomplete\usr\bin"
        $validDir = Join-Path $tempDir "valid\usr\bin"
        $null = New-Item -ItemType Directory -Path $incompleteDir -Force
        $null = New-Item -ItemType Directory -Path $validDir -Force
        try {
            [System.IO.File]::WriteAllText((Join-Path $incompleteDir "rm.exe"), "")
            [System.IO.File]::WriteAllText((Join-Path $validDir "rm.exe"), "")
            [System.IO.File]::WriteAllText((Join-Path $validDir "grep.exe"), "")

            Find-GitUsrBinPath -CandidatePaths @($incompleteDir) | Should -BeNullOrEmpty
            Find-GitUsrBinPath -CandidatePaths @($incompleteDir, $validDir) | Should -Be $validDir
        } finally {
            if (Test-Path -LiteralPath $tempDir) {
                Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }

    It "Generates a syntactically valid PowerShell profile snippet" {
        $snippet = Get-UnixCommandsProfileSnippet
        $tokens = $null
        $errs = $null
        [void][System.Management.Automation.Language.Parser]::ParseInput($snippet, [ref]$tokens, [ref]$errs)
        $errs | Should -BeNullOrEmpty
        $snippet | Should -Match '# >>> Sane Windows Unix Commands >>>'
        $snippet | Should -Match "Remove-Item `"Alias:\`$__saneAlias`""  # noqa: 26
        $snippet | Should -Match 'Set-Alias -Name \$__sanePin'
    }

    It "Installs, detects idempotently, preserves existing profile content, and uninstalls cleanly" {
        $tempDir = Join-Path ([System.IO.Path]::GetTempPath()) ("sane_win_unix_prof_" + [guid]::NewGuid().ToString("N"))
        $null = New-Item -ItemType Directory -Path $tempDir -Force
        try {
            $prof1 = Join-Path $tempDir "WindowsPowerShell\Microsoft.PowerShell_profile.ps1"
            $prof2 = Join-Path $tempDir "PowerShell\Microsoft.PowerShell_profile.ps1"
            $fakeUsrBin = Join-Path $tempDir "Git\usr\bin"
            $null = New-Item -ItemType Directory -Path $fakeUsrBin -Force
            [System.IO.File]::WriteAllText((Join-Path $fakeUsrBin "rm.exe"), "")
            [System.IO.File]::WriteAllText((Join-Path $fakeUsrBin "grep.exe"), "")

            $null = New-Item -ItemType Directory -Path (Split-Path -Parent $prof1) -Force
            [System.IO.File]::WriteAllText($prof1, "# Existing user setting`r`nSet-Alias mycmd Get-Date", [System.Text.Encoding]::UTF8)

            Get-UnixCommandsConfigured -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -UserPathOverride $fakeUsrBin | Should -Be $false

            Set-UnixCommands -Enable $true -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -SkipEnvUpdate $true -SkipInstall $true

            Get-UnixCommandsConfigured -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -UserPathOverride $fakeUsrBin | Should -Be $true
            Get-UnixCommandsConfigured -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -UserPathOverride (Join-Path $tempDir "OtherBin") | Should -Be $false

            # Re-apply should stay idempotent (single marker block) and preserve pre-existing profile lines
            Set-UnixCommands -Enable $true -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -SkipEnvUpdate $true -SkipInstall $true
            $c1 = Get-Content -LiteralPath $prof1 -Raw
            $c1 | Should -Match 'Set-Alias mycmd Get-Date'
            ([regex]::Matches($c1, [regex]::Escape('# >>> Sane Windows Unix Commands >>>')).Count) | Should -Be 1

            # Disable removes block cleanly while preserving existing user content
            Set-UnixCommands -Enable $false -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -SkipEnvUpdate $true
            Get-UnixCommandsConfigured -ProfilePaths @($prof1, $prof2) -UsrBinPath $fakeUsrBin -UserPathOverride $fakeUsrBin | Should -Be $false
            $c1After = Get-Content -LiteralPath $prof1 -Raw
            $c1After | Should -Match 'Set-Alias mycmd Get-Date'
            $c1After | Should -Not -Match 'Sane Windows Unix Commands'
        } finally {
            if (Test-Path -LiteralPath $tempDir) {
                Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }
}

Describe "Snapshot revert and GUID power scheme checks" {
    BeforeAll {
        $script:changedList = [System.Collections.ArrayList]@()
        $code = Get-Content -Path "$PSScriptRoot/setup.ps1" -Raw
        $ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$null, [ref]$null)
        foreach ($fnName in @('Write-Warn', 'Write-Changed', 'Get-ManualUndoSettings', 'Get-ListedPowerSchemeGuids', 'Test-UltimatePerformanceSchemeGuid', 'Test-UltimatePerformanceUnlocked', 'Restore-ScheduledTaskSnapshot', 'Restore-DefenderExclusionsSnapshot', 'Restore-AdapterDnsSnapshot', 'Restore-DevShortcutsSnapshot')) {
            $func = $ast.Find({ $args[0] -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $args[0].Name -eq $fnName }, $true)
            if ($func) {
                Invoke-Expression $func.Extent.Text
            } else {
                throw "Could not extract $fnName from setup.ps1"
            }
        }
    }

    It "Leaves only remove_bloatware_apps in Get-ManualUndoSettings" {
        @(Get-ManualUndoSettings) | Should -Be @('ui_debloat.remove_bloatware_apps')
    }

    It "Detects Ultimate Performance by GUID in powercfg /list output regardless of Windows display language" {
        $germanOutput = @(
            'Bestehende Energieschemas (* Aktiv)',
            '-----------------------------------',
            'GUID des Energieschemas: 381b4222-f694-41f0-9685-ff5bb260df2e  (Ausbalanciert) *',
            'GUID des Energieschemas: e9a42b02-d5df-448d-aa00-03f14749eb61  (Ultimative Leistung)'
        )
        Test-UltimatePerformanceUnlocked -PowerCfgLines $germanOutput | Should -Be $true
        Test-UltimatePerformanceUnlocked -PowerCfgLines @('Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced) *') -SchemesRegRoot 'HKLM:\NoSuchKey' | Should -Be $false  # noqa: 26
    }

    It "Re-enables only scheduled tasks that were not disabled in snapshot" {
        $script:enabledTasks = [System.Collections.ArrayList]@()
        $snapTasks = @(
            [PSCustomObject]@{ Path = '\Microsoft\Windows\Application Experience\'; Name = 'ProgramDataUpdater'; State = 'Ready' },
            [PSCustomObject]@{ Path = '\Microsoft\Windows\DiskDiagnostic\'; Name = 'OtherTask'; State = 'Disabled' }
        )
        $res = Restore-ScheduledTaskSnapshot -ScheduledTasks $snapTasks -IsAdmin $true -GetStateFn { param($p, $n) return 'Disabled' } -EnableTaskFn { param($p, $n) $null = $script:enabledTasks.Add($n) }
        $res.reverted | Should -Be 1
        @($script:enabledTasks) | Should -Be @('ProgramDataUpdater')
    }

    It "Removes only Defender exclusions added after the snapshot" {
        $script:removedDef = [System.Collections.ArrayList]@()
        $res = Restore-DefenderExclusionsSnapshot -OriginalExclusions @('existing.exe') -TargetExclusions @('git.exe', 'uv.exe') -CurrentExclusions @('existing.exe', 'git.exe', 'usertool.exe') -IsAdmin $true -RemoveFn { param($p) $null = $script:removedDef.Add($p) }
        $res.reverted | Should -Be 1
        @($script:removedDef) | Should -Be @('git.exe')
    }

    It "Restores DHCP or static DNS servers per adapter from snapshot" {
        $script:dnsOps = [System.Collections.ArrayList]@()
        $saved = @(
            [PSCustomObject]@{ alias = 'Ethernet'; guid = '{1}'; dhcpV4 = $true; dhcpV6 = $true; ipv4Servers = @('198.51.100.1'); ipv6Servers = @() },
            [PSCustomObject]@{ alias = 'Wi-Fi'; guid = '{2}'; dhcpV4 = $false; dhcpV6 = $true; ipv4Servers = @('9.9.9.9'); ipv6Servers = @() }
        )
        $curr = @(
            [PSCustomObject]@{ alias = 'Ethernet'; guid = '{1}'; dhcpV4 = $false; dhcpV6 = $false; ipv4Servers = @('1.1.1.1'); ipv6Servers = @() },
            [PSCustomObject]@{ alias = 'Wi-Fi'; guid = '{2}'; dhcpV4 = $false; dhcpV6 = $false; ipv4Servers = @('1.1.1.1'); ipv6Servers = @() }
        )
        $res = Restore-AdapterDnsSnapshot -SavedAdapters $saved -CurrentAdapters $curr -IsAdmin $true -ResetFn { param($a) $null = $script:dnsOps.Add("reset:$a") } -SetServersFn { param($a, $s) $null = $script:dnsOps.Add("set:${a}:" + ($s -join ',')) }
        $res.reverted | Should -Be 2
        @($script:dnsOps) | Should -Contain 'reset:Ethernet'
        @($script:dnsOps) | Should -Contain 'set:Wi-Fi:9.9.9.9'
    }

    It "Strips only the Sane Windows developer shortcuts block from PowerShell profiles while keeping user code" {
        $tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("sane_win_devprof_" + [guid]::NewGuid().ToString("N"))
        $null = New-Item -ItemType Directory -Path $tmpDir -Force
        try {
            $profPath = Join-Path $tmpDir "Microsoft.PowerShell_profile.ps1"
            $content = "# User config`r`nSet-Alias mycmd Get-Date`r`n# >>> Sane Windows Developer Ergonomics >>>`r`nSet-Alias -Name which -Value Get-Command -Scope Global`r`n# <<< Sane Windows Developer Ergonomics <<<`r`n"
            [System.IO.File]::WriteAllText($profPath, $content, [System.Text.Encoding]::UTF8)
            $saved = [PSCustomObject]@{ $profPath = $false }
            $cnt = Restore-DevShortcutsSnapshot -SavedStates $saved -ProfilePaths @($profPath)
            $cnt | Should -Be 1
            $after = Get-Content -LiteralPath $profPath -Raw
            $after | Should -Match 'Set-Alias mycmd Get-Date'
            $after | Should -Not -Match 'Sane Windows Developer Ergonomics'
        } finally {
            Remove-Item -LiteralPath $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
