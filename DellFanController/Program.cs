// Modified for Dell Fan Controller Multi-Server Edition. See NOTICE and LICENSE.
using System;
using System.Windows.Forms;

namespace DellFanController
{
    internal static class Program
    {
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new frmMain());
        }
    }
}
