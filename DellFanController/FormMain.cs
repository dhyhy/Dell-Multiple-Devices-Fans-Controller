// Modified for Dell Fan Controller Multi-Server Edition. See NOTICE and LICENSE.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

namespace DellFanController
{
    internal static class UI
    {
        public static Color Ink = Color.FromArgb(24,40,61), Muted = Color.FromArgb(86,106,131),
            Navy = Color.FromArgb(20,35,54), Accent = Color.FromArgb(0,119,111),
            Light = Color.FromArgb(239,244,248), Red = Color.FromArgb(183,57,35);
        public static Font Face(float size, bool bold = false)
        {
            return new Font("Microsoft YaHei UI", size, bold ? FontStyle.Bold : FontStyle.Regular, GraphicsUnit.Pixel);
        }
        public static T Put<T>(Control parent, T c, int x, int y, int w, int h) where T : Control
        {
            c.SetBounds(x,y,w,h);
            parent.Controls.Add(c);
            return c;
        }
        public static Label TextAt(Control parent, string s, int x, int y, int w, int h=24, int size=13, bool bold=false)
        {
            return Put(parent,new Label { Text=s, Font=Face(size,bold), ForeColor=bold?Ink:Muted,
                TextAlign=ContentAlignment.MiddleLeft, AutoEllipsis=true, UseMnemonic=false },x,y,w,h);
        }
        public static Button ActionAt(Control parent,string s,int x,int y,int w,Action click,bool solid=false)
        {
            var b=Put(parent,new Button { Text=s, FlatStyle=FlatStyle.Flat, Cursor=Cursors.Hand,
                BackColor=solid?Accent:Light, ForeColor=solid?Color.White:Ink },x,y,w,32);
            b.FlatAppearance.BorderSize=0;
            b.Click += delegate { click(); };
            return b;
        }
    }

    public class frmMain : Form
    {
        readonly AppConfig config = ConfigManager.Load();
        readonly List<ServerView> pages = new List<ServerView>();
        readonly ListBox list;
        readonly Panel stage;
        readonly Label saved;
        bool closing;

        public frmMain()
        {
            Text="Dell Fan Controller   /   v3.0.0";
            Font=UI.Face(13);
            BackColor=UI.Light;
            StartPosition=FormStartPosition.CenterScreen;
            ClientSize=new Size(1176,780);
            MinimumSize=new Size(820,580);
            var rail=new Panel { Dock=DockStyle.Left, Width=216, BackColor=UI.Navy };
            stage=new Panel { Dock=DockStyle.Fill, AutoScroll=true };
            Controls.Add(stage);
            Controls.Add(rail);
            UI.TextAt(rail,"Fan Controller",20,15,194,36,23,true).ForeColor=Color.White;
            UI.TextAt(rail,"DELL    /    IPMI      3.0",22,51,181,21,12,true).ForeColor=Color.Turquoise;
            UI.ActionAt(rail,"＋   添加服务器",16,94,184,AddServer,true);
            list=UI.Put(rail,new ListBox { DrawMode=DrawMode.OwnerDrawFixed, ItemHeight=64,
                BorderStyle=BorderStyle.None, BackColor=UI.Navy, IntegralHeight=false },0,148,216,380);
            list.DrawItem += DrawServer;
            list.SelectedIndexChanged += delegate {
                for (int i=0;i<pages.Count;i++) pages[i].Visible=i==list.SelectedIndex;
                CenterPage();
            };
            stage.Resize += delegate { CenterPage(); };
            var footer=new Panel { Dock=DockStyle.Bottom, Height=232 };
            rail.Controls.Add(footer);
            rail.Resize += delegate { list.Height=Math.Max(72,rail.Height-390); };
            UI.TextAt(footer,"批量操作",16,0,180).ForeColor=Color.LightSteelBlue;
            UI.ActionAt(footer,"检测",16,32,86,()=>Batch("test"));
            UI.ActionAt(footer,"刷新",110,32,90,()=>Batch("read"));
            UI.ActionAt(footer,"应用各机手动转速",16,72,184,()=>Batch("set"));
            UI.ActionAt(footer,"全部恢复 BMC 自动",16,112,184,()=>Batch("reset"),true);
            UI.ActionAt(footer,"保存配置",16,158,86,()=>Save());
            UI.ActionAt(footer,"移除",110,158,90,RemoveServer);
            saved=UI.TextAt(footer,"配置保存在程序目录",16,196,192);
            saved.ForeColor=Color.LightSteelBlue;
            if (config.Servers.Count==0) config.Servers.Add(new ServerConfig());
            foreach(var c in config.Servers) Attach(c);
            list.SelectedIndex=0;
            FormClosing += OnClosing;
        }

