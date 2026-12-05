# Drive a native Windows file dialog (Open file, Save file, Select folder) for end-to-end tests.
# The Tauri MCP server cannot reach native dialogs; Windows UI Automation can.
#
# Usage (while the app shows the dialog):
#   pwsh scripts/dialog.ps1 -Title "Save the backup" -Path "E:\...\tmp\backup.dossier"
#   pwsh scripts/dialog.ps1 -Title "Add documents to the vault" -Path '"a.pdf" "b.jpg"' -Folder "E:\...\tmp\fixtures"
#   pwsh scripts/dialog.ps1 -Title "Choose a folder" -Path "E:\...\tmp\fixtures" -Pick folder
#   pwsh scripts/dialog.ps1 -Title "Save the backup" -Cancel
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
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$A = [System.Windows.Automation.AutomationElement]
$TS = [System.Windows.Automation.TreeScope]
$P = [System.Windows.Automation.PropertyCondition]

function Find-Dialog {
    $deadline = (Get-Date).AddSeconds($TimeoutSec)
    while ((Get-Date) -lt $deadline) {
        $cond = New-Object $P ($A::NameProperty, $Title)
        $w = $A::RootElement.FindFirst($TS::Descendants, $cond)
        if ($w) { return $w }
        Start-Sleep -Milliseconds 250
    }
    throw "No dialog titled '$Title' within $TimeoutSec s"
}

function By-Id($root, [string] $id) {
    $root.FindFirst($TS::Descendants, (New-Object $P ($A::AutomationIdProperty, $id)))
}

function Set-Text($el, [string] $text) {
    $vp = $el.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
    $vp.SetValue($text)
}

function Press($el) {
    $ip = $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
    $ip.Invoke()
}

$dlg = Find-Dialog
$dlg.SetFocus()
if ($Cancel) {
    Press (By-Id $dlg "2")   # IDCANCEL
} else {
    # File name box: 1148 (open/save), 1152 in some folder pickers. Folder picker also uses 1152.
    $name = By-Id $dlg "1148"
    if (-not $name) { $name = By-Id $dlg "1152" }
    if (-not $name) { throw "No file name box in '$Title'" }
    if ($Folder) {
        # Navigate first: typing a folder and Enter changes directory in the common dialog.
        Set-Text $name $Folder
        [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
        Start-Sleep -Milliseconds 600
        $name = By-Id $dlg "1148"
    }
    Set-Text $name $Path
    Start-Sleep -Milliseconds 200
    Press (By-Id $dlg "1")   # IDOK: Open / Save / Select Folder
}
# Wait for the dialog to close (an overwrite prompt would keep it open).
$deadline = (Get-Date).AddSeconds(5)
while ((Get-Date) -lt $deadline) {
    try { $null = $dlg.Current.Name; Start-Sleep -Milliseconds 200 } catch { exit 0 }
}
Write-Error "Dialog '$Title' is still open"
exit 1
