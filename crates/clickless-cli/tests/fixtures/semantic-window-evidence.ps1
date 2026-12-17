# Capture real on-screen pixels from an owned foreground test window only.
# Caller must load semantic-oracle-win32.ps1 and drawing/WinForms assemblies.
function Save-SemanticWindowEvidence([IntPtr]$Window,[uint32]$Owner,[string]$Path) {
    if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Window evidence requires isolated CI' }
    $oldDpi = [SemanticOracle]::SetThreadDpiAwarenessContext([IntPtr](-4))
    if ($oldDpi -eq [IntPtr]::Zero) { throw 'Cannot establish physical screenshot DPI context' }
    $bitmap = $null
    $graphics = $null
    try {
        [void][SemanticOracle]::SetForegroundWindow($Window)
        $timer = [Diagnostics.Stopwatch]::StartNew()
        while ([SemanticOracle]::GetForegroundWindow() -ne $Window) {
            if ($timer.ElapsedMilliseconds -ge 2000) { throw 'Owned screenshot window not foreground' }
            Start-Sleep -Milliseconds 40
        }
        Start-Sleep -Milliseconds 150
        $bounds = [SemanticOracle]::OwnedBounds($Window,$Owner)
        $screen = [Windows.Forms.SystemInformation]::VirtualScreen
        $x = [Math]::Max($bounds.Left,$screen.Left)
        $y = [Math]::Max($bounds.Top,$screen.Top)
        $width = [Math]::Min($bounds.Right,$screen.Right) - $x
        $height = [Math]::Min($bounds.Bottom,$screen.Bottom) - $y
        if ($width -lt 200 -or $height -lt 150 -or [long]$width * $height -gt 33554432) {
            throw 'Screenshot rectangle outside safe desktop bounds'
        }
        $bitmap = New-Object Drawing.Bitmap($width,$height)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        $dc = $graphics.GetHdc()
        try {
            if ([SemanticOracle]::GetForegroundWindow() -ne $Window) { throw 'Screenshot foreground changed' }
            [SemanticOracle]::Capture($dc,$x,$y,$width,$height)
        } finally { $graphics.ReleaseHdc($dc) }
        if ([SemanticOracle]::GetForegroundWindow() -ne $Window) { throw 'Screenshot foreground changed after capture' }
        $null = [SemanticOracle]::OwnedBounds($Window,$Owner)
        $bitmap.Save($Path,[Drawing.Imaging.ImageFormat]::Png)
        return [pscustomobject]@{ file=[IO.Path]::GetFileName($Path); sha256=(Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash; width=$width; height=$height; pid=$Owner }
    } finally {
        if ($graphics) { $graphics.Dispose() }
        if ($bitmap) { $bitmap.Dispose() }
        [void][SemanticOracle]::SetThreadDpiAwarenessContext($oldDpi)
    }
}
