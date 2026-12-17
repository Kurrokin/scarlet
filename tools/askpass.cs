// SSH_ASKPASS helper: shows a Windows password dialog and prints the typed text to stdout for ssh.
using System; using System.Windows.Forms; using System.Drawing;
public static class AskPass {
  [STAThread] public static int Main(string[] a) {
    Application.EnableVisualStyles();
    var f = new Form { Text = "LG TV - root password", Width = 440, Height = 185, FormBorderStyle = FormBorderStyle.FixedDialog,
      StartPosition = FormStartPosition.CenterScreen, TopMost = true, MaximizeBox = false, MinimizeBox = false };
    var l = new Label { Text = "Type the TV's root password (default: alpine) and press OK.\r\n" + (a.Length > 0 ? a[0] : ""), Left = 12, Top = 10, Width = 400, Height = 40 };
    var t = new TextBox { Left = 12, Top = 56, Width = 400, UseSystemPasswordChar = true };
    var ok = new Button { Text = "OK", Left = 256, Top = 95, Width = 75, DialogResult = DialogResult.OK };
    var c = new Button { Text = "Cancel", Left = 337, Top = 95, Width = 75, DialogResult = DialogResult.Cancel };
    f.Controls.AddRange(new Control[] { l, t, ok, c }); f.AcceptButton = ok; f.CancelButton = c;
    f.Shown += (s, e) => { f.Activate(); t.Focus(); };
    if (f.ShowDialog() != DialogResult.OK) return 1;
    Console.Out.Write(t.Text + "\n"); Console.Out.Flush(); return 0;
  }
}
