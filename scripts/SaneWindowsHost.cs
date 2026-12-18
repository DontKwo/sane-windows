using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Net.Http;
using System.Net.Sockets;
using System.Reflection;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

namespace SaneWindowsHost
{
    internal static class Program
    {
        private static readonly Dictionary<string, byte[]> Assets = new Dictionary<string, byte[]>(StringComparer.OrdinalIgnoreCase);
        private static readonly object FileLock = new object();
        private static readonly HashSet<string> AllowedTools = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "git", "uv", "python", "pnpm", "npm", "cargo", "docker", "wsl", "grep", "nano"
        };
        private static string _workspaceDir;
        private static string _apiToken;
        private static int _port;
        private static bool _embeddedWorkspace;
        private static long _lastRequestTicks;

        [STAThread]
        private static int Main(string[] args)
        {
            bool selfTest = false;
            bool headless = false;
            int requestedPort = 0;
            string screenshotTarget = null;
            string workspaceArg = null;

            for (int i = 0; i < args.Length; i++)
            {
                string arg = args[i] ?? string.Empty;
                if (arg == "--self-test")
                {
                    selfTest = true;
                }
                else if (arg == "--headless-server")
                {
                    headless = true;
                    if (i + 1 < args.Length)
                    {
                        int parsedPort;
                        if (int.TryParse(args[i + 1], out parsedPort))
                        {
                            requestedPort = parsedPort;
                            i++;
                        }
                    }
                }
                else if (arg.StartsWith("--screenshot=", StringComparison.OrdinalIgnoreCase))
                {
                    screenshotTarget = arg.Substring("--screenshot=".Length).Trim();
                }
                else if (arg == "--screenshot" && i + 1 < args.Length)
                {
                    screenshotTarget = (args[i + 1] ?? string.Empty).Trim();
                    i++;
                }
                else if (arg.StartsWith("--workspace=", StringComparison.OrdinalIgnoreCase))
                {
                    workspaceArg = arg.Substring("--workspace=".Length).Trim().Trim('"');
                }
            }

            LoadEmbeddedAssets();
            string ephemeralDir = null;
            if (!string.IsNullOrWhiteSpace(workspaceArg))
            {
                _workspaceDir = Path.GetFullPath(workspaceArg);
            }
            else if (selfTest || !string.IsNullOrWhiteSpace(screenshotTarget))
            {
                ephemeralDir = Path.Combine(Path.GetTempPath(), "sane_win_ws_" + Guid.NewGuid().ToString("N"));
                _workspaceDir = ephemeralDir;
                _embeddedWorkspace = true;
                ExtractPayload(_workspaceDir);
            }
            else
            {
                _workspaceDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "SaneWindows", "workspace");
                _embeddedWorkspace = true;
                ExtractPayload(_workspaceDir);
            }
            _apiToken = NewToken();
            TcpListener listener = new TcpListener(IPAddress.Loopback, requestedPort);
            listener.Start();
            int port = ((IPEndPoint)listener.LocalEndpoint).Port;
            _port = port;

            CancellationTokenSource cts = new CancellationTokenSource();
            Task.Run(() => RunServerLoop(listener, cts.Token));

