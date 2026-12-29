# Pure topology planner: signed coordinates, whole fixture inside an actual
# working area, duplicate display rectangles cannot count as two monitors.
function Get-SemanticDpiAnchors($areas, [int]$width = 440, [int]$height = 250) {
    if ($width -lt 1 -or $height -lt 1 -or @($areas).Count -gt 16) { return }
    $seen = @{}
    foreach ($area in $areas) {
        if ($null -eq $area) { continue }
        $x = [long]$area.X
        $y = [long]$area.Y
        $w = [long]$area.Width
        $h = [long]$area.Height
        if ($w -lt ($width + 48) -or $h -lt ($height + 48) -or
            $x -lt [int]::MinValue -or $y -lt [int]::MinValue -or
            $x -gt [int]::MaxValue -or $y -gt [int]::MaxValue -or
            $w -gt [int]::MaxValue -or $h -gt [int]::MaxValue -or
            $x + $w -gt [int]::MaxValue -or $y + $h -gt [int]::MaxValue) { continue }
        $key = "$x,$y,$w,$h"
        if ($seen.ContainsKey($key)) { continue }
        $seen[$key] = $true
        [pscustomobject]@{
            x = [int]($x + [Math]::Floor(($w - $width) / 2))
            y = [int]($y + [Math]::Floor(($h - $height) / 2))
            width = $width
            height = $height
            working_x = [int]$x
            working_y = [int]$y
            working_right = [int]($x + $w)
            working_bottom = [int]($y + $h)
        }
    }
}

function Get-SemanticMixedDpiPair($samples) {
    # Every row is measured via the same owned PMv2 window after its move.
    # Coordinates and monitor handles are never exposed in the receipt.
    if (@($samples).Count -gt 16) { return }
    for ($i = 0; $i -lt @($samples).Count; $i++) {
        $a = $samples[$i]
        if ($null -eq $a -or $null -eq $a.monitor -or $a.monitor -eq [IntPtr]::Zero -or $a.dpi -le 0) { continue }
        for ($j = $i + 1; $j -lt @($samples).Count; $j++) {
            $b = $samples[$j]
            if ($null -ne $b -and $null -ne $b.monitor -and $b.monitor -ne [IntPtr]::Zero -and $b.dpi -gt 0 -and
                $b.monitor -ne $a.monitor -and $b.dpi -ne $a.dpi) {
                return [pscustomobject]@{ first = $a; second = $b }
            }
        }
    }
}

function Test-SemanticDpiPlan {
    $left = @{ X = -1600; Y = -120; Width = 1600; Height = 860 }
    $main = @{ X = 0; Y = 40; Width = 1024; Height = 720 }
    $thin = @{ X = 1120; Y = 0; Width = 439; Height = 800 }
    $overflow = @{ X = [int]::MaxValue - 100; Y = 0; Width = 900; Height = 720 }
    $plan = @(Get-SemanticDpiAnchors @($left, $main, $left, $thin, $overflow))
    if ($plan.Count -ne 2 -or $plan[0].x -ne -1020 -or $plan[0].y -ne 185 -or
        $plan[1].x -ne 292 -or $plan[1].y -ne 275 -or $plan[1].working_bottom -ne 760) {
        throw 'Signed, bounded, unique monitor anchor planning failed'
    }
    $a = @{ monitor = [IntPtr]1; dpi = 96 }
    $mirror = @{ monitor = [IntPtr]1; dpi = 144 }
    $sameScale = @{ monitor = [IntPtr]2; dpi = 96 }
    $missing = @{ monitor = [IntPtr]3; dpi = 0 }
    if ($null -ne (Get-SemanticMixedDpiPair @($a, $mirror)) -or
        $null -ne (Get-SemanticMixedDpiPair @($a, $sameScale, $missing, @{ dpi = 144 }))) {
        throw 'Duplicate, same-scale or missing DPI misclassified as mixed DPI'
    }
    $mixed = Get-SemanticMixedDpiPair @($a, $sameScale, @{ monitor = [IntPtr]5; dpi = 144 })
    if ($null -eq $mixed -or $mixed.first.dpi -ne 96 -or $mixed.second.dpi -ne 144) {
        throw 'Distinct measured DPI pair not recognized'
    }
    Write-Host 'Semantic mixed-DPI topology controls passed'
}
