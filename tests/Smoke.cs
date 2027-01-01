using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Drawing;
using System.Windows.Forms;
using System.Threading.Tasks;
using DellFanController;

class Smoke
{
    static void Check(bool ok,string name)
    {
        if(!ok) throw new Exception(name);
        Console.WriteLine("PASS "+name);
    }
    static void Wait(Task task)
    {
        while(!task.IsCompleted) { Application.DoEvents(); System.Threading.Thread.Sleep(5); }
        task.GetAwaiter().GetResult();
    }
    [STAThread]
    static void Main()
    {
        Application.EnableVisualStyles();
        var cfg=new AppConfig();
        var c=new ServerConfig { Name="PowerEdge R730", User="test user", Password="mock-secret & 1!", Ip="192.0.2.1",Primary="CPU 1", Secondary="CPU 2",AutoIntervalSec=120 };
        cfg.Servers.Add(c);
        cfg.Servers.Add(new ServerConfig { Name="PowerEdge R630", Ip="192.0.2.2", User=c.User, Password=c.Password, Primary="CPU 1" });
        ConfigManager.Save(cfg);
        Check(!File.ReadAllText("servers.json").Contains("mock-secret") && ConfigManager.Load().Servers[0].Password==c.Password,"protected configuration");
        Check(CurveEditor.Target(c.CurvePoints,65)==75 && CurveEditor.Target(c.CurvePoints,105)==100,"curve");
        File.WriteAllText("sample.txt","CPU 1 | 45.0 | degrees C | ok\nCPU 2 | 65.0 | degrees C | ok");
        using(var f=new frmMain())
        {
            f.ShowInTaskbar=false;
            f.Opacity=0;
            f.Show();
            Application.DoEvents();
            var v=(ServerView)f.Controls[0].Controls[0];
            var other=(ServerView)f.Controls[0].Controls[1];
            var preset=(ComboBox)typeof(ServerView).GetField("presets",BindingFlags.NonPublic|BindingFlags.Instance).GetValue(v);
            preset.Text="Standard";
            typeof(ServerView).GetMethod("SavePreset",BindingFlags.NonPublic|BindingFlags.Instance).Invoke(v,null);
            v.C.CurvePoints[0].Speed=33;
            typeof(ServerView).GetMethod("LoadPreset",BindingFlags.NonPublic|BindingFlags.Instance).Invoke(v,null);
            Check(v.C.CurvePoints[0].Speed==15,"preset copy");
            Wait(Task.WhenAll(v.Run("read"),other.Run("read")));
            Check(!v.Fault && !other.Fault && other.Summary.Contains("45"),"parallel refresh");
            Wait(v.Run("test"));
            Check(!v.Fault,"connection");
            Wait(v.Run("auto"));
            Check(v.Controlled && !v.Fault && File.ReadAllText("commands.txt").Contains("0xff 0x4b"),"dual sensor");
            using(var bmp=new Bitmap(f.ClientSize.Width,f.ClientSize.Height))
            {
                using(var all=new Bitmap(f.Width,f.Height))
                {
                    f.DrawToBitmap(all,new Rectangle(Point.Empty,f.Size));
                    using(var g=Graphics.FromImage(bmp))
                        g.DrawImageUnscaled(all,f.Left-f.PointToScreen(Point.Empty).X,f.Top-f.PointToScreen(Point.Empty).Y);
                }
                bmp.Save("preview.png");
            }
            File.WriteAllText("sample.txt","CPU 1 | 45 | degrees C\nCPU 2 | 76 | degrees C");
            Wait(v.Run("tick"));
            Check(File.ReadAllText("commands.txt").Contains("0xff 0x64"),"full speed");
            File.WriteAllText("sample.txt","CPU 1 | 45 | degrees C");
            Wait(v.Run("tick"));
            Check(!v.Controlled && v.Fault && File.ReadAllText("commands.txt").Trim().EndsWith("0x01 0x01"),"sensor failure recovery");
            Wait(Task.WhenAll(v.Run("set"),other.Run("set")));
            Check(v.Controlled && other.Controlled,"parallel manual");
            Wait(Task.WhenAll(v.Run("reset"),other.Run("reset")));
            Check(!v.Controlled && !other.Controlled,"parallel reset");
            File.WriteAllText("fail.flag","1");
            Wait(v.Run("set"));
            Check(!v.Controlled && v.Fault && File.ReadAllText("commands.txt").Trim().EndsWith("0x01 0x01"),"write failure recovery");
        }
    }
}
