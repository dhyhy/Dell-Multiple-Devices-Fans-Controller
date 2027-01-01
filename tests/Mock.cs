using System;
using System.IO;

class Mock
{
    static int Main(string[] args)
    {
        string cmd=string.Join(" ",args);
        if(!cmd.Contains(" -E ") || cmd.Contains("mock-secret") ||
            Environment.GetEnvironmentVariable("IPMI_PASSWORD")!="mock-secret & 1!" ||
            args[5]!="test user") return 1;
        File.AppendAllText("commands.txt",cmd+"\n");
        if(cmd.EndsWith("sensor")) Console.WriteLine(File.ReadAllText("sample.txt"));
        if(cmd.EndsWith("mc info")) Console.WriteLine("Mock BMC");
        if(cmd.Contains("0x02") && File.Exists("fail.flag")) return 2;
        return 0;
    }
}
