// Modified for Dell Fan Controller Multi-Server Edition. See NOTICE and LICENSE.
using System;
using System.Diagnostics;

namespace DellFanController
{
    public class IpmiHelper
    {
        private readonly object _lockObj = new object();
        private static string _ipmitoolPath = System.IO.Path.Combine(
            AppDomain.CurrentDomain.BaseDirectory, "Dell", "SysMgt", "bmc", "ipmitool.exe");

        public static bool Installed { get { return System.IO.File.Exists(_ipmitoolPath); } }

        private string Execute(string protocol, string ip, string user, string password, string command)
        {
            if (string.IsNullOrWhiteSpace(ip) || string.IsNullOrWhiteSpace(user) ||
                (ip + user).IndexOfAny(new[] { '"', '\\', '\r', '\n', '\0' }) >= 0)
                return "Error: invalid host or username";
            lock (_lockObj)
            {
                try
                {
                    using (var p = new Process())
                    {
                        p.StartInfo.FileName = _ipmitoolPath;
                        p.StartInfo.Arguments = "-I " + protocol + " -H \"" + ip + "\" -U \"" + user + "\" -E " + command;
                        p.StartInfo.UseShellExecute = false;
                        p.StartInfo.EnvironmentVariables["IPMI_PASSWORD"] = password ?? "";
                        p.StartInfo.CreateNoWindow = true;
                        p.StartInfo.RedirectStandardOutput = true;
                        p.StartInfo.RedirectStandardError = true;
                        var output = new System.Text.StringBuilder();
                        var error = new System.Text.StringBuilder();
                        p.OutputDataReceived += (sender, e) => { if (e.Data != null) output.AppendLine(e.Data); };
                        p.ErrorDataReceived += (sender, e) => { if (e.Data != null) error.AppendLine(e.Data); };
                        p.Start();
                        p.BeginOutputReadLine();
                        p.BeginErrorReadLine();
                        if (!p.WaitForExit(20000))
                        {
                            p.Kill();
                            return "Error: timeout";
                        }
                        p.WaitForExit();
                        if (p.ExitCode != 0 || (error.Length > 0 && output.Length == 0))
                            return "Error: " + error.ToString().Trim();
                        return output.ToString();
                    }
                }
                catch (Exception ex) { return "Error: " + ex.Message; }
            }
        }

        public string DisableAutoMode(string ip, string user, string password)
        { return Execute("lanplus", ip, user, password, "raw 0x30 0x30 0x01 0x00"); }

        public string ResetToAutoMode(string ip, string user, string password)
        { return Execute("lanplus", ip, user, password, "raw 0x30 0x30 0x01 0x01"); }

        public string SetFanSpeed(string ip, string user, string password, int percent)
        {
            if (percent < 0 || percent > 100) return "Error: invalid speed";
            string r1 = DisableAutoMode(ip, user, password);
            if (r1.StartsWith("Error:")) return r1;
            string r2 = Execute("lanplus", ip, user, password, "raw 0x30 0x30 0x02 0xff 0x" + percent.ToString("x2"));
            return r2;
        }

        public string Read(ServerConfig c, bool test)
        {
            return Execute("lanplus", c.Ip, c.User, c.Password, test ? "mc info" : "sensor");
        }
    }
}
