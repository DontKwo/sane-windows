Describe "SaneWindows host API" {
    BeforeAll {
        function global:Invoke-RawHttp {
            [OutputType([hashtable])]
            param([int]$Port, [string]$Method, [string]$Path, [string]$HostHeader, [string]$Token = "", [string]$Body = "")
            # Sends one HTTP/1.1 request over a raw socket so the Host header can be forged.
            $client = New-Object System.Net.Sockets.TcpClient
            $client.Connect("127.0.0.1", $Port)
            try {
                $stream = $client.GetStream()
                $stream.ReadTimeout = 15000
                $bodyBytes = [System.Text.Encoding]::UTF8.GetBytes($Body)
                $head = "$Method $Path HTTP/1.1`r`nHost: $HostHeader`r`nConnection: close`r`n"
                if ($Token) { $head += "X-SaneWindows-Token: $Token`r`n" }
                if ($bodyBytes.Length -gt 0) { $head += "Content-Type: application/json`r`nContent-Length: $($bodyBytes.Length)`r`n" }
                $headBytes = [System.Text.Encoding]::ASCII.GetBytes($head + "`r`n")
                $stream.Write($headBytes, 0, $headBytes.Length)
                if ($bodyBytes.Length -gt 0) { $stream.Write($bodyBytes, 0, $bodyBytes.Length) }
                $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
                $raw = $reader.ReadToEnd()
            } finally {
                $client.Close()
            }
            $split = $raw.IndexOf("`r`n`r`n")
            $status = [int](($raw -split "`r`n")[0] -split ' ')[1]
            return @{ Status = $status; Headers = $raw.Substring(0, $split); Body = $raw.Substring($split + 4) }
        }

        $script:Exe = Join-Path $TestDrive "SaneWindows-Test.exe"
        & (Join-Path $PSScriptRoot "scripts\build_desktop_exe.ps1") -OutputPath $script:Exe -Version "9.8.7" | Out-Null
        if (-not (Test-Path $script:Exe)) { throw "Build did not produce $script:Exe" }

        $script:Workspace = Join-Path $TestDrive "workspace"
        New-Item -ItemType Directory -Path $script:Workspace -Force | Out-Null
        Copy-Item -Path (Join-Path $PSScriptRoot "config.yaml") -Destination $script:Workspace

        if ($env:SANE_WINDOWS_TEST_PORT) {
            $script:Port = [int]$env:SANE_WINDOWS_TEST_PORT
        } else {
            $probe = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
            $probe.Start()
            $script:Port = $probe.LocalEndpoint.Port
            $probe.Stop()
        }
        $script:GoodHost = "127.0.0.1:$($script:Port)"
        $script:Server = Start-Process -FilePath $script:Exe -ArgumentList @("--headless-server", "$($script:Port)", "--workspace=$($script:Workspace)") -PassThru -WindowStyle Hidden

        $script:Token = ""
        for ($i = 0; $i -lt 50 -and -not $script:Token; $i++) {
            try {
                $index = Invoke-RawHttp -Port $script:Port -Method GET -Path "/" -HostHeader $script:GoodHost
                if ($index.Body -match '<meta name="sw-token" content="([0-9a-f]{64})"') { $script:Token = $Matches[1] }
            } catch {
                Start-Sleep -Milliseconds 200
            }
        }
        if (-not $script:Token) { throw "Server did not start on port $script:Port" }
    }

    AfterAll {
        if ($script:Server -and -not $script:Server.HasExited) {
            Stop-Process -Id $script:Server.Id -Force
        }
    }

    It "Stamps the version from -Version into the executable" {
        (Get-Item $script:Exe).VersionInfo.FileVersion | Should -Be "9.8.7.0"
        (Get-Item $script:Exe).VersionInfo.ProductName | Should -Be "Sane Windows"
    }

    It "Passes its own self-test with the embedded scripts" {
        $out = & $script:Exe --self-test | Out-String
        $LASTEXITCODE | Should -Be 0
        $out | Should -Match "SELF_TEST_OK"
    }

    It "Rejects <Method> <Path> with <Expected> (<Why>)" -TestCases @(
        @{ Method = "GET";  Path = "/api/config";        UseToken = $false; UseHost = "good"; Expected = 403; Why = "no token" }
        @{ Method = "POST"; Path = "/api/setup/apply";   UseToken = $false; UseHost = "good"; Expected = 403; Why = "no token" }
        @{ Method = "GET";  Path = "/api/config";        UseToken = $true;  UseHost = "evil"; Expected = 403; Why = "foreign Host header" }
        @{ Method = "GET";  Path = "/";                  UseToken = $false; UseHost = "evil"; Expected = 403; Why = "foreign Host header" }
        @{ Method = "GET";  Path = "/api/setup/apply";   UseToken = $true;  UseHost = "good"; Expected = 405; Why = "GET on a mutating endpoint" }
        @{ Method = "GET";  Path = "/api/cleanup/run";   UseToken = $true;  UseHost = "good"; Expected = 405; Why = "GET on a mutating endpoint" }
        @{ Method = "GET";  Path = "/api/setup/revert";  UseToken = $true;  UseHost = "good"; Expected = 405; Why = "GET on a mutating endpoint" }
        @{ Method = "GET";  Path = "/api/tooling/action"; UseToken = $true; UseHost = "good"; Expected = 405; Why = "GET on a mutating endpoint" }
        @{ Method = "GET";  Path = "/payload/setup.ps1"; UseToken = $false; UseHost = "good"; Expected = 404; Why = "payload is not served" }
        @{ Method = "GET";  Path = "/no-such-file.js";   UseToken = $false; UseHost = "good"; Expected = 404; Why = "unknown static path" }
    ) {
        param($Method, $Path, $UseToken, $UseHost, $Expected, $Why)
        $hostHeader = if ($UseHost -eq "good") { $script:GoodHost } else { "evil.example:$($script:Port)" }
        $token = if ($UseToken) { $script:Token } else { "" }
        (Invoke-RawHttp -Port $script:Port -Method $Method -Path $Path -HostHeader $hostHeader -Token $token).Status | Should -Be $Expected
    }

    It "Serves the config with descriptions when the token and Host are right" {
        $res = Invoke-RawHttp -Port $script:Port -Method GET -Path "/api/config" -HostHeader $script:GoodHost -Token $script:Token
        $res.Status | Should -Be 200
        $json = $res.Body | ConvertFrom-Json
        $json.ok | Should -Be $true
        $json.sections.Count | Should -Be 7
        ($json.sections | Where-Object { $_.name -eq "privacy" }).items[0].description | Should -Not -BeNullOrEmpty
        ($json.sections | Where-Object { $_.name -eq "ui_debloat" }).lists[0].key | Should -Be "bloatware_list"
    }

    It "Reports version, admin state and workspace in health" {
        $json = (Invoke-RawHttp -Port $script:Port -Method GET -Path "/api/health" -HostHeader $script:GoodHost -Token $script:Token).Body | ConvertFrom-Json
        $json.version | Should -Be "9.8.7"
        $json.workspace | Should -Be $script:Workspace
        $json.isAdmin | Should -BeOfType [bool]
    }

    It "Refuses to clean when no target ids are sent" {
        $res = Invoke-RawHttp -Port $script:Port -Method POST -Path "/api/cleanup/run" -HostHeader $script:GoodHost -Token $script:Token -Body '{"minAgeDays":0,"targetIds":[]}'
        $json = $res.Body | ConvertFrom-Json
        $json.ok | Should -Be $false
        $json.output | Should -Match "Scan first"
    }

    It "Refuses a snapshot name outside the snapshots folder" {
        $res = Invoke-RawHttp -Port $script:Port -Method POST -Path "/api/setup/revert" -HostHeader $script:GoodHost -Token $script:Token -Body '{"snapshot":"..\\..\\config.yaml"}'
        ($res.Body | ConvertFrom-Json).output | Should -Be "Snapshot not found."
    }

    It "Reports a missing script as a failure instead of success" {
        $res = Invoke-RawHttp -Port $script:Port -Method POST -Path "/api/setup/preview" -HostHeader $script:GoodHost -Token $script:Token -Body '{}'
        $json = $res.Body | ConvertFrom-Json
        $json.ok | Should -Be $false
        $json.output | Should -Match "setup.ps1 not found"
    }

    It "Persists the theme preference in the workspace" {
        $null = Invoke-RawHttp -Port $script:Port -Method POST -Path "/api/prefs" -HostHeader $script:GoodHost -Token $script:Token -Body '{"theme":"light"}'
        $json = (Invoke-RawHttp -Port $script:Port -Method GET -Path "/api/health" -HostHeader $script:GoodHost -Token $script:Token).Body | ConvertFrom-Json
        $json.theme | Should -Be "light"
        Test-Path (Join-Path $script:Workspace "ui-prefs.json") | Should -Be $true
    }

    It "Serves a workspace whose path has spaces and non-ASCII characters" {
        $odd = Join-Path $TestDrive ("dk test " + [char]0x00F1 + " " + [char]0x65E5 + [char]0x672C)
        New-Item -ItemType Directory -Path $odd -Force | Out-Null
        Copy-Item -Path (Join-Path $PSScriptRoot "config.yaml") -Destination $odd
        $probe = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Loopback, 0)
        $probe.Start(); $oddPort = $probe.LocalEndpoint.Port; $probe.Stop()
        $proc = Start-Process -FilePath $script:Exe -ArgumentList @("--headless-server", "$oddPort", "--workspace=`"$odd`"") -PassThru -WindowStyle Hidden
        try {
            $token = ""
            for ($i = 0; $i -lt 50 -and -not $token; $i++) {
                try {
                    $index = Invoke-RawHttp -Port $oddPort -Method GET -Path "/" -HostHeader "127.0.0.1:$oddPort"
                    if ($index.Body -match 'content="([0-9a-f]{64})"') { $token = $Matches[1] }
                } catch { Start-Sleep -Milliseconds 200 }
            }
            $json = (Invoke-RawHttp -Port $oddPort -Method GET -Path "/api/config" -HostHeader "127.0.0.1:$oddPort" -Token $token).Body | ConvertFrom-Json
            $json.sections.Count | Should -Be 7
        } finally {
            if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
        }
    }

    It "Sends hardening headers on every response" {
        $res = Invoke-RawHttp -Port $script:Port -Method GET -Path "/" -HostHeader $script:GoodHost
        $res.Headers | Should -Match "X-Content-Type-Options: nosniff"
        $res.Headers | Should -Match "Content-Security-Policy: default-src 'self'; frame-ancestors 'none'"
    }

    It "Updates and persists bloatware_list and defender_dev_exclusions via /api/config" {
        $cfgRes = Invoke-RawHttp -Port $script:Port -Method GET -Path "/api/config" -HostHeader $script:GoodHost -Token $script:Token
        $parsed = $cfgRes.Body | ConvertFrom-Json
        $uiSec = $parsed.sections | Where-Object { $_.name -eq "ui_debloat" }
        $devSec = $parsed.sections | Where-Object { $_.name -eq "developer" }
        ($devSec.lists | Where-Object { $_.key -eq "defender_dev_exclusions" }) | Should -Not -BeNullOrEmpty

        $uiSec.lists[0].values = @("Microsoft.BingNews")
        $defList = $devSec.lists | Where-Object { $_.key -eq "defender_dev_exclusions" }
        $defList.values = @("git.exe", "uv.exe")

        $savePayload = @{ sections = $parsed.sections } | ConvertTo-Json -Depth 10
        $saveRes = Invoke-RawHttp -Port $script:Port -Method POST -Path "/api/config" -HostHeader $script:GoodHost -Token $script:Token -Body $savePayload
        ($saveRes.Body | ConvertFrom-Json).ok | Should -Be $true

        $cfgAfter = (Invoke-RawHttp -Port $script:Port -Method GET -Path "/api/config" -HostHeader $script:GoodHost -Token $script:Token).Body | ConvertFrom-Json
        $uiAfter = ($cfgAfter.sections | Where-Object { $_.name -eq "ui_debloat" }).lists | Where-Object { $_.key -eq "bloatware_list" }
        $defAfter = ($cfgAfter.sections | Where-Object { $_.name -eq "developer" }).lists | Where-Object { $_.key -eq "defender_dev_exclusions" }
        @($uiAfter.values) | Should -Be @("Microsoft.BingNews")
        @($defAfter.values) | Should -Be @("git.exe", "uv.exe")
    }
}
