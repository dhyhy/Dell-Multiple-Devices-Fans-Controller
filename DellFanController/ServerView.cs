// Multi-Server Edition. Apache-2.0. See NOTICE.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.Linq;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace DellFanController
{
    internal class ServerView : Panel
    {
        public readonly ServerConfig C;
        public bool Busy, Controlled, Fault;
        public string Summary { get { return (Fault?"异常":mode.Text)+"    "+temp.Text; } }
        readonly IpmiHelper ipmi=new IpmiHelper();
        readonly Timer timer=new Timer();
        readonly Action changed;
        readonly Func<bool> duplicate;
        readonly Label temp,mode,speed,status;
        readonly TextBox events;
        readonly Panel connection,settings,curve;
        readonly CurveEditor graph;
        readonly ComboBox primary,secondary,presets;
        readonly Button start,manual;
        readonly NumericUpDown percent;
        string readings="";
        double previous=-1, lastChange=-1;
        int applied=-1;
        bool emergency, stopRequested;

        Panel Card(int x,int y,int w,int h)
        {
            return UI.Put(this,new Panel { BackColor=Color.White },x,y,w,h);
        }
        TextBox Field(string label,string value,int x,int w,Action<string> update)
        {
            UI.TextAt(connection,label,x,8,w);
            var box=UI.Put(connection,new TextBox { Text=value },x,35,w,26);
            box.TextChanged+=delegate { update(box.Text); changed(); };
            return box;
        }
        NumericUpDown Number(Panel parent,string label,int x,int y,int min,int max,int value,Action<int> update)
        {
            UI.TextAt(parent,label,x,y,106);
            var n=UI.Put(parent,new NumericUpDown { Minimum=min,Maximum=max,Value=Math.Max(min,Math.Min(max,value)) },x+105,y,59,26);
            update((int)n.Value);
            n.ValueChanged+=delegate { update((int)n.Value); };
            return n;
        }
        ComboBox Sensor(int x,string value,Action<string> update)
        {
            var b=UI.Put(settings,new ComboBox { DropDownStyle=ComboBoxStyle.DropDownList },x,67,163,26);
            b.Items.Add("未选择");
            if(!string.IsNullOrEmpty(value)) b.Items.Add(value);
            b.SelectedIndex=b.Items.Count-1;
            b.SelectionChangeCommitted+=delegate { update(b.SelectedIndex<=0?"":b.Text); };
            return b;
        }
        Label Metric(int x,string text,string value)
        {
            var card=Card(x,137,296,80);
            UI.TextAt(card,text,18,8,250);
            var l=UI.TextAt(card,value,17,30,260,42,25,true);
            l.ForeColor=UI.Accent;
            return l;
        }

        public ServerView(ServerConfig c,Action invalidate,Func<bool> isDuplicate)
        {
            C=c; changed=invalidate; duplicate=isDuplicate;
            Size=new Size(952,772);
            Visible=false;
            UI.TextAt(this,"风扇控制台",16,8,220,40,23,true);
            status=UI.TextAt(this,"",239,12,696,33);
            status.TextAlign=ContentAlignment.MiddleRight;
            connection=Card(16,53,920,72);
            Field("设备名称",c.Name,16,156,v=>c.Name=v);
            Field("iDRAC 地址",c.Ip,186,200,v=>c.Ip=v.Trim());
            Field("用户名",c.User,400,130,v=>c.User=v.Trim());
            Field("密码",c.Password,544,160,v=>c.Password=v).UseSystemPasswordChar=true;
            UI.ActionAt(connection,"测试连接",718,31,88,async ()=>await Run("test"));
            UI.ActionAt(connection,"刷新读数",816,31,88,async ()=>await Run("read"),true);
            temp=Metric(16,"控制温度","— °C");
            speed=Metric(328,"已下发占空比","— %");
            mode=Metric(640,"控制状态","未接管");

            curve=Card(16,229,532,342);
            UI.TextAt(curve,"温度曲线",16,10,110,30,17,true);
            UI.TextAt(curve,"拖动节点调整温度与转速",342,13,185);
            graph=UI.Put(curve,new CurveEditor(c.CurvePoints),14,48,500,230);
            presets=UI.Put(curve,new ComboBox { Text=c.ActivePresetName },16,293,183,28);
            foreach(var p in c.Presets) presets.Items.Add(p.Name);
            UI.ActionAt(curve,"保存预设",209,289,96,SavePreset);
            UI.ActionAt(curve,"加载",315,289,89,LoadPreset);
            UI.ActionAt(curve,"默认曲线",414,289,102,()=>SetCurve(new ServerConfig().CurvePoints));

            settings=Card(560,229,376,342);
            UI.TextAt(settings,"温控策略",16,10,180,30,17,true);
            UI.TextAt(settings,"主传感器",16,40,160);
            UI.TextAt(settings,"辅助传感器 · 取较高值",195,40,170);
            primary=Sensor(16,c.Primary,v=>c.Primary=v);
            secondary=Sensor(195,c.Secondary,v=>c.Secondary=v);
            Number(settings,"轮询间隔 (秒)",16,112,3,120,c.AutoIntervalSec,v=>c.AutoIntervalSec=v);
            Number(settings,"转速步进 (%)",195,112,1,50,c.SpeedChangeThreshold,v=>c.SpeedChangeThreshold=v);
            Number(settings,"温度步进 (°C)",16,152,1,20,c.TempChangeThreshold,v=>c.TempChangeThreshold=v);
            var dyn=UI.Put(settings,new CheckBox { Text="动态步进",Checked=c.Dynamic },195,151,158,26);
            dyn.CheckedChanged+=delegate { c.Dynamic=dyn.Checked; };
            var protect=UI.Put(settings,new CheckBox { Text="高温或骤升时全速运行",Checked=c.EmergencyEnabled },16,193,320,27);
            protect.CheckedChanged+=delegate { c.EmergencyEnabled=protect.Checked; };
            Number(settings,"高温阈值 (°C)",16,232,35,100,c.EmergencyTemp,v=>c.EmergencyTemp=v);
            Number(settings,"恢复温度 (°C)",195,232,10,95,c.EmergencyRecoverTemp,v=>c.EmergencyRecoverTemp=v);
            Number(settings,"单次骤升 (°C)",16,272,1,50,c.Rise,v=>c.Rise=v);
            UI.TextAt(settings,"读数异常时尝试恢复 BMC 自动",16,307,340);

            var actions=Card(16,583,920,62);
            percent=Number(actions,"手动转速 (%)",16,19,5,100,c.SpeedPercent,v=>c.SpeedPercent=v);
            manual=UI.ActionAt(actions,"应用手动",194,15,108,async ()=>await Run("set"));
            UI.ActionAt(actions,"传感器列表",319,15,122,ShowSensors);
            start=UI.ActionAt(actions,"启动曲线温控",543,15,164,async ()=>await Run("auto"),true);
            UI.ActionAt(actions,"恢复 BMC 自动",719,15,184,async ()=>await Run("reset"));
            events=UI.Put(this,new TextBox { Multiline=true, ReadOnly=true, ScrollBars=ScrollBars.Vertical,
                BorderStyle=BorderStyle.None, BackColor=UI.Light, ForeColor=UI.Muted },26,660,901,100);
            timer.Tick+=async delegate { await Run("tick"); };
            Disposed+=delegate { timer.Dispose(); };
            Log(IpmiHelper.Installed?"就绪 · 刷新读数后请选择温度传感器":"缺少 Dell\\SysMgt\\bmc\\ipmitool.exe，请按 README 安装",!IpmiHelper.Installed);
        }

        void Log(string message,bool error=false)
        {
            Fault=error;
            status.ForeColor=error?UI.Red:UI.Accent;
            status.Text=message;
            events.Text=DateTime.Now.ToString("HH:mm:ss")+"    "+message+"\r\n"+events.Text.Substring(0,Math.Min(5000,events.Text.Length));
            changed();
        }
        void ShowSensors()
        {
            using(var dialog=new Form { Text=C.Name+"   /   最近一次传感器读数",Size=new Size(850,490),StartPosition=FormStartPosition.CenterParent })
            {
                dialog.Controls.Add(new TextBox { Dock=DockStyle.Fill,Multiline=true,ReadOnly=true,WordWrap=false,
                    ScrollBars=ScrollBars.Both,Font=new Font("Consolas",10),Text=readings==""?"请先刷新读数":readings });
                dialog.ShowDialog(this);
            }
        }
        static List<CurvePoint> Copy(List<CurvePoint> list)
        {
            return list.Select(p=>new CurvePoint { Temperature=p.Temperature, Speed=p.Speed }).ToList();
        }
        void SetCurve(List<CurvePoint> points)
        {
            if(points==null || points.Count<2) { Log("无效曲线",true); return; }
            graph.Points=C.CurvePoints=Copy(points);
            graph.Invalidate();
        }
        void SavePreset()
        {
            string name=presets.Text.Trim();
            if(name=="") { Log("请先输入预设名称",true); return; }
            var p=C.Presets.Find(v=>v.Name==name);
            if(p==null) { p=new FanCurvePreset { Name=name }; C.Presets.Add(p); presets.Items.Add(name); }
            p.Points=Copy(C.CurvePoints);
            C.ActivePresetName=name;
            Log("已更新预设 · "+name);
        }
        void LoadPreset()
        {
            var p=C.Presets.Find(v=>v.Name==presets.Text);
            if(p==null) { Log("请选择已有预设",true); return; }
            C.ActivePresetName=p.Name;
            SetCurve(p.Points);
        }
        internal static Dictionary<string,double> Parse(string raw)
        {
            var result=new Dictionary<string,double>();
            foreach(string row in raw.Split('\n'))
            {
                var parts=row.Split('|');
                if(parts.Length<3 || parts[2].Trim()!="degrees C") continue;
                double value;
                if(double.TryParse(parts[1].Trim(),NumberStyles.Float,CultureInfo.InvariantCulture,out value)
                    && value>0 && value<150)
                {
                    string key=parts[0].Trim();
                    if(key.Length>0) result[key]=result.ContainsKey(key)?Math.Max(result[key],value):value;
                }
            }
            return result;
        }
        void Populate(ComboBox b,string selected,IEnumerable<string> keys)
        {
            b.Items.Clear();
            b.Items.Add("未选择");
            foreach(var key in keys) b.Items.Add(key);
            if(!string.IsNullOrEmpty(selected) && !b.Items.Contains(selected)) b.Items.Add(selected);
            b.SelectedIndex=Math.Max(0,b.Items.IndexOf(selected??""));
        }
        async Task Restore(string reason)
        {
            timer.Stop();
            string r=await Task.Run(()=>ipmi.ResetToAutoMode(C.Ip,C.User,C.Password));
            bool failed=r.StartsWith("Error:");
            Controlled=failed;
            mode.Text=failed?"恢复失败":"BMC 自动";
            speed.Text="— %";
            applied=-1;
            Log(reason+(failed?"恢复失败，请立即检查 BMC":"已恢复 BMC 自动"),failed || reason!="");
        }
        public async Task Run(string op)
        {
            if(Busy)
            {
                if(op=="reset") { stopRequested=true; status.Text="等待当前命令结束后恢复 BMC"; }
                return;
            }
            if(op=="tick" && !timer.Enabled) return;
            if(timer.Enabled && op!="tick" && op!="reset") return;
            if(!IpmiHelper.Installed && Controlled)
            {
                timer.Stop();
                mode.Text="控制中断";
                Log("ipmitool 丢失，请立即检查 BMC 散热状态",true);
                return;
            }
            if(!IpmiHelper.Installed || C.Ip=="" || string.IsNullOrWhiteSpace(C.User) || string.IsNullOrEmpty(C.Password))
            { Log("请检查 ipmitool 路径、设备地址、用户名和密码",true); return; }
            if(op=="auto" && (C.CurvePoints.Any(p=>p.Temperature<0 || p.Temperature>100 || p.Speed<0 || p.Speed>100)
                || C.CurvePoints.Zip(C.CurvePoints.Skip(1),(a,b)=>a.Temperature>=b.Temperature || a.Speed>b.Speed).Any(b=>b)))
            { Log("曲线温度必须递增，转速不能下降，请检查或恢复默认曲线",true); return; }
            if((op=="set" || op=="auto") && duplicate()) { Log("设备地址重复，请检查服务器列表",true); return; }
            if(op=="auto")
            {
                if(string.IsNullOrEmpty(C.Primary)) { Log("请刷新读数并选择主传感器",true); return; }
                if(C.EmergencyEnabled && C.EmergencyRecoverTemp>=C.EmergencyTemp)
                { Log("恢复温度必须低于高温阈值",true); return; }
                previous=lastChange=-1;
                emergency=false;
                timer.Interval=C.AutoIntervalSec*1000;
                timer.Start();
            }
            Busy=true;
            connection.Enabled=settings.Enabled=curve.Enabled=manual.Enabled=percent.Enabled=start.Enabled=false;
            status.Text="正在与 iDRAC 通信…";
            try
            {
                await Perform(op);
            }
            finally
            {
                Finish();
            }
        }
        async Task Perform(string op)
        {
            string failure=null;
            try
            {
                if(op=="reset") { await Restore(""); return; }
                int target=C.SpeedPercent;
                if(op!="set")
                {
                    string raw=await Task.Run(()=>ipmi.Read(C,op=="test"));
                    if(stopRequested) return;
                    if(op!="test") readings="";
                    if(raw.StartsWith("Error:") || string.IsNullOrWhiteSpace(raw))
                        throw new InvalidOperationException("IPMI 读取失败，请检查连接和权限");
                    if(op=="test") { Log("连接成功"); return; }
                    readings=raw;
                    var values=Parse(raw);
                    Populate(primary,C.Primary,values.Keys);
                    Populate(secondary,C.Secondary,values.Keys);
                    if(string.IsNullOrEmpty(C.Primary) && !timer.Enabled)
                    {
                        temp.Text="请选择";
                        Log("检测到 "+values.Count+" 个可用温度传感器");
                        return;
                    }
                    if(!values.ContainsKey(C.Primary) || (!string.IsNullOrEmpty(C.Secondary) && !values.ContainsKey(C.Secondary)))
                        throw new InvalidOperationException("所选温度传感器无有效读数");
                    double t=values[C.Primary];
                    if(!string.IsNullOrEmpty(C.Secondary)) t=Math.Max(t,values[C.Secondary]);
                    graph.Current=t;
                    graph.Invalidate();
                    temp.Text=t.ToString("0.#")+" °C";
                    if(!timer.Enabled) { Log("已刷新传感器"); return; }
                    bool wasEmergency=emergency;
                    emergency=C.EmergencyEnabled && (t>=C.EmergencyTemp || (previous>=0 && t-previous>=C.Rise)
                        || (emergency && t>C.EmergencyRecoverTemp));
                    previous=t;
                    target=emergency?100:CurveEditor.Target(C.CurvePoints,t);
                    double step=C.SpeedChangeThreshold;
                    if(C.Dynamic)
                    {
                        double slope=Math.Abs(CurveEditor.Target(C.CurvePoints,t+1)-CurveEditor.Target(C.CurvePoints,t-1))/2.0;
                        step*=Math.Max(0.4,Math.Min(2.5,2/Math.Max(0.5,slope)));
                    }
                    if(lastChange>=0 && wasEmergency==emergency && (target==applied ||
                        (target<100 && (Math.Abs(t-lastChange)<C.TempChangeThreshold || Math.Abs(target-applied)<step))))
                    { Log(temp.Text+" · 保持 "+applied+"%"); return; }
                    lastChange=t;
                }
                target=Math.Max(5,Math.Min(100,target));
                Controlled=true;
                string result=await Task.Run(()=>ipmi.SetFanSpeed(C.Ip,C.User,C.Password,target));
                if(result.StartsWith("Error:")) { await Restore("调速失败 · "); return; }
                applied=target;
                speed.Text=target+" %";
                mode.Text=timer.Enabled?(emergency?"紧急全速":"曲线温控"):"手动控制";
                Log(mode.Text+" · 已下发 "+speed.Text);
            }
            catch(Exception ex)
            {
                temp.Text="— °C";
                graph.Current=-1;
                graph.Invalidate();
                if(timer.Enabled && Controlled) failure=ex.Message;
                else { timer.Stop(); Log(ex.Message,true); }
            }
            if(failure!=null) await Restore(failure+" · ");
        }
        async void Finish()
        {
                bool restore=stopRequested;
                stopRequested=false;
                Busy=false;
                connection.Enabled=!Controlled && !timer.Enabled;
                start.Text=timer.Enabled?"温控运行中":"启动曲线温控";
                settings.Enabled=curve.Enabled=manual.Enabled=percent.Enabled=start.Enabled=!timer.Enabled;
                changed();
                if(restore) await Run("reset");
        }
    }
}
