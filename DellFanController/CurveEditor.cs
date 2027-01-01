// Multi-Server Edition. Apache-2.0. See NOTICE.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Linq;
using System.Windows.Forms;

namespace DellFanController
{
    internal class CurveEditor : Control
    {
        public List<CurvePoint> Points;
        public double Current = -1;
        int drag=-1;
        public CurveEditor(List<CurvePoint> points)
        {
            DoubleBuffered=true;
            BackColor=Color.White;
            Points=points;
            Cursor=Cursors.Cross;
        }
        public static int Target(List<CurvePoint> points,double temp)
        {
            var left=points[0];
            foreach(var right in points.Skip(1))
            {
                if(temp<=right.Temperature)
                {
                    double t=Math.Max(0,temp-left.Temperature)/Math.Max(1,right.Temperature-left.Temperature);
                    return (int)Math.Round(left.Speed+t*(right.Speed-left.Speed));
                }
                left=right;
            }
            return (int)left.Speed;
        }
        int X(double t) { return 46+(int)(t*(Width-80)/100); }
        int Y(double s) { return 16+(int)((100-s)*(Height-52)/100); }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g=e.Graphics;
            g.SmoothingMode=SmoothingMode.AntiAlias;
            for(int i=0;i<=100;i+=20)
            {
                g.DrawLine(Pens.Gainsboro,X(0),Y(i),X(100),Y(i));
                g.DrawString(i+"%",Font,Brushes.SlateGray,0,Y(i)-9);
                g.DrawString(i+"°",Font,Brushes.SlateGray,X(i)-10,Y(0)+8);
            }
            var line=Points.Select(p=>new Point(X(p.Temperature),Y(p.Speed))).ToList();
            line.Insert(0,new Point(X(0),line.First().Y));
            line.Add(new Point(X(100),line.Last().Y));
            using(var fill=new LinearGradientBrush(ClientRectangle,Color.FromArgb(120,212,201),Color.FromArgb(245,252,251),90f))
                g.FillPolygon(fill,line.Concat(new[]{new Point(X(100),Y(0)),new Point(X(0),Y(0))}).ToArray());
            using(var pen=new Pen(UI.Accent,3))
            {
                g.DrawLines(pen,line.ToArray());
                foreach(var p in line.Skip(1).Take(Points.Count))
                {
                    g.FillEllipse(Brushes.White,p.X-5,p.Y-5,10,10);
                    g.DrawEllipse(pen,p.X-5,p.Y-5,10,10);
                }
            }
            if(Current>=0) g.DrawLine(Pens.DarkOrange,X(Math.Min(Current,100)),Y(0),X(Math.Min(Current,100)),Y(100));
            if(drag>=0)
            {
                var p=Points[drag];
                g.DrawString(p.Temperature+"°C  /  "+p.Speed+"%",Font,Brushes.DarkSlateGray,
                    Math.Min(Width-108,X(p.Temperature)+8),Math.Max(0,Y(p.Speed)-24));
            }
        }
        protected override void OnMouseDown(MouseEventArgs e)
        {
            drag=Points.FindIndex(p=>Math.Abs(X(p.Temperature)-e.X)<12 && Math.Abs(Y(p.Speed)-e.Y)<12);
            Capture=drag>=0;
            Invalidate();
        }
        protected override void OnMouseMove(MouseEventArgs e)
        {
            if(drag<0 || !Capture) return;
            var p=Points[drag];
            double lo=drag==0?0:Points[drag-1].Temperature+1;
            double hi=drag==Points.Count-1?100:Points[drag+1].Temperature-1;
            p.Temperature=Math.Max(lo,Math.Min(hi,Math.Round((e.X-46)*100.0/(Width-80))));
            p.Speed=Math.Max(drag==0?5:Points[drag-1].Speed,
                Math.Min(drag==Points.Count-1?100:Points[drag+1].Speed,100-Math.Round((e.Y-16)*100.0/(Height-52))));
            Invalidate();
        }
        protected override void OnMouseCaptureChanged(EventArgs e)
        {
            drag=-1;
            Invalidate();
        }
    }
}
