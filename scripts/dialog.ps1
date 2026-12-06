# Drive a native Windows file dialog (Open file, Save file, Select folder) for end-to-end tests.
# The Tauri MCP server cannot reach native dialogs; Windows UI Automation can.
#
# Usage (while the app shows the dialog):
#   pwsh scripts/dialog.ps1 -Title "Save the backup" -Path "E:\...\tmp\backup.dossier"
#   pwsh scripts/dialog.ps1 -Title "Add documents to the vault" -Path '"a.pdf" "b.jpg"' -Folder "E:\...\tmp\fixtures"
#   pwsh scripts/dialog.ps1 -Title "Choose a folder" -Path "E:\...\tmp\fixtures" -Pick folder
#   pwsh scripts/dialog.ps1 -Title "Save the backup" -Cancel
#   pwsh scripts/dialog.ps1 -Title "Print" -Cancel          (the WebView2 print preview, after window.print())
# Exits 0 when the dialog was filled and confirmed (or cancelled) and closed, 1 otherwise.
param(
    [Parameter(Mandatory)] [string] $Title,
    [string] $Path = "",
    [string] $Folder = "",
    [ValidateSet("file", "folder")] [string] $Pick = "file",
    [switch] $Cancel,
    [int] $TimeoutSec = 20
)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$TS = [System.Windows.Automation.TreeScope]
$P = [System.Windows.Automation.PropertyCondition]

function Find-Dialog {
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        # A common dialog (#32770), so a page element with the same text never matches.
        $cond = New-Object System.Windows.Automation.AndCondition ((New-Object $P ($A::NameProperty, $Title)), (New-Object $P ($A::ClassNameProperty, "#32770")))
        $w = $A::RootElement.FindFirst($TS::Descendants, $cond)
        if ($w) { return $w }
        Start-Sleep -Milliseconds 250
    }
    throw "No dialog titled '$Title' within $TimeoutSec s"
}

# The controls are driven through Win32 messages: in some dialogs (the folder picker) UI Automation
# shows the name box and the buttons as plain panes without Value or Invoke patterns, and an
# AutomationId such as "1" also matches list items in the file view.
Add-Type -Namespace Dossier -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, string l);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
[DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr h);
[DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
public delegate bool EnumProc(IntPtr h, IntPtr l);
[DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc f, IntPtr l);
public static string Cls(IntPtr h) { var s = new System.Text.StringBuilder(256); GetClassName(h, s, 256); return s.ToString(); }
public static System.Collections.Generic.List<IntPtr> Children(IntPtr parent) {
    var all = new System.Collections.Generic.List<IntPtr>();
    EnumChildWindows(parent, (h, l) => { all.Add(h); return true; }, IntPtr.Zero);
    return all;
}
'@
$WM_SETTEXT = 0x000C
$BM_CLICK = 0x00F5

# First window under the dialog with this control id (and class, if given).
function By-Id([IntPtr] $root, [int] $id, [string] $cls = "") {
    foreach ($h in [Dossier.Win]::Children($root)) {
        if ([Dossier.Win]::GetDlgCtrlID($h) -eq $id -and (-not $cls -or [Dossier.Win]::Cls($h) -eq $cls)) { return $h }
    }
    return [IntPtr]::Zero
}

# The editable box for the file or folder name: 1148 (open, an Edit inside a combo box), 1152 (folder
# picker), or in the save dialog the Edit 1001 inside the file name combo box (the address bar's
# Edit sits in a ComboBoxEx32 and has another id).
function Name-Box([IntPtr] $dlg) {
    foreach ($id in 1148, 1152) {
        $h = By-Id $dlg $id
        if ($h -eq [IntPtr]::Zero) { continue }
        if ([Dossier.Win]::Cls($h) -eq "Edit") { return $h }
        foreach ($c in [Dossier.Win]::Children($h)) { if ([Dossier.Win]::Cls($c) -eq "Edit") { return $c } }
    }
    foreach ($h in [Dossier.Win]::Children($dlg)) {
        if ([Dossier.Win]::GetDlgCtrlID($h) -eq 1001 -and [Dossier.Win]::Cls($h) -eq "Edit" -and [Dossier.Win]::Cls([Dossier.Win]::GetParent($h)) -eq "ComboBox") { return $h }
    }
    throw "No file name box in '$Title'"
}

function Press([IntPtr] $dlg, [int] $id) {
    $b = By-Id $dlg $id "Button"
    if ($b -eq [IntPtr]::Zero) { throw "No button $id in '$Title'" }
    # Posted, not sent: the click ends the dialog's modal loop and SendMessage would wait on it.
    $null = [Dossier.Win]::PostMessage($b, $BM_CLICK, [IntPtr]::Zero, [IntPtr]::Zero)
}

# The print preview of WebView2 is not a common dialog: a "Print" window drawn by the browser.
# Its buttons have no stable AutomationId, so they are found by name. Only Cancel is supported:
# a test never prints.
if ($Title -eq "Print") {
    if (-not $Cancel) { throw "The print preview can only be cancelled (-Cancel)" }
    $btn = New-Object System.Windows.Automation.AndCondition ((New-Object $P ($A::NameProperty, "Cancel")), (New-Object $P ($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)))
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $win = $A::RootElement.FindFirst($TS::Descendants, (New-Object System.Windows.Automation.AndCondition ((New-Object $P ($A::NameProperty, "Print")), (New-Object $P ($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Window)))))
        $b = if ($win) { $win.FindFirst($TS::Descendants, $btn) }
        if ($b) {
            $b.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            exit 0
        }
        Start-Sleep -Milliseconds 250
    }
    Write-Error "No print preview within $TimeoutSec s"
    exit 1
}

$dlg = [IntPtr] (Find-Dialog).Current.NativeWindowHandle
if ($Cancel) {
    Press $dlg 2   # IDCANCEL
} else {
    if ($Folder) {
        # Navigate first: OK with a folder in the name box opens that folder.
        $null = [Dossier.Win]::SendMessage((Name-Box $dlg), $WM_SETTEXT, [IntPtr]::Zero, $Folder)
        Press $dlg 1
        Start-Sleep -Milliseconds 800
    }
    $null = [Dossier.Win]::SendMessage((Name-Box $dlg), $WM_SETTEXT, [IntPtr]::Zero, $Path)
    Start-Sleep -Milliseconds 200
    Press $dlg 1   # IDOK: Open / Save / Select Folder
}
# Wait for the dialog to close (an overwrite prompt would keep it open).
$deadline = (Get-Date).AddSeconds(5)
while ((Get-Date) -lt $deadline) {
    if (-not [Dossier.Win]::IsWindow($dlg)) { exit 0 }
    Start-Sleep -Milliseconds 200
}
Write-Error "Dialog '$Title' is still open"
exit 1