        void CenterPage()
        {
            if (list.SelectedIndex<0) return;
            var page=pages[list.SelectedIndex];
            page.Location=new Point(Math.Max(0,(stage.ClientSize.Width-page.Width)/2),
                Math.Max(0,(stage.ClientSize.Height-page.Height)/2));
        }

        void DrawServer(object sender,DrawItemEventArgs e)
        {
            if(e.Index<0 || e.Index>=pages.Count) return;
            var v=pages[e.Index];
            var b=e.Bounds;
            bool selected=(e.State & DrawItemState.Selected)!=0;
            using(var brush=new SolidBrush(selected?Color.FromArgb(41,65,86):UI.Navy)) e.Graphics.FillRectangle(brush,b);
            if(selected) e.Graphics.FillRectangle(Brushes.Turquoise,0,b.Top,4,64);
            e.Graphics.FillEllipse(v.Fault?Brushes.Salmon:v.Controlled?Brushes.Turquoise:Brushes.LightSlateGray,16,b.Top+16,8,8);
            var flags=TextFormatFlags.EndEllipsis|TextFormatFlags.SingleLine|TextFormatFlags.NoPrefix;
            TextRenderer.DrawText(e.Graphics,v.C.Name,Font,new Rectangle(32,b.Top+10,b.Width-38,23),Color.White,flags);
            TextRenderer.DrawText(e.Graphics,v.Summary,Font,new Rectangle(32,b.Top+33,b.Width-38,23),Color.LightSteelBlue,flags);
        }

        void AddServer()
        {
            var c=new ServerConfig { Name="服务器 "+(pages.Count+1), Ip="" };
            config.Servers.Add(c);
            Attach(c);
            list.SelectedIndex=pages.Count-1;
        }
        void Attach(ServerConfig c)
        {
            var v=new ServerView(c,()=>list.Invalidate(),()=>pages.Count(p=>string.Equals(p.C.Ip,c.Ip,StringComparison.OrdinalIgnoreCase))>1);
            pages.Add(v);
            stage.Controls.Add(v);
            list.Items.Add(c.Id);
        }
        void RemoveServer()
        {
            int i=list.SelectedIndex;
            if(i<0 || pages.Count==1 || pages[i].Busy || pages[i].Controlled)
            { MessageBox.Show("请保留至少一台设备，操作中的设备需先恢复 BMC 自动。"); return; }
            if(MessageBox.Show("移除 "+pages[i].C.Name+"？","移除设备",MessageBoxButtons.YesNo)!=DialogResult.Yes) return;
            pages[i].Dispose();
            pages.RemoveAt(i);
            config.Servers.RemoveAt(i);
            list.Items.RemoveAt(i);
            list.SelectedIndex=Math.Min(i,pages.Count-1);
        }
        async void Batch(string op)
        {
            if(op=="set" && MessageBox.Show("按各台设备的手动百分比设置风扇？正在温控或忙碌的设备将跳过。","批量设置",MessageBoxButtons.YesNo)!=DialogResult.Yes) return;
            await System.Threading.Tasks.Task.WhenAll(pages.Select(v=>v.Run(op)).ToArray());
        }
        bool Save()
        {
            try { ConfigManager.Save(config); saved.Text="已保存   "+DateTime.Now.ToString("HH:mm:ss"); return true; }
            catch(Exception ex) { MessageBox.Show("无法保存配置，请检查目录权限。\n"+ex.Message); return false; }
        }
        async void OnClosing(object sender, FormClosingEventArgs e)
        {
            e.Cancel=true;
            if(closing || pages.Any(v=>v.Busy)) { MessageBox.Show("请等待当前操作完成后退出。"); return; }
            closing=true;
            Enabled=false;
            await System.Threading.Tasks.Task.WhenAll(pages.Where(v=>v.Controlled).Select(v=>v.Run("reset")).ToArray());
            Enabled=true;
            closing=false;
            if(pages.Any(v=>v.Controlled) && MessageBox.Show("恢复 BMC 失败，设备可能保持固定转速。仍然退出？","请检查散热",MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes) return;
            if(!Save() && MessageBox.Show("放弃保存并退出？","配置",MessageBoxButtons.YesNo)!=DialogResult.Yes) return;
            FormClosing-=OnClosing;
            BeginInvoke((Action)Close);
        }
    }
}