            string baseUrl = "http://127.0.0.1:" + port + "/"; // noqa: 26
            if (selfTest)
            {
                using (var anon = new HttpClient())
                {
                    anon.Timeout = TimeSpan.FromSeconds(5);
                    try
                    {
                        HttpResponseMessage denied = anon.GetAsync(baseUrl + "api/config").GetAwaiter().GetResult();
                        if ((int)denied.StatusCode != 403)
                        {
                            throw new InvalidOperationException("Self-test failed: API answered without a token.");
                        }
                    }
                    catch (Exception ex)
                    {
                        throw new InvalidOperationException("Self-test failed probing anonymous API access.", ex);
                    }
                }
                using (var http = new HttpClient())
                {
                    http.Timeout = TimeSpan.FromSeconds(5);
                    http.DefaultRequestHeaders.Add("X-SaneWindows-Token", _apiToken);
                    string html = http.GetStringAsync(baseUrl).GetAwaiter().GetResult();
                    if (string.IsNullOrEmpty(html) || !html.Contains("Sane Windows"))
                    {
                        throw new InvalidOperationException("Self-test failed: HTML shell missing.");
                    }
                    string health = http.GetStringAsync(baseUrl + "api/health").GetAwaiter().GetResult();
                    if (!health.Contains("\"ok\":true"))
                    {
                        throw new InvalidOperationException("Self-test failed: health endpoint failed.");
                    }
                    string cfg = http.GetStringAsync(baseUrl + "api/config").GetAwaiter().GetResult();
                    if (!cfg.Contains("\"ok\":true"))
                    {
                        throw new InvalidOperationException("Self-test failed: config endpoint failed.");
                    }
                    if (!cfg.Contains("\"key\":"))
                    {
                        throw new InvalidOperationException("Self-test failed: workspace has no config.yaml settings.");
                    }
                    foreach (string script in new[] { "setup.ps1", "setup_duplicate_tab.ps1", "clean-storage.ps1", "check-tooling.ps1" })
                    {
                        if (!File.Exists(Path.Combine(_workspaceDir, script)))
                        {
                            throw new InvalidOperationException("Self-test failed: " + script + " missing from workspace.");
                        }
                    }
                }
                Console.WriteLine("SELF_TEST_OK " + baseUrl);
                Console.Out.Flush();
                cts.Cancel();
                try { listener.Stop(); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
                DeleteEphemeralWorkspace(ephemeralDir);
                return 0;
            }

            if (!string.IsNullOrWhiteSpace(screenshotTarget))
            {
                int exitCode = CaptureHeadlessScreenshot(baseUrl, screenshotTarget);
                cts.Cancel();
                try { listener.Stop(); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
                DeleteEphemeralWorkspace(ephemeralDir);
                return exitCode;
            }

            if (headless)
            {
                Console.WriteLine("READY " + baseUrl);
                Console.Out.Flush();
                try
                {
                    while (!cts.IsCancellationRequested)
                    {
                        Thread.Sleep(200);
                    }
                }
                catch
                {
                    // Exit headless loop cleanly
                }
                listener.Stop();
                return 0;
            }

            LaunchDesktopWindow(baseUrl);
            cts.Cancel();
            try { listener.Stop(); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
            return 0;
        }

        private static void ExtractPayload(string dir)
        {
            Directory.CreateDirectory(dir);
            Directory.CreateDirectory(Path.Combine(dir, "snapshots"));
            foreach (KeyValuePair<string, byte[]> asset in Assets)
            {
                if (!asset.Key.StartsWith("payload/", StringComparison.OrdinalIgnoreCase)) continue;
                string rel = asset.Key.Substring("payload/".Length).Replace('/', Path.DirectorySeparatorChar);
                string target = Path.Combine(dir, rel);
                string parent = Path.GetDirectoryName(target);
                if (!string.IsNullOrEmpty(parent)) Directory.CreateDirectory(parent);
                bool isUserConfig = string.Equals(rel, "config.yaml", StringComparison.OrdinalIgnoreCase);
                if (isUserConfig && File.Exists(target)) continue;
                File.WriteAllBytes(target, asset.Value);
            }
        }

        private static void DeleteEphemeralWorkspace(string dir)
        {
            if (string.IsNullOrEmpty(dir)) return;
            try { Directory.Delete(dir, true); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
        }

        private static string NewToken()
        {
            byte[] buf = new byte[32];
            using (var rng = new RNGCryptoServiceProvider())
            {
                rng.GetBytes(buf);
            }
            return BitConverter.ToString(buf).Replace("-", string.Empty).ToLowerInvariant();
        }

        private static bool IsAdministrator()
        {
            using (WindowsIdentity identity = WindowsIdentity.GetCurrent())
            {
                return new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator);
            }
        }

        private static string AppVersion()
        {
            Version v = Assembly.GetExecutingAssembly().GetName().Version;
            return v.Major + "." + v.Minor + "." + v.Build;
        }

        private static bool IsAllowedHost(string hostHeader)
        {
            return string.Equals(hostHeader, "127.0.0.1:" + _port, StringComparison.OrdinalIgnoreCase)
                || string.Equals(hostHeader, "localhost:" + _port, StringComparison.OrdinalIgnoreCase);
        }

        private static bool IsReadOnlyApi(string reqPath, string method)
        {
            if (method != "GET") return false;
            return reqPath == "/api/health" || reqPath == "/api/config" || reqPath == "/api/snapshots";
        }

        private static int CaptureHeadlessScreenshot(string baseUrl, string targetPath)
        {
            string outPng = targetPath.EndsWith(".png", StringComparison.OrdinalIgnoreCase)
                ? Path.GetFullPath(targetPath)
                : Path.GetFullPath(Path.Combine(targetPath, "01_main.png"));
            string parentDir = Path.GetDirectoryName(outPng);
            if (!string.IsNullOrEmpty(parentDir))
            {
                Directory.CreateDirectory(parentDir);
            }
            string browserExe = FindAppShellBrowser();
            if (string.IsNullOrEmpty(browserExe))
            {
                Console.Error.WriteLine("No Chromium/Edge executable found for --screenshot.");
                return 1;
            }

            string profileDir = Path.Combine(Path.GetTempPath(), "sane_win_shot_" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(profileDir);
            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = browserExe,
                    Arguments = "--headless=new --disable-gpu --no-sandbox --hide-scrollbars --window-size=1440,900 --virtual-time-budget=2500 --user-data-dir=\"" + profileDir + "\" --screenshot=\"" + outPng + "\" " + baseUrl,
                    UseShellExecute = false,
                    CreateNoWindow = true
                };
                using (Process proc = Process.Start(psi))
                {
                    if (proc == null || !proc.WaitForExit(45000))
                    {
                        Console.Error.WriteLine("Headless screenshot browser timed out.");
                        return 1;
                    }
                }
                if (!File.Exists(outPng) || new FileInfo(outPng).Length < 1000)
                {
                    Console.Error.WriteLine("Screenshot output missing or empty: " + outPng);
                    return 1;
                }
                Console.WriteLine("SCREENSHOT_OK " + outPng);
                Console.Out.Flush();
                return 0;
            }
            finally
            {
                try { Directory.Delete(profileDir, true); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
            }
        }

        private static void LoadEmbeddedAssets()
        {
            Assembly asm = Assembly.GetExecutingAssembly();
            using (Stream stream = asm.GetManifestResourceStream("app-assets.zip"))
            {
                if (stream == null)
                {
                    throw new InvalidOperationException("Embedded app-assets.zip missing.");
                }
                using (ZipArchive archive = new ZipArchive(stream, ZipArchiveMode.Read))
                {
                    foreach (ZipArchiveEntry entry in archive.Entries)
                    {
                        if (string.IsNullOrEmpty(entry.Name)) continue;
                        string key = entry.FullName.Replace('\\', '/').TrimStart('/');
                        using (Stream entryStream = entry.Open())
                        using (MemoryStream ms = new MemoryStream())
                        {
                            entryStream.CopyTo(ms);
                            Assets[key] = ms.ToArray();
                        }
                    }
                }
            }
        }

        private static void LaunchDesktopWindow(string baseUrl)
        {
            string browserExe = FindAppShellBrowser();
            string profileDir = Path.Combine(
                Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                "SaneWindows",
                "WindowProfile"
            );
            Directory.CreateDirectory(profileDir);

            if (!string.IsNullOrEmpty(browserExe))
            {
                var psi = new ProcessStartInfo
                {
                    FileName = browserExe,
                    Arguments = "--app=" + baseUrl + " --user-data-dir=\"" + profileDir + "\" --new-window --window-size=1280,820 --no-first-run --no-default-browser-check",
                    UseShellExecute = false
                };
                using (Process proc = Process.Start(psi))
                {
                    if (proc != null)
                    {
                        proc.WaitForExit();
                        return;
                    }
                }
            }
            Process.Start(new ProcessStartInfo { FileName = baseUrl, UseShellExecute = true });
            Interlocked.Exchange(ref _lastRequestTicks, DateTime.UtcNow.Ticks);
            while ((DateTime.UtcNow.Ticks - Interlocked.Read(ref _lastRequestTicks)) < TimeSpan.FromSeconds(30).Ticks)
            {
                Thread.Sleep(1000);
            }
        }

        private static string FindAppShellBrowser()
        {
            string pf86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
            string pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
            string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            string[] candidates = new[]
            {
                Path.Combine(pf86, "Microsoft", "Edge", "Application", "msedge.exe"),
                Path.Combine(pf, "Microsoft", "Edge", "Application", "msedge.exe"),
                Path.Combine(pf, "Google", "Chrome", "Application", "chrome.exe"),
                Path.Combine(pf86, "Google", "Chrome", "Application", "chrome.exe"),
                Path.Combine(local, "Google", "Chrome", "Application", "chrome.exe")
            };
            foreach (string path in candidates)
            {
                if (!string.IsNullOrEmpty(path) && File.Exists(path)) return path;
            }
            return string.Empty;
        }

        private static void RunServerLoop(TcpListener listener, CancellationToken token)
        {
            while (!token.IsCancellationRequested)
            {
                try
                {
                    TcpClient client = listener.AcceptTcpClient();
                    Task.Run(() => HandleClient(client));
                }
                catch
                {
                    if (token.IsCancellationRequested) break;
                }
            }
        }

        private static void HandleClient(TcpClient client)
        {
            using (client)
            using (NetworkStream stream = client.GetStream())
            {
                try
                {
                    Interlocked.Exchange(ref _lastRequestTicks, DateTime.UtcNow.Ticks);
                    var reader = new StreamReader(stream, Encoding.UTF8, false, 4096, true);
                    string requestLine = reader.ReadLine();
                    if (string.IsNullOrEmpty(requestLine)) return;

                    int contentLength = 0;
                    string hostHeader = string.Empty;
                    string tokenHeader = string.Empty;
                    string line;
                    while (!string.IsNullOrEmpty(line = reader.ReadLine()))
                    {
                        if (line.StartsWith("Content-Length:", StringComparison.OrdinalIgnoreCase))
                        {
                            int.TryParse(line.Substring("Content-Length:".Length).Trim(), out contentLength);
                        }
                        else if (line.StartsWith("Host:", StringComparison.OrdinalIgnoreCase))
                        {
                            hostHeader = line.Substring("Host:".Length).Trim();
                        }
                        else if (line.StartsWith("X-SaneWindows-Token:", StringComparison.OrdinalIgnoreCase))
                        {
                            tokenHeader = line.Substring("X-SaneWindows-Token:".Length).Trim();
                        }
                    }

                    if (contentLength < 0 || contentLength > 1048576)
                    {
                        WriteHttpResponse(stream, 403, "text/plain; charset=utf-8", Encoding.UTF8.GetBytes("Forbidden"));
                        return;
                    }

                    string bodyText = string.Empty;
                    if (contentLength > 0)
                    {
                        char[] buf = new char[contentLength];
                        int totalRead = 0;
                        while (totalRead < contentLength)
                        {
                            int n = reader.Read(buf, totalRead, contentLength - totalRead);
                            if (n <= 0) break;
                            totalRead += n;
                        }
                        bodyText = new string(buf, 0, totalRead);
                    }

                    if (!IsAllowedHost(hostHeader))
                    {
                        WriteHttpResponse(stream, 403, "text/plain; charset=utf-8", Encoding.UTF8.GetBytes("Forbidden"));
                        return;
                    }

                    string[] parts = requestLine.Split(' ');
                    string method = parts.Length >= 1 ? parts[0] : "GET";
                    string rawTarget = parts.Length >= 2 ? parts[1] : "/";
                    int qIdx = rawTarget.IndexOf('?');
                    string reqPath = Uri.UnescapeDataString(qIdx >= 0 ? rawTarget.Substring(0, qIdx) : rawTarget);

                    if (reqPath.StartsWith("/api/", StringComparison.OrdinalIgnoreCase))
                    {
                        if (!string.Equals(tokenHeader, _apiToken, StringComparison.Ordinal))
                        {
                            WriteHttpResponse(stream, 403, "application/json; charset=utf-8", Encoding.UTF8.GetBytes("{\"ok\":false,\"output\":\"Forbidden\"}"));
                            return;
                        }
                        if (method != "POST" && !IsReadOnlyApi(reqPath, method))
                        {
                            WriteHttpResponse(stream, 405, "application/json; charset=utf-8", Encoding.UTF8.GetBytes("{\"ok\":false,\"output\":\"Method Not Allowed\"}"));
                            return;
                        }
                        byte[] jsonBytes = Encoding.UTF8.GetBytes(HandleApi(method, reqPath, bodyText));
                        WriteHttpResponse(stream, 200, "application/json; charset=utf-8", jsonBytes);
                        return;
                    }

                    string key = reqPath == "/" ? "index.html" : reqPath.TrimStart('/');
                    byte[] body;
                    if (method != "GET" || key.StartsWith("payload/", StringComparison.OrdinalIgnoreCase) || !Assets.TryGetValue(key, out body))
                    {
                        WriteHttpResponse(stream, 404, "text/plain; charset=utf-8", Encoding.UTF8.GetBytes("Not Found"));
                        return;
                    }
                    if (key == "index.html")
                    {
                        body = Encoding.UTF8.GetBytes(Encoding.UTF8.GetString(body).Replace("__SW_TOKEN__", _apiToken));
                    }
                    WriteHttpResponse(stream, 200, GetMimeType(key), body);
                }
                catch
                {
                    // Ignore closed browser socket
                }
            }
        }

        private static string HandleApi(string method, string reqPath, string bodyText)
        {
            var ser = new JavaScriptSerializer { MaxJsonLength = int.MaxValue };
            if (reqPath == "/api/health")
            {
                return ser.Serialize(new Dictionary<string, object>
                {
                    { "ok", true },
                    { "workspace", _workspaceDir },
                    { "workspaceDisplay", DisplayPath(_workspaceDir) },
                    { "version", AppVersion() },
                    { "isAdmin", IsAdministrator() },
                    { "embeddedWorkspace", _embeddedWorkspace },
                    { "theme", ReadTheme() }
                });
            }
            if (reqPath == "/api/prefs")
            {
                var req = DeserializeDict(ser, bodyText);
                WriteTheme(req.ContainsKey("theme") && req["theme"] != null ? req["theme"].ToString() : string.Empty);
                return ser.Serialize(new Dictionary<string, object> { { "ok", true } });
            }
            if (reqPath == "/api/config" && method == "GET")
            {
                return ser.Serialize(new Dictionary<string, object> { { "ok", true }, { "sections", ParseConfigYaml() } });
            }
            if (reqPath == "/api/config" && method == "POST")
            {
                var req = DeserializeDict(ser, bodyText);
                SaveConfigYaml(req);
                return ser.Serialize(new Dictionary<string, object> { { "ok", true }, { "output", "Updated config.yaml" } });
            }
            if (reqPath == "/api/snapshots")
            {
                return ser.Serialize(new Dictionary<string, object> { { "ok", true }, { "snapshots", ListSnapshots() } });
            }
            if (reqPath == "/api/setup/preview")
            {
                return ser.Serialize(RunSetupPlan(ser));
            }
            if (reqPath == "/api/setup/apply")
            {
                return ser.Serialize(RunPowerShell("setup.ps1", "-Yes -NoExplorerRestart"));
            }
            if (reqPath == "/api/setup/revert")
            {
                var req = DeserializeDict(ser, bodyText);
                string snap = req.ContainsKey("snapshot") && req["snapshot"] != null ? req["snapshot"].ToString() : string.Empty;
                string safeName = Path.GetFileName(snap);
                string snapPath = Path.Combine(_workspaceDir, "snapshots", safeName);
                if (!Regex.IsMatch(safeName, @"^(latest|snapshot_\d{8}_\d{6})\.json$") || !File.Exists(snapPath))
                {
                    return ser.Serialize(new Dictionary<string, object> { { "ok", false }, { "output", "Snapshot not found." } });
                }
                return ser.Serialize(RunPowerShell("setup.ps1", "-Revert -NoExplorerRestart -SnapshotPath \"" + snapPath + "\""));
            }
            if (reqPath == "/api/cleanup/scan")
            {
                var req = DeserializeDict(ser, bodyText);
                int days = req.ContainsKey("minAgeDays") ? Convert.ToInt32(req["minAgeDays"]) : 0;
                return ser.Serialize(RunCleanupScan(ser, days));
            }
            if (reqPath == "/api/cleanup/run")
            {
                var req = DeserializeDict(ser, bodyText);
                int days = req.ContainsKey("minAgeDays") ? Convert.ToInt32(req["minAgeDays"]) : 0;
                var validIds = new List<string>();
                if (req.ContainsKey("targetIds") && req["targetIds"] != null)
                {
                    var rawArr = req["targetIds"] as System.Collections.IEnumerable;
                    if (rawArr != null)
                    {
                        foreach (object obj in rawArr)
                        {
                            string idStr = obj == null ? string.Empty : obj.ToString().Trim();
                            if (Regex.IsMatch(idStr, @"^[a-z0-9-]+$", RegexOptions.IgnoreCase))
                            {
                                validIds.Add(idStr);
                            }
                        }
                    }
                }
                if (validIds.Count == 0)
                {
                    return ser.Serialize(new Dictionary<string, object> { { "ok", false }, { "output", "Scan first, then select at least one target." } });
                }
                string psArgs = "-Yes -MinAgeDays " + Math.Max(0, days) + " -TargetIds \"" + string.Join(",", validIds) + "\"";
                return ser.Serialize(RunPowerShell("clean-storage.ps1", psArgs));
            }
            if (reqPath == "/api/tooling/status")
            {
                return ser.Serialize(RunToolingCommand(ser, ""));
            }
            if (reqPath == "/api/tooling/action")
            {
                var req = DeserializeDict(ser, bodyText);
                string mode = req.ContainsKey("mode") && req["mode"] != null ? req["mode"].ToString() : "status";
                string flag = mode == "install" ? "-Install" : (mode == "update" ? "-Update" : "");
                string toolName = req.ContainsKey("tool") && req["tool"] != null ? req["tool"].ToString().Trim() : string.Empty;
                if (!string.IsNullOrEmpty(toolName) && AllowedTools.Contains(toolName))
                {
                    flag = string.IsNullOrEmpty(flag) ? ("-Tool " + toolName) : (flag + " -Tool " + toolName);
                }
                return ser.Serialize(RunToolingCommand(ser, flag));
            }
            return ser.Serialize(new Dictionary<string, object> { { "ok", false }, { "error", "Unknown endpoint" } });
        }

        private static string DisplayPath(string path)
        {
            string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            string profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
            if (!string.IsNullOrEmpty(local) && path.StartsWith(local, StringComparison.OrdinalIgnoreCase))
            {
                return "%LOCALAPPDATA%" + path.Substring(local.Length);
            }
            if (!string.IsNullOrEmpty(profile) && path.StartsWith(profile, StringComparison.OrdinalIgnoreCase))
            {
                return "%USERPROFILE%" + path.Substring(profile.Length);
            }
            return path;
        }

        private static string ReadTheme()
        {
            try
            {
                string prefsPath = Path.Combine(_workspaceDir, "ui-prefs.json");
                if (!File.Exists(prefsPath)) return string.Empty;
                var prefs = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(prefsPath, Encoding.UTF8));
                string theme = prefs != null && prefs.ContainsKey("theme") && prefs["theme"] != null ? prefs["theme"].ToString() : string.Empty;
                return (theme == "light" || theme == "dark") ? theme : string.Empty;
            }
            catch
            {
                return string.Empty;
            }
        }

        private static void WriteTheme(string theme)
        {
            if (theme != "light" && theme != "dark") return;
            File.WriteAllText(Path.Combine(_workspaceDir, "ui-prefs.json"), "{\"theme\":\"" + theme + "\"}", new UTF8Encoding(false));
        }

        private static Dictionary<string, object> DeserializeDict(JavaScriptSerializer ser, string bodyText)
        {
            if (string.IsNullOrWhiteSpace(bodyText))
            {
                return new Dictionary<string, object>();
            }
            return ser.Deserialize<Dictionary<string, object>>(bodyText) ?? new Dictionary<string, object>();
        }

        private static Dictionary<string, object> RunCleanupScan(JavaScriptSerializer ser, int minAgeDays)
        {
            string tempJson = Path.Combine(Path.GetTempPath(), "sane_win_scan_" + Guid.NewGuid().ToString("N") + ".json");
            try
            {
                string args = "-ExportJson -MinAgeDays " + Math.Max(0, minAgeDays) + " -ExportPath \"" + tempJson + "\"";
                var psRes = RunPowerShell("clean-storage.ps1", args);
                string logOutput = psRes.ContainsKey("output") ? Convert.ToString(psRes["output"]) : string.Empty;
                if (!File.Exists(tempJson))
                {
                    return new Dictionary<string, object>
                    {
                        { "ok", false },
                        { "items", new List<object>() },
                        { "totalSize", "0 B" },
                        { "output", string.IsNullOrWhiteSpace(logOutput) ? "Storage scan failed to produce JSON report." : logOutput }
                    };
                }
                string rawJson = File.ReadAllText(tempJson, Encoding.UTF8);
                var parsed = ser.Deserialize<Dictionary<string, object>>(rawJson) ?? new Dictionary<string, object>();
                var items = new List<Dictionary<string, object>>();
                var rawTargets = parsed.ContainsKey("Targets") ? parsed["Targets"] as System.Collections.IEnumerable : null;
                if (rawTargets != null)
                {
                    foreach (object itemObj in rawTargets)
                    {
                        var dict = itemObj as Dictionary<string, object>;
                        if (dict == null) continue;
                        string id = dict.ContainsKey("Id") && dict["Id"] != null ? dict["Id"].ToString() : string.Empty;
                        string name = dict.ContainsKey("Name") && dict["Name"] != null ? dict["Name"].ToString() : id;
                        string displayPath = dict.ContainsKey("DisplayPath") && dict["DisplayPath"] != null ? dict["DisplayPath"].ToString() : string.Empty;
                        long sizeBytes = dict.ContainsKey("SizeBytes") && dict["SizeBytes"] != null ? Convert.ToInt64(dict["SizeBytes"]) : 0L;
                        string effect = dict.ContainsKey("Effect") && dict["Effect"] != null ? dict["Effect"].ToString() : string.Empty;
                        string risk = dict.ContainsKey("Risk") && dict["Risk"] != null ? dict["Risk"].ToString() : "review";
                        string actionType = dict.ContainsKey("ActionType") && dict["ActionType"] != null ? dict["ActionType"].ToString() : string.Empty;
                        items.Add(new Dictionary<string, object>
                        {
                            { "id", id },
                            { "name", name },
                            { "category", ClassifyCleanupCategory(id, name) },
                            { "path", displayPath },
                            { "sizeBytes", sizeBytes },
                            { "sizeLabel", sizeBytes > 0 ? FormatByteSize(sizeBytes) : "Unknown until run" },
                            { "effect", effect },
                            { "risk", risk },
                            { "isCommand", actionType == "Command" },
                            { "selected", risk == "low" }
                        });
                    }
                }
                string totalSize = parsed.ContainsKey("FormattedTotalSize") && parsed["FormattedTotalSize"] != null
                    ? parsed["FormattedTotalSize"].ToString()
                    : "0 B";
                string summary = string.Format("Found {0} cleanable target(s), total measured: {1}.", items.Count, totalSize);
                if (!string.IsNullOrWhiteSpace(logOutput))
                {
                    summary = summary + "\n" + logOutput;
                }
                return new Dictionary<string, object>
                {
                    { "ok", true },
                    { "items", items },
                    { "totalSize", totalSize },
                    { "output", summary }
                };
            }
            finally
            {
                try { if (File.Exists(tempJson)) File.Delete(tempJson); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
            }
        }

        private static string ClassifyCleanupCategory(string id, string name)
        {
            string key = (id + " " + name).ToLowerInvariant();
            if (key.Contains("chrome") || key.Contains("edge") || key.Contains("firefox")) return "Browser";
            if (key.Contains("pnpm") || key.Contains("yarn") || key.Contains("uv") || key.Contains("pip") || key.Contains("npm") || key.Contains("cargo") || key.Contains("nuget")) return "Package Cache";
            if (key.Contains("wsl") || key.Contains("docker") || key.Contains("psreadline") || key.Contains("vscode")) return "Developer";
            return "Windows System";
        }

        private static string FormatByteSize(long bytes)
        {
            if (bytes >= 1073741824L) return string.Format("{0:N2} GB", bytes / 1073741824.0);
            if (bytes >= 1048576L) return string.Format("{0:N2} MB", bytes / 1048576.0);
            if (bytes >= 1024L) return string.Format("{0:N2} KB", bytes / 1024.0);
            return string.Format("{0} B", bytes);
        }

        private static Dictionary<string, object> RunSetupPlan(JavaScriptSerializer ser)
        {
            string tempJson = Path.Combine(Path.GetTempPath(), "sane_win_plan_" + Guid.NewGuid().ToString("N") + ".json");
            try
            {
                var res = RunPowerShell("setup.ps1", "-VerboseOutput -PlanJson \"" + tempJson + "\"");
                bool ran = res.ContainsKey("ok") && Convert.ToBoolean(res["ok"]);
                if (!ran || !File.Exists(tempJson))
                {
                    res["ok"] = false;
                    return res;
                }
                res["plan"] = ser.Deserialize<Dictionary<string, object>>(File.ReadAllText(tempJson, Encoding.UTF8));
                return res;
            }
            finally
            {
                try { if (File.Exists(tempJson)) File.Delete(tempJson); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
            }
        }

        private static readonly string[] OrderedTools = new[]
        {
            "git", "uv", "python", "pnpm", "npm", "cargo", "docker", "wsl", "grep", "nano"
        };
        private static readonly object ToolCacheLock = new object();
        private static List<Dictionary<string, object>> _cachedTools;
        private static long _cachedToolsTicks;

        private static Dictionary<string, string> BuildToolPathIndex()
        {
            var found = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var targets = new HashSet<string>(OrderedTools, StringComparer.OrdinalIgnoreCase);
            string rawPath = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
            string rawExt = Environment.GetEnvironmentVariable("PATHEXT") ?? ".COM;.EXE;.BAT;.CMD";
            string[] exts = rawExt.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries);
            foreach (string dirRaw in rawPath.Split(new[] { ';' }, StringSplitOptions.RemoveEmptyEntries))
            {
                string dir = dirRaw.Trim().Trim('"');
                if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) continue;
                foreach (string tool in OrderedTools)
                {
                    if (found.ContainsKey(tool)) continue;
                    foreach (string ext in exts)
                    {
                        string cand = Path.Combine(dir, tool + ext.Trim().ToLowerInvariant());
                        if (File.Exists(cand))
                        {
                            found[tool] = cand;
                            break;
                        }
                    }
                }
                if (found.Count == targets.Count) break;
            }
            return found;
        }

        private static Dictionary<string, object> ProbeSingleToolFast(string toolName, Dictionary<string, string> pathIndex)
        {
            string exePath;
            if (!pathIndex.TryGetValue(toolName, out exePath) || string.IsNullOrEmpty(exePath))
            {
                return new Dictionary<string, object>
                {
                    { "tool", toolName },
                    { "status", "Missing" },
                    { "version", "N/A" }
                };
            }
            string ver = string.Empty;
            try
            {
                if (exePath.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
                {
                    FileVersionInfo fvi = FileVersionInfo.GetVersionInfo(exePath);
                    ver = (fvi.ProductVersion ?? fvi.FileVersion ?? string.Empty).Trim();
                }
            }
            catch
            {
                ver = string.Empty;
            }
            if (string.IsNullOrEmpty(ver))
            {
                ver = "Installed";
            }
            return new Dictionary<string, object>
            {
                { "tool", toolName },
                { "status", "Installed" },
                { "version", ver }
            };
        }

        private static Dictionary<string, object> RunToolingCommand(JavaScriptSerializer ser, string extraFlags)
        {
            if (string.IsNullOrWhiteSpace(extraFlags))
            {
                lock (ToolCacheLock)
                {
                    if (_cachedTools != null && (DateTime.UtcNow.Ticks - _cachedToolsTicks) < TimeSpan.FromSeconds(5).Ticks)
                    {
                        return new Dictionary<string, object> { { "ok", true }, { "tools", _cachedTools }, { "output", string.Empty } };
                    }
                }
                var pathIndex = BuildToolPathIndex();
                var fastRows = new List<Dictionary<string, object>>(OrderedTools.Length);
                foreach (string t in OrderedTools)
                {
                    fastRows.Add(ProbeSingleToolFast(t, pathIndex));
                }
                lock (ToolCacheLock)
                {
                    _cachedTools = fastRows;
                    _cachedToolsTicks = DateTime.UtcNow.Ticks;
                }
                return new Dictionary<string, object> { { "ok", true }, { "tools", fastRows }, { "output", string.Empty } };
            }
            string tempJson = Path.Combine(Path.GetTempPath(), "sane_win_tools_" + Guid.NewGuid().ToString("N") + ".json");
            try
            {
                string args = extraFlags.Trim() + " -ExportJson -ExportPath \"" + tempJson + "\"";
                var res = RunPowerShell("check-tooling.ps1", args);
                var rows = new List<Dictionary<string, object>>();
                if (File.Exists(tempJson))
                {
                    var parsed = ser.Deserialize<Dictionary<string, object>>(File.ReadAllText(tempJson, Encoding.UTF8)) ?? new Dictionary<string, object>();
                    var rawTools = parsed.ContainsKey("Tools") ? parsed["Tools"] as System.Collections.IEnumerable : null;
                    if (rawTools != null)
                    {
                        foreach (object itemObj in rawTools)
                        {
                            var dict = itemObj as Dictionary<string, object>;
                            if (dict == null) continue;
                            string tool = dict.ContainsKey("Tool") && dict["Tool"] != null ? dict["Tool"].ToString().ToLowerInvariant() : string.Empty;
                            string status = dict.ContainsKey("Status") && dict["Status"] != null ? dict["Status"].ToString() : "Unknown";
                            string version = dict.ContainsKey("Version") && dict["Version"] != null ? dict["Version"].ToString() : string.Empty;
                            rows.Add(new Dictionary<string, object>
                            {
                                { "tool", tool },
                                { "status", status },
                                { "version", version }
                            });
                        }
                    }
                }
                lock (ToolCacheLock)
                {
                    _cachedTools = null;
                }
                res["tools"] = rows;
                return res;
            }
            finally
            {
                try { if (File.Exists(tempJson)) File.Delete(tempJson); } catch (Exception ex) { Debug.WriteLine(ex.Message); }
            }
        }

        private static void EnsureDefaultDefenderList(List<Dictionary<string, object>> sections)
        {
            foreach (var sec in sections)
            {
                if (!string.Equals(Convert.ToString(sec["name"]), "developer", StringComparison.OrdinalIgnoreCase)) continue;
                var lists = sec["lists"] as List<Dictionary<string, object>>;
                if (lists == null) continue;
                bool hasDefender = false;
                foreach (var lst in lists)
                {
                    if (string.Equals(Convert.ToString(lst["key"]), "defender_dev_exclusions", StringComparison.OrdinalIgnoreCase))
                    {
                        hasDefender = true;
                        break;
                    }
                }
                if (!hasDefender)
                {
                    lists.Insert(0, new Dictionary<string, object>
                    {
                        { "key", "defender_dev_exclusions" },
                        { "values", new List<object>() },
                        { "description", "Security trade-off: files opened by an excluded process are not scanned by Windows Defender." }
                    });
                }
            }
        }

        private static List<string> ParseInlineListValues(string inner)
        {
            var result = new List<string>();
            if (string.IsNullOrWhiteSpace(inner)) return result;
            foreach (string part in inner.Split(','))
            {
                string trimmedItem = part.Trim().Trim('\'', '"');
                if (!string.IsNullOrEmpty(trimmedItem)) result.Add(trimmedItem);
            }
            return result;
        }

        private static List<Dictionary<string, object>> ParseConfigYaml()
        {
            var sections = new List<Dictionary<string, object>>();
            string cfgPath = Path.Combine(_workspaceDir, "config.yaml");
            if (!File.Exists(cfgPath)) return sections;

            Dictionary<string, object> current = null;
            List<Dictionary<string, object>> items = null;
            List<Dictionary<string, object>> lists = null;
            List<object> activeList = null;
            string lastComment = string.Empty;
            foreach (string rawLine in File.ReadAllLines(cfgPath, Encoding.UTF8))
            {
                string trimmed = rawLine.Trim();
                if (string.IsNullOrEmpty(trimmed))
                {
                    lastComment = string.Empty;
                    continue;
                }
                if (trimmed.StartsWith("#"))
                {
                    string text = trimmed.TrimStart('#').Trim();
                    if (text.Length > 0 && !text.StartsWith("---") && !text.StartsWith("==="))
                    {
                        lastComment = lastComment.Length == 0 ? text : lastComment + " " + text;
                    }
                    continue;
                }
                var secMatch = Regex.Match(rawLine, @"^([a-zA-Z0-9_]+):\s*$");
                if (secMatch.Success)
                {
                    current = new Dictionary<string, object>();
                    items = new List<Dictionary<string, object>>();
                    lists = new List<Dictionary<string, object>>();
                    current["name"] = secMatch.Groups[1].Value;
                    current["items"] = items;
                    current["lists"] = lists;
                    sections.Add(current);
                    activeList = null;
                    lastComment = string.Empty;
                    continue;
                }
                var boolMatch = Regex.Match(rawLine, @"^\s{2}([a-zA-Z0-9_]+):\s*(true|false)\s*$", RegexOptions.IgnoreCase);
                if (boolMatch.Success && items != null)
                {
                    items.Add(new Dictionary<string, object>
                    {
                        { "key", boolMatch.Groups[1].Value },
                        { "enabled", string.Equals(boolMatch.Groups[2].Value, "true", StringComparison.OrdinalIgnoreCase) },
                        { "description", lastComment }
                    });
                    activeList = null;
                    lastComment = string.Empty;
                    continue;
                }
                var inlineListMatch = Regex.Match(rawLine, @"^\s{2}([a-zA-Z0-9_]+):\s*\[(.*)\]\s*$");
                if (inlineListMatch.Success && lists != null)
                {
                    var vals = new List<object>();
                    foreach (string s in ParseInlineListValues(inlineListMatch.Groups[2].Value)) vals.Add(s);
                    lists.Add(new Dictionary<string, object>
                    {
                        { "key", inlineListMatch.Groups[1].Value },
                        { "values", vals },
                        { "description", lastComment }
                    });
                    activeList = null;
                    lastComment = string.Empty;
                    continue;
                }
                var listKeyMatch = Regex.Match(rawLine, @"^\s{2}([a-zA-Z0-9_]+):\s*$");
                if (listKeyMatch.Success && lists != null)
                {
                    activeList = new List<object>();
                    lists.Add(new Dictionary<string, object>
                    {
                        { "key", listKeyMatch.Groups[1].Value },
                        { "values", activeList },
                        { "description", lastComment }
                    });
                    lastComment = string.Empty;
                    continue;
                }
                var listItemMatch = Regex.Match(rawLine, @"^\s{4}-\s+(.+)$");
                if (listItemMatch.Success && activeList != null)
                {
                    activeList.Add(listItemMatch.Groups[1].Value.Trim().Trim('\'', '"'));
                    continue;
                }
                activeList = null;
                lastComment = string.Empty;
            }
            EnsureDefaultDefenderList(sections);
            return sections;
        }

        private static string SanitizeListValue(string raw)
        {
            if (string.IsNullOrWhiteSpace(raw)) return string.Empty;
            string cleaned = raw.Replace("\r", "").Replace("\n", "").Trim();
            cleaned = cleaned.Trim('\'', '"').Trim();
            return cleaned;
        }

        private static void AppendYamlListBlock(List<string> output, string key, List<string> vals)
        {
            if (vals.Count == 0)
            {
                output.Add("  " + key + ": []");
                return;
            }
            output.Add("  " + key + ":");
            foreach (string v in vals)
            {
                output.Add("    - " + v);
            }
        }

        private static void SaveConfigYaml(Dictionary<string, object> req)
        {
            string cfgPath = Path.Combine(_workspaceDir, "config.yaml");
            if (!File.Exists(cfgPath) || !req.ContainsKey("sections")) return;
            var updates = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            var listUpdates = new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase);
            var secList = req["sections"] as object[];
            if (secList == null)
            {
                var arrList = req["sections"] as System.Collections.ArrayList;
                if (arrList != null) secList = arrList.ToArray();
            }
            if (secList != null)
            {
                foreach (object secObj in secList)
                {
                    var secDict = secObj as Dictionary<string, object>;
                    if (secDict == null) continue;
                    var itemArr = secDict.ContainsKey("items") ? secDict["items"] as System.Collections.IEnumerable : null;
                    if (itemArr != null)
                    {
                        foreach (object itemObj in itemArr)
                        {
                            var itemDict = itemObj as Dictionary<string, object>;
                            if (itemDict == null) continue;
                            string key = itemDict["key"].ToString();
                            bool enabled = Convert.ToBoolean(itemDict["enabled"]);
                            updates[key] = enabled ? "true" : "false";
                        }
                    }
                    var listArr = secDict.ContainsKey("lists") ? secDict["lists"] as System.Collections.IEnumerable : null;
                    if (listArr != null)
                    {
                        foreach (object listObj in listArr)
                        {
                            var listDict = listObj as Dictionary<string, object>;
                            if (listDict == null || !listDict.ContainsKey("key")) continue;
                            string listKey = listDict["key"].ToString();
                            var cleanVals = new List<string>();
                            var rawVals = listDict.ContainsKey("values") ? listDict["values"] as System.Collections.IEnumerable : null;
                            if (rawVals != null)
                            {
                                var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
                                foreach (object rv in rawVals)
                                {
                                    string clean = SanitizeListValue(rv == null ? string.Empty : rv.ToString());
                                    if (!string.IsNullOrEmpty(clean) && seen.Add(clean))
                                    {
                                        cleanVals.Add(clean);
                                    }
                                }
                            }
                            listUpdates[listKey] = cleanVals;
                        }
                    }
                }
            }

            lock (FileLock)
            {
                string[] lines = File.ReadAllLines(cfgPath, Encoding.UTF8);
                var outLines = new List<string>();
                string skipListKey = null;
                var writtenLists = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

                for (int i = 0; i < lines.Length; i++)
                {
                    string line = lines[i];
                    if (skipListKey != null)
                    {
                        if (Regex.IsMatch(line, @"^\s{4}-\s+"))
                        {
                            continue;
                        }
                        skipListKey = null;
                    }

                    var m = Regex.Match(line, @"^(\s{2})([a-zA-Z0-9_]+):\s*(true|false)(\s*)$", RegexOptions.IgnoreCase);
                    if (m.Success && updates.ContainsKey(m.Groups[2].Value))
                    {
                        outLines.Add(m.Groups[1].Value + m.Groups[2].Value + ": " + updates[m.Groups[2].Value] + m.Groups[4].Value);
                        continue;
                    }

                    var listBlockM = Regex.Match(line, @"^\s{2}([a-zA-Z0-9_]+):\s*(\[.*\])?\s*$");
                    if (listBlockM.Success && listUpdates.ContainsKey(listBlockM.Groups[1].Value))
                    {
                        string lk = listBlockM.Groups[1].Value;
                        AppendYamlListBlock(outLines, lk, listUpdates[lk]);
                        writtenLists.Add(lk);
                        if (string.IsNullOrEmpty(listBlockM.Groups[2].Value))
                        {
                            skipListKey = lk;
                        }
                        continue;
                    }

                    var commentedListM = Regex.Match(line, @"^\s*#\s*(defender_dev_exclusions):\s*\[.*\]\s*$");
                    if (commentedListM.Success && listUpdates.ContainsKey(commentedListM.Groups[1].Value))
                    {
                        string lk = commentedListM.Groups[1].Value;
                        if (listUpdates[lk].Count > 0)
                        {
                            AppendYamlListBlock(outLines, lk, listUpdates[lk]);
                        }
                        else
                        {
                            outLines.Add(line);
                        }
                        writtenLists.Add(lk);
                        continue;
                    }

                    outLines.Add(line);
                }
                File.WriteAllLines(cfgPath, outLines.ToArray(), new UTF8Encoding(false));
            }
        }

        private static List<string> ListSnapshots()
        {
            var result = new List<string>();
            string snapDir = Path.Combine(_workspaceDir, "snapshots");
            if (!Directory.Exists(snapDir)) return result;
            foreach (string file in Directory.GetFiles(snapDir, "*.json"))
            {
                result.Add(Path.GetFileName(file));
            }
            result.Sort(StringComparer.OrdinalIgnoreCase);
            result.Reverse();
            return result;
        }

        private static Dictionary<string, object> RunPowerShell(string scriptName, string extraArgs)
        {
            if (_embeddedWorkspace)
            {
                ExtractPayload(_workspaceDir);
            }
            string scriptPath = Path.Combine(_workspaceDir, scriptName);
            if (!File.Exists(scriptPath))
            {
                return new Dictionary<string, object> { { "ok", false }, { "output", scriptName + " not found in workspace." } };
            }
            var psi = new ProcessStartInfo
            {
                FileName = "powershell.exe",
                Arguments = "-NoProfile -ExecutionPolicy Bypass -File \"" + scriptPath + "\" " + extraArgs,
                WorkingDirectory = _workspaceDir,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using (Process proc = Process.Start(psi))
            {
                Task<string> stderrTask = proc.StandardError.ReadToEndAsync();
                string stdout = proc.StandardOutput.ReadToEnd();
                proc.WaitForExit();
                string stderr = stderrTask.Result;
                string combined = (stdout + "\n" + stderr).Trim();
                return new Dictionary<string, object> { { "ok", proc.ExitCode == 0 }, { "output", combined } };
            }
        }

        private static void WriteHttpResponse(NetworkStream stream, int status, string contentType, byte[] body)
        {
            string statusText = status == 200 ? "OK" : (status == 403 ? "Forbidden" : (status == 405 ? "Method Not Allowed" : "Not Found"));
            string headers =
                "HTTP/1.1 " + status + " " + statusText + "\r\n" +
                "Content-Type: " + contentType + "\r\n" +
                "Content-Length: " + body.Length + "\r\n" +
                "Cache-Control: no-store\r\n" +
                "X-Content-Type-Options: nosniff\r\n" +
                "Referrer-Policy: no-referrer\r\n" +
                "Content-Security-Policy: default-src 'self'; frame-ancestors 'none'\r\n" +
                "Connection: close\r\n\r\n";
            byte[] headerBytes = Encoding.ASCII.GetBytes(headers);
            stream.Write(headerBytes, 0, headerBytes.Length);
            stream.Write(body, 0, body.Length);
            stream.Flush();
        }

        private static string GetMimeType(string assetPath)
        {
            string lower = assetPath.ToLowerInvariant();
            if (lower.EndsWith(".html")) return "text/html; charset=utf-8";
            if (lower.EndsWith(".js")) return "application/javascript; charset=utf-8";
            if (lower.EndsWith(".css")) return "text/css; charset=utf-8";
            if (lower.EndsWith(".png")) return "image/png";
            if (lower.EndsWith(".ico")) return "image/x-icon";
            return "application/octet-stream";
        }
    }
}
